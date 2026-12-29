//! The ABI has to skip the methods that a `#[cfg]` removes from the contract, and only those.
#![cfg(feature = "__abi-generate")]

use near_sdk::near;

#[near(contract_state)]
#[derive(Default)]
pub struct Contract {}

#[near]
impl Contract {
    pub fn always(&self) {}

    // `NotCompiled` does not exist, so this also checks that nothing refers to the method's types.
    #[cfg(not(feature = "__abi-generate"))]
    pub fn compiled_out(&self, arg: NotCompiled) -> NotCompiled {
        arg
    }

    #[cfg(test)]
    pub fn either(&self) -> u64 {
        1
    }

    #[cfg(not(test))]
    pub fn either(&self) -> String {
        String::new()
    }

    // The contract has this method, but the native build that generates the ABI does not.
    #[cfg(all(feature = "__abi-generate", target_arch = "wasm32"))]
    pub fn only_in_wasm(&self) {}
}

// Each pair of blocks below starts with two versions of one method. The blocks need different
// symbols, or this file does not build.
#[near]
impl Contract {
    #[cfg(test)]
    pub fn now(&self) {}

    pub fn after_enabled(&self) {}
}

#[near]
impl Contract {
    #[cfg(not(test))]
    pub fn now(&self) {}

    pub fn after_disabled(&self) {}
}

// The ABI lists both versions of `by_target`, like it does for two versions in one block.
#[near]
impl Contract {
    #[cfg(target_arch = "wasm32")]
    pub fn by_target(&self) {}
}

#[near]
impl Contract {
    #[cfg(not(target_arch = "wasm32"))]
    pub fn by_target(&self) {}
}

#[test]
fn abi_skips_methods_that_are_compiled_out() {
    unsafe extern "C" {
        #[allow(improper_ctypes)]
        fn __near_abi_always() -> (*const u8, usize);
    }
    let (ptr, len) = unsafe { __near_abi_always() };
    let abi: near_sdk::serde_json::Value =
        near_sdk::serde_json::from_slice(unsafe { std::slice::from_raw_parts(ptr, len) }).unwrap();
    let functions = abi["functions"].as_array().unwrap();
    let names: Vec<_> = functions.iter().map(|f| f["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["always", "either", "only_in_wasm"]);
    assert_eq!(functions[1]["result"]["type_schema"]["type"], "integer");
}
