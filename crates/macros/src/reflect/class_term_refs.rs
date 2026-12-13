//! `Symbol.termRef` of a class: dotty's `TermRef(cls.owner.thisType, cls)`, a term reference
//! whose symbol is the class. The universe has no such type; the host numbers it apart, answers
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

/// The refusal of another operation on a term reference to a class.
pub const CLASS_TERM_REF: Refusal = Refusal::gap("this operation on Symbol.termRef of a class");

/// The kind `TermRef` of `typeKind`.
const TERM_REF_KIND: i32 = 2;

impl Host {
    /// Answers `Symbol.termRef` of `s`: the reference to a term or package value, the term
    /// reference to a class or package class numbered apart; refuses another type symbol.
    pub fn symbol_term_ref(&mut self, Seen { sym: s, package_value }: Seen) -> Fallible<i32> {
        let kind = self.u.symbol(s).kind;
        if kind == Kind::Package && !package_value {
            return Ok(self.package_type_number(s, Form::ClassTermRef));
        }
        if kind.is_term() || kind == Kind::Package {
            let t = self.symbol_ref(s);
            return Ok(self.add_type(t) as i32);
        }
        if !self.u.is_class(s) {
            return Err(Refusal::gap("Symbol.termRef of a type other than a class"));
        }
        self.class_term_ref(s)
    }

    /// Numbers the term reference to class `cls`, with the number it already has if it has one.
    fn class_term_ref(&mut self, cls: SymbolId) -> Fallible<i32> {
        if let Some((&n, _)) = self.class_term_refs.iter().find(|&(_, &c)| c == cls) {
            return Ok(n as i32);
        }
        let type_ref = self.symbol_ref(cls);
        let n = self.add_type_apart(type_ref);
        self.class_term_refs.insert(n, cls);
        Ok(n as i32)
    }

    /// Answers operation `op` on `args` if its argument is a term reference to a class: as on
    /// the class's type reference, but its kind `TermRef`, its term symbol the class, singleton,
    /// and printed as a `TermRef`. `None` for another operation or argument.
    pub fn on_class_term_ref(&mut self, op: &str, args: &[i32]) -> Option<Answer> {
        let &[n] = args else { return None };
        let &cls = self.class_term_refs.get(&u32::try_from(n).ok()?)?;
        let t = self.symbol_ref(cls);
        let mut out = (Vec::new(), None);
        let put = match op {
            "typeKind" => TERM_REF_KIND.put(self, &mut out),
            "typeParts" => self.type_parts(t).put(self, &mut out),
            "typeName" => self.type_name(t).put(self, &mut out),
            "typeSymbol" | "termSymbol" => cls.put(self, &mut out),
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
        return Err(CLASS_TERM_REF);
    }
    p.replace_range(.."TypeRef".len(), "TermRef");
    Ok(p)
}
