// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/sjs/PrepJSInterop.scala
//! The internal annotations dotty's `PrepJSInterop` gives JS types and their members before
//! the TASTy is pickled, which tell a reader of the TASTy what is JS.

use super::Typer;
use crate::defn::type_ref;
use crate::tpd::{TNodeId, Tree as T};
use names::{name_kinds, nme};
use syntax::ast::Span;
use tasty::defn::{EXPOSED_JS_MEMBER, JS_ANY, JS_NATIVE, JS_OPTIONAL, JS_TYPE};
use tasty::tags::{PROTECTED, SYNTHETIC};
use tasty::{Kind, SymbolId};

impl Typer<'_> {
    /// Annotates, on Scala.js, the definitions of typed source files `files` as dotty's
    /// `PrepJSInterop` does: each class, trait and object extending `js.Any` `@JSType`
    /// (`transformJSClassDef`); each member of a non-native one that is not local, synthetic,
    /// private, a constructor or a default getter `@ExposedJSMember` (`markExposedIfRequired`),
    /// and each concrete one of a non-native JS trait then `@JSOptional`
    /// (`transformValOrDefDefInJSType`). Each comes first among the definition's annotations.
    pub fn js_internal_annotations(&mut self, files: &[TNodeId]) {
        if !self.u.modes.scala_js {
            return;
        }
        let js_any = self.u.class_ref(JS_ANY);
        let Some(js_any) = self.u.sym_of(js_any) else { return };
        for &f in files {
            self.annotate_js(f, None, js_any);
        }
    }

    /// Annotates the definitions in tree `t`, inside non-native JS class or trait `js_owner` if
    /// set.
    fn annotate_js(&mut self, t: TNodeId, mut js_owner: Option<SymbolId>, js_any: SymbolId) {
        let sym = self.tpd.sym(t);
        match (self.tpd.tree(t), sym) {
            (T::TypeDef { .. }, Some(s)) if self.u.is_class(s) => {
                let js = self.u.derives_from(s, js_any);
                if js {
                    self.add_internal_annotation(s, JS_TYPE, t);
                }
                js_owner = (js && !self.u.is_annotated(s, JS_NATIVE)).then_some(s);
            }
            (T::ValDef { .. } | T::DefDef { .. }, Some(s)) if js_owner.is_some() => {
                if self.is_exposed(s) {
                    self.add_internal_annotation(s, EXPOSED_JS_MEMBER, t);
                }
                let concrete = !self.u.is_deferred(s) && self.u.symbol(s).name != nme::CONSTRUCTOR;
                let owner = self.u.symbol(s).owner;
                if concrete && owner == js_owner && js_owner.is_some_and(|o| self.u.is_trait(o)) {
                    self.add_internal_annotation(s, JS_OPTIONAL, t);
                }
            }
            _ => {}
        }

        for c in self.tpd.children(t).to_vec() {
            self.annotate_js(c, js_owner, js_any);
        }
    }

    /// Whether member `s` of a non-native JS type is seen from JS (dotty's
    /// `markExposedIfRequired`).
    fn is_exposed(&mut self, s: SymbolId) -> bool {
        let symbol = self.u.symbol(s);
        let term = matches!(symbol.kind, Kind::Val | Kind::Def);
        let special = symbol.name == nme::CONSTRUCTOR || symbol.name.contains(name_kinds::DEFAULT_GETTER);
        let (flags, private) = (symbol.flags, symbol.is_private());
        let qualified_private = !flags.has(PROTECTED) && self.u.access_qualifier(s).is_some();
        term && !self.u.is_local(s) && !flags.has(SYNTHETIC) && !special && !private && !qualified_private
    }

    /// Puts `new class()` first among the annotations of `s`, defined by `def`, at its span.
    fn add_internal_annotation(&mut self, s: SymbolId, class: &str, def: TNodeId) {
        let class = self.u.class_ref(class);
        let Some(class) = self.u.class_symbol(class) else { return };
        let Some(&ctor) = self.u.decls_named(class, nme::CONSTRUCTOR).first() else { return };
        let span = self.tpd.span(def);
        let at = if span.exists() { Span::at(span.point()) } else { span };
        let tpe = type_ref(self.u, class);
        let tpt = self.type_tree(tpe, at, false);
        let new = self.tpd.node(T::New { tpt }, Span::NONE, Some(tpe), None);
        let select = self.build().select(new, ctor, Span::NONE);
        let annot = self.build().apply(select, &[], tpe, Span::NONE);
        self.syms.annotations.entry(s).or_default().insert(0, annot);
        self.tpd.annotate_internal(s, annot);
        self.u.annotate(s, class);
    }
}
