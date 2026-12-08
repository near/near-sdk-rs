# External contract call wallet

A wallet that takes external contract calls ([NEP-667]): a key holder signs a request off chain,
anyone sends it as an external call, and the wallet checks the signature and nonce before it
sends the transfer. It is the wallet from the `__external_call` section of the `#[near]` docs,
with an `#[init]` method and a view of the nonce.

The test in `tests/` runs it on a nearcore 2.15.0 sandbox.

## Build with:

```bash
cargo near build non-reproducible-wasm
```

[NEP-667]: https://github.com/near/NEPs/pull/667
