//! The ABI has to skip the methods that a `#[cfg]` removes.
#![cfg(feature = "__abi-generate")]

use near_sdk::near;

#[near(contract_state)]
#[derive(Default)]
pub struct Contract {}

#[near]
impl Contract {
    pub fn always(&self) {}

    // `NotCompiled` does not exist, so this also checks that nothing refers to the method's types.
    #[cfg(not(test))]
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
    assert_eq!(names, ["always", "either"]);
    assert_eq!(functions[1]["result"]["type_schema"]["type"], "integer");
}
