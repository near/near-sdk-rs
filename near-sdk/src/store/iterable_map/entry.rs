use crate::env;
use crate::store::nested::{NestedSdkStore, NestedSdkStoreWithParam};
use borsh::{BorshDeserialize, BorshSerialize};

use super::ValueAndIndex;
use crate::store::key::{NestableToKey, ToKey};
use crate::store::{ERR_INCONSISTENT_STATE, IterableMap, LookupMap, Vector};

/// A view into a single entry in the map, which can be vacant or occupied.
pub enum Entry<'a, K: 'a, V: 'a, H: 'a>
where
    K: BorshSerialize + Ord + Clone,
    V: BorshSerialize + BorshDeserialize,
    H: ToKey,
{
    Occupied(OccupiedEntry<'a, K, V, H>),
    Vacant(VacantEntry<'a, K, V, H>),
}

impl<'a, K, V, H> Entry<'a, K, V, H>
where
    K: BorshSerialize + Ord + Clone,
    V: BorshSerialize + BorshDeserialize,
    H: ToKey,
{
    pub(super) fn new(
        key: K,
        keys: &'a mut Vector<K>,
        values: &'a mut LookupMap<K, ValueAndIndex<V>, H>,
    ) -> Self {
        if values.contains_key(&key) {
            return Self::Occupied(OccupiedEntry { key, keys, values });
        }
        Self::Vacant(VacantEntry { key, keys, values })
    }
}

impl<'a, K, V, H> Entry<'a, K, V, H>
where
    K: BorshSerialize + Ord + Clone,
    V: BorshSerialize + BorshDeserialize,
    H: ToKey,
{
    /// Returns a reference to this entry's key.
    ///
    /// # Examples
    ///
    /// ```
    /// use near_sdk::store::IterableMap;
    ///
    /// let mut map: IterableMap<String, u32> = IterableMap::new(b"m");
    /// assert_eq!(map.entry("poneyland".to_string()).key(), "poneyland");
    /// ```
    pub fn key(&self) -> &K {
        match self {
            Entry::Occupied(entry) => entry.key(),
            Entry::Vacant(entry) => entry.key(),
        }
    }
}

impl<'a, K, V, H> Entry<'a, K, V, H>
where
    K: BorshSerialize + BorshDeserialize + Ord + Clone,
    V: BorshSerialize + BorshDeserialize,
    H: ToKey,
{
    /// Ensures a value is in the entry by inserting the default if empty, and returns
    /// a mutable reference to the value in the entry.
    ///
    /// # Examples
    ///
    /// ```
    /// use near_sdk::store::IterableMap;
    ///
    /// let mut map: IterableMap<String, u32> = IterableMap::new(b"m");
    ///
    /// map.entry("poneyland".to_string()).or_insert(3);
    /// assert_eq!(map["poneyland"], 3);
    ///
    /// *map.entry("poneyland".to_string()).or_insert(10) *= 2;
    /// assert_eq!(map["poneyland"], 6);
    /// ```
    pub fn or_insert(self, default: V) -> &'a mut V {
        self.or_insert_with(|| default)
    }

    /// Ensures a value is in the entry by inserting the result of the default function if empty,
    /// and returns a mutable reference to the value in the entry.
    ///
    /// # Examples
    ///
    /// ```
    /// use near_sdk::store::IterableMap;
    ///
    /// let mut map: IterableMap<String, String> = IterableMap::new(b"m");
    /// let s = "hoho".to_string();
    ///
    /// map.entry("poneyland".to_string()).or_insert_with(|| s);
    ///
    /// assert_eq!(map["poneyland"], "hoho".to_string());
    /// ```
    pub fn or_insert_with<F: FnOnce() -> V>(self, default: F) -> &'a mut V {
        self.or_insert_with_key(|_| default())
    }

    /// Ensures a value is in the entry by inserting, if empty, the result of the default function.
    /// This method allows for generating key-derived values for insertion by providing the default
    /// function a reference to the key that was moved during the `.entry(key)` method call.
    ///
    /// The reference to the moved key is provided so that cloning or copying the key is
    /// unnecessary, unlike with `.or_insert_with(|| ... )`.
    ///
    /// # Examples
    ///
    /// ```
    /// use near_sdk::store::IterableMap;
    ///
    /// let mut map: IterableMap<String, u32> = IterableMap::new(b"m");
    ///
    /// map.entry("poneyland".to_string()).or_insert_with_key(|key| key.chars().count() as u32);
    ///
    /// assert_eq!(map["poneyland"], 9);
    /// ```
    pub fn or_insert_with_key<F: FnOnce(&K) -> V>(self, default: F) -> &'a mut V
    where
        K: BorshDeserialize,
    {
        match self {
            Self::Occupied(entry) => entry.into_mut(),
            Self::Vacant(entry) => {
                let value = default(entry.key());
                entry.insert(value)
            }
        }
    }

    /// Ensures a value is in the entry by creating a nested collection with a derived prefix if
    /// empty, and returns a mutable reference to the value in the entry.
    ///
    /// The child's prefix is based on the [`NestableToKey::nested_prefix`] implementation:
    /// `base_prefix + b"c" + b"n" + nestable_to_key_hasher(borsh(key))`.
    /// The `b"c"` namespace sits next to the keys vector (`b"v"`) and the values map (`b"m"`),
    /// so children can never meet the map's own records whatever hasher the map uses. See
    /// [`store::nested`](crate::store::nested) for the layout, the cost, and how to remove a
    /// nested value safely.
    ///
    /// # Examples
    ///
    /// ```
    /// use near_sdk::store::{IterableMap, Vector, key::PrefixedSha256};
    ///
    /// let mut map: IterableMap<u32, Vector<String>, PrefixedSha256> = IterableMap::with_hasher(b"m");
    /// map.entry(1).or_insert_nested().push("a".to_string());
    /// map.entry(1).or_insert_nested().push("b".to_string());
    /// assert_eq!(map[&1].len(), 2);
    /// assert_eq!(map.len(), 1);
    /// ```
    pub fn or_insert_nested(self) -> &'a mut V
    where
        V: NestedSdkStore,
        H: NestableToKey,
    {
        match self {
            Entry::Occupied(e) => e.into_mut(),
            Entry::Vacant(e) => {
                // child prefix: `base + b"c" + b"n" + nestable_to_key_hasher(borsh(key))`
                let prefix = H::nested_prefix(e.children_prefix(), e.key());
                e.insert(V::new_nested(prefix))
            }
        }
    }

    /// Ensures a value is in the entry by creating a nested value from a derived prefix and
    /// `param` if empty, and returns a mutable reference to the value in the entry.
    ///
    /// Use this instead of [`or_insert_nested`](Self::or_insert_nested) when the value cannot be
    /// built from a prefix alone, for example a struct with an owner field. The prefix is derived
    /// exactly as in `or_insert_nested`.
    ///
    /// `param` is used only when the entry is vacant. If the key already holds a value, that
    /// value is returned unchanged and `param` is ignored, so do not assume the returned value
    /// was built from the `param` you passed.
    ///
    /// `param` only initializes plain fields. It never takes part in a storage key; see the
    /// contract on [`NestedSdkStoreWithParam`].
    ///
    /// # Examples
    ///
    /// ```
    /// use near_sdk::store::key::PrefixedSha256;
    /// use near_sdk::store::{IterableSet, IterableMap};
    /// use near_sdk::store::nested::NestedSdkStoreWithParam;
    /// use near_sdk::borsh::{BorshSerialize, BorshDeserialize};
    ///
    /// #[derive(BorshDeserialize, BorshSerialize)]
    /// struct Account {
    ///     owner: String,
    ///     keys: IterableSet<u32, PrefixedSha256>,
    /// }
    ///
    /// impl NestedSdkStoreWithParam for Account {
    ///     type Param = str;
    ///
    ///     fn new_nested_with_param(prefix: Vec<u8>, param: &str) -> Self {
    ///         Self {
    ///             owner: param.to_string(),
    ///             keys: IterableSet::with_hasher([prefix.as_slice(), &[0]].concat()),
    ///         }
    ///     }
    ///
    /// }
    ///
    /// let mut map: IterableMap<u32, Account, PrefixedSha256> = IterableMap::with_hasher(b"m");
    /// map.entry(1).or_insert_nested_with_param("alice").keys.insert(7);
    /// // The entry exists now, so the parameter is ignored.
    /// map.entry(1).or_insert_nested_with_param("bob").keys.insert(8);
    /// assert_eq!(map.len(), 1);
    /// assert_eq!(map[&1].owner, "alice");
    /// assert_eq!(map[&1].keys.len(), 2);
    /// ```
    pub fn or_insert_nested_with_param(self, param: &V::Param) -> &'a mut V
    where
        V: NestedSdkStoreWithParam,
        H: NestableToKey,
    {
        match self {
            Entry::Occupied(e) => e.into_mut(),
            Entry::Vacant(e) => {
                // child prefix: `base + b"c" + b"n" + nestable_to_key_hasher(borsh(key))`
                let prefix = H::nested_prefix(e.children_prefix(), e.key());
                e.insert(V::new_nested_with_param(prefix, param))
            }
        }
    }

    /// Ensures a value is in the entry by inserting the default value if empty,
    /// and returns a mutable reference to the value in the entry.
    ///
    /// # Examples
    ///
    /// ```
    /// # fn main() {
    /// use near_sdk::store::IterableMap;
    ///
    /// let mut map: IterableMap<String, Option<u32>> = IterableMap::new(b"m");
    /// map.entry("poneyland".to_string()).or_default();
    ///
    /// assert_eq!(map["poneyland"], None);
    /// # }
    /// ```
    pub fn or_default(self) -> &'a mut V
    where
        V: Default,
    {
        match self {
            Self::Occupied(entry) => entry.into_mut(),
            Self::Vacant(entry) => entry.insert(Default::default()),
        }
    }

    /// Provides in-place mutable access to an occupied entry before any
    /// potential inserts into the map.
    ///
    /// # Examples
    ///
    /// ```
    /// use near_sdk::store::IterableMap;
    ///
    /// let mut map: IterableMap<String, u32> = IterableMap::new(b"m");
    ///
    /// map.entry("poneyland".to_string())
    ///    .and_modify(|e| { *e += 1 })
    ///    .or_insert(42);
    /// assert_eq!(map["poneyland"], 42);
    ///
    /// map.entry("poneyland".to_string())
    ///    .and_modify(|e| { *e += 1 })
    ///    .or_insert(42);
    /// assert_eq!(map["poneyland"], 43);
    /// ```
    pub fn and_modify<F>(mut self, f: F) -> Self
    where
        F: FnOnce(&mut V),
    {
        if let Self::Occupied(entry) = &mut self {
            f(entry.get_mut());
        }
        self
    }
}

