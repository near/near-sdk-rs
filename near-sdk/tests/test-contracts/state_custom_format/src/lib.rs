//! A contract with a hand-written `ContractState` impl that stores the root state in
//! its own format: a version byte, then the Borsh serialization of the state.

use near_sdk::state::ContractState;
use near_sdk::{borsh, env, near, near_bindgen};

const VERSION: u8 = 99;

#[near_bindgen]
#[near(serializers = [borsh])]
#[derive(Default)]
pub struct Contract {
    calls: u32,
}

impl ContractState for Contract {
    fn state_read() -> Option<Self> {
        env::storage_read(Self::state_key()).map(|data| {
            let (version, state): (u8, Self) = borsh::from_slice(&data)
                .unwrap_or_else(|_| env::panic_str("Cannot deserialize the versioned state."));
            assert_eq!(version, VERSION, "unknown state version");
            state
        })
    }

    fn state_write(&self) -> bool {
        let data = borsh::to_vec(&(VERSION, self)).unwrap();
        env::storage_write(Self::state_key(), &data)
    }
}

#[near]
impl Contract {
    pub fn call(&mut self) -> u32 {
        self.calls += 1;
        self.calls
    }

    pub fn calls(&self) -> u32 {
        self.calls
    }
}
