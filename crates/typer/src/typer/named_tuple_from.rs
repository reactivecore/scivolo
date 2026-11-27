//! The reduction of `NamedTuple.From[T]` inside a type.

use super::Typer;
use tasty::tags::{CASE, CASEaccessor};
use tasty::{Kind, TypeId};

impl Typer<'_> {
    /// `t` with each `NamedTuple.From[T]` that folds replaced by its named tuple: of a case class
    /// `T` its fields, of a tuple its elements named `_1`, `_2`, … (dotty's `From` reduction).
    pub fn with_case_fields(&mut self, mut t: TypeId) -> TypeId {
        let Some(from) = self.resolve_full_name("scala.NamedTuple$.From", true) else { return t };
        let mut applied = Vec::new();
        self.u.map_type(t, &mut |u, part| {
            if let Some((tycon, &[_])) = u.applied(part) {
                applied.push((part, tycon));
            }
            None
        });
        for (part, tycon) in applied {
            if self.referenced(tycon) != Some(from) {
                continue;
            }
            if let Some((_, &[arg])) = self.u.applied(part) {
                self.complete_case_accessors(arg);
            }
            let Some(fields) = self.u.try_normalize(part) else { continue };
            t = self.u.map_type(t, &mut |_, p| (p == part).then_some(fields));
        }
        t
    }

    /// Completes the classes `arg` names, then the class of `arg` normalized and, if it is a case
    /// class, its case accessors (dotty's `caseAccessors` in `fieldsOf` forces the class and their
    /// infos).
    fn complete_case_accessors(&mut self, arg: TypeId) {
        let mut named = Vec::new();
        self.u.map_type(arg, &mut |u, part| {
            named.extend(u.sym_of(part).filter(|&s| u.symbol(s).kind == Kind::Class));
            None
        });
        named.into_iter().for_each(|c| self.complete(c));

        let arg = self.u.try_normalize(arg).unwrap_or(arg);
        let widened = self.u.widen(arg);
        let Some(c) = self.u.class_symbol(widened) else { return };
        self.complete(c);
        if !self.u.symbol(c).flags.has(CASE) {
            return;
        }
        let decls = self.u.symbol(c).decls.clone();
        for d in decls {
            if self.u.symbol(d).kind.is_term() && self.u.symbol(d).flags.has(CASEaccessor) {
                self.complete(d);
            }
        }
    }
}
