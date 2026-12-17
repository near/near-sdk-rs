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

    /// Generated wrappers call this only for a hand-written impl, and then drop the state: a
    /// collection that flushes to [`Self::state_key`] when dropped replaces what this wrote.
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

    #[doc(hidden)]
    const __NEAR_WRITE_STATE_AFTER_DROP: bool = false;

    /// Writes the state last, after its fields are dropped, if the impl is generated.
    #[doc(hidden)]
    #[inline]
    fn __near_state_write_and_drop(self)
    where
        Self: BorshSerialize + Sized,
    {
        if Self::__NEAR_WRITE_STATE_AFTER_DROP {
            let data = borsh::to_vec(&self)
                .unwrap_or_else(|_| env::panic_str("Cannot serialize the contract state."));
            drop(self);
            env::storage_write(Self::state_key(), &data);
        } else {
            self.state_write();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hand_written_state_write_is_kept() {
        #[derive(BorshSerialize)]
        struct Versioned(u8);

        impl ContractState for Versioned {
            fn state_write(&self) -> bool {
                env::storage_write(Self::state_key(), &[99, self.0])
            }
        }

        Versioned(7).__near_state_write_and_drop();
        assert_eq!(env::storage_read(b"STATE"), Some(vec![99, 7]));
    }
}
