// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/scala/quoted/runtime/impl/printers/SourceCode.scala
//! Types as `quotes.reflect`'s `Printer.TypeReprCode` shows them (dotty's `SourceCode.printType`
//! with full names): `scala.collection.immutable.List[scala.Int]`, `scala.Predef.String`; and
//! as `Printer.TypeReprShortCode` shows them, without prefixes.

mod annotated;
mod binders;
mod highlight;
mod paths;
mod refinements;

pub use annotated::escape;
pub use highlight::Highlight;

use super::{Binder, NO_TYPE, NameId, Type, TypeId};
use crate::Universe;
use crate::tags::INFIX;
use crate::view::{Const, constant};
use names::nme;

/// `NoType` as `Printer.TypeReprStructure` shows it.
pub const NO_TYPE_STRUCTURE: &str =
    "<Internal compiler type NoType does not have a corresponding reflect extractor>";

type Shown = Result<(), &'static str>;

const REFUSED: &str = "TypeRepr.show of a type the frontend does not print";

impl Universe {
    /// Type `t` as `Printer.TypeReprCode` shows it, `Printer.TypeReprShortCode` unless `full`,
    /// highlighted as `SyntaxHighlight.ANSI` does if `ansi`.
    pub fn show_source(&mut self, t: TypeId, full: bool, ansi: bool) -> Result<String, &'static str> {
        self.show_source_within(t, full, ansi, Vec::new())
    }

    /// Shows `t` as `show_source` does, its references to the parameters of the binders `outer`
    /// by their names.
    pub fn show_source_within(
        &mut self,
        t: TypeId,
        full: bool,
        ansi: bool,
        outer: Vec<(Binder, Vec<NameId>)>,
    ) -> Result<String, &'static str> {
        let mut p = SourcePrinter { u: self, binders: outer, out: String::new(), indent: 0, full, ansi };
        p.print(t)?;
        Ok(p.out)
    }
}

struct SourcePrinter<'u> {
    u: &'u mut Universe,
    /// The parameter names of the enclosing binding types.
    binders: Vec<(Binder, Vec<NameId>)>,
    out: String,
    indent: usize,
    /// Whether references print with their prefixes.
    full: bool,
    ansi: bool,
}

