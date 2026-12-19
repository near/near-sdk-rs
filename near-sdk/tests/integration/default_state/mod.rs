use crate::shared::build_test_contract;
use near_kit::protocol::Action;
use near_kit::rpc::Finality;
use near_kit::signer::{InMemorySigner, SecretKey};
use near_kit::transaction::{ExecutedOptimistic, Final, FunctionCall};
use near_kit::{Gas, Near, NearToken, account};
use near_sandbox::{GenesisAccount, Sandbox, SandboxConfig};
use serde_json::json;

#[tokio::test]
async fn ref_self_methods_on_default_state() -> anyhow::Result<()> {
    // Alice exists from genesis. She pays for the setup.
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

    // Create the contract account with its own key, fund it and deploy the contract, which has
    // no init method. The contract signs the calls to its `#[private]` method itself
    let wasm = build_test_contract("default_state/contract").await?;
    let contract_id = alice.account_id().sub_account("default-state")?;
    let contract_key = SecretKey::generate_ed25519();

    alice
        .transaction(&contract_id)
        .add_action(Action::create_account())
        .add_action(Action::transfer(NearToken::from_near(10)))
        .add_action(Action::add_full_access_key(contract_key.public_key()))
        .add_action(Action::deploy_contract(wasm))
        // near-kit reads the signer's key from the final block, and the contract signs with it
        .wait_until::<Final>()
        .await?
        .result()?;

    let contract = client
        .with_signer(InMemorySigner::new(contract_id.clone(), contract_key))
        .wait_until::<ExecutedOptimistic>();

    // A view call fails if the default-built state is dropped: `Lazy::new` has a write pending.
    let value: u64 = client.view(&contract_id, "get").at(Finality::Optimistic).await?;
    assert_eq!(value, 7);

    let value: u64 = client
        .view(&contract_id, "echo")
        .args(json!({ "contract": 5 }))
        .at(Finality::Optimistic)
        .await?;

    assert_eq!(value, 5);

    // A `#[private]` method still persists what it wrote.
    for is_new in [true, false] {
        let recorded_new: bool = contract
            .transaction(&contract_id)
            .add_action(
                FunctionCall::new("record").args(json!({ "value": 1 })).gas(Gas::from_tgas(1)),
            )
            .await?
            .json()?;
        assert_eq!(recorded_new, is_new);
    }

    Ok(())
}
