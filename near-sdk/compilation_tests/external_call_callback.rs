//! An external call has no promise results to read.

use near_sdk::near;

#[derive(Default)]
#[near(contract_state)]
struct Wallet {}

#[near]
impl Wallet {
    pub fn __external_call(&mut self, #[callback_unwrap] value: u64) {
        let _ = value;
    }
}

fn main() {}
