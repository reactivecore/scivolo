// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/RefChecks.scala
//! Classes not conforming to a parent's self type (dotty's `RefChecks.checkSelfAgainstParents`).

use super::Typer;
use names::nme;
use syntax::ast::Span;
use tasty::{SymbolId, Type};

impl Typer<'_> {
    /// Notes an error at `at` if the self type of class `cls` does not conform to a parent's
    /// given self type seen from `cls`, reported by `report_parent_self_errors`; refuses the class
    /// if that type still mentions the parent's `this` or type members (dotty's
    /// `checkSelfAgainstParents`).
    pub fn check_parent_selves(&mut self, cls: SymbolId, at: Span) -> Result<(), &'static str> {
        let own = self.u.self_type(cls);
        let class = crate::defn::type_ref(self.u, cls);
        let this = self.u.intern_type(Type::This(class));
        for p in self.u.parents(cls) {
            let Some(pc) = self.u.class_symbol(p) else { continue };
            self.ensure_self(pc);
            let Some(s) = self.u.given_self_type(pc) else { continue };
            let s = self.u.as_seen_from(s, this, pc);
            let mut own_parts = false;
            self.u.map_type(s, &mut |u, part| {
                own_parts |= match *u.ty(part) {
                    Type::This(c) => u.class_symbol(c) == Some(pc),
                    Type::Sym(_, t) => u.is_type_symbol(t) && u.symbol(t).owner == Some(pc),
                    _ => false,
                };
                None
            });
            let module = self.u.is_module_class(cls).then(|| self.u.source_module(cls)).flatten();
            let own_module = self.u.sym_of(s).is_some_and(|m| Some(m) == module);
            if own_parts {
                return Err("class not conforming to a parent's self type");
            }

            self.complete_named_type_members(own, s);
            let outer = self.u.set_checks_bounds_or_self_type(true);
            let conforms = self.u.is_subtype(own, s);
            self.u.set_checks_bounds_or_self_type(outer);
            if !own_module && !conforms {
                if self.u.symbol(cls).name == nme::ANON_CLASS || module.is_some() {
                    return Err("anonymous class or object not conforming to a parent's self type");
                }
                let (own_s, s) = (self.u.show_user(own), self.u.show_user(s));
                let (c, p) = (self.syms.described(self.u, cls), self.syms.described(self.u, pc));
                let msg = super::errors::illegal_self_inheritance(&own_s, &c, &s, &p);
                self.parent_self_errors.push((at, msg));
            }
        }
        Ok(())
    }

    /// Reports the errors `check_parent_selves` noted.
    pub fn report_parent_self_errors(&mut self) {
        for (at, msg) in std::mem::take(&mut self.parent_self_errors) {
            self.error_at(at, msg);
        }
    }

    /// Takes the errors `check_parent_selves` noted from the `noted`-th on, and reports them if no
    /// error was reported from diagnostic `reported` on, as after typing the code of `typeChecks`.
    pub fn report_parent_self_errors_since(&mut self, noted: usize, reported: usize) {
        let noted: Vec<_> = self.parent_self_errors.drain(noted..).collect();
        if self.diags.items[reported..].iter().any(|d| d.level == syntax::diag::Level::Error) {
            return;
        }
        for (at, msg) in noted {
            self.error_at(at, msg);
        }
    }
}
