// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/TypeAssigner.scala
//! The types `TypeAssigner` gives applications and type applications.

use super::{Refusal, Unpickler};
use crate::defn::type_ref;
use crate::tpd::{TNodeId, Tree as T};
use crate::typer::dependent_params::applied_result;
use crate::typer::seen_from::resolve_class_params;
use crate::typer::type_apply::instantiate_poly;
use names::nme;
use tasty::tags::{MUTABLE, OBJECT, SYNTHETIC};
use tasty::{Flags, Kind, NameId, SymbolId, Type, TypeId};

impl Unpickler<'_> {
    /// The class of full name `full`.
    pub fn class_symbol(&mut self, full: &str) -> Result<SymbolId, Refusal> {
        let r = self.u.class_ref(full);
        self.u.class_symbol(r).ok_or("a class missing from the library")
    }

    /// The class of full name `full`, referred to from where it is visible.
    pub fn class_type(&mut self, full: &str) -> Result<TypeId, Refusal> {
        let c = self.class_symbol(full)?;
        Ok(type_ref(self.u, c))
    }

    /// The type `fun` applies, seen from its prefix, and the method it refers to.
    pub fn method_type(&mut self, fun: TNodeId) -> (TypeId, Option<SymbolId>) {
        let tpe = self.tpd.tpe(fun);
        let meth = self.tpd.sym(self.tpd.meth_part(fun));
        match *self.u.ty(tpe) {
            Type::Sym(p, s) if self.u.symbol(s).kind == Kind::Def => {
                let info = match p.filter(|&p| self.u.package_of(p).is_none()) {
                    Some(p) => {
                        let p = self.aliased_object(p);
                        self.u.member_info(p, s)
                    }
                    None => self.u.info(s),
                };
                let info = resolve_class_params(self.u, info);
                (self.with_repeated_class(info), Some(s))
            }
            Type::TermRef(pre, n) if self.u.name(n) == nme::APPLY => match self.u.poly_function_apply_of(pre)
            {
                Some(info) => (info, meth),
                None => (tpe, meth),
            },
            _ => (tpe, meth),
        }
    }

    /// The object that `p`, a reference to a value whose type is a reference to an object (such
    /// as `scala.package.List`), stands for; `p` otherwise (as `Typer::method_info`).
    fn aliased_object(&mut self, mut p: TypeId) -> TypeId {
        for _ in 0..8 {
            let Some(s) = self.u.sym_of(p) else { break };
            let sym = self.u.symbol(s);
            if sym.kind != Kind::Val || sym.flags.has(OBJECT) || sym.flags.has(MUTABLE) {
                break;
            }
            let info = self.u.info(s);
            match *self.u.ty(info) {
                Type::Sym(_, o) if self.u.symbol(o).flags.has(OBJECT) => p = info,
                Type::TermRef(..) => p = info,
                _ => break,
            }
        }
        p
    }

    /// Method type `t` with its repeated parameters, `Seq[T] @Repeated` in TASTy, typed
    /// `<repeated>[T]`, in each clause.
    fn with_repeated_class(&mut self, t: TypeId) -> TypeId {
        match *self.u.ty(t) {
            Type::Method { binder, params, result, implicit, contextual } => {
                let mut mapped = Vec::new();
                for i in 0..self.u.params_of(params).len() {
                    let (n, p) = self.u.params_of(params)[i];
                    let elem = match self.u.annotated(p) {
                        Some((seq, annot)) if self.is_repeated_annot(annot) => match self.u.applied(seq) {
                            Some((_, args)) if args.len() == 1 => Some(args[0]),
                            _ => None,
                        },
                        _ => None,
                    };
                    mapped.push((n, elem.map_or(p, |e| self.repeated_type(e))));
                }
                let result = self.with_repeated_class(result);
                self.u.intern_method(binder, &mapped, result, implicit, contextual)
            }
            Type::Poly { binder, params, result } => {
                let result = self.with_repeated_class(result);
                self.u.intern_type(Type::Poly { binder, params, result })
            }
            _ => t,
        }
    }

    fn is_repeated_annot(&mut self, annot: TypeId) -> bool {
        self.u.is_class_named(annot, crate::defn::REPEATED_ANNOT)
    }

    /// `<repeated>[elem]`.
    fn repeated_type(&mut self, elem: TypeId) -> TypeId {
        let scala = self.u.package("scala").expect("package scala");
        let synthetic = Flags::default().with(SYNTHETIC);
        let class = crate::special::special(self.u, scala, nme::REPEATED_PARAM_CLASS, Kind::Class, synthetic);
        let class = type_ref(self.u, class);
        self.u.intern_applied(class, &[elem])
    }

    /// The type of `fun(args)`: the result of `fun`'s method type, its parameters replaced by the
    /// arguments' types; the class constructed for a constructor call `new C(..)` or a
    /// self-constructor call `this(..)`.
    pub fn apply_type(&mut self, fun: TNodeId, args: &[TNodeId]) -> Result<TypeId, Refusal> {
        let (info, meth) = self.method_type(fun);
        let Some((binder, params, result)) =
            self.u.method(info).map(|m| (m.binder, m.params.to_vec(), m.result))
        else {
            return Err("application of a value read from TASTy");
        };
        if params.len() != args.len() {
            return Err("application with missing arguments read from TASTy");
        }
        let part = self.tpd.meth_part(fun);
        let curried = self.u.method(result).is_some();
        let mut result = result;
        if self.tpd.sym(part).is_some_and(|s| self.u.symbol(s).name == nme::CONSTRUCTOR) {
            match *self.tpd.tree(part) {
                T::Select { qualifier, .. }
                    if matches!(self.tpd.tree(qualifier), T::New { .. } | T::This { .. }) =>
                {
                    let class = self.tpd.tpe(qualifier);
                    let class = match self.tpd.tree(qualifier) {
                        T::This { .. } => self.u.widen(class),
                        _ => self.new_class(class, fun),
                    };
                    if !curried {
                        return Ok(class);
                    }
                    result = constructed(self.u, result, class);
                }
                _ => return Err("constructor call read from TASTy"),
            }
        }
        let names: Vec<NameId> = params.into_iter().map(|(n, _)| n).collect();
        let args: Vec<TypeId> = args.iter().map(|&a| self.tpd.tpe(a)).collect();
        Ok(applied_result(self.u, result, (binder, &names), meth, &args))
    }

    /// The type `new` of `class` constructs in the constructor call `fun`: for `new Array(3)`,
    /// whose type arguments are inferred and only in the call, `Array[String]`.
    fn new_class(&mut self, class: TypeId, mut fun: TNodeId) -> TypeId {
        while let T::Apply { fun: inner, .. } = *self.tpd.tree(fun) {
            fun = inner;
        }
        let T::TypeApply { args, .. } = *self.tpd.tree(fun) else { return class };
        let constructor = self.u.dealias(class);
        let bare = match *self.u.ty(constructor) {
            Type::Lambda { .. } => true,
            Type::Applied(..) => false,
            _ => self.u.class_symbol(constructor).is_some_and(|c| !self.u.type_params(c).is_empty()),
        };
        if !bare {
            return class;
        }
        let args: Vec<TypeId> = self.tpd.items(args).iter().map(|&a| self.tpd.tpe(a)).collect();
        let applied = self.u.intern_applied(constructor, &args);
        self.u.beta_reduced(applied)
    }

    /// Whether `fun` selects a method without parameter clauses, which `fun()` calls in TASTy
    /// compiled against a library that declares it with an empty clause (`toString()` of the
    /// JDK's `java.lang.Class`, `toString` of Scala Native's).
    pub fn is_parameterless_call(&mut self, fun: TNodeId) -> bool {
        let Some(s) = self.tpd.sym(fun) else { return false };
        let (info, _) = self.method_type(fun);
        self.u.symbol(s).kind == Kind::Def && self.u.method(info).is_none() && self.u.poly(info).is_none()
    }

    /// The type of `fun[args]`:the result of `fun`'s polymorphic type instantiated.
    pub fn type_apply_type(&mut self, fun: TNodeId, args: &[TNodeId]) -> Result<TypeId, Refusal> {
        let (info, meth) = self.method_type(fun);
        let Some((binder, params, result)) =
            self.u.poly(info).map(|p| (p.binder, p.params.to_vec(), p.result))
        else {
            return Err("type application of a value read from TASTy");
        };
        if params.len() != args.len() {
            return Err("type application with missing arguments read from TASTy");
        }
        let names: Vec<NameId> = params.into_iter().map(|(n, _)| n).collect();
        let args: Vec<TypeId> = args.iter().map(|&a| self.tpd.tpe(a)).collect();
        Ok(instantiate_poly(self.u, result, (binder, &names), &args, meth))
    }
}

/// Constructor clauses `t` with the constructed `class` as their final result.
fn constructed(u: &mut tasty::Universe, t: TypeId, class: TypeId) -> TypeId {
    match *u.ty(t) {
        Type::Method { binder, params, result, implicit, contextual } => {
            let result = constructed(u, result, class);
            u.intern_type(Type::Method { binder, params, result, implicit, contextual })
        }
        _ => class,
    }
}
