//! Nesting store collections without hand-written prefixes.
//!
//! Every collection in [`store`](crate::store) owns a byte prefix and writes all of its records
//! under keys that start with that prefix (hashed collections hash the prefix into the key).
//! Contract storage is one flat key space, so two collections stay apart only if their prefixes
//! stay apart. Building a nested collection's prefix by hand from user input, for example
//! `IterableMap::new(format!("items-{account_id}"))`, breaks that: a different user can pick an
//! account id whose bytes spell another collection's prefix and read or overwrite its records.
//!
//! This module provides the alternative. A parent map derives the prefix of a nested value from
//! its own prefix and the entry's key:
//!
//! ```text
//! child_prefix = master ++ b"n" ++ sha256(borsh(key))
//! ```
//!
//! where `master` is the parent's own prefix for [`LookupMap`], and the
//! parent's base prefix followed by `b"c"` for [`IterableMap`],
//! [`UnorderedMap`] and `TreeMap`. The hash fixes the key's
//! contribution at 32 bytes, so no key can be a prefix of another, and the `b"n"` / `b"c"` tags
//! keep children apart from the parent's own records. User input never becomes a prefix.
//!
//! Create nested values through `entry(key).or_insert_nested()` on the parent. The value type
//! must implement [`NestedSdkStore`], which every store collection does, and which you implement
//! for your own structs that hold collections.
//!
//! # Example
//!
//! ```
//! use near_sdk::AccountId;
//! use near_sdk::borsh::{BorshDeserialize, BorshSerialize};
//! use near_sdk::store::nested::NestedSdkStore;
//! use near_sdk::store::key::PrefixedSha256;
//! use near_sdk::store::{IterableMap, IterableSet, LookupMap};
//!
//! // A user struct holding collections. It receives one derived prefix and hands each field a
//! // distinct one-byte tag, so the fields can never overlap.
//! #[derive(BorshSerialize, BorshDeserialize)]
//! #[borsh(crate = "near_sdk::borsh")]
//! struct Account {
//!     balances: IterableMap<AccountId, u128, PrefixedSha256>,
//!     keys: IterableSet<String, PrefixedSha256>,
//!     nonce: u64,
//! }
//!
//! impl NestedSdkStore for Account {
//!     fn new_nested(prefix: Vec<u8>) -> Self {
//!         Self {
//!             balances: IterableMap::with_hasher([prefix.as_slice(), &[0]].concat()),
//!             keys: IterableSet::with_hasher([prefix.as_slice(), &[1]].concat()),
//!             nonce: 0,
//!         }
//!     }
//! }
//!
//! let alice: AccountId = "alice.near".parse().unwrap();
//!
//! // A default collection as the nested value. `PrefixedSha256` keeps every record of the child
//! // under its derived prefix; with the default `Sha256` the value records would be bare hashes.
//! let mut notes: LookupMap<u32, IterableMap<AccountId, String, PrefixedSha256>, PrefixedSha256> =
//!     LookupMap::with_hasher(b"n");
//! notes.entry(1).or_insert_nested().insert(alice.clone(), "hello".to_string());
//! assert_eq!(notes[&1][&alice], "hello");
//!
//! // A user struct as the nested value.
//! let mut accounts: LookupMap<u32, Account, PrefixedSha256> = LookupMap::with_hasher(b"a");
//! let acct = accounts.entry(7).or_insert_nested();
//! acct.balances.insert(alice.clone(), 100);
//! acct.nonce += 1;
//! assert_eq!(accounts[&7].balances[&alice], 100);
//! ```
//!
//! # Cost
//!
//! Deriving a prefix costs one `sha256` host call when the child is created. Every record of the
//! child carries the derived prefix, which is 33 bytes longer than the parent's prefix, so each
//! nesting level adds about 33 bytes of storage per record and the matching write and read gas.
//!
//! # Depth
//!
//! Nests only one level deep - a parent collection whose values are collections or structs of
//! collections. `remove_nested` and [`ClearableStore::clear`](crate::store::ClearableStore) work on
//! that level only. Deeper nesting works, but the SDK does not clear it for you, and each extra level
//! multiplies the number of records each removal must delete.
//!
//! # Which parents can nest
//!
//! Only maps whose entries have a stable identity: [`LookupMap`],
//! [`IterableMap`], [`UnorderedMap`] and
//! `TreeMap`. [`Vector`] is not a parent: `swap_remove` reuses indices, so
//! a child derived from an index would be resurrected by a later `push`.
//!
//! # Removing nested values
//!
//! Dropping a collection flushes its cache but never deletes its records. Removing a nested
//! value from its parent therefore orphans the child's records, and because the derived prefix
//! is deterministic, inserting the same key again resurrects them while the fresh child reports
//! `len() == 0`. Always empty the child first:
//!
//! ```
//! # use near_sdk::store::key::PrefixedSha256;
//! # use near_sdk::store::{IterableMap, LookupMap};
//! # let mut notes: LookupMap<u32, IterableMap<u32, u32, PrefixedSha256>, PrefixedSha256> =
//! #     LookupMap::with_hasher(b"n");
//! # notes.entry(1).or_insert_nested().insert(0, 0);
//! if let Some(mut child) = notes.remove(&1) {
//!     child.clear();
//! }
//! ```
//!
//! Another way is to use `remove_nested`. It is available in default store collections if the
//! nested type implements [`ClearableStore`].
//!
//! ```
//! # use near_sdk::store::key::PrefixedSha256;
//! # use near_sdk::store::{IterableMap, LookupMap};
//! # let mut notes: LookupMap<u32, IterableMap<u32, u32, PrefixedSha256>, PrefixedSha256> =
//! #     LookupMap::with_hasher(b"n");
//! # notes.entry(1).or_insert_nested().insert(0, 0);
//! if notes.remove_nested(&1) {
//!     println!("removed nested note 1");
//! }
//! ```
//!
//! A nested `LazyOption` created by `or_insert_nested` starts empty,
//! also where a plain `remove` left a value under its prefix. Drop or flush the removed value
//! before creating one for the same key again, or use `remove_nested`.
//!
//! [`LookupMap`] and [`LookupSet`] have no
//! `clear`, so they do not implement [`NestedSdkStore`] or [`ClearableStore`] and cannot be
//! nested directly. Wrap them in a struct if you need one inside a map value, and remember
//! that its records can never be removed.
use borsh::BorshSerialize;

