// We want to enable all clippy lints, but some of them generate false positives.
#![allow(clippy::missing_const_for_fn, clippy::redundant_pub_crate)]
#![allow(clippy::needless_lifetimes)]

pub mod fungible_token;
pub mod sharded_fungible_token;

/// Non-fungible tokens as described in [by the spec](https://nomicon.io/Standards/Tokens/NonFungibleToken).
pub mod non_fungible_token;

/// Storage management deals with handling [state storage](https://docs.near.org/protocol/storage/storage-staking) on NEAR. This follows the [storage management standard](https://nomicon.io/Standards/StorageManagement.html).
pub mod storage_management;

/// This upgrade standard is a use case where a staging area exists for a WASM
/// blob, allowing it to be stored for a period of time before deployed.
#[deprecated(
    since = "4.1.0",
    note = "This was removed because there is no standard (NEP) for upgradable contracts. `Upgrade::set_owner` and `Upgrade::stage_code` do not require one yoctoNEAR: make the methods that wrap them `#[payable]` and call `assert_one_yocto()` there."
)]
pub mod upgrade;

pub(crate) mod event;

pub mod contract_metadata;
