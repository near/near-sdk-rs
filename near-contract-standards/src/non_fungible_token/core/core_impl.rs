use std::{collections::HashMap, ops::Deref};

use near_sdk::{
    AccountId, BorshStorageKey, Gas, IntoStorageKey, PromiseOrValue, StorageUsage,
    assert_one_yocto,
    borsh::{self, BorshSerialize},
    collections::{LookupMap, TreeMap, UnorderedSet},
    env,
    json_types::Base64VecU8,
    near, require, serde_json,
};

use crate::non_fungible_token::{
    core::{NonFungibleTokenCore, receiver::ext_nft_receiver, resolver::ext_nft_resolver},
    events::{NftMint, NftTransfer},
    metadata::TokenMetadata,
    token::{Token, TokenId},
    utils::{refund_approved_account_ids, refund_deposit_to_account},
};

use super::resolver::NonFungibleTokenResolver;

// `nft_transfer_call` reserves this for `nft_resolve_transfer`, plus an amount for each byte
// of the token id. It covers a return at both limits below, with a NEAR-implicit receiver.
const GAS_FOR_RESOLVE_TRANSFER: Gas = Gas::from_tgas(17);
const GAS_FOR_RESOLVE_TRANSFER_PER_TOKEN_ID_BYTE: Gas = Gas::from_ggas(25);

pub(crate) const MAX_APPROVALS_PER_TOKEN: usize = 32;
const MAX_TOKEN_ID_LEN: usize = 256;

/// Implementation of the non-fungible token standard.
/// Allows to include NEP-171 compatible token to any contract.
/// There are next traits that any contract may implement:
///     - NonFungibleTokenCore -- interface with nft_transfer methods. NonFungibleToken provides methods for it.
///     - NonFungibleTokenApproval -- interface with nft_approve methods. NonFungibleToken provides methods for it.
///     - NonFungibleTokenEnumeration -- interface for getting lists of tokens. NonFungibleToken provides methods for it.
///     - NonFungibleTokenMetadata -- return metadata for the token in NEP-177, up to contract to implement.
///
/// For example usage, see examples/non-fungible-token/src/lib.rs.
///
/// `nft_transfer_call` reserves 17 Tgas and 25 Ggas for each byte of the token id for
/// `nft_resolve_transfer`. A token has at most 32 approved accounts, and a token id at most
/// 256 bytes.
#[near]
pub struct NonFungibleToken {
    // owner of contract
    pub owner_id: AccountId,

    // The storage size in bytes for each new token
    pub extra_storage_in_bytes_per_token: StorageUsage,

    // always required
    pub owner_by_id: TreeMap<TokenId, AccountId>,

    // required by metadata extension
    pub token_metadata_by_id: Option<LookupMap<TokenId, TokenMetadata>>,

    // required by enumeration extension
    pub tokens_per_owner: Option<LookupMap<AccountId, UnorderedSet<TokenId>>>,

    // required by approval extension
    pub approvals_by_id: Option<LookupMap<TokenId, HashMap<AccountId, u64>>>,
    pub next_approval_id_by_id: Option<LookupMap<TokenId, u64>>,
}

#[derive(BorshStorageKey, BorshSerialize)]
#[borsh(crate = "near_sdk::borsh")]
pub enum StorageKey {
    TokensPerOwner { account_hash: Vec<u8> },
}

// The prefix depends on `tokens_per_owner`, which Borsh serializes as its own prefix, so the
// `NonFungibleToken`s of one contract don't share an owner's set.
fn new_owner_tokens(
    tokens_per_owner: &LookupMap<AccountId, UnorderedSet<TokenId>>,
    owner_id: &AccountId,
) -> UnorderedSet<TokenId> {
    let key = borsh::to_vec(&(tokens_per_owner, owner_id))
        .unwrap_or_else(|_| env::panic_str("Cannot serialize the tokens per owner key"));
    UnorderedSet::new(StorageKey::TokensPerOwner { account_hash: env::sha256(&key) })
}