// Only the module docs link to these.
#[cfg(doc)]
use crate::store::{ClearableStore, IterableMap, LookupMap, LookupSet, UnorderedMap, Vector};

use crate::{IntoStorageKey, env};

/// Construct a collection, or a struct holding collections, from a prefix derived by its parent.
///
/// Every store collection implements this by forwarding the prefix to its `new` or `with_hasher`
/// constructor. Implement it for your own structs that hold collections: give each collection
/// field the received prefix extended by a distinct tag byte, and give plain fields their initial
/// values. See the [module docs](self) for a full example.
///
/// # Contract
///
/// Every storage key the implementation writes must start with `prefix`, and the sub-prefixes it
/// hands to its fields must be prefix-free (no sub-prefix may be a prefix of another). One
/// distinct byte per field satisfies both.
///
/// The prefix is always produced by the SDK from the parent's prefix and the entry's key. Never
/// call `new_nested` with bytes built from user input.
pub trait NestedSdkStore {
    /// Creates an empty value whose records live under `prefix`.
    fn new_nested(prefix: Vec<u8>) -> Self;
}

/// Construct a struct holding collections from a prefix derived by its parent and a parameter
/// supplied by the caller.
///
/// This is a sibling of [`NestedSdkStore`] for values that cannot be built from a prefix alone,
/// for example a struct with a field that has no sensible default. Create such values with
/// `entry(key).or_insert_nested_with_param(&param)` on the parent.
///
/// # Contract
///
/// Everything in the [`NestedSdkStore`] contract applies. In addition, `param` must only
/// initialize plain fields. Never make it part of a prefix or of any storage key: it usually
/// comes from user input, and a prefix built from it can overlap another field's records.
pub trait NestedSdkStoreWithParam {
    /// What the caller passes to build the value. May be unsized, such as `str`.
    type Param: ?Sized;

    /// Creates an empty value whose records live under `prefix`, with its plain fields initialized
    /// from `param`.
    fn new_nested_with_param(prefix: Vec<u8>, param: &Self::Param) -> Self;
}

