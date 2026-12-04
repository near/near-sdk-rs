//! Full migration of nested collections from hand-built prefixes to `or_insert_nested`.
//!
//! The deployed code stored `boards` as a map of `IterableMap`s whose prefixes the contract
//! built by hand ([`OldState`]). This version keeps that map as `boards_legacy` and moves every
//! note into a new map whose parent derives each child's prefix. Unlike the lazy migration in
//! `examples/nested-migration-lazy`, nothing is left in the old shape at the end, and users
//! never see a half-moved board, because the contract is paused while the notes move.
//!
//! The upgrade has three steps. Only the contract account can call them:
//!
//! 1. [`Contract::migrate`] rewrites the root state record and leaves the contract paused. It
//!    moves no notes. Call it in the same transaction that deploys this code, so a failed
//!    migration reverts the deploy.
//! 2. [`Contract::migrate_board_batched`] moves up to the given number of notes and returns how
//!    many legacy boards are left. Call it until it returns zero. Between two calls a board can
//!    be split between the two shapes.
//! 3. [`Contract::unpause_contract`] reopens the contract. It refuses to run while a legacy
//!    board is left.
//!
//! With little data all three steps fit into the deploy transaction. With a lot of data, send
//! the batches as separate transactions and pick a limit that fits the gas of one call.
//!
//! This works because the legacy parent is an `IterableMap` and can list its boards. A
//! `LookupMap` parent cannot: its keys would have to be collected off-chain and passed in.
//!
//! The notes are moved through the map API. The one thing built by hand is the prefix of each
//! new board, to show [`nested_prefix_sha256`]; `or_insert_nested` derives the same prefix.
//! Writing storage keys directly is only needed when the old data cannot be read through the
//! API.
use near_sdk::{
    AccountId, BorshStorageKey, PanicOnDefault, borsh, env, near, require,
    store::{IterableMap, key::PrefixedSha256, nested::nested_prefix_sha256},
};

#[derive(BorshStorageKey)]
#[near(serializers = [borsh])]
#[borsh(use_discriminant = true)]
enum StorageKey {
    // Used by the deployed code. These values must never change.
    Boards = 0,
    // Added by this version. The new maps get prefixes of their own.
    BoardsV2 = 1,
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
    boards: IterableMap<u32, IterableMap<AccountId, String>>,
}