/// View into an occupied entry in a [`IterableMap`](super::IterableMap).
/// This is part of the [`Entry`] enum.
pub struct OccupiedEntry<'a, K, V, H>
where
    K: BorshSerialize + Ord + Clone,
    V: BorshSerialize + BorshDeserialize,
    H: ToKey,
{
    key: K,
    keys: &'a mut Vector<K>,
    values: &'a mut LookupMap<K, ValueAndIndex<V>, H>,
}

impl<'a, K, V, H> OccupiedEntry<'a, K, V, H>
where
    K: BorshSerialize + Ord + Clone,
    V: BorshSerialize + BorshDeserialize,
    H: ToKey,
{
    /// Gets a reference to the key in the entry.
    pub fn key(&self) -> &K {
        &self.key
    }

    /// Take the ownership of the key and value from the map.
    /// TODO: This shared a lot of code with [`super::IterableMap::remove_entry`], it would be best
    /// to share that code.
    ///
    /// # Examples
    ///
    /// ```
    /// use near_sdk::store::IterableMap;
    /// use near_sdk::store::iterable_map::Entry;
    ///
    /// let mut map: IterableMap<String, u32> = IterableMap::new(b"m");
    /// map.entry("poneyland".to_string()).or_insert(12);
    ///
    /// if let Entry::Occupied(o) = map.entry("poneyland".to_string()) {
    ///     // We delete the entry from the map.
    ///     o.remove_entry();
    /// }
    ///
    /// assert_eq!(map.contains_key("poneyland"), false);
    /// ```
    pub fn remove_entry(self) -> (K, V)
    where
        K: BorshDeserialize + Ord + Clone,
        V: BorshDeserialize,
    {
        let old_value =
            self.values.remove(&self.key).unwrap_or_else(|| env::panic_str(ERR_INCONSISTENT_STATE));
        let last_index = self.keys.len() - 1;
        self.keys.swap_remove(old_value.key_index);

        IterableMap::remove_entry_helper(self.keys, self.values, old_value.key_index, last_index);

        (self.key, old_value.value)
    }

    /// Gets a reference to the value in the entry.
    ///
    /// # Examples
    ///
    /// ```
    /// use near_sdk::store::IterableMap;
    /// use near_sdk::store::iterable_map::Entry;
    ///
    /// let mut map: IterableMap<String, u32> = IterableMap::new(b"m");
    /// map.entry("poneyland".to_string()).or_insert(12);
    ///
    /// if let Entry::Occupied(o) = map.entry("poneyland".to_string()) {
    ///     assert_eq!(o.get(), &12);
    /// }
    /// ```
    pub fn get(&self) -> &V {
        &self.values.get(&self.key).unwrap_or_else(|| env::panic_str(ERR_INCONSISTENT_STATE)).value
    }

    /// Gets a mutable reference to the value in the entry.
    ///
    /// If you need a reference to the `OccupiedEntry` which may outlive the
    /// destruction of the `Entry` value, see [`into_mut`].
    ///
    /// [`into_mut`]: Self::into_mut
    ///
    /// # Examples
    ///
    /// ```
    /// use near_sdk::store::IterableMap;
    /// use near_sdk::store::iterable_map::Entry;
    ///
    /// let mut map: IterableMap<String, u32> = IterableMap::new(b"m");
    /// map.entry("poneyland".to_string()).or_insert(12);
    ///
    /// assert_eq!(map["poneyland"], 12);
    /// if let Entry::Occupied(mut o) = map.entry("poneyland".to_string()) {
    ///     *o.get_mut() += 10;
    ///     assert_eq!(*o.get(), 22);
    ///
    ///     // We can use the same Entry multiple times.
    ///     *o.get_mut() += 2;
    /// }
    ///
    /// assert_eq!(map["poneyland"], 24);
    /// ```
    pub fn get_mut(&mut self) -> &mut V {
        &mut self
            .values
            .get_mut(&self.key)
            .unwrap_or_else(|| env::panic_str(ERR_INCONSISTENT_STATE))
            .value
    }

    /// Converts the `OccupiedEntry` into a mutable reference to the value in the entry
    /// with a lifetime bound to the map itself.
    ///
    /// If you need multiple references to the `OccupiedEntry`, see [`get_mut`].
    ///
    /// [`get_mut`]: Self::get_mut
    ///
    /// # Examples
    ///
    /// ```
    /// use near_sdk::store::IterableMap;
    /// use near_sdk::store::iterable_map::Entry;
    ///
    /// let mut map: IterableMap<String, u32> = IterableMap::new(b"m");
    /// map.entry("poneyland".to_string()).or_insert(12);
    ///
    /// assert_eq!(map["poneyland"], 12);
    /// if let Entry::Occupied(o) = map.entry("poneyland".to_string()) {
    ///     *o.into_mut() += 10;
    /// }
    ///
    /// assert_eq!(map["poneyland"], 22);
    /// ```
    pub fn into_mut(self) -> &'a mut V {
        &mut self
            .values
            .get_mut(&self.key)
            .unwrap_or_else(|| env::panic_str(ERR_INCONSISTENT_STATE))
            .value
    }

    /// Sets the value of the entry, and returns the entry's old value.
    ///
    /// # Examples
    ///
    /// ```
    /// use near_sdk::store::IterableMap;
    /// use near_sdk::store::iterable_map::Entry;
    ///
    /// let mut map: IterableMap<String, u32> = IterableMap::new(b"m");
    /// map.entry("poneyland".to_string()).or_insert(12);
    ///
    /// if let Entry::Occupied(mut o) = map.entry("poneyland".to_string()) {
    ///     assert_eq!(o.insert(15), 12);
    /// }
    ///
    /// assert_eq!(map["poneyland"], 15);
    /// ```
    pub fn insert(&mut self, value: V) -> V {
        core::mem::replace(self.get_mut(), value)
    }

    /// Takes the value out of the entry, and returns it.
    ///
    /// # Examples
    ///
    /// ```
    /// use near_sdk::store::IterableMap;
    /// use near_sdk::store::iterable_map::Entry;
    ///
    /// let mut map: IterableMap<String, u32> = IterableMap::new(b"m");
    /// map.entry("poneyland".to_string()).or_insert(12);
    ///
    /// if let Entry::Occupied(o) = map.entry("poneyland".to_string()) {
    ///     assert_eq!(o.remove(), 12);
    /// }
    ///
    /// assert_eq!(map.contains_key("poneyland"), false);
    /// ```
    pub fn remove(self) -> V
    where
        K: BorshDeserialize,
    {
        self.remove_entry().1
    }
}

