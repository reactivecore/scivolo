// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/backend/sjs/JSCodeGen.scala
//! The JS class values of nested JS classes (dotty's `genJSPrimitive` of `CREATE_INNER_JS_CLASS`
//! and `CREATE_LOCAL_JS_CLASS`, `genCaptureValuesFromFakeNewInstance`).

use super::{Gen, unsupported};
use lower::Result;
use names::nme;
use sjsir::{Position, Tree, TreeKind};
use syntax::ast::Span;
use tasty::SymbolId;
use typer::tpd::{TNodeId, Tree as T};

impl Gen<'_, '_> {
    /// Generates `runtime.createInnerJSClass(classOf[C], superClass)` or
    /// `runtime.createLocalJSClass(classOf[C], superClass, fakeNews)` of arguments `args`: the JS
    /// class value of nested class `C` capturing its super class, then, of an inner class, `this`
    /// once per constructor taking an outer instance, of a local one the captured values each
    /// fake `new` passes.
    pub fn gen_create_js_class(&mut self, args: &[TNodeId], (at, pos): (Span, Position)) -> Result<Tree> {
        let T::ClassLiteral { tpe } = *self.l.tpd.tree(args[0]) else {
            return unsupported(at, "the creation of a JS class of other than a class literal on Scala.js");
        };
        let class = self.l.u.class_symbol(tpe).expect("a nested JS class");
        let mut capture_values = vec![self.gen_expr(args[1])?];
        match args.get(2) {
            None => {
                for ctor in self.l.u.decls_named(class, nme::CONSTRUCTOR) {
                    if !self.l.u.erased_method(ctor).0.is_empty() {
                        capture_values.push(self.gen_this(pos.clone()));
                    }
                }
            }
            Some(&fakes) => {
                let T::SeqLiteral { elems, .. } = *self.l.tpd.tree(self.l.tpd.strip_typed(fakes)) else {
                    return unsupported(at, "the creation of a local JS class without fake news on Scala.js");
                };
                for fake in self.l.tpd.items(elems).to_vec() {
                    capture_values.extend(self.fake_new_captures(fake, at)?);
                }
            }
        }
        let class_name = self.class_name(class)?;
        Ok(Tree::new(TreeKind::CreateJsClass { class_name, capture_values }, pos))
    }

    /// Generates the captured values fake `new` `fake` passes (dotty's
    /// `genCaptureValuesFromFakeNewInstance`).
    fn fake_new_captures(&mut self, fake: TNodeId, at: Span) -> Result<Vec<Tree>> {
        let fake = self.l.tpd.strip_typed(fake);
        let T::Apply { fun, args } = *self.l.tpd.tree(fake) else {
            return unsupported(at, "a fake new of a local JS class other than a call on Scala.js");
        };
        let ctor = self.l.tpd.sym(fun).expect("a constructor");
        let captures = self.capture_args(ctor);
        let mut out = Vec::new();
        for (i, a) in self.l.tpd.items(args).to_vec().into_iter().enumerate() {
            if captures.get(i).copied().unwrap_or(false) {
                out.push(self.gen_expr(a)?);
            }
        }
        Ok(out)
    }

    /// Tells for each parameter of constructor `ctor` of a nested JS class whether it is a class
    /// capture: the outer instance and the captured values, which lead its parameters.
    pub fn capture_args(&mut self, ctor: SymbolId) -> Vec<bool> {
        let info = self.l.u.info(ctor);
        let names: Vec<_> = self.l.u.method_clauses(info).into_iter().flat_map(|(_, ps)| ps).collect();
        let outer = names.iter().filter(|&&(n, _)| self.l.u.name(n) == nme::OUTER).count();
        let leading = outer + self.l.captured_param_count(ctor);
        (0..names.len()).map(|i| i < leading).collect()
    }
}
