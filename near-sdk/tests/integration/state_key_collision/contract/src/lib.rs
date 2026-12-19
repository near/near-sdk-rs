use near_sdk::store::LookupMap;
use near_sdk::{PanicOnDefault, near};

#[near(contract_state)]
#[derive(PanicOnDefault)]
pub struct Contract {
    map: LookupMap<u32, u64>,
}

#[near]
impl Contract {
    #[init]
    pub fn new() -> Self {
        let mut map = LookupMap::new(b"S");
        // Prefix `S` and the key `TATE` make the storage key `STATE`.
        map.set(u32::from_le_bytes(*b"TATE"), Some(0));
        Self { map }
    }

    /// Returns the map, which still has a write to `STATE` pending.
    #[result_serializer(borsh)]
    pub fn take_map(&mut self) -> LookupMap<u32, u64> {
        let mut map = std::mem::replace(&mut self.map, LookupMap::new(b"N"));
        map.set(u32::from_le_bytes(*b"TATE"), Some(1));
        map
    }

    #[handle_result]
    #[result_serializer(borsh)]
    pub fn try_take_map(&mut self) -> Result<LookupMap<u32, u64>, String> {
        Ok(self.take_map())
    }
}
