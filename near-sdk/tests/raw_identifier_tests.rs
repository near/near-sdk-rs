//! `r#move` is Rust's spelling of the name `move`. The Wasm export and the JSON keys use the plain
//! name, so calls and the ABI have to use it too.

use near_sdk::mock::MockAction;
use near_sdk::test_utils::get_created_receipts;
use near_sdk::{env, ext_contract, near};

#[near(contract_state)]
#[derive(Default)]
pub struct Contract {}

#[near]
impl Contract {
    pub fn r#move(&mut self, r#type: u64) -> u64 {
        r#type
    }
}

#[ext_contract(ext_game)]
pub trait Game {
    fn r#move(&mut self, r#type: u64);
}

/// The method name and the arguments of the only call sent so far.
fn sent_call() -> (String, String) {
    let receipts = get_created_receipts();
    let [MockAction::FunctionCallWeight { method_name, args, .. }] = &receipts[0].actions[..]
    else {
        panic!("expected one function call, got {receipts:?}");
    };
    (String::from_utf8(method_name.clone()).unwrap(), String::from_utf8(args.clone()).unwrap())
}

#[test]
fn contract_ext_calls_the_exported_name() {
    Contract::ext(env::current_account_id()).r#move(1).detach();
    assert_eq!(sent_call(), ("move".to_string(), r#"{"type":1}"#.to_string()));
}

#[test]
fn ext_contract_calls_the_exported_name() {
    ext_game::ext(env::current_account_id()).r#move(1).detach();
    assert_eq!(sent_call(), ("move".to_string(), r#"{"type":1}"#.to_string()));
}

#[cfg(feature = "__abi-generate")]
#[test]
fn abi_has_the_exported_names() {
    unsafe extern "C" {
        #[allow(improper_ctypes)]
        fn __near_abi_move() -> (*const u8, usize);
    }
    let (ptr, len) = unsafe { __near_abi_move() };
    let abi: near_sdk::serde_json::Value =
        near_sdk::serde_json::from_slice(unsafe { std::slice::from_raw_parts(ptr, len) }).unwrap();
    let function = &abi["functions"][0];
    assert_eq!(function["name"], "move");
    assert_eq!(function["params"]["args"][0]["name"], "type");
}
