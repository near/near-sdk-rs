use crate::fungible_token::events::FtBurn;
use crate::fungible_token::{Balance, FungibleToken};
use crate::storage_management::{StorageBalance, StorageBalanceBounds, StorageManagement};
use near_sdk::json_types::U128;
use near_sdk::{AccountId, NearToken, Promise, assert_one_yocto, env, log};

impl FungibleToken {
    /// Internal method that returns the Account ID and the balance in case the account was
    /// unregistered. Emits [`FtBurn`] if the account still held tokens.
    pub fn internal_storage_unregister(
        &mut self,
        force: Option<bool>,
    ) -> Option<(AccountId, Balance)> {
        assert_one_yocto();
        let account_id = env::predecessor_account_id();
        let force = force.unwrap_or(false);
        if let Some(balance) = self.accounts.get(&account_id) {
            if balance == 0 || force {
                self.accounts.remove(&account_id);
                self.total_supply -= balance;
                if balance > 0 {
                    FtBurn { owner_id: &account_id, amount: U128(balance), memo: None }.emit();
                }
                Promise::new(account_id.clone())
                    .transfer(
                        self.storage_balance_bounds()
                            .min
                            .saturating_add(NearToken::from_yoctonear(1)),
                    )
                    .detach();
                Some((account_id, balance))
            } else {
                env::panic_str(
                    "Can't unregister the account with the positive balance without force",
                )
            }
        } else {
            log!("The account {} is not registered", &account_id);
            None
        }
    }

    fn internal_storage_balance_of(&self, account_id: &AccountId) -> Option<StorageBalance> {
        if self.accounts.contains_key(account_id) {
            Some(StorageBalance {
                total: self.storage_balance_bounds().min,
                available: NearToken::from_near(0),
            })
        } else {
            None
        }
    }
}

impl StorageManagement for FungibleToken {
    // `registration_only` doesn't affect the implementation for vanilla fungible token.
    #[allow(unused_variables)]
    fn storage_deposit(
        &mut self,
        account_id: Option<AccountId>,
        registration_only: Option<bool>,
    ) -> StorageBalance {
        let amount = env::attached_deposit();
        let account_id = account_id.unwrap_or_else(env::predecessor_account_id);
        if self.accounts.contains_key(&account_id) {
            log!("The account is already registered, refunding the deposit");
            if amount > NearToken::from_near(0) {
                Promise::new(env::predecessor_account_id()).transfer(amount).detach();
            }
        } else {
            let min_balance = self.storage_balance_bounds().min;
            if amount < min_balance {
                env::panic_str("The attached deposit is less than the minimum storage balance");
            }

            self.internal_register_account(&account_id);
            let refund = amount.saturating_sub(min_balance);
            if refund > NearToken::from_near(0) {
                Promise::new(env::predecessor_account_id()).transfer(refund).detach();
            }
        }
        self.internal_storage_balance_of(&account_id).unwrap()
    }

    /// While storage_withdraw normally allows the caller to retrieve `available` balance, the basic
    /// Fungible Token implementation sets storage_balance_bounds.min == storage_balance_bounds.max,
    /// which means available balance will always be 0. So this implementation:
    /// * panics if `amount > 0`
    /// * never transfers Ⓝ to caller
    /// * returns a `storage_balance` struct if `amount` is 0
    fn storage_withdraw(&mut self, amount: Option<NearToken>) -> StorageBalance {
        assert_one_yocto();
        let predecessor_account_id = env::predecessor_account_id();
        if let Some(storage_balance) = self.internal_storage_balance_of(&predecessor_account_id) {
            match amount {
                Some(amount) if amount > NearToken::from_near(0) => {
                    env::panic_str("The amount is greater than the available storage balance");
                }
                _ => storage_balance,
            }
        } else {
            env::panic_str(
                format!("The account {} is not registered", &predecessor_account_id).as_str(),
            );
        }
    }

    fn storage_unregister(&mut self, force: Option<bool>) -> bool {
        self.internal_storage_unregister(force).is_some()
    }

    fn storage_balance_bounds(&self) -> StorageBalanceBounds {
        let required_storage_balance =
            env::storage_byte_cost().saturating_mul(self.account_storage_usage.into());
        StorageBalanceBounds { min: required_storage_balance, max: Some(required_storage_balance) }
    }

    fn storage_balance_of(&self, account_id: AccountId) -> Option<StorageBalance> {
        self.internal_storage_balance_of(&account_id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use near_sdk::test_utils::{VMContextBuilder, get_logs};
    use near_sdk::testing_env;

    /// Unregisters `owner.near` while it holds `balance` tokens and returns the token.
    fn unregister(balance: Balance, force: Option<bool>) -> FungibleToken {
        let owner: AccountId = "owner.near".parse().unwrap();
        testing_env!(
            VMContextBuilder::new()
                .predecessor_account_id(owner.clone())
                .attached_deposit(NearToken::from_yoctonear(1))
                .build()
        );
        let mut token = FungibleToken::new(b"t".to_vec());
        token.internal_register_account(&owner);
        token.internal_deposit(&owner, balance);

        assert!(token.storage_unregister(force));
        token
    }

    #[test]
    fn forced_unregister_emits_burn_event() {
        let token = unregister(100, Some(true));

        assert_eq!(token.total_supply, 0);
        assert_eq!(
            get_logs(),
            [
                r#"EVENT_JSON:{"standard":"nep141","version":"1.0.0","event":"ft_burn","data":[{"owner_id":"owner.near","amount":"100"}]}"#
            ]
        );
    }

    #[test]
    fn unregister_without_balance_emits_no_event() {
        unregister(0, None);

        assert!(get_logs().is_empty());
    }
}
