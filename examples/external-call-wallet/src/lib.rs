//! A wallet that takes external contract calls (NEP-667). The `__external_call` method is the
//! example from the `#[near]` docs.

use near_sdk::{AccountId, NearToken, PanicOnDefault, Promise, env, near, require};

/// Nonces are block heights times this, as for access keys.
const NONCE_MULTIPLIER: u64 = 1_000_000;

/// What the key holder signs.
#[near(serializers = [borsh])]
pub struct Request {
    chain_id: String,
    wallet_id: AccountId,
    nonce: u64,
    expires_at: u64,
    receiver_id: AccountId,
    amount: NearToken,
}

#[near(contract_state)]
#[derive(PanicOnDefault)]
pub struct Wallet {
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

    /// The highest nonce used so far, or the floor the first call set.
    pub fn nonce(&self) -> Option<u64> {
        self.nonce
    }

    pub fn __external_call(
        &mut self,
        #[serializer(borsh)] request: Vec<u8>,
        #[serializer(borsh)] signature: [u8; 64],
    ) -> Option<Promise> {
        require!(env::ed25519_verify(&signature, &request, &self.public_key), "bad signature");
        let request: Request = near_sdk::borsh::from_slice(&request)
            .unwrap_or_else(|_| env::panic_str("malformed request"));
        require!(request.chain_id == env::chain_id(), "wrong chain");
        require!(request.wallet_id == env::current_account_id(), "wrong wallet");
        require!(env::block_timestamp() < request.expires_at, "request expired");
        let height = env::block_height();
        let Some(stored) = self.nonce else {
            self.nonce = Some(height * NONCE_MULTIPLIER);
            return None;
        };
        require!(request.nonce > stored, "nonce too low");
        require!(request.nonce < (height + 1) * NONCE_MULTIPLIER, "nonce too high");
        self.nonce = Some(request.nonce);
        Some(Promise::new(request.receiver_id).transfer(request.amount))
    }
}
