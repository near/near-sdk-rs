use crate::store_performance::shared::{
    Collection, DEFAULT_INDEX_OFFSET, STORE_CONTRACT, call_contract_function, perform_asserts,
    setup,
};
use serde_json::json;

#[allow(clippy::ifs_same_cond)]
#[tokio::test]
#[cfg_attr(not(target_os = "linux"), ignore = "Linux only, run with --include-ignored")]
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
    let (_node, alice, contract_id) = setup(STORE_CONTRACT).await?;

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
