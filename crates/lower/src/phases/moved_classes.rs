//! The object classes moved after their companion classes and the offsets that move with them.

use super::local_free::within;
use crate::Lower;
use syntax::ast::Span;
use syntax::source::Offset;
use tasty::SymbolId;

/// The object classes of a unit moved after their companion classes, in the order moved.
#[derive(Default)]
pub struct MovedClasses {
    classes: Vec<MovedClass>,
    /// The ranges the moved classes touch, disjoint and in the order of the source.
    ranges: Vec<MovedRange>,
}

/// An object class moved after its companion class.
struct MovedClass {
    class: SymbolId,
    span: Span,
    /// The end of the companion class.
    end: Offset,
}

/// A range of the source from the start of a moved class to the end of a companion class, joined
/// with those that overlap it.
struct MovedRange {
    start: Offset,
    end: Offset,
    /// The indices of its moved classes, in order.
    classes: Vec<usize>,
}

impl MovedClasses {
    /// Records that object class `class` of `span` moved after the companion class ending at `end`.
    pub fn push(&mut self, class: SymbolId, span: Span, end: Offset) {
        self.classes.push(MovedClass { class, span, end });
    }

    /// Finds the ranges of the classes recorded, which `class_offset` looks offsets up in.
    pub fn index(&mut self) {
        let mut order: Vec<usize> = (0..self.classes.len()).collect();
        order.sort_by_key(|&i| self.classes[i].span.start());

        self.ranges.clear();
        for i in order {
            let MovedClass { span, end, .. } = self.classes[i];
            match self.ranges.last_mut() {
                Some(range) if span.start() < range.end => {
                    range.end = end.max(range.end);
                    range.classes.push(i);
                }
                _ => self.ranges.push(MovedRange { start: span.start(), end, classes: vec![i] }),
            }
        }
        self.ranges.iter_mut().for_each(|range| range.classes.sort_unstable());
    }

    /// Lists the moved classes of the range that holds `at`, the last moved first.
    fn around(&self, at: Offset) -> impl Iterator<Item = &MovedClass> {
        let after = self.ranges.partition_point(|range| range.start <= at);
        let range = after.checked_sub(1).map(|i| &self.ranges[i]).filter(|range| at < range.end);
        range.into_iter().flat_map(|range| range.classes.iter().rev()).map(|&i| &self.classes[i])
    }
}

/// Determines offset `at`, of what `sym` defines if any, moved with the classes moved.
pub fn class_offset(l: &Lower, mut at: Offset, sym: Option<SymbolId>) -> Offset {
    for &MovedClass { class, span: m, end } in l.moved_stats.classes.around(at) {
        let start = m.start() + u32::from(!sym.is_some_and(|s| within(l, s, class)));
        if (start..m.end()).contains(&at) {
            at += end - m.end();
        } else if (m.end()..end).contains(&at) {
            at -= m.end() - m.start();
        }
    }
    at
}
