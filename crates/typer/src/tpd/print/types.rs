//! Types as `scripts/typer-oracle` prints them.

use super::symbols::full_name;
use syntax::ast::constant::Constant;
use syntax::ast::print::quote;
use tasty::{Binder, Kind, NameId, SymbolId, Type, TypeId, Universe};

/// The deepest type nesting printed.
const MAX_DEPTH: u32 = 14;

/// The deepest type nesting printed whole, beyond any type a program writes or infers.
const MAX_WHOLE_DEPTH: u32 = 512;

/// Whether a reference with prefix `p` prints as its symbol's full name: no prefix, a package,
/// or the `this` of a package or object.
fn is_static_prefix(u: &mut Universe, p: Option<TypeId>) -> bool {
    let Some(p) = p else { return true };
    match *u.ty(p) {
        Type::NoPrefix | Type::Package(_) | Type::PackageName(_) => true,
        Type::Sym(_, s) => u.symbol(s).kind == Kind::Package,
        Type::TermRef(q, name) => {
            u.resolve(q, name, false).is_some_and(|s| u.symbol(s).kind == Kind::Package)
        }
        Type::This(c) => {
            let class = match *u.ty(c) {
                Type::Package(_) => return true,
                Type::Sym(_, c) => Some(c),
                Type::TypeRef(..) => u.resolve_ref(c),
                _ => None,
            };
            class.is_some_and(|c| {
                let c = u.symbol(c);
                c.kind == Kind::Package || c.flags.has(tasty::tags::OBJECT)
            })
        }
        _ => false,
    }
}

pub fn tpe(u: &mut Universe, t: TypeId) -> String {
    Printer { u, binders: Vec::new(), whole: false }.tpe(t, 0)
}

/// Prints type `t` as `tpe` does, but also its parts nested deeper than `tpe` shows and the
/// variances a type lambda declares.
pub fn whole(u: &mut Universe, t: TypeId) -> String {
    Printer { u, binders: Vec::new(), whole: true }.tpe(t, 0)
}

/// A type printer, the parameter names of the binders it is inside, whether of term
/// parameters, and whether it prints a type whole.
struct Printer<'a> {
    u: &'a mut Universe,
    binders: Vec<(Binder, Vec<String>, bool)>,
    whole: bool,
}

