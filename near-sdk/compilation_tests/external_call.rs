//! A contract takes external contract calls (NEP-667) by exporting `__external_call`.

use near_sdk::{Gas, PanicOnDefault, Promise, env, ext_contract, near, require};

#[ext_contract(ext_counter)]
trait Counter {
    fn increment(&mut self);
}

#[near(contract_state)]
#[derive(PanicOnDefault)]
struct Wallet {
    public_key: [u8; 32],
    nonce: u64,
}

#[near]
impl Wallet {
    #[init]
    pub fn new(public_key: [u8; 32]) -> Self {
        Self { public_key, nonce: 0 }
    }

    pub fn __external_call(
        &mut self,
        #[serializer(borsh)] nonce: u64,
        #[serializer(borsh)] signature: [u8; 64],
    ) -> Promise {
        let message = near_sdk::borsh::to_vec(&(env::current_account_id(), nonce)).unwrap();
        require!(env::ed25519_verify(&signature, message, &self.public_key), "bad signature");
        require!(nonce > self.nonce, "nonce already used");
        self.nonce = nonce;
        ext_counter::ext(env::current_account_id()).with_static_gas(Gas::from_tgas(5)).increment()
    }
}

fn main() {}
