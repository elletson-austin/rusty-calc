//! A map kept as a sorted list: what `Canon` holds its terms and its products' atoms in
//! (docs/design/cas/c1-canon.md, "Sorted lists"). Most have one or two entries, where a
//! `BTreeMap` allocates a node with room for eleven. Entries stay in key order with no key
//! twice, so `==` and `Ord` mean what a `BTreeMap`'s do. Adding a key moves those after it:
//! fine for what a sum may hold (`MAX_TERMS`).

use std::cmp::Ordering;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct SortedMap<K, V>(Vec<(K, V)>);

impl<K: Ord, V> SortedMap<K, V> {
    pub(super) const fn new() -> SortedMap<K, V> {
        SortedMap(Vec::new())
    }

    /// The map with this one entry.
    pub(super) fn one(key: K, value: V) -> SortedMap<K, V> {
        SortedMap(vec![(key, value)])
    }

    /// Where `key` is, or where it would go.
    fn place(&self, key: &K) -> Result<usize, usize> {
        // terms are mostly added in order: past the last entry, there's nothing to search
        let Some(((last, _), rest)) = self.0.split_last() else { return Err(0) };
        match last.cmp(key) {
            Ordering::Less => Err(self.0.len()),
            Ordering::Equal => Ok(rest.len()),
            Ordering::Greater => rest.binary_search_by(|(k, _)| k.cmp(key)),
        }
    }

    fn put(&mut self, at: usize, key: K, value: V) {
        if self.0.is_empty() {
            self.0.reserve_exact(1); // a list's first growth is room for four
        }
        self.0.insert(at, (key, value));
    }

    pub(super) fn len(&self) -> usize {
        self.0.len()
    }

    pub(super) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub(super) fn get(&self, key: &K) -> Option<&V> {
        self.place(key).ok().map(|i| &self.0[i].1)
    }

    pub(super) fn contains_key(&self, key: &K) -> bool {
        self.place(key).is_ok()
    }

    pub(super) fn first_key_value(&self) -> Option<(&K, &V)> {
        self.iter().next()
    }

    /// Sets `key`'s value, whatever it was.
    pub(super) fn insert(&mut self, key: K, value: V) {
        match self.place(&key) {
            Ok(i) => self.0[i].1 = value,
            Err(i) => self.put(i, key, value),
        }
    }

    /// Takes `key` out, giving the value it had.
    pub(super) fn remove(&mut self, key: &K) -> Option<V> {
        self.place(key).ok().map(|i| self.0.remove(i).1)
    }

    /// Adds `value` to what `key` holds, by `sum` (`None` for a number too big, and then the
    /// map is as it was); a total that `vanishes` takes the entry out. A new key holds
    /// `value` as it is.
    pub(super) fn add(
        &mut self,
        key: K,
        value: V,
        sum: impl FnOnce(&V, &V) -> Option<V>,
        vanishes: impl FnOnce(&V) -> bool,
    ) -> Option<()> {
        match self.place(&key) {
            Err(i) => self.put(i, key, value),
            Ok(i) => {
                let total = sum(&self.0[i].1, &value)?;
                if vanishes(&total) {
                    self.0.remove(i);
                } else {
                    self.0[i].1 = total;
                }
            }
        }
        Some(())
    }
}

impl<K, V> SortedMap<K, V> {
    pub(super) fn iter(&self) -> Iter<'_, K, V> {
        self.0.iter().map(|(k, v)| (k, v))
    }

    pub(super) fn keys(&self) -> impl Iterator<Item = &K> {
        self.0.iter().map(|(k, _)| k)
    }

    pub(super) fn values(&self) -> impl Iterator<Item = &V> {
        self.0.iter().map(|(_, v)| v)
    }

    pub(super) fn values_mut(&mut self) -> impl Iterator<Item = &mut V> {
        self.0.iter_mut().map(|(_, v)| v)
    }

    /// The entry of a map with only one, or the map back.
    pub(super) fn only(mut self) -> Result<(K, V), SortedMap<K, V>> {
        match self.0.pop() {
            Some(entry) if self.0.is_empty() => Ok(entry),
            Some(entry) => {
                self.0.push(entry);
                Err(self)
            }
            None => Err(self),
        }
    }

    pub(super) fn into_keys(self) -> impl Iterator<Item = K> {
        self.0.into_iter().map(|(k, _)| k)
    }
}

