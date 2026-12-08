//! A non-`pub` `__external_call` would not be exported.

use near_sdk::near;

#[derive(Default)]
#[near(contract_state)]
struct Wallet {}

#[near]
impl Wallet {
    fn __external_call(&mut self) {}
}

fn main() {}
