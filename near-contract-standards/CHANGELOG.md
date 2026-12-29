# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [5.34.0](https://github.com/near/near-sdk-rs/compare/near-contract-standards-v5.33.0...near-contract-standards-v5.34.0) - 2026-12-29

### Fixed

- *(contract-standards)* accept null standards in ContractSourceMetadata ([#1749](https://github.com/near/near-sdk-rs/pull/1749))
- *(nft)* return an empty page from `nft_tokens_for_owner` at the end of the list ([#1742](https://github.com/near/near-sdk-rs/pull/1742))
- *(ft)* emit ft_burn when storage_unregister burns a balance ([#1740](https://github.com/near/near-sdk-rs/pull/1740))

## [5.33.0](https://github.com/near/near-sdk-rs/compare/near-contract-standards-v5.32.1...near-contract-standards-v5.33.0) - 2026-12-18

### Fixed

- *(nft)* reserve gas and storage so a returned token is not kept
- *(nft)* keep per-owner token sets under each collection's own prefix
- *(nft)* check a passed `approval_id` when the caller owns the token

### Changed

- A mint with a `refund_id` also charges `storage_reserve_for_mint`, token ids are limited to 256 bytes, and a token holds at most 32 approvals.

### Other

- *(upgrade)* warn that `upgrade` owner methods do not require one yoctoNEAR

## [5.32.0](https://github.com/near/near-sdk-rs/compare/near-contract-standards-v5.31.0...near-contract-standards-v5.32.0) - 2026-12-08

### Fixed

- *(nft)* include authorized_id in nft_transfer event when an approved account transfers ([#1701](https://github.com/near/near-sdk-rs/pull/1701))
- *(contract-standards)* make impl_fungible_token_storage compile again ([#1703](https://github.com/near/near-sdk-rs/pull/1703))

## [5.30.3](https://github.com/near/near-sdk-rs/compare/near-contract-standards-v5.30.2...near-contract-standards-v5.30.3) - 2026-12-03

### Other

- centralize shared workspace dependencies ([#1678](https://github.com/near/near-sdk-rs/pull/1678))
- building with rustc 1.100 updates (no sdk MSRV bump) ([#1689](https://github.com/near/near-sdk-rs/pull/1689))

## [5.30.0](https://github.com/near/near-sdk-rs/compare/near-contract-standards-v5.29.1...near-contract-standards-v5.30.0) - 2026-10-27

Stable release. Includes every change since 5.29.1, including those first shipped in 5.30.0-rc.1.

### Other

- *(nft)* remove redundant rustdoc link targets ([#1644](https://github.com/near/near-sdk-rs/pull/1644))

## [5.30.0-rc.1](https://github.com/near/near-sdk-rs/compare/near-contract-standards-v5.29.1...near-contract-standards-v5.30.0-rc.1) - 2026-10-19

### Other

- *(nft)* remove redundant rustdoc link targets ([#1644](https://github.com/near/near-sdk-rs/pull/1644))

## [5.29.0](https://github.com/near/near-sdk-rs/releases/tag/near-contract-standards-v5.29.0) - 2026-07-13

### Other

- pin to nearcore 2.13.0 stable ([#1586](https://github.com/near/near-sdk-rs/pull/1586))
- fix outdated docs.near.org links in doc comments ([#1591](https://github.com/near/near-sdk-rs/pull/1591))

## [5.25.0](https://github.com/near/near-sdk-rs/compare/near-contract-standards-v5.24.1...near-contract-standards-v5.25.0) - 2026-03-26

### Added

- add `ext_self()` and document cross-contract call patterns ([#1504](https://github.com/near/near-sdk-rs/pull/1504))

### Other

- update to Rust edition 2024 ([#1480](https://github.com/near/near-sdk-rs/pull/1480))

## [5.24.1](https://github.com/near/near-sdk-rs/compare/near-contract-standards-v5.24.0...near-contract-standards-v5.24.1) - 2026-02-05

### Other

- *(contract-standards)* added msrv ([#1472](https://github.com/near/near-sdk-rs/pull/1472))

## [5.24.0](https://github.com/near/near-sdk-rs/compare/near-contract-standards-v5.23.0...near-contract-standards-v5.24.0) - 2025-12-26

### Added

- *(env)* `promise_result_checked()` ([#1456](https://github.com/near/near-sdk-rs/pull/1456))

### Other

- reuse shared TokenId alias in enumeration_impl ([#1445](https://github.com/near/near-sdk-rs/pull/1445))

## [5.20.1](https://github.com/near/near-sdk-rs/compare/near-contract-standards-v5.20.0...near-contract-standards-v5.20.1) - 2025-12-05

### Fixed

- Corrected deploy_code time gate in upgradability standard implementation ([#1429](https://github.com/near/near-sdk-rs/pull/1429))

## [5.19.0](https://github.com/near/near-sdk-rs/compare/near-contract-standards-v5.18.1...near-contract-standards-v5.19.0) - 2025-12-01

### Other

- avoid String allocation in approvals lookup ([#1422](https://github.com/near/near-sdk-rs/pull/1422))

## [5.18.1](https://github.com/near/near-sdk-rs/compare/near-contract-standards-v5.18.0...near-contract-standards-v5.18.1) - 2025-11-28

### Fixed

- Fixed docs.rs compilation error ([#1415](https://github.com/near/near-sdk-rs/pull/1415))

## [5.18.0](https://github.com/near/near-sdk-rs/compare/near-contract-standards-v5.17.2...near-contract-standards-v5.18.0) - 2025-11-27

### Added

- be explicit about detached `Promise`s ([#1400](https://github.com/near/near-sdk-rs/pull/1400))

### Fixed

- *(near-contract-standards)* do not distribute remaining gas for ft/nft_resolve_transfer() callback ([#1391](https://github.com/near/near-sdk-rs/pull/1391))

## [5.14.0](https://github.com/near/near-sdk-rs/compare/near-contract-standards-v5.13.0...near-contract-standards-v5.14.0) - 2025-05-14

### Other

- updates near-* dependencies to 0.30 release ([#1356](https://github.com/near/near-sdk-rs/pull/1356))

## [5.13.0](https://github.com/near/near-sdk-rs/compare/near-contract-standards-v5.12.0...near-contract-standards-v5.13.0) - 2025-05-05

### Other

- resolves https://github.com/near/NEPs/pull/606/files#r2045175915 ([#1348](https://github.com/near/near-sdk-rs/pull/1348))

## [5.12.0](https://github.com/near/near-sdk-rs/compare/near-contract-standards-v5.11.0...near-contract-standards-v5.12.0) - 2025-04-10

### Added

- nep330 result wasm path field  ([#1344](https://github.com/near/near-sdk-rs/pull/1344))

## [5.8.0](https://github.com/near/near-sdk-rs/compare/near-contract-standards-v5.7.1...near-contract-standards-v5.8.0) - 2025-02-07

### Other

- *(near-contract-standards)* add `build_info` field (#1297)

## [5.7.1](https://github.com/near/near-sdk-rs/compare/near-contract-standards-v5.7.0...near-contract-standards-v5.7.1) - 2025-01-30

### Other

- `__abi-generate` feature in docs.rs (#1286)

## [5.7.0](https://github.com/near/near-sdk-rs/compare/near-contract-standards-v5.6.0...near-contract-standards-v5.7.0) - 2024-12-13

### Other

- add a `cargo doc` job (#1269)
- allow clippy::needless_lifetimes (1.83 more suggestions) (#1267)

## [5.5.0](https://github.com/near/near-sdk-rs/compare/near-contract-standards-v5.4.0...near-contract-standards-v5.5.0) - 2024-09-11

### Other

- Updated near-* dependendencies to v0.26.0. Migrated testing blockchain mock to C-unwind ([#1244](https://github.com/near/near-sdk-rs/pull/1244))

## [5.3.0](https://github.com/near/near-sdk-rs/compare/near-contract-standards-v5.2.1...near-contract-standards-v5.3.0) - 2024-08-13

### Fixed
- Fix storage management error message with proper amount ([#1222](https://github.com/near/near-sdk-rs/pull/1222))

## [5.2.0](https://github.com/near/near-sdk-rs/compare/near-contract-standards-v5.1.0...near-contract-standards-v5.2.0) - 2024-07-04

### Added
- Exported `ext_storage_management` Promise shortcuts, so Storage Management interfaces can be used in contracts to call external contracts using the high-level cross-contract call interfaces ([#1208](https://github.com/near/near-sdk-rs/pull/1208))
- Exported `ext_nft_*` Promise shortcuts, so NFT interfaces can be re-used in contracts to call external NFT contracts using the high-level cross-contract call interfaces ([#1206](https://github.com/near/near-sdk-rs/pull/1206))

## [5.1.0](https://github.com/near/near-sdk-rs/compare/near-contract-standards-v5.0.0...near-contract-standards-v5.1.0) - 2024-03-28

### Added
- Finalize `#[near]` attribute-macro implementation with the support for custom parameters passing to serializer attributes `#[near(serializers = [borsh(...)])]` ([#1158](https://github.com/near/near-sdk-rs/pull/1158))
- Introduce `#[near]` macro to further streamline contracts development reducing the boilerplate! ([#1142](https://github.com/near/near-sdk-rs/pull/1142))

## [5.0.0-alpha.3](https://github.com/near/near-sdk-rs/compare/near-contract-standards-v5.0.0-alpha.2...near-contract-standards-v5.0.0-alpha.3) - 2024-02-19

### Fixed
- Fixed a typo in the storage_deposit refund computation (introduced in 5.0.0-alpha.1 release) ([#1146](https://github.com/near/near-sdk-rs/pull/1146))

## [5.0.0-alpha.2](https://github.com/near/near-sdk-rs/compare/near-contract-standards-v5.0.0-alpha.1...near-contract-standards-v5.0.0-alpha.2) - 2024-01-16

### Other
- fix new 1.75 warnings ([#1128](https://github.com/near/near-sdk-rs/pull/1128))
- Re-exported packages cleanup ([#1114](https://github.com/near/near-sdk-rs/pull/1114))

## [5.0.0-alpha.1](https://github.com/near/near-sdk-rs/compare/4.1.1...near-contract-standards-v5.0.0-alpha.1) - 2023-11-18

### Added
- adding `nep-0330` contract source metadata info ([#1106](https://github.com/near/near-sdk-rs/pull/1106))

### Fixed
- remove receiver approval ([#1020](https://github.com/near/near-sdk-rs/pull/1020))
- rename param `approvals` to `approved_account_ids` ([#1019](https://github.com/near/near-sdk-rs/pull/1019))
- Properly report an error when Approval Extension is not enabled vs when account is not approved ([#1021](https://github.com/near/near-sdk-rs/pull/1021))

### Other
- [**breaking**] Use type-safe NearToken instead of u128/U128 ([#1104](https://github.com/near/near-sdk-rs/pull/1104))
- migrate to a external near-account-id crate for reusable AccountId type ([#1108](https://github.com/near/near-sdk-rs/pull/1108))
- Update borsh to 1.0.0 ([#1075](https://github.com/near/near-sdk-rs/pull/1075))
- Move from Gas to NearGas from near-gas crate ([#1082](https://github.com/near/near-sdk-rs/pull/1082))
- Deprecate Fungible Token declarative macros. ([#1054](https://github.com/near/near-sdk-rs/pull/1054))
- Add release-plz to automate releases ([#1069](https://github.com/near/near-sdk-rs/pull/1069))
- *(contract-standards)* deprecate declarative macros in NFT helpers, promote explicit trait implementations instead ([#1042](https://github.com/near/near-sdk-rs/pull/1042))
- Added a default method for TokenMetadata ([#978](https://github.com/near/near-sdk-rs/pull/978))
- Removed the not ready enum type ([#977](https://github.com/near/near-sdk-rs/pull/977))
- Fix empty owner tokens `start_index` error ([#962](https://github.com/near/near-sdk-rs/pull/962))
