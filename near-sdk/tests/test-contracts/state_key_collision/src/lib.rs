//! A contract whose fields write to the root state key `STATE` when the state
//! is dropped.

use near_sdk::store::LookupMap;
use near_sdk::{PanicOnDefault, Promise, borsh, env, near};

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

    /// Returns the map, with a write to the state key pending in it. The wrapper drops the
    /// returned map, not the state.
    #[result_serializer(borsh)]
    pub fn take_map(&mut self) -> LookupMap<u32, u64> {
        self.calls += 1;
        let mut map = std::mem::replace(&mut self.map, LookupMap::new(b"N"));
        map.set(u32::from_le_bytes(*b"TATE"), Some(self.calls));
        map
    }

    #[handle_result]
    #[result_serializer(borsh)]
    pub fn try_take_map(&mut self) -> Result<LookupMap<u32, u64>, String> {
        Ok(self.take_map())
    }

    /// Returns a promise whose result is `calls`, read after this call has written the state.
    pub fn call_then_calls(&mut self) -> Promise {
        self.calls += 1;
        Self::ext(env::current_account_id()).calls()
    }

    #[handle_result]
    pub fn try_call_then_calls(&mut self) -> Result<Promise, String> {
        Ok(self.call_then_calls())
    }

    /// Returns a reference into the state, which the wrapper lets go of before it writes
    /// the state.
    pub fn call_ref(&mut self) -> &u64 {
        self.calls += 1;
        &self.calls
    }

    #[handle_result]
    pub fn try_call_ref(&mut self) -> Result<&u64, String> {
        Ok(self.call_ref())
    }

    pub fn calls(&self) -> u64 {
        self.calls
    }
}
