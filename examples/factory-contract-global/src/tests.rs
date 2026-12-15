use super::*;
use near_sdk::test_utils::{VMContextBuilder, accounts};
use near_sdk::{AccountId, PromiseError, PromiseOrValue, PromiseResult, testing_env};

fn get_context(predecessor_account_id: AccountId) -> near_sdk::VMContext {
    VMContextBuilder::new()
        .current_account_id(accounts(0))
        .signer_account_id(predecessor_account_id.clone())
        .predecessor_account_id(predecessor_account_id)
        .build()
}

fn set_promise_result(promise_result: PromiseResult) {
    testing_env!(
        get_context(accounts(1)),
        near_sdk::test_vm_config(),
        near_sdk::RuntimeFeesConfig::test(),
        Default::default(),
        vec![promise_result]
    );
}

#[test]
fn test_deploy_global_contract() {
    let context = get_context(accounts(1));
    testing_env!(context);

    let mut contract = GlobalFactoryContract::default();
    let code = vec![0u8; 100]; // Mock bytecode
    let expected_hash = near_sdk::env::sha256_array(&code);

    contract.deploy_global_contract("test_contract".to_string(), code.clone().into()).detach();

    // Check that the contract was recorded
    let stored_hash = contract.get_global_contract_hash("test_contract".to_string());
    assert!(stored_hash.is_some());

    assert_eq!(stored_hash.unwrap(), expected_hash);
}

#[test]
#[should_panic(expected = "A global contract with this name is already registered by code hash")]
fn test_deploy_global_contract_rejects_duplicate_name() {
    let context = get_context(accounts(1));
    testing_env!(context);

    let mut contract = GlobalFactoryContract::default();
    contract.deploy_global_contract("test_contract".to_string(), vec![0u8; 100].into()).detach();
    contract.deploy_global_contract("test_contract".to_string(), vec![1u8; 100].into()).detach();
}

#[test]
#[should_panic(expected = "A global contract with this name is already registered by account ID")]
fn test_deploy_global_contract_by_account_id_rejects_duplicate_name() {
    let context = get_context(accounts(1));
    testing_env!(context);

    let mut contract = GlobalFactoryContract::default();
    contract
        .deploy_global_contract_by_account_id(
            "test_contract".to_string(),
            vec![0u8; 100].into(),
            accounts(2),
        )
        .detach();
    contract
        .deploy_global_contract_by_account_id(
            "test_contract".to_string(),
            vec![1u8; 100].into(),
            accounts(3),
        )
        .detach();
}

#[test]
fn test_failed_deploy_by_code_hash_releases_name() {
    let context = get_context(accounts(1));
    testing_env!(context);

    let mut contract = GlobalFactoryContract::default();
    let name = "test_contract".to_string();
    let code = vec![0u8; 100];
    let code_hash = near_sdk::env::sha256_array(&code);

    contract.deploy_global_contract(name.clone(), code.clone().into()).detach();
    set_promise_result(PromiseResult::Failed);
    let failed_result =
        contract.on_global_contract_deployed_by_code_hash(name.clone(), Err(PromiseError::Failed));
    assert!(matches!(failed_result, PromiseOrValue::Promise(_)));
    assert!(!contract.global_contracts_registered_by_code_hash.contains_key(&name));

    contract.deploy_global_contract(name.clone(), code.into()).detach();
    set_promise_result(PromiseResult::Successful(vec![]));
    let success_result = contract.on_global_contract_deployed_by_code_hash(name.clone(), Ok(()));
    assert!(matches!(success_result, PromiseOrValue::Value(())));
    assert_eq!(contract.get_global_contract_hash(name), Some(code_hash.into()));
}

#[test]
fn test_failed_deploy_by_account_id_releases_name() {
    let context = get_context(accounts(1));
    testing_env!(context);

    let mut contract = GlobalFactoryContract::default();
    let name = "test_contract".to_string();
    let code = vec![0u8; 100];
    let account_id = accounts(2);

    contract
        .deploy_global_contract_by_account_id(name.clone(), code.clone().into(), account_id.clone())
        .detach();
    set_promise_result(PromiseResult::Failed);
    let failed_result =
        contract.on_global_contract_deployed_by_account_id(name.clone(), Err(PromiseError::Failed));
    assert!(matches!(failed_result, PromiseOrValue::Promise(_)));
    assert!(!contract.global_contracts_registered_by_account_id.contains_key(&name));

    contract
        .deploy_global_contract_by_account_id(name.clone(), code.into(), account_id.clone())
        .detach();
    set_promise_result(PromiseResult::Successful(vec![]));
    let success_result = contract.on_global_contract_deployed_by_account_id(name.clone(), Ok(()));
    assert!(matches!(success_result, PromiseOrValue::Value(())));
    assert_eq!(contract.get_global_contract_deployer(name), Some(account_id));
}

#[test]
#[should_panic(expected = "Global contract deployment failed")]
fn test_fail_global_contract_deployment_panics() {
    let context = get_context(accounts(1));
    testing_env!(context);

    GlobalFactoryContract::default().fail_global_contract_deployment();
}

#[test]
fn test_list_global_contracts() {
    let context = get_context(accounts(1));
    testing_env!(context);

    let mut contract = GlobalFactoryContract::default();
    let code = vec![0u8; 100];

    contract.deploy_global_contract("test_contract".to_string(), code.clone().into()).detach();

    let contracts = contract.get_global_contracts_registered_by_code_hash();

    let expected_hash: Base58CryptoHash =
        "EoFMvgbdQttJ3vLsVBcgZaWbhEGrJnpqda85qtbu7LbL".parse().unwrap();

    assert_eq!(contracts.len(), 1);
    assert_eq!(contracts[0].0, "test_contract");
    assert_eq!(contracts[0].1, expected_hash);
}