/// Derives the prefix of a value nested under `master` at `key` with [`env::sha256_array`]:
/// `master + b"n" + sha256_array(borsh(key))`.
///
/// Parents call this from `or_insert_nested`; you only need it to recompute where a nested
/// value's records live, for example in tests or migrations. The layout is frozen: it is
/// persisted inside every nested collection.
///
/// # Example
///
/// ```
/// use near_sdk::store::nested::nested_prefix_sha256;
/// use near_sdk::{borsh, env};
///
/// let expected = [b"p".as_slice(), b"n", &env::sha256_array(&borsh::to_vec(&7u32).unwrap())].concat();
/// assert_eq!(nested_prefix_sha256(b"p", &7u32), expected);
/// ```
pub fn nested_prefix_sha256<P: IntoStorageKey, K: BorshSerialize>(master: P, key: &K) -> Vec<u8> {
    _nested_prefix_sha256_inlined(
        &master.into_storage_key(),
        &borsh::to_vec(key).unwrap_or_else(|_| env::abort()),
    )
}

/// Derives the prefix of a value nested under `master` at `key` with [`env::keccak256_array`]:
/// `master + b"n" + keccak256_array(borsh(key))`.
///
/// Parents call this from `or_insert_nested`; you only need it to recompute where a nested
/// value's records live, for example in tests or migrations. The layout is frozen: it is
/// persisted inside every nested collection.
///
/// # Example
///
/// ```
/// use near_sdk::store::nested::nested_prefix_keccak256;
/// use near_sdk::{borsh, env};
///
/// let expected = [b"p".as_slice(), b"n", &env::keccak256_array(&borsh::to_vec(&7u32).unwrap())].concat();
/// assert_eq!(nested_prefix_keccak256(b"p", &7u32), expected);
/// ```
pub fn nested_prefix_keccak256<P: IntoStorageKey, K: BorshSerialize>(
    master: P,
    key: &K,
) -> Vec<u8> {
    _nested_prefix_keccak256_inlined(
        &master.into_storage_key(),
        &borsh::to_vec(key).unwrap_or_else(|_| env::abort()),
    )
}

#[inline]
pub(crate) fn _nested_prefix_sha256_inlined(master_bytes: &[u8], key_bytes: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(master_bytes.len() + 33);
    out.extend(master_bytes);
    out.push(b'n');
    out.extend_from_slice(&env::sha256_array(key_bytes));
    out
}

#[inline]
pub(crate) fn _nested_prefix_keccak256_inlined(master_bytes: &[u8], key_bytes: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(master_bytes.len() + 33);
    out.extend(master_bytes);
    out.push(b'n');
    out.extend_from_slice(&env::keccak256_array(key_bytes));
    out
}

#[inline]
// internal method for replacing the last byte in `value_prefix` with `replace` to produce `Vec<u8>`.
// mostly used in `Entry` impls
pub(crate) fn prefix_replace_last_with(value_prefix: &[u8], replace: u8) -> Vec<u8> {
    let mut child_prefix = value_prefix[..value_prefix.len() - 1].to_vec();
    child_prefix.push(replace);
    child_prefix
}

#[cfg(test)]
mod test {
    use borsh::{BorshDeserialize, BorshSerialize};
    use near_account_id::AccountId;

    use crate::{
        env,
        store::{
            IterableMap,
            key::{NestableToKey, PrefixedKeccak256, PrefixedSha256},
        },
        test_utils::VMContextBuilder,
        testing_env,
    };

    type Hasher = fn(&[u8]) -> [u8; 32];

    fn reload<T: BorshSerialize + BorshDeserialize>(value: T) -> T {
        let state = borsh::to_vec(&value).unwrap();
        drop(value);
        borsh::from_slice(&state).unwrap()
    }

    /// Storage key of slot `index` in the keys `Vector` of an `IterableMap` with `prefix`.
    fn iterable_map_vector_slot(prefix: &[u8], index: u32) -> Vec<u8> {
        [prefix, b"v", &index.to_le_bytes()].concat()
    }

    /// Prefix of a value nested under `master` at `key`: `master ++ b"n" ++ hash(borsh(key))`
    fn child_prefix<K: BorshSerialize>(prefix: &[u8], key: &K, hasher: Hasher) -> Vec<u8> {
        [prefix, b"n", hasher(&borsh::to_vec(key).unwrap()).as_ref()].concat()
    }

