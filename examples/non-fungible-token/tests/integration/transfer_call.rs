use near_kit::protocol::Action;
use near_kit::rpc::Finality;
use near_kit::signer::{InMemorySigner, SecretKey};
use near_kit::transaction::{ExecutedOptimistic, FunctionCall};
use near_kit::{AccountId, Gas, NearToken, SigningNear};
use near_sandbox::Sandbox;
use serde_json::json;
use test_case::test_case;

use crate::shared::{
    NftTransfer, ONE_YOCTO, TOKEN_ID, approval_deposit, build_contract, deploy_receiver, failures,
    nft_token, nft_transfers,
};

/// Runs the shared setup and deploys the token receiver contract to `token-receiver.alice`.
async fn setup() -> anyhow::Result<(Sandbox, SigningNear<ExecutedOptimistic>, AccountId, AccountId)>
{
    let (node, alice, _, nft_contract_id) = crate::shared::setup().await?;

    let token_receiver_id =
        deploy_receiver(&alice, &nft_contract_id, "test-token-receiver", "token-receiver").await?;

    Ok((node, alice, nft_contract_id, token_receiver_id))
}

/// `nft_transfer_call` that sends `TOKEN_ID` to `token_receiver_id` with `msg`.
///
/// The token receiver returns the token for `"return-it-now"` and `"return-it-later"`, keeps
/// it for `"keep-it-now"` and `"keep-it-later"` and panics on any other `msg`. For the
/// `-later` messages, it answers in a cross-contract call to itself.
fn transfer_call(token_receiver_id: &AccountId, msg: &str) -> FunctionCall {
    FunctionCall::new("nft_transfer_call")
        .args(json!({
            "receiver_id": token_receiver_id,
            "token_id": TOKEN_ID,
            "memo": "transfer & call",
            "msg": msg,
        }))
        .gas(Gas::from_tgas(30))
        .deposit(ONE_YOCTO)
}

#[test_case("return-it-now", false ; "return_it_now")]
#[test_case("return-it-later", false ; "return_it_later")]
#[test_case("keep-it-now", true ; "keep_it_now")]
#[test_case("keep-it-later", true ; "keep_it_later")]
#[tokio::test]
async fn test_transfer_call(msg: &str, kept: bool) -> anyhow::Result<()> {
    let (_node, alice, nft_contract_id, token_receiver_id) = setup().await?;

    let tx_details = alice
        .transaction(&nft_contract_id)
        .add_action(transfer_call(&token_receiver_id, msg))
        .await?
        .checked()?;

    // A receiver that panics also gets the token back, so make sure nothing failed
    let failures = failures(&tx_details);

    assert!(failures.is_empty(), "{failures:?}");

    // `nft_transfer_call` returns whether the receiver kept the token
    let transferred: bool = tx_details.json()?;

    assert_eq!(transferred, kept);

    let mut expected =
        vec![NftTransfer::new(alice.account_id(), &token_receiver_id, Some("transfer & call"))];

    if !kept {
        // The token contract gives the token back to Alice
        expected.push(NftTransfer::new(&token_receiver_id, alice.account_id(), None));
    }

    assert_eq!(nft_transfers(&tx_details, &nft_contract_id)?, expected);

    let owner_id = if kept { &token_receiver_id } else { alice.account_id() };

    assert_eq!(nft_token(alice.near(), &nft_contract_id).await?.owner_id, *owner_id);

    Ok(())
}

#[tokio::test]
async fn test_transfer_call_receiver_panics() -> anyhow::Result<()> {
    let (_node, alice, nft_contract_id, token_receiver_id) = setup().await?;

    // The token receiver panics on a `msg` it doesn't know, so the token goes back to Alice
    let tx_details = alice
        .transaction(&nft_contract_id)
        .add_action(transfer_call(&token_receiver_id, "incorrect message"))
        .await?;

    assert_eq!(failures(&tx_details), ["unsupported msg"]);

    let transferred: bool = tx_details.json()?;

    assert!(!transferred);

    assert_eq!(
        nft_transfers(&tx_details, &nft_contract_id)?,
        [
            NftTransfer::new(alice.account_id(), &token_receiver_id, Some("transfer & call")),
            NftTransfer::new(&token_receiver_id, alice.account_id(), None),
        ]
    );

    assert_eq!(nft_token(alice.near(), &nft_contract_id).await?.owner_id, *alice.account_id());

    Ok(())
}