impl SourcePrinter<'_> {
    fn print(&mut self, t: TypeId) -> Shown {
        match *self.u.ty(t) {
            Type::Constant(tag, bits) => {
                let text = match constant(tag, bits) {
                    Some(Const::Int(n)) => n.to_string(),
                    Some(Const::Byte(n)) => n.to_string(),
                    Some(Const::Short(n)) => n.to_string(),
                    Some(Const::Char(c)) => {
                        let mut text = String::from("'");
                        annotated::escape(&mut text, c);
                        text + "'"
                    }
                    Some(Const::Long(n)) => format!("{n}L"),
                    Some(Const::Bool(b)) => b.to_string(),
                    Some(Const::Null) => "null".into(),
                    Some(Const::Unit) => "()".into(),
                    _ => return Err(REFUSED),
                };
                self.paint(Highlight::Literal, &text);
            }
            Type::Str(s) => {
                let s = self.u.name(s).to_owned();
                self.string(&s)
            }
            Type::Annotated(inner, annot) => self.annotated(inner, annot)?,
            Type::NoPrefix => self.out.push_str("<NoPrefix() does not have a source representation>"),
            NO_TYPE => {
                self.out.push_str(&format!("<{NO_TYPE_STRUCTURE} does not have a source representation>"))
            }
            Type::TypeRef(p, n) => {
                self.type_prefix(p)?;
                let n = self.u.name(n).to_owned();
                self.paint(Highlight::Type, n.strip_suffix('$').unwrap_or(&n));
            }
            Type::Sym(p, s) if self.u.symbol(s).kind.is_type() => {
                match p {
                    Some(p) => self.type_prefix(p)?,
                    None => self.owner_prefix(s)?,
                }
                let name = self.u.symbol(s).name.clone();
                self.paint(Highlight::Type, name.strip_suffix('$').unwrap_or(&name));
            }
            Type::Sym(p, s) => {
                let name = self.u.symbol(s).name.clone();
                match p {
                    Some(p) => self.term_ref(p, &name)?,
                    None => {
                        self.owner_prefix(s)?;
                        match name == "package" {
                            true if self.full && self.out.ends_with('.') => _ = self.out.pop(),
                            _ => self.paint(Highlight::Type, &name),
                        }
                    }
                }
            }
            Type::TermRef(p, n) => {
                let n = self.u.name(n).to_owned();
                self.term_ref(p, &n)?
            }
            Type::This(c) => self.this(c)?,
            Type::Package(s) if s == self.u.root() => self.paint(Highlight::Type, nme::ROOT_PKG),
            Type::Package(s) if self.full => self.package_name(s, true),
            Type::Package(s) => self.paint(Highlight::Type, &self.u.symbol(s).name.clone()),
            Type::Super(this, _) => {
                self.print(this)?;
                self.paint(Highlight::Type, ".super");
            }
            Type::Applied(tycon, args) => {
                let args = self.u.types_of(args).to_vec();
                self.applied(tycon, &args)?
            }
            Type::And(a, b) => self.infix(a, Highlight::Type, " & ", b)?,
            Type::Or(a, b, _) => self.infix(a, Highlight::Type, " | ", b)?,
            Type::ByName(r) => {
                self.paint(Highlight::Type, " => ");
                self.print(r)?;
            }
            Type::Bounds(lo, hi) => {
                self.out.push('_');
                self.bounds(lo, hi)?;
            }
            Type::Alias(a) => {
                self.out.push('_');
                self.bounds(a, a)?;
            }
            tpe @ (Type::Lambda { .. } | Type::Method { .. } | Type::Poly { .. } | Type::Param(..)) => {
                self.binding(tpe)?
            }
            Type::Refined(..) => self.refinement(t)?,
            Type::Match { scrutinee, cases, .. } => {
                let cases = self.u.types_of(cases).to_vec();
                self.match_type(scrutinee, &cases)?
            }
            Type::MatchCase(pat, body) => {
                self.out.push_str("case ");
                self.infix(pat, Highlight::Plain, " => ", body)?;
            }
            Type::Rec(_, p) => self.print(p)?,
            Type::RecThis(_) => self.paint(Highlight::Type, "this"),
            _ => return Err(REFUSED),
        }
        Ok(())
    }

    fn infix(&mut self, a: TypeId, h: Highlight, op: &str, b: TypeId) -> Shown {
        self.print(a)?;
        self.paint(h, op);
        self.print(b)
    }

    fn bounds(&mut self, lo: TypeId, hi: TypeId) -> Shown {
        self.out.push_str(" >: ");
        self.infix(lo, Highlight::Plain, " <: ", hi)
    }

    fn applied(&mut self, tycon: TypeId, args: &[TypeId]) -> Shown {
        if self.u.is_class_named(tycon, crate::defn::REPEATED) {
            self.out.push_str("_*");
            return Ok(());
        }
        let infix = matches!(*self.u.ty(tycon), Type::Sym(_, s) if self.u.symbol(s).flags.has(INFIX));
        if !self.full && infix && args.len() == 2 {
            self.out.push('(');
            self.print(args[0])?;
            self.out.push(' ');
            self.print(tycon)?;
            self.out.push(' ');
            self.print(args[1])?;
            self.out.push(')');
            return Ok(());
        }
        if self.u.lambda(tycon).is_some() {
            self.out.push('(');
            self.print(tycon)?;
            self.out.push(')');
        } else {
            self.print(tycon)?;
        }
        self.out.push('[');
        for (i, &a) in args.iter().enumerate() {
            self.out.push_str(if i > 0 { ", " } else { "" });
            self.print(a)?;
        }
        self.out.push(']');
        Ok(())
    }
}
