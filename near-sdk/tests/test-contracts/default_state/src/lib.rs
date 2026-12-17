//! A contract with no `#[init]` whose `Default` leaves every caching `store` type
//! with a pending write, plus a field that writes to storage whenever it is dropped.
//!
//! The `store` sets are left out: their `insert` writes to storage right away.

#![allow(deprecated)]

use near_sdk::store::{IterableMap, Lazy, LazyOption, LookupMap, TreeMap, UnorderedMap, Vector};
use near_sdk::{env, near};
use std::cell::RefCell;

/// Stands in for any state field whose teardown writes to storage.
#[near(serializers = [borsh])]
pub struct WritesOnDrop;

impl Drop for WritesOnDrop {
    fn drop(&mut self) {
        env::storage_write(b"dropped", b"");
    }
}

#[near(contract_state)]
pub struct DefaultState {
    lazy: Lazy<u64>,
    lazy_option: LazyOption<u64>,
    vector: Vector<u64>,
    lookup_map: LookupMap<u64, u64>,
    iterable_map: IterableMap<u64, u64>,
    unordered_map: UnorderedMap<u64, u64>,
    tree_map: TreeMap<u64, u64>,
    /// Written by a `&self` method.
    interior: RefCell<LookupMap<u64, u64>>,
    writes_on_drop: WritesOnDrop,
}

impl Default for DefaultState {
    fn default() -> Self {
        let mut state = Self {
            lazy: Lazy::new(b"a", 1),
            lazy_option: LazyOption::new(b"b", Some(1)),
            vector: Vector::new(b"c"),
            lookup_map: LookupMap::new(b"d"),
            iterable_map: IterableMap::new(b"f"),
            unordered_map: UnorderedMap::new(b"h"),
            tree_map: TreeMap::new(b"j"),
            interior: RefCell::new(LookupMap::new(b"k")),
            writes_on_drop: WritesOnDrop,
        };
        state.vector.push(1);
        state.lookup_map.insert(0, 1);
        state.iterable_map.insert(0, 1);
        state.unordered_map.insert(0, 1);
        state.tree_map.insert(0, 1);
        state
    }
}

#[near]
impl DefaultState {
    /// Reads one seeded value back from every field.
    pub fn sum(&self) -> u64 {
        *self.lazy
            + self.lazy_option.get().unwrap()
            + self.vector[0]
            + self.lookup_map[&0]
            + self.iterable_map[&0]
            + self.unordered_map[&0]
            + self.tree_map[&0]
    }

    pub fn touch(&self) {}

    #[handle_result]
    pub fn try_sum(&self) -> Result<u64, String> {
        Ok(self.sum())
    }

    pub fn set(&mut self, value: u64) {
        *self.lazy = value;
    }

    /// Leaves a write pending that only dropping the state makes.
    pub fn poke(&self, value: u64) {
        self.interior.borrow_mut().insert(0, value);
    }

    pub fn peek(&self) -> Option<u64> {
        self.interior.borrow().get(&0).copied()
    }

    /// The argument has the name of the wrapper's own binding for a default-built state.
    pub fn echo(&self, __near_default_state: u64) -> u64 {
        __near_default_state
    }

    /// Returns whether `value` is new. Only the contract can call a `#[private]` method, in a
    /// transaction, so it is never a view call.
    #[private]
    pub fn record(&self, value: u64) -> bool {
        self.interior.borrow_mut().insert(value, 0).is_none()
    }
}