/// View into a vacant entry in a [`IterableMap`](super::IterableMap).
/// This is part of the [`Entry`] enum.
pub struct VacantEntry<'a, K, V, H>
where
    K: BorshSerialize + Ord,
    V: BorshSerialize,
    H: ToKey,
{
    key: K,
    values: &'a mut LookupMap<K, ValueAndIndex<V>, H>,
    keys: &'a mut Vector<K>,
}

impl<'a, K, V, H> VacantEntry<'a, K, V, H>
where
    K: BorshSerialize + Ord,
    V: BorshSerialize + BorshDeserialize,
    H: ToKey,
{
    /// Gets a reference to the key that would be used when inserting a value
    /// through the `VacantEntry`.
    pub fn key(&self) -> &K {
        &self.key
    }

    /// The namespace nested values are derived under: the map's base prefix followed by `b"c"`.
    /// The values map lives under `base + b"m"`, so the base is that prefix minus its last byte.
    pub(crate) fn children_prefix(&self) -> Vec<u8> {
        crate::store::nested::prefix_replace_last_with(&self.values.prefix, b'c')
    }

    /// Take ownership of the key.
    ///
    /// # Examples
    ///
    /// ```
    /// use near_sdk::store::IterableMap;
    /// use near_sdk::store::iterable_map::Entry;
    ///
    /// let mut map: IterableMap<String, u32> = IterableMap::new(b"m");
    ///
    /// if let Entry::Vacant(v) = map.entry("poneyland".to_string()) {
    ///     v.into_key();
    /// }
    /// ```
    pub fn into_key(self) -> K {
        self.key
    }

    /// Sets the value of the entry with the `VacantEntry`'s key,
    /// and returns a mutable reference to it.
    ///
    /// # Examples
    ///
    /// ```
    /// use near_sdk::store::IterableMap;
    /// use near_sdk::store::iterable_map::Entry;
    ///
    /// let mut map: IterableMap<String, u32> = IterableMap::new(b"m");
    ///
    /// if let Entry::Vacant(o) = map.entry("poneyland".to_string()) {
    ///     o.insert(37);
    /// }
    /// assert_eq!(map["poneyland"], 37);
    /// ```
    pub fn insert(self, value: V) -> &'a mut V
    where
        K: BorshDeserialize + Clone,
    {
        // Vacant entry so we know key doesn't exist
        self.keys.push(self.key().to_owned());
        let key_index = self.keys.len() - 1;
        // Guaranteed to be the case as the entry is vacant.
        &mut self.values.entry(self.key).or_insert(ValueAndIndex { value, key_index }).value
    }
}
