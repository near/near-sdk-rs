use crate::{GlobalContractId, PublicKeyHandle};
use std::collections::{BTreeMap, BTreeSet};

mod raw_state_init;
pub use raw_state_init::*;

mod universal_state_init_v1;
pub use universal_state_init_v1::*;

mod error;
pub use error::*;

pub(crate) mod utils;

/// Versioned initial state of a `0u` universal account.
///
/// A universal account ([NEP-655]) is a post-quantum-safe successor to implicit and deterministic
/// accounts: its address is `0u` followed by the Crockford base32 encoding of the SHA3-256 hash of
/// the borsh-serialized `UniversalStateInit` that creates it.
///
/// This is a builder and a decoded view. What the chain carries, and what the id commits to, is
/// the [`RawStateInit`] bytes. Encoding a typed value always gives the canonical bytes (sorted
/// `BTree*` containers), which match what nearcore emits for the same logical value.
///
/// The discriminant is the only version marker; new fields or semantics arrive as a new variant.
///
/// With `serde`, the typed JSON form supports builders and inspection: snake_case variant tags,
/// base64 storage keys and values, and string access-key handles. This does not establish that
/// incoming raw bytes were canonical. Decoding and re-encoding can change their account id.
/// Contracts forwarding state init should accept [`RawStateInit`] (base64 in JSON) and preserve
/// its bytes, including versions this crate cannot decode.
///
/// Contract authors reach this through `near-sdk`, which re-exports it under
/// `near_sdk::universal_state_init` and adds `Promise::universal_state_init`. Off-chain code can
/// derive the same id here without the SDK.
///
/// [NEP-655]: https://github.com/near/NEPs/pull/655
///
/// # Requirements
///
/// On-chain use requires a host that supports universal accounts (nearcore protocol version 88+,
/// shipped in nearcore 2.14).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(rename_all = "snake_case")
)]
#[cfg_attr(
    feature = "borsh",
    derive(borsh::BorshSerialize, borsh::BorshDeserialize),
    borsh(use_discriminant = true)
)]
#[cfg_attr(
    feature = "schemars-v0_8",
    derive(::schemars_v0_8::JsonSchema),
    schemars(crate = "::schemars_v0_8")
)]
#[cfg_attr(feature = "abi", derive(borsh::BorshSchema))]
#[repr(u8)]
pub enum UniversalStateInit {
    /// Version 1: see [`UniversalStateInitV1`].
    V1(UniversalStateInitV1) = 0,
}

impl UniversalStateInit {
    /// Contract code, or `None` for a key-only account.
    pub fn code(&self) -> Option<&GlobalContractId> {
        match self {
            Self::V1(inner) => inner.code.as_ref(),
        }
    }

    /// Initial storage entries.
    pub fn data(&self) -> &BTreeMap<Vec<u8>, Vec<u8>> {
        match self {
            Self::V1(inner) => &inner.data,
        }
    }

    /// Full-access keys.
    pub fn access_keys(&self) -> &BTreeSet<PublicKeyHandle> {
        match self {
            Self::V1(inner) => &inner.access_keys,
        }
    }

    /// Canonical borsh encoding of this state init, like nearcore's `UniversalStateInit::to_raw`.
    ///
    /// # Availability
    ///
    /// Requires the `borsh` feature.
    #[cfg(feature = "borsh")]
    pub fn to_raw(&self) -> RawStateInit {
        RawStateInit(borsh::to_vec(self).unwrap_or_else(|_| unreachable!()))
    }

    /// The `0u` account id of this state init's canonical encoding.
    ///
    /// The id commits to the bytes, not the logical value. A contract that forwards a state init
    /// it was handed must validate and derive from those bytes
    /// ([`RawStateInit::try_derive_account_id`]) and forward them unchanged, never decode and
    /// re-encode.
    ///
    /// # Availability
    ///
    /// Requires the `borsh` feature. Uses the SHA3-256 host function with `--cfg near`, pure
    /// Rust hashing otherwise. No decoding is needed because typed encoding is canonical.
    #[cfg(feature = "borsh")]
    pub fn derive_account_id(&self) -> near_account_id::AccountId {
        self.to_raw().hash_account_id()
    }
}

impl From<UniversalStateInitV1> for UniversalStateInit {
    #[inline]
    fn from(state_init: UniversalStateInitV1) -> Self {
        Self::V1(state_init)
    }
}

/// Decodes raw state-init bytes, accepting any well-formed encoding.
///
/// Trailing bytes, malformed bytes and unknown versions are rejected. This is an inspection
/// conversion, not a canonicality check: decoding can normalize non-canonical collections.
/// Use [`RawStateInit::validate_canonical`] or [`RawStateInit::try_derive_[118;1:3uaccount_id`] to reject
/// such input, and keep the original [`RawStateInit`] for forwarding. nearcore's lenient
/// counterpart is `UniversalStateInit::from_raw_lenient`.
///
/// Collections are decoded leniently even if a crate in the dependency graph enables Borsh's
/// `de_strict_order` feature, so the result does not depend on feature unification.
///
/// Requires the `borsh` feature.
#[cfg(feature = "borsh")]
impl TryFrom<&RawStateInit> for UniversalStateInit {
    type Error = std::io::Error;

    fn try_from(raw: &RawStateInit) -> Result<Self, Self::Error> {
        borsh::from_slice(&raw.0)
    }
}

/// Decodes raw state-init bytes; see the `TryFrom<&RawStateInit>` impl.
///
/// Requires the `borsh` feature.
#[cfg(feature = "borsh")]
impl TryFrom<RawStateInit> for UniversalStateInit {
    type Error = std::io::Error;

    #[inline]
    fn try_from(raw: RawStateInit) -> Result<Self, Self::Error> {
        Self::try_from(&raw)
    }
}

#[cfg(feature = "borsh")]
impl From<UniversalStateInitV1> for RawStateInit {
    #[inline]
    fn from(state_init: UniversalStateInitV1) -> Self {
        UniversalStateInit::V1(state_init).to_raw()
    }
}

#[cfg(feature = "borsh")]
impl From<UniversalStateInit> for RawStateInit {
    #[inline]
    fn from(state_init: UniversalStateInit) -> Self {
        state_init.to_raw()
    }
}

#[cfg(feature = "borsh")]
impl From<&UniversalStateInit> for RawStateInit {
    #[inline]
    fn from(state_init: &UniversalStateInit) -> Self {
        state_init.to_raw()
    }
}
