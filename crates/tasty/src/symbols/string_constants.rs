//! Constant types of strings, also of those with an unpaired surrogate, which no Rust string
//! holds: `Type::Constant(STRINGconst, name)`, the name their UTF-16 code units in hex.

use super::Universe;
use crate::tags::STRINGconst;
use crate::types::{NameId, Type, TypeId};
use std::fmt::Write;

impl Universe {
    /// Interns the constant type of the string of UTF-16 code units `units`.
    pub fn utf16_str_type(&mut self, units: &[u16]) -> TypeId {
        if let Ok(text) = String::from_utf16(units) {
            return self.str_type(&text);
        }
        let mut hex = String::with_capacity(units.len() * 5);
        for u in units {
            let _ = write!(hex, "{u:04x}");
        }
        let name = self.types.intern_name(&hex);
        self.intern_type(Type::Constant(STRINGconst, i64::from(name.index())))
    }

    /// Returns the UTF-16 code units of string constant type `t`, none if it is another type.
    pub fn str_constant(&self, t: TypeId) -> Option<Box<[u16]>> {
        match *self.ty(t) {
            Type::Str(s) => Some(self.name(s).encode_utf16().collect()),
            Type::Constant(STRINGconst, name) => {
                let hex = self.name(NameId::from_index(name as u32));
                let unit = |i| u16::from_str_radix(&hex[i..i + 4], 16).expect("hex code units");
                Some((0..hex.len()).step_by(4).map(unit).collect())
            }
            _ => None,
        }
    }
}
