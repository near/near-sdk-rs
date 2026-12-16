//! A contract whose fields write to the root state key `STATE` when the state
//! is dropped.

use near_sdk::store::LookupMap;
use near_sdk::{PanicOnDefault, borsh, env, near};

/// Stands in for any state field whose teardown writes to storage. Writes only if set.
#[near(serializers = [borsh])]
pub struct WritesOnDrop(bool);

impl Drop for WritesOnDrop {
    fn drop(&mut self) {
        if self.0 {
            env::storage_write(b"STATE", b"overwritten");
        }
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
    /// With `writes_on_drop` unset, the map is the only field that writes to the state key.
    #[init]
    pub fn new(writes_on_drop: bool) -> Self {
        let mut map = LookupMap::new(b"S");
        // Prefix `S` and the key `TATE` make the storage key `STATE`.
        map.insert(u32::from_le_bytes(*b"TATE"), 0);
        Self { map, writes_on_drop: WritesOnDrop(writes_on_drop), calls: 0 }
    }

    /// Returns the Borsh serialization of the state it leaves.
    pub fn call(&mut self) -> Vec<u8> {
        self.calls += 1;
        // Not `insert`: it would read the root state as the previous value and fail to
        // deserialize it.
        self.map.set(u32::from_le_bytes(*b"TATE"), Some(self.calls));
        // An entry at any other key is still flushed.
        self.map.set(0, Some(self.calls));
        borsh::to_vec(self).unwrap()
    }

    /// Fails after the map has a write to the state key pending.
    #[handle_result]
    pub fn try_call(&mut self) -> Result<(), String> {
        self.call();
        Err("failed".to_string())
    }
}
