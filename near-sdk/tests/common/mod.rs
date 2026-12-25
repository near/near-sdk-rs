//! Shared helpers for integration tests that need a sandbox-deployable wasm
//! artifact for `tests/test-contracts/*`.

#![allow(dead_code)]

/// Builds `tests/test-contracts/<name>/` with `cargo near build` and returns the wasm.
pub async fn build_test_contract(name: &str) -> anyhow::Result<Vec<u8>> {
    let manifest_path =
        format!("{}/tests/test-contracts/{name}/Cargo.toml", env!("CARGO_MANIFEST_DIR"));

    let artifact = tokio::task::spawn_blocking(move || {
        cargo_near_build::build_with_cli(cargo_near_build::BuildOpts {
            no_locked: true,
            // The tests don't use the ABI. Generating it needs crates that aren't in Cargo.lock,
            // so every build would query the crates.io index
            no_abi: true,
            manifest_path: Some(manifest_path.into()),
            ..Default::default()
        })
    })
    .await?
    .map_err(|e| anyhow::anyhow!("compiling test-contract `{name}`: {e:?}"))?;

    Ok(tokio::fs::read(&artifact).await?)
}
