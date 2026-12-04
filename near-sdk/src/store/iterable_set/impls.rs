use super::IterableSet;
use crate::store::{
    clearable::ClearableStore,
    key::{NestableToKey, ToKey},
    nested::NestedSdkStore,
};
use borsh::{BorshDeserialize, BorshSerialize};

impl<T, H> Extend<T> for IterableSet<T, H>
where
    T: BorshSerialize + Ord + BorshDeserialize + Clone,
    H: ToKey,
{
    fn extend<I>(&mut self, iter: I)
    where
        I: IntoIterator<Item = T>,
    {
        for value in iter {
            self.insert(value);
        }
    }
}

impl<T, H> NestedSdkStore for IterableSet<T, H>
where
    T: BorshSerialize + Ord,
    H: NestableToKey,
{
    fn new_nested(prefix: Vec<u8>) -> Self {
        Self::with_hasher(prefix)
    }
}

impl<T, H> ClearableStore for IterableSet<T, H>
where
    T: BorshSerialize + BorshDeserialize + Clone + Ord,
    H: ToKey,
{
    /// Deletes every record of the set. Same as [`IterableSet::clear`].
    fn clear(&mut self) {
        self.clear()
    }
}