impl NonFungibleToken {
    pub fn new<Q, R, S, T>(
        owner_by_id_prefix: Q,
        owner_id: AccountId,
        token_metadata_prefix: Option<R>,
        enumeration_prefix: Option<S>,
        approval_prefix: Option<T>,
    ) -> Self
    where
        Q: IntoStorageKey,
        R: IntoStorageKey,
        S: IntoStorageKey,
        T: IntoStorageKey,
    {
        let (approvals_by_id, next_approval_id_by_id) = if let Some(prefix) = approval_prefix {
            let prefix: Vec<u8> = prefix.into_storage_key();
            (
                Some(LookupMap::new(prefix.clone())),
                Some(LookupMap::new([prefix, "n".into()].concat())),
            )
        } else {
            (None, None)
        };

        let mut this = Self {
            owner_id,
            extra_storage_in_bytes_per_token: 0,
            owner_by_id: TreeMap::new(owner_by_id_prefix),
            token_metadata_by_id: token_metadata_prefix.map(LookupMap::new),
            tokens_per_owner: enumeration_prefix.map(LookupMap::new),
            approvals_by_id,
            next_approval_id_by_id,
        };
        this.measure_min_token_storage_cost();
        this
    }

    // TODO: does this seem reasonable?
    fn measure_min_token_storage_cost(&mut self) {
        let initial_storage_usage = env::storage_usage();
        // 64 Length because this is the max account id length
        let tmp_token_id = "a".repeat(64);
        let tmp_owner_id = "a".repeat(64).parse().unwrap();

        // 1. set some dummy data
        self.owner_by_id.insert(&tmp_token_id, &tmp_owner_id);
        if let Some(token_metadata_by_id) = &mut self.token_metadata_by_id {
            token_metadata_by_id.insert(
                &tmp_token_id,
                &TokenMetadata {
                    title: Some("a".repeat(64)),
                    description: Some("a".repeat(64)),
                    media: Some("a".repeat(64)),
                    media_hash: Some(Base64VecU8::from("a".repeat(64).as_bytes().to_vec())),
                    copies: Some(1),
                    issued_at: None,
                    expires_at: None,
                    starts_at: None,
                    updated_at: None,
                    extra: None,
                    reference: None,
                    reference_hash: None,
                },
            );
        }
        if let Some(tokens_per_owner) = &mut self.tokens_per_owner {
            let u = &mut new_owner_tokens(tokens_per_owner, &tmp_owner_id);
            u.insert(&tmp_token_id);
            tokens_per_owner.insert(&tmp_owner_id, u);
        }
        if let Some(approvals_by_id) = &mut self.approvals_by_id {
            let mut approvals = HashMap::new();
            approvals.insert(tmp_owner_id.clone(), 1u64);
            approvals_by_id.insert(&tmp_token_id, &approvals);
        }
        if let Some(next_approval_id_by_id) = &mut self.next_approval_id_by_id {
            next_approval_id_by_id.insert(&tmp_token_id, &1u64);
        }

        // 2. see how much space it took
        self.extra_storage_in_bytes_per_token = env::storage_usage() - initial_storage_usage;

        // 3. roll it all back
        if let Some(next_approval_id_by_id) = &mut self.next_approval_id_by_id {
            next_approval_id_by_id.remove(&tmp_token_id);
        }
        if let Some(approvals_by_id) = &mut self.approvals_by_id {
            approvals_by_id.remove(&tmp_token_id);
        }
        if let Some(tokens_per_owner) = &mut self.tokens_per_owner {
            let mut u = tokens_per_owner.remove(&tmp_owner_id).unwrap();
            u.remove(&tmp_token_id);
        }
        if let Some(token_metadata_by_id) = &mut self.token_metadata_by_id {
            token_metadata_by_id.remove(&tmp_token_id);
        }
        self.owner_by_id.remove(&tmp_token_id);
    }

