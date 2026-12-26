//! Emptying a collection so that it can be removed from its parent.
//!
//! Dropping a collection flushes its cache but never deletes its records. A nested value that is
//! removed from its parent with a plain `remove` therefore leaves every record it owned behind,
//! and because nested prefixes are derived deterministically, the next value created under the
//! same key finds them again. [`ClearableStore`] gives parents a way to empty the child first.
//! Use the parent's `remove_nested` instead of `remove` for values that implement it.

/// A collection, or a struct holding collections, that can delete every record it owns.
///
/// Every store collection that can enumerate its records implements this by forwarding to its
/// own `clear`. [`LookupMap`](crate::store::LookupMap) and [`LookupSet`](crate::store::LookupSet)
/// do not, because their keys are not persisted and their records can never be listed.
///
/// Implement it for your own structs that hold collections by clearing every collection field.
/// A struct with a `LookupMap` field cannot implement it honestly and must not pretend to.
///
/// # Contract
///
/// [`clear`](ClearableStore::clear) only schedules the deletion of every record this value wrote to
/// storage. Like any other change to a store collection, the deletions reach storage when the value
/// is flushed or dropped. Until then the old records are still in storage, so drop or flush the
/// cleared value before the same key is created again with `or_insert_nested`. Otherwise the new
/// value reads old records back, and the late deletions then remove records the new value relies on.
///
/// The parent's `remove_nested` drops the value before it returns, so it is always safe. The order
/// matters only when you call `clear` yourself:
///
/// ```
/// use near_sdk::store::key::PrefixedSha256;
/// use near_sdk::store::{IterableSet, LookupMap};
///
/// let mut sets: LookupMap<u32, IterableSet<u32, PrefixedSha256>, PrefixedSha256> =
///     LookupMap::with_hasher(b"s");
/// let set = sets.entry(1).or_insert_nested();
/// set.insert(10);
/// set.flush(); // now inserted value is in storage
///
/// let mut old = sets.remove(&1).unwrap();
/// old.clear();
/// // The deletions reach storage here. Without this line the `set` created below would still
/// // find `10` in storage.
/// drop(old);
///
/// let fresh = sets.entry(1).or_insert_nested();
/// assert!(!fresh.contains(&10));
/// ```
///
/// The store collections clear only one level - their own record. They do not look inside their
/// value. For instance, `IterableMap` with nested `IterableSet` deletes the map's records and drops
/// each set. Dropping a set flushes it but does not delete its contents, so the set's records stay
/// in storage and come back under the same derived prefix. For this reason, nesting more than one level
/// below a parent is not recommended. If you really-really need it, hold the inner collections in a
/// struct and implement [`ClearableStore`] for the struct so that it empties each inner collection before
/// clearing its own records.
///
/// # Cost
///
/// `clear` removes records one by one, roughly 125 Ggas each including trie access. A value with
/// close to or more than a thousand records does not fit in one transaction; clear it in batches
/// before removing it from the parent.
///
/// # Example
///
/// ```
/// use near_sdk::borsh::{BorshDeserialize, BorshSerialize};
/// use near_sdk::store::clearable::ClearableStore;
/// use near_sdk::store::nested::NestedSdkStore;
/// use near_sdk::store::key::PrefixedSha256;
/// use near_sdk::store::{IterableMap, IterableSet, LookupMap};
///
/// #[derive(BorshSerialize, BorshDeserialize)]
/// #[borsh(crate = "near_sdk::borsh")]
/// struct Account {
///     balances: IterableMap<String, u128, PrefixedSha256>,
///     keys: IterableSet<String, PrefixedSha256>,
///     nonce: u64,
/// }
///
/// impl NestedSdkStore for Account {
///     fn new_nested(prefix: Vec<u8>) -> Self {
///         Self {
///             balances: IterableMap::with_hasher([prefix.as_slice(), &[0]].concat()),
///             keys: IterableSet::with_hasher([prefix.as_slice(), &[1]].concat()),
///             nonce: 0,
///         }
///     }
/// }
///
/// impl ClearableStore for Account {
///     fn clear(&mut self) {
///         self.balances.clear();
///         self.keys.clear();
///     }
/// }
///
/// let mut accounts: LookupMap<u32, Account, PrefixedSha256> = LookupMap::with_hasher(b"a");
/// accounts.entry(7).or_insert_nested().balances.insert("alice".to_string(), 10);
/// assert!(accounts.remove_nested(&7));
/// // The derived prefix is reused, and the new value starts empty.
/// assert_eq!(accounts.entry(7).or_insert_nested().balances.len(), 0);
/// ```
pub trait ClearableStore {
    /// Deletes every record this value owns, leaving it empty and reusable.
    fn clear(&mut self);
}
