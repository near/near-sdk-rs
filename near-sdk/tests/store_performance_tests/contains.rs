use crate::shared::{
    Collection, DEFAULT_INDEX_OFFSET, call_contract_function, perform_asserts, setup,
};
use serde_json::json;

#[tokio::test]
#[cfg_attr(not(target_os = "linux"), ignore = "Linux only, run with --include-ignored")]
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
