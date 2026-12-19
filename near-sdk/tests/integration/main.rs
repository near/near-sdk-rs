//! near-sdk's integration tests. They live in one test binary, so the dependencies link once
//! and `cargo test` runs all of them in parallel: add a module here, not a file in `tests/`.

mod abi;
mod code_size;
mod default_state;
mod deny_unknown_arguments;
mod events;
mod host_imports;
mod security;
mod serde_as;
mod shared;
mod state_key_collision;
mod store_performance;
#[cfg(feature = "universal-accounts")]
mod universal_state_init;
