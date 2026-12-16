//! A `&self` method that runs on a contract with no stored root state gets a
//! `Default` state. Invariant: such a method writes nothing to storage, whatever
//! the state's fields do when dropped, so it also works as a view call.

#[path = "common/mod.rs"]
mod common;

#[tokio::test]
async fn ref_self_methods_write_nothing_on_default_state() -> anyhow::Result<()> {
    let wasm = common::build_test_contract("default_state").await?;
    let sandbox = near_workspaces::sandbox_with_version("2.14.0").await?;
    let contract = sandbox.dev_deploy(&wasm).await?;

    // One method per wrapper shape: value return, no return, `#[handle_result]`.
    for method in ["sum", "touch", "try_sum"] {
        // A view call rejects any storage write.
        let view = contract.view(method).await?;
        // A transaction accepts writes, so check that none were made.
        let call = contract.call(method).transact().await?.into_result()?;
        assert!(contract.view_state().await?.is_empty(), "`{method}` wrote to storage");
        if method != "touch" {
            assert_eq!(view.json::<u64>()?, 7);
            assert_eq!(call.json::<u64>()?, 7);
        }
    }

    // A `&mut self` method still persists the default state and all pending writes.
    contract.call("set").args_json((5,)).transact().await?.into_result()?;
    assert!(contract.view_state().await?.contains_key(&b"dropped"[..]));
    // (Not a view call: the loaded state has the field that writes when dropped.)
    assert_eq!(contract.call("sum").transact().await?.json::<u64>()?, 11);
    Ok(())
}
