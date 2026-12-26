//! Method names that would replace a toolchain symbol or the Wasm's `memory` export.

use near_sdk::near;

#[derive(Default)]
#[near(contract_state)]
struct Raffle {
    round: u64,
}

#[near]
impl Raffle {
    pub fn round(&self) -> u64 {
        self.round
    }

    pub fn __round(&self) -> u64 {
        self.round
    }

    #[allow_toolchain_symbol]
    pub fn memory(&self) -> u64 {
        self.round
    }
}

fn main() {}
