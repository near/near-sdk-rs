#[path = "common/mod.rs"]
mod common;

#[tokio::test]
async fn root_state_is_the_last_write() -> anyhow::Result<()> {
    let wasm = common::build_test_contract("state_key_collision").await?;
    let sandbox = near_workspaces::sandbox_with_version("2.14.0").await?;

    for method in ["take_map", "try_take_map"] {
        let contract = sandbox.dev_deploy(&wasm).await?;
        // The map in the state has a write to `STATE` pending.
        contract.call("new").transact().await?.into_result()?;
        assert_eq!(contract.view_state().await?[&b"STATE"[..]], b"\x01\x00\x00\x00S");

        // So does the map that the method returns.
        contract.call(method).transact().await?.into_result()?;
        assert_eq!(contract.view_state().await?[&b"STATE"[..]], b"\x01\x00\x00\x00N", "{method}");
    }
    Ok(())
}
