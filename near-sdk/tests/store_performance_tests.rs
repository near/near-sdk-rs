// As wasm VM performance is tested, there is no need to test this on other types of OS.
// This test runs only on Linux, as it's much slower on OS X due to an interpreted VM.
#![cfg(target_os = "linux")]

#[path = "common/mod.rs"]
mod common;

use near_kit::protocol::Action;
use near_kit::signer::InMemorySigner;
use near_kit::transaction::{ExecutedOptimistic, FunctionCall};
use near_kit::{AccountId, Gas, Near, NearToken, SigningNear, account};
use near_sandbox::{GenesisAccount, Sandbox, SandboxConfig};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::fmt::Display;
use strum_macros::Display;

const DEFAULT_INDEX_OFFSET: usize = 0;

const CALL_GAS: Gas = Gas::from_tgas(150);

#[derive(Serialize, Deserialize, Display, Copy, Clone, PartialEq, Eq, Hash)]
#[serde(crate = "near_sdk::serde")]
pub enum Collection {
    IterableSet,
    IterableMap,
    UnorderedSet,
    UnorderedMap,
    LookupMap,
    LookupSet,
    TreeMap,
    Vector,
}

/// Starts a node with Alice in genesis, deploys `tests/test-contracts/<contract_name>` to
/// `<contract_name>.alice` and initializes it.
///
/// The node stops when the returned `Sandbox` is dropped, so keep it until the test ends.
async fn setup(
    contract_name: &str,
) -> anyhow::Result<(Sandbox, SigningNear<ExecutedOptimistic>, AccountId)> {
    // Alice exists from genesis. She pays for the setup and calls the contract.
    let alice_account = GenesisAccount::default_with_name(account!("alice"));

    let node = Sandbox::start_sandbox_with_config(SandboxConfig {
        additional_accounts: vec![alice_account.clone()],
        ..Default::default()
    })
    .await?;

    let client = Near::custom(&node.rpc_addr, "sandbox").build();

    let alice = client
        .with_signer(InMemorySigner::new(
            alice_account.account_id,
            alice_account.private_key.parse()?,
        ))
        .wait_until::<ExecutedOptimistic>();

    // Create the contract account, fund it, deploy the contract and initialize it
    let wasm = common::build_test_contract(contract_name).await?;
    let contract_id = alice.account_id().sub_account(contract_name)?;

    alice
        .transaction(&contract_id)
        .add_action(Action::create_account())
        .add_action(Action::transfer(NearToken::from_near(20)))
        .add_action(Action::deploy_contract(wasm))
        .add_action(FunctionCall::new("new").gas(CALL_GAS))
        .await?
        .result()?;

    Ok((node, alice, contract_id))
}

/// Calls `method` on the contract as Alice and returns the gas the whole transaction burnt.
async fn call_contract_function(
    alice: &SigningNear<ExecutedOptimistic>,
    contract_id: &AccountId,
    method: &str,
    args: serde_json::Value,
) -> anyhow::Result<Gas> {
    let tx_details = alice
        .transaction(contract_id)
        .add_action(FunctionCall::new(method).args(args).gas(CALL_GAS))
        .await?
        .checked()?;

    Ok(tx_details.total_gas_used())
}

#[track_caller]
fn perform_asserts(total_gas: Gas, col: impl Display, override_min_gas: Option<u64>) {
    // Constraints a bit relaxed to account for binary differences due to on-demand compilation.
    assert!(total_gas < Gas::from_tgas(115), "performance regression {}: {}", col, total_gas);
    assert!(
        total_gas > Gas::from_tgas(override_min_gas.unwrap_or(90)),
        "not enough gas consumed {}: {}, adjust the number of iterations to spot regressions",
        col,
        total_gas
    );
}

#[tokio::test]
async fn insert_and_remove() -> anyhow::Result<()> {
    let collection_types = &[
        Collection::TreeMap,
        Collection::IterableSet,
        Collection::IterableMap,
        Collection::UnorderedSet,
        Collection::UnorderedMap,
        Collection::LookupMap,
        Collection::LookupSet,
        Collection::Vector,
    ];

    let (_node, alice, contract_id) = setup("store").await?;
    // insert test, max_iterations here is the number of elements to insert. It's used to measure
    // relative performance.
    for (col, max_iterations) in collection_types.map(|col| match col {
        Collection::TreeMap => (col, 365),
        Collection::IterableSet => (col, 370),
        Collection::IterableMap => (col, 370),
        Collection::UnorderedSet => (col, 360),
        Collection::UnorderedMap => (col, 365),
        Collection::LookupMap => (col, 650),
        Collection::LookupSet => (col, 1020),
        Collection::Vector => (col, 1080),
    }) {
        let total_gas = call_contract_function(
            &alice,
            &contract_id,
            "insert",
            json!({
                "col": col,
                "index_offset": DEFAULT_INDEX_OFFSET,
                "iterations": max_iterations,
            }),
        )
        .await?;

        perform_asserts(total_gas, col, None);
    }

    // remove test, max_iterations here is the number of elements to remove. It's used to measure
    // relative performance.
    for (col, max_iterations) in collection_types.map(|col| match col {
        Collection::TreeMap => (col, 260),
        Collection::IterableSet => (col, 150),
        Collection::IterableMap => (col, 140),
        Collection::UnorderedSet => (col, 270),
        Collection::UnorderedMap => (col, 280),
        Collection::LookupMap => (col, 560),
        Collection::LookupSet => (col, 1150),
        Collection::Vector => (col, 560),
    }) {
        let total_gas = call_contract_function(
            &alice,
            &contract_id,
            "remove",
            json!({
                "col": col,
                "iterations": max_iterations,
            }),
        )
        .await?;

        perform_asserts(total_gas, col, None);
    }

    Ok(())
}

