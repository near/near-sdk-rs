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
