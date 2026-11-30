//! Maps and sets a universe shares with its forks (ADR 0147): the base behind an `Arc`, changed in
//! place while no fork holds it, and otherwise the keys set or removed since, which shadow it.

use rustc_hash::FxHashMap;
use std::borrow::Borrow;
use std::hash::Hash;
use std::ops::Index;
use std::sync::Arc;

/// A hash map that forks share: the base, and the entries set or removed while a fork shares it.
pub struct SharedMap<K, V> {
    base: Arc<FxHashMap<K, V>>,
    /// The keys set or removed while `base` was shared, `None` for a removed one.
    changed: FxHashMap<K, Option<V>>,
}

impl<K, V> Default for SharedMap<K, V> {
    fn default() -> Self {
        SharedMap { base: Arc::default(), changed: FxHashMap::default() }
    }
}

impl<K, V> From<FxHashMap<K, V>> for SharedMap<K, V> {
    fn from(base: FxHashMap<K, V>) -> Self {
        SharedMap { base: Arc::new(base), changed: FxHashMap::default() }
    }
}

impl<K: Clone, V: Clone> Clone for SharedMap<K, V> {
    fn clone(&self) -> Self {
        SharedMap { base: Arc::clone(&self.base), changed: self.changed.clone() }
    }
}

impl<K: Hash + Eq + Clone, V: Clone> SharedMap<K, V> {
    /// Returns the value of `key`.
    #[inline]
    pub fn get<Q: Hash + Eq + ?Sized>(&self, key: &Q) -> Option<&V>
    where
        K: Borrow<Q>,
    {
        if !self.changed.is_empty()
            && let Some(slot) = self.changed.get(key)
        {
            return slot.as_ref();
        }
        self.base.get(key)
    }

    /// Tells whether `key` has a value.
    #[inline]
    pub fn contains_key<Q: Hash + Eq + ?Sized>(&self, key: &Q) -> bool
    where
        K: Borrow<Q>,
    {
        self.get(key).is_some()
    }

    /// Sets the value of `key` and returns the one it replaces.
    pub fn insert(&mut self, key: K, value: V) -> Option<V> {
        if let Some(base) = self.unique() {
            return base.insert(key, value);
        }
        if let Some(slot) = self.changed.get_mut(&key) {
            return slot.replace(value);
        }
        let old = self.base.get(&key).cloned();
        self.changed.insert(key, Some(value));
        old
    }

    /// Removes the value of `key` and returns it.
    pub fn remove<Q: Hash + Eq + ?Sized>(&mut self, key: &Q) -> Option<V>
    where
        K: Borrow<Q>,
    {
        if let Some(base) = self.unique() {
            return base.remove(key);
        }
        let Some((k, _)) = self.base.get_key_value(key) else {
            return self.changed.remove(key).flatten();
        };
        let k = k.clone();
        let old = self.get(key).cloned();
        self.changed.insert(k, None);
        old
    }

    /// Returns the value of `key` to change: one of the base, copied first while a fork shares it.
    pub fn get_mut(&mut self, key: &K) -> Option<&mut V> {
        if !self.is_shared() {
            return self.unique().expect("held by no fork").get_mut(key);
        }
        if !self.changed.contains_key(key) {
            let copy = self.base.get(key)?.clone();
            self.changed.insert(key.clone(), Some(copy));
        }
        self.changed.get_mut(key).and_then(Option::as_mut)
    }

    /// Returns the value of `key` to change, set to `make()` first if `key` has none.
    pub fn get_or_insert_with(&mut self, key: K, make: impl FnOnce() -> V) -> &mut V {
        if !self.is_shared() {
            return self.unique().expect("held by no fork").entry(key).or_insert_with(make);
        }
        let base = &self.base;
        let slot = self.changed.entry(key).or_insert_with_key(|k| base.get(k).cloned());
        slot.get_or_insert_with(make)
    }

    /// Removes every entry.
    pub fn clear(&mut self) {
        match Arc::get_mut(&mut self.base) {
            Some(base) => base.clear(),
            None => self.base = Arc::default(),
        }
        if !self.changed.is_empty() {
            self.changed = FxHashMap::default();
        }
    }

    /// Keeps only the entries `keep` holds for.
    pub fn retain(&mut self, mut keep: impl FnMut(&K, &V) -> bool) {
        if let Some(base) = self.unique() {
            return base.retain(|k, v| keep(k, v));
        }
        let dropped: Vec<K> = self.iter().filter(|&(k, v)| !keep(k, v)).map(|(k, _)| k.clone()).collect();
        for k in dropped {
            self.remove(&k);
        }
    }

    /// Returns the entries, in no particular order.
    pub fn iter(&self) -> impl Iterator<Item = (&K, &V)> {
        let changed = &self.changed;
        let kept = self.base.iter().filter(move |(k, _)| changed.is_empty() || !changed.contains_key(*k));
        kept.chain(changed.iter().filter_map(|(k, v)| Some((k, v.as_ref()?))))
    }

