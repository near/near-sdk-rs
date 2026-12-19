#[cfg(test)]
mod tests {
    use near_sdk::{
        AccountId,
        borsh::{self, BorshDeserialize, BorshSerialize},
        env,
        store::{IterableMap, LookupMap, key::PrefixedSha256, nested::nested_prefix_sha256},
        test_utils::VMContextBuilder,
        testing_env,
    };

    // Formerly vulnerable example: both methods used to derive their nested map's
    // prefix from the caller with overlapping schemes (`items-{caller}` vs `{caller}`).
    // Both now go through `or_insert_nested`, which derives the prefix from the parent
    // collection's prefix and the key, so the two parents can never overlap.
    #[derive(BorshSerialize, BorshDeserialize)]
    #[borsh(crate = "near_sdk::borsh")]
    struct AccountPrefixedExample {
        arrays: LookupMap<AccountId, IterableMap<u8, Vec<i32>, PrefixedSha256>, PrefixedSha256>,
        preferences:
            LookupMap<AccountId, IterableMap<u8, Vec<i32>, PrefixedSha256>, PrefixedSha256>,
    }

    impl AccountPrefixedExample {
        fn new() -> Self {
            Self {
                arrays: LookupMap::with_hasher(b"example:arrays".to_vec()),
                preferences: LookupMap::with_hasher(b"example:preferences".to_vec()),
            }
        }

        fn own_array(&self) -> Vec<i32> {
            self.arrays[&env::predecessor_account_id()][&0].clone()
        }

        fn append_to_own_array(&mut self, value: i32) {
            let caller = env::predecessor_account_id();
            let arrays = self.arrays.entry(caller).or_insert_nested();
            arrays.entry(0).or_default().push(value);
        }

        fn save_own_preferences(&mut self, preferences: Vec<i32>) {
            let caller = env::predecessor_account_id();
            let settings = self.preferences.entry(caller).or_insert_nested();
            settings.insert(0, preferences);
        }

        // Preserve collection metadata, flush writes on drop, and discard caches
        // to simulate separate calls without any direct storage writes.
        fn reload(self) -> Self {
            let state = borsh::to_vec(&self).unwrap();
            drop(self);
            borsh::from_slice(&state).unwrap()
        }
    }

    fn alice() -> AccountId {
        "alice.near".parse().unwrap()
    }

    fn bob() -> AccountId {
        "bob.near".parse().unwrap()
    }

    /// Storage key of slot `index` in the keys `Vector` of an `IterableMap` with `prefix`.
    fn iterable_map_vector_slot(prefix: &[u8], index: u32) -> Vec<u8> {
        [prefix, b"v", &index.to_le_bytes()].concat()
    }

    /// Storage key of the value record for `key` in an `IterableMap<K, V, PrefixedSha256>`:
    /// `prefix ++ b"m" ++ sha256(borsh(key))`.
    fn iterable_map_value_key<K: BorshSerialize>(prefix: &[u8], key: &K) -> Vec<u8> {
        [prefix, b"m", &env::sha256_array(borsh::to_vec(key).unwrap())].concat()
    }

    #[test]
    fn forged_account_id_no_longer_overwrites_another_users_array() {
        let alice = alice();
        // A distinct, valid account ID that equals the old `items-{alice}` prefix scheme.
        let attacker: AccountId = format!("items-{alice}").parse().unwrap();
        assert_ne!(alice, attacker);

        let mut context = VMContextBuilder::new();
        testing_env!(context.predecessor_account_id(alice.clone()).build());
        let mut contract = AccountPrefixedExample::new();
        contract.append_to_own_array(10);
        let mut contract = contract.reload();
        assert_eq!(contract.own_array(), vec![10]);

        testing_env!(context.predecessor_account_id(attacker.clone()).build());
        contract.save_own_preferences(vec![99]);
        let contract = contract.reload();

        testing_env!(context.predecessor_account_id(alice.clone()).build());
        // Alice's array is untouched.
        assert_eq!(contract.own_array(), vec![10]);
        // The attacker's preferences landed in their own namespace.
        assert_eq!(contract.preferences[&attacker][&0], vec![99]);

        // The attacker never created an array, and Alice never saved preferences.
        assert!(contract.arrays.get(&attacker).is_none());
        assert!(contract.preferences.get(&alice).is_none());
    }

