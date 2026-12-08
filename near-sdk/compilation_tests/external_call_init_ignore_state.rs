//! `#[init(ignore_state)]` would reset the state on every external call.

use near_sdk::{PanicOnDefault, near};

#[near(contract_state)]
#[derive(PanicOnDefault)]
struct Wallet {}

#[near]
impl Wallet {
    #[init(ignore_state)]
    pub fn __external_call() -> Self {
        Self {}
    }
}

fn main() {}
