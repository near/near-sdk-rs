//! A contract state with no Borsh impl has no state to read or write. The generated
//! `ContractState` impl must not require one.

use near_sdk::near;

#[near(contract_state, serializers = [json])]
struct Contract {}

#[near]
impl Contract {
    pub fn anything() {}
}

fn main() {}