#[near(contract_state)]
#[derive(PanicOnDefault)]
pub struct Contract {
    // Old board shape. Only read and emptied by this version, never inserted into.
    boards_legacy: IterableMap<u32, IterableMap<AccountId, String>>,
    // New board shape. Every write goes here.
    boards: IterableMap<u32, IterableMap<AccountId, String, PrefixedSha256>, PrefixedSha256>,
    contract_paused: bool,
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
            boards_legacy: old.boards,
            boards: IterableMap::with_hasher(StorageKey::BoardsV2),
            contract_paused: true,
        }
    }

    /// For a fresh deployment. The legacy maps stay empty.
    #[init]
    pub fn new() -> Self {
        Self {
            boards_legacy: IterableMap::new(StorageKey::Boards),
            boards: IterableMap::with_hasher(StorageKey::BoardsV2),
            contract_paused: false,
        }
    }

    /// Moves up to `max_modified_records_amount` notes from the legacy boards to the new ones
    /// and returns how many legacy boards are left. A legacy board without notes counts as one
    /// record. Once this returns 0, `unpause_contract` can be called, and a later upgrade can
    /// drop `boards_legacy`.
    #[private]
    pub fn migrate_board_batched(&mut self, max_modified_records_amount: u32) -> u32 {
        require!(self.contract_paused, "Contract is not paused");
        let mut budget = max_modified_records_amount;

        while budget > 0 {
            let Some(board) = self.boards_legacy.keys().next_back().copied() else { break };
            let legacy = self.boards_legacy.get_mut(&board).unwrap();
            let new = self.boards.entry(board).or_insert_with_key(|board| {
                // Prefer using `or_insert_nested`: it derives this same prefix for you. Prefix
                // built here by hand is just to show `nested_prefix_sha256`. The `b"c"` is where an
                // `IterableMap` parent keeps its children. On the contruary, a `LookupMap` uses its
                // own prefix with nothing added.
                IterableMap::with_hasher(nested_prefix_sha256(
                    [borsh::to_vec(&StorageKey::BoardsV2).unwrap(), b"c".to_vec()].concat(),
                    board,
                ))
            });

            let mut moved = 0;
            while moved < budget {
                // Removal swaps the last key into the freed slot, so taking the last key is
                // cheapest.
                let Some(account) = legacy.keys().next_back().cloned() else { break };
                let note = legacy.remove(&account).unwrap();
                new.insert(account, note);
                moved += 1;
            }
            budget -= moved.max(1);

            if legacy.is_empty() {
                // Dropping the removed board flushes the deletion of its last notes.
                drop(self.boards_legacy.remove(&board));
            }
        }
        self.boards_legacy.len()
    }

    #[private]
    pub fn pause_contract(&mut self) {
        self.contract_paused = true;
    }

    #[private]
    pub fn unpause_contract(&mut self) {
        require!(self.boards_legacy.is_empty(), "Legacy boards are not migrated yet");
        self.contract_paused = false;
    }

    /// Helper method that panics if contract is paused
    fn require_unpaused(&self) {
        require!(!self.contract_paused, "Contract is paused");
    }

    /// Boards that still hold notes in the old shape. Zero means `boards_legacy` can be dropped
    /// by the next upgrade.
    pub fn legacy_boards_left(&self) -> u32 {
        self.boards_legacy.len()
    }

    pub fn set_board_note(&mut self, board: u32, note: String) {
        self.require_unpaused();
        let caller = env::predecessor_account_id();
        self.boards.entry(board).or_insert_nested().insert(caller, note);
    }

    pub fn get_board_note(&self, board: u32, account: AccountId) -> Option<String> {
        self.require_unpaused();
        self.boards.get(&board).and_then(|g| g.get(&account)).cloned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use near_sdk::borsh::{self, BorshSerialize};
    use near_sdk::store::nested::nested_prefix_sha256;
    use near_sdk::test_utils::VMContextBuilder;
    use near_sdk::testing_env;
    use std::panic::{AssertUnwindSafe, catch_unwind};

    // ----- helpers that recompute the expected layout independently of the SDK -----

    /// Keys-vector slot `index` of an `IterableMap` with `prefix`.
    fn vector_slot(prefix: &[u8], index: u32) -> Vec<u8> {
        [prefix, b"v", &index.to_le_bytes()].concat()
    }

    /// Value record of an `IterableMap` with the `PrefixedSha256` hasher.
    fn value_key<K: BorshSerialize>(prefix: &[u8], key: &K) -> Vec<u8> {
        [prefix, b"m", &env::sha256_array(borsh::to_vec(key).unwrap())].concat()
    }

    /// Value record of a legacy `IterableMap` with the default `Sha256` hasher: a bare hash.
    fn legacy_value_key<K: BorshSerialize>(prefix: &[u8], key: &K) -> Vec<u8> {
        env::sha256_array([prefix, b"m", &borsh::to_vec(key).unwrap()].concat()).to_vec()
    }

    /// Hand-built prefix of a legacy board.
    fn legacy_board_prefix(board: u32) -> Vec<u8> {
        [b"b".as_slice(), &board.to_le_bytes()].concat()
    }

    /// Derived prefix of a new board. The parent is an `IterableMap`, which derives its
    /// children's prefixes from `prefix ++ "c"`.
    fn new_board_prefix(board: u32) -> Vec<u8> {
        let children = [borsh::to_vec(&StorageKey::BoardsV2).unwrap(), b"c".to_vec()].concat();
        nested_prefix_sha256(children, &board)
    }

    // ----- helpers that play the role of the runtime -----

    /// A board the deployed code stored: its id and its notes as `(author, text)`.
    type Board = (u32, Vec<(AccountId, &'static str)>);

    /// Two boards with five notes between them.
    fn deployed_boards() -> Vec<Board> {
        vec![
            (1, vec![(alice(), "a1"), (bob(), "b1")]),
            (2, vec![(alice(), "a2"), (bob(), "b2"), (carol(), "c2")]),
        ]
    }

    /// Writes what the deployed code left behind: the old `STATE` record and the boards, each
    /// under its hand-built prefix.
    fn write_deployed_state(boards: &[Board]) {
        let mut old = OldState { boards: IterableMap::new(StorageKey::Boards) };
        for (board, notes) in boards {
            let stored = old
                .boards
                .entry(*board)
                .or_insert_with(|| IterableMap::new(legacy_board_prefix(*board)));
            for (who, text) in notes {
                stored.insert(who.clone(), text.to_string());
            }
        }
        env::state_write(&old);
        // `old` is dropped here, which flushes the records.
    }

    /// The deployed state after the state migration: `migrate` has run and its result is
    /// stored. No board has moved yet.
    fn upgraded(boards: &[Board]) -> Contract {
        write_deployed_state(boards);
        reload(Contract::migrate())
    }

    /// What the runtime does between two calls: store the state, drop the contract (which
    /// flushes its collections), and load the state again.
    fn reload(c: Contract) -> Contract {
        env::state_write(&c);
        drop(c);
        env::state_read().unwrap()
    }

    fn pause(c: &mut Contract) {
        if !c.contract_paused {
            c.pause_contract();
        }
    }

    fn unpause(c: &mut Contract) {
        if c.contract_paused {
            c.unpause_contract();
        }
    }

    /// Pauses the contract and calls `migrate_board_batched(batch)`, every call in a transaction
    /// of its own, until no legacy board is left.
    fn migrate_all_boards(mut c: Contract, batch: u32) -> Contract {
        pause(&mut c);
        for _ in 0..100 {
            if c.boards_legacy.is_empty() {
                return c;
            }
            c.migrate_board_batched(batch);
            c = reload(c);
        }
        panic!("the migration did not finish in 100 calls");
    }

    /// Runs `call` and returns the message it panicked with.
    fn panic_message(call: impl FnOnce()) -> String {
        let payload = catch_unwind(AssertUnwindSafe(call)).expect_err("the call did not panic");
        match payload.downcast::<String>() {
            Ok(message) => *message,
            Err(payload) => payload.downcast::<&str>().map(|m| m.to_string()).unwrap_or_default(),
        }
    }

    /// Every key in storage that does not belong to the new shape: neither the `STATE` record
    /// nor a record under the `BoardsV2` prefix.
    fn keys_outside_the_new_shape() -> Vec<Vec<u8>> {
        let new_prefix = borsh::to_vec(&StorageKey::BoardsV2).unwrap();
        // The mock only hands its storage out as a whole, so take it and build the mock again
        // around it. This resets the call context.
        let storage = near_sdk::mock::with_mocked_blockchain(|b| b.take_storage());
        let keys = storage
            .keys()
            .filter(|key| key.as_slice() != b"STATE" && !key.starts_with(&new_prefix))
            .cloned()
            .collect();
        env::set_blockchain_interface(near_sdk::MockedBlockchain::new(
            VMContextBuilder::new().build(),
            near_sdk::test_vm_config(),
            near_sdk::RuntimeFeesConfig::test(),
            Default::default(),
            storage,
            Default::default(),
            None,
        ));
        keys
    }

    fn alice() -> AccountId {
        "alice.near".parse().unwrap()
    }
    fn bob() -> AccountId {
        "bob.near".parse().unwrap()
    }
    fn carol() -> AccountId {
        "carol.near".parse().unwrap()
    }
    fn as_caller(ctx: &mut VMContextBuilder, who: AccountId) {
        testing_env!(ctx.predecessor_account_id(who).build());
    }

    // ----- helpers that check the shape of the stored boards -----

    /// Checks that every note of `boards` is stored exactly once, in the legacy shape or in the
    /// new one, and that each board's records in storage are exactly the ones its two maps
    /// account for. Returns how many notes are in the new shape.
    ///
    /// The maps are read through the contract's fields, so this also works while the contract
    /// is paused.
    fn assert_every_note_is_stored_once(c: &Contract, boards: &[Board]) -> u32 {
        let mut in_new_shape = 0;
        for (board, notes) in boards {
            let (legacy_prefix, new_prefix) =
                (legacy_board_prefix(*board), new_board_prefix(*board));
            let (legacy, new) = (c.boards_legacy.get(board), c.boards.get(board));

            for (who, text) in notes {
                let legacy_note = legacy.and_then(|b| b.get(who));
                let new_note = new.and_then(|b| b.get(who));
                match (legacy_note, new_note) {
                    (Some(note), None) => assert_eq!(note, text),
                    (None, Some(note)) => {
                        assert_eq!(note, text);
                        in_new_shape += 1;
                    }
                    found => panic!("note of {who} on board {board} is stored as {found:?}"),
                }
                // The value record is under the key of the shape that holds the note, and only
                // there.
                assert_eq!(
                    env::storage_has_key(&legacy_value_key(&legacy_prefix, who)),
                    legacy_note.is_some(),
                    "legacy value record of {who} on board {board}"
                );
                assert_eq!(
                    env::storage_has_key(&value_key(&new_prefix, who)),
                    new_note.is_some(),
                    "new value record of {who} on board {board}"
                );
            }

            // The two halves of the board add up, and each keys vector holds exactly as many
            // slots as its half has notes.
            let legacy_len = legacy.map_or(0, |b| b.len());
            let new_len = new.map_or(0, |b| b.len());
            assert_eq!(legacy_len + new_len, notes.len() as u32, "notes of board {board}");
            for index in 0..=notes.len() as u32 {
                assert_eq!(
                    env::storage_has_key(&vector_slot(&legacy_prefix, index)),
                    index < legacy_len,
                    "legacy keys slot {index} of board {board}"
                );
                assert_eq!(
                    env::storage_has_key(&vector_slot(&new_prefix, index)),
                    index < new_len,
                    "new keys slot {index} of board {board}"
                );
            }
            // Iteration goes through the keys vector, so it proves that every slot holds the
            // author of a note that the same half stores.
            if let Some(new) = new {
                assert_eq!(new.iter().count() as u32, new_len);
                assert!(
                    new.iter().all(|(who, text)| notes.contains(&(who.clone(), text.as_str())))
                );
            }
            if let Some(legacy) = legacy {
                assert_eq!(legacy.iter().count() as u32, legacy_len);
                assert!(
                    legacy.iter().all(|(who, text)| notes.contains(&(who.clone(), text.as_str())))
                );
            }
        }
        in_new_shape
    }

    // ----- the migration -----

    /// Before the batches run, every record is in the legacy shape. After they have all run, the
    /// legacy map is empty, storage holds nothing but `STATE` and the new shape, and every note
    /// is where `or_insert_nested` would have put it.
    #[test]
    fn contract_has_no_legacy_records_after_full_migration() {
        let boards = deployed_boards();
        let legacy_parent = borsh::to_vec(&StorageKey::Boards).unwrap();
        let new_parent = borsh::to_vec(&StorageKey::BoardsV2).unwrap();

        // The state is migrated, the boards are not: everything is still in the legacy shape.
        let c = upgraded(&boards);
        assert_eq!(c.boards_legacy.len(), 2);
        assert!(c.boards.is_empty());
        assert_eq!(assert_every_note_is_stored_once(&c, &boards), 0);
        // The legacy parent lists both boards and holds a record for each.
        assert!(env::storage_has_key(&vector_slot(&legacy_parent, 0)));
        assert!(env::storage_has_key(&vector_slot(&legacy_parent, 1)));
        assert!(env::storage_has_key(&legacy_value_key(&legacy_parent, &1u32)));
        assert!(env::storage_has_key(&legacy_value_key(&legacy_parent, &2u32)));
        // The new parent has no record yet.
        assert!(!env::storage_has_key(&vector_slot(&new_parent, 0)));
        assert!(!env::storage_has_key(&value_key(&new_parent, &1u32)));
        assert!(!env::storage_has_key(&value_key(&new_parent, &2u32)));
        // Five notes of two records each, two boards of two records each.
        assert_eq!(keys_outside_the_new_shape().len(), 5 * 2 + 2 * 2);

        let c = migrate_all_boards(c, 2);

        // The legacy map is still a field of the state, but it holds nothing.
        assert_eq!(c.boards_legacy.len(), 0);
        assert!(c.boards_legacy.get(&1).is_none() && c.boards_legacy.get(&2).is_none());
        assert!(!env::storage_has_key(&vector_slot(&legacy_parent, 0)));
        assert!(!env::storage_has_key(&vector_slot(&legacy_parent, 1)));
        assert!(!env::storage_has_key(&legacy_value_key(&legacy_parent, &1u32)));
        assert!(!env::storage_has_key(&legacy_value_key(&legacy_parent, &2u32)));
        // Every note is in the new shape.
        assert_eq!(c.boards.len(), 2);
        assert_eq!(assert_every_note_is_stored_once(&c, &boards), 5);
        // The new parent lists both boards and holds a record for each.
        assert!(env::storage_has_key(&vector_slot(&new_parent, 0)));
        assert!(env::storage_has_key(&vector_slot(&new_parent, 1)));
        assert!(!env::storage_has_key(&vector_slot(&new_parent, 2)));
        assert!(env::storage_has_key(&value_key(&new_parent, &1u32)));
        assert!(env::storage_has_key(&value_key(&new_parent, &2u32)));
        // Nothing else is left in storage: no legacy record survived under any key.
        assert_eq!(keys_outside_the_new_shape(), Vec::<Vec<u8>>::new());
    }

    /// One record is one note. A call moves at most as many notes as it was given, also when
    /// that splits a board, and the contract's storage is consistent between two calls.
    #[test]
    fn contract_migrate_board_moves_only_specified_records() {
        let boards = deployed_boards();
        let mut c = upgraded(&boards);
        pause(&mut c);

        // One note moves. Its board has more notes, so the board is now listed by both maps.
        c.migrate_board_batched(1);
        let mut c = reload(c);
        assert_eq!(assert_every_note_is_stored_once(&c, &boards), 1);
        assert_eq!(c.boards.len(), 1);
        assert_eq!(c.boards_legacy.len(), 2);
        let split = c.boards.keys().next().copied().unwrap();
        assert_eq!(c.boards.get(&split).unwrap().len(), 1);
        assert!(c.boards_legacy.get(&split).is_some_and(|b| !b.is_empty()));

        // Two more notes move, three in total.
        c.migrate_board_batched(2);
        let mut c = reload(c);
        assert_eq!(assert_every_note_is_stored_once(&c, &boards), 3);
        assert!(!c.boards_legacy.is_empty());

        // A limit above what is left moves the rest and stops.
        c.migrate_board_batched(10);
        let c = reload(c);
        assert_eq!(assert_every_note_is_stored_once(&c, &boards), 5);
        assert!(c.boards_legacy.is_empty());
        assert_eq!(c.boards.len(), 2);
        assert_eq!(c.boards.get(&1).unwrap().len(), 2);
        assert_eq!(c.boards.get(&2).unwrap().len(), 3);
        assert_eq!(keys_outside_the_new_shape(), Vec::<Vec<u8>>::new());
    }

    /// The batches may only run while the contract is paused: users must not see a board that
    /// is split between the two shapes.
    #[test]
    fn contract_migrate_board_requires_paused_contract() {
        let boards = deployed_boards();
        let mut c = upgraded(&boards);
        // Set directly: whether `unpause_contract` agrees to run before the migration is done is
        // not what this test is about.
        c.contract_paused = false;

        let message = panic_message(|| {
            c.migrate_board_batched(10);
        });
        assert!(message.to_lowercase().contains("paused"), "{message}");

        let c = reload(c);
        assert_eq!(c.boards_legacy.len(), 2);
        assert_eq!(assert_every_note_is_stored_once(&c, &boards), 0);
    }

    /// A legacy board without notes is still a board: it must exist after the migration, and it
    /// must not stop the migration from finishing.
    #[test]
    fn contract_migrates_board_without_notes() {
        let boards = vec![(1, vec![(alice(), "a1")]), (2, vec![]), (3, vec![(bob(), "b3")])];

        let c = migrate_all_boards(upgraded(&boards), 1);

        assert_eq!(c.boards.len(), 3);
        assert!(c.boards.get(&2).is_some_and(|b| b.is_empty()));
        assert_eq!(assert_every_note_is_stored_once(&c, &boards), 2);
        assert_eq!(keys_outside_the_new_shape(), Vec::<Vec<u8>>::new());
    }

    /// The migrated boards are ordinary nested collections: they accept new notes, they sit
    /// where `or_insert_nested` puts a new board, and their notes can be removed one by one.
    /// Removal relies on the index stored next to every value, so it fails if the migration
    /// copied a value without fixing that index.
    #[test]
    fn contract_migrated_boards_work_as_nested_collections() {
        let mut ctx = VMContextBuilder::new();
        let boards = deployed_boards();
        // Batches of two split the boards on the way.
        let mut c = migrate_all_boards(upgraded(&boards), 2);
        unpause(&mut c);

        // A new note on a migrated board takes the next free slot.
        as_caller(&mut ctx, carol());
        c.set_board_note(1, "c1".into());
        // A new board is created by `or_insert_nested`, next to the migrated ones.
        c.set_board_note(7, "c7".into());
        let mut c = reload(c);
        assert_eq!(c.boards.len(), 3);
        assert_eq!(c.boards.get(&1).unwrap().len(), 3);
        assert!(env::storage_has_key(&vector_slot(&new_board_prefix(1), 2)));
        assert!(env::storage_has_key(&value_key(&new_board_prefix(1), &carol())));
        assert!(env::storage_has_key(&vector_slot(&new_board_prefix(7), 0)));
        assert!(env::storage_has_key(&value_key(&new_board_prefix(7), &carol())));
        assert_eq!(c.get_board_note(1, carol()), Some("c1".into()));
        assert_eq!(c.get_board_note(2, carol()), Some("c2".into()));
        assert_eq!(c.get_board_note(7, carol()), Some("c7".into()));

        // Remove the migrated notes one by one, in a transaction each.
        for (board, notes) in &boards {
            for (removed, (who, text)) in notes.iter().enumerate() {
                let stored = c.boards.get_mut(board).unwrap();
                assert_eq!(stored.remove(who), Some(text.to_string()));
                c = reload(c);

                // The notes that were not removed yet are all still there.
                let stored = c.boards.get(board).unwrap();
                for (who, text) in &notes[removed + 1..] {
                    assert_eq!(stored.get(who), Some(&text.to_string()));
                }
                assert!(!env::storage_has_key(&value_key(&new_board_prefix(*board), who)));
            }
        }
        // Board 1 keeps carol's new note in its only slot, board 2 has nothing left.
        let board_1 = c.boards.get(&1).unwrap();
        assert_eq!(board_1.iter().collect::<Vec<_>>(), [(&carol(), &"c1".to_string())]);
        assert!(env::storage_has_key(&vector_slot(&new_board_prefix(1), 0)));
        assert!(!env::storage_has_key(&vector_slot(&new_board_prefix(1), 1)));
        assert!(c.boards.get(&2).unwrap().is_empty());
        assert!(!env::storage_has_key(&vector_slot(&new_board_prefix(2), 0)));
    }

    // ----- pausing -----

    /// `pause_contract` blocks reads and writes, `unpause_contract` lets them through again, and
    /// a refused write changes nothing.
    #[test]
    fn contract_cant_get_or_set_when_paused() {
        let mut ctx = VMContextBuilder::new();
        let mut c = migrate_all_boards(upgraded(&deployed_boards()), 10);
        unpause(&mut c);
        as_caller(&mut ctx, alice());

        // Not paused: reads and writes work.
        assert!(!c.contract_paused);
        assert_eq!(c.get_board_note(1, alice()), Some("a1".into()));
        c.set_board_note(1, "a1 edited".into());
        let mut c = reload(c);
        assert_eq!(c.get_board_note(1, alice()), Some("a1 edited".into()));

        // Paused: both are refused.
        c.pause_contract();
        let mut c = reload(c);
        assert!(c.contract_paused);
        let message = panic_message(|| {
            c.get_board_note(1, alice());
        });
        assert!(message.to_lowercase().contains("paused"), "{message}");
        let message = panic_message(|| c.set_board_note(1, "written while paused".into()));
        assert!(message.to_lowercase().contains("paused"), "{message}");
        let message = panic_message(|| c.set_board_note(9, "written while paused".into()));
        assert!(message.to_lowercase().contains("paused"), "{message}");
        // The refused writes left no trace.
        let mut c = reload(c);
        assert_eq!(c.boards.get(&1).unwrap().get(&alice()), Some(&"a1 edited".to_string()));
        assert!(c.boards.get(&9).is_none());
        assert_eq!(c.boards.len(), 2);

        // Unpaused: reads and writes work again.
        c.unpause_contract();
        let mut c = reload(c);
        assert!(!c.contract_paused);
        assert_eq!(c.get_board_note(1, alice()), Some("a1 edited".into()));
        c.set_board_note(1, "a1 edited again".into());
        let c = reload(c);
        assert_eq!(c.get_board_note(1, alice()), Some("a1 edited again".into()));
    }
}
