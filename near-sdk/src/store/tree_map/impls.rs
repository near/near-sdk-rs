use std::borrow::Borrow;

use borsh::{BorshDeserialize, BorshSerialize};

use crate::env;
use crate::store::clearable::ClearableStore;
use crate::store::key::NestableToKey;
use crate::store::nested::NestedSdkStore;
use crate::store::{ERR_NOT_EXIST, TreeMap, key::ToKey};

impl<K, V, H> Extend<(K, V)> for TreeMap<K, V, H>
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

impl<K, V, H, Q: ?Sized> core::ops::Index<&Q> for TreeMap<K, V, H>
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

impl<K, V, H> NestedSdkStore for TreeMap<K, V, H>
where
    K: BorshSerialize + Ord,
    V: BorshSerialize,
    H: NestableToKey,
{
    fn new_nested(prefix: Vec<u8>) -> Self {
        Self::with_hasher(prefix)
    }
}

impl<K, V, H> ClearableStore for TreeMap<K, V, H>
where
    K: BorshSerialize + BorshDeserialize + Clone + Ord,
    V: BorshSerialize + BorshDeserialize,
    H: ToKey,
{
    /// Deletes every value record and tree node of the map. Same as [`TreeMap::clear`].
    fn clear(&mut self) {
        self.clear();
    }
}
