// Derived from Scala 2.13 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   src/library/scala/collection/immutable/HashMap.scala
//   src/library/scala/collection/Hashing.scala
//   src/library/scala/util/hashing/MurmurHash3.scala
//! The order in which Scala's immutable `HashMap` lists its keys, which dotty's `groupBy` of
//! exports takes, and the hash codes it orders by.

/// The bits of a hash code one level of a `HashMap` trie takes (`BitPartitionSize`).
const BITS_PER_LEVEL: u32 = 5;
/// The bits of a hash code.
const HASH_BITS: u32 = 32;
/// The seed of the hashes of products (`MurmurHash3.productSeed`).
const PRODUCT_SEED: u32 = 0xcafe_babe;

/// Orders `keys`, each with its hash code (`##`), as a `HashMap` built from them iterates them:
/// at each level of its trie, the keys alone in their slot first, by slot, then the slots
/// shared by several keys, by slot; keys of one hash code in their given order.
pub fn hash_map_order<T>(keys: Vec<(i32, T)>) -> Vec<T> {
    let improved = keys.into_iter().map(|(h, k)| (improve(h), k)).collect();
    level_order(improved, 0)
}

fn level_order<T>(keys: Vec<(u32, T)>, shift: u32) -> Vec<T> {
    if shift >= HASH_BITS {
        return keys.into_iter().map(|(_, k)| k).collect();
    }
    let slot = |h: u32| (h >> shift) & ((1 << BITS_PER_LEVEL) - 1);
    let mut slots: Vec<(u32, Vec<(u32, T)>)> = Vec::new();
    for (h, k) in keys {
        match slots.iter_mut().find(|(s, _)| *s == slot(h)) {
            Some((_, ks)) => ks.push((h, k)),
            None => slots.push((slot(h), vec![(h, k)])),
        }
    }
    slots.sort_by_key(|(s, _)| *s);
    let (alone, shared): (Vec<_>, Vec<_>) = slots.into_iter().partition(|(_, ks)| ks.len() == 1);
    let mut out: Vec<T> = alone.into_iter().flat_map(|(_, ks)| ks.into_iter().map(|(_, k)| k)).collect();
    for (_, ks) in shared {
        out.extend(level_order(ks, shift + BITS_PER_LEVEL));
    }
    out
}

/// Spreads hash code `h` (`Hashing.improve`).
fn improve(h: i32) -> u32 {
    let mut h = h.wrapping_add(!(h << 9));
    h ^= ((h as u32) >> 14) as i32;
    h = h.wrapping_add(h << 4);
    (h ^ ((h as u32) >> 10) as i32) as u32
}

/// Java's `String.hashCode` of `s`.
pub fn string_hash(s: &str) -> i32 {
    s.encode_utf16().fold(0i32, |h, c| h.wrapping_mul(31).wrapping_add(i32::from(c)))
}

/// The hash code of an instance of case class `name` of the objects of hash codes `fields`, as
/// dotty's synthetic `hashCode` computes it (`MurmurHash3.productHash` with a seed mixing the
/// class name).
pub fn case_class_hash(name: &str, fields: &[i32]) -> i32 {
    let mut h = mix(PRODUCT_SEED as i32, string_hash(name));
    for &f in fields {
        h = mix(h, f);
    }
    avalanche(h ^ fields.len() as i32)
}

/// Scala's `MurmurHash3.mix`.
fn mix(hash: i32, data: i32) -> i32 {
    let k = data.wrapping_mul(0xcc9e_2d51_u32 as i32).rotate_left(15).wrapping_mul(0x1b87_3593);
    let h = (hash ^ k).rotate_left(13);
    h.wrapping_mul(5).wrapping_add(0xe654_6b64_u32 as i32)
}

/// Scala's `MurmurHash3.avalanche`.
fn avalanche(h: i32) -> i32 {
    let mut h = h as u32;
    h ^= h >> 16;
    h = h.wrapping_mul(0x85eb_ca6b);
    h ^= h >> 13;
    h = h.wrapping_mul(0xc2b2_ae35);
    h ^= h >> 16;
    h as i32
}