    /// Storage in bytes that `token_id` can come to need after it is minted to `owner_id`: a
    /// longer owner id, the record of a new owner's tokens, and its approval records. A mint
    /// with a `refund_id` charges for it; a contract that mints without one must charge for it
    /// itself. It writes to storage, so a view method can't call it.
    pub fn storage_reserve_for_mint(
        &mut self,
        #[allow(clippy::ptr_arg)] token_id: &TokenId,
        owner_id: &AccountId,
    ) -> StorageUsage {
        let longer_owner_id = (AccountId::MAX_LEN - owner_id.len()) as StorageUsage;
        let mut bytes = longer_owner_id;
        if let Some(tokens_per_owner) = &mut self.tokens_per_owner {
            // The mint pays for the owner's record unless the owner has one
            if let Some(owner_tokens) = tokens_per_owner.remove(owner_id) {
                let storage_usage = env::storage_usage();
                tokens_per_owner.insert(owner_id, &owner_tokens);
                bytes += env::storage_usage() - storage_usage;
            }
            bytes += longer_owner_id;
        }
        if let Some(approvals_by_id) = &mut self.approvals_by_id {
            bytes += bytes_of_new_record(approvals_by_id, token_id, &HashMap::new());
        }
        if let Some(next_approval_id_by_id) = &mut self.next_approval_id_by_id {
            bytes += bytes_of_new_record(next_approval_id_by_id, token_id, &1);
        }
        bytes
    }

    /// Transfer token_id from `from` to `to`
    ///
    /// Do not perform any safety checks or do any logging
    pub fn internal_transfer_unguarded(
        &mut self,
        #[allow(clippy::ptr_arg)] token_id: &TokenId,
        from: &AccountId,
        to: &AccountId,
    ) {
        // update owner
        self.owner_by_id.insert(token_id, to);

        // if using Enumeration standard, update old & new owner's token lists
        if let Some(tokens_per_owner) = &mut self.tokens_per_owner {
            // owner_tokens should always exist, so call `unwrap` without guard
            let mut owner_tokens = tokens_per_owner.get(from).unwrap_or_else(|| {
                env::panic_str("Unable to access tokens per owner in unguarded call.")
            });
            owner_tokens.remove(token_id);
            if owner_tokens.is_empty() {
                tokens_per_owner.remove(from);
            } else {
                tokens_per_owner.insert(from, &owner_tokens);
            }

            let mut receiver_tokens =
                tokens_per_owner.get(to).unwrap_or_else(|| new_owner_tokens(tokens_per_owner, to));
            receiver_tokens.insert(token_id);
            tokens_per_owner.insert(to, &receiver_tokens);
        }
    }

    /// Transfer from current owner to receiver_id, checking that sender is allowed to transfer.
    /// The owner may not pass an `approval_id` that was issued for the token and is not its own
    /// current one.
    /// Clear approvals, if approval extension being used.
    /// Return previous owner and approvals.
    pub fn internal_transfer(
        &mut self,
        sender_id: &AccountId,
        receiver_id: &AccountId,
        #[allow(clippy::ptr_arg)] token_id: &TokenId,
        approval_id: Option<u64>,
        memo: Option<String>,
    ) -> (AccountId, Option<HashMap<AccountId, u64>>) {
        let owner_id =
            self.owner_by_id.get(token_id).unwrap_or_else(|| env::panic_str("Token not found"));

        // clear approvals, if using Approval Management extension
        // this will be rolled back by a panic if sending fails
        let approved_account_ids =
            self.approvals_by_id.as_mut().map(|by_id| by_id.remove(token_id).unwrap_or_default());

        // check if authorized
        let sender_id = if sender_id != &owner_id {
            // Panic if approval extension is NOT being used
            let app_acc_ids = approved_account_ids
                .as_ref()
                .unwrap_or_else(|| env::panic_str("Approval extension is disabled"));

            // Approval extension is being used; get approval_id for sender.
            let actual_approval_id = app_acc_ids.get(sender_id);

            // Panic if sender not approved at all
            if actual_approval_id.is_none() {
                env::panic_str("Sender not approved");
            }

            // If approval_id included, check that it matches
            require!(
                approval_id.is_none() || actual_approval_id == approval_id.as_ref(),
                format!(
                    "The actual approval_id {:?} is different from the given approval_id {:?}",
                    actual_approval_id, approval_id
                )
            );
            Some(sender_id)
        } else {
            if let (Some(app_acc_ids), Some(given)) = (&approved_account_ids, approval_id) {
                let actual_approval_id = app_acc_ids.get(sender_id);
                let next_approval_id = self
                    .next_approval_id_by_id
                    .as_ref()
                    .and_then(|by_id| by_id.get(token_id))
                    .unwrap_or(1);
                // Every id from 1 to the token's next one was issued
                require!(
                    actual_approval_id == Some(&given) || given == 0 || given >= next_approval_id,
                    format!(
                        "The actual approval_id {:?} is different from the given approval_id {:?}",
                        actual_approval_id, approval_id
                    )
                );
            }
            None
        };

        require!(&owner_id != receiver_id, "Current and next owner must differ");

        self.internal_transfer_unguarded(token_id, &owner_id, receiver_id);

        NonFungibleToken::emit_transfer(&owner_id, receiver_id, token_id, sender_id, memo);

        // return previous owner & approvals
        (owner_id, approved_account_ids)
    }

