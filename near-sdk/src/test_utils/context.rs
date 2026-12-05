use crate::mock::MockedBlockchain;
use crate::test_utils::test_env::*;
use crate::{AccountId, test_vm_config};
use crate::{BlockHeight, EpochHeight, Gas, NearToken, PromiseResult, PublicKey, StorageUsage};
use near_parameters::RuntimeFeesConfig;
#[cfg(feature = "deterministic-account-ids")]
use near_primitives_core::account::AccountContract;
use near_primitives_core::config::ViewConfig;
use std::convert::TryInto;
use std::rc::Rc;

/// Returns a pre-defined account_id from a list of 6.
pub fn accounts(id: usize) -> AccountId {
    ["alice", "bob", "charlie", "danny", "eugene", "fargo"][id].parse().unwrap()
}

/// Simple VMContext builder that allows to quickly create custom context in tests.
#[derive(Clone)]
pub struct VMContextBuilder {
    pub context: VMContext,
}

impl Default for VMContextBuilder {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Clone)]
/// Context for the contract execution.
pub struct VMContext {
    /// The account id of the current contract that we are executing.
    pub current_account_id: AccountId,
    /// The account id of that signed the original transaction that led to this
    /// execution.
    pub signer_account_id: AccountId,
    /// The public key that was used to sign the original transaction that led to
    /// this execution.
    pub signer_account_pk: PublicKey,
    /// If this execution is the result of cross-contract call or a callback then
    /// predecessor is the account that called it.
    /// If this execution is the result of direct execution of transaction then it
    /// is equal to `signer_account_id`.
    pub predecessor_account_id: AccountId,
    #[cfg(feature = "deterministic-account-ids")]
    /// Where balance refunds after failure should go. Usually the same as
    /// `predecessor_account_id` but may have been changed by the predecessor
    /// via host function `promise_set_refund_to`.
    pub refund_to_account_id: AccountId,
    /// The input to the contract call.
    /// Raw input bytes for the contract call (e.g. JSON or Borsh-serialized).
    pub input: Rc<[u8]>,
    /// The current block height.
    pub block_index: BlockHeight,
    /// The current block timestamp (number of non-leap-nanoseconds since January 1, 1970 0:00:00 UTC).
    pub block_timestamp: u64,
    /// The current epoch height.
    pub epoch_height: EpochHeight,

    /// The balance attached to the given account. Excludes the `attached_deposit` that was
    /// attached to the transaction.
    pub account_balance: NearToken,
    /// The balance of locked tokens on the given account.
    pub account_locked_balance: NearToken,
    /// The account's storage usage before the contract execution
    pub storage_usage: StorageUsage,
    #[cfg(feature = "deterministic-account-ids")]
    /// The account's current contract code
    pub account_contract: AccountContract,
    /// The balance that was attached to the call that will be immediately deposited before the
    /// contract execution starts.
    pub attached_deposit: NearToken,
    /// The gas attached to the call that can be used to pay for the gas fees.
    pub prepaid_gas: Gas,
    /// Initial seed for randomness
    pub random_seed: [u8; 32],
    /// If Some, it means that execution is made in a view mode and defines its configuration.
    /// View mode means that only read-only operations are allowed.
    /// See <https://nomicon.io/Proposals/view-change-method> for more details.
    pub view_config: Option<ViewConfig>,
    /// How many `DataReceipt`'s should receive this execution result. This should be empty if
    /// this function call is a part of a batch and it is not the last action.
    pub output_data_receivers: Vec<AccountId>,
    /// What started the chain of receipts this execution belongs to: a transaction, as usual, or
    /// an external contract call. See [`CallOrigin`].
    pub origin: CallOrigin,
}

/// What started the chain of receipts an execution belongs to.
///
/// An external contract call ([NEP-667]) carries no signer key. Its contract's
/// `__external_call` runs with no predecessor and no prepaid gas, and the receipts its promises
/// lead to carry no signer key either. The mocked blockchain runs the host functions the way
/// nearcore does in each case, so a unit test can check that a contract handles it.
///
/// [NEP-667]: https://github.com/near/NEPs/pull/667
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum CallOrigin {
    /// A transaction signed with an access key, which is
    /// [`signer_account_pk`](VMContext::signer_account_pk).
    #[default]
    Transaction,
    /// The run of `__external_call` in an external contract call. `signer_account_id` and
    /// `refund_to_account_id` return the current account, and `predecessor_account_id`,
    /// `signer_account_pk`, `prepaid_gas`, `random_seed` and the yield-creating host functions
    /// abort. The call can't carry a deposit, and a function call promise gets only its static
    /// gas: gas weights are ignored.
    ExternalCall,
    /// A receipt an external call's promises led to, at any depth. The contract that accepted
    /// the call is the signer, which [`signer_account_id`](VMContext::signer_account_id) should
    /// name, and `signer_account_pk` aborts. Everything else works as usual.
    ExternalCallChain,
}

impl VMContext {
    pub fn is_view(&self) -> bool {
        self.view_config.is_some()
    }
}

