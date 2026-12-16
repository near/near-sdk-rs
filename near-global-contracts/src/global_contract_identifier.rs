use near_account_id::{AccountId, AccountIdRef};

use near_crypto_hash::CryptoHash;

/// What contract code an account currently runs.
///
/// An account either has its own copy of the code (`Local`) or points to shared
/// [`GlobalContractId`] (`Global` / `GlobalByAccount`), letting many accounts run the
/// same code without each storing it.
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AccountContract {
    /// The account has no contract deployed and cannot be called.
    None,
    /// The code deployed directly to this account and stored in its own state, identified
    /// by the code hash.
    Local(CryptoHash),
    /// A global contract referenced by code hash - pins exact bytecode.
    /// Corresponds to [`GlobalContractId::CodeHash`]
    Global(CryptoHash),
    /// A global contract referenced by deployer account - follows that account's latest
    /// globally deployed code.
    /// Corresponds to [`GlobalContractId::AccountId`]
    GlobalByAccount(AccountId),
}

/// Identifies which [global contract] an account should run.
///
/// Global contracts let contract code be deployed once and shared across the whole
/// network, so many accounts can run the same code without each storing its own copy.
/// A global contract is referenced in one of two ways: by hash of its code or by `AccountId` that deployed it.
///
/// [global contract]: https://github.com/near/NEPs/pull/591
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
#[cfg_attr(
    feature = "serde",
    cfg_eval::cfg_eval,
    serde_with::serde_as,
    derive(serde::Serialize, serde::Deserialize)
)]
#[cfg_attr(
    feature = "borsh",
    derive(borsh::BorshSerialize, borsh::BorshDeserialize),
    borsh(use_discriminant = true)
)]
#[cfg_attr(
    feature = "schemars-v0_8",
    derive(::schemars_v0_8::JsonSchema),
    schemars(crate = "::schemars_v0_8")
)]
#[cfg_attr(feature = "abi", derive(borsh::BorshSchema))]
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u8)]
pub enum GlobalContractId {
    /// Reference the contract by the hash of its code.
    ///
    /// This pins that exact bytecode: the reference never changes, even if the account
    /// that originally deployed the code later deploys something else. Use it when you
    /// want an immutable dependency.
    #[cfg_attr(feature = "serde", serde(rename = "hash"))]
    CodeHash(
        // `Base58CryptoHash` rather than `serde_with::base58::Base58`: same string, but it stops
        // decoding once the input can't fit 32 bytes, so an oversized hash is rejected cheaply.
        #[cfg_attr(
            feature = "serde",
            serde_as(as = "::serde_with::FromInto<::near_sdk_core::json_types::Base58CryptoHash>")
        )]
        CryptoHash,
    ) = 0,
    /// Reference the contract by the account that deployed it globally.
    ///
    /// This follows whatever code that account currently has deployed as a global
    /// contract, so the referenced code changes if the deployer upgrades it. Use it when
    /// you want to track the deployer's latest version.
    #[cfg_attr(feature = "serde", serde(rename = "account_id"))]
    AccountId(AccountId) = 1,
}

impl From<CryptoHash> for GlobalContractId {
    #[inline]
    fn from(hash: CryptoHash) -> Self {
        Self::CodeHash(hash)
    }
}

impl From<AccountId> for GlobalContractId {
    #[inline]
    fn from(account_id: AccountId) -> Self {
        Self::AccountId(account_id)
    }
}

impl From<&AccountId> for GlobalContractId {
    #[inline]
    fn from(account_id: &AccountId) -> Self {
        Self::AccountId(account_id.clone())
    }
}

impl From<&AccountIdRef> for GlobalContractId {
    #[inline]
    fn from(account_id: &AccountIdRef) -> Self {
        Self::AccountId(account_id.to_owned())
    }
}

