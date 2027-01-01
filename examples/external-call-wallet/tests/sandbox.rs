//! Runs the wallet's `__external_call` on a nearcore 2.15.0 sandbox, the first release with
//! external contract calls (NEP-667, protocol version 89).

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use borsh::BorshSerialize;
use near_crypto::{InMemorySigner, KeyType, SecretKey, Signature, Signer};
use near_jsonrpc_client::errors::{
    JsonRpcError, JsonRpcServerError, JsonRpcServerResponseStatusError,
};
use near_jsonrpc_client::{JsonRpcClient, methods};
use near_jsonrpc_primitives::types::query::{QueryResponseKind, RpcQueryError};
use near_jsonrpc_primitives::types::transactions::{
    RpcTransactionError, TimeoutErrorCause, TransactionInfo,
};
use near_primitives::action::{
    Action, CreateAccountAction, DeployContractAction, FunctionCallAction, TransferAction,
};
use near_primitives::errors::{ActionErrorKind, FunctionCallError, TxExecutionError};
use near_primitives::hash::CryptoHash;
use near_primitives::transaction::{EccTransaction, SignedTransaction};
use near_primitives::types::{AccountId, BlockReference, Finality, FunctionArgs};
use near_primitives::views::{
    ExecutionStatusView, FinalExecutionOutcomeView, FinalExecutionStatus, QueryRequest,
    TxExecutionStatus,
};
use near_sandbox::{GenesisAccount, Sandbox, SandboxConfig};

/// The sandbox release under test. 2.15.0 is the first with external contract calls.
const SANDBOX_VERSION: &str = "2.15.0";
const ECC_PROTOCOL_VERSION: u32 = 89;
/// An external call's run may burn at most this much gas, fees and contract loading included.
const ECC_GAS_LIMIT: u64 = 20_000_000_000_000;
const NEAR: u128 = 10u128.pow(24);

/// What the key holder signs: the wallet's `Request`, in the same borsh layout.
#[derive(BorshSerialize)]
struct Request {
    chain_id: String,
    wallet_id: String,
    nonce: u64,
    expires_at: u64,
    receiver_id: String,
    amount: u128,
}

