//! The runtime fails a function call to `__external_call`, so a trait can't declare it.

use near_sdk::ext_contract;

#[ext_contract(ext_wallet)]
trait Wallet {
    fn __external_call(&mut self, payload: Vec<u8>);
}

fn main() {}