    /// Storage key of the value record for `key` in an `IterableMap<K, V, H>` with a prefixed hasher
    /// and `prefix`: `prefix ++ b"b" ++ hash(borsh(key))`
    fn iterable_map_value_key<K: BorshSerialize>(
        prefix: &[u8],
        key: &K,
        hasher: Hasher,
    ) -> Vec<u8> {
        [prefix, b"m", hasher(&borsh::to_vec(key).unwrap()).as_ref()].concat()
    }

    /// Nests, reads back and removes with `H` as the hasher of both parent and the children
    fn iterable_map_parent_or_insert_nested_retrieval_and_removal<H: NestableToKey>(
        hasher: Hasher,
    ) {
        let alice: AccountId = "alice.near".parse().unwrap();
        let bob: AccountId = "bob.near".parse().unwrap();
        testing_env!(VMContextBuilder::new().build());

        let mut outer: IterableMap<AccountId, IterableMap<u8, Vec<i32>, H>, H> =
            IterableMap::with_hasher(b"o");
        outer.entry(alice.clone()).or_insert_nested().insert(0, vec![1]);
        outer.entry(bob.clone()).or_insert_nested().insert(0, vec![2]);
        // Second call for an existing key returns the same nested map.
        outer.entry(alice.clone()).or_insert_nested().insert(1, vec![3]);
        let mut outer = reload(outer);

        assert_eq!(outer.len(), 2);
        assert_eq!(outer[&alice][&0], vec![1]);
        assert_eq!(outer[&alice][&1], vec![3]);
        assert_eq!(outer[&alice].len(), 2);
        assert_eq!(outer[&bob][&0], vec![2]);
        assert_eq!(outer[&bob].len(), 1);

        // For an `IterableMap` parent the master is its values map prefix: `o` ++ `c`.
        let alice_prefix = child_prefix(b"oc", &alice, hasher);
        let bob_prefix = child_prefix(b"oc", &bob, hasher);
        assert_ne!(alice_prefix, bob_prefix);
        // The SDK's own derivation agress with the hand-computed layout.
        assert_eq!(H::nested_prefix(b"oc".to_vec(), &alice), alice_prefix);
        assert_eq!(H::nested_prefix(b"oc".to_vec(), &bob), bob_prefix);

        assert!(env::storage_has_key(&iterable_map_vector_slot(&alice_prefix, 0)));
        assert!(env::storage_has_key(&iterable_map_vector_slot(&alice_prefix, 1)));
        assert!(env::storage_has_key(&iterable_map_vector_slot(&bob_prefix, 0)));
        // Nested records never collide with the parent's own value records.
        assert!(env::storage_has_key(&iterable_map_value_key(b"o", &alice, hasher)));
        // Nested records never collide with each other's value records.
        assert!(env::storage_has_key(&iterable_map_value_key(&alice_prefix, &0u8, hasher)));
        assert!(env::storage_has_key(&iterable_map_value_key(&alice_prefix, &1u8, hasher)));
        assert!(env::storage_has_key(&iterable_map_value_key(&bob_prefix, &0u8, hasher)));

        outer.remove_nested(&alice);
        let outer = reload(outer);

        assert_eq!(outer.len(), 1);
        assert!(outer.get(&alice).is_none());
        assert!(!env::storage_has_key(&iterable_map_vector_slot(&alice_prefix, 0)));
        assert!(!env::storage_has_key(&iterable_map_vector_slot(&alice_prefix, 1)));
        assert!(!env::storage_has_key(&iterable_map_value_key(b"o", &alice, hasher)));
        assert_eq!(outer[&bob][&0], vec![2]);
        // Nested records are also cleaned
        assert!(!env::storage_has_key(&iterable_map_value_key(&alice_prefix, &0u8, hasher)));
        assert!(!env::storage_has_key(&iterable_map_value_key(&alice_prefix, &1u8, hasher)));
    }

    #[test]
    fn iterable_map_parent_or_insert_nested_retrieval_and_removal_sha256() {
        iterable_map_parent_or_insert_nested_retrieval_and_removal::<PrefixedSha256>(|bytes| {
            env::sha256_array(bytes)
        });
    }

    #[test]
    fn iterable_map_parent_or_insert_nested_retrieval_and_removal_keccak256() {
        iterable_map_parent_or_insert_nested_retrieval_and_removal::<PrefixedKeccak256>(|bytes| {
            env::keccak256_array(bytes)
        });
    }
}
