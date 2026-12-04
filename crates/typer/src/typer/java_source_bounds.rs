// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/PostTyper.scala
//! The bounds checks of the type arguments in the signatures of the Java sources (dotty's
//! `checkAppliedType` of the `AppliedTypeTree`s of a Java unit).

use super::Typer;
use super::application_checks::Application;
use super::inferred_type_checks::has_lambda_param;
use syntax::ast::Span;
use tasty::{SymbolId, TypeId};

impl Typer<'_> {
    /// Reports each type argument outside the bounds of a Scala class in the parents, type
    /// parameter bounds, fields and methods of the Java sources' classes, as `D<String>` for
    /// `class D[T >: A]` (E057), without a position. Applications of Java classes and those
    /// referring to a method's type parameter are not checked.
    pub fn check_java_source_bounds(&mut self) {
        for class in self.u.java_source_classes() {
            let mut types = self.u.parents(class);
            let params = self.u.type_params(class);
            let decls = self.u.decls(class).unwrap_or_default();
            types.extend(params.into_iter().chain(decls).map(|s| self.u.info(s)));
            for t in types {
                self.check_java_signature_type(t);
            }
        }
    }

    /// Reports the applications of Scala classes inside `t` with an argument out of bounds.
    fn check_java_signature_type(&mut self, t: TypeId) {
        let mut parts = Vec::new();
        self.u.map_type(t, &mut |u, part| {
            if u.applied(part).is_some() {
                parts.push(part);
            }
            None
        });
        for part in parts {
            let Some((tycon, args)) = self.u.applied(part).map(|(c, a)| (c, a.to_vec())) else { continue };
            if !self.is_scala_class(tycon) || has_lambda_param(self.u, part) {
                continue;
            }
            let arg_spans = vec![Span::NONE; args.len()];
            let app = Application { tpe: part, tycon, args: &args, arg_spans: &arg_spans, span: Span::NONE };
            self.check_application(&app, false, "");
        }
    }

    /// Whether `tycon` is a class not defined in Java.
    fn is_scala_class(&mut self, tycon: TypeId) -> bool {
        let class: Option<SymbolId> = self.u.class_symbol(tycon);
        class.is_some_and(|c| !self.u.is_java_defined(c))
    }
}
