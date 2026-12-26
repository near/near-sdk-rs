//! Lazy migration of nested collections from hand-built prefixes to `or_insert_nested`.
//!
//! The deployed code stored `groups` and `boards` as maps of `IterableMap`s whose prefixes the
//! contract built by hand ([`OldState`]). This version keeps those maps as `*_legacy` and adds
//! new maps whose parents derive every child's prefix.
//!
//! The upgrade has two parts:
//!
//! 1. [`Contract::migrate`] rewrites the root state record. It moves no notes, so its cost does
//!    not depend on how much data the contract holds. Call it in the same transaction that
//!    deploys this code, so a failed migration reverts the deploy.
//! 2. A note moves from the old shape to the new one the first time it is read or written, and
//!    a legacy group or board is deleted when its last note leaves. A note is always in exactly
//!    one of the two shapes.
//!
//! The migration of `boards` can be seen to finish - the legacy parent is an `IterableMap`, so
//! [`Contract::legacy_boards_left`] reaches zero and a later upgrade can drop the field. The
//! migration of `groups` cannot as a `LookupMap` does not know whether it is empty, so
//! `groups_legacy` has to stay unless the group ids are collected off-chain.
use near_sdk::{
    AccountId, BorshStorageKey, PanicOnDefault, env, near,
    store::{IterableMap, LookupMap, key::PrefixedSha256},
};

#[derive(BorshStorageKey)]
#[near(serializers = [borsh])]
#[borsh(use_discriminant = true)]
enum StorageKey {
    // Used by the deployed code. These values must never change.
    Groups = 0,
    Boards = 1,
    // Added by this version. The new maps get prefixes of their own.
    GroupsV2 = 2,
    BoardsV2 = 3,
}

/// The contract state as the deployed code stored it. `migrate` reads the old state record
/// through this struct, so it must repeat the old state struct exactly:
///
/// - The same fields in the same order. The record has no field names and is read field by
///   field.
/// - The same collection, key, value and hasher types. The record holds only each collection's
///   prefix (and, for an `IterableMap`, its length), not these types. Specified types decide
///   which storage keys a collection uses and how its entries are decoded, so with a different
///   type the old entries would not be found.
#[near(serializers = [borsh])]
pub struct OldState {
    groups: LookupMap<u32, IterableMap<AccountId, String>>,
    boards: IterableMap<u32, IterableMap<AccountId, String>>,
}

#[near(contract_state)]
#[derive(PanicOnDefault)]
pub struct Contract {
    // Old group shape. Only read and emptied by this version, never inserted into.
    groups_legacy: LookupMap<u32, IterableMap<AccountId, String>>,
    // New group shape. Every write goes here.
    groups: LookupMap<u32, IterableMap<AccountId, String, PrefixedSha256>, PrefixedSha256>,
    // Old board shape. Only read and emptied by this version, never inserted into.
    boards_legacy: IterableMap<u32, IterableMap<AccountId, String>>,
    // New board shape. Every write goes here.
    boards: IterableMap<u32, IterableMap<AccountId, String, PrefixedSha256>, PrefixedSha256>,
}

#[near]
impl Contract {
    /// Converts the deployed state into this version's state. Runs once: the result no longer
    /// has the old layout, so a second call fails to deserialize it.
    ///
    /// `#[init(ignore_state)]` stops the SDK from loading the state as `Contract`, which would
    /// fail. `#[private]` allows only the contract account itself to call it.
    #[private]
    #[init(ignore_state)]
    pub fn migrate() -> Self {
        let old: OldState =
            env::state_read().unwrap_or_else(|| env::panic_str("Old state not found"));

        Self {
            // The handles are carried over as they are, so every legacy note stays in place.
            groups_legacy: old.groups,
            groups: LookupMap::with_hasher(StorageKey::GroupsV2),
            boards_legacy: old.boards,
            boards: IterableMap::with_hasher(StorageKey::BoardsV2),
        }
    }

    /// For a fresh deployment. The legacy maps stay empty.
    #[init]
    pub fn new() -> Self {
        // NOTE: Here we show a safe example with V2 map having its own `StorageKey` variant.
        // However, it is possible to have both `LookupMap`s share one prefix. That will be safe
        // if two key shapes have different lengths, for instance: a legacy record with `Identity`
        // hasher is `prefix ++ borsh(u32)` (5 bytes), a new record with `PrefixedSha256` hasher
        // is `prefix ++ sha256(..)` (33 bytes) and every nested record is longer still. But, with
        // a variable-length legacy key such as `String`, sharing a prefix would not work.
        Self {
            groups_legacy: LookupMap::new(StorageKey::Groups),
            groups: LookupMap::with_hasher(StorageKey::GroupsV2),
            boards_legacy: IterableMap::new(StorageKey::Boards),
            boards: IterableMap::with_hasher(StorageKey::BoardsV2),
        }
    }

