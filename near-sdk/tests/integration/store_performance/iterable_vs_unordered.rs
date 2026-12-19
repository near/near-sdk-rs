use crate::store_performance::shared::{
    Collection, DEFAULT_INDEX_OFFSET, STORE_CONTRACT, call_contract_function, perform_asserts,
    setup,
};
use serde_json::json;

// This test demonstrates the difference in gas consumption between iterable and unordered
// collections, when most of the elements have been deleted.
#[tokio::test]
#[cfg_attr(not(target_os = "linux"), ignore = "Linux only, run with --include-ignored")]
async fn iterable_vs_unordered() -> anyhow::Result<()> {
    let element_number = 300;
    let deleted_element_number = 299;
    let (_node, alice, contract_id) = setup(STORE_CONTRACT).await?;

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
