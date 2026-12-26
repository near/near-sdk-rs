//! `ContractExt` has no method for `__external_call`, which a function call can't reach.

use near_sdk::{env, near};

#[derive(Default)]
#[near(contract_state)]
struct Wallet {}

#[near]
impl Wallet {
    pub fn __external_call(&mut self) {}

    pub fn forward(&mut self) {
        Self::ext(env::current_account_id()).__external_call();
    }
}

fn main() {}