#[allow(dead_code)]
impl VMContextBuilder {
    pub fn new() -> Self {
        Self {
            context: VMContext {
                current_account_id: alice(),
                signer_account_id: bob(),
                signer_account_pk: vec![0u8; 33].try_into().unwrap(),
                predecessor_account_id: bob(),
                input: Rc::new([]),
                block_index: 0,
                block_timestamp: 0,
                epoch_height: 0,
                account_balance: NearToken::from_yoctonear(10u128.pow(26)),
                account_locked_balance: NearToken::from_near(0),
                storage_usage: 1024 * 300,
                attached_deposit: NearToken::from_near(0),
                prepaid_gas: Gas::from_tgas(1_000),
                random_seed: [0u8; 32],
                view_config: None,
                output_data_receivers: vec![],
                origin: CallOrigin::Transaction,
                #[cfg(feature = "deterministic-account-ids")]
                refund_to_account_id: bob(),
                #[cfg(feature = "deterministic-account-ids")]
                account_contract: AccountContract::None,
            },
        }
    }

    pub fn current_account_id(&mut self, account_id: AccountId) -> &mut Self {
        self.context.current_account_id = account_id;
        self
    }

    pub fn signer_account_id(&mut self, account_id: AccountId) -> &mut Self {
        self.context.signer_account_id = account_id;
        self
    }

    pub fn signer_account_pk(&mut self, pk: PublicKey) -> &mut Self {
        self.context.signer_account_pk = pk;
        self
    }

    pub fn predecessor_account_id(&mut self, account_id: AccountId) -> &mut Self {
        self.context.predecessor_account_id = account_id;
        self
    }

    #[deprecated(since = "4.1.2", note = "Use `block_height` method instead")]
    pub fn block_index(&mut self, block_index: BlockHeight) -> &mut Self {
        self.context.block_index = block_index;
        self
    }

    pub fn block_height(&mut self, block_height: BlockHeight) -> &mut Self {
        self.context.block_index = block_height;
        self
    }

    pub fn block_timestamp(&mut self, block_timestamp: u64) -> &mut Self {
        self.context.block_timestamp = block_timestamp;
        self
    }

    pub fn epoch_height(&mut self, epoch_height: EpochHeight) -> &mut Self {
        self.context.epoch_height = epoch_height;
        self
    }

    pub fn account_balance(&mut self, amount: NearToken) -> &mut Self {
        self.context.account_balance = amount;
        self
    }

    pub fn account_locked_balance(&mut self, amount: NearToken) -> &mut Self {
        self.context.account_locked_balance = amount;
        self
    }

    pub fn storage_usage(&mut self, usage: StorageUsage) -> &mut Self {
        self.context.storage_usage = usage;
        self
    }

    pub fn attached_deposit(&mut self, amount: NearToken) -> &mut Self {
        self.context.attached_deposit = amount;
        self
    }

    pub fn prepaid_gas(&mut self, gas: Gas) -> &mut Self {
        self.context.prepaid_gas = gas;
        self
    }

    pub fn random_seed(&mut self, seed: [u8; 32]) -> &mut Self {
        self.context.random_seed = seed;
        self
    }

    #[cfg(feature = "deterministic-account-ids")]
    pub fn refund_to_account_id(&mut self, beneficiary_id: AccountId) -> &mut Self {
        self.context.refund_to_account_id = beneficiary_id;
        self
    }

    #[cfg(feature = "deterministic-account-ids")]
    pub fn account_contract(&mut self, contract: AccountContract) -> &mut Self {
        self.context.account_contract = contract;
        self
    }

    pub fn is_view(&mut self, is_view: bool) -> &mut Self {
        self.context.view_config = if is_view {
            Some(ViewConfig { max_gas_burnt: near_primitives::gas::Gas::from_teragas(200) })
        } else {
            None
        };
        self
    }

    /// Sets what started the chain of receipts this execution belongs to.
    ///
    /// ```
    /// use near_sdk::test_utils::{CallOrigin, VMContextBuilder};
    /// use near_sdk::{env, testing_env};
    ///
    /// testing_env!(VMContextBuilder::new().origin(CallOrigin::ExternalCall).build());
    /// assert_eq!(env::signer_account_id(), env::current_account_id());
    /// ```
    pub fn origin(&mut self, origin: CallOrigin) -> &mut Self {
        self.context.origin = origin;
        self
    }

    pub fn build(&self) -> VMContext {
        self.context.clone()
    }
}

/// Initializes the [`MockedBlockchain`] with a single promise result during execution.
#[deprecated(since = "4.0.0", note = "Use `testing_env!` macro to initialize with promise results")]
pub fn testing_env_with_promise_results(context: VMContext, promise_result: PromiseResult) {
    let storage = crate::mock::with_mocked_blockchain(|b| b.take_storage());

    //? This probably shouldn't need to replace the existing mocked blockchain altogether?
    //? Might be a good time to remove this utility function altogether
    crate::env::set_blockchain_interface(MockedBlockchain::new(
        context,
        test_vm_config(),
        RuntimeFeesConfig::test(),
        vec![promise_result],
        storage,
        Default::default(),
        None,
    ));
}
