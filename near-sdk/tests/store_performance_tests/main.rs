// As wasm VM performance is tested, there is no need to test this on other types of OS.
// The tests run only on Linux, as they used to be much slower on macOS CI. Elsewhere they are
// ignored: run them with `--include-ignored`.

mod contains;
mod insert_and_remove;
mod iter;
mod iterable_vs_unordered;
mod lazy;
mod random_access;
mod shared;