    /// Returns the keys, in no particular order.
    pub fn keys(&self) -> impl Iterator<Item = &K> {
        self.iter().map(|(k, _)| k)
    }

    /// Returns the values, in no particular order.
    pub fn values(&self) -> impl Iterator<Item = &V> {
        self.iter().map(|(_, v)| v)
    }

    /// Counts the entries.
    pub fn len(&self) -> usize {
        match self.changed.is_empty() {
            true => self.base.len(),
            false => self.iter().count(),
        }
    }

    /// Tells whether the map has no entry.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Tells whether a fork shares the base; once it tells not, no fork does until the next.
    #[inline]
    fn is_shared(&self) -> bool {
        Arc::strong_count(&self.base) > 1
    }

    /// Returns the base to change while no fork shares it, after taking in the keys changed
    /// meanwhile.
    #[inline]
    fn unique(&mut self) -> Option<&mut FxHashMap<K, V>> {
        let base = Arc::get_mut(&mut self.base)?;
        if !self.changed.is_empty() {
            for (k, v) in std::mem::take(&mut self.changed) {
                match v {
                    Some(v) => base.insert(k, v),
                    None => base.remove(&k),
                };
            }
        }
        Some(base)
    }
}

impl<K: Hash + Eq + Clone, V: Clone> Extend<(K, V)> for SharedMap<K, V> {
    fn extend<I: IntoIterator<Item = (K, V)>>(&mut self, entries: I) {
        match self.unique() {
            Some(base) => base.extend(entries),
            None => entries.into_iter().for_each(|(k, v)| _ = self.insert(k, v)),
        }
    }
}

impl<K: Hash + Eq + Clone + Borrow<Q>, Q: Hash + Eq + ?Sized, V: Clone> Index<&Q> for SharedMap<K, V> {
    type Output = V;

    fn index(&self, key: &Q) -> &V {
        self.get(key).expect("a key of the map")
    }
}

/// A hash set that forks share, as `SharedMap`.
pub struct SharedSet<K> {
    map: SharedMap<K, ()>,
}

impl<K> Default for SharedSet<K> {
    fn default() -> Self {
        SharedSet { map: SharedMap::default() }
    }
}

impl<K: Clone> Clone for SharedSet<K> {
    fn clone(&self) -> Self {
        SharedSet { map: self.map.clone() }
    }
}

impl<K: Hash + Eq + Clone> SharedSet<K> {
    /// Tells whether the set holds `key`.
    #[inline]
    pub fn contains<Q: Hash + Eq + ?Sized>(&self, key: &Q) -> bool
    where
        K: Borrow<Q>,
    {
        self.map.contains_key(key)
    }

    /// Adds `key`; tells whether it is new.
    pub fn insert(&mut self, key: K) -> bool {
        self.map.insert(key, ()).is_none()
    }

    /// Removes `key`; tells whether the set held it.
    pub fn remove<Q: Hash + Eq + ?Sized>(&mut self, key: &Q) -> bool
    where
        K: Borrow<Q>,
    {
        self.map.remove(key).is_some()
    }

    /// Removes every key.
    pub fn clear(&mut self) {
        self.map.clear();
    }

    /// Keeps only the keys `keep` holds for.
    pub fn retain(&mut self, mut keep: impl FnMut(&K) -> bool) {
        self.map.retain(|k, _| keep(k));
    }

    /// Returns the keys, in no particular order.
    pub fn iter(&self) -> impl Iterator<Item = &K> {
        self.map.keys()
    }

    /// Counts the keys.
    pub fn len(&self) -> usize {
        self.map.len()
    }
}

impl<K: Hash + Eq + Clone> Extend<K> for SharedSet<K> {
    fn extend<I: IntoIterator<Item = K>>(&mut self, keys: I) {
        self.map.extend(keys.into_iter().map(|k| (k, ())));
    }
}

#[cfg(test)]
mod tests {
    use super::{SharedMap, SharedSet};
    use rustc_hash::FxHashMap;

    /// The keys the random changes use.
    const KEYS: u64 = 24;

