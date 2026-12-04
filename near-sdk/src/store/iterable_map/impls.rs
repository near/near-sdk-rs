use std::borrow::Borrow;

use borsh::{BorshDeserialize, BorshSerialize};

use super::{ERR_NOT_EXIST, IterableMap, ToKey};
use crate::{
    env,
    store::{clearable::ClearableStore, key::NestableToKey, nested::NestedSdkStore},
};

impl<K, V, H> Extend<(K, V)> for IterableMap<K, V, H>
where
    K: BorshSerialize + Ord + BorshDeserialize + Clone,
    V: BorshSerialize + BorshDeserialize,
    H: ToKey,
{
    fn extend<I>(&mut self, iter: I)
    where
        I: IntoIterator<Item = (K, V)>,
    {
        for (key, value) in iter {
            self.insert(key, value);
        }
    }
}

impl<K, V, H, Q: ?Sized> core::ops::Index<&Q> for IterableMap<K, V, H>
where
    K: BorshSerialize + Ord + Clone + Borrow<Q>,
    V: BorshSerialize + BorshDeserialize,
    H: ToKey,
    Q: BorshSerialize + ToOwned<Owned = K>,
{
    type Output = V;

    /// Returns reference to value corresponding to key.
    ///
    /// # Panics
    ///
    /// Panics if the key does not exist in the map
    fn index(&self, index: &Q) -> &Self::Output {
        self.get(index).unwrap_or_else(|| env::panic_str(ERR_NOT_EXIST))
    }
}

impl<K, V, H> NestedSdkStore for IterableMap<K, V, H>
where
    K: BorshSerialize + Ord,
    V: BorshSerialize,
    H: NestableToKey,
{
    fn new_nested(prefix: Vec<u8>) -> Self {
        Self::with_hasher(prefix)
    }
}

impl<K, V, H> ClearableStore for IterableMap<K, V, H>
where
    K: BorshSerialize + BorshDeserialize + Ord + Clone,
    V: BorshSerialize + BorshDeserialize,
    H: ToKey,
{
    /// Deletes every key and value record of the map. Same as [`IterableMap::clear`].
    fn clear(&mut self) {
        self.clear()
    }
}
