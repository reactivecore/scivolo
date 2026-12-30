// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/printing/PlainPrinter.scala
//   compiler/src/dotty/tools/dotc/printing/RefinedPrinter.scala
//   compiler/src/dotty/tools/dotc/printing/ReplPrinter.scala
//   compiler/src/dotty/tools/dotc/printing/package.scala
//! Types and definitions as dotty's REPL shows them to users (`ReplPrinter` over
//! `RefinedPrinter` and `PlainPrinter`): `List[Int]`, `Int => String`, `def f[A](x: A): A`.

mod applied;
mod constant;
mod def;
mod named_tuple;
mod prefix;

use super::{Binder, NameId, Type, TypeId};
use crate::{Kind, SymbolId, Universe};
use rustc_hash::FxHashSet;

/// Precedences of dotty's printer: `GlobalPrec`, `InfixPrec` and `DotPrec`.
const GLOBAL: u8 = 0;
const INFIX: u8 = 1;
const DOT: u8 = 11;

impl Universe {
    /// Shows type `t` as dotty's error messages do, also in the REPL: `scala.util.Try[Int]`.
    pub fn show_user(&mut self, t: TypeId) -> String {
        Printer::new(self).text(t, GLOBAL)
    }

    /// Shows type `t` as the REPL shows the type of a definition (dotty's `ReplPrinter`): as
    /// `show_user`, the packages in `scala` and `java.lang` without that prefix (`util.Try[Int]`).
    pub fn show_repl(&mut self, t: TypeId) -> String {
        Printer::repl(self).text(t, GLOBAL)
    }

    /// Shows type `t` as dotty's Scala.js and bound (E057) messages do: as `show_user`, the
    /// classes and types of Scala 2 libraries by their full names
    /// (`scala.scalajs.js.UndefOr[scalajs.user.Box]`).
    pub fn show_scala2_full(&mut self, t: TypeId) -> String {
        let mut printer = Printer::new(self);
        printer.scala2_full = true;
        printer.text(t, GLOBAL)
    }

    /// Shows match type case `case` as `show_user` shows types, its captures by their names:
    /// `case x *: _ => x`.
    pub fn show_match_case(&mut self, case: TypeId) -> String {
        let mut printer = Printer::new(self);
        let case = match *printer.u.ty(case) {
            Type::Lambda { binder, params, result } => {
                let names = printer.u.params_of(params).iter().map(|&(n, _)| n).collect();
                printer.binders.push((binder, names));
                result
            }
            _ => case,
        };
        printer.text(case, GLOBAL)
    }

    /// Shows the definition of `s` as dotty's error messages do: `def f(x: Int): Int`, `val x: Int`,
    /// `type T = Int`, `class C`.
    pub fn show_def(&mut self, s: SymbolId) -> String {
        Printer::new(self).def(s)
    }

    /// Shows the definition of `s` as `show_def` does, its types as `show_repl` does.
    pub fn show_repl_def(&mut self, s: SymbolId) -> String {
        Printer::repl(self).def(s)
    }

    /// Static module class `s` as the REPL shows a reference to it through its owner's `this`, with the
    /// qualified name of that owner after any REPL wrapper object: `scala.util.Try`, `None`.
    pub fn show_module_class(&mut self, s: SymbolId) -> String {
        let full = Printer::new(self).owner_path(s).full;
        let owner = prefix::after_wrapper(&full).to_owned();
        let name = self.symbol(s).name.clone();
        let prefix = prefix::prefix_text(prefix::Path { shown: owner.clone(), full: owner });
        format!("{prefix}{}", crate::module_name(&name).unwrap_or(&name))
    }

    /// Symbol `s` as dotty prints an identifier naming it as an import path: its qualified name
    /// after any REPL wrapper object, its name alone if a root import brings it (`Predef`,
    /// `collection`); empty for the root package.
    pub fn show_import_ident(&mut self, s: SymbolId) -> String {
        let mut printer = Printer::new(self);
        let owner = printer.owner_path(s).full;
        let full = printer.symbol_path(None, s).full;
        let name = full.rsplit('.').next().unwrap_or_default();
        match prefix::after_wrapper(&owner) {
            owner if prefix::is_omitted(owner) => name.to_owned(),
            owner => prefix::join(owner, name),
        }
    }
}

pub struct Printer<'u> {
    pub u: &'u mut Universe,
    /// The classes shown without prefix: those aliased in `Predef` or the `scala` package object.
    pub bare: FxHashSet<SymbolId>,
    /// The parameter names of the enclosing binding types.
    pub binders: Vec<(Binder, Vec<NameId>)>,
    /// Whether the classes and types of Scala 2 libraries show by their full names.
    pub scala2_full: bool,
    /// Whether packages show by their full names (`scala.util`), not through omitted owners.
    pub full_packages: bool,
}

/// `text` in parentheses if its precedence `own` is below the context's `prec`.
pub fn paren(own: u8, prec: u8, text: String) -> String {
    match own < prec {
        true => format!("({text})"),
        false => text,
    }
}

/// `name`, `_` for a wildcard parameter's synthetic name.
pub fn simple(name: &str) -> &str {
    if name.starts_with(names::name_kinds::WILDCARD_PARAM) { "_" } else { name }
}

impl<'u> Printer<'u> {
    fn new(u: &'u mut Universe) -> Self {
        let bare = prefix::bare_classes(u);
        Printer { u, bare, binders: Vec::new(), scala2_full: false, full_packages: true }
    }

    fn repl(u: &'u mut Universe) -> Self {
        Printer { full_packages: false, ..Printer::new(u) }
    }

