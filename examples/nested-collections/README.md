# nested-collections

Shows how to nest `near_sdk::store` collections without hand-written prefixes.

Two shapes:

1. A default SDK collection as the child: `LookupMap<u32, IterableMap<AccountId, String, PrefixedSha256>, PrefixedSha256>`.
2. A user struct as the child: `LookupMap<u32, Account, PrefixedSha256>`, where `Account` holds its own
   collections and implements `NestedSdkStore`.

Plus an `IterableMap` parent: `IterableMap<String, IterableSet<AccountId, PrefixedSha256>, PrefixedSha256>`.

Children are created only through `entry(key).or_insert_nested()`. The parent derives the
child's prefix as `parent_prefix ++ b"n" ++ sha256(borsh(key))` for `LookupMap` and
`parent_prefix ++ b"c" ++ b"n" ++ sha256(borsh(key))` for `IterableMap`, so two parents can never
hand out the same prefix and no user input ever becomes a prefix.

Run the tests:

```
cargo test
```

Nested values are removed with the parent's `remove_nested`, which clears the child before
dropping the entry. Collections implement `ClearableStore` already; `Account` implements it by
clearing each of its collection fields.

The tests check the exact storage-key layout, that children of different parents never share
keys, that the old `format!`-based prefix scheme does collide, that `remove_nested` leaves no
records behind for all three parents, and that a plain `remove` resurrects orphaned records.