    fn emit_transfer(
        owner_id: &AccountId,
        receiver_id: &AccountId,
        token_id: &str,
        sender_id: Option<&AccountId>,
        memo: Option<String>,
    ) {
        NftTransfer {
            old_owner_id: owner_id,
            new_owner_id: receiver_id,
            token_ids: &[token_id],
            authorized_id: sender_id.filter(|sender_id| *sender_id != owner_id).map(|f| f.deref()),
            memo: memo.as_deref(),
        }
        .emit();
    }

    /// Mint a new token. Not part of official standard, but needed in most situations.
    /// Consuming contract expected to wrap this with an `nft_mint` function.
    ///
    /// Requirements:
    /// * Caller must be the `owner_id` set during contract initialization.
    /// * Caller of the method must attach a deposit of 1 yoctoⓃ for security purposes.
    /// * If contract is using Metadata extension (by having provided `metadata_prefix` during
    ///   contract initialization), `token_metadata` must be given.
    /// * token_id must be unique
    ///
    /// Returns the newly minted token
    #[deprecated(since = "4.0.0", note = "mint is deprecated, please use internal_mint instead.")]
    pub fn mint(
        &mut self,
        token_id: TokenId,
        token_owner_id: AccountId,
        token_metadata: Option<TokenMetadata>,
    ) -> Token {
        assert_eq!(env::predecessor_account_id(), self.owner_id, "Unauthorized");

        self.internal_mint(token_id, token_owner_id, token_metadata)
    }

    /// Mint a new token without checking:
    /// * Whether the caller id is equal to the `owner_id`
    /// * Assumes there will be a refund to the predecessor after covering the storage costs
    ///
    /// Returns the newly minted token and emits the mint event
    pub fn internal_mint(
        &mut self,
        token_id: TokenId,
        token_owner_id: AccountId,
        token_metadata: Option<TokenMetadata>,
    ) -> Token {
        let token = self.internal_mint_with_refund(
            token_id,
            token_owner_id,
            token_metadata,
            Some(env::predecessor_account_id()),
        );
        NftMint { owner_id: &token.owner_id, token_ids: &[&token.token_id], memo: None }.emit();
        token
    }

