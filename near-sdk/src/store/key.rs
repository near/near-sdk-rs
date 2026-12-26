use borsh::BorshSerialize;

use crate::{IntoStorageKey, env};

mod private {
    /// Seal `ToKey` implementations to limit usage to the builtin implementations
    pub trait Sealed {}

    impl Sealed for super::Sha256 {}
    impl Sealed for super::Keccak256 {}
    impl Sealed for super::Identity {}
    impl Sealed for super::PrefixedSha256 {}
    impl Sealed for super::PrefixedKeccak256 {}
}

/// Trait used to generate keys to store data based on a serializable structure.
pub trait ToKey: self::private::Sealed {
    /// Output type for the generated lookup key.
    type KeyType: AsRef<[u8]>;

    fn to_key<Q: ?Sized>(prefix: &[u8], key: &Q, buffer: &mut Vec<u8>) -> Self::KeyType
    where
        Q: BorshSerialize;
}

/// Trait that allows for [`ToKey`] to be nestable and provides a way to construct nested prefix.
pub trait NestableToKey: ToKey + self::private::Sealed {
    fn nested_prefix<P, K>(master: P, key: &K) -> Vec<u8>
    where
        P: IntoStorageKey,
        K: BorshSerialize;
}

/// Sha256 hash helper which hashes through a syscall. This type satisfies the [`ToKey`] trait.
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum Sha256 {}

impl ToKey for Sha256 {
    type KeyType = [u8; 32];

    fn to_key<Q: ?Sized>(prefix: &[u8], key: &Q, buffer: &mut Vec<u8>) -> Self::KeyType
    where
        Q: BorshSerialize,
    {
        // Prefix the serialized bytes, then hash the combined value.
        buffer.extend(prefix);
        key.serialize(buffer).unwrap_or_else(|_| env::abort());

        env::sha256_array(buffer)
    }
}

/// Keccak256 hash helper which hashes through a syscall. This type satisfies the [`ToKey`] trait.
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum Keccak256 {}

impl ToKey for Keccak256 {
    type KeyType = [u8; 32];

    fn to_key<Q: ?Sized>(prefix: &[u8], key: &Q, buffer: &mut Vec<u8>) -> Self::KeyType
    where
        Q: BorshSerialize,
    {
        // Prefix the serialized bytes, then hash the combined value.
        buffer.extend(prefix);
        key.serialize(buffer).unwrap_or_else(|_| env::abort());

        env::keccak256_array(buffer)
    }
}

/// Identity hash which just prefixes all of the serializes bytes and uses it as the key.
pub enum Identity {}

impl ToKey for Identity {
    type KeyType = Vec<u8>;

    fn to_key<Q: ?Sized>(prefix: &[u8], key: &Q, buffer: &mut Vec<u8>) -> Self::KeyType
    where
        Q: BorshSerialize,
    {
        // Prefix the serialized bytes and return a copy of this buffer.
        buffer.extend(prefix);
        key.serialize(buffer).unwrap_or_else(|_| env::abort());

        buffer.clone()
    }
}

/// Builds a storage key as `prefix ++ sha256(borsh(key))`: the prefix is kept as is and only the
/// key is hashed.
///
/// This type satisfies the [`ToKey`] trait and is recommended for new hashed collections
/// ([`IterableMap`](crate::store::IterableMap), [`LookupMap`](crate::store::LookupMap)). It also
/// implements [`NestableToKey`], which nested collections require.
///
/// # Prefixes must not overlap
///
/// As with every hasher, no collection's prefix may be the start of another collection's prefix.
/// Two different prefixes are not enough. A collection made of several parts gives each part its
/// own prefix by appending a byte to the one it received, so two collections with different
/// prefixes can still write to the same storage keys:
///
/// ```text
/// IterableMap::<K, V, PrefixedSha256>::with_hasher(b"a")    values at  b"am" ++ sha256(borsh(k))
/// LookupMap::<K, V, PrefixedSha256>::with_hasher(b"am")     values at  b"am" ++ sha256(borsh(k))
/// ```
///
/// Here each map reads and overwrites the other's records. Give every collection a distinct
/// variant of one [`BorshStorageKey`](crate::BorshStorageKey) enum and the rule will hold.
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum PrefixedSha256 {}

impl ToKey for PrefixedSha256 {
    type KeyType = Vec<u8>;

    fn to_key<Q: ?Sized>(prefix: &[u8], key: &Q, buffer: &mut Vec<u8>) -> Self::KeyType
    where
        Q: BorshSerialize,
    {
        let mut ret = Vec::with_capacity(prefix.len() + 32);
        key.serialize(buffer).unwrap_or_else(|_| env::abort());

        ret.extend_from_slice(prefix);
        ret.extend_from_slice(&env::sha256_array(buffer));

        ret
    }
}

impl NestableToKey for PrefixedSha256 {
    fn nested_prefix<P, K>(master: P, key: &K) -> Vec<u8>
    where
        P: IntoStorageKey,
        K: BorshSerialize,
    {
        super::nested::_nested_prefix_sha256_inlined(
            &master.into_storage_key(),
            &borsh::to_vec(key).unwrap_or_else(|_| env::abort()),
        )
    }
}

/// Builds a storage key as `prefix ++ keccak256(borsh(key))`: the prefix is kept as is and only the
/// key is hashed.
///
/// This type satisfies the [`ToKey`] trait and is recommended for new hashed collections
/// ([`IterableMap`](crate::store::IterableMap), [`LookupMap`](crate::store::LookupMap)). It also
/// implements [`NestableToKey`], which nested collections require.
///
/// # Prefixes must not overlap
///
/// As with every hasher, no collection's prefix may be the start of another collection's prefix.
/// Two different prefixes are not enough. A collection made of several parts gives each part its
/// own prefix by appending a byte to the one it received, so two collections with different
/// prefixes can still write to the same storage keys:
///
/// ```text
/// IterableMap::<K, V, PrefixedKeccak256>::with_hasher(b"a")    values at  b"am" ++ keccak256(borsh(k))
/// LookupMap::<K, V, PrefixedKeccak256>::with_hasher(b"am")     values at  b"am" ++ keccak256(borsh(k))
/// ```
///
/// Here each map reads and overwrites the other's records. Give every collection a distinct
/// variant of one [`BorshStorageKey`](crate::BorshStorageKey) enum and the rule will hold.
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum PrefixedKeccak256 {}

impl ToKey for PrefixedKeccak256 {
    type KeyType = Vec<u8>;

    fn to_key<Q: ?Sized>(prefix: &[u8], key: &Q, buffer: &mut Vec<u8>) -> Self::KeyType
    where
        Q: BorshSerialize,
    {
        let mut ret = Vec::with_capacity(prefix.len() + 32);
        key.serialize(buffer).unwrap_or_else(|_| env::abort());

        ret.extend_from_slice(prefix);
        ret.extend_from_slice(&env::keccak256_array(buffer));

        ret
    }
}

impl NestableToKey for PrefixedKeccak256 {
    fn nested_prefix<P, K>(master: P, key: &K) -> Vec<u8>
    where
        P: IntoStorageKey,
        K: BorshSerialize,
    {
        super::nested::_nested_prefix_keccak256_inlined(
            &master.into_storage_key(),
            &borsh::to_vec(key).unwrap_or_else(|_| env::abort()),
        )
    }
}