impl Printer<'_> {
    fn params(&mut self, ps: &[(NameId, TypeId)], n: u32) -> String {
        let shown: Vec<String> = ps
            .iter()
            .map(|&(name, p)| {
                let name = self.u.name(name).to_owned();
                let bounds = self.u.bounds(p).is_some();
                format!("{name}{}{}", if bounds { " " } else { ": " }, self.tpe(p, n))
            })
            .collect();
        shown.join(", ")
    }

    /// `params` then `result` of the type with binder `binder`, of term parameters if `terms`,
    /// inside it.
    fn bound(
        &mut self,
        binder: Binder,
        ps: &[(NameId, TypeId)],
        result: TypeId,
        terms: bool,
        n: u32,
    ) -> (String, String) {
        let names = ps.iter().map(|&(name, _)| self.u.name(name).to_owned()).collect();
        self.binders.push((binder, names, terms));
        let shown = (self.params(ps, n), self.tpe(result, n));
        self.binders.pop();
        shown
    }

    /// A type lambda with its declared variances, a lambda over bounds as the bounds over
    /// lambdas sources give, a lower bound `Nothing` without its lambda.
    fn whole_lambda(&mut self, binder: Binder, ps: &[(NameId, TypeId)], result: TypeId, n: u32) -> String {
        let variances = self.u.declared_variances(binder).map_or_else(String::new, |v| format!("{v:?}"));
        let Type::Bounds(lo, hi) = *self.u.ty(result) else {
            let (ps, result) = self.bound(binder, ps, result, false, n);
            return format!("[{ps}] {variances}=>> {result}");
        };
        let (shown, hi) = self.bound(binder, ps, hi, false, n);
        let lo_sym = match *self.u.ty(lo) {
            Type::Sym(_, s) => Some(s),
            Type::TypeRef(..) => self.u.resolve_ref(lo),
            _ => None,
        };
        let lo = match lo_sym == Some(self.u.defn().nothing) {
            true => self.tpe(lo, n),
            false => format!("[{shown}] {variances}=>> {}", self.bound(binder, ps, lo, false, n).1),
        };
        format!(">: {lo} <: [{shown}] {variances}=>> {hi}")
    }

    /// How dotty prints `s`, a parameter of a method or poly type being printed, which TASTy
    /// refers to by its symbol and dotty by its parameter reference.
    fn bound_param(&mut self, s: SymbolId) -> Option<String> {
        let sym = self.u.symbol(s);
        let terms = match sym.kind {
            Kind::Param => true,
            Kind::TypeParam => false,
            _ => return None,
        };
        let (owner, name) = (sym.owner?, sym.name.clone());
        let binders = crate::signatures::method_binders(self.u, owner, terms);
        let (_, names, _) = self
            .binders
            .iter()
            .find(|(b, names, t)| *t == terms && binders.contains(b) && names.contains(&name))?;
        let i = names.iter().position(|n| *n == name)?;
        Some(if terms { name } else { format!("{name}#{i}") })
    }

    fn tpe(&mut self, t: TypeId, d: u32) -> String {
        if d > if self.whole { MAX_WHOLE_DEPTH } else { MAX_DEPTH } {
            return "…".into();
        }
        let t = match *self.u.ty(t) {
            Type::Annotated(..) => t,
            _ if self.whole => self.u.dealias(t),
            _ => t,
        };
        let n = d + 1;
        let ty = *self.u.ty(t);
        match ty {
            Type::Sym(p, s)
                if is_static_prefix(self.u, p)
                    && let Some(shown) = self.bound_param(s) =>
            {
                shown
            }
            Type::Sym(p, s) => {
                let k = if self.u.is_type_symbol(s) { "T:" } else { "t:" };
                if is_static_prefix(self.u, p) {
                    format!("{k}{}", full_name(self.u, s))
                } else {
                    let name = self.u.symbol(s).name.replace("<init>$default$", "$lessinit$greater$default$");
                    format!("{}.{k}{name}", self.tpe(p.expect("a prefix"), n))
                }
            }
            Type::TypeRef(p, name) | Type::TermRef(p, name) => {
                let ty = self.u.type_ref(t).is_some();
                match self.u.resolve(p, name, ty) {
                    Some(s) => {
                        let sym = self.u.intern_type(Type::Sym(Some(p), s));
                        self.tpe(sym, d)
                    }
                    None => {
                        let name = self.u.name(name).to_owned();
                        format!("{}.{}{name}", self.tpe(p, n), if ty { "T:" } else { "t:" })
                    }
                }
            }
            Type::Local(b, name) => {
                let name = self.u.name(name).to_owned();
                let found = self.binders.iter().rev().find(|(binder, _, t)| binder.0 == b.0 && !t);
                match found.and_then(|(_, names, _)| names.iter().position(|n| *n == name)) {
                    Some(i) => format!("{name}#{i}"),
                    None => format!("T:{name}"),
                }
            }
            Type::Package(p) => format!("t:{}", full_name(self.u, p)),
            Type::PackageName(p) => format!("t:{}", self.u.name(p)),
            Type::This(c) => format!("{}.this", self.tpe(c, n)),
            Type::Super(t, p) => format!("{}.super[{}]", self.tpe(t, n), self.tpe(p, n)),
            Type::Applied(c, args) => {
                let args: Vec<String> =
                    (0..self.u.types_of(args).len()).map(|i| self.tpe(self.u.types_of(args)[i], n)).collect();
                format!("{}[{}]", self.tpe(c, n), args.join(" "))
            }
            Type::Alias(a) => format!("= {}", self.tpe(a, n)),
            Type::Bounds(lo, hi) => format!(">: {} <: {}", self.tpe(lo, n), self.tpe(hi, n)),
            Type::And(a, b) => format!("({} & {})", self.tpe(a, n), self.tpe(b, n)),
            Type::Or(a, b, _) => format!("({} | {})", self.tpe(a, n), self.tpe(b, n)),
            Type::Annotated(a, annot) => match self.u.class_symbol(annot) {
                Some(c) => format!("{} @{}", self.tpe(a, n), full_name(self.u, c)),
                None => self.tpe(a, n),
            },
            Type::Flexible(hi) => format!("{}?", self.tpe(hi, n)),
            Type::ByName(r) => format!("=> {}", self.tpe(r, n)),
            Type::Refined(p, name, info) => {
                let name = self.u.name(name).to_owned();
                format!("{}{{{name} {}}}", self.tpe(p, n), self.tpe(info, n))
            }
            Type::Rec(_, p) => format!("rec{{{}}}", self.tpe(p, n)),
            Type::RecThis(_) => "rec.this".into(),
            Type::Method { binder, params: ps, result, implicit, contextual } => {
                let using = match (contextual, implicit) {
                    (true, _) => "using ",
                    (false, true) => "implicit ",
                    _ => "",
                };
                let ps = self.u.params_of(ps).to_vec();
                let (ps, result) = self.bound(binder, &ps, result, true, n);
                format!("{using}({ps}){result}")
            }
            Type::Poly { binder, params: ps, result } => {
                let ps = self.u.params_of(ps).to_vec();
                let (ps, result) = self.bound(binder, &ps, result, false, n);
                format!("[{ps}]{result}")
            }
            Type::Lambda { binder, params: ps, result } if self.whole => {
                let ps = self.u.params_of(ps).to_vec();
                self.whole_lambda(binder, &ps, result, n)
            }
            Type::Lambda { binder, params: ps, result } => {
                let ps = self.u.params_of(ps).to_vec();
                let (ps, result) = self.bound(binder, &ps, result, false, n);
                format!("[{ps}] =>> {result}")
            }
            Type::Param(b, i) => {
                let found = self.binders.iter().rev().find(|(binder, _, _)| *binder == b);
                let name = found.and_then(|(_, names, _)| names.get(i as usize)).map_or("", String::as_str);
                match found {
                    Some((_, _, true)) => name.to_owned(),
                    _ => format!("{name}#{i}"),
                }
            }
            Type::Match { bound, scrutinee, cases } => {
                let cases = self.u.types_of(cases).to_vec();
                let cases: Vec<String> = cases.into_iter().map(|c| self.tpe(c, n)).collect();
                format!(
                    "({} match {{{}}} <: {})",
                    self.tpe(scrutinee, n),
                    cases.join("; "),
                    self.tpe(bound, n)
                )
            }
            Type::MatchCase(p, b) => {
                format!("T:scala.runtime.MatchCase[{} {}]", self.tpe(p, n), self.tpe(b, n))
            }
            Type::Constant(tasty::tags::CLASSconst, bits) => {
                format!("#Class:{}", self.tpe(TypeId(bits as u32), n))
            }
            Type::Constant(tag, bits) => constant(tag, bits),
            Type::Str(s) => format!("#String:{}", quote(&self.u.name(s).encode_utf16().collect::<Vec<_>>())),
            Type::Var(v) => format!("?tv{}", v.0),
            Type::Skolem(_, info) => format!("?{}", self.tpe(info, n)),
            Type::Wildcard(None) => "?".into(),
            Type::Wildcard(Some(b)) => format!("?{}", self.tpe(b, n)),
            Type::Error => names::nme::ERROR.into(),
            Type::NoPrefix => "<noprefix>".into(),
            Type::Other(tasty::tags::TEMPLATE) => "<class>".into(),
            Type::Other(tag) => format!("<{}>", tasty::tags::name(tag)),
        }
    }
}

/// A constant type as `#Tag:"value"`.
fn constant(tag: u8, bits: i64) -> String {
    use tasty::tags::*;
    let (name, value) = match tag {
        UNITconst => return "#Unit".into(),
        NULLconst => return "#Null".into(),
        TRUEconst => ("Boolean", "true".to_string()),
        FALSEconst => ("Boolean", "false".to_string()),
        BYTEconst => ("Byte", bits.to_string()),
        SHORTconst => ("Short", bits.to_string()),
        CHARconst => return format!("#Char:{}", quote(&[bits as u16])),
        INTconst => ("Int", bits.to_string()),
        LONGconst => ("Long", bits.to_string()),
        FLOATconst => ("Float", text(Constant::Float(f32::from_bits(bits as u32)))),
        DOUBLEconst => ("Double", text(Constant::Double(f64::from_bits(bits as u64)))),
        _ => return format!("#{}", tasty::tags::name(tag)),
    };
    format!("#{name}:{}", quote(&value.encode_utf16().collect::<Vec<_>>()))
}

fn text(c: Constant) -> String {
    String::from_utf16_lossy(&c.string_value())
}
