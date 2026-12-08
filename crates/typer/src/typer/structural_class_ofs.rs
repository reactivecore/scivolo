// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Dynamic.scala
//! The `classOf` arguments of a structural `applyDynamic` call (dotty's `addClassOfs`, `classOfs`).

use super::Typer;
use super::implicits::translucent;
use crate::tpd::{TNodeId, Tree as T};
use names::nme;
use syntax::ast::NodeId;
use tasty::defn::PrimitiveClass;
use tasty::{Binding, Erased, SymbolId, TypeId};

impl Typer<'_> {
    /// Whether the `applyDynamic` of `qual_tpe` takes the parameter classes after the name,
    /// `(name: String, paramClasses: Class[?]*)` (dotty's `addClassOfs`).
    pub fn takes_class_ofs(&mut self, qual_tpe: TypeId) -> bool {
        let class = self.resolve_full_name("java.lang.Class", true);
        let members = self.type_members(qual_tpe, nme::APPLY_DYNAMIC);
        members.into_iter().any(|m| {
            let info = self.u.member_info(qual_tpe, m);
            let Some(Binding { params: &[_, (_, p)], .. }) = self.u.method(info) else { return false };
            self.repeated_elem(p).is_some_and(|e| self.u.class_symbol(e) == class)
        })
    }

    /// The untyped `classOf[C]` of the erased classes of parameter types `params` of structural
    /// method `f`, opaque types as their right-hand sides (dotty's `classOfs`); `None` for an array or
    /// value class, also behind an opaque type.
    pub fn class_ofs(&mut self, f: TNodeId, params: &[TypeId]) -> Option<Vec<NodeId>> {
        let value_class = |t: &mut Self, p| {
            let p = translucent(t, p);
            t.is_value_class_type(p)
        };
        if params.iter().any(|&p| value_class(self, p)) {
            return None;
        }
        let arity = params.len();
        let class_class = self.resolve_full_name("java.lang.Class", true)?;
        let (erased, _) = self.u.erased_method_type(self.tpd.tpe(f));
        let classes: Option<Vec<SymbolId>> = erased.iter().map(|e| self.erased_param_class(e)).collect();
        let classes = classes.filter(|c| c.len() == arity)?;

        let at = self.tpd.span(f).end_pos();
        let mut elems = Vec::new();
        for class in classes {
            let erased = crate::defn::type_ref(self.u, class);
            let tpe = crate::defn::applied(self.u, class_class, vec![erased]);
            let literal = self.tpd.node(T::ClassLiteral { tpe: erased }, at, Some(tpe), None);
            elems.push(self.spliced(literal));
        }
        Some(elems)
    }

    /// The class of erased parameter type `e`; `None` for an array or a value class.
    fn erased_param_class(&mut self, e: &Erased) -> Option<SymbolId> {
        let class = match e {
            Erased::Prim(p) => {
                self.resolve_full_name(&format!("scala.{}", PrimitiveClass::of_letter(*p)?.name), true)?
            }
            Erased::Class(name) => self.u.class_of_binary_name(name)?,
            Erased::Nothing => self.u.defn().nothing,
            Erased::Null => self.u.defn().null,
            Erased::Unit | Erased::Array(_) | Erased::Value(..) => return None,
        };
        (self.u.underlying(class).is_none()).then_some(class)
    }

    /// Marks the element type of the `classOf` sequence of `applyDynamic` call `call` written,
    /// as dotty's `addClassOfs` gives it.
    pub fn written_class_ofs(&mut self, call: TNodeId) {
        let mut f = call;
        while let T::Apply { fun, args } = *self.tpd.tree(f) {
            if let [_, seq] = *self.tpd.items(args)
                && let T::Typed { expr, .. } = *self.tpd.tree(seq)
                && let T::SeqLiteral { elemtpt, .. } = *self.tpd.tree(expr)
                && !matches!(self.tpd.tree(fun), T::Apply { .. })
            {
                self.tpd.get_mut(elemtpt).tree = T::TypeTree { inferred: false };
            }
            f = fun;
        }
    }
}
