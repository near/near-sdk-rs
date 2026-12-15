#[cfg(test)]
mod tests;

use near_sdk::json_types::{Base58CryptoHash, Base64VecU8};
use near_sdk::store::IterableMap;
use near_sdk::{
    AccountId, BorshStorageKey, CryptoHash, Gas, Promise, PromiseError, PromiseOrValue, env,
    ext_contract, near, require,
};

// Example contract interface that we'll deploy as a global contract
#[ext_contract]
pub trait ExtStatusMessage {
    fn set_status(&mut self, message: String);
    fn get_status(&self, account_id: AccountId) -> Option<String>;
}

#[derive(BorshStorageKey)]
#[near(serializers = [borsh])]
enum StorageKey {
    GlobalContractsByCodeHash,
    GlobalContractsByAccountId,
}

#[near(contract_state)]
pub struct GlobalFactoryContract {
    /// Store the hash of deployed global contracts for reference
    pub global_contracts_registered_by_code_hash: IterableMap<String, CryptoHash>,
    /// Store account IDs that have deployed global contracts
    pub global_contracts_registered_by_account_id: IterableMap<String, AccountId>,
}

impl Default for GlobalFactoryContract {
    fn default() -> Self {
        Self {
            global_contracts_registered_by_code_hash: IterableMap::new(
                StorageKey::GlobalContractsByCodeHash,
            ),
            global_contracts_registered_by_account_id: IterableMap::new(
                StorageKey::GlobalContractsByAccountId,
            ),
        }
    }
}

#[near]
impl GlobalFactoryContract {
    /// Deploys a global contract with the given bytecode, identifiable by its code hash.
    /// The name is reserved immediately and released if the deployment fails.
    #[payable]
    pub fn deploy_global_contract(&mut self, name: String, code: Base64VecU8) -> Promise {
        require!(
            !self.global_contracts_registered_by_code_hash.contains_key(&name),
            "A global contract with this name is already registered by code hash"
        );

        let code_hash = env::sha256_array(&code);
        self.global_contracts_registered_by_code_hash.insert(name.clone(), code_hash);

        Promise::new(env::current_account_id()).deploy_global_contract(code).then(
            Self::ext_self()
                .with_static_gas(Gas::from_tgas(10))
                .on_global_contract_deployed_by_code_hash(name),
        )
    }

    /// Deploys a global contract, identifiable by the provided deployer account ID.
    /// The name is reserved immediately and released if the deployment fails.
    #[payable]
    pub fn deploy_global_contract_by_account_id(
        &mut self,
        name: String,
        code: Base64VecU8,
        account_id: AccountId,
    ) -> Promise {
        require!(
            !self.global_contracts_registered_by_account_id.contains_key(&name),
            "A global contract with this name is already registered by account ID"
        );

        self.global_contracts_registered_by_account_id.insert(name.clone(), account_id.clone());

        Promise::new(account_id.clone())
            .create_account()
            .transfer(env::attached_deposit())
            .add_full_access_key(env::signer_account_pk())
            .deploy_global_contract_by_account_id(code)
            .then(
                Self::ext_self()
                    .with_static_gas(Gas::from_tgas(10))
                    .on_global_contract_deployed_by_account_id(name),
            )
    }

    /// Releases `name` if the deployment failed, then fails the transaction.
    #[private]
    pub fn on_global_contract_deployed_by_code_hash(
        &mut self,
        name: String,
        #[callback_result] result: Result<(), PromiseError>,
    ) -> PromiseOrValue<()> {
        if result.is_ok() {
            return PromiseOrValue::Value(());
        }
        self.global_contracts_registered_by_code_hash.remove(&name);
        PromiseOrValue::Promise(
            Self::ext_self().with_static_gas(Gas::from_tgas(3)).fail_global_contract_deployment(),
        )
    }

    /// Releases `name` if the deployment failed, then fails the transaction.
    #[private]
    pub fn on_global_contract_deployed_by_account_id(
        &mut self,
        name: String,
        #[callback_result] result: Result<(), PromiseError>,
    ) -> PromiseOrValue<()> {
        if result.is_ok() {
            return PromiseOrValue::Value(());
        }
        self.global_contracts_registered_by_account_id.remove(&name);
        PromiseOrValue::Promise(
            Self::ext_self().with_static_gas(Gas::from_tgas(3)).fail_global_contract_deployment(),
        )
    }

    /// Fails the transaction after a failed deployment has been cleaned up.
    #[private]
    pub fn fail_global_contract_deployment(&self) {
        env::panic_str("Global contract deployment failed")
    }

    /// Use an existing global contract by its code hash
    pub fn use_global_contract_by_hash(
        &self,
        code_hash: Base58CryptoHash,
        account_id: AccountId,
    ) -> Promise {
        Promise::new(account_id)
            .create_account()
            .transfer(env::attached_deposit())
            .add_full_access_key(env::signer_account_pk())
            .use_global_contract(code_hash)
    }

    /// Use an existing global contract by referencing the account that deployed it
    pub fn use_global_contract_by_account(
        &self,
        deployer_account_id: AccountId,
        account_id: AccountId,
    ) -> Promise {
        Promise::new(account_id)
            .create_account()
            .transfer(env::attached_deposit())
            .add_full_access_key(env::signer_account_pk())
            .use_global_contract_by_account_id(deployer_account_id)
    }

    /// Get the code hash of a deployed global contract by name
    pub fn get_global_contract_hash(&self, name: String) -> Option<Base58CryptoHash> {
        self.global_contracts_registered_by_code_hash.get(&name).cloned().map(|hash| hash.into())
    }

    /// Get the deployer account ID of a global contract by name
    pub fn get_global_contract_deployer(&self, name: String) -> Option<AccountId> {
        self.global_contracts_registered_by_account_id.get(&name).cloned()
    }

    /// Get all global contracts registered by code hash
    pub fn get_global_contracts_registered_by_code_hash(&self) -> Vec<(String, Base58CryptoHash)> {
        self.global_contracts_registered_by_code_hash
            .iter()
            .map(|(name, hash)| (name.clone(), (*hash).into()))
            .collect()
    }

    /// Get all global contracts registered by deployer account ID
    pub fn get_global_contracts_registered_by_account_id(&self) -> Vec<(String, AccountId)> {
        self.global_contracts_registered_by_account_id
            .iter()
            .map(|(name, account_id)| (name.clone(), account_id.clone()))
            .collect()
    }

    /// Example of calling a status message contract that was deployed as global
    pub fn call_global_status_contract(&mut self, account_id: AccountId, message: String) {
        ext_status_message::ext(account_id).set_status(message).detach();
    }

    #[handle_result]
    pub fn get_result(
        &self,
        account_id: AccountId,
        #[callback_result] set_status_result: Result<(), PromiseError>,
    ) -> Result<Promise, &'static str> {
        match set_status_result {
            Ok(_) => Ok(ext_status_message::ext(account_id).get_status(env::signer_account_id())),
            Err(_) => Err("Failed to set status"),
        }
    }

    /// Example of complex call using global contracts
    pub fn complex_global_call(&mut self, account_id: AccountId, message: String) -> Promise {
        // 1) call global status_message to record a message from the signer.
        // 2) call global status_message to retrieve the message of the signer.
        // 3) return that message as its own result.
        ext_status_message::ext(account_id.clone())
            .set_status(message)
            .then(Self::ext_self().get_result(account_id))
    }
}
