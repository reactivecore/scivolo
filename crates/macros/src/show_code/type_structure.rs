// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/scala/quoted/runtime/impl/printers/Extractors.scala
//! Types as `Printer.TypeReprStructure` shows them (dotty's `Extractors.visitType`).

use super::literals::constant_structure;
use super::printed::Printed;
use crate::host::Host;
use crate::reflect::Fallible;
use names::nme;
use std::ops::{Deref, DerefMut};
use syntax::ast::constant::Constant as C;
use tasty::{Binder, Const, Kind, NO_TYPE, NO_TYPE_STRUCTURE, NameId, SymbolId, Type, TypeId, constant};

const STRUCTURE: typer::Refusal =
    typer::Refusal::gap("Printer.TypeReprStructure of a type the frontend does not print");

/// The text printed so far and the recursive types entered with their numbers, from 1 in order,
/// equal ones sharing one.
#[derive(Default)]
struct Structure {
    text: Printed,
    recs: Vec<(Binder, TypeId, usize)>,
}

impl Deref for Structure {
    type Target = Printed;

    fn deref(&self) -> &Printed {
        &self.text
    }
}

impl DerefMut for Structure {
    fn deref_mut(&mut self) -> &mut Printed {
        &mut self.text
    }
}

/// The number of the recursive type `binder` among those `out` entered.
fn rec_id(out: &Structure, binder: Binder) -> Option<usize> {
    out.recs.iter().find(|r| r.0 == binder).map(|r| r.2)
}

/// The `ThisType` of the package class named `name`.
fn package_this(name: &str) -> String {
    format!("ThisType(TypeRef(NoPrefix(), \"{name}\"))")
}

impl Host {
    /// Type `t` as `Printer.TypeReprStructure` shows it.
    pub fn type_structure(&mut self, t: TypeId) -> Fallible<Printed> {
        let mut out = Structure::default();
        self.visit_type(t, &mut out)?;
        Ok(out.text)
    }

