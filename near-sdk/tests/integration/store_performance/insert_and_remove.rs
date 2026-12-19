use crate::store_performance::shared::{
    Collection, DEFAULT_INDEX_OFFSET, STORE_CONTRACT, call_contract_function, perform_asserts,
    setup,
};
use serde_json::json;

#[tokio::test]
#[cfg_attr(not(target_os = "linux"), ignore = "Linux only, run with --include-ignored")]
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

    let (_node, alice, contract_id) = setup(STORE_CONTRACT).await?;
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