    /// Hand-built prefix of a legacy group: `b"g" ++ borsh(group)`.
    fn legacy_group_prefix(group: u32) -> Vec<u8> {
        [b"g".as_slice(), &group.to_le_bytes()].concat()
    }

    /// Hand-built prefix of a legacy board: `b"b" ++ borsh(board)`.
    fn legacy_board_prefix(board: u32) -> Vec<u8> {
        [b"b".as_slice(), &board.to_le_bytes()].concat()
    }

    // This function is here just for tests
    pub fn set_note_legacy(&mut self, group: u32, note: String) {
        let caller = env::predecessor_account_id();

        let group_entry = self
            .groups_legacy
            .entry(group)
            .or_insert_with(|| IterableMap::new(Contract::legacy_group_prefix(group)));

        group_entry.insert(caller, note);
    }

    // This function is here just for tests
    pub fn set_board_legacy(&mut self, board: u32, note: String) {
        let caller = env::predecessor_account_id();

        let board_entry = self
            .boards_legacy
            .entry(board)
            .or_insert_with(|| IterableMap::new(Contract::legacy_board_prefix(board)));

        board_entry.insert(caller, note);
    }

    /// Boards that still hold notes in the old shape. Zero means `boards_legacy` can be dropped
    /// by the next upgrade. There is no such counter for `groups_legacy`.
    pub fn legacy_boards_left(&self) -> u32 {
        self.boards_legacy.len()
    }

    /// Takes `account`'s note out of the legacy group, and deletes the group once it is empty.
    fn find_group_legacy_and_remove(&mut self, group: &u32, account: &AccountId) -> Option<String> {
        // Probe with read-only access first. `get_mut` marks the parent's entry as modified,
        // which costs a storage write at the end of the call even when there is nothing to move.
        if !self.groups_legacy.get(group).is_some_and(|g| g.contains_key(account)) {
            return None;
        }

        let legacy_group = self.groups_legacy.get_mut(group)?;
        let note = legacy_group.remove(account);

        if legacy_group.is_empty() {
            // The group has no records left, so a plain `remove` orphans nothing. Dropping the
            // removed group flushes the deletion of its last note.
            drop(self.groups_legacy.remove(group));
        }

        note
    }

    pub fn set_group_note(&mut self, group: u32, note: String) {
        let caller = env::predecessor_account_id();

        // The new note replaces the legacy one, so the legacy note is only cleaned up.
        let _ = self.find_group_legacy_and_remove(&group, &caller);
        let group_entry = self.groups.entry(group).or_insert_nested();

        group_entry.insert(caller, note);
    }

    /// Returns the note and moves it to the new shape if it was still in the legacy one. This
    /// writes to storage, so it could be sent as a transaction and cannot be a view call.
    pub fn get_group_note(&mut self, group: u32, account: AccountId) -> Option<String> {
        // Already moved, or written after the upgrade.
        if let Some(note) = self.groups.get(&group).and_then(|g| g.get(&account)) {
            return Some(note.clone());
        }

        // The new group may exist without this note: other accounts can have moved first.
        let nested_note = self.find_group_legacy_and_remove(&group, &account);
        if let Some(ref note) = nested_note {
            self.groups.entry(group).or_insert_nested().insert(account, note.clone());
        }

        nested_note
    }

    /// Takes `account`'s note out of the legacy board, and deletes the board once it is empty.
    fn find_board_legacy_and_remove(&mut self, board: &u32, account: &AccountId) -> Option<String> {
        // Probe with read-only access first. `get_mut` marks the parent's entry as modified,
        // which costs a storage write at the end of the call even when there is nothing to move.
        if !self.boards_legacy.get(board).is_some_and(|g| g.contains_key(account)) {
            return None;
        }

        let legacy_board = self.boards_legacy.get_mut(board)?;
        let note = legacy_board.remove(account);

        if legacy_board.is_empty() {
            // The board has no records left, so a plain `remove` orphans nothing. Dropping the
            // removed board flushes the deletion of its last note.
            drop(self.boards_legacy.remove(board));
        }

        note
    }

