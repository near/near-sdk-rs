use super::*;
use near_sdk::test_utils::{VMContextBuilder, accounts};
use near_sdk::{AccountId, PromiseError, PromiseResult, testing_env};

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
    set_promise_result(PromiseResult::Successful(vec![]));
    contract.on_global_contract_deployed_by_code_hash(
        "test_contract".to_string(),
        expected_hash.into(),
        Ok(()),
    );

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
    let first_code = vec![0u8; 100];
    contract
        .deploy_global_contract("test_contract".to_string(), first_code.clone().into())
        .detach();
    set_promise_result(PromiseResult::Successful(vec![]));
    contract.on_global_contract_deployed_by_code_hash(
        "test_contract".to_string(),
        near_sdk::env::sha256_array(&first_code).into(),
        Ok(()),
    );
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
    set_promise_result(PromiseResult::Successful(vec![]));
    contract.on_global_contract_deployed_by_account_id(
        "test_contract".to_string(),
        accounts(2),
        Ok(()),
    );
    contract
        .deploy_global_contract_by_account_id(
            "test_contract".to_string(),
            vec![1u8; 100].into(),
            accounts(3),
        )
        .detach();
}

#[test]
#[should_panic(expected = "Global contract deployment failed")]
fn test_failed_deploy_by_code_hash_does_not_register_name() {
    let mut contract = GlobalFactoryContract::default();
    set_promise_result(PromiseResult::Failed);
    contract.on_global_contract_deployed_by_code_hash(
        "test_contract".to_string(),
        near_sdk::env::sha256_array(b"contract").into(),
        Err(PromiseError::Failed),
    );
}

#[test]
#[should_panic(expected = "Global contract deployment failed")]
fn test_failed_deploy_by_account_id_does_not_register_name() {
    let mut contract = GlobalFactoryContract::default();
    set_promise_result(PromiseResult::Failed);
    contract.on_global_contract_deployed_by_account_id(
        "test_contract".to_string(),
        accounts(2),
        Err(PromiseError::Failed),
    );
}

#[test]
#[should_panic(expected = "A global contract with this name is already registered by code hash")]
fn test_deploy_callback_rejects_name_registered_meanwhile() {
    let mut contract = GlobalFactoryContract::default();
    let name = "test_contract".to_string();
    let code_hash = near_sdk::env::sha256_array(b"contract");

    set_promise_result(PromiseResult::Successful(vec![]));
    contract.on_global_contract_deployed_by_code_hash(name.clone(), code_hash.into(), Ok(()));
    set_promise_result(PromiseResult::Successful(vec![]));
    contract.on_global_contract_deployed_by_code_hash(name, code_hash.into(), Ok(()));
}

#[test]
fn test_list_global_contracts() {
    let context = get_context(accounts(1));
    testing_env!(context);

    let mut contract = GlobalFactoryContract::default();
    let code = vec![0u8; 100];

    contract.deploy_global_contract("test_contract".to_string(), code.clone().into()).detach();
    set_promise_result(PromiseResult::Successful(vec![]));
    contract.on_global_contract_deployed_by_code_hash(
        "test_contract".to_string(),
        near_sdk::env::sha256_array(&code).into(),
        Ok(()),
    );

    let contracts = contract.get_global_contracts_registered_by_code_hash();

    let expected_hash: Base58CryptoHash =
        "EoFMvgbdQttJ3vLsVBcgZaWbhEGrJnpqda85qtbu7LbL".parse().unwrap();

    assert_eq!(contracts.len(), 1);
    assert_eq!(contracts[0].0, "test_contract");
    assert_eq!(contracts[0].1, expected_hash);
}
