//! A contract takes external contract calls (NEP-667) by exporting `__external_call`.

use near_sdk::{Gas, PanicOnDefault, Promise, env, ext_contract, near, require};

/// Nonces are block heights times this, as for access keys.
const NONCE_MULTIPLIER: u64 = 1_000_000;

#[ext_contract(ext_counter)]
trait Counter {
    fn increment(&mut self);
}

#[near(contract_state)]
#[derive(PanicOnDefault)]
struct Wallet {
    public_key: [u8; 32],
    /// `None` until the first call, which only sets the floor.
    nonce: Option<u64>,
}

#[near]
impl Wallet {
    #[init]
    pub fn new(public_key: [u8; 32]) -> Self {
        Self { public_key, nonce: None }
    }

    pub fn __external_call(
        &mut self,
        #[serializer(borsh)] nonce: u64,
        #[serializer(borsh)] signature: [u8; 64],
    ) -> Option<Promise> {
        let message = near_sdk::borsh::to_vec(&(env::current_account_id(), nonce)).unwrap();
        require!(env::ed25519_verify(&signature, message, &self.public_key), "bad signature");
        let height = env::block_height();
        let Some(stored) = self.nonce else {
            self.nonce = Some(height * NONCE_MULTIPLIER);
            return None;
        };
        require!(nonce > stored, "nonce too low");
        require!(nonce < (height + 1) * NONCE_MULTIPLIER, "nonce too high");
        self.nonce = Some(nonce);
        Some(
            ext_counter::ext(env::current_account_id())
                .with_static_gas(Gas::from_tgas(5))
                .increment(),
        )
    }
}

fn main() {}