    pub fn set_board_note(&mut self, board: u32, note: String) {
        let caller = env::predecessor_account_id();

        // The new note replaces the legacy one, so the legacy note is only cleaned up.
        let _ = self.find_board_legacy_and_remove(&board, &caller);
        let board_entry = self.boards.entry(board).or_insert_nested();

        board_entry.insert(caller, note);
    }

    /// Returns the note and moves it to the new shape if it was still in the legacy one. This
    /// writes to storage, so it could be sent as a transaction and cannot be a view call.
    pub fn get_board_note(&mut self, board: u32, account: AccountId) -> Option<String> {
        // Already moved, or written after the upgrade.
        if let Some(note) = self.boards.get(&board).and_then(|g| g.get(&account)) {
            return Some(note.clone());
        }

        // The new board may exist without this note: other accounts can have moved first.
        let nested_note = self.find_board_legacy_and_remove(&board, &account);
        if let Some(ref note) = nested_note {
            self.boards.entry(board).or_insert_nested().insert(account, note.clone());
        }

        nested_note
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use near_sdk::borsh::{self, BorshSerialize};
    use near_sdk::store::nested::nested_prefix_sha256;
    use near_sdk::test_utils::VMContextBuilder;
    use near_sdk::testing_env;

    // ----- helpers that recompute the expected layout independently of the SDK -----

    /// Keys-vector slot `index` of an `IterableMap`/`IterableSet` with `prefix`.
    fn vector_slot(prefix: &[u8], index: u32) -> Vec<u8> {
        [prefix, b"v", &index.to_le_bytes()].concat()
    }

    /// Value record of an `IterableMap` with the `PrefixedSha256` hasher.
    fn value_key<K: BorshSerialize>(prefix: &[u8], key: &K) -> Vec<u8> {
        [prefix, b"m", &env::sha256_array(borsh::to_vec(key).unwrap())].concat()
    }

    /// Record key of a `LookupMap` with the `PrefixedSha256` hasher.
    fn lookup_key<K: BorshSerialize>(prefix: &[u8], key: &K) -> Vec<u8> {
        [prefix, &env::sha256_array(borsh::to_vec(key).unwrap())].concat()
    }

    /// Value record of a legacy `IterableMap` with the default `Sha256` hasher: a bare hash.
    fn legacy_value_key<K: BorshSerialize>(prefix: &[u8], key: &K) -> Vec<u8> {
        env::sha256_array([prefix, b"m", &borsh::to_vec(key).unwrap()].concat()).to_vec()
    }

    /// Record key of the legacy `LookupMap` with the default `Identity` hasher.
    fn legacy_lookup_key(group: u32) -> Vec<u8> {
        [borsh::to_vec(&StorageKey::Groups).unwrap(), group.to_le_bytes().to_vec()].concat()
    }

    /// Hand-built prefix of a legacy group.
    fn legacy_group_prefix(group: u32) -> Vec<u8> {
        [b"g".as_slice(), &group.to_le_bytes()].concat()
    }

    /// Hand-built prefix of a legacy board.
    fn legacy_board_prefix(board: u32) -> Vec<u8> {
        [b"b".as_slice(), &board.to_le_bytes()].concat()
    }

    /// Derived prefix of a new group. The parent is a `LookupMap`, which derives its children's
    /// prefixes from its own prefix.
    fn new_group_prefix(group: u32) -> Vec<u8> {
        nested_prefix_sha256(borsh::to_vec(&StorageKey::GroupsV2).unwrap(), &group)
    }

    /// Derived prefix of a new board. The parent is an `IterableMap`, which derives its
    /// children's prefixes from `prefix ++ "c"`.
    fn new_board_prefix(board: u32) -> Vec<u8> {
        let children = [borsh::to_vec(&StorageKey::BoardsV2).unwrap(), b"c".to_vec()].concat();
        nested_prefix_sha256(children, &board)
    }

    // ----- helpers that play the role of the runtime -----

    /// A note the deployed code stored: `(group or board, author, text)`.
    type Note<'a> = (u32, AccountId, &'a str);

    /// Writes what the deployed code left behind: the old `STATE` record and the notes, every
    /// group and board under its hand-built prefix.
    fn write_deployed_state(groups: &[Note], boards: &[Note]) {
        let mut old = OldState {
            groups: LookupMap::new(StorageKey::Groups),
            boards: IterableMap::new(StorageKey::Boards),
        };
        for (group, who, note) in groups {
            old.groups
                .entry(*group)
                .or_insert_with(|| IterableMap::new(legacy_group_prefix(*group)))
                .insert(who.clone(), note.to_string());
        }
        for (board, who, note) in boards {
            old.boards
                .entry(*board)
                .or_insert_with(|| IterableMap::new(legacy_board_prefix(*board)))
                .insert(who.clone(), note.to_string());
        }
        env::state_write(&old);
        // `old` is dropped here, which flushes the records.
    }

