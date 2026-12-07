//! `#[init]` would refuse every external call after the first.

use near_sdk::{PanicOnDefault, near};

#[near(contract_state)]
#[derive(PanicOnDefault)]
struct Wallet {}

#[near]
impl Wallet {
    #[init]
    pub fn __external_call() -> Self {
        Self {}
    }
}

fn main() {}