    /// Returns a xorshift generator of numbers below its argument.
    fn numbers(mut seed: u64) -> impl FnMut(u64) -> u64 {
        move |below| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed % below
        }
    }

    /// Applies change `op` to `shared` and `plain` alike and compares what they return.
    fn change(op: u64, k: u8, shared: &mut SharedMap<u8, Vec<u8>>, plain: &mut FxHashMap<u8, Vec<u8>>) {
        match op {
            0 => assert_eq!(shared.insert(k, vec![k]), plain.insert(k, vec![k])),
            1 => assert_eq!(shared.remove(&k), plain.remove(&k)),
            2 => {
                let (s, p) = (shared.get_mut(&k), plain.get_mut(&k));
                assert_eq!(s.is_some(), p.is_some());
                s.into_iter().chain(p).for_each(|v| v.push(k));
            }
            3 => {
                shared.get_or_insert_with(k, Vec::new).push(k);
                plain.entry(k).or_default().push(k);
            }
            4 => {
                let keep = |&key: &u8, v: &Vec<u8>| !(key ^ k).is_multiple_of(3) || v.len() > 1;
                shared.retain(keep);
                plain.retain(|key, v| keep(key, v));
            }
            5 if k == 0 => {
                shared.clear();
                plain.clear();
            }
            _ => {
                let entries = (0..k * 4).map(|i| ((k + i) % KEYS as u8, vec![i]));
                shared.extend(entries.clone());
                plain.extend(entries);
            }
        }
    }

    fn assert_same(shared: &SharedMap<u8, Vec<u8>>, plain: &FxHashMap<u8, Vec<u8>>) {
        for k in 0..KEYS as u8 {
            assert_eq!((shared.get(&k), shared.contains_key(&k)), (plain.get(&k), plain.contains_key(&k)));
        }
        let mut entries: Vec<(u8, Vec<u8>)> = shared.iter().map(|(&k, v)| (k, v.clone())).collect();
        let mut expected: Vec<(u8, Vec<u8>)> = plain.iter().map(|(&k, v)| (k, v.clone())).collect();
        entries.sort();
        expected.sort();
        assert_eq!((entries, shared.len(), shared.is_empty()), (expected, plain.len(), plain.is_empty()));
    }

    #[test]
    fn random_changes_of_a_base_and_its_forks_agree_with_plain_maps() {
        let mut next = numbers(0x9E37_79B9_7F4A_7C15);
        for _ in 0..40 {
            let mut maps = vec![(SharedMap::default(), FxHashMap::default())];
            for _ in 0..300 {
                let (i, k, op) = (next(maps.len() as u64) as usize, next(KEYS) as u8, next(10));
                match op {
                    8 if maps.len() < 4 => maps.push((maps[i].0.clone(), maps[i].1.clone())),
                    9 if maps.len() > 1 => _ = maps.swap_remove(i),
                    _ => {
                        let (shared, plain) = &mut maps[i];
                        change(op, k, shared, plain);
                    }
                }
                maps.iter().for_each(|(s, p)| assert_same(s, p));
            }
        }
    }

    #[test]
    fn a_map_never_forked_iterates_as_a_plain_map() {
        let mut next = numbers(0x2545_F491_4F6C_DD1D);
        for _ in 0..50 {
            let (mut shared, mut plain) = (SharedMap::default(), FxHashMap::default());
            for _ in 0..500 {
                change(next(8), next(KEYS) as u8, &mut shared, &mut plain);
                assert!(shared.iter().eq(plain.iter()));
            }
        }
    }

    #[test]
    fn a_fork_shadows_the_base_and_leaves_it_as_it_was() {
        let mut base = SharedMap::default();
        base.insert(1, "a");
        base.insert(2, "b");
        let mut fork = base.clone();
        fork.insert(1, "a!");
        fork.remove(&2);
        fork.insert(3, "c");
        *fork.get_or_insert_with(4, || "d") = "d!";
        assert_eq!(
            (fork.get(&1), fork.get(&2), fork.get(&3), fork.get(&4)),
            (Some(&"a!"), None, Some(&"c"), Some(&"d!"))
        );
        assert_eq!((base.get(&1), base.get(&2), base.len(), fork.len()), (Some(&"a"), Some(&"b"), 2, 3));

        fork.retain(|&k, _| k != 3);
        let mut keys: Vec<i32> = fork.keys().copied().collect();
        keys.sort();
        assert_eq!(keys, [1, 4]);
        fork.clear();
        assert_eq!((fork.len(), base.len()), (0, 2));
    }

    #[test]
    fn a_value_changed_in_a_fork_is_copied_and_the_base_takes_in_its_changes_once_unshared() {
        let mut base: SharedMap<i32, Vec<i32>> = SharedMap::default();
        base.insert(1, vec![1]);
        let mut fork = base.clone();
        fork.get_mut(&1).expect("copied").push(2);
        assert_eq!((fork.get(&1), base.get(&1)), (Some(&vec![1, 2]), Some(&vec![1])));

        base.insert(2, vec![2]);
        base.remove(&1);
        drop(fork);
        base.insert(3, vec![3]);
        assert!(base.changed.is_empty());
        assert_eq!((base.get(&1), base.get(&2), base.len()), (None, Some(&vec![2]), 2));
    }

    #[test]
    fn a_set_forks_as_a_map() {
        let mut base = SharedSet::default();
        base.extend([1, 2]);
        let mut fork = base.clone();
        assert!(fork.remove(&1) && fork.insert(3) && !fork.insert(2));
        assert_eq!(
            (fork.contains(&1), fork.contains(&3), base.contains(&1), base.contains(&3)),
            (false, true, true, false)
        );
    }
}
