//! `Symbol.termRef` of a type: dotty's `TermRef(tpe.owner.thisType, tpe)`, a term reference
//! whose symbol is the type. The universe has no such type; the host numbers it apart, answers
//! its kind, parts, name, symbols, printing and identity as dotty does, and refuses every other
//! operation on it.

use super::encode::Encode;
use super::package_types::Form;
use super::package_values::Seen;
use super::{Answer, Fallible};
use crate::host::Host;
use crate::show_code::printed::Printed;
use tasty::{Kind, SymbolId};
use typer::Refusal;

/// The refusal of another operation on a term reference to a type.
pub const TYPE_TERM_REF: Refusal = Refusal::gap("this operation on Symbol.termRef of a type");

/// The kind `TermRef` of `typeKind`.
const TERM_REF_KIND: i32 = 2;

impl Host {
    /// Answers `Symbol.termRef` of `s`: the reference to a term or package value, the term
    /// reference to a type or package class numbered apart.
    pub fn symbol_term_ref(&mut self, Seen { sym: s, package_value }: Seen) -> Fallible<i32> {
        let kind = self.u.symbol(s).kind;
        if kind == Kind::Package && !package_value {
            return Ok(self.package_type_number(s, Form::ClassTermRef));
        }
        if kind.is_term() || kind == Kind::Package {
            let t = self.symbol_ref(s);
            return Ok(self.add_type(t) as i32);
        }
        self.type_term_ref(s)
    }

    /// Numbers the term reference to type `tpe`, with the number it already has if it has one.
    fn type_term_ref(&mut self, tpe: SymbolId) -> Fallible<i32> {
        if let Some((&n, _)) = self.type_term_refs.iter().find(|&(_, &t)| t == tpe) {
            return Ok(n as i32);
        }
        let type_ref = self.symbol_ref(tpe);
        let n = self.add_type_apart(type_ref);
        self.type_term_refs.insert(n, tpe);
        Ok(n as i32)
    }

    /// Answers operation `op` on `args` if its argument is a term reference to a type: as on
    /// the type's type reference, but its kind `TermRef`, its term symbol the type, singleton,
    /// and printed as a `TermRef`. `None` for another argument, or an operation refused, as
    /// `typeSymbol` of a type other than a class, in dotty that of its upper bound.
    pub fn on_type_term_ref(&mut self, op: &str, args: &[i32]) -> Option<Answer> {
        let &[n] = args else { return None };
        let &tpe = self.type_term_refs.get(&u32::try_from(n).ok()?)?;
        let t = self.symbol_ref(tpe);
        let mut out = (Vec::new(), None);
        let put = match op {
            "typeKind" => TERM_REF_KIND.put(self, &mut out),
            "typeParts" => self.type_parts(t).put(self, &mut out),
            "typeName" => self.type_name(t).put(self, &mut out),
            "typeSymbol" if !self.u.is_class(tpe) => return None,
            "typeSymbol" | "termSymbol" => tpe.put(self, &mut out),
            "isSingleton" => true.put(self, &mut out),
            "typeIdentity" => self.type_identity(t).put(self, &mut out),
            "showType" => self.show_type(t).put(self, &mut out),
            "showTypeAnsi" => self.show_type_ansi(t).put(self, &mut out),
            "showTypeShort" => self.show_type_short(t).put(self, &mut out),
            "showTypeStructure" => retagged(self.show_type_structure(t)).put(self, &mut out),
            "typeString" => retagged(self.type_string(t)).put(self, &mut out),
            _ => return None,
        };
        Some(put.map(|()| out))
    }
}

/// Printed type reference `p` as the term reference it stands for.
fn retagged(p: Fallible<Printed>) -> Fallible<Printed> {
    let mut p = p?;
    if !p.starts_with("TypeRef(") {
        return Err(TYPE_TERM_REF);
    }
    p.replace_range(.."TypeRef".len(), "TermRef");
    Ok(p)
}