    fn visit_type(&mut self, t: TypeId, out: &mut Structure) -> Fallible<()> {
        let ty = *self.u.ty(t);
        match ty {
            Type::Constant(tag, bits) => {
                let c = match constant(tag, bits).ok_or(STRUCTURE)? {
                    Const::Unit => C::Unit,
                    Const::Bool(b) => C::Boolean(b),
                    Const::Null => C::Null,
                    Const::Byte(n) => C::Byte(n),
                    Const::Short(n) => C::Short(n),
                    Const::Char(_) => C::Char(u16::try_from(bits).map_err(|_| STRUCTURE)?),
                    Const::Int(n) => C::Int(n),
                    Const::Long(n) => C::Long(n),
                    Const::Float(x) => C::Float(x),
                    Const::Double(x) => C::Double(x),
                    Const::Str(_) => return Err(STRUCTURE),
                };
                out.push_str("ConstantType(");
                constant_structure(&c, out)?;
                out.push(')');
            }
            Type::Str(s) => {
                out.push_str("ConstantType(");
                constant_structure(&C::String(self.u.name(s).encode_utf16().collect()), out)?;
                out.push(')');
            }
            Type::Sym(prefix, s) => {
                let sym = self.u.symbol(s);
                let (term, name) = (sym.kind.is_term(), sym.name.clone());
                if sym.kind == Kind::Package {
                    return self.package_ref(s, out);
                }
                let prefix = match prefix {
                    Some(p) => p,
                    None => self.qualifier(s)?,
                };
                self.reference(term, prefix, &name, out)?;
            }
            Type::TypeRef(p, n) | Type::TermRef(p, n) => {
                let term = matches!(self.u.ty(t), Type::TermRef(..));
                let n = self.u.name(n).to_owned();
                self.reference(term, p, &n, out)?
            }
            Type::Package(p) => self.package_ref(p, out)?,
            Type::This(inner) => match self.package_class(inner) {
                Some(pkg) => out.push_str(&package_this(&pkg)),
                None => self.node(out, "ThisType", &[inner], None)?,
            },
            Type::NoPrefix => out.push_str("NoPrefix()"),
            NO_TYPE => out.push_str(NO_TYPE_STRUCTURE),
            Type::Applied(tycon, args) => {
                let args = self.u.types_of(args).to_vec();
                self.node(out, "AppliedType", &[tycon], Some(&args))?
            }
            Type::Refined(parent, name, info) => {
                out.push_str("Refinement(");
                self.visit_type(parent, out)?;
                out.push_str(&format!(", \"{}\", ", self.u.name(name)));
                self.visit_type(info, out)?;
                out.push(')');
            }
            Type::And(l, r) => self.node(out, "AndType", &[l, r], None)?,
            Type::Or(l, r, _) => self.node(out, "OrType", &[l, r], None)?,
            Type::Bounds(lo, hi) => self.node(out, "TypeBounds", &[lo, hi], None)?,
            Type::Alias(a) => self.node(out, "TypeBounds", &[a, a], None)?,
            Type::ByName(u) => self.node(out, "ByNameType", &[u], None)?,
            Type::Rec(binder, underlying) => {
                let id = match rec_id(out, binder) {
                    Some(id) => id,
                    None => {
                        let equal = out.recs.iter().find(|r| self.u.same_but_rec_binders(r.1, t));
                        let id = equal
                            .map_or_else(|| out.recs.iter().map(|r| r.2).max().unwrap_or(0) + 1, |r| r.2);
                        out.recs.push((binder, t, id));
                        id
                    }
                };
                out.push_str(&format!("RecursiveType(rec{id} => "));
                self.visit_type(underlying, out)?;
                out.push(')');
            }
            Type::RecThis(binder) => {
                let id = rec_id(out, binder).ok_or(STRUCTURE)?;
                out.push_str(&format!("RecursiveThis(<rec{id}>)"));
            }
            Type::Super(this, sup) => self.node(out, "SuperType", &[this, sup], None)?,
            Type::MatchCase(pat, rhs) => self.node(out, "MatchCase", &[pat, rhs], None)?,
            Type::Match { bound, scrutinee, cases } => {
                let cases = self.u.types_of(cases).to_vec();
                self.node(out, "MatchType", &[bound, scrutinee], Some(&cases))?
            }
            Type::Param(_, i) => out.push_str(&format!("ParamRef(binder, {i})")),
            Type::Method { params, result, .. } => {
                let params = self.u.params_of(params).to_vec();
                self.lambda(out, "MethodType", &params, result)?
            }
            Type::Poly { params, result, .. } => {
                let params = self.u.params_of(params).to_vec();
                self.lambda(out, "PolyType", &params, result)?
            }
            Type::Lambda { params, result, .. } => {
                let params = self.u.params_of(params).to_vec();
                self.lambda(out, "TypeLambda", &params, result)?
            }
            Type::Annotated(inner, annot) if self.is_synthetic_annotation(annot) => {
                out.push_str("AnnotatedType(");
                self.visit_type(inner, out)?;
                out.push_str(", Apply(Select(New(Inferred()), \"<init>\"), Nil))");
            }
            _ => return Err(STRUCTURE),
        }
        Ok(())
    }

    /// Whether `annot` is the class of an annotation the compiler adds, of `scala.annotation.internal`,
    /// whose constructor takes no arguments.
    fn is_synthetic_annotation(&mut self, annot: TypeId) -> bool {
        let Some(c) = self.u.class_symbol(annot) else { return false };
        let internal = self
            .u
            .symbol(c)
            .owner
            .is_some_and(|o| self.u.full_name(o) == tasty::defn::SCALA_ANNOTATION_INTERNAL);
        let Some(init) = self.primary_constructor(c).filter(|_| internal) else { return false };
        let info = self.u.info(init);
        self.u.method(info).is_some_and(|m| m.params.is_empty() && self.u.method(m.result).is_none())
    }

