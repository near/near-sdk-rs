#[path = "common/mod.rs"]
mod common;

#[tokio::test]
async fn ref_self_methods_on_default_state() -> anyhow::Result<()> {
    let wasm = common::build_test_contract("default_state").await?;
    let sandbox = near_workspaces::sandbox_with_version("2.14.0").await?;
    let contract = sandbox.dev_deploy(&wasm).await?;

    // A view call fails if the default-built state is dropped: `Lazy::new` has a write pending.
    assert_eq!(contract.view("get").await?.json::<u64>()?, 7);
    assert_eq!(contract.view("echo").args_json((5,)).await?.json::<u64>()?, 5);

    // A `#[private]` method still persists what it wrote.
    for is_new in [true, false] {
        let result = contract.call("record").args_json((1,)).transact().await?;
        assert_eq!(result.json::<bool>()?, is_new);
    }
    Ok(())
}
