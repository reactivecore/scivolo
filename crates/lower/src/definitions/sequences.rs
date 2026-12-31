use super::member;
use names::{nme, tpnme};
use tasty::{Kind, SymbolId, Universe};

/// What `ArrayApply` builds lists from: `Nil` and `::`.
#[derive(Clone, Copy)]
pub struct Sequences {
    pub nil: SymbolId,
    pub cons: SymbolId,
    pub cons_ctor: SymbolId,
}

impl Sequences {
    pub fn new(u: &mut Universe) -> Result<Sequences, String> {
        let immutable = super::package(u, "scala.collection.immutable")?;
        let cons = member(u, immutable, "::", Kind::Class)?;
        Ok(Sequences {
            nil: member(u, immutable, tpnme::NIL, Kind::Val)?,
            cons,
            cons_ctor: member(u, cons, nme::CONSTRUCTOR, Kind::Def)?,
        })
    }
}