    #[test]
    fn nested_prefix_layout_is_master_n_hash() {
        let alice = alice();
        let mut context = VMContextBuilder::new();
        testing_env!(context.predecessor_account_id(alice.clone()).build());

        let mut contract = AccountPrefixedExample::new();
        contract.append_to_own_array(10);
        let contract = contract.reload();

        // The parent is a `LookupMap` whose prefix is the master directly.
        let inner_prefix = nested_prefix_sha256(b"example:arrays".to_vec(), &alice);
        assert!(env::storage_has_key(&iterable_map_vector_slot(&inner_prefix, 0)));
        assert!(env::storage_has_key(&iterable_map_value_key(&inner_prefix, &0u8)));

        // Same key under the other parent derives a different prefix with nothing in it.
        let other_prefix = nested_prefix_sha256(b"example:preferences".to_vec(), &alice);
        assert!(!env::storage_has_key(&iterable_map_vector_slot(&other_prefix, 0)));

        // The old `format!` scheme's records do not exist.
        let legacy_prefix = format!("items-{alice}").into_bytes();
        assert!(!env::storage_has_key(&iterable_map_vector_slot(&legacy_prefix, 0)));

        drop(contract);
    }

    #[test]
    fn nested_retrieval_survives_reload_and_isolates_parents_and_keys() {
        let alice = alice();
        let bob = bob();
        let mut context = VMContextBuilder::new();

        testing_env!(context.predecessor_account_id(alice.clone()).build());
        let mut contract = AccountPrefixedExample::new();
        contract.append_to_own_array(1);
        contract.append_to_own_array(2);
        contract.save_own_preferences(vec![7, 8]);
        let mut contract = contract.reload();
        contract.append_to_own_array(3);
        let mut contract = contract.reload();

        assert_eq!(contract.own_array(), vec![1, 2, 3]);
        assert_eq!(contract.preferences[&alice][&0], vec![7, 8]);

        testing_env!(context.predecessor_account_id(bob.clone()).build());
        contract.append_to_own_array(4);
        let contract = contract.reload();
        assert_eq!(contract.own_array(), vec![4]);
        assert_eq!(contract.arrays[&alice][&0], vec![1, 2, 3]);
        assert_eq!(contract.arrays[&alice].len(), 1);
        assert_eq!(contract.arrays[&bob].len(), 1);
    }

    #[test]
    fn nested_removal_with_clear_then_reinsert_starts_empty() {
        let alice = alice();
        let mut context = VMContextBuilder::new();
        testing_env!(context.predecessor_account_id(alice.clone()).build());

        let mut contract = AccountPrefixedExample::new();
        contract.append_to_own_array(10);
        let mut contract = contract.reload();

        let inner_prefix = nested_prefix_sha256(b"example:arrays".to_vec(), &alice);
        let slot0 = iterable_map_vector_slot(&inner_prefix, 0);
        let value0 = iterable_map_value_key(&inner_prefix, &0u8);
        assert!(env::storage_has_key(&slot0));
        assert!(env::storage_has_key(&value0));

        // Correct removal pattern: clear the nested collection before dropping it.
        let mut inner = contract.arrays.remove(&alice).expect("alice has an array");
        inner.clear();
        drop(inner);
        let mut contract = contract.reload();

        assert!(contract.arrays.get(&alice).is_none());
        assert!(!env::storage_has_key(&slot0));
        assert!(!env::storage_has_key(&value0));

        // Re-inserting derives the same prefix; since it was cleared, it starts empty.
        contract.append_to_own_array(20);
        let contract = contract.reload();
        assert_eq!(contract.own_array(), vec![20]);
        assert_eq!(contract.arrays[&alice].len(), 1);
    }

    /// Documents the hazard of removing a nested collection without `clear()`: the inner
    /// records are orphaned, and because the derived prefix is deterministic, re-inserting
    /// the same key resurrects them while the fresh `len` does not account for them.
    #[test]
    fn nested_removal_without_clear_resurrects_orphaned_records() {
        let alice = alice();
        let mut context = VMContextBuilder::new();
        testing_env!(context.predecessor_account_id(alice.clone()).build());

        let mut contract = AccountPrefixedExample::new();
        contract.append_to_own_array(10);
        let mut contract = contract.reload();

        let inner_prefix = nested_prefix_sha256(b"example:arrays".to_vec(), &alice);
        let slot0 = iterable_map_vector_slot(&inner_prefix, 0);
        let value0 = iterable_map_value_key(&inner_prefix, &0u8);

        // Drop without clearing: `Drop` flushes, it does not delete.
        drop(contract.arrays.remove(&alice));
        let mut contract = contract.reload();
        assert!(contract.arrays.get(&alice).is_none());
        assert!(env::storage_has_key(&slot0), "orphaned vector slot remains");
        assert!(env::storage_has_key(&value0), "orphaned value record remains");

        contract.append_to_own_array(20);
        let contract = contract.reload();
        let inner = &contract.arrays[&alice];
        // The stale value record is found under the same hashed key and extended.
        assert_eq!(inner[&0], vec![10, 20]);
        // The keys vector is fresh and does not know about the resurrected entry.
        assert_eq!(inner.len(), 0);
        assert_eq!(inner.iter().count(), 0);
    }
}