#[tokio::test]
async fn test_transfer_call_not_enough_gas() -> anyhow::Result<()> {
    let (_node, alice, nft_contract_id, token_receiver_id) = setup().await?;

    // `nft_transfer_call` reserves 17 Tgas for `nft_resolve_transfer`, so with 15 Tgas in all
    // it fails before it calls the token receiver
    let tx_details = alice
        .transaction(&nft_contract_id)
        .add_action(transfer_call(&token_receiver_id, "keep-it-now").gas(Gas::from_tgas(15)))
        .await?;

    assert_eq!(failures(&tx_details), ["Exceeded the prepaid gas."]);

    // The failed call logs no events, and Alice keeps the token
    assert_eq!(nft_transfers(&tx_details, &nft_contract_id)?, []);
    assert_eq!(nft_token(alice.near(), &nft_contract_id).await?.owner_id, *alice.account_id());

    Ok(())
}

/// The costliest return: a 256-byte token id, 32 approvals of the owner to restore and 32 of
/// a NEAR-implicit receiver to refund.
#[tokio::test]
async fn test_transfer_call_returns_the_costliest_token() -> anyhow::Result<()> {
    let (_node, alice, _, nft_contract_id) = crate::shared::setup().await?;
    let token_id = "x".repeat(256);

    // The transfer creates the implicit account
    let receiver = alice.with_signer(InMemorySigner::implicit(SecretKey::generate_ed25519())?);
    alice
        .transaction(receiver.account_id())
        .add_action(Action::transfer(NearToken::from_near(20)))
        .await?
        .result()?;

    alice
        .transaction(&nft_contract_id)
        .add_action(
            FunctionCall::new("nft_mint")
                .args(json!({
                    "token_id": token_id,
                    "token_owner_id": alice.account_id(),
                    "token_metadata": {},
                }))
                .gas(Gas::from_tgas(30))
                .deposit(NearToken::from_millinear(100)),
        )
        .await?
        .result()?;
    for half in [0..16, 16..32] {
        let mut tx = alice.transaction(&nft_contract_id);
        for n in half {
            let account_id: AccountId = format!("{n:064x}").parse()?;
            tx = tx.add_action(
                FunctionCall::new("nft_approve")
                    .args(json!({ "token_id": token_id, "account_id": account_id }))
                    .gas(Gas::from_tgas(40))
                    .deposit(approval_deposit(&account_id)),
            );
        }
        tx.await?.result()?;
    }

    receiver
        .transaction(receiver.account_id())
        .add_action(Action::deploy_contract(build_contract("test-token-receiver").await?))
        .add_action(
            FunctionCall::new("new")
                .args(json!({ "non_fungible_token_account_id": nft_contract_id }))
                .gas(Gas::from_tgas(1)),
        )
        .await?
        .result()?;

    let token = || async {
        let token: serde_json::Value = alice
            .near()
            .view(&nft_contract_id, "nft_token")
            .args(json!({ "token_id": token_id }))
            .at(Finality::Optimistic)
            .await?;
        anyhow::Ok(token)
    };
    let token_before = token().await?;

    let tx_details = alice
        .transaction(&nft_contract_id)
        .add_action(
            FunctionCall::new("nft_transfer_call")
                .args(json!({
                    "receiver_id": receiver.account_id(),
                    "token_id": token_id,
                    "msg": "approve-and-return-it",
                }))
                .gas(Gas::from_tgas(900))
                .deposit(ONE_YOCTO),
        )
        .await?;

    // If `nft_resolve_transfer` runs out of gas, the receiver keeps the token
    assert_eq!(failures(&tx_details), [] as [&str; 0]);
    assert_eq!(token().await?, token_before);

    Ok(())
}