    /// The deployed state after the upgrade: `migrate` has run and its result is stored.
    fn upgraded(groups: &[Note], boards: &[Note]) -> Contract {
        write_deployed_state(groups, boards);
        reload(Contract::migrate())
    }

    /// What the runtime does between two calls: store the state, drop the contract (which
    /// flushes its collections), and load the state again.
    fn reload(c: Contract) -> Contract {
        env::state_write(&c);
        drop(c);
        env::state_read().unwrap()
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

    /// An upgraded contract whose legacy group 1 holds a note from alice (slot 0) and one from
    /// bob (slot 1).
    fn with_legacy_group_notes_from_alice_and_bob() -> Contract {
        let c = upgraded(&[(1, alice(), "a1"), (1, bob(), "b1")], &[]);

        let legacy = legacy_group_prefix(1);
        assert!(env::storage_has_key(&legacy_lookup_key(1)));
        assert!(env::storage_has_key(&vector_slot(&legacy, 0)));
        assert!(env::storage_has_key(&vector_slot(&legacy, 1)));
        assert!(env::storage_has_key(&legacy_value_key(&legacy, &alice())));
        assert!(env::storage_has_key(&legacy_value_key(&legacy, &bob())));
        c
    }

    /// No record of legacy group 1 is left in storage. The `groups_legacy` map itself is still a
    /// field of the state: only a later upgrade can drop it.
    fn assert_legacy_group_has_no_records(c: &Contract) {
        let legacy = legacy_group_prefix(1);
        assert!(c.groups_legacy.get(&1).is_none());
        assert!(!env::storage_has_key(&legacy_lookup_key(1)), "parent's record");
        assert!(!env::storage_has_key(&vector_slot(&legacy, 0)), "keys vector, slot 0");
        assert!(!env::storage_has_key(&vector_slot(&legacy, 1)), "keys vector, slot 1");
        assert!(
            !env::storage_has_key(&legacy_value_key(&legacy, &alice())),
            "alice's value record"
        );
        assert!(!env::storage_has_key(&legacy_value_key(&legacy, &bob())), "bob's value record");
    }

    /// An upgraded contract whose legacy board 1 holds a note from alice (slot 0) and one from
    /// bob (slot 1).
    fn with_legacy_board_notes_from_alice_and_bob() -> Contract {
        let c = upgraded(&[], &[(1, alice(), "a1"), (1, bob(), "b1")]);

        let parent = borsh::to_vec(&StorageKey::Boards).unwrap();
        let legacy = legacy_board_prefix(1);
        assert!(env::storage_has_key(&vector_slot(&parent, 0)));
        assert!(env::storage_has_key(&legacy_value_key(&parent, &1u32)));
        assert!(env::storage_has_key(&vector_slot(&legacy, 0)));
        assert!(env::storage_has_key(&vector_slot(&legacy, 1)));
        assert!(env::storage_has_key(&legacy_value_key(&legacy, &alice())));
        assert!(env::storage_has_key(&legacy_value_key(&legacy, &bob())));
        c
    }

    /// No record of legacy board 1 is left in storage, and the legacy parent no longer lists it.
    /// The `boards_legacy` map itself is still a field of the state: only a later upgrade can
    /// drop it.
    fn assert_legacy_board_has_no_records(c: &Contract) {
        let parent = borsh::to_vec(&StorageKey::Boards).unwrap();
        let legacy = legacy_board_prefix(1);
        assert!(c.boards_legacy.get(&1).is_none());
        assert_eq!(c.legacy_boards_left(), 0);
        assert!(!env::storage_has_key(&vector_slot(&parent, 0)), "parent's keys vector");
        assert!(!env::storage_has_key(&legacy_value_key(&parent, &1u32)), "parent's value record");
        assert!(!env::storage_has_key(&vector_slot(&legacy, 0)), "keys vector, slot 0");
        assert!(!env::storage_has_key(&vector_slot(&legacy, 1)), "keys vector, slot 1");
        assert!(
            !env::storage_has_key(&legacy_value_key(&legacy, &alice())),
            "alice's value record"
        );
        assert!(!env::storage_has_key(&legacy_value_key(&legacy, &bob())), "bob's value record");
    }

    // ----- the upgrade itself -----

    /// `migrate` rewrites the `STATE` record and nothing else: the legacy handles are carried
    /// over as they are and the new maps start empty under their own prefixes.
    #[test]
    fn migrate_swaps_the_handles_and_moves_no_records() {
        write_deployed_state(
            &[(1, alice(), "a1"), (1, bob(), "b1")],
            &[(1, alice(), "a1"), (1, bob(), "b1")],
        );
        let old_state = env::storage_read(b"STATE").unwrap();
        let usage = env::storage_usage();
        // `groups` is a prefix; `boards` is a length, the keys prefix and the values prefix.
        assert_eq!(
            old_state,
            [[1, 0, 0, 0, 0].as_slice(), &[1, 0, 0, 0, 2, 0, 0, 0, 1, b'v', 2, 0, 0, 0, 1, b'm']]
                .concat()
        );

        let c = reload(Contract::migrate());

        let new_state = env::storage_read(b"STATE").unwrap();
        assert_eq!(
            new_state,
            [
                // groups_legacy: the old handle
                &old_state[..5],
                // groups: empty, under `GroupsV2`
                &[1, 0, 0, 0, 2],
                // boards_legacy: the old handle
                &old_state[5..],
                // boards: empty, under `BoardsV2`
                &[0, 0, 0, 0, 2, 0, 0, 0, 3, b'v', 2, 0, 0, 0, 3, b'm'],
            ]
            .concat()
        );
        // Only `STATE` grew.
        assert_eq!(env::storage_usage() - usage, (new_state.len() - old_state.len()) as u64);

        // Every legacy note is still readable through the carried-over handles.
        assert_eq!(c.groups_legacy.get(&1).unwrap().get(&alice()), Some(&"a1".to_string()));
        assert_eq!(c.groups_legacy.get(&1).unwrap().get(&bob()), Some(&"b1".to_string()));
        assert_eq!(c.boards_legacy.get(&1).unwrap().get(&alice()), Some(&"a1".to_string()));
        assert_eq!(c.boards_legacy.get(&1).unwrap().get(&bob()), Some(&"b1".to_string()));
        assert_eq!(c.legacy_boards_left(), 1);
        // Nothing has moved yet.
        assert!(c.groups.get(&1).is_none());
        assert!(c.boards.is_empty());
    }

    /// The new `STATE` does not have the old layout, so a second `migrate` cannot read it.
    #[test]
    #[should_panic(expected = "Cannot deserialize the contract state")]
    fn migrate_cannot_run_twice() {
        let _ = upgraded(&[(1, alice(), "a1")], &[(1, alice(), "a1")]);
        let _ = Contract::migrate();
    }

    #[test]
    #[should_panic(expected = "Old state not found")]
    fn migrate_needs_a_deployed_state() {
        let _ = Contract::migrate();
    }

    /// The whole life of a lazy migration: notes move one by one as they are read, and the
    /// legacy maps have no entry left once the last note has moved.
    #[test]
    fn notes_move_on_first_read_after_migrate() {
        let mut c = upgraded(
            &[(1, alice(), "a1"), (1, bob(), "b1")],
            &[(1, alice(), "a1"), (1, bob(), "b1")],
        );

        assert_eq!(c.get_group_note(1, alice()), Some("a1".into()));
        assert_eq!(c.get_board_note(1, alice()), Some("a1".into()));
        let mut c = reload(c);
        assert_eq!(c.groups.get(&1).unwrap().len(), 1);
        assert_eq!(c.groups_legacy.get(&1).unwrap().len(), 1);
        assert_eq!(c.boards.get(&1).unwrap().len(), 1);
        assert_eq!(c.boards_legacy.get(&1).unwrap().len(), 1);
        assert_eq!(c.legacy_boards_left(), 1);

        assert_eq!(c.get_group_note(1, bob()), Some("b1".into()));
        assert_eq!(c.get_board_note(1, bob()), Some("b1".into()));
        let c = reload(c);
        assert_eq!(c.groups.get(&1).unwrap().len(), 2);
        assert!(c.groups_legacy.get(&1).is_none());
        assert_eq!(c.boards.get(&1).unwrap().len(), 2);
        assert!(c.boards_legacy.get(&1).is_none());
        assert_eq!(c.legacy_boards_left(), 0);
    }

    // ----- groups: the legacy parent is a `LookupMap` -----

    /// A read moves the reader's note: its legacy records are removed and it is reinserted
    /// under the derived prefix. Once every note has moved, no record of the legacy group is
    /// left in storage.
    #[test]
    fn legacy_group_record_is_reinserted_on_get() {
        let mut c = with_legacy_group_notes_from_alice_and_bob();

        let (legacy, new) = (legacy_group_prefix(1), new_group_prefix(1));
        let parent = borsh::to_vec(&StorageKey::GroupsV2).unwrap();
        assert!(!env::storage_has_key(&lookup_key(&parent, &1u32)));
        assert!(!env::storage_has_key(&value_key(&new, &alice())));

        // Get a note that lazily migrates to new storage
        assert_eq!(c.get_group_note(1, alice()), Some("a1".into()));
        let mut c = reload(c);

        // The note now lives under the derived prefix, in the layout `or_insert_nested` produces.
        assert!(env::storage_has_key(&lookup_key(&parent, &1u32)));
        assert!(env::storage_has_key(&vector_slot(&new, 0)));
        assert!(env::storage_has_key(&value_key(&new, &alice())));
        assert_eq!(c.groups.get(&1).unwrap().len(), 1);
        // Its legacy records are removed. Bob's note keeps the rest of the legacy group in place.
        assert!(!env::storage_has_key(&legacy_value_key(&legacy, &alice())));
        assert!(env::storage_has_key(&legacy_value_key(&legacy, &bob())));
        assert!(env::storage_has_key(&legacy_lookup_key(1)));
        assert_eq!(c.groups_legacy.get(&1).unwrap().len(), 1);
        // `remove` swaps the last key into the freed slot, so slot 0 stays and slot 1 goes.
        assert!(env::storage_has_key(&vector_slot(&legacy, 0)));
        assert!(!env::storage_has_key(&vector_slot(&legacy, 1)));

        // Later reads are served from the new group and move nothing.
        assert_eq!(c.get_group_note(1, alice()), Some("a1".into()));
        let mut c = reload(c);
        assert_eq!(c.groups.get(&1).unwrap().len(), 1);
        assert_eq!(c.groups_legacy.get(&1).unwrap().len(), 1);

        // The last note moves, and no record of the legacy group is left.
        assert_eq!(c.get_group_note(1, bob()), Some("b1".into()));
        let mut c = reload(c);
        assert_legacy_group_has_no_records(&c);
        assert_eq!(c.groups.get(&1).unwrap().len(), 2);
        assert_eq!(c.get_group_note(1, alice()), Some("a1".into()));
        assert_eq!(c.get_group_note(1, bob()), Some("b1".into()));
    }

    /// A write replaces the writer's legacy note: its legacy records are removed and the new
    /// note is stored under the derived prefix. Once every note has been replaced, no record of
    /// the legacy group is left in storage.
    #[test]
    fn legacy_group_record_is_removed_on_set() {
        let mut ctx = VMContextBuilder::new();
        let mut c = with_legacy_group_notes_from_alice_and_bob();
        let (legacy, new) = (legacy_group_prefix(1), new_group_prefix(1));

        // Set a note that lazily migrates to new storage
        as_caller(&mut ctx, alice());
        c.set_group_note(1, "a2".into());
        let mut c = reload(c);

        assert!(env::storage_has_key(&value_key(&new, &alice())));
        // Alice's legacy records are removed. Bob's note keeps the rest of the legacy group in
        // place.
        assert!(!env::storage_has_key(&legacy_value_key(&legacy, &alice())));
        assert!(env::storage_has_key(&legacy_value_key(&legacy, &bob())));
        assert!(env::storage_has_key(&legacy_lookup_key(1)));
        assert_eq!(c.groups_legacy.get(&1).unwrap().len(), 1);
        // The legacy note is gone for good: it cannot come back through a later read.
        assert_eq!(c.get_group_note(1, alice()), Some("a2".into()));
        let mut c = reload(c);
        assert_eq!(c.groups.get(&1).unwrap().len(), 1);

        // The last note is replaced, and no record of the legacy group is left.
        as_caller(&mut ctx, bob());
        c.set_group_note(1, "b2".into());
        let mut c = reload(c);
        assert_legacy_group_has_no_records(&c);
        assert_eq!(c.groups.get(&1).unwrap().len(), 2);
        assert_eq!(c.get_group_note(1, alice()), Some("a2".into()));
        assert_eq!(c.get_group_note(1, bob()), Some("b2".into()));
    }

    /// The new group can exist while some notes are still in the legacy one. A read must look
    /// for the note, not for the group.
    #[test]
    fn legacy_note_is_found_after_another_account_created_the_new_group() {
        let mut ctx = VMContextBuilder::new();
        let mut c = with_legacy_group_notes_from_alice_and_bob();

        as_caller(&mut ctx, bob());
        c.set_group_note(1, "b2".into());
        let mut c = reload(c);
        let parent = borsh::to_vec(&StorageKey::GroupsV2).unwrap();
        assert!(env::storage_has_key(&lookup_key(&parent, &1u32)));

        assert_eq!(c.get_group_note(1, alice()), Some("a1".into()));
        let c = reload(c);
        assert_legacy_group_has_no_records(&c);
        assert_eq!(c.groups.get(&1).unwrap().len(), 2);
    }

    /// Two legacy groups created by the same account hold separate notes and move separately.
    #[test]
    fn legacy_groups_of_one_account_move_independently() {
        let mut c = upgraded(&[(1, alice(), "g1"), (2, alice(), "g2")], &[]);
        let parent = borsh::to_vec(&StorageKey::GroupsV2).unwrap();
        assert_eq!(c.groups_legacy.get(&1).unwrap().len(), 1);
        assert_eq!(c.groups_legacy.get(&2).unwrap().len(), 1);
        assert!(env::storage_has_key(&legacy_lookup_key(2)));

        assert_eq!(c.get_group_note(2, alice()), Some("g2".into()));
        let mut c = reload(c);
        // Group 1 is untouched until it is used.
        assert!(env::storage_has_key(&legacy_lookup_key(1)));
        assert!(!env::storage_has_key(&legacy_lookup_key(2)));
        assert!(env::storage_has_key(&legacy_value_key(&legacy_group_prefix(1), &alice())));
        assert!(!env::storage_has_key(&lookup_key(&parent, &1u32)));

        assert_eq!(c.get_group_note(1, alice()), Some("g1".into()));
        let c = reload(c);
        assert!(!env::storage_has_key(&legacy_lookup_key(1)));
        assert_eq!(c.groups.get(&1).unwrap().len(), 1);
        assert_eq!(c.groups.get(&2).unwrap().len(), 1);
        assert!(env::storage_has_key(&value_key(&new_group_prefix(1), &alice())));
        assert!(env::storage_has_key(&value_key(&new_group_prefix(2), &alice())));
    }

    /// A read that finds nothing moves nothing and creates nothing.
    #[test]
    fn missing_note_returns_none_and_leaves_storage_alone() {
        let mut c = upgraded(&[(1, alice(), "a1")], &[(1, alice(), "a1")]);
        let before = env::storage_usage();

        // No such group or board, and a group and a board without a note from this account.
        assert_eq!(c.get_group_note(9, alice()), None);
        assert_eq!(c.get_group_note(1, bob()), None);
        assert_eq!(c.get_board_note(9, alice()), None);
        assert_eq!(c.get_board_note(1, bob()), None);
        let c = reload(c);

        assert_eq!(env::storage_usage(), before);
        let parent = borsh::to_vec(&StorageKey::GroupsV2).unwrap();
        assert!(!env::storage_has_key(&lookup_key(&parent, &9u32)));
        assert!(!env::storage_has_key(&lookup_key(&parent, &1u32)));
        assert!(c.boards.is_empty());
        // Alice's legacy notes are still where they were.
        assert!(env::storage_has_key(&legacy_lookup_key(1)));
        assert!(env::storage_has_key(&legacy_value_key(&legacy_group_prefix(1), &alice())));
        assert_eq!(c.groups_legacy.get(&1).unwrap().len(), 1);
        assert!(env::storage_has_key(&legacy_value_key(&legacy_board_prefix(1), &alice())));
        assert_eq!(c.boards_legacy.get(&1).unwrap().len(), 1);
    }

    // ----- boards: the legacy parent is an `IterableMap` -----

    /// A read moves the reader's note: its legacy records are removed and it is reinserted
    /// under the derived prefix. Once every note has moved, no record of the legacy board is
    /// left in storage and the legacy parent no longer lists it.
    #[test]
    fn legacy_board_record_is_reinserted_on_get() {
        let mut c = with_legacy_board_notes_from_alice_and_bob();

        let (legacy, new) = (legacy_board_prefix(1), new_board_prefix(1));
        let parent = borsh::to_vec(&StorageKey::BoardsV2).unwrap();
        assert!(!env::storage_has_key(&vector_slot(&parent, 0)));
        assert!(!env::storage_has_key(&value_key(&parent, &1u32)));
        assert!(!env::storage_has_key(&value_key(&new, &alice())));

        // Get a note that lazily migrates to new storage
        assert_eq!(c.get_board_note(1, alice()), Some("a1".into()));
        let mut c = reload(c);

        // The new parent lists the board, and the note lives under the derived prefix.
        assert!(env::storage_has_key(&vector_slot(&parent, 0)));
        assert!(env::storage_has_key(&value_key(&parent, &1u32)));
        assert!(env::storage_has_key(&vector_slot(&new, 0)));
        assert!(env::storage_has_key(&value_key(&new, &alice())));
        assert_eq!(c.boards.len(), 1);
        assert_eq!(c.boards.get(&1).unwrap().len(), 1);
        // Its legacy records are removed. Bob's note keeps the rest of the legacy board in place.
        assert!(!env::storage_has_key(&legacy_value_key(&legacy, &alice())));
        assert!(env::storage_has_key(&legacy_value_key(&legacy, &bob())));
        assert_eq!(c.boards_legacy.get(&1).unwrap().len(), 1);
        assert_eq!(c.legacy_boards_left(), 1);
        // `remove` swaps the last key into the freed slot, so slot 0 stays and slot 1 goes.
        assert!(env::storage_has_key(&vector_slot(&legacy, 0)));
        assert!(!env::storage_has_key(&vector_slot(&legacy, 1)));

        // Later reads are served from the new board and move nothing.
        assert_eq!(c.get_board_note(1, alice()), Some("a1".into()));
        let mut c = reload(c);
        assert_eq!(c.boards.get(&1).unwrap().len(), 1);
        assert_eq!(c.boards_legacy.get(&1).unwrap().len(), 1);

        // The last note moves, and no record of the legacy board is left.
        assert_eq!(c.get_board_note(1, bob()), Some("b1".into()));
        let mut c = reload(c);
        assert_legacy_board_has_no_records(&c);
        assert_eq!(c.boards.get(&1).unwrap().len(), 2);
        assert_eq!(c.get_board_note(1, alice()), Some("a1".into()));
        assert_eq!(c.get_board_note(1, bob()), Some("b1".into()));
    }

    /// A write replaces the writer's legacy note: its legacy records are removed and the new
    /// note is stored under the derived prefix. Once every note has been replaced, no record of
    /// the legacy board is left in storage and the legacy parent no longer lists it.
    #[test]
    fn legacy_board_record_is_removed_on_set() {
        let mut ctx = VMContextBuilder::new();
        let mut c = with_legacy_board_notes_from_alice_and_bob();
        let (legacy, new) = (legacy_board_prefix(1), new_board_prefix(1));

        // Set a note that lazily migrates to new storage
        as_caller(&mut ctx, alice());
        c.set_board_note(1, "a2".into());
        let mut c = reload(c);

        assert!(env::storage_has_key(&value_key(&new, &alice())));
        // Alice's legacy records are removed. Bob's note keeps the rest of the legacy board in
        // place.
        assert!(!env::storage_has_key(&legacy_value_key(&legacy, &alice())));
        assert!(env::storage_has_key(&legacy_value_key(&legacy, &bob())));
        assert_eq!(c.boards_legacy.get(&1).unwrap().len(), 1);
        assert_eq!(c.legacy_boards_left(), 1);
        // The legacy note is gone for good: it cannot come back through a later read.
        assert_eq!(c.get_board_note(1, alice()), Some("a2".into()));
        let mut c = reload(c);
        assert_eq!(c.boards.get(&1).unwrap().len(), 1);

        // The last note is replaced, and no record of the legacy board is left.
        as_caller(&mut ctx, bob());
        c.set_board_note(1, "b2".into());
        let mut c = reload(c);
        assert_legacy_board_has_no_records(&c);
        assert_eq!(c.boards.get(&1).unwrap().len(), 2);
        assert_eq!(c.get_board_note(1, alice()), Some("a2".into()));
        assert_eq!(c.get_board_note(1, bob()), Some("b2".into()));
    }

    /// `legacy_boards_left` counts boards, not notes, and reaches zero only when every legacy
    /// board has been emptied.
    #[test]
    fn legacy_boards_left_reports_progress() {
        let mut c = upgraded(&[], &[(1, alice(), "a1"), (2, alice(), "a2"), (2, bob(), "b2")]);
        assert_eq!(c.legacy_boards_left(), 2);

        assert_eq!(c.get_board_note(2, alice()), Some("a2".into()));
        let mut c = reload(c);
        assert_eq!(c.legacy_boards_left(), 2);

        assert_eq!(c.get_board_note(1, alice()), Some("a1".into()));
        let mut c = reload(c);
        assert_eq!(c.legacy_boards_left(), 1);

        assert_eq!(c.get_board_note(2, bob()), Some("b2".into()));
        let c = reload(c);
        assert_eq!(c.legacy_boards_left(), 0);
        assert_eq!(c.boards.len(), 2);
    }
}