/// As collecting into a `BTreeMap`: any order, and a key given twice keeps its last value.
impl<K: Ord, V> FromIterator<(K, V)> for SortedMap<K, V> {
    fn from_iter<I: IntoIterator<Item = (K, V)>>(entries: I) -> SortedMap<K, V> {
        let mut map = SortedMap::new();
        for (key, value) in entries {
            map.insert(key, value);
        }
        map
    }
}

/// The entries in key order, as `BTreeMap::iter` gives them.
type Iter<'a, K, V> = std::iter::Map<std::slice::Iter<'a, (K, V)>, fn(&'a (K, V)) -> (&'a K, &'a V)>;

impl<'a, K, V> IntoIterator for &'a SortedMap<K, V> {
    type Item = (&'a K, &'a V);
    type IntoIter = Iter<'a, K, V>;

    fn into_iter(self) -> Iter<'a, K, V> {
        self.iter()
    }
}

impl<K, V> IntoIterator for SortedMap<K, V> {
    type Item = (K, V);
    type IntoIter = std::vec::IntoIter<(K, V)>;

    fn into_iter(self) -> Self::IntoIter {
        self.0.into_iter()
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;

    /// Thousands of steps on a few keys, each done to a `BTreeMap` too: the same entries in
    /// the same order, the same answers, and the same order between maps.
    #[test]
    fn it_does_what_a_btree_map_does() {
        let mut state = 1u64;
        let mut below = |n: u64| {
            state = state.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            (state >> 33) % n
        };
        let (mut list, mut tree) = (SortedMap::new(), BTreeMap::new());
        let (mut before, mut tree_before) = (list.clone(), tree.clone());
        for step in 0..20_000 {
            let (key, value) = (below(12), below(7) as i64 - 3);
            match below(5) {
                0 => {
                    list.insert(key, value);
                    tree.insert(key, value);
                }
                1 => assert_eq!(list.remove(&key), tree.remove(&key), "step {step}"),
                2 => assert_eq!(
                    (list.get(&key), list.contains_key(&key)),
                    (tree.get(&key), tree.contains_key(&key)),
                    "step {step}"
                ),
                3.. => {
                    // a sum of 5 or more is "too big": refused, and nothing changes
                    let sum = |a: &i64, b: &i64| (a + b < 5).then_some(a + b);
                    let added = list.add(key, value, sum, |t| *t == 0);
                    let expected = match tree.get(&key).map(|old| sum(old, &value)) {
                        None => tree.insert(key, value).map_or(Some(()), |_| Some(())),
                        Some(None) => None,
                        Some(Some(0)) => tree.remove(&key).map(|_| ()),
                        Some(Some(total)) => tree.insert(key, total).map(|_| ()),
                    };
                    assert_eq!(added, expected, "step {step}");
                }
            }
            assert!(list.iter().eq(tree.iter()), "step {step}: {list:?} {tree:?}");
            assert!(list.keys().eq(tree.keys()) && list.values().eq(tree.values()));
            assert_eq!((list.len(), list.is_empty()), (tree.len(), tree.is_empty()));
            assert_eq!(list.first_key_value(), tree.first_key_value());
            assert_eq!(list.cmp(&before), tree.cmp(&tree_before), "step {step}");
            if below(3) == 0 {
                (before, tree_before) = (list.clone(), tree.clone());
            }
        }
        assert_eq!(list.clone().only().ok(), None, "a map of several");
        assert_eq!(SortedMap::one(1, 2).only(), Ok((1, 2)));
        assert_eq!(SortedMap::<u64, i64>::new().only(), Err(SortedMap::new()));
        list.values_mut().for_each(|v| *v += 10);
        tree.values_mut().for_each(|v| *v += 10);
        let again: SortedMap<u64, i64> = list.iter().map(|(k, v)| (*k, *v)).rev().collect();
        assert_eq!(again, list);
        assert!(list.clone().into_keys().eq(tree.clone().into_keys()) && list.into_iter().eq(tree));
    }
}
