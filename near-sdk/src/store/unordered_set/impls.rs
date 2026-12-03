use super::UnorderedSet;
use crate::store::{
    clearable::ClearableStore,
    key::{NestableToKey, ToKey},
    nested::NestedSdkStore,
};
use borsh::{BorshDeserialize, BorshSerialize};

impl<T, H> Extend<T> for UnorderedSet<T, H>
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

impl<T, H> NestedSdkStore for UnorderedSet<T, H>
where
    T: BorshSerialize + Ord,
    H: NestableToKey,
{
    fn new_nested(prefix: Vec<u8>) -> Self {
        Self::with_hasher(prefix)
    }
}

impl<T, H> ClearableStore for UnorderedSet<T, H>
where
    T: BorshSerialize + BorshDeserialize + Ord + Clone,
    H: ToKey,
{
    /// Deletes every record of the set. Same as [`UnorderedSet::clear`].
    fn clear(&mut self) {
        self.clear();
    }
}
