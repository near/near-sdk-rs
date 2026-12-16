//! Invariant: when an `#[init]` or `&mut self` method returns, the record at the
//! contract's state key is the Borsh serialization of the contract state,
//! whatever the state's fields wrote to that key when the state was dropped.

#[path = "common/mod.rs"]
mod common;

#[tokio::test]
async fn root_state_is_the_last_write() -> anyhow::Result<()> {
    let wasm = common::build_test_contract("state_key_collision").await?;
    let sandbox = near_workspaces::sandbox_with_version("2.14.0").await?;
    let contract = sandbox.dev_deploy(&wasm).await?;

    contract.call("new").transact().await?.into_result()?;
    // The first call fails to read the state if `new` left anything else at the key.
    for _ in 0..2 {
        let state: Vec<u8> = contract.call("call").transact().await?.json()?;
        assert_eq!(contract.view_state().await?[&b"STATE"[..]], state);
    }
    Ok(())
}
