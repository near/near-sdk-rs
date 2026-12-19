use crate::shared::build_test_contract;
use near_kit::protocol::Action;
use near_kit::rpc::Finality;
use near_kit::signer::InMemorySigner;
use near_kit::transaction::{ExecutedOptimistic, FunctionCall};
use near_kit::{AccountId, Gas, Near, NearToken, account};
use near_sandbox::{GenesisAccount, Sandbox, SandboxConfig};

/// The value under `STATE`, the key of the contract's root state.
async fn root_state(client: &Near, contract_id: &AccountId) -> anyhow::Result<Vec<u8>> {
    let state =
        client.rpc().view_state(contract_id, b"STATE", None, None, Finality::Optimistic).await?;

    state
        .values
        .into_iter()
        .find(|item| item.key == b"STATE")
        .map(|item| item.value)
        .ok_or_else(|| anyhow::anyhow!("`{contract_id}` has no `STATE` key"))
}

#[tokio::test]
async fn root_state_is_the_last_write() -> anyhow::Result<()> {
    // Alice exists from genesis. She pays for the setup and calls the contracts.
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

    let wasm = build_test_contract("state_key_collision/contract").await?;

    for method in ["take_map", "try_take_map"] {
        // Each method gets a fresh contract: create the account, fund it, deploy the contract and
        // initialize it. The map in the state has a write to `STATE` pending.
        let contract_id = alice.account_id().sub_account(method)?;

        alice
            .transaction(&contract_id)
            .add_action(Action::create_account())
            .add_action(Action::transfer(NearToken::from_near(10)))
            .add_action(Action::deploy_contract(wasm.clone()))
            .add_action(FunctionCall::new("new").gas(Gas::from_tgas(1)))
            .await?
            .result()?;

        assert_eq!(root_state(&client, &contract_id).await?, b"\x01\x00\x00\x00S");

        // So does the map that the method returns.
        alice
            .transaction(&contract_id)
            .add_action(FunctionCall::new(method).gas(Gas::from_tgas(1)))
            .await?
            .result()?;

        assert_eq!(root_state(&client, &contract_id).await?, b"\x01\x00\x00\x00N", "{method}");
    }
    Ok(())
}
