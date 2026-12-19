use crate::store_performance::shared::{
    Collection, DEFAULT_INDEX_OFFSET, STORE_CONTRACT, call_contract_function, perform_asserts,
    setup,
};
use serde_json::json;

#[tokio::test]
#[cfg_attr(not(target_os = "linux"), ignore = "Linux only, run with --include-ignored")]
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
