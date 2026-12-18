//! Regular smart contract.

use near_sdk::near;

// Named like a method below: a call must reach this function, not the method's wasm export.
mod imported {
    pub fn check() {
        near_sdk::env::panic_str("the imported check ran");
    }
}
use imported::*;

#[derive(Default)]
#[near(contract_state)]
struct Incrementer {
    value: u32,
}

// The trait path names `Self` and, like the export's own struct, `Input`.
trait Input<T> {
    fn reset(value: u32) -> Self;
}

#[near]
impl Input<Self> for Incrementer {
    #[init(ignore_state)]
    fn reset(value: u32) -> Self {
        Self { value }
    }
}

impl Incrementer {
    #[allow(dead_code)]
    fn reset(_value: u32) -> Self {
        Self { value: 0 }
    }
}

#[near]
impl Incrementer {
    #[init]
    #[deny_unknown_arguments]
    pub fn new(starting_value: u32) -> Self {
        Self { value: starting_value }
    }

    #[deny_unknown_arguments]
    pub fn inc(&mut self, by: u32) {
        self.value += by;
    }

    /// Calls `inc_view`, which replies with a number, then `on_reply`.
    pub fn call_inc_view(&self) -> near_sdk::Promise {
        let call = |method: &str, args: &[u8]| {
            near_sdk::Promise::new(near_sdk::env::current_account_id()).function_call(
                method,
                args.to_vec(),
                near_sdk::NearToken::from_near(0),
                near_sdk::Gas::from_tgas(5),
            )
        };
        call("inc_view", br#"{"by":1}"#).then(call("on_reply", b""))
    }

    #[private]
    pub fn on_reply(&self, #[callback_result] reply: Result<(), near_sdk::PromiseError>) -> bool {
        reply.is_ok()
    }

    #[deny_unknown_arguments]
    pub fn inc_view(&self, by: u32) -> u32 {
        self.value + by
    }

    pub fn check(&self) {}

    pub fn call_imported_check(&self) -> u32 {
        check();
        self.value
    }
}