    /// The path of package `full`: through its owners, by its full name under `full_packages`.
    pub fn package(&self, full: &str) -> prefix::Path {
        let path = prefix::package_path(full);
        match self.full_packages {
            true => prefix::Path { shown: path.full.clone(), full: path.full },
            false => path,
        }
    }

    /// Type `t` in a context of precedence `prec`.
    pub fn text(&mut self, t: TypeId, prec: u8) -> String {
        match *self.u.ty(t) {
            Type::NoPrefix => String::new(),
            Type::TypeRef(p, n) => {
                let s = self.u.resolve(p, n, true);
                let n = self.u.name(n).to_owned();
                self.named(Some(p), s, &n)
            }
            Type::Sym(_, s) if self.u.symbol(s).kind.is_term() => format!("{}.type", self.path(t).shown),
            Type::Sym(p, s) => {
                let name = self.u.symbol(s).name.clone();
                self.named(p, Some(s), &name)
            }
            Type::Super(this, _) => {
                let this = self.path(this).shown;
                format!("{}.super.type", this.strip_suffix(".this").unwrap_or(&this))
            }
            Type::TermRef(..) | Type::This(_) | Type::Package(_) | Type::PackageName(_) => {
                format!("{}.type", self.path(t).shown)
            }
            Type::Local(_, n) => simple(self.u.name(n)).to_owned(),
            Type::Applied(c, args) => {
                let args = self.u.types_of(args).to_vec();
                self.applied(c, &args, prec)
            }
            Type::Alias(_) | Type::Bounds(..) => self.rhs(t),
            Type::And(a, b) => self.infix("&", a, b, prec),
            Type::Or(a, b, _) => self.infix("|", a, b, prec),
            Type::Annotated(inner, annot) => self.annotated(inner, annot, prec),
            Type::Flexible(u) => format!("({})?", self.text(u, GLOBAL)),
            Type::ByName(r) => paren(GLOBAL, prec, format!("=> {}", self.text(r, GLOBAL))),
            Type::Refined(..) => self.refined(t, prec),
            Type::Rec(_, p) => self.text(p, prec),
            Type::RecThis(_) => "this".into(),
            Type::Lambda { .. } => match self.eta_contracted(t) {
                Some(tycon) => self.text(tycon, prec),
                None => paren(GLOBAL, prec, self.lambda(t)),
            },
            Type::Method { .. } | Type::Poly { .. } => paren(GLOBAL, prec, self.lambda(t)),
            Type::Param(b, i) => self.param(b, i),
            Type::Match { bound, .. } => self.text(bound, prec),
            Type::MatchCase(p, b) => format!("case {} => {}", self.text(p, GLOBAL), self.text(b, GLOBAL)),
            Type::Constant(crate::tags::CLASSconst, bits) => {
                format!("classOf[{}]", self.text(TypeId(bits as u32), GLOBAL))
            }
            Type::Constant(crate::tags::STRINGconst, _) => {
                format!("\"{}\"", String::from_utf16_lossy(&self.u.str_constant(t).unwrap_or_default()))
            }
            Type::Constant(tag, bits) => constant::text(tag, bits),
            Type::Str(s) => format!("\"{}\"", self.u.name(s)),
            Type::Other(tag) => format!("<{}>", crate::tags::name(tag)),
            Type::Var(_) => "?".into(),
            Type::Skolem(_, info) => format!("(?1 : {})", self.text(info, GLOBAL)),
            Type::Wildcard(None) => "?".into(),
            Type::Wildcard(Some(b)) => format!("?{}", self.rhs(b)),
            Type::Error => "<error>".into(),
        }
    }

    /// Parameter `i` of binding type `b`, by name.
    fn param(&self, b: Binder, i: u32) -> String {
        let names = self.binders.iter().rev().find(|(binder, _)| *binder == b);
        match names.and_then(|(_, names)| names.get(i as usize)) {
            Some(&n) => simple(self.u.name(n)).to_owned(),
            None => format!("<param {i}>"),
        }
    }

    /// `inner` annotated with `annot`: Java varargs `T*`; other annotations are dropped.
    fn annotated(&mut self, inner: TypeId, annot: TypeId, prec: u8) -> String {
        let repeated = self.full_name_of(annot).as_deref() == Some("scala.annotation.internal.Repeated");
        match self.u.applied(inner) {
            Some((_, &[arg])) if repeated => format!("{}*", self.text(arg, DOT)),
            _ => self.text(inner, prec),
        }
    }

    /// The qualified name of the class or type `t` refers to.
    pub fn full_name_of(&mut self, t: TypeId) -> Option<String> {
        match *self.u.ty(t) {
            Type::Sym(p, s) => Some(self.symbol_path(p, s).full),
            Type::TypeRef(p, n) => Some(prefix::join(&self.path(p).full, self.u.name(n))),
            _ => None,
        }
    }

    /// The full name of class or type `s` if a Scala 2 library defines it in a package not
    /// omitted or its package object.
    pub fn scala2_full_name(&mut self, s: SymbolId) -> Option<String> {
        let sym = self.u.symbol(s);
        let owner = sym.owner?;
        let o = self.u.symbol(owner);
        let class = match (sym.kind, o.kind) {
            (Kind::Class, Kind::Package) => s,
            (Kind::Class | Kind::Type, Kind::Class) if prefix::is_package_object(&o.name) => owner,
            _ => return None,
        };
        if !self.u.is_scala2(class) {
            return None;
        }
        let name = sym.name.clone();
        let owner = self.owner_path(s).full;
        (!prefix::is_omitted(&owner)).then(|| prefix::join(&owner, &name))
    }
}
