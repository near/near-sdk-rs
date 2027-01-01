//! A post-quantum wallet that takes external contract calls (NEP-667). The `__external_call`
//! method is the example from the `#[near]` docs.

use near_sdk::{
    AccountId, CurveType, NearToken, PanicOnDefault, Promise, PublicKey, env, near, require,
};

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
    /// The raw ML-DSA-65 key, as `env::ml_dsa_verify` takes it.
    public_key: [u8; 1952],
    /// `None` until the first call, which only sets the floor.
    nonce: Option<u64>,
}

#[near]
impl Wallet {
    #[init]
    pub fn new(public_key: PublicKey) -> Self {
        require!(public_key.curve_type() == CurveType::MLDSA65, "not an ml-dsa-65 key");
        // The first byte is the curve type.
        let public_key = public_key.as_bytes()[1..].try_into().unwrap_or_else(|_| env::abort());
        Self { public_key, nonce: None }
    }

    /// The highest nonce used so far, or the floor the first call set.
    pub fn nonce(&self) -> Option<u64> {
        self.nonce
    }

    pub fn __external_call(
        &mut self,
        #[serializer(borsh)] request: Vec<u8>,
        #[serializer(borsh)] signature: [u8; 3309],
    ) -> Option<Promise> {
        require!(env::ml_dsa_verify(&signature, &request, &self.public_key), "bad signature");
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[should_panic(expected = "not an ml-dsa-65 key")]
    fn refuses_an_ed25519_key() {
        Wallet::new("ed25519:6E8sCci9badyRkXb3JoRpBj5p8C6Tw41ELDZoiihKEtp".parse().unwrap());
    }
}