/// Builds this crate's contract with `cargo near` and returns the wasm.
async fn build_contract() -> anyhow::Result<Vec<u8>> {
    tokio::task::spawn_blocking(|| -> anyhow::Result<Vec<u8>> {
        let artifact = cargo_near_build::build_with_cli(cargo_near_build::BuildOpts {
            no_locked: true,
            // The tests don't use the ABI. Generating it needs crates that aren't in Cargo.lock,
            // so every build would query the crates.io index
            no_abi: true,
            manifest_path: Some(concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml").into()),
            ..Default::default()
        })
        .map_err(|e| anyhow::anyhow!("cargo near build: {e:?}"))?;

        Ok(std::fs::read(&artifact)?)
    })
    .await?
}

struct Env {
    client: JsonRpcClient,
    chain_id: String,
}

impl Env {
    async fn balance(&self, account_id: &AccountId) -> anyhow::Result<u128> {
        let response = self
            .client
            .call(methods::query::RpcQueryRequest {
                block_reference: BlockReference::Finality(Finality::Final),
                request: QueryRequest::ViewAccount { account_id: account_id.clone() },
            })
            .await?;
        match response.kind {
            QueryResponseKind::ViewAccount(account) => Ok(account.amount.as_yoctonear()),
            other => anyhow::bail!("unexpected query response: {other:?}"),
        }
    }

    async fn view_nonce(&self, wallet_id: &AccountId) -> anyhow::Result<Option<u64>> {
        let response = self
            .client
            .call(methods::query::RpcQueryRequest {
                block_reference: BlockReference::Finality(Finality::Final),
                request: QueryRequest::CallFunction {
                    account_id: wallet_id.clone(),
                    method_name: "nonce".to_string(),
                    args: FunctionArgs::from(b"{}".to_vec()),
                    state_init: None,
                },
            })
            .await?;
        match response.kind {
            QueryResponseKind::CallResult(result) => Ok(serde_json_from_slice(&result.result)?),
            other => anyhow::bail!("unexpected query response: {other:?}"),
        }
    }

    /// Signs and sends a transaction with `signer`'s access key, and waits for it to finish.
    async fn send_tx(
        &self,
        signer: &Signer,
        receiver_id: &AccountId,
        actions: Vec<Action>,
    ) -> anyhow::Result<FinalExecutionOutcomeView> {
        let access_key = self
            .client
            .call(methods::query::RpcQueryRequest {
                block_reference: BlockReference::Finality(Finality::Final),
                request: QueryRequest::ViewAccessKey {
                    account_id: signer.get_account_id(),
                    public_key: signer.public_key(),
                },
            })
            .await?;
        let (nonce, block_hash) = match access_key.kind {
            QueryResponseKind::AccessKey(key) => (key.nonce, access_key.block_hash),
            other => anyhow::bail!("unexpected query response: {other:?}"),
        };
        let transaction = SignedTransaction::from_actions(
            nonce + 1,
            signer.get_account_id(),
            receiver_id.clone(),
            signer,
            actions,
            block_hash,
        );
        let response = self
            .client
            .call(methods::send_tx::RpcSendTransactionRequest {
                signed_transaction: transaction,
                wait_until: TxExecutionStatus::Final,
            })
            .await?;
        response
            .final_execution_outcome
            .map(|outcome| outcome.into_outcome())
            .ok_or_else(|| anyhow::anyhow!("no outcome for a transaction sent with wait_until"))
    }

    /// Runs `__external_call` with `payload` as a view call: a dry run of the external call,
    /// with no writes and no charge. Returns why the contract refuses the call, if it does.
    async fn dry_run(
        &self,
        contract_id: &AccountId,
        payload: Vec<u8>,
    ) -> anyhow::Result<Option<TxExecutionError>> {
        let response = self
            .client
            .call(methods::query::RpcQueryRequest {
                block_reference: BlockReference::Finality(Finality::Final),
                request: QueryRequest::CallFunction {
                    account_id: contract_id.clone(),
                    method_name: "__external_call".to_string(),
                    args: FunctionArgs::from(payload),
                    state_init: None,
                },
            })
            .await;
        match response {
            Ok(_) => Ok(None),
            Err(err) => match err.handler_error() {
                Some(RpcQueryError::ExternalCallRefused { error, .. }) => {
                    Ok(Some(error.as_ref().clone()))
                }
                _ => anyhow::bail!("dry run: {err:?}"),
            },
        }
    }

    /// Sends an external call to `contract_id` and waits for it to finish. Returns `None` if the
    /// node never saw the call on chain: the chunk producer runs each call before it packs it,
    /// and drops the ones the contract refuses. The call's id depends on the block that includes
    /// it, so on a timeout this keeps polling by the id the node reports.
    async fn send_ecc(
        &self,
        contract_id: &AccountId,
        payload: Vec<u8>,
    ) -> anyhow::Result<Option<FinalExecutionOutcomeView>> {
        let request = methods::send_ecc::RpcSendExternalCallRequest {
            external_call: EccTransaction::new(contract_id.clone(), payload),
            wait_until: TxExecutionStatus::Final,
        };
        let id = match self.client.call(request).await {
            Ok(response) => {
                return Ok(response.final_execution_outcome.map(|outcome| outcome.into_outcome()));
            }
            Err(JsonRpcError::ServerError(JsonRpcServerError::ResponseStatusError(
                JsonRpcServerResponseStatusError::TimeoutError,
            ))) => return Ok(None),
            Err(err) => match err.handler_error() {
                Some(RpcTransactionError::TimeoutError(Some(TimeoutErrorCause::Pending {
                    status,
                }))) => match &status.final_execution_outcome {
                    Some(outcome) => outcome.clone().into_outcome().transaction_outcome.id,
                    None => anyhow::bail!("external call timed out before it got an id"),
                },
                Some(RpcTransactionError::TimeoutError(
                    None | Some(TimeoutErrorCause::NotObserved),
                )) => return Ok(None),
                _ => anyhow::bail!("send_ecc: {err:?}"),
            },
        };
        for _ in 0..60 {
            let response = self
                .client
                .call(methods::tx::RpcTransactionStatusRequest {
                    transaction_info: TransactionInfo::TransactionId {
                        tx_hash: id,
                        sender_account_id: contract_id.clone(),
                    },
                    wait_until: TxExecutionStatus::Final,
                })
                .await;
            match response {
                Ok(response) => {
                    return Ok(response
                        .final_execution_outcome
                        .map(|outcome| outcome.into_outcome()));
                }
                Err(err)
                    if matches!(
                        err.handler_error(),
                        Some(RpcTransactionError::TimeoutError(_))
                    ) =>
                {
                    tokio::time::sleep(Duration::from_secs(1)).await;
                }
                Err(err) => anyhow::bail!("tx status: {err:?}"),
            }
        }
        anyhow::bail!("external call {id} didn't finish")
    }

    /// Sends an external call that must be accepted, and returns its outcome.
    async fn send_accepted_ecc(
        &self,
        contract_id: &AccountId,
        payload: Vec<u8>,
    ) -> anyhow::Result<FinalExecutionOutcomeView> {
        self.send_ecc(contract_id, payload)
            .await?
            .ok_or_else(|| anyhow::anyhow!("an external call that should be accepted was dropped"))
    }

    /// Asserts that the wallet refuses `payload` with `message`: a dry run reports the panic, and
    /// a sent call runs nothing and charges nothing. The node answers a resend of a call already
    /// on chain with that call's outcome, `original`, instead of running it again.
    async fn assert_refused(
        &self,
        label: &str,
        wallet_id: &AccountId,
        payload: Vec<u8>,
        message: &str,
        original: Option<CryptoHash>,
    ) -> anyhow::Result<()> {
        let error = self.dry_run(wallet_id, payload.clone()).await?;
        println!("{label}: dry run refused with {error:?}");
        let panic = match &error {
            Some(TxExecutionError::ActionError(error)) => match &error.kind {
                ActionErrorKind::FunctionCallError(FunctionCallError::ExecutionError(message)) => {
                    message.clone()
                }
                other => anyhow::bail!("{label}: expected a contract panic, got {other:?}"),
            },
            other => anyhow::bail!("{label}: expected a contract panic, got {other:?}"),
        };
        assert!(panic.contains(message), "{label}: expected {message:?}, got {panic:?}");

        let before = self.balance(wallet_id).await?;
        let nonce = self.view_nonce(wallet_id).await?;
        match self.send_ecc(wallet_id, payload).await? {
            None => println!("{label}: sent call dropped"),
            Some(outcome) => {
                report(label, &outcome);
                assert_eq!(
                    Some(outcome.transaction_outcome.id),
                    original,
                    "{label}: a refused external call isn't included"
                );
                println!("{label}: node returned the original call's outcome");
            }
        }
        // Give a call left in the pool time to land.
        tokio::time::sleep(Duration::from_secs(5)).await;
        assert_eq!(self.balance(wallet_id).await?, before, "{label}: nobody pays");
        assert_eq!(self.view_nonce(wallet_id).await?, nonce, "{label}: no writes");
        println!("{label}: wallet balance and nonce unchanged");
        Ok(())
    }
}

fn serde_json_from_slice<T: serde::de::DeserializeOwned>(bytes: &[u8]) -> anyhow::Result<T> {
    Ok(serde_json::from_slice(bytes)?)
}

/// The arguments of `__external_call`, borsh-serialized in order: the signed request bytes, then
/// the signature over them.
fn payload(key: &SecretKey, request: &Request) -> Vec<u8> {
    payload_signed_for(key, request, request)
}

/// Like `payload`, but the signature is over `signed`, not over the `request` it goes with.
fn payload_signed_for(key: &SecretKey, signed: &Request, request: &Request) -> Vec<u8> {
    let Signature::MLDSA65(signature) = key.sign(&borsh::to_vec(signed).unwrap()) else {
        panic!("the wallet takes ML-DSA-65 signatures");
    };
    borsh::to_vec(&(borsh::to_vec(request).unwrap(), signature.0)).unwrap()
}

/// Prints each outcome of `outcome`, and returns the gas the first one (the run) burnt.
fn report(label: &str, outcome: &FinalExecutionOutcomeView) -> u64 {
    println!("{label}: status {:?}", outcome.status);
    let all = std::iter::once(&outcome.transaction_outcome).chain(&outcome.receipts_outcome);
    for o in all {
        println!(
            "  {} executor {} gas_burnt {} tokens_burnt {} status {:?} logs {:?}",
            o.id,
            o.outcome.executor_id,
            o.outcome.gas_burnt.as_gas(),
            o.outcome.tokens_burnt.as_yoctonear(),
            o.outcome.status,
            o.outcome.logs,
        );
    }
    outcome.transaction_outcome.outcome.gas_burnt.as_gas()
}

/// All gas and tokens burnt across `outcome`'s run and receipts.
fn burnt(outcome: &FinalExecutionOutcomeView) -> (u64, u128) {
    std::iter::once(&outcome.transaction_outcome).chain(&outcome.receipts_outcome).fold(
        (0, 0),
        |(gas, tokens), o| {
            (gas + o.outcome.gas_burnt.as_gas(), tokens + o.outcome.tokens_burnt.as_yoctonear())
        },
    )
}

#[tokio::test]
async fn external_calls_on_a_2_15_sandbox() -> anyhow::Result<()> {
    let alice = GenesisAccount::default_with_name("alice".parse()?);
    let node = Sandbox::start_sandbox_with_config_and_version(
        SandboxConfig { additional_accounts: vec![alice.clone()], ..Default::default() },
        SANDBOX_VERSION,
    )
    .await?;
    let client = JsonRpcClient::connect(&node.rpc_addr);

    // `NEAR_SANDBOX_BIN_PATH` overrides the version, so check what actually runs.
    let status = client.call(methods::status::RpcStatusRequest).await?;
    println!(
        "node {} (build {}), protocol version {}, chain {}",
        status.version.version, status.version.build, status.protocol_version, status.chain_id
    );
    assert_eq!(status.version.version, SANDBOX_VERSION);
    assert!(status.protocol_version >= ECC_PROTOCOL_VERSION);
    let env = Env { client, chain_id: status.chain_id };

    let alice_signer = InMemorySigner::from_secret_key(
        alice.account_id.as_str().parse()?,
        alice.private_key.parse::<SecretKey>()?,
    );
    let wallet_id: AccountId = "wallet.alice".parse()?;
    let bob_id: AccountId = "bob.alice".parse()?;
    let key = SecretKey::from_seed(KeyType::MLDSA65, "key holder");
    let other_key = SecretKey::from_seed(KeyType::MLDSA65, "someone else");

    // Bob receives the transfers.
    let outcome = env
        .send_tx(
            &alice_signer,
            &bob_id,
            vec![
                Action::CreateAccount(CreateAccountAction {}),
                Action::Transfer(TransferAction { deposit: near_token(1) }),
            ],
        )
        .await?;
    assert!(matches!(outcome.status, FinalExecutionStatus::SuccessValue(_)), "{outcome:?}");

    // The wallet holds the key holder's public key, and has no access key of its own.
    let wasm = build_contract().await?;
    let init_args = serde_json::to_vec(&serde_json::json!({
        "public_key": key.public_key(),
    }))?;
    let outcome = env
        .send_tx(
            &alice_signer,
            &wallet_id,
            vec![
                Action::CreateAccount(CreateAccountAction {}),
                Action::Transfer(TransferAction { deposit: near_token(10) }),
                Action::DeployContract(DeployContractAction { code: wasm }),
                Action::FunctionCall(Box::new(FunctionCallAction {
                    method_name: "new".to_string(),
                    args: init_args,
                    gas: near_primitives::types::Gas::from_teragas(30),
                    deposit: near_token(0),
                })),
            ],
        )
        .await?;
    assert!(matches!(outcome.status, FinalExecutionStatus::SuccessValue(_)), "{outcome:?}");
    assert_eq!(env.view_nonce(&wallet_id).await?, None);

    let expires_at = (SystemTime::now() + Duration::from_secs(3600))
        .duration_since(UNIX_EPOCH)?
        .as_nanos() as u64;
    let request = |nonce: u64, amount: u128| Request {
        chain_id: env.chain_id.clone(),
        wallet_id: wallet_id.to_string(),
        nonce,
        expires_at,
        receiver_id: bob_id.to_string(),
        amount,
    };

    // The first signed call only sets the nonce floor, and is accepted and paid for.
    let before = env.balance(&wallet_id).await?;
    let outcome = env.send_accepted_ecc(&wallet_id, payload(&key, &request(1, NEAR))).await?;
    let floor_gas = report("floor call", &outcome);
    assert!(matches!(outcome.status, FinalExecutionStatus::SuccessValue(_)), "{outcome:?}");
    let floor = env.view_nonce(&wallet_id).await?.expect("the first call sets the floor");
    assert_eq!(floor % 1_000_000, 0, "the floor is a block height times 1,000,000");
    let floor_charge = before - env.balance(&wallet_id).await?;
    println!("floor call: floor {floor}, gas_burnt {floor_gas}, charge {floor_charge} yocto");
    assert!(floor_charge > 0, "an accepted external call is paid for");

    // A valid call is accepted, pays for itself and sends the transfer.
    let nonce = floor + 1;
    let accepted = payload(&key, &request(nonce, NEAR));
    assert!(env.dry_run(&wallet_id, accepted.clone()).await?.is_none(), "a dry run accepts it");
    let wallet_before = env.balance(&wallet_id).await?;
    let bob_before = env.balance(&bob_id).await?;
    let outcome = env.send_accepted_ecc(&wallet_id, accepted.clone()).await?;
    let accepted_id = outcome.transaction_outcome.id;
    let run_gas = report("accepted call", &outcome);
    assert!(matches!(outcome.status, FinalExecutionStatus::SuccessValue(_)), "{outcome:?}");
    assert!(
        outcome
            .receipts_outcome
            .iter()
            .all(|o| !matches!(o.outcome.status, ExecutionStatusView::Failure(_))),
        "{outcome:?}"
    );
    let wallet_after = env.balance(&wallet_id).await?;
    let bob_after = env.balance(&bob_id).await?;
    let charge = wallet_before - wallet_after - NEAR;
    let (total_gas, total_tokens) = burnt(&outcome);
    println!(
        "accepted call: run gas_burnt {run_gas} ({:.3} Tgas of 20), total gas_burnt {total_gas}, \
         tokens_burnt {total_tokens}, wallet -{} yocto (1 NEAR + charge {charge}), bob +{} yocto",
        run_gas as f64 / 1e12,
        wallet_before - wallet_after,
        bob_after - bob_before,
    );
    assert_eq!(bob_after - bob_before, NEAR, "the transfer arrives");
    assert!(charge > 0, "the wallet pays for the call");
    assert_eq!(charge, total_tokens, "the wallet pays for the run and the transfer receipt");
    assert!(run_gas < ECC_GAS_LIMIT);
    assert_eq!(env.view_nonce(&wallet_id).await?, Some(nonce));

    // A bad signature is refused, and nobody pays.
    let bad_signature = payload(&other_key, &request(nonce + 1, NEAR));
    env.assert_refused("bad signature", &wallet_id, bad_signature, "bad signature", None).await?;

    // So is a request that was changed after it was signed.
    let changed =
        payload_signed_for(&key, &request(nonce + 1, NEAR), &request(nonce + 1, 2 * NEAR));
    env.assert_refused("changed request", &wallet_id, changed, "bad signature", None).await?;

    // Resending the accepted call is refused by the nonce check.
    let original = Some(accepted_id);
    env.assert_refused("exact resend", &wallet_id, accepted, "nonce too low", original).await?;

    // So is a new request that reuses the nonce.
    let reused = payload(&key, &request(nonce, 2 * NEAR));
    env.assert_refused("reused nonce", &wallet_id, reused, "nonce too low", None).await?;
    assert_eq!(env.balance(&bob_id).await?, bob_after);

    // An ordinary function call can't reach `__external_call`.
    let outcome = env
        .send_tx(
            &alice_signer,
            &wallet_id,
            vec![Action::FunctionCall(Box::new(FunctionCallAction {
                method_name: "__external_call".to_string(),
                args: payload(&key, &request(nonce + 1, NEAR)),
                gas: near_primitives::types::Gas::from_teragas(30),
                deposit: near_token(0),
            }))],
        )
        .await?;
    report("function call to __external_call", &outcome);
    match &outcome.status {
        FinalExecutionStatus::Failure(TxExecutionError::ActionError(error)) => {
            assert!(matches!(error.kind, ActionErrorKind::ReservedMethodName { .. }), "{error:?}")
        }
        other => panic!("expected ReservedMethodName, got {other:?}"),
    }
    assert_eq!(env.view_nonce(&wallet_id).await?, Some(nonce));

    Ok(())
}

fn near_token(near: u128) -> near_primitives::types::Balance {
    near_primitives::types::Balance::from_yoctonear(near * NEAR)
}
