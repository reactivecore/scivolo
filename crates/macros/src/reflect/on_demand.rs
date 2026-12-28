//! The definitions of the run a macro expanded while typing reads before they are typed: the host
//! asks the typer to complete them, as dotty's completers do on demand (ADR 0156).

use super::Fallible;
use super::type_reprs::DEALIAS_STEPS;
use crate::host::Host;
use tasty::tags::TEMPLATE;
use tasty::{Kind, SymbolId, Type, TypeId, Universe};
use typer::tpd::TNodeId;

impl Host {
    /// Has the typer complete `s`, and the class of an object `s`, if they are still to be typed,
    /// as definitions later in the run than a transparent macro call are; not one being typed.
    pub fn known(&mut self, s: SymbolId) -> Fallible<()> {
        if !self.typer.while_typing {
            return Ok(());
        }
        let class = if self.u.is_module(s) { self.u.module_class(s) } else { None };
        [Some(s), class].into_iter().flatten().try_for_each(|s| self.known_symbol(s))
    }

    /// Has the typer complete each of `all` as `known` does.
    pub fn known_all(&mut self, all: &[SymbolId]) -> Fallible<()> {
        all.iter().try_for_each(|&s| self.known(s))
    }

    /// Has the typer complete `s` as `known` does, with the declarations in it if it is a class,
    /// which the tree made from its symbol shows.
    pub fn known_declarations(&mut self, s: SymbolId) -> Fallible<()> {
        if !self.typer.while_typing || self.u.symbol(s).tree.is_some() {
            return Ok(());
        }
        self.known(s)?;
        match self.u.symbol(s).kind {
            Kind::Class => {
                self.u.symbol(s).decls.clone().into_iter().try_for_each(|d| self.known_declarations(d))
            }
            _ => Ok(()),
        }
    }

    fn known_symbol(&mut self, s: SymbolId) -> Fallible<()> {
        match is_untyped(&mut self.u, s) && !self.typer.completing.contains(&s) {
            true => self.answered_completion(s),
            false => Ok(()),
        }
    }

    /// Has the typer complete the definitions `t` refers to that are still to be typed, also those
    /// of the types it widens and dealiases to.
    pub fn known_parts(&mut self, t: TypeId) -> Fallible<()> {
        if !self.typer.while_typing || self.typer.known.contains(&t) {
            return Ok(());
        }
        let mut step = t;
        for _ in 0..DEALIAS_STEPS {
            let mut referred = Vec::new();
            self.u.any_part_mut(step, &mut |u, part| {
                referred.extend(match *u.ty(part) {
                    Type::Sym(_, s) => Some(s),
                    Type::TypeRef(..) | Type::TermRef(..) => u.resolve_ref(part),
                    _ => None,
                });
                false
            });
            referred.into_iter().try_for_each(|s| self.known_symbol(s))?;

            let widened = self.u.widen(step);
            match self.u.dealias_step(widened) {
                next if next == step => break,
                next => step = next,
            }
        }
        self.typer.known.insert(t);
        Ok(())
    }

    /// Has the typer complete the definitions the erasure of `t` reads: those `t` refers to and the
    /// values of the value classes among them.
    pub fn known_erasure(&mut self, t: TypeId) -> Fallible<()> {
        self.known_parts(t)?;
        if !self.typer.while_typing {
            return Ok(());
        }
        let mut classes = Vec::new();
        self.u.any_part_mut(t, &mut |u, part| {
            let dealiased = u.dealias(part);
            classes.extend(u.class_symbol(dealiased).filter(|&c| u.is_class(c)));
            false
        });
        let any_val = self.u.defn().any_val;
        classes.retain(|&c| {
            self.u.symbol(c).tree.is_none() && any_val.is_some_and(|v| self.u.derives_from(c, v))
        });
        for c in classes {
            let mut values = self.u.symbol(c).decls.clone();
            values.retain(|&d| self.u.symbol(d).kind != Kind::Def);
            self.known_all(&values)?;
        }
        Ok(())
    }

    /// Has the typer complete the members of the class of `t` that `refined` refines, whose types
    /// tell whether `t` conforms to it.
    pub fn known_refined(&mut self, t: TypeId, refined: TypeId) -> Fallible<()> {
        if !self.typer.while_typing {
            return Ok(());
        }
        let refined = self.u.dealias(refined);
        let mut names = Vec::new();
        self.u.any_part_mut(refined, &mut |u, part| {
            if let Type::Refined(_, name, _) = *u.ty(part) {
                names.push(name);
            }
            false
        });
        let widened = self.u.widen(t);
        let class = self.u.class_symbol(widened).filter(|&c| !names.is_empty() && self.u.is_class(c));
        for base in class.map(|c| self.u.linearization(c)).unwrap_or_default() {
            for &name in &names {
                let members = self.u.named(base, name).to_vec();
                self.known_all(&members)?;
            }
        }
        Ok(())
    }

    /// Has the typer complete the definitions the types of `root` and the trees in it refer to
    /// that are still to be typed.
    pub fn known_types_in(&mut self, root: TNodeId) -> Fallible<()> {
        if !self.typer.while_typing {
            return Ok(());
        }
        let mut todo = vec![root];
        while let Some(t) = todo.pop() {
            if let Some(tpe) = self.tpd.get(t).tpe {
                self.known_parts(tpe)?;
            }
            todo.extend(self.tpd.children(t));
        }
        Ok(())
    }
}

/// Determines whether `s` is a definition of the run whose type, or parents for a class, is not
/// known yet.
fn is_untyped(u: &mut Universe, s: SymbolId) -> bool {
    let sym = u.symbol(s);
    if sym.tree.is_some() || u.is_java_defined(s) {
        return false;
    }
    match sym.kind {
        Kind::Package => false,
        Kind::Class => s != u.defn().any && u.parents(s).is_empty(),
        _ => u.known_info(s).is_none_or(|t| matches!(*u.ty(t), Type::Other(TEMPLATE))),
    }
}
