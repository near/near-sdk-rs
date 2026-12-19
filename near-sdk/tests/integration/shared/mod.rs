//! Helpers used by several test modules.

/// Builds the contract in `tests/integration/<contract_dir>/` with `cargo near build` and
/// returns the wasm.
pub async fn build_test_contract(contract_dir: &str) -> anyhow::Result<Vec<u8>> {
    let manifest_path =
        format!("{}/tests/integration/{contract_dir}/Cargo.toml", env!("CARGO_MANIFEST_DIR"));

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
    .map_err(|e| anyhow::anyhow!("compiling test contract `{contract_dir}`: {e:?}"))?;

    Ok(tokio::fs::read(&artifact).await?)
}