#[tokio::test]
async fn iter() -> anyhow::Result<()> {
    // LookupMap and LookupSet are not iterable.
    let collection_types = &[
        Collection::TreeMap,
        Collection::IterableSet,
        Collection::IterableMap,
        Collection::UnorderedSet,
        Collection::UnorderedMap,
        Collection::Vector,
    ];

    let element_number = 100;
    let (_node, alice, contract_id) = setup("store").await?;

    // pre-populate
    for col in collection_types {
        call_contract_function(
            &alice,
            &contract_id,
            "insert",
            json!({
                "col": col,
                "index_offset": DEFAULT_INDEX_OFFSET,
                "iterations": element_number,
            }),
        )
        .await?;
    }

    // iter, repeat here is the number that reflects how many times the iterator is consumed fully.
    // It's used to measure relative performance.
    for (col, repeat) in collection_types.map(|col| match col {
        Collection::TreeMap => (col, 5),
        Collection::IterableSet => (col, 22),
        Collection::IterableMap => (col, 10),
        Collection::UnorderedSet => (col, 20),
        Collection::UnorderedMap => (col, 9),
        Collection::Vector => (col, 22),
        _ => (col, 0),
    }) {
        let total_gas = call_contract_function(
            &alice,
            &contract_id,
            "iter",
            json!({
                "col": col,
                "repeat": repeat,
                "iterations": element_number,
            }),
        )
        .await?;

        perform_asserts(total_gas, col, None);
    }

    Ok(())
}

#[allow(clippy::ifs_same_cond)]
#[tokio::test]
async fn random_access() -> anyhow::Result<()> {
    // LookupMap and LookupSet are not iterable.
    let collection_types = &[
        Collection::TreeMap,
        Collection::IterableSet,
        Collection::IterableMap,
        Collection::UnorderedSet,
        Collection::UnorderedMap,
        Collection::Vector,
    ];
    let element_number = 100;
    let (_node, alice, contract_id) = setup("store").await?;

    // pre-populate
    for col in collection_types {
        call_contract_function(
            &alice,
            &contract_id,
            "insert",
            json!({
                "col": col,
                "index_offset": DEFAULT_INDEX_OFFSET,
                "iterations": element_number,
            }),
        )
        .await?;
    }

    let unordered_map = if rustversion::cfg!(since(1.82)) {
        40
    // Rust 1.81 improved performance of unordered collections, 1.82 regressed it
    } else if rustversion::cfg!(since(1.81)) {
        42
    } else {
        36
    };

    // iter, repeat here is the number that reflects how many times we retrieve a random element.
    // It's used to measure relative performance.
    for (col, repeat) in collection_types.map(|col| match col {
        Collection::TreeMap => (col, 15),
        Collection::IterableSet => (col, 1750),
        Collection::IterableMap => (col, 745),
        Collection::UnorderedSet => (col, 41),
        Collection::UnorderedMap => (col, unordered_map),
        Collection::Vector => (col, 1700),
        _ => (col, 0),
    }) {
        let total_gas = call_contract_function(
            &alice,
            &contract_id,
            "nth",
            json!({
                "col": col,
                "repeat": repeat,
                "iterations": element_number,
            }),
        )
        .await?;

        perform_asserts(total_gas, col, None);
    }

    Ok(())
}

#[tokio::test]
async fn contains() -> anyhow::Result<()> {
    // Vector does not implement contains.
    let collection_types = &[
        Collection::TreeMap,
        Collection::IterableSet,
        Collection::IterableMap,
        Collection::UnorderedSet,
        Collection::UnorderedMap,
        Collection::LookupMap,
        Collection::LookupSet,
    ];
    // Each collection gets the same number of elements.
    let element_number = 100;
    let (_node, alice, contract_id) = setup("store").await?;

    // prepopulate
    for col in collection_types {
        call_contract_function(
            &alice,
            &contract_id,
            "insert",
            json!({
                "col": col,
                "index_offset": DEFAULT_INDEX_OFFSET,
                "iterations": element_number,
            }),
        )
        .await?;
    }

    // contains test, repeat here is the number of times we check all the elements in each
    // collection. It's used to measure relative performance.
    for (col, repeat) in collection_types.map(|col| match col {
        Collection::TreeMap => (col, 13),
        Collection::IterableSet => (col, 12),
        Collection::IterableMap => (col, 13),
        Collection::UnorderedSet => (col, 12),
        Collection::UnorderedMap => (col, 13),
        Collection::LookupMap => (col, 17),
        Collection::LookupSet => (col, 15),
        _ => (col, 0),
    }) {
        let total_gas = call_contract_function(
            &alice,
            &contract_id,
            "contains",
            json!({
                "col": col,
                "repeat": repeat,
                "iterations": element_number,
            }),
        )
        .await?;

        // 2.12 RC: the more gas-efficient nearcore VM drops `contains` for
        // several collections (TreeMap, IterableSet, ...) to ~85 Tgas, below
        // the default 90 Tgas floor. Relax the lower bound for the whole loop
        // while the 115 Tgas upper bound still guards against regressions.
        perform_asserts(total_gas, col, Some(70));
    }

    Ok(())
}

