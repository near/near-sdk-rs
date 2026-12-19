use near_sdk::near;
use near_sdk::store::{Lazy, LookupMap};
use std::cell::RefCell;

#[near(contract_state)]
pub struct DefaultState {
    lazy: Lazy<u64>,
    seen: RefCell<LookupMap<u64, ()>>,
}

impl Default for DefaultState {
    fn default() -> Self {
        Self { lazy: Lazy::new(b"a", 7), seen: RefCell::new(LookupMap::new(b"b")) }
    }
}

#[near]
impl DefaultState {
    pub fn get(&self) -> u64 {
        *self.lazy
    }

    pub fn echo(&self, contract: u64) -> u64 {
        contract
    }

    /// Returns whether `value` is new.
    #[private]
    pub fn record(&self, value: u64) -> bool {
        self.seen.borrow_mut().insert(value, ()).is_none()
    }
}
