use near_kit::json_types::Base64VecU8;
use near_kit::rpc::Finality;
use near_kit::transaction::FunctionCall;
use near_kit::{CryptoHash, Gas};
use serde_json::json;

use crate::shared::{GLOBAL_STORAGE_COST_PER_BYTE, build_contract, setup};

#[tokio::test]
async fn test_deploy_global_contract() -> anyhow::Result<()> {
    let (_node, alice, factory_id) = setup().await?;
    let code = build_contract("../status-message").await?;

    // The factory deploys the status-message code as a global contract identified by its
    // code hash. The attached deposit pays for storing the code.
    alice
        .transaction(&factory_id)
        .add_action(
            FunctionCall::new("deploy_global_contract")
                .args(json!({
                    "name": "status_message",
                    "code": Base64VecU8::from(code.clone()),
                }))
                .gas(Gas::from_tgas(20))
                .deposit(GLOBAL_STORAGE_COST_PER_BYTE.saturating_mul(code.len() as u128)),
        )
        .await?
        .result()?;

    // The factory records the code hash under the given name.
    let code_hash = CryptoHash::hash(&code);

    let stored_hash: Option<CryptoHash> = alice
        .near()
        .view(&factory_id, "get_global_contract_hash")
        .args(json!({ "name": "status_message" }))
        .at(Finality::Optimistic)
        .await?;

    assert_eq!(stored_hash, Some(code_hash));

    let registered: Vec<(String, CryptoHash)> = alice
        .near()
        .view(&factory_id, "get_global_contracts_registered_by_code_hash")
        .at(Finality::Optimistic)
        .await?;

    assert_eq!(registered, [("status_message".to_string(), code_hash)]);

    Ok(())
}

#[tokio::test]
async fn test_deploy_global_contract_rejects_duplicate_name() -> anyhow::Result<()> {
    let (_node, alice, factory_id) = setup().await?;
    let code = build_contract("../status-message").await?;
    let mut different_code = code.clone();
    different_code.push(0);

    alice
        .transaction(&factory_id)
        .add_action(
            FunctionCall::new("deploy_global_contract")
                .args(json!({
                    "name": "status_message",
                    "code": Base64VecU8::from(code.clone()),
                }))
                .gas(Gas::from_tgas(20))
                .deposit(GLOBAL_STORAGE_COST_PER_BYTE.saturating_mul(code.len() as u128)),
        )
        .await?
        .result()?;

    let error = alice
        .transaction(&factory_id)
        .add_action(
            FunctionCall::new("deploy_global_contract")
                .args(json!({
                    "name": "status_message",
                    "code": Base64VecU8::from(different_code.clone()),
                }))
                .gas(Gas::from_tgas(20))
                .deposit(GLOBAL_STORAGE_COST_PER_BYTE.saturating_mul(different_code.len() as u128)),
        )
        .await?
        .result()
        .expect_err("a duplicate global contract name should fail");

    assert!(
        error
            .to_string()
            .contains("A global contract with this name is already registered by code hash"),
        "{error}"
    );

    let stored_hash: Option<CryptoHash> = alice
        .near()
        .view(&factory_id, "get_global_contract_hash")
        .args(json!({ "name": "status_message" }))
        .at(Finality::Optimistic)
        .await?;

    assert_eq!(stored_hash, Some(CryptoHash::hash(&code)));

    Ok(())
}

#[tokio::test]
async fn test_duplicate_name_in_one_transaction_is_rejected() -> anyhow::Result<()> {
    let (_node, alice, factory_id) = setup().await?;
    let code = build_contract("../status-message").await?;
    let mut different_code = code.clone();
    different_code.push(0);

    let error = alice
        .transaction(&factory_id)
        .add_action(
            FunctionCall::new("deploy_global_contract")
                .args(json!({
                    "name": "status_message",
                    "code": Base64VecU8::from(code.clone()),
                }))
                .gas(Gas::from_tgas(20))
                .deposit(GLOBAL_STORAGE_COST_PER_BYTE.saturating_mul(code.len() as u128)),
        )
        .add_action(
            FunctionCall::new("deploy_global_contract")
                .args(json!({
                    "name": "status_message",
                    "code": Base64VecU8::from(different_code.clone()),
                }))
                .gas(Gas::from_tgas(20))
                .deposit(GLOBAL_STORAGE_COST_PER_BYTE.saturating_mul(different_code.len() as u128)),
        )
        .await?
        .result()
        .expect_err("a duplicate global contract name in one transaction should fail");

    assert!(
        error
            .to_string()
            .contains("A global contract with this name is already registered by code hash"),
        "{error}"
    );

    let stored_hash: Option<CryptoHash> = alice
        .near()
        .view(&factory_id, "get_global_contract_hash")
        .args(json!({ "name": "status_message" }))
        .at(Finality::Optimistic)
        .await?;
    assert_eq!(stored_hash, None);

    Ok(())
}

#[tokio::test]
async fn test_failed_deploy_by_account_id_releases_name() -> anyhow::Result<()> {
    let (_node, alice, factory_id) = setup().await?;
    let code = build_contract("../status-message").await?;
    let existing_id = factory_id.sub_account("x")?;
    let retry_id = factory_id.sub_account("y")?;
    let deposit = GLOBAL_STORAGE_COST_PER_BYTE.saturating_mul(code.len() as u128);

    alice
        .transaction(&factory_id)
        .add_action(
            FunctionCall::new("deploy_global_contract_by_account_id")
                .args(json!({
                    "name": "a",
                    "code": Base64VecU8::from(code.clone()),
                    "account_id": existing_id.clone(),
                }))
                .gas(Gas::from_tgas(30))
                .deposit(deposit),
        )
        .await?
        .result()?;

    let existing_deployer: Option<near_sdk::AccountId> = alice
        .near()
        .view(&factory_id, "get_global_contract_deployer")
        .args(json!({ "name": "a" }))
        .at(Finality::Optimistic)
        .await?;
    assert_eq!(existing_deployer, Some(existing_id.clone()));

    let failed_deploy = alice
        .transaction(&factory_id)
        .add_action(
            FunctionCall::new("deploy_global_contract_by_account_id")
                .args(json!({
                    "name": "b",
                    "code": Base64VecU8::from(code.clone()),
                    "account_id": existing_id,
                }))
                .gas(Gas::from_tgas(30))
                .deposit(deposit),
        )
        .await?;
    let error = failed_deploy.result().expect_err("deploying to an existing account should fail");
    assert!(error.to_string().contains("Global contract deployment failed"), "{error}");

    let failed_deployer: Option<near_sdk::AccountId> = alice
        .near()
        .view(&factory_id, "get_global_contract_deployer")
        .args(json!({ "name": "b" }))
        .at(Finality::Optimistic)
        .await?;
    assert_eq!(failed_deployer, None);

    alice
        .transaction(&factory_id)
        .add_action(
            FunctionCall::new("deploy_global_contract_by_account_id")
                .args(json!({
                    "name": "b",
                    "code": Base64VecU8::from(code),
                    "account_id": retry_id.clone(),
                }))
                .gas(Gas::from_tgas(30))
                .deposit(deposit),
        )
        .await?
        .result()?;

    let retry_deployer: Option<near_sdk::AccountId> = alice
        .near()
        .view(&factory_id, "get_global_contract_deployer")
        .args(json!({ "name": "b" }))
        .at(Finality::Optimistic)
        .await?;
    assert_eq!(retry_deployer, Some(retry_id));

    Ok(())
}
