use near_sdk::Gas;
use serde_json::json;

#[path = "common/mod.rs"]
mod common;

#[tokio::test]
async fn test_contract_is_operational() -> Result<(), Box<dyn std::error::Error>> {
    let contract_wasm = common::build_test_contract("deny_unknown_arguments").await?;
    let sandbox = near_workspaces::sandbox_with_version("2.14.0").await?;

    // Create basic accounts and deploy main contract
    let contract = sandbox.dev_deploy(&contract_wasm).await?;
    let user_account = sandbox.dev_create_account().await?;

    // First we should get serialization error
    user_account
        .call(contract.id(), "new")
        .gas(Gas::from_tgas(10))
        .args_json(json!({
            "starting_value": 0,
            "unknown_field": 1,
        }))
        .transact()
        .await?
        .into_result()
        .expect_err("Expected deserialization error due to unknown field");
    // Now all should be fine
    user_account
        .call(contract.id(), "new")
        .gas(Gas::from_tgas(10))
        .args_json(json!({
            "starting_value": 0,
        }))
        .transact()
        .await?
        .into_result()?;

    // An unbounded `Result<(), PromiseError>` callback takes a reply that is not `()`.
    let reply = user_account.call(contract.id(), "call_inc_view").max_gas().transact().await?;
    assert!(reply.json::<bool>()?);

    // mut method check
    user_account
        .call(contract.id(), "inc")
        .gas(Gas::from_tgas(10))
        .args_json(json!({
            "by": 3,
            "unknown_field": 1,
        }))
        .transact()
        .await?
        .into_result()
        .expect_err("Expected deserialization error due to unknown field");
    user_account
        .call(contract.id(), "inc")
        .gas(Gas::from_tgas(10))
        .args_json(json!({
            "by": 3,
        }))
        .transact()
        .await?
        .into_result()?;

    // A trait-impl `#[init]` runs the trait's method, not the inherent function of its name.
    user_account
        .call(contract.id(), "reset")
        .gas(Gas::from_tgas(10))
        .args_json(json!({ "value": 7 }))
        .transact()
        .await?
        .into_result()?;
    assert_eq!(contract.view("inc_view").args_json(json!({ "by": 0 })).await?.json::<u32>()?, 7);

    // view method check
    user_account
        .call(contract.id(), "inc_view")
        .gas(Gas::from_tgas(10))
        .args_json(json!({
            "by": 3,
            "unknown_field": 1,
        }))
        .transact()
        .await?
        .into_result()
        .expect_err("Expected deserialization error due to unknown field");
    user_account
        .call(contract.id(), "inc_view")
        .gas(Gas::from_tgas(10))
        .args_json(json!({
            "by": 3,
        }))
        .transact()
        .await?
        .into_result()?;

    // A method named like a glob-imported function does not take its place.
    let error = contract.view("call_imported_check").await.unwrap_err();
    assert!(format!("{error:?}").contains("the imported check ran"), "{error:?}");

    Ok(())
}
