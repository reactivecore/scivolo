//! The found type of a type mismatch or an argument as dotty's message shows it, `(1 : Int)`,
//! `(x : Int)`, `(p.O.x : p.T)`.

use super::Typer;
use syntax::ast::flags as f;
use tasty::tags::OBJECT;
use tasty::{Const, Kind, SymbolId, Type, TypeId, constant};

impl Typer<'_> {
    /// Found type `t` as dotty's message shows it: a constant or a reference to a value with its
    /// type, `(1 : Int)`, `(x : Int)`, else as `plain_text` does.
    pub fn found_text(&mut self, t: TypeId) -> Option<String> {
        self.found_text_with(t, false)
    }

    /// Found type `t` as `found_text` shows it, else with the full names of what is owned by
    /// packages other than the root as `message_text` shows them: `(s : scala.collection.Seq[A])`,
    /// `(p.O.x : p.T)`.
    pub fn found_message_text(&mut self, t: TypeId) -> Option<String> {
        self.found_text_with(t, true)
    }

    /// Found type `t` as `found_text` shows it, also by full names if `full`.
    fn found_text_with(&mut self, t: TypeId, full: bool) -> Option<String> {
        let shown = |this: &mut Self, t| this.plain_text(t).or_else(|| full.then(|| this.message_text(t))?);
        let widened = self.u.widen(t);
        let literal = match *self.u.ty(t) {
            Type::Str(s) => format!("\"{}\"", plain_chars(self.u.name(s))?),
            Type::Constant(tag, bits) => match constant(tag, bits)? {
                Const::Bool(b) => b.to_string(),
                Const::Char(c) => format!("'{}'", plain_chars(&c.to_string())?),
                Const::Int(n) => n.to_string(),
                Const::Long(n) => format!("{n}L"),
                Const::Float(_) => format!("{}f", self.u.show_user(t)),
                Const::Double(_) => format!("{}d", self.u.show_user(t)),
                _ => return None,
            },
            Type::This(class) => self.this_path(class)?,
            _ => match self.term_symbol(t) {
                Some(s) if self.u.symbol(s).kind == Kind::Def => return shown(self, widened),
                Some(s) => self.singleton_path(t, s, full)?,
                None => return shown(self, t),
            },
        };
        Some(format!("({literal} : {})", shown(self, widened)?))
    }

    /// The path dotty shows for a reference `t` to value or parameter `s` whose type is not a
    /// singleton nor refined by a pattern: `x` if local or of a REPL line, `O.x` or `C.this.x` for
    /// a member of a top-level object or class; if `full`, also `p.O.x` for a member of an object
    /// in package `p` and `x` for a value bound by a pattern.
    fn singleton_path(&mut self, t: TypeId, s: SymbolId, full: bool) -> Option<String> {
        let info = self.u.info(s);
        let info_singleton = matches!(self.u.ty(info), Type::Constant(..) | Type::Str(_) | Type::This(_))
            || self.term_symbol(info).is_some();
        let flags = self.syms.flags.get(&s).copied().unwrap_or_default();
        let pattern_bound = flags.is(f::CASE) && !flags.is(f::ENUM) && !full;
        if info_singleton || pattern_bound || !matches!(self.u.symbol(s).kind, Kind::Val | Kind::Param) {
            return None;
        }
        let owner = self.u.symbol(s).owner?;
        let name = self.u.symbol(s).name.clone();
        let o = self.u.symbol(owner);
        let top = o.kind == Kind::Class && o.owner == Some(self.u.root());
        let path = match o.kind {
            k if k.is_term() => name,
            _ if top && o.name.starts_with(names::nme::REPL_SESSION_LINE) => name,
            _ if top && !o.name.contains('$') => format!("{}.this.{name}", o.name),
            _ if top && o.flags.has(OBJECT) => format!("{}.{name}", tasty::module_name(&o.name)?),
            _ if full && o.flags.has(OBJECT) => {
                let path = format!("{}.{name}", self.object_path(owner)?);
                return (self.u.show_message(t) == format!("{path}.type")).then_some(path);
            }
            _ => return None,
        };
        (self.u.show_user(t) == format!("{path}.type")).then_some(path)
    }

    /// The full path of object `o`, `p.O`, owned through objects by a package other than the root.
    fn object_path(&mut self, o: SymbolId) -> Option<String> {
        let (mut names, mut owner, mut in_package) = (Vec::new(), Some(o), false);
        while let Some(c) = owner.filter(|&c| c != self.u.root()) {
            let s = self.u.symbol(c);
            in_package = s.kind == Kind::Package;
            match s.kind {
                Kind::Package => names.push(s.name.clone()),
                Kind::Class if s.flags.has(OBJECT) => names.push(tasty::module_name(&s.name)?.to_owned()),
                _ => return None,
            }
            owner = s.owner;
        }
        names.reverse();
        in_package.then(|| names.join("."))
    }

    /// `C.this` for the `this` of class reference `class`, a named class that is not an object and
    /// has no type parameters.
    fn this_path(&mut self, class: TypeId) -> Option<String> {
        let c = self.types().direct_class(class)?;
        let name = self.u.symbol(c).name.clone();
        if self.u.symbol(c).flags.has(OBJECT) || !self.u.type_params(c).is_empty() || name.contains('$') {
            return None;
        }
        Some(format!("{name}.this"))
    }
}

/// `s` if dotty's printer shows its characters unescaped.
fn plain_chars(s: &str) -> Option<&str> {
    s.chars().all(|c| !c.is_control() && !matches!(c, '"' | '\'' | '\\')).then_some(s)
}