    /// Mint a new token without checking:
    /// * Whether the caller id is equal to the `owner_id`
    /// * `refund_id` will transfer the left over balance after storage costs are calculated to the provided account.
    ///   Typically the account will be the owner. If `None`, will not refund. This is useful for delaying refunding
    ///   until multiple tokens have been minted.
    ///
    /// The storage costs include [`storage_reserve_for_mint`](Self::storage_reserve_for_mint).
    ///
    /// Returns the newly minted token and does not emit the mint event. This allows minting multiple before emitting.
    pub fn internal_mint_with_refund(
        &mut self,
        token_id: TokenId,
        token_owner_id: AccountId,
        token_metadata: Option<TokenMetadata>,
        refund_id: Option<AccountId>,
    ) -> Token {
        // Remember current storage usage if refund_id is Some
        let initial_storage_usage = refund_id.map(|account_id| (account_id, env::storage_usage()));

        if self.token_metadata_by_id.is_some() && token_metadata.is_none() {
            env::panic_str("Must provide metadata");
        }
        if token_id.len() > MAX_TOKEN_ID_LEN {
            env::panic_str("token_id must be at most 256 bytes long");
        }
        if self.owner_by_id.get(&token_id).is_some() {
            env::panic_str("token_id must be unique");
        }

        let owner_id: AccountId = token_owner_id;

        // Before the mint writes the owner's record
        let storage_reserve = if initial_storage_usage.is_some() {
            self.storage_reserve_for_mint(&token_id, &owner_id)
        } else {
            0
        };

        // Core behavior: every token must have an owner
        self.owner_by_id.insert(&token_id, &owner_id);

        // Metadata extension: Save metadata, keep variable around to return later.
        // Note that check above already panicked if metadata extension in use but no metadata
        // provided to call.
        self.token_metadata_by_id
            .as_mut()
            .and_then(|by_id| by_id.insert(&token_id, token_metadata.as_ref().unwrap()));

        // Enumeration extension: Record tokens_per_owner for use with enumeration view methods.
        if let Some(tokens_per_owner) = &mut self.tokens_per_owner {
            let mut token_ids = tokens_per_owner
                .get(&owner_id)
                .unwrap_or_else(|| new_owner_tokens(tokens_per_owner, &owner_id));
            token_ids.insert(&token_id);
            tokens_per_owner.insert(&owner_id, &token_ids);
        }

        // Approval Management extension: return empty HashMap as part of Token
        let approved_account_ids =
            if self.approvals_by_id.is_some() { Some(HashMap::new()) } else { None };

        if let Some((id, storage_usage)) = initial_storage_usage {
            refund_deposit_to_account(env::storage_usage() - storage_usage + storage_reserve, id)
        }

        // Return any extra attached deposit not used for storage

        Token { token_id, owner_id, metadata: token_metadata, approved_account_ids }
    }
}

// Storage in bytes of `value` as a new record of `map`, which is left as it was.
fn bytes_of_new_record<K, V>(map: &mut LookupMap<K, V>, key: &K, value: &V) -> StorageUsage
where
    K: BorshSerialize,
    V: BorshSerialize + near_sdk::borsh::BorshDeserialize,
{
    if map.contains_key(key) {
        return 0;
    }
    let storage_usage = env::storage_usage();
    map.insert(key, value);
    let bytes = env::storage_usage() - storage_usage;
    map.remove(key);
    bytes
}

impl NonFungibleTokenCore for NonFungibleToken {
    fn nft_transfer(
        &mut self,
        receiver_id: AccountId,
        token_id: TokenId,
        approval_id: Option<u64>,
        memo: Option<String>,
    ) {
        assert_one_yocto();
        let sender_id = env::predecessor_account_id();
        self.internal_transfer(&sender_id, &receiver_id, &token_id, approval_id, memo);
    }

    fn nft_transfer_call(
        &mut self,
        receiver_id: AccountId,
        token_id: TokenId,
        approval_id: Option<u64>,
        memo: Option<String>,
        msg: String,
    ) -> PromiseOrValue<bool> {
        assert_one_yocto();
        let sender_id = env::predecessor_account_id();
        let (old_owner, old_approvals) =
            self.internal_transfer(&sender_id, &receiver_id, &token_id, approval_id, memo);
        // The resolver restores these approvals, and its gas covers the limit only
        require!(
            old_approvals.as_ref().is_none_or(|ids| ids.len() <= MAX_APPROVALS_PER_TOKEN),
            "Too many approved accounts for nft_transfer_call"
        );
        let gas_for_resolve_transfer = GAS_FOR_RESOLVE_TRANSFER.saturating_add(
            GAS_FOR_RESOLVE_TRANSFER_PER_TOKEN_ID_BYTE.saturating_mul(token_id.len() as u64),
        );
        // Initiating receiver's call and the callback
        ext_nft_receiver::ext(receiver_id.clone())
            // forward all remaining gas to `nft_on_transfer`
            .with_unused_gas_weight(1)
            .nft_on_transfer(sender_id, old_owner.clone(), token_id.clone(), msg)
            .then(
                ext_nft_resolver::ext(env::current_account_id())
                    .with_static_gas(gas_for_resolve_transfer)
                    // do not distribute remaining gas for `nft_resolve_transfer`
                    .with_unused_gas_weight(0)
                    .nft_resolve_transfer(old_owner, receiver_id, token_id, old_approvals),
            )
            .into()
    }

