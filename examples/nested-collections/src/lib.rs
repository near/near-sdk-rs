//! Nested collections without hand-written prefixes.
//!
//! Two shapes are shown:
//! 1. a default SDK collection as the child: `LookupMap<u32, IterableMap<AccountId, String,
//!    PrefixedSha256>, PrefixedSha256>`;
//! 2. a user struct as the child: `LookupMap<u32, Account, PrefixedSha256>`, where `Account`
//!    owns collections.
//!
//! Children are only ever created through `entry(key).or_insert_nested()`. The parent derives
//! the child's prefix from its own prefix and the key, so no user input becomes a prefix.
use near_sdk::json_types::U128;
use near_sdk::store::ClearableStore;
use near_sdk::store::key::PrefixedSha256;
use near_sdk::store::nested::NestedSdkStore;
use near_sdk::store::{IterableMap, IterableSet, LookupMap};
use near_sdk::{AccountId, BorshStorageKey, PanicOnDefault, env, near};

/// One enum for every top-level prefix. Borsh encodes each variant with a distinct discriminant,
/// so these prefixes are prefix-free: none is a prefix of another.
#[derive(BorshStorageKey)]
#[near(serializers = [borsh])]
enum StorageKey {
    Groups,
    Accounts,
    Teams,
}

/// Shape 2: a user struct holding collections. It receives one derived prefix and fans it out
/// to its fields with a one-byte tag each. Tags are distinct, so field namespaces are prefix-free.
#[near(serializers = [borsh])]
pub struct Account {
    pub balances: IterableMap<AccountId, u128, PrefixedSha256>,
    pub keys: IterableSet<String, PrefixedSha256>,
    pub nonce: u64,
}

impl Account {
    const BALANCES: u8 = 0;
    const KEYS: u8 = 1;
}

fn field_prefix(prefix: &[u8], tag: u8) -> Vec<u8> {
    let mut out = Vec::with_capacity(prefix.len() + 1);
    out.extend_from_slice(prefix);
    out.push(tag);
    out
}

impl NestedSdkStore for Account {
    fn new_nested(prefix: Vec<u8>) -> Self {
        Self {
            balances: IterableMap::with_hasher(field_prefix(&prefix, Self::BALANCES)),
            keys: IterableSet::with_hasher(field_prefix(&prefix, Self::KEYS)),
            nonce: 0,
        }
    }
}

/// Lets parents delete an `Account` completely with `remove_nested`. Every collection field is
/// cleared, which leaves the value in the same state `new_nested` produces. A struct with a
/// `LookupMap` field could not implement this, because its records can never be listed.
impl ClearableStore for Account {
    fn clear(&mut self) {
        self.balances.clear();
        self.keys.clear();
        self.nonce = 0;
    }
}

#[near(contract_state)]
#[derive(PanicOnDefault)]
pub struct Contract {
    /// Shape 1: a default collection as the child.
    groups: LookupMap<u32, IterableMap<AccountId, String, PrefixedSha256>, PrefixedSha256>,
    /// Shape 2: a user struct as the child.
    accounts: LookupMap<u32, Account, PrefixedSha256>,
    /// An `IterableMap` parent. Its children live under `base ++ b"c"`, next to the keys
    /// vector (`b"v"`) and the values map (`b"m"`).
    teams: IterableMap<String, IterableSet<AccountId, PrefixedSha256>, PrefixedSha256>,
}

#[near]
impl Contract {
    #[init]
    pub fn new() -> Self {
        Self {
            groups: LookupMap::with_hasher(StorageKey::Groups),
            accounts: LookupMap::with_hasher(StorageKey::Accounts),
            teams: IterableMap::with_hasher(StorageKey::Teams),
        }
    }

    // ----- shape 1: LookupMap<u32, IterableMap<AccountId, String, PrefixedSha256>> -----

    pub fn set_note(&mut self, group: u32, note: String) {
        let caller = env::predecessor_account_id();

        let group_entry = self.groups.entry(group).or_insert_nested();

        group_entry.insert(caller, note);
    }

