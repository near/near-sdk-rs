//! `#[private]` would abort every external call, which has no predecessor.

use near_sdk::near;

#[derive(Default)]
#[near(contract_state)]
struct Wallet {}

#[near]
impl Wallet {
    #[private]
    pub fn __external_call(&mut self) {}
}

fn main() {}
