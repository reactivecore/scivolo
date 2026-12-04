// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/JavaChecks.scala
//! The bounds checks of the type arguments in the signatures of the Java sources (dotty's
//! `JavaChecks`).

use super::Typer;
use super::application_checks::Application;
use super::inferred_type_checks::has_lambda_param;
use syntax::ast::Span;
use tasty::{Kind, SymbolId, Type, TypeId};

impl Typer<'_> {
    /// Reports each type argument outside the bounds of a Scala class in the signatures of the
    /// Java sources' classes, as `D<String>` for `class D[T >: A]` (E057), without a position
    /// (dotty's `JavaChecks.check`). A field's type is checked with the applications nested in
    /// it; a parent, a type parameter's bound, a method parameter's and a method result's type
    /// only where it is itself an application, as `D<String>` but not `List<D<String>>` or
    /// `D<String>[]`. Applications of Java classes and those referring to a method's type
    /// parameter are not checked.
    pub fn check_java_source_bounds(&mut self) {
        for class in self.u.java_source_classes() {
            let mut outer = self.u.parents(class);
            for p in self.u.type_params(class) {
                outer.push(self.u.info(p));
            }
            for d in self.u.decls(class).unwrap_or_default() {
                let info = self.u.info(d);
                match self.u.symbol(d).kind {
                    Kind::Val => self.check_java_signature_parts(info),
                    Kind::Def => self.push_method_signature(info, &mut outer),
                    _ => {}
                }
            }
            for t in outer {
                self.check_java_signature_type(t);
            }
        }
    }

    /// Pushes the bounds of the type parameters, the parameter types and the result type of
    /// method type `t` to `out`.
    fn push_method_signature(&mut self, t: TypeId, out: &mut Vec<TypeId>) {
        match *self.u.ty(t) {
            Type::Poly { params, result, .. } | Type::Method { params, result, .. } => {
                out.extend(self.u.params_of(params).iter().map(|&(_, p)| p));
                self.push_method_signature(result, out);
            }
            _ => out.push(t),
        }
    }

    /// Reports the applications of Scala classes inside `t` with an argument out of bounds.
    fn check_java_signature_parts(&mut self, t: TypeId) {
        let mut parts = Vec::new();
        self.u.map_type(t, &mut |u, part| {
            if u.applied(part).is_some() {
                parts.push(part);
            }
            None
        });
        for part in parts {
            self.check_java_signature_type(part);
        }
    }

    /// Reports `t`, a bound or a type that is not nullable, if it applies a Scala class to an
    /// argument out of bounds.
    fn check_java_signature_type(&mut self, t: TypeId) {
        let t = match *self.u.ty(t) {
            Type::Bounds(_, hi) | Type::Flexible(hi) => hi,
            _ => t,
        };
        let Some((tycon, args)) = self.u.applied(t).map(|(c, a)| (c, a.to_vec())) else { return };
        if !self.is_scala_class(tycon) || has_lambda_param(self.u, t) {
            return;
        }
        let arg_spans = vec![Span::NONE; args.len()];
        let app = Application { tpe: t, tycon, args: &args, arg_spans: &arg_spans, span: Span::NONE };
        self.check_application(&app, false, "");
    }

    /// Whether `tycon` is a class not defined in Java.
    fn is_scala_class(&mut self, tycon: TypeId) -> bool {
        let class: Option<SymbolId> = self.u.class_symbol(tycon);
        class.is_some_and(|c| !self.u.is_java_defined(c))
    }
}
