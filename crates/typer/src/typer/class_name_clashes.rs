// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/RefChecks.scala
//   compiler/src/dotty/tools/dotc/reporting/messages.scala
//   compiler/src/dotty/tools/backend/jvm/PostProcessor.scala
//! Classes whose names clash: member classes or objects of the same name in a class and its
//! companion object (dotty's `checkCompanionNameClashes`), the proxy class of an `@main` method
//! and the class of an object's static forwarders.

use super::Typer;
use names::nme;
use syntax::ast::Span;
use syntax::diag::{ErrorMessageId, Message, MessageId};
use tasty::{Kind, SymbolId, Universe};

impl Typer<'_> {
    /// Reports dotty's `ClassAndCompanionNameClash` at `span` for member class or object `cls` of
    /// a class whose companion object has a member class or object of the same name, as
    /// `class Test { class Foo }` beside `object Test { object Foo }`.
    pub fn check_companion_name_clashes(&mut self, cls: SymbolId, span: Span) {
        let Some(owner) = self.u.symbol(cls).owner else { return };
        if !self.u.is_class(owner) || self.u.is_module_class(owner) {
            return;
        }
        let Some(module) = self.u.companion_module(owner) else { return };
        let Some(linked) = self.u.module_class(module) else { return };
        let name = stripped(&self.u.symbol(cls).name).to_owned();
        let decls = self.u.symbol(linked).decls.clone();
        let clashes =
            decls.iter().filter(|&&d| self.u.is_class(d) && stripped(&self.u.symbol(d).name) == name);
        for _ in 0..clashes.count() {
            let text = format!(
                "Name clash: both {} and its companion object defines {name}",
                self.syms.described(self.u, owner)
            );
            let id = MessageId {
                code: ErrorMessageId::ClassAndCompanionNameClash,
                kind: "Naming",
                explained: true,
            };
            self.error_at(span, Message { text, id: Some(id) });
        }
    }

    /// Reports dotty's error that two classes overwrite one another at `span`, the annotation of
    /// `@main` method `main`, if package `pkg` has an object of this run named like `main` without
    /// a companion class: its class of static forwarders has the name of the method's proxy
    /// class, as for `object foo { @main def foo(x: Int) = () }` (dotty's
    /// `PostProcessor.warnCaseInsensitiveOverwrite`, there reported when the classes are written).
    pub fn check_proxy_overwrite(&mut self, main: SymbolId, span: Span, pkg: SymbolId) {
        let name = self.u.symbol(main).name.clone();
        let objects = self.u.decls_named(pkg, name.as_str());
        let clashes = objects.into_iter().any(|o| {
            let class = self.u.is_module(o).then(|| self.u.module_class(o)).flatten();
            class.is_some_and(|c| self.syms.is_script(c) && self.u.companion_class(c).is_none())
        });
        if !clashes {
            return;
        }
        let full = match self.u.full_name(pkg).as_str() {
            "" | nme::EMPTY_PACKAGE | nme::ROOT => name,
            p => format!("{p}.{name}"),
        };
        self.error_at(span, format!("{full} and {full} produce classes that overwrite one another"));
    }

    /// Reports dotty's error that two classes overwrite one another at `span` of member class
    /// `cls` if it is the last entered of the classes of this run with its binary name, as
    /// `class P$X` beside `object P { class X }` in one package (dotty's
    /// `PostProcessor.warnCaseInsensitiveOverwrite`, there reported when the classes are written).
    pub fn check_binary_name_clash(&mut self, cls: SymbolId, span: Span) {
        let mut owners = std::iter::successors(self.u.symbol(cls).owner, |&o| self.u.symbol(o).owner);
        if owners.any(|o| !matches!(self.u.symbol(o).kind, Kind::Class | Kind::Package)) {
            return;
        }

        let name = self.u.expanded_binary_name(cls);
        let mut named = Vec::new();
        classes_named(self.u, self.enclosing_package(cls), &name, &mut named);
        let s = self.u.symbol(cls);
        let clashes: Vec<_> = named
            .into_iter()
            .filter(|&c| {
                let o = self.u.symbol(c);
                c != cls && self.syms.is_script(c) && (o.owner != s.owner || o.name != s.name)
            })
            .collect();
        if clashes.is_empty() || clashes.iter().any(|c| c.0 > cls.0) {
            return;
        }
        let name = self.u.binary_name(cls);
        self.error_at(span, format!("{name} and {name} produce classes that overwrite one another"));
    }
}

/// Collects the classes declared in `owner` or its member classes whose binary name before
/// `compactify` is `name`.
fn classes_named(u: &Universe, owner: SymbolId, name: &str, out: &mut Vec<SymbolId>) {
    for &d in &u.symbol(owner).decls {
        let sym = u.symbol(d);
        if sym.kind != Kind::Class
            || sym.target.is_none() && !name.contains(stripped(&tasty::encode(&sym.name)))
        {
            continue;
        }
        let binary = u.expanded_binary_name(d);
        if binary == name {
            out.push(d);
        } else if name.starts_with(binary.trim_end_matches('$')) {
            classes_named(u, d, name, out);
        }
    }
}

/// `name` without the suffix of a module class.
fn stripped(name: &str) -> &str {
    tasty::module_name(name).unwrap_or(name)
}
