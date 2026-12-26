//! `#[allow_toolchain_symbol]` keeps a reserved method name, and `#[cfg]` applies to the check.

use near_sdk::near;

#[derive(Default)]
#[near(contract_state)]
struct Raffle {
    round: u64,
}

#[near]
impl Raffle {
    #[allow_toolchain_symbol]
    pub fn round(&self) -> u64 {
        self.round
    }

    #[cfg(any())]
    pub fn log(&self) {}
}

fn main() {}