    /// The `TermRef` of package `p` (dotty's `p.termRef`, whose prefix is the owner's `this`); the
    /// root's as the empty package's `this`.
    fn package_ref(&mut self, p: SymbolId, out: &mut Structure) -> Fallible<()> {
        if p == self.u.root() {
            out.push_str(&package_this(nme::EMPTY_PACKAGE));
            return Ok(());
        }
        let owner = self.u.symbol(p).owner.ok_or(STRUCTURE)?;
        let owner = match owner == self.u.root() {
            true => nme::ROOT,
            false => &self.u.symbol(owner).name,
        };
        let name = &self.u.symbol(p).name;
        out.push_str(&format!("TermRef({}, \"{name}\")", package_this(owner)));
        Ok(())
    }

    /// The name of the class of the package `t` refers to, `<empty>` for the root.
    fn package_class(&mut self, t: TypeId) -> Option<String> {
        let p = match *self.u.ty(t) {
            Type::Package(p) => p,
            Type::Sym(_, p) if self.u.symbol(p).kind == Kind::Package => p,
            Type::TermRef(..) => self.u.resolve_ref(t).filter(|&p| self.u.symbol(p).kind == Kind::Package)?,
            Type::PackageName(n) => {
                let n = self.u.name(n);
                return Some(n.rsplit('.').next().unwrap_or(n).to_owned());
            }
            _ => return None,
        };
        Some(match p == self.u.root() {
            true => nme::EMPTY_PACKAGE.to_owned(),
            false => self.u.symbol(p).name.clone(),
        })
    }

    /// `TermRef(prefix, "name")` if `term`, else `TypeRef(prefix, "name")`.
    fn reference(&mut self, term: bool, prefix: TypeId, name: &str, out: &mut Structure) -> Fallible<()> {
        out.push_str(if term { "TermRef(" } else { "TypeRef(" });
        self.visit_type(prefix, out)?;
        out.push_str(&format!(", \"{name}\")"));
        Ok(())
    }

    /// `what(` the types `types`, then the list `list`, `)`.
    fn node(
        &mut self,
        out: &mut Structure,
        what: &str,
        types: &[TypeId],
        list: Option<&[TypeId]>,
    ) -> Fallible<()> {
        out.push_str(what);
        out.push('(');
        for (i, &t) in types.iter().enumerate() {
            out.push_str(if i > 0 { ", " } else { "" });
            self.visit_type(t, out)?;
        }
        if let Some(list) = list {
            out.push_str(if types.is_empty() { "" } else { ", " });
            self.type_list(list, out)?;
        }
        out.push(')');
        Ok(())
    }

    fn lambda(
        &mut self,
        out: &mut Structure,
        what: &str,
        params: &[(NameId, TypeId)],
        result: TypeId,
    ) -> Fallible<()> {
        let names: Vec<&str> = params.iter().map(|&(n, _)| self.u.name(n)).collect();
        match names.is_empty() {
            true => out.push_str(&format!("{what}(Nil, ")),
            false => out.push_str(&format!("{what}(List({}), ", names.join(", "))),
        }
        let types: Vec<TypeId> = params.iter().map(|&(_, t)| t).collect();
        self.type_list(&types, out)?;
        out.push_str(", ");
        self.visit_type(result, out)?;
        out.push(')');
        Ok(())
    }

    fn type_list(&mut self, types: &[TypeId], out: &mut Structure) -> Fallible<()> {
        if types.is_empty() {
            out.push_str("Nil");
            return Ok(());
        }
        out.push_str("List(");
        for (i, &t) in types.iter().enumerate() {
            out.push_str(if i > 0 { ", " } else { "" });
            self.visit_type(t, out)?;
        }
        out.push(')');
        Ok(())
    }
}
