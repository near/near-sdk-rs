use crate::store_performance::shared::{call_contract_function, perform_asserts, setup};
use serde_json::json;

#[tokio::test]
#[cfg_attr(not(target_os = "linux"), ignore = "Linux only, run with --include-ignored")]
async fn test_lazy() -> anyhow::Result<()> {
    let (_node, alice, contract_id) = setup("store_performance/lazy/contract").await?;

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
    perform_asserts(total_gas, "lazy:flush", Some(25));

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
