// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/JavaChecks.scala
//! The bounds checks of the type arguments in the signatures of the Java sources (dotty's
//! `JavaChecks`).

use super::Typer;
use super::application_checks::Application;
use super::inferred_type_checks::has_lambda_param;
use syntax::ast::Span;
use syntax::source::Offset;
use tasty::{Kind, SymbolId, Type, TypeId, WrittenType};

impl Typer<'_> {
    /// Reports each type argument outside the bounds of a Scala class in the signatures of the
    /// Java sources' classes, as `D<String>` for `class D[T >: A]` (E057), at the argument in
    /// its Java file, which follows the Scala files in the offsets of the run (dotty's
    /// `JavaChecks.check`). A field's type is checked with the applications nested in it; a
    /// parent, a type parameter's bound, a method parameter's and a method result's type only
    /// where it is itself an application, as `D<String>` but not `List<D<String>>` or
    /// `D<String>[]`. Applications of Java classes and those referring to a method's type
    /// parameter are not checked. An argument whose written position is not found is reported
    /// without a position.
    pub fn check_java_source_bounds(&mut self) {
        let starts = self.java_file_starts();
        for w in self.u.java_source_signatures() {
            let base = starts.get(w.file).copied();
            let mut outer: Vec<(TypeId, Option<WrittenType>)> = Vec::new();
            let parents = self.u.parents(w.class);
            outer.extend(parents.into_iter().enumerate().map(|(i, p)| (p, w.parents.get(i).cloned())));
            for (i, p) in self.u.type_params(w.class).into_iter().enumerate() {
                outer.push((self.u.info(p), w.type_params.get(i).cloned()));
            }
            for owner in std::iter::once(w.class).chain(w.statics) {
                for d in self.u.decls(owner).unwrap_or_default() {
                    let written = w.members.iter().find(|(s, _)| *s == d).map(|(_, ts)| ts.as_slice());
                    let info = self.u.info(d);
                    match self.u.symbol(d).kind {
                        Kind::Val => {
                            self.check_java_signature_parts(info, written.and_then(|ts| ts.first()), base)
                        }
                        Kind::Def => {
                            let mut types = Vec::new();
                            self.push_method_signature(info, &mut types);
                            let written = written.filter(|ts| ts.len() == types.len());
                            let written = |i: usize| written.and_then(|ts| ts.get(i)).cloned();
                            outer.extend(types.into_iter().enumerate().map(|(i, t)| (t, written(i))));
                        }
                        _ => {}
                    }
                }
            }
            for (t, written) in outer {
                let args = written.filter(|w| w.applied).and_then(|w| w.applications.into_iter().next());
                self.check_java_signature_type(t, args.as_deref(), base);
            }
        }
    }

    /// Determines the offset each Java source file starts at in the run: after the Scala files,
    /// one byte apart as `Sources::new` places files.
    fn java_file_starts(&mut self) -> Vec<Offset> {
        let Some(sources) = self.u.java_sources() else { return Vec::new() };
        let mut next = self.files.sources.last().map_or(0, |(f, base)| base + f.text.len() as Offset + 1);
        let mut starts = Vec::new();
        for (_, text) in sources.files() {
            starts.push(next);
            next += text.len() as Offset + 1;
        }
        starts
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

    /// Reports the applications of Scala classes inside `t`, written as `written` in the file at
    /// `base`, with an argument out of bounds.
    fn check_java_signature_parts(&mut self, t: TypeId, written: Option<&WrittenType>, base: Option<Offset>) {
        let mut parts = Vec::new();
        self.u.for_each_part(t, &mut |u, part| {
            if u.applied(part).is_some() {
                parts.push(part);
            }
        });
        let written = written.map(|w| &w.applications).filter(|apps| apps.len() == parts.len());
        for (i, part) in parts.into_iter().enumerate() {
            let args = written.and_then(|apps| apps.get(i));
            self.check_java_signature_type(part, args.map(Vec::as_slice), base);
        }
    }

    /// Reports `t`, a bound or a type that is not nullable, if it applies a Scala class to an
    /// argument out of bounds, each argument at its offset among `args` in the file at `base`.
    fn check_java_signature_type(&mut self, t: TypeId, args: Option<&[Option<u32>]>, base: Option<Offset>) {
        let t = match *self.u.ty(t) {
            Type::Bounds(_, hi) | Type::Flexible(hi) => hi,
            _ => t,
        };
        let Some((tycon, arg_types)) = self.u.applied(t).map(|(c, a)| (c, a.to_vec())) else { return };
        if !self.is_scala_class(tycon) || has_lambda_param(self.u, t) {
            return;
        }
        let args = args.filter(|a| a.len() == arg_types.len());
        let at = |i: usize| match (base, args.and_then(|a| a[i])) {
            (Some(base), Some(o)) => Span::new(base + o, base + o, base + o),
            _ => Span::NONE,
        };
        let arg_spans: Vec<Span> = (0..arg_types.len()).map(at).collect();
        let app = Application {
            tpe: t,
            tycon,
            args: &arg_types,
            arg_spans: &arg_spans,
            span: Span::NONE,
            recs: &[],
        };
        self.check_application(&app, false, None);
    }

    /// Whether `tycon` is a class not defined in Java.
    fn is_scala_class(&mut self, tycon: TypeId) -> bool {
        let class: Option<SymbolId> = self.u.class_symbol(tycon);
        class.is_some_and(|c| !self.u.is_java_defined(c))
    }
}