    fn nft_token(&self, token_id: TokenId) -> Option<Token> {
        let owner_id = self.owner_by_id.get(&token_id)?;
        let metadata = self.token_metadata_by_id.as_ref().and_then(|by_id| by_id.get(&token_id));
        let approved_account_ids = self
            .approvals_by_id
            .as_ref()
            .and_then(|by_id| by_id.get(&token_id).or_else(|| Some(HashMap::new())));
        Some(Token { token_id, owner_id, metadata, approved_account_ids })
    }
}

impl NonFungibleTokenResolver for NonFungibleToken {
    /// Returns true if token was successfully transferred to `receiver_id`.
    fn nft_resolve_transfer(
        &mut self,
        previous_owner_id: AccountId,
        receiver_id: AccountId,
        token_id: TokenId,
        approved_account_ids: Option<HashMap<AccountId, u64>>,
    ) -> bool {
        const MAX_RESULT_LENGTH: usize = "false".len();

        // Get whether token should be returned
        let must_revert = env::promise_result_checked(0, MAX_RESULT_LENGTH)
            .ok()
            .and_then(|value| serde_json::from_slice(&value).ok())
            .unwrap_or(true);

        // if call succeeded, return early
        if !must_revert {
            return true;
        }

        // OTHERWISE, try to set owner back to previous_owner_id and restore approved_account_ids

        // Check that receiver didn't already transfer it away or burn it.
        if let Some(current_owner) = self.owner_by_id.get(&token_id) {
            if current_owner != receiver_id {
                // The token is not owned by the receiver anymore. Can't return it.
                return true;
            }
        } else {
            // The token was burned and doesn't exist anymore.
            // Refund storage cost for storing approvals to original owner and return early.
            if let Some(approved_account_ids) = approved_account_ids {
                refund_approved_account_ids(previous_owner_id, &approved_account_ids).detach();
            }
            return true;
        };

        self.internal_transfer_unguarded(&token_id, &receiver_id, &previous_owner_id);

        // If using Approval Management extension,
        // 1. revert any approvals receiver already set, refunding storage costs
        // 2. reset approvals to what previous owner had set before call to nft_transfer_call
        if let Some(by_id) = &mut self.approvals_by_id {
            if let Some(receiver_approvals) = by_id.remove(&token_id) {
                refund_approved_account_ids(receiver_id.clone(), &receiver_approvals).detach();
            }
            if let Some(previous_owner_approvals) = approved_account_ids {
                by_id.insert(&token_id, &previous_owner_approvals);
            }
        }
        NonFungibleToken::emit_transfer(&receiver_id, &previous_owner_id, &token_id, None, None);
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::non_fungible_token::approval::NonFungibleTokenApproval;
    use crate::non_fungible_token::utils::bytes_for_approved_account_id;
    use near_sdk::mock::MockAction;
    use near_sdk::test_utils::{self, VMContextBuilder};
    use near_sdk::{NearToken, testing_env};

    #[test]
    fn collections_of_one_contract_keep_an_owners_tokens_apart() {
        testing_env!(VMContextBuilder::new().build());
        let [owner, old_owner] = [1, 2].map(test_utils::accounts);
        let [mut a, mut b] = [b'a', b'b'].map(|name| {
            NonFungibleToken::new(
                vec![name, b'o'],
                owner.clone(),
                None::<Vec<u8>>,
                Some(vec![name, b'e']),
                None::<Vec<u8>>,
            )
        });
        // A set stored by 5.32.1, whose prefix depended on the owner only
        let mut stored = UnorderedSet::new(StorageKey::TokensPerOwner {
            account_hash: env::sha256(old_owner.as_bytes()),
        });
        stored.insert(&"old".to_string());
        a.tokens_per_owner.as_mut().unwrap().insert(&old_owner, &stored);

        a.internal_mint_with_refund("1".to_string(), owner.clone(), None, None);
        b.internal_mint_with_refund("2".to_string(), owner.clone(), None, None);
        a.internal_mint_with_refund("3".to_string(), old_owner.clone(), None, None);

        let tokens = |nft: &NonFungibleToken, owner_id: &AccountId| {
            nft.tokens_per_owner.as_ref().unwrap().get(owner_id).unwrap().to_vec()
        };
        assert_eq!(tokens(&a, &owner), ["1"]);
        assert_eq!(tokens(&b, &owner), ["2"]);
        assert_eq!(tokens(&a, &old_owner), ["old", "3"]);
    }

    fn setup() -> (NonFungibleToken, AccountId, AccountId, AccountId) {
        let owner: AccountId = "owner.near".parse().unwrap();
        let approved: AccountId = "approved.near".parse().unwrap();
        let receiver: AccountId = "receiver.near".parse().unwrap();
        testing_env!(VMContextBuilder::new().predecessor_account_id(owner.clone()).build());

        let mut nft = NonFungibleToken::new(
            b"o".to_vec(),
            owner.clone(),
            None::<Vec<u8>>,
            None::<Vec<u8>>,
            Some(b"a".to_vec()),
        );
        nft.internal_mint_with_refund("0".to_string(), owner.clone(), None, None);
        nft.approvals_by_id
            .as_mut()
            .unwrap()
            .insert(&"0".to_string(), &HashMap::from([(approved.clone(), 1)]));
        (nft, owner, approved, receiver)
    }

    #[test]
    #[should_panic(
        expected = "The actual approval_id None is different from the given approval_id Some(1)"
    )]
    fn owner_may_not_pass_a_stale_approval_id() {
        use crate::non_fungible_token::approval::NonFungibleTokenApproval;

        let [owner, market, receiver] = ["owner.near", "market.near", "receiver.near"]
            .map(|id| id.parse::<AccountId>().unwrap());
        let token_id = "0".to_string();
        let mut context = VMContextBuilder::new();
        context.attached_deposit(near_sdk::NearToken::from_near(1));
        testing_env!(context.predecessor_account_id(owner.clone()).build());
        let mut nft = NonFungibleToken::new(
            b"o".to_vec(),
            owner.clone(),
            None::<Vec<u8>>,
            None::<Vec<u8>>,
            Some(b"a".to_vec()),
        );
        nft.internal_mint_with_refund(token_id.clone(), owner.clone(), None, None);

        // `market.near` takes the token under approval id 1, which the transfer clears
        nft.nft_approve(token_id.clone(), market.clone(), None);
        nft.internal_transfer(&market, &market, &token_id, Some(1), None);
        // As the owner it may pass an id that was never issued, none, or its own current one
        nft.internal_transfer(&market, &owner, &token_id, Some(0), None);
        nft.internal_transfer(&owner, &market, &token_id, None, None);
        testing_env!(context.predecessor_account_id(market.clone()).build());
        nft.nft_approve(token_id.clone(), market.clone(), None);
        nft.internal_transfer(&market, &owner, &token_id, Some(2), None);
        nft.internal_transfer(&owner, &market, &token_id, None, None);

        nft.internal_transfer(&market, &receiver, &token_id, Some(1), None);
    }

    #[test]
    fn transfer_by_approved_account_emits_authorized_id() {
        let (mut nft, owner, approved, receiver) = setup();

        nft.internal_transfer(&approved, &receiver, &"0".to_string(), Some(1), None);

        assert_eq!(nft.owner_by_id.get(&"0".to_string()), Some(receiver));
        assert_eq!(
            test_utils::get_logs(),
            vec![format!(
                r#"EVENT_JSON:{{"standard":"nep171","version":"1.0.0","event":"nft_transfer","data":[{{"old_owner_id":"{owner}","new_owner_id":"receiver.near","token_ids":["0"],"authorized_id":"{approved}"}}]}}"#
            )]
        );
    }

    /// The gas `nft_transfer_call` gives `nft_resolve_transfer` for a token with an id of
    /// `id_len` bytes and `approvals` approved accounts.
    fn gas_for_resolve_transfer(id_len: usize, approvals: usize) -> Gas {
        let (mut nft, owner, _, receiver) = setup();
        testing_env!(
            VMContextBuilder::new()
                .predecessor_account_id(owner.clone())
                .attached_deposit(NearToken::from_yoctonear(1))
                .build()
        );
        let token_id = "x".repeat(id_len);
        nft.owner_by_id.insert(&token_id, &owner);
        let approved: HashMap<AccountId, u64> =
            (0..approvals).map(|n| (format!("{n}.near").parse().unwrap(), 1)).collect();
        nft.approvals_by_id.as_mut().unwrap().insert(&token_id, &approved);

        let _ = nft.nft_transfer_call(receiver, token_id, None, None, String::new());

        test_utils::get_created_receipts()
            .into_iter()
            .flat_map(|receipt| receipt.actions)
            .find_map(|action| match action {
                MockAction::FunctionCallWeight { method_name, prepaid_gas, .. }
                    if method_name == b"nft_resolve_transfer" =>
                {
                    Some(prepaid_gas)
                }
                _ => None,
            })
            .unwrap()
    }

    #[test]
    fn transfer_call_reserves_gas_for_resolve_transfer() {
        // 17 Tgas and 25 Ggas for each byte of the token id
        assert_eq!(gas_for_resolve_transfer(256, 32), Gas::from_ggas(23_400));
    }

    #[test]
    #[should_panic(expected = "Too many approved accounts for nft_transfer_call")]
    fn transfer_call_refuses_a_token_with_33_approvals() {
        gas_for_resolve_transfer(1, 33);
    }

    #[test]
    #[should_panic(expected = "token_id must be at most 256 bytes long")]
    fn mint_refuses_a_token_id_of_257_bytes() {
        let (mut nft, owner, _, _) = setup();
        nft.internal_mint_with_refund("x".repeat(257), owner, None, None);
    }

    #[test]
    fn mint_charges_for_the_storage_a_token_needs_later() {
        let [owner, buyer, market] = ["owner.near".to_string(), "b".repeat(64), "c".repeat(64)]
            .map(|id| id.parse::<AccountId>().unwrap());
        let mut context = VMContextBuilder::new();
        context.predecessor_account_id(owner.clone()).attached_deposit(NearToken::from_near(1));
        testing_env!(context.build());
        let mut nft = NonFungibleToken::new(
            b"o".to_vec(),
            owner.clone(),
            None::<Vec<u8>>,
            Some(b"e".to_vec()),
            Some(b"a".to_vec()),
        );
        let storage_usage = env::storage_usage();

        nft.internal_mint("0".to_string(), owner.clone(), None);
        let MockAction::Transfer { deposit: refund, .. } =
            test_utils::get_created_receipts()[0].actions[0].clone()
        else {
            panic!("the mint refunds the rest of the deposit")
        };
        let charged = NearToken::from_near(1).saturating_sub(refund);

        // The token moves to an account with the longest id, which approves an account
        nft.internal_transfer(&owner, &buyer, &"0".to_string(), None, None);
        testing_env!(
            context.predecessor_account_id(buyer).storage_usage(env::storage_usage()).build()
        );
        nft.nft_approve("0".to_string(), market.clone(), None);

        // `nft_approve` charges for the approved account's entry only
        let used = env::storage_usage() - storage_usage - bytes_for_approved_account_id(&market);
        assert_eq!(charged, env::storage_byte_cost().saturating_mul(used.into()));
    }
}
