#[path = "common/mod.rs"]
mod common;

use near_kit::protocol::{Action, ActionErrorKind, FunctionCallError};
use near_kit::rpc::{FinalExecutionOutcome, Finality};
use near_kit::signer::InMemorySigner;
use near_kit::transaction::{ExecutedOptimistic, FunctionCall};
use near_kit::{Gas, Near, NearToken, account};
use near_sandbox::{GenesisAccount, Sandbox, SandboxConfig};
use serde_json::json;

/// Every failed receipt in `tx_details`: the message for a contract panic,
/// the whole error otherwise.
fn failures(tx_details: &FinalExecutionOutcome) -> Vec<String> {
    tx_details
        .receipt_failures()
        .map(|error| match &error.kind {
            ActionErrorKind::FunctionCallError(FunctionCallError::ExecutionError(message)) => {
                message.strip_prefix("Smart contract panicked: ").unwrap_or(message).to_string()
            }
            _ => error.to_string(),
        })
        .collect()
}

#[tokio::test]
async fn test_contract_is_operational() -> anyhow::Result<()> {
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

    // Create the contract account, fund it and deploy the contract
    let wasm = common::build_test_contract("deny_unknown_arguments").await?;
    let contract_id = alice.account_id().sub_account("deny-unknown-arguments")?;

    alice
        .transaction(&contract_id)
        .add_action(Action::create_account())
        .add_action(Action::transfer(NearToken::from_near(10)))
        .add_action(Action::deploy_contract(wasm))
        .await?
        .result()?;

    // Init method: an unknown argument fails the call, the known ones alone pass
    let tx_details = alice
        .transaction(&contract_id)
        .add_action(
            FunctionCall::new("new")
                .args(json!({
                    "starting_value": 0,
                    "unknown_field": 1,
                }))
                .gas(Gas::from_tgas(1)),
        )
        .await?;

    assert_eq!(
        failures(&tx_details),
        ["Failed to deserialize input from JSON. Error: `unknown field `unknown_field`, \
          expected `starting_value` at line 1 column 35`"]
    );

    alice
        .transaction(&contract_id)
        .add_action(
            FunctionCall::new("new").args(json!({ "starting_value": 0 })).gas(Gas::from_tgas(1)),
        )
        .await?
        .result()?;

    // An unbounded `Result<(), PromiseError>` callback takes a reply that is not `()`
    let reply_is_ok: bool = alice
        .transaction(&contract_id)
        .add_action(FunctionCall::new("call_inc_view").gas(Gas::from_tgas(16)))
        .await?
        .json()?;

    assert!(reply_is_ok);

    // Change method
    let tx_details = alice
        .transaction(&contract_id)
        .add_action(
            FunctionCall::new("inc")
                .args(json!({
                    "by": 3,
                    "unknown_field": 1,
                }))
                .gas(Gas::from_tgas(1)),
        )
        .await?;

    assert_eq!(
        failures(&tx_details),
        ["Failed to deserialize input from JSON. Error: `unknown field `unknown_field`, \
          expected `by` at line 1 column 23`"]
    );

    alice
        .transaction(&contract_id)
        .add_action(FunctionCall::new("inc").args(json!({ "by": 3 })).gas(Gas::from_tgas(1)))
        .await?
        .result()?;

    // A trait-impl `#[init]` runs the trait's method, not the inherent function of its name
    alice
        .transaction(&contract_id)
        .add_action(FunctionCall::new("reset").args(json!({ "value": 7 })).gas(Gas::from_tgas(1)))
        .await?
        .result()?;

    let value: u32 = alice
        .near()
        .view(&contract_id, "inc_view")
        .args(json!({ "by": 0 }))
        .at(Finality::Optimistic)
        .await?;

    assert_eq!(value, 7);

    // View method, called in a transaction
    let tx_details = alice
        .transaction(&contract_id)
        .add_action(
            FunctionCall::new("inc_view")
                .args(json!({
                    "by": 3,
                    "unknown_field": 1,
                }))
                .gas(Gas::from_tgas(1)),
        )
        .await?;

    assert_eq!(
        failures(&tx_details),
        ["Failed to deserialize input from JSON. Error: `unknown field `unknown_field`, \
          expected `by` at line 1 column 23`"]
    );

    // `reset` set the value to 7 and the view adds 3
    let value: u32 = alice
        .transaction(&contract_id)
        .add_action(FunctionCall::new("inc_view").args(json!({ "by": 3 })).gas(Gas::from_tgas(1)))
        .await?
        .json()?;

    assert_eq!(value, 10);

    // A method named like a glob-imported function does not take its place
    let error = alice
        .near()
        .view::<u32>(&contract_id, "call_imported_check")
        .at(Finality::Optimistic)
        .await
        .unwrap_err();

    assert!(format!("{error:?}").contains("the imported check ran"), "{error:?}");

    Ok(())
}
