#[cfg(feature = "borsh")]
use crate::universal_state_init::StateInitError;

#[cfg(feature = "serde")]
use serde_with::base64::Base64;

/// Borsh bytes of a [`UniversalStateInit`]: the form a `0u` universal account is created from and
/// the only input its account id is derived from ([NEP-655]).
///
/// The account id is SHA3-256 over exactly these bytes. Use
/// `try_derive_account_id` (requires `borsh`) to check deserialization and canonical
/// encoding before presenting an address for funding. Wrapping bytes in this type does not
/// validate them. Non-canonical bytes must be rejected, not silently normalized to another id.
/// Code forwarding a state init (a factory, relayer or wallet contract) must preserve the bytes.
/// Opaque forwarding also works for versions this crate predates; local validation does not.
///
/// Mirrors nearcore's `near_primitives_core::universal_state_init::RawStateInit`: borsh writes a
/// `u32` length prefix and the bytes (how the action carries it as a field), and JSON is a single
/// base64 string (how RPC shows it). Neither wrapper encoding is what the id hashes: that is
/// `self.0` alone.
///
/// Build one from a typed value with `UniversalStateInit::to_raw` or `From`, or wrap bytes you were
/// handed with `RawStateInit::from(bytes)`. Decode one with `UniversalStateInit::try_from` (the
/// typed conversions need the `borsh` feature).
///
/// [NEP-655]: https://github.com/near/NEPs/pull/655
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(
    feature = "serde",
    cfg_eval::cfg_eval,
    serde_with::serde_as,
    derive(serde::Serialize, serde::Deserialize)
)]
#[cfg_attr(feature = "borsh", derive(borsh::BorshSerialize, borsh::BorshDeserialize))]
#[cfg_attr(
    feature = "schemars-v0_8",
    derive(::schemars_v0_8::JsonSchema),
    schemars(crate = "::schemars_v0_8")
)]
#[cfg_attr(feature = "abi", derive(borsh::BorshSchema))]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct RawStateInit(#[cfg_attr(feature = "serde", serde_as(as = "Base64"))] pub Vec<u8>);

impl RawStateInit {
    /// Checks that these bytes decode to a supported state init and are its canonical encoding.
    ///
    /// Storage keys must be strictly increasing in lexicographic byte order. Access-key handles
    /// must be strictly increasing by tag, then handle bytes. Duplicates, trailing bytes,
    /// malformed encodings and versions unknown to this crate are rejected. Storage values are
    /// opaque bytes; their contents are not normalized or validated.
    ///
    /// This is the check nearcore applies from protocol version 88 on (`from_raw_strict`), and
    /// the errors match the statuses `universal_state_init_to_account_id` reports. It is local,
    /// though: it knows only this crate's state-init versions, and it does not establish that
    /// initialization will succeed on a particular network (limits, code availability and
    /// funding still apply). Contracts forwarding future versions should ask the host.
    ///
    /// Requires the `borsh` feature.
    #[cfg(feature = "borsh")]
    pub fn validate_canonical(&self) -> Result<(), StateInitError> {
        let decoded = crate::universal_state_init::UniversalStateInit::try_from(self)
            .map_err(|_| StateInitError::Malformed)?;
        if decoded.to_raw() != *self {
            return Err(StateInitError::NonCanonical);
        }
        Ok(())
    }

    /// Validates deserialization and canonicity, then derives the `0u` account id from the
    /// original bytes using SHA3-256 and Crockford base32.
    ///
    /// Use this before displaying an address for funding. Errors leave the original bytes
    /// unchanged; they are never normalized into a different account. See
    /// [`validate_canonical`](Self::validate_canonical) for the scope of validation.
    ///
    /// Requires the `borsh` feature.
    #[cfg(feature = "borsh")]
    pub fn try_derive_account_id(&self) -> Result<near_account_id::AccountId, StateInitError> {
        self.validate_canonical()?;
        Ok(self.hash_account_id())
    }

    /// SHA3-256 over exactly these bytes, encoded as a `0u` id. Callers validate first.
    ///
    /// [`near_digest::sha3::Sha3_256`] is the `sha3_256` host function in contract builds
    /// (`--cfg near`, set by `cargo-near`) and pure Rust elsewhere, with identical output.
    #[cfg(feature = "borsh")]
    pub(super) fn hash_account_id(&self) -> near_account_id::AccountId {
        use near_digest::Digest;

        let hash: [u8; 32] = near_digest::sha3::Sha3_256::digest(&self.0).into();
        super::utils::universal_account_id_from_hash(&hash)
    }
}

impl AsRef<[u8]> for RawStateInit {
    #[inline]
    fn as_ref(&self) -> &[u8] {
        &self.0
    }
}

impl From<Vec<u8>> for RawStateInit {
    #[inline]
    fn from(bytes: Vec<u8>) -> Self {
        Self(bytes)
    }
}

impl From<RawStateInit> for Vec<u8> {
    #[inline]
    fn from(raw: RawStateInit) -> Self {
        raw.0
    }
}

#[cfg(feature = "near-primitives-interop")]
const _: () = {
    use near_primitives_core::universal_state_init::RawStateInit as NearcoreRawStateInit;

    impl From<NearcoreRawStateInit> for RawStateInit {
        #[inline]
        fn from(NearcoreRawStateInit(bytes): NearcoreRawStateInit) -> Self {
            Self(bytes)
        }
    }

    impl From<RawStateInit> for NearcoreRawStateInit {
        #[inline]
        fn from(RawStateInit(bytes): RawStateInit) -> Self {
            Self(bytes)
        }
    }
};