    pub fn get_note(&self, group: u32, account: AccountId) -> Option<String> {
        self.groups.get(&group).and_then(|g| g.get(&account).cloned())
    }

    pub fn group_len(&self, group: u32) -> u32 {
        self.groups.get(&group).map(|g| g.len()).unwrap_or(0)
    }

    /// Removes a group and every note in it. A plain `remove` would leave the notes in storage.
    pub fn remove_group(&mut self, group: u32) -> bool {
        self.groups.remove_nested(&group)
    }

    // ----- shape 2: LookupMap<u32, Account> -----

    pub fn deposit(&mut self, account_num: u32, amount: U128) {
        let caller = env::predecessor_account_id();

        let account = self.accounts.entry(account_num).or_insert_nested();

        let balance = account.balances.entry(caller).or_insert(0);
        *balance = balance.checked_add(amount.0).unwrap_or_else(|| env::abort());
        account.nonce += 1;
    }

    pub fn add_key(&mut self, account_number: u32, key: String) {
        let account = self.accounts.entry(account_number).or_insert_nested();

        account.keys.insert(key);
        account.nonce += 1;
    }

    pub fn balance_of(&self, account_number: u32, owner: AccountId) -> U128 {
        U128(
            self.accounts
                .get(&account_number)
                .and_then(|a| a.balances.get(&owner).copied())
                .unwrap_or(0),
        )
    }

    pub fn has_key(&self, account_number: u32, key: String) -> bool {
        self.accounts.get(&account_number).map(|a| a.keys.contains(&key)).unwrap_or(false)
    }

    pub fn nonce(&self, account_number: u32) -> u64 {
        self.accounts.get(&account_number).map(|a| a.nonce).unwrap_or(0)
    }

    /// Removes an account and every record its fields own, through `ClearableStore for Account`.
    pub fn remove_account(&mut self, account_number: u32) -> bool {
        self.accounts.remove_nested(&account_number)
    }

    // ----- IterableMap parent: IterableMap<String, IterableSet<AccountId, PrefixedSha256>> -----

    pub fn join_team(&mut self, team_name: String) {
        let team_member = env::predecessor_account_id();

        let team = self.teams.entry(team_name).or_insert_nested();

        team.insert(team_member);
    }

    pub fn team_members(&self, team_name: String) -> Vec<AccountId> {
        self.teams.get(&team_name).map(|t| t.iter().cloned().collect()).unwrap_or_default()
    }

    pub fn teams(&self) -> Vec<String> {
        self.teams.keys().cloned().collect()
    }

