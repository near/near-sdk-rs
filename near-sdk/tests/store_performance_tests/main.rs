// As wasm VM performance is tested, there is no need to test this on other types of OS.
// This test runs only on Linux, as it's much slower on OS X due to an interpreted VM.
#![cfg(target_os = "linux")]

mod contains;
mod insert_and_remove;
mod iter;
mod iterable_vs_unordered;
mod lazy;
mod random_access;
mod shared;
