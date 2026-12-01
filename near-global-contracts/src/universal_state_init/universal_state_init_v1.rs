use crate::{GlobalContractId, PublicKeyHandle};
use std::collections::{BTreeMap, BTreeSet};

#[cfg(feature = "serde")]
use serde_with::base64::Base64;

/// Version 1 of the [`UniversalStateInit`] payload.
///
/// Which fields are populated decides the kind of account: a key-only account has no `code`, a
/// contract account has one. A payload with neither code nor keys is valid too, but the resulting
/// account can never be controlled.
#[derive(Debug, Clone, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(
    feature = "serde",
    cfg_eval::cfg_eval,
    serde_with::serde_as,
    derive(serde::Serialize, serde::Deserialize)
)]
#[cfg_attr(feature = "borsh", derive(borsh::BorshSerialize))]
#[cfg_attr(
    feature = "schemars-v0_8",
    derive(::schemars_v0_8::JsonSchema),
    schemars(crate = "::schemars_v0_8")
)]
#[cfg_attr(feature = "abi", derive(borsh::BorshSchema))]
pub struct UniversalStateInitV1 {
    /// Contract code, or `None` for a key-only account.
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Option::is_none"))]
    pub code: Option<GlobalContractId>,
    /// Initial storage; empty unless seeded. Sorted keys give a canonical encoding.
    #[cfg_attr(feature = "serde", serde_as(as = "BTreeMap<Base64, Base64>"))]
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "::std::collections::BTreeMap::is_empty")
    )]
    pub data: BTreeMap<Vec<u8>, Vec<u8>>,
    /// Full-access keys as compact on-trie handles. Sorted for a canonical encoding.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "::std::collections::BTreeSet::is_empty")
    )]
    pub access_keys: BTreeSet<PublicKeyHandle>,
}

impl UniversalStateInitV1 {
    /// Flexible generic entry point that creates a new `UniversalStateInitV1`
    pub fn new<K, V, P>(
        code: Option<GlobalContractId>,
        data: impl IntoIterator<Item = (K, V)>,
        access_keys: impl IntoIterator<Item = P>,
    ) -> Self
    where
        K: Into<Vec<u8>>,
        V: Into<Vec<u8>>,
        P: Into<PublicKeyHandle>,
    {
        Self::from_parts(
            code,
            data.into_iter()
                .map(|(k, v)| (k.into(), v.into()))
                .collect::<BTreeMap<Vec<u8>, Vec<u8>>>(),
            access_keys.into_iter().map(Into::into).collect(),
        )
    }

    /// Creates an empty `UniversalStateInitV1` to later be modified with builder methods.
    pub fn new_clean() -> Self {
        Self::from_parts(None, BTreeMap::new(), BTreeSet::new())
    }

    /// A non-generic way for creating `UniversalStateInitV1`
    pub fn from_parts(
        code: Option<GlobalContractId>,
        data: BTreeMap<Vec<u8>, Vec<u8>>,
        access_keys: BTreeSet<PublicKeyHandle>,
    ) -> Self {
        Self { code, data, access_keys }
    }

    /// Sets the global contract the account will run.
    #[inline]
    pub fn with_code(mut self, code: impl Into<GlobalContractId>) -> Self {
        self.code = Some(code.into());
        self
    }

    /// Adds one key/value entry to the initial storage, returning `self` so calls can be
    /// chained.
    #[inline]
    pub fn with_data_entry(mut self, key: impl Into<Vec<u8>>, value: impl Into<Vec<u8>>) -> Self {
        self.data.insert(key.into(), value.into());
        self
    }

    /// Extends initial storage data entries with provided key/value paris, returning `self` so
    /// calls can be chained. Later entries overwrite earlier ones with the same key.
    pub fn with_data<K, V>(mut self, iter: impl IntoIterator<Item = (K, V)>) -> Self
    where
        K: Into<Vec<u8>>,
        V: Into<Vec<u8>>,
    {
        self.data.extend(iter.into_iter().map(|(k, v)| (k.into(), v.into())));
        self
    }

    /// Adds a full-access key. Accepts a `PublicKey` (ML-DSA-65 keys are hashed into their
    /// on-trie handle) or a ready-made [`PublicKeyHandle`].
    #[inline]
    pub fn with_access_key(mut self, key: impl Into<PublicKeyHandle>) -> Self {
        self.access_keys.insert(key.into());
        self
    }

    /// Adds full access keys that will be installed on state init. Accepts anythign convertible
    /// into a [`PublicKeyHandle`] (e.g. `PublicKey` or a ready-made handle).
    pub fn with_keys<P>(mut self, iter: impl IntoIterator<Item = P>) -> Self
    where
        P: Into<PublicKeyHandle>,
    {
        self.access_keys.extend(iter.into_iter().map(Into::into));
        self
    }
}

/// Decoded by hand to keep [`RawStateInit::validate_canonical`] reporting the same error as the
/// host. That check decodes, then compares the re-encoding with the input, so unsorted or
/// duplicate entries must decode for it to return [`StateInitError::NonCanonical`]. The derived
/// decoder rejects them outright when any crate in the build enables Borsh's `de_strict_order`
/// feature, which would turn them into [`StateInitError::Malformed`]. A later duplicate replaces
/// the earlier entry.
///
/// Contracts are unaffected either way: a typed argument that fails to decode is rejected, and
/// one that decodes re-encodes canonically, so it derives the id it is sent to.
///
/// Cost is bounded by the input, as with the derived decoder: each entry consumes input, so a
/// large declared count fails at the end of the bytes, and nothing is preallocated from it.
#[cfg(feature = "borsh")]
impl borsh::BorshDeserialize for UniversalStateInitV1 {
    fn deserialize_reader<R: borsh::io::Read>(reader: &mut R) -> borsh::io::Result<Self> {
        let code = Option::<GlobalContractId>::deserialize_reader(reader)?;
        let mut data = BTreeMap::new();
        for _ in 0..u32::deserialize_reader(reader)? {
            let key = Vec::<u8>::deserialize_reader(reader)?;
            data.insert(key, Vec::<u8>::deserialize_reader(reader)?);
        }
        let mut access_keys = BTreeSet::new();
        for _ in 0..u32::deserialize_reader(reader)? {
            access_keys.insert(PublicKeyHandle::deserialize_reader(reader)?);
        }
        Ok(Self { code, data, access_keys })
    }
}