    /// Removes a team and its member set.
    pub fn remove_team(&mut self, team_name: String) -> bool {
        self.teams.remove_nested(&team_name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use near_sdk::borsh::{self, BorshSerialize};
    use near_sdk::test_utils::VMContextBuilder;
    use near_sdk::testing_env;

    // ----- helpers that recompute the expected layout independently of the SDK -----

    /// Child prefix the SDK must derive: `parent ++ b"n" ++ sha256(borsh(key))`.
    fn child_prefix<K: BorshSerialize>(parent: &[u8], key: &K) -> Vec<u8> {
        let hash = env::sha256_array(borsh::to_vec(key).unwrap());
        [parent, b"n", &hash].concat()
    }

    /// Keys-vector slot `index` of an `IterableMap`/`IterableSet` with `prefix`.
    fn vector_slot(prefix: &[u8], index: u32) -> Vec<u8> {
        [prefix, b"v", &index.to_le_bytes()].concat()
    }

    /// Value record of an `IterableMap` with the `PrefixedSha256` hasher.
    fn value_key<K: BorshSerialize>(prefix: &[u8], key: &K) -> Vec<u8> {
        [prefix, b"m", &env::sha256_array(borsh::to_vec(key).unwrap())].concat()
    }

    /// Record key of a `LookupMap` with `PrefixedSha256` hasher
    fn lookup_key<K: BorshSerialize>(prefix: &[u8], key: &K) -> Vec<u8> {
        [prefix, &env::sha256_array(borsh::to_vec(key).unwrap())].concat()
    }

    fn groups_prefix() -> Vec<u8> {
        borsh::to_vec(&StorageKey::Groups).unwrap()
    }
    fn accounts_prefix() -> Vec<u8> {
        borsh::to_vec(&StorageKey::Accounts).unwrap()
    }
    /// An `IterableMap` parent nests under `base ++ b"c"`.
    fn teams_children_prefix() -> Vec<u8> {
        [borsh::to_vec(&StorageKey::Teams).unwrap(), b"c".to_vec()].concat()
    }

    /// Serialize, drop (which flushes), and deserialize: simulates a new transaction.
    fn reload(c: Contract) -> Contract {
        let bytes = borsh::to_vec(&c).unwrap();
        drop(c);
        borsh::from_slice(&bytes).unwrap()
    }

    fn alice() -> AccountId {
        "alice.near".parse().unwrap()
    }
    fn bob() -> AccountId {
        "bob.near".parse().unwrap()
    }
    fn as_caller(ctx: &mut VMContextBuilder, who: AccountId) {
        testing_env!(ctx.predecessor_account_id(who).build());
    }

    // ----- shape 1 -----

    #[test]
    fn shape1_groups_are_isolated_by_key_and_survive_reload() {
        let mut ctx = VMContextBuilder::new();
        as_caller(&mut ctx, alice());
        let mut c = Contract::new();
        c.set_note(1, "a1".into());
        c.set_note(2, "a2".into());
        as_caller(&mut ctx, bob());
        c.set_note(1, "b1".into());
        let c = reload(c);

        assert_eq!(c.get_note(1, alice()), Some("a1".into()));
        assert_eq!(c.get_note(2, alice()), Some("a2".into()));
        assert_eq!(c.get_note(1, bob()), Some("b1".into()));
        assert_eq!(c.get_note(2, bob()), None);
        assert_eq!(c.group_len(1), 2);
        assert_eq!(c.group_len(2), 1);
        assert_eq!(c.group_len(3), 0);
    }

    #[test]
    fn shape1_child_prefix_is_parent_n_hash() {
        let mut ctx = VMContextBuilder::new();
        as_caller(&mut ctx, alice());
        let mut c = Contract::new();
        c.set_note(1, "a1".into());
        let c = reload(c);

        let inner = child_prefix(&groups_prefix(), &1u32);
        assert!(env::storage_has_key(&vector_slot(&inner, 0)), "keys vector slot 0");
        assert!(env::storage_has_key(&value_key(&inner, &alice())), "value record");
        // The SDK's own helper agrees with the hand-computed layout.
        assert_eq!(near_sdk::store::nested::nested_prefix_sha256(groups_prefix(), &1u32), inner);
        // Nothing for group 1 lives under a prefix built from the raw key.
        assert!(!env::storage_has_key(&vector_slot(
            &[groups_prefix(), 1u32.to_le_bytes().to_vec()].concat(),
            0
        )));
        drop(c);
    }

    #[test]
    fn same_key_under_two_parents_never_shares_a_prefix() {
        let mut ctx = VMContextBuilder::new();
        as_caller(&mut ctx, alice());
        let mut c = Contract::new();
        c.set_note(7, "note".into());
        c.deposit(7, U128(5));
        let c = reload(c);

        let g = child_prefix(&groups_prefix(), &7u32);
        let a = child_prefix(&accounts_prefix(), &7u32);
        assert_ne!(g, a);
        assert_eq!(g.len(), a.len());
        // Both children exist, each only under its own parent.
        assert!(env::storage_has_key(&vector_slot(&g, 0)));
        assert!(env::storage_has_key(&vector_slot(&field_prefix(&a, Account::BALANCES), 0)));
        assert!(!env::storage_has_key(&vector_slot(&a, 0)));
        assert!(!env::storage_has_key(&vector_slot(&field_prefix(&g, Account::BALANCES), 0)));
        assert_eq!(c.get_note(7, alice()), Some("note".into()));
        assert_eq!(c.balance_of(7, alice()), U128(5));
        assert_eq!(c.group_len(7), 1);
    }

    /// The anti-pattern this example replaces. Two parents build child prefixes from the caller
    /// with different `format!` schemes. A valid account id can spell the other scheme's bytes,
    /// so the two children write the same storage keys. The derived prefixes never do.
    #[test]
    fn format_prefixes_collide_but_derived_prefixes_do_not() {
        testing_env!(VMContextBuilder::new().build());
        let victim = alice();
        let attacker: AccountId = format!("items-{victim}").parse().unwrap();

        // parent A derives `items-{caller}`, parent B derives `{caller}`
        let mut a_child: IterableMap<u8, u8> =
            IterableMap::new(format!("items-{victim}").into_bytes());
        let mut b_child: IterableMap<u8, u8> = IterableMap::new(attacker.as_bytes().to_vec());
        a_child.insert(0, 1);
        a_child.flush();
        b_child.insert(0, 99);
        b_child.flush();
        drop(b_child);
        // A's map is now a different instance; reload it to see what is on chain.
        let a_state = borsh::to_vec(&a_child).unwrap();
        drop(a_child);
        let a_child: IterableMap<u8, u8> = borsh::from_slice(&a_state).unwrap();
        assert_eq!(a_child[&0], 99, "attacker overwrote the victim's record");

        // Derived prefixes: same keys, different parents, no overlap at all.
        let a = child_prefix(b"A", &victim);
        let b = child_prefix(b"B", &attacker);
        assert_ne!(a, b);
        assert!(!a.starts_with(&b) && !b.starts_with(&a));
        // And even the same parent with the two different accounts differs.
        assert_ne!(child_prefix(b"A", &victim), child_prefix(b"A", &attacker));
    }

    #[test]
    fn shape1_remove_nested_leaves_nothing_and_reinsert_starts_empty() {
        let mut ctx = VMContextBuilder::new();
        as_caller(&mut ctx, alice());
        let mut c = Contract::new();
        c.set_note(1, "a1".into());
        let mut c = reload(c);

        let inner = child_prefix(&groups_prefix(), &1u32);
        let slot0 = vector_slot(&inner, 0);
        let rec = value_key(&inner, &alice());
        assert!(env::storage_has_key(&slot0) && env::storage_has_key(&rec));

        assert!(c.remove_group(1));
        assert!(!c.remove_group(1), "second removal finds nothing");
        let mut c = reload(c);
        assert!(!env::storage_has_key(&slot0) && !env::storage_has_key(&rec));
        assert_eq!(c.group_len(1), 0);

        as_caller(&mut ctx, bob());
        c.set_note(1, "b1".into());
        let c = reload(c);
        assert_eq!(c.group_len(1), 1);
        assert_eq!(c.get_note(1, alice()), None);
        assert_eq!(c.get_note(1, bob()), Some("b1".into()));
    }

    /// Documented hazard: a plain `remove` drops only the parent's record and orphans the child's.
    /// Because the derived prefix is deterministic, re-creating the child under the same key
    /// resurrects them. `remove_nested` exists to prevent exactly this.
    #[test]
    fn shape1_plain_remove_resurrects_orphans() {
        let mut ctx = VMContextBuilder::new();
        as_caller(&mut ctx, alice());
        let mut c = Contract::new();
        c.set_note(1, "a1".into());
        let mut c = reload(c);

        drop(c.groups.remove(&1)); // wrong: use `remove_nested`
        let mut c = reload(c);
        assert_eq!(c.group_len(1), 0);

        as_caller(&mut ctx, bob());
        c.set_note(1, "b1".into());
        let c = reload(c);
        // Fresh child: len counts only bob...
        assert_eq!(c.group_len(1), 1);
        assert_eq!(c.groups.get(&1).unwrap().iter().count(), 1);
        // ...but alice's stale record is reachable again through the same hashed key.
        assert_eq!(c.get_note(1, alice()), Some("a1".into()));
    }

    /// `clear` only schedules deletions. They reach storage when the cleared
    /// value is flushed or dropped. A child re-created under the same key while the cleared value
    /// is still alive reads the old records back. `remove_nested` drops the child before it
    /// returns, so it never has this problem.
    #[test]
    fn shape1_cleared_child_must_be_dropped_before_the_key_is_reused() {
        let mut ctx = VMContextBuilder::new();
        as_caller(&mut ctx, alice());
        let mut c = Contract::new();
        c.set_note(1, "a1".into());
        c.set_note(2, "a2".into());
        let mut c = reload(c);

        // wrong: `old` is still alive, so its deletions have not reached storage
        let mut old = c.groups.remove(&1).unwrap();
        old.clear();
        let fresh = c.groups.entry(1).or_insert_nested();
        assert_eq!(fresh.len(), 0);
        assert_eq!(fresh.get(&alice()), Some(&"a1".to_string()), "the cleared note is visible");
        drop(old);

        // right: drop (or flush) the cleared value first
        let mut old = c.groups.remove(&2).unwrap();
        old.clear();
        drop(old);
        let fresh = c.groups.entry(2).or_insert_nested();
        assert_eq!(fresh.get(&alice()), None);
    }

    // ----- shape 2 -----

    #[test]
    fn shape2_account_fields_are_isolated_and_laid_out_by_tag() {
        let mut ctx = VMContextBuilder::new();
        as_caller(&mut ctx, alice());
        let mut c = Contract::new();
        c.deposit(1, U128(10));
        c.deposit(1, U128(5));
        c.add_key(1, "k1".into());
        as_caller(&mut ctx, bob());
        c.deposit(1, U128(1));
        c.deposit(2, U128(7));
        let c = reload(c);

        assert_eq!(c.balance_of(1, alice()), U128(15));
        assert_eq!(c.balance_of(1, bob()), U128(1));
        assert_eq!(c.balance_of(2, bob()), U128(7));
        assert_eq!(c.balance_of(2, alice()), U128(0));
        assert!(c.has_key(1, "k1".into()));
        assert!(!c.has_key(2, "k1".into()));
        assert_eq!(c.nonce(1), 4);
        assert_eq!(c.nonce(2), 1);

        let acct1 = child_prefix(&accounts_prefix(), &1u32);
        let balances = field_prefix(&acct1, Account::BALANCES);
        let keys = field_prefix(&acct1, Account::KEYS);
        assert!(env::storage_has_key(&vector_slot(&balances, 0)));
        assert!(env::storage_has_key(&vector_slot(&balances, 1)));
        assert!(env::storage_has_key(&vector_slot(&keys, 0)));
        assert!(!env::storage_has_key(&vector_slot(&keys, 1)));
        // The account's own record is the parent's PrefixedSha256 key: prefix ++ sha256(borsh(1u32)).
        assert!(env::storage_has_key(&lookup_key(&accounts_prefix(), &1u32)));
    }

    #[test]
    fn shape2_remove_nested_clears_every_field_and_reinsert_starts_empty() {
        let mut ctx = VMContextBuilder::new();
        as_caller(&mut ctx, alice());
        let mut c = Contract::new();
        c.deposit(1, U128(10));
        c.add_key(1, "k1".into());
        let mut c = reload(c);

        let acct1 = child_prefix(&accounts_prefix(), &1u32);
        let bal0 = vector_slot(&field_prefix(&acct1, Account::BALANCES), 0);
        let key0 = vector_slot(&field_prefix(&acct1, Account::KEYS), 0);
        let record = lookup_key(&accounts_prefix(), &1u32);
        assert!(env::storage_has_key(&bal0) && env::storage_has_key(&key0));
        assert!(env::storage_has_key(&record));

        assert!(c.remove_account(1));
        let mut c = reload(c);
        assert!(!env::storage_has_key(&bal0) && !env::storage_has_key(&key0));
        // The parent's own record is gone too.
        assert!(!env::storage_has_key(&record));
        assert_eq!(c.balance_of(1, alice()), U128(0));
        assert_eq!(c.nonce(1), 0);

        // The same account number reuses the derived prefix and starts empty.
        c.add_key(1, "k2".into());
        let c = reload(c);
        assert!(!c.has_key(1, "k1".into()));
        assert!(c.has_key(1, "k2".into()));
        assert_eq!(c.balance_of(1, alice()), U128(0));
        assert_eq!(c.nonce(1), 1);
    }

    /// `ClearableStore for Account` can also be called directly to reset an account in place,
    /// keeping its entry in the parent.
    #[test]
    fn shape2_clear_in_place_keeps_the_entry() {
        let mut ctx = VMContextBuilder::new();
        as_caller(&mut ctx, alice());
        let mut c = Contract::new();
        c.deposit(1, U128(10));
        c.add_key(1, "k1".into());
        let mut c = reload(c);

        ClearableStore::clear(c.accounts.get_mut(&1).unwrap());
        let c = reload(c);
        assert!(c.accounts.contains_key(&1));
        assert_eq!(c.balance_of(1, alice()), U128(0));
        assert!(!c.has_key(1, "k1".into()));
        assert_eq!(c.nonce(1), 0);
    }

    // ----- IterableMap parent -----

    #[test]
    fn iterable_map_parent_remove_nested_clears_the_set_and_the_key() {
        let mut ctx = VMContextBuilder::new();
        as_caller(&mut ctx, alice());
        let mut c = Contract::new();
        c.join_team("core".into());
        c.join_team("ops".into());
        let mut c = reload(c);

        let core = child_prefix(&teams_children_prefix(), &"core".to_string());
        let slot0 = vector_slot(&core, 0);
        assert!(env::storage_has_key(&slot0));

        assert!(c.remove_team("core".into()));
        let mut c = reload(c);
        assert!(!env::storage_has_key(&slot0));
        assert_eq!(c.teams(), vec!["ops".to_string()]);
        assert!(c.team_members("core".into()).is_empty());

        as_caller(&mut ctx, bob());
        c.join_team("core".into());
        let c = reload(c);
        assert_eq!(c.team_members("core".into()), vec![bob()]);
    }

    #[test]
    fn iterable_map_parent_nests_under_c_namespace() {
        let mut ctx = VMContextBuilder::new();
        as_caller(&mut ctx, alice());
        let mut c = Contract::new();
        c.join_team("core".into());
        as_caller(&mut ctx, bob());
        c.join_team("core".into());
        c.join_team("ops".into());
        let c = reload(c);

        assert_eq!(c.teams().len(), 2);
        assert_eq!(c.team_members("core".into()).len(), 2);
        assert_eq!(c.team_members("ops".into()), vec![bob()]);

        let core = child_prefix(&teams_children_prefix(), &"core".to_string());
        assert!(env::storage_has_key(&vector_slot(&core, 0)));
        assert!(env::storage_has_key(&vector_slot(&core, 1)));
        // Not under the values namespace `base ++ "m"`.

        let wrong = child_prefix(
            &[borsh::to_vec(&StorageKey::Teams).unwrap(), b"m".to_vec()].concat(),
            &"core".to_string(),
        );
        assert!(!env::storage_has_key(&vector_slot(&wrong, 0)));
        // The parent's own value record for "core" is still a bare hash under `base ++ "m" ++
        // sha256(borsh(key))`.
        assert!(env::storage_has_key(&value_key(
            &borsh::to_vec(&StorageKey::Teams).unwrap(),
            &"core".to_string()
        )));
    }
}
