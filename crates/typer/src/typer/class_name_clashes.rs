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
use syntax::diag::{Message, MessageId};
use tasty::SymbolId;

/// dotty's `ClassAndCompanionNameClashID`.
const CLASS_AND_COMPANION_NAME_CLASH: u16 = 96;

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
            let id = MessageId { code: CLASS_AND_COMPANION_NAME_CLASH, kind: "Naming", explained: true };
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
}

/// `name` without the suffix of a module class.
fn stripped(name: &str) -> &str {
    tasty::module_name(name).unwrap_or(name)
}
