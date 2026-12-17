//! Invariant: when an `#[init]` or `&mut self` method returns, the record at the
//! contract's state key is the Borsh serialization of the contract state,
//! whatever the state's fields wrote to that key when the state was dropped.

#[path = "common/mod.rs"]
mod common;

#[tokio::test]
async fn root_state_is_the_last_write() -> anyhow::Result<()> {
    let wasm = common::build_test_contract("state_key_collision").await?;
    let sandbox = near_workspaces::sandbox_with_version("2.14.0").await?;

    // `false`: only a `LookupMap` entry collides with the state key.
    // `true`: a field that writes to the state key whenever it is dropped does too.
    for writes_on_drop in [false, true] {
        let contract = sandbox.dev_deploy(&wasm).await?;
        contract.call("new").args_json((writes_on_drop,)).transact().await?.into_result()?;
        let mut expected = b"\x01\x00\x00\x00S".to_vec();
        expected.push(writes_on_drop as u8);
        expected.extend(0u64.to_le_bytes());
        assert_eq!(contract.view_state().await?[&b"STATE"[..]], expected);

        // The first call fails to read the state if `new` left anything else at the key.
        for calls in 1..=2u64 {
            let state: Vec<u8> = contract.call("call").transact().await?.json()?;
            let storage = contract.view_state().await?;
            assert_eq!(storage[&b"STATE"[..]], state);
            // The map's entry at another key is still written.
            assert_eq!(storage[&b"S\0\0\0\0"[..]], calls.to_le_bytes());
            // A failed call writes nothing.
            assert!(contract.call("try_call").transact().await?.is_failure());
            assert_eq!(contract.view_state().await?[&b"STATE"[..]], state);
        }
    }
    Ok(())
}

/// A collection that a `&mut self` method returns is dropped by the wrapper. Its pending
/// write to the state key must not replace the root state either.
#[tokio::test]
async fn returned_collection_is_dropped_before_the_root_state_write() -> anyhow::Result<()> {
    let wasm = common::build_test_contract("state_key_collision").await?;
    let sandbox = near_workspaces::sandbox_with_version("2.14.0").await?;

    // The plain wrapper, then the `#[handle_result]` one.
    for method in ["take_map", "try_take_map"] {
        let contract = sandbox.dev_deploy(&wasm).await?;
        contract.call("new").args_json((false,)).transact().await?.into_result()?;
        let returned = contract.call(method).transact().await?.into_result()?;
        // The returned map serializes as its prefix.
        assert_eq!(returned.borsh::<Vec<u8>>()?, b"S");

        // The state the method left: a map with the prefix `N`, no write on drop, one call.
        let mut expected = b"\x01\x00\x00\x00N\x00".to_vec();
        expected.extend(1u64.to_le_bytes());
        assert_eq!(contract.view_state().await?[&b"STATE"[..]], expected, "after `{method}`");
        assert_eq!(contract.view("calls").await?.json::<u64>()?, 1);
    }
    Ok(())
}

/// A `&mut self` method that returns a `Promise` still returns that promise's result, and
/// the promise still runs after the root state is written. One that returns a reference
/// into the state still compiles and returns the value.
#[tokio::test]
async fn returned_promise_and_reference_still_work() -> anyhow::Result<()> {
    let wasm = common::build_test_contract("state_key_collision").await?;
    let sandbox = near_workspaces::sandbox_with_version("2.14.0").await?;
    let contract = sandbox.dev_deploy(&wasm).await?;
    contract.call("new").args_json((false,)).transact().await?.into_result()?;

    for (method, calls) in [("call_then_calls", 1), ("try_call_then_calls", 2)] {
        let result = contract.call(method).max_gas().transact().await?.into_result()?;
        assert_eq!(result.json::<u64>()?, calls, "`{method}`");
        assert_eq!(contract.view("calls").await?.json::<u64>()?, calls);
    }

    for (method, calls) in [("call_ref", 3), ("try_call_ref", 4)] {
        let result = contract.call(method).transact().await?.into_result()?;
        assert_eq!(result.json::<u64>()?, calls, "`{method}`");
        assert_eq!(contract.view("calls").await?.json::<u64>()?, calls);
    }
    Ok(())
}

/// A hand-written `ContractState` impl that overrides `state_write` and `state_read` keeps
/// its stored format: generated wrappers write the state through `state_write`.
#[tokio::test]
async fn hand_written_state_format_is_kept() -> anyhow::Result<()> {
    let wasm = common::build_test_contract("state_custom_format").await?;
    let sandbox = near_workspaces::sandbox_with_version("2.14.0").await?;
    let contract = sandbox.dev_deploy(&wasm).await?;

    for calls in 1..=3u32 {
        // Every call after the first fails if the first did not write the format that
        // `state_read` expects.
        let result = contract.call("call").transact().await?.into_result()?;
        assert_eq!(result.json::<u32>()?, calls);
        // The version byte, then the state.
        let mut expected = vec![99];
        expected.extend(calls.to_le_bytes());
        assert_eq!(contract.view_state().await?[&b"STATE"[..]], expected);
        assert_eq!(contract.view("calls").await?.json::<u32>()?, calls);
    }
    Ok(())
}
