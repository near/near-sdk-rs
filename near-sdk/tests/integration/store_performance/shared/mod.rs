use crate::shared::build_test_contract;
use near_kit::protocol::Action;
use near_kit::signer::InMemorySigner;
use near_kit::transaction::{ExecutedOptimistic, FunctionCall};
use near_kit::{AccountId, Gas, Near, NearToken, SigningNear, account};
use near_sandbox::{GenesisAccount, Sandbox, SandboxConfig};
use serde::{Deserialize, Serialize};
use std::fmt::Display;
use strum_macros::Display;

pub const DEFAULT_INDEX_OFFSET: usize = 0;

/// The contract with every collection, which most of the tests measure.
pub const STORE_CONTRACT: &str = "store_performance/shared/store_contract";

const CALL_GAS: Gas = Gas::from_tgas(150);

#[derive(Serialize, Deserialize, Display, Copy, Clone, PartialEq, Eq, Hash)]
#[serde(crate = "near_sdk::serde")]
pub enum Collection {
    IterableSet,
    IterableMap,
    UnorderedSet,
    UnorderedMap,
    LookupMap,
    LookupSet,
    TreeMap,
    Vector,
}

/// Starts a node with Alice in genesis, deploys the contract in
/// `tests/integration/<contract_dir>` to `contract.alice` and initializes it.
///
/// The node stops when the returned `Sandbox` is dropped, so keep it until the test ends.
pub async fn setup(
    contract_dir: &str,
) -> anyhow::Result<(Sandbox, SigningNear<ExecutedOptimistic>, AccountId)> {
    // Alice exists from genesis. She pays for the setup and calls the contract.
    let alice_account = GenesisAccount::default_with_name(account!("alice"));

    let node = Sandbox::start_sandbox_with_config(SandboxConfig {
        additional_accounts: vec![alice_account.clone()],
        ..Default::default()
    })
    .await?;

    let client = Near::custom(&node.rpc_addr, "sandbox").build();

    let alice = client
        .with_signer(InMemorySigner::new(
            alice_account.account_id,
            alice_account.private_key.parse()?,
        ))
        .wait_until::<ExecutedOptimistic>();

    // Create the contract account, fund it, deploy the contract and initialize it
    let wasm = build_test_contract(contract_dir).await?;
    let contract_id = alice.account_id().sub_account("contract")?;

    alice
        .transaction(&contract_id)
        .add_action(Action::create_account())
        .add_action(Action::transfer(NearToken::from_near(20)))
        .add_action(Action::deploy_contract(wasm))
        .add_action(FunctionCall::new("new").gas(CALL_GAS))
        .await?
        .result()?;

    Ok((node, alice, contract_id))
}

/// Calls `method` on the contract as Alice and returns the gas the whole transaction burnt.
pub async fn call_contract_function(
    alice: &SigningNear<ExecutedOptimistic>,
    contract_id: &AccountId,
    method: &str,
    args: serde_json::Value,
) -> anyhow::Result<Gas> {
    let tx_details = alice
        .transaction(contract_id)
        .add_action(FunctionCall::new(method).args(args).gas(CALL_GAS))
        .await?
        .checked()?;

    Ok(tx_details.total_gas_used())
}

#[track_caller]
pub fn perform_asserts(total_gas: Gas, col: impl Display, override_min_gas: Option<u64>) {
    // Constraints a bit relaxed to account for binary differences due to on-demand compilation.
    assert!(total_gas < Gas::from_tgas(125), "performance regression {}: {}", col, total_gas);
    assert!(
        total_gas > Gas::from_tgas(override_min_gas.unwrap_or(80)),
        "not enough gas consumed {}: {}, adjust the number of iterations to spot regressions",
        col,
        total_gas
    );
}