#[cfg(feature = "near-primitives-interop")]
const _: () = {
    use near_primitives_core::{
        account::AccountContract as NearAccountContract,
        global_contract::GlobalContractIdentifier as NearGlobalContractIdentifier,
        hash::CryptoHash,
    };

    impl From<NearAccountContract> for AccountContract {
        fn from(value: NearAccountContract) -> Self {
            match value {
                NearAccountContract::None => Self::None,
                NearAccountContract::Local(contract) => Self::Local(contract.0),
                NearAccountContract::Global(contract) => Self::Global(contract.0),
                NearAccountContract::GlobalByAccount(account_id) => {
                    Self::GlobalByAccount(account_id)
                }
            }
        }
    }

    impl From<AccountContract> for NearAccountContract {
        fn from(value: AccountContract) -> Self {
            match value {
                AccountContract::None => Self::None,
                AccountContract::Local(contract) => Self::Local(CryptoHash(contract)),
                AccountContract::Global(contract) => Self::Global(CryptoHash(contract)),
                AccountContract::GlobalByAccount(account_id) => Self::GlobalByAccount(account_id),
            }
        }
    }

    impl From<NearGlobalContractIdentifier> for GlobalContractId {
        fn from(value: NearGlobalContractIdentifier) -> Self {
            match value {
                NearGlobalContractIdentifier::CodeHash(code_hash) => Self::CodeHash(code_hash.0),
                NearGlobalContractIdentifier::AccountId(account_id) => Self::AccountId(account_id),
            }
        }
    }

    impl From<GlobalContractId> for NearGlobalContractIdentifier {
        fn from(value: GlobalContractId) -> Self {
            match value {
                GlobalContractId::CodeHash(code_hash) => Self::CodeHash(CryptoHash(code_hash)),
                GlobalContractId::AccountId(account_id) => Self::AccountId(account_id),
            }
        }
    }
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{StateInitV1, UniversalStateInitV1};

    #[test]
    fn test_global_contract_id_from_account_id_refs() {
        let account_id: AccountId = "alice.near".parse().unwrap();
        let account_id_ref: &AccountIdRef = account_id.as_ref();
        let expected = GlobalContractId::AccountId(account_id.clone());

        assert_eq!(GlobalContractId::from(&account_id), expected);
        assert_eq!(GlobalContractId::from(account_id_ref), expected);
        assert_eq!(StateInitV1::code(&account_id).code, expected);
        assert_eq!(StateInitV1::code(account_id_ref).code, expected);
        assert_eq!(
            UniversalStateInitV1::default().with_code(&account_id).code,
            Some(expected.clone())
        );
        assert_eq!(UniversalStateInitV1::default().with_code(account_id_ref).code, Some(expected));
    }

    #[cfg(feature = "serde")]
    #[test]
    fn test_global_contract_id_json_serialization_code_hash() {
        // The code hash is a raw `CryptoHash` but (de)serializes as a Base58 string.
        let json = r#"{"hash":"4reLvkAWfqk5fsqio1KLudk46cqRz9erQdaHkWZKMJDZ"}"#;

        let id: GlobalContractId = serde_json::from_str(json).unwrap();
        assert!(matches!(id, GlobalContractId::CodeHash(_)));

        // Round-trips back to the same Base58 string, and deserialization is stable.
        assert_eq!(serde_json::to_string(&id).unwrap(), json);
        assert_eq!(serde_json::from_str::<GlobalContractId>(json).unwrap(), id);
    }

    #[cfg(feature = "serde")]
    #[test]
    fn test_global_contract_id_json_rejects_oversized_hash() {
        // Decoding is quadratic in the length: a full decode of this takes seconds.
        let json = format!(r#"{{"hash":"{}"}}"#, "z".repeat(200_000));
        let err = serde_json::from_str::<GlobalContractId>(&json).unwrap_err().to_string();
        assert!(err.contains("too small"), "{err}");

        // The longest and shortest 32-byte hashes still round-trip.
        for hash in [[0xFF; 32], [0; 32]] {
            let id = GlobalContractId::CodeHash(hash);
            let json = serde_json::to_string(&id).unwrap();
            assert_eq!(serde_json::from_str::<GlobalContractId>(&json).unwrap(), id);
        }
    }

    #[cfg(feature = "serde")]
    #[test]
    fn test_global_contract_id_json_serialization_account_id() {
        let account_id: AccountId = "alice.near".parse().unwrap();
        let id = GlobalContractId::AccountId(account_id.clone());

        let json = serde_json::to_string(&id).unwrap();
        assert_eq!(json, r#"{"account_id":"alice.near"}"#);

        let deserialized: GlobalContractId = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized, id);
    }
}