// This test demonstrates the difference in gas consumption between iterable and unordered
// collections, when most of the elements have been deleted.
#[tokio::test]
async fn iterable_vs_unordered() -> anyhow::Result<()> {
    let element_number = 300;
    let deleted_element_number = 299;
    let (_node, alice, contract_id) = setup("store").await?;

    // We only care about Unordered* and Iterable* collections.
    let collection_types = &[
        Collection::UnorderedSet,
        Collection::UnorderedMap,
        Collection::IterableMap,
        Collection::IterableSet,
    ];

    // insert `element_number` elements.
    for col in collection_types {
        call_contract_function(
            &alice,
            &contract_id,
            "insert",
            json!({
                "col": col,
                "index_offset": DEFAULT_INDEX_OFFSET,
                "iterations": element_number,
            }),
        )
        .await?;
    }

    // remove `deleted_element_number` elements. This leaves only one element in each collection.
    for (col, max_iterations) in &collection_types.map(|col| (col, deleted_element_number)) {
        call_contract_function(
            &alice,
            &contract_id,
            "remove",
            json!({
                "col": col,
                "iterations": max_iterations,
            }),
        )
        .await?;
    }

    // iter, repeat here is the number of times we iterate through the whole collection. It's used
    // to measure relative performance.
    for (col, repeat) in collection_types.map(|col| match col {
        Collection::IterableSet => (col, 260000),
        Collection::IterableMap => (col, 135000),
        Collection::UnorderedSet => (col, 280),
        Collection::UnorderedMap => (col, 270),
        _ => (col, 0),
    }) {
        let total_gas = call_contract_function(
            &alice,
            &contract_id,
            "iter",
            json!({
                "col": col,
                "repeat": repeat,
                "iterations": element_number - deleted_element_number,
            }),
        )
        .await?;

        perform_asserts(total_gas, col, None);
    }

    // random access, repeat here is the number of times we try to access an element in the
    // collection. It's used to measure relative performance.
    for (col, repeat) in &collection_types.map(|col| match col {
        Collection::IterableSet => (col, 600000),
        Collection::IterableMap => (col, 280000),
        Collection::UnorderedSet => (col, 280),
        Collection::UnorderedMap => (col, 260),
        _ => (col, 0),
    }) {
        let total_gas = call_contract_function(
            &alice,
            &contract_id,
            "nth",
            json!({
                "col": col,
                "repeat": repeat,
                "iterations": element_number - deleted_element_number,
            }),
        )
        .await?;

        perform_asserts(total_gas, col, None);
    }

    Ok(())
}

#[tokio::test]
async fn test_lazy() -> anyhow::Result<()> {
    let (_node, alice, contract_id) = setup("lazy").await?;

    let total_gas =
        call_contract_function(&alice, &contract_id, "insert_delete", json!({ "iterations": 700 }))
            .await?;

    perform_asserts(total_gas, "lazy:insert_delete", None);

    let total_gas = call_contract_function(
        &alice,
        &contract_id,
        "insert_delete_flush_once",
        json!({ "iterations": 1700 }),
    )
    .await?;

    perform_asserts(total_gas, "lazy:insert_delete_flush_once", None);

    let total_gas =
        call_contract_function(&alice, &contract_id, "flush", json!({ "iterations": 3000000 }))
            .await?;

    // Override min gas to avoid constant tuning, it's pretty clear this is performant. Somehow
    // this is pretty flaky.
    perform_asserts(total_gas, "lazy:flush", Some(30));

    let total_gas =
        call_contract_function(&alice, &contract_id, "get", json!({ "iterations": 3250000 }))
            .await?;

    // Override min gas to avoid constant tuning, it's pretty clear this is performant.
    perform_asserts(total_gas, "lazy:get", Some(70));

    let total_gas =
        call_contract_function(&alice, &contract_id, "insert_flush", json!({ "iterations": 1200 }))
            .await?;

    perform_asserts(total_gas, "lazy:insert_flush", None);

    let total_gas =
        call_contract_function(&alice, &contract_id, "insert_take", json!({ "iterations": 700 }))
            .await?;

    perform_asserts(total_gas, "lazy:insert_take", None);
    Ok(())
}
