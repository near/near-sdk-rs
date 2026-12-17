//! A public `&self` method that runs on a contract with no stored root state gets a
//! `Default` state. Invariant: the wrapper does not drop that state, so the writes its
//! fields have pending are not made, and the method also works as a view call.
//!
//! Writes made any other way are not covered: a `store` set's `insert` and a direct
//! `env::storage_write` write right away, in `Default::default()` or in the method.
//! `#[private]` `&self` methods are not covered either: their state is dropped as usual.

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

    // No argument name collides with the wrapper's own bindings.
    assert_eq!(contract.view("echo").args_json((9,)).await?.json::<u64>()?, 9);

    // The same goes for a write the method itself leaves pending in the default state.
    contract.call("poke").args_json((3,)).transact().await?.into_result()?;
    assert!(contract.view_state().await?.is_empty(), "`poke` wrote to storage");

    // A `&mut self` method still persists the default state and all pending writes.
    contract.call("set").args_json((5,)).transact().await?.into_result()?;
    assert!(contract.view_state().await?.contains_key(&b"dropped"[..]));
    // (Not a view call: the loaded state has the field that writes when dropped.)
    assert_eq!(contract.call("sum").transact().await?.json::<u64>()?, 11);

    // A state read from storage is still dropped by a `&self` method, which makes the
    // write the method left pending.
    assert_eq!(contract.call("peek").transact().await?.json::<Option<u64>>()?, None);
    contract.call("poke").args_json((3,)).transact().await?.into_result()?;
    assert_eq!(contract.call("peek").transact().await?.json::<Option<u64>>()?, Some(3));
    Ok(())
}

/// A `#[private]` `&self` method is never a view call, so its default-built state is dropped
/// as usual, which makes the writes the method left pending.
#[tokio::test]
async fn private_ref_self_method_persists_pending_writes_on_default_state() -> anyhow::Result<()> {
    let wasm = common::build_test_contract("default_state").await?;
    let sandbox = near_workspaces::sandbox_with_version("2.14.0").await?;
    let contract = sandbox.dev_deploy(&wasm).await?;

    // No root state is ever written: each call gets a new default-built state.
    for is_new in [true, false] {
        let result = contract.call("record").args_json((1,)).transact().await?.into_result()?;
        assert_eq!(result.json::<bool>()?, is_new);
        assert!(!contract.view_state().await?.contains_key(&b"STATE"[..]));
    }
    Ok(())
}
