//! Testing blockchain utilities. These can only be used inside tests and are not available for
//! a wasm32 target.
pub mod test_env;

pub(crate) mod context;
use crate::mock::Receipt;
#[allow(deprecated)]
pub use context::{CallOrigin, VMContextBuilder, accounts, testing_env_with_promise_results};

/// Initializes a testing environment to mock interactions which would otherwise go through a
/// validator node. This macro will initialize or overwrite the [`MockedBlockchain`]
/// instance for interactions from a smart contract.
///
/// There are five parameters that can be accepted to configure the interface with a
/// [`MockedBlockchain`], in this order:
/// - `context`: [`VMContext`] which contains some core information about
///   the blockchain and message data which can be used from the smart contract.
/// - `config` (optional): [`vm::Config`] which contains some additional information
///   about the VM to configure parameters not directly related to the transaction being executed.
/// - `fee_config`(optional): [`RuntimeFeesConfig`] which configures the
///   fees for execution and storage of transactions.
/// - `validators`(optional): a [`HashMap`]<[`AccountId`], [`NearToken`]> mocking the
///   current validators of the blockchain.
/// - `promise_results`(optional): a [`Vec`] of [`PromiseResult`] which mocks the results
///   of callback calls during the execution.
///
/// Any argument not included will use the default implementation of each.
///
/// # Example use
///
/// ```
/// use near_sdk::{testing_env, test_vm_config};
/// use near_sdk::test_utils::{accounts, VMContextBuilder};
/// use near_parameters::RuntimeFeesConfig;
/// use std::collections::HashMap;
///
/// # fn main() {
/// // Initializing some context is required
/// let context = VMContextBuilder::new().signer_account_id(accounts(0)).build();
///
/// // Build with just the base context
/// testing_env!(context.clone());
///
/// // Or include arguments up to the five optional
/// testing_env!(
///     context,
///     test_vm_config(),
///     RuntimeFeesConfig::test(),
///     HashMap::default(),
///     Vec::default(),
/// );
/// # }
/// ```
///
/// To test callback logic, pass prior promise results as the fifth argument.
/// The mock exposes them in vector order.
///
/// ```
/// use near_parameters::RuntimeFeesConfig;
/// use near_sdk::test_utils::VMContextBuilder;
/// use near_sdk::{env, test_vm_config, testing_env, PromiseResult};
///
/// let response = b"ready";
/// testing_env!(
///     VMContextBuilder::new().build(),
///     test_vm_config(),
///     RuntimeFeesConfig::test(),
///     Default::default(),
///     vec![PromiseResult::Successful(response.to_vec()), PromiseResult::Failed],
/// );
///
/// assert_eq!(env::promise_results_count(), 2);
/// assert_eq!(env::promise_result_checked(0, 16).unwrap().as_slice(), response);
/// assert!(env::promise_result_checked(1, 16).is_err());
/// ```
///
/// [`MockedBlockchain`]: crate::mock::MockedBlockchain
/// [`VMContext`]: crate::VMContext
/// [`vm::Config`]: near_parameters::vm::Config
/// [`RuntimeFeesConfig`]: near_parameters::RuntimeFeesConfig
/// [`AccountId`]: crate::AccountId
/// [`NearToken`]: crate::NearToken
/// [`PromiseResult`]: crate::PromiseResult
/// [`HashMap`]: std::collections::HashMap
#[macro_export]
macro_rules! testing_env {
    ($context:expr, $config:expr, $fee_config:expr, $validators:expr, $promise_results:expr $(,)?) => {
        $crate::env::set_blockchain_interface($crate::MockedBlockchain::new(
            $context,
            $config,
            $fee_config,
            $promise_results,
            $crate::mock::with_mocked_blockchain(|b| b.take_storage()),
            $validators,
            None,
        ))
    };
    ($context:expr, $config:expr, $fee_config:expr, $validators:expr $(,)?) => {
        $crate::testing_env!($context, $config, $fee_config, $validators, Default::default())
    };

    ($context:expr, $config:expr, $fee_config:expr $(,)?) => {
        $crate::testing_env!($context, $config, $fee_config, Default::default())
    };
    ($context:expr, $config:expr $(,)?) => {
        $crate::testing_env!($context, $config, $crate::RuntimeFeesConfig::test())
    };
    ($context:expr) => {
        $crate::testing_env!($context, $crate::test_vm_config())
    };
}

/// Returns a copy of the logs written so far. Only available in unit tests.
pub fn get_logs() -> Vec<String> {
    crate::mock::with_mocked_blockchain(|b| b.logs())
}

/// Returns a copy of the receipts created so far in the mock environment.
///
/// Use this to assert which accounts and actions your contract scheduled.
/// The receipts are not executed by the mock. To test a callback separately,
/// supply its results through [`testing_env!`].
///
/// # Examples
///
/// ```
/// use near_sdk::mock::MockAction;
/// use near_sdk::test_utils::{accounts, get_created_receipts, VMContextBuilder};
/// use near_sdk::{testing_env, NearToken, Promise};
///
/// testing_env!(VMContextBuilder::new().build());
/// let receiver = accounts(1);
/// let amount = NearToken::from_yoctonear(1);
/// Promise::new(receiver.clone()).transfer(amount).detach();
///
/// let receipts = get_created_receipts();
/// assert_eq!(receipts.len(), 1);
/// assert_eq!(receipts[0].receiver_id, receiver);
/// assert!(matches!(
///     receipts[0].actions.as_slice(),
///     [MockAction::Transfer { deposit, .. }] if *deposit == amount
/// ));
/// ```
pub fn get_created_receipts() -> Vec<Receipt> {
    crate::mock::with_mocked_blockchain(|b| b.created_receipts())
}

/// Objects stored on the trie directly should have identifiers. If identifier is not provided
/// explicitly than `Default` trait would use this index to generate an id.
#[cfg(test)]
pub(crate) static mut NEXT_TRIE_OBJECT_INDEX: u64 = 0;
/// Get next id of the object stored on trie.
#[cfg(test)]
pub(crate) fn next_trie_id() -> Vec<u8> {
    unsafe {
        let id = NEXT_TRIE_OBJECT_INDEX;
        NEXT_TRIE_OBJECT_INDEX += 1;
        id.to_le_bytes().to_vec()
    }
}
