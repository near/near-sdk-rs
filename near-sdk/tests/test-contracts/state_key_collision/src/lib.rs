//! A contract whose fields write to the root state key `STATE` when the state
//! is dropped.

use near_sdk::store::LookupMap;
use near_sdk::{PanicOnDefault, borsh, env, near};

/// Stands in for any state field whose teardown writes to storage.
#[near(serializers = [borsh])]
pub struct WritesOnDrop;

impl Drop for WritesOnDrop {
    fn drop(&mut self) {
        env::storage_write(b"STATE", b"overwritten");
    }
}

#[near(contract_state)]
#[derive(PanicOnDefault)]
pub struct Contract {
    map: LookupMap<u32, u64>,
    writes_on_drop: WritesOnDrop,
    calls: u64,
}

#[near]
impl Contract {
    #[init]
    pub fn new() -> Self {
        let mut state = Self { map: LookupMap::new(b"S"), writes_on_drop: WritesOnDrop, calls: 0 };
        state.insert_at_state_key();
        state
    }

    /// Returns the Borsh serialization of the state it leaves.
    pub fn call(&mut self) -> Vec<u8> {
        self.calls += 1;
        self.insert_at_state_key();
        borsh::to_vec(self).unwrap()
    }
}

impl Contract {
    /// Prefix `S` and the key `TATE` make the storage key `STATE`. (`insert` would first
    /// read the root state as the previous value and fail to deserialize it.)
    fn insert_at_state_key(&mut self) {
        self.map.set(u32::from_le_bytes(*b"TATE"), Some(self.calls));
    }
}
