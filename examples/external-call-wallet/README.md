# External contract call wallet

A wallet that takes external contract calls ([NEP-667]): a key holder signs a request off chain,
anyone sends it as an external call, and the wallet checks the signature and nonce before it
sends the transfer. It is the wallet from the `__external_call` section of the `#[near]` docs,
with an `#[init]` method and a view of the nonce.

The signature is post-quantum: ML-DSA-65 ([FIPS 204]), checked with `env::ml_dsa_verify`.
`new` takes the key in its string form, `ml-dsa-65:<base58>`. The signature is over the exact
request bytes, with an empty context string and no pre-hash. It is 3309 bytes, which fits well
within the 20 KiB an external call may have.

The test in `tests/` runs it on a nearcore 2.15.0 sandbox.

## Build with:

```bash
cargo near build non-reproducible-wasm
```

[FIPS 204]: https://csrc.nist.gov/pubs/fips/204/final
[NEP-667]: https://github.com/near/NEPs/pull/667
