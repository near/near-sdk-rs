use borsh::{BorshDeserialize, BorshSerialize};

use crate::env;

pub trait ContractState {
    #[inline]
    fn state_key() -> &'static [u8] {
        b"STATE"
    }

    #[inline]
    fn state_exists() -> bool {
        env::storage_has_key(Self::state_key())
    }

    #[inline]
    #[track_caller]
    fn state_read() -> Option<Self>
    where
        Self: BorshDeserialize,
    {
        env::storage_read(Self::state_key()).map(|data| {
            borsh::from_slice(&data)
                .unwrap_or_else(|_| env::panic_str("Cannot deserialize the contract state."))
        })
    }

    #[inline]
    #[track_caller]
    fn state_write(&self) -> bool
    where
        Self: BorshSerialize,
    {
        env::storage_write(
            Self::state_key(),
            &borsh::to_vec(self)
                .unwrap_or_else(|_| env::panic_str("Cannot serialize the contract state.")),
        )
    }

    /// Drops the state, then writes it under [`Self::state_key`].
    ///
    /// Dropping the state flushes the writes its [`store`](crate::store) collections have
    /// pending. Writing the state after that makes it the last write, so that no collection
    /// whose storage key equals the state key can replace it.
    #[inline]
    #[track_caller]
    fn state_write_and_drop(self) -> bool
    where
        Self: BorshSerialize + Sized,
    {
        let data = borsh::to_vec(&self)
            .unwrap_or_else(|_| env::panic_str("Cannot serialize the contract state."));
        drop(self);
        env::storage_write(Self::state_key(), &data)
    }
}

#[cfg(test)]
mod tests {
    use borsh::BorshSerialize;

    use super::ContractState;
    use crate::env;
    use crate::store::{Lazy, LookupMap};

    /// Stands in for any state field whose teardown writes to storage.
    #[derive(BorshSerialize)]
    struct WritesOnDrop(Vec<u8>);

    impl Drop for WritesOnDrop {
        fn drop(&mut self) {
            env::storage_write(&self.0, b"overwritten");
        }
    }

    #[derive(BorshSerialize)]
    struct State<const CUSTOM_KEY: bool> {
        map: LookupMap<u32, u64>,
        lazy: Lazy<u64>,
        writes_on_drop: WritesOnDrop,
    }

    impl ContractState for State<false> {}

    impl ContractState for State<true> {
        fn state_key() -> &'static [u8] {
            b"ROOT!"
        }
    }

    fn check<const CUSTOM_KEY: bool>()
    where
        State<CUSTOM_KEY>: ContractState,
    {
        let key = State::<CUSTOM_KEY>::state_key();
        let mut state = State::<CUSTOM_KEY> {
            map: LookupMap::new(&key[..1]),
            lazy: Lazy::new(key, 1),
            writes_on_drop: WritesOnDrop(key.to_vec()),
        };
        // e.g. prefix `S` and the key `TATE` make the storage key `STATE`.
        state.map.insert(u32::from_le_bytes(key[1..].try_into().unwrap()), 2);

        let data = borsh::to_vec(&state).unwrap();
        state.state_write_and_drop();
        assert_eq!(env::storage_read(key), Some(data));
    }

    /// The record at the state key is the state, whatever the state's fields write to that
    /// key when the state is dropped.
    #[test]
    fn root_state_is_the_last_write() {
        check::<false>();
        check::<true>();
    }
}
