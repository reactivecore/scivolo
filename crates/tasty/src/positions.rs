// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/tasty/PositionUnpickler.scala
//! The Positions section: the span of each tree that pickled one, by its address
//! (dotty's `PositionUnpickler`).

use crate::cursor::{Cursor, Result};
use rustc_hash::FxHashMap;

/// The header marking a change of source file.
pub const SOURCE: i64 = 4;

/// A span in the source of a TASTy file: offsets in UTF-16 units, the point `None` for a
/// synthetic span.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TastySpan {
    pub start: u32,
    pub end: u32,
    pub point: Option<u32>,
}

/// The spans of the trees, by address, of the Positions section `bytes`.
pub fn decode_positions(bytes: &[u8]) -> Result<FxHashMap<u32, TastySpan>> {
    let mut cur = Cursor::new(bytes);
    let lines = cur.nat()?;
    for _ in 0..lines {
        cur.nat()?;
    }
    let mut spans = FxHashMap::default();
    let (mut index, mut start, mut end) = (0i64, 0i64, 0i64);
    while !cur.at_end() {
        let header = cur.long_int()?;
        if header == SOURCE {
            cur.nat()?;
            continue;
        }
        index += header >> 3;
        if header & 4 != 0 {
            start += cur.long_int()?;
        }
        if header & 2 != 0 {
            end += cur.long_int()?;
        }
        let point = if header & 1 != 0 { Some(start + cur.long_int()?) } else { None };
        let offset = |o: i64| u32::try_from(o).or_else(|_| cur.err(format!("span offset {o}")));
        let span =
            TastySpan { start: offset(start)?, end: offset(end)?, point: point.map(offset).transpose()? };
        spans.insert(offset(index)?, span);
    }
    Ok(spans)
}

/// A change of source file: the tree at `addr` and the trees in it lie in the source of path
/// `path`, a name reference, unless a tree in it changes the source again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SourceChange {
    pub addr: u32,
    pub path: u32,
}

/// Lists the source changes the Positions section `bytes` records, the first the root tree's
/// (dotty's `PositionUnpickler.sourceNameRefs`, `sourcePathAt` of the first tree).
pub fn sources(bytes: &[u8]) -> Result<Vec<SourceChange>> {
    let mut sources = Vec::new();
    let mut cur = Cursor::new(bytes);
    let lines = cur.nat()?;
    for _ in 0..lines {
        cur.nat()?;
    }
    let mut addr = 0i64;
    while !cur.at_end() {
        let header = cur.long_int()?;
        if header == SOURCE {
            let addr = u32::try_from(addr).or_else(|_| cur.err(format!("source change at {addr}")))?;
            sources.push(SourceChange { addr, path: cur.nat32()? });
            continue;
        }
        addr += header >> 3;
        for bit in [4, 2, 1] {
            if header & bit != 0 {
                cur.long_int()?;
            }
        }
    }
    Ok(sources)
}

/// The size of each line of the source, of the Positions section `bytes`.
pub fn line_sizes(bytes: &[u8]) -> Result<Vec<u32>> {
    let mut cur = Cursor::new(bytes);
    let lines = cur.nat()?;
    (0..lines).map(|_| cur.nat().map(|n| n as u32)).collect()
}

#[cfg(test)]
mod tests {
    use super::{SourceChange, TastySpan, decode_positions, sources};

    #[test]
    fn deltas_accumulate_and_source_changes_are_kept_apart() {
        let bytes = [0x81, 0x85, 0x97, 0x8A, 0x94, 0x83, 0x84, 0x81, 0x8A, 0x85];
        let spans = decode_positions(&bytes).unwrap();
        assert_eq!(spans.len(), 2);
        assert_eq!(spans[&2], TastySpan { start: 10, end: 20, point: Some(13) });
        assert_eq!(spans[&3], TastySpan { start: 10, end: 25, point: None });
        assert_eq!(sources(&bytes).unwrap(), [SourceChange { addr: 2, path: 1 }]);
    }
}
