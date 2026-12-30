// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//! Method references eta-expanded against a single abstract method type (dotty's `adaptNoArgs`).

use super::{Refusal, Typer};
use crate::tpd::TNodeId;
use tasty::TypeId;

impl Typer<'_> {
    /// Whether the parameters of a method eta-expanded against `pt` take their types from it: it is
    /// a single abstract method type, whose method takes as many parameters, one tuple of them
    /// (`untupled_function`) or else is refused as dotty does, or a union with such a type or
    /// function type, as `S | Null`, or a type variable below one. With the parent of `pt` if its
    /// class is not `@FunctionalInterface`.
    pub fn sam_method_value(&mut self, pt: TypeId) -> Result<(bool, Option<TypeId>), Refusal> {
        let (pt, upper) = (self.zonk(pt), self.var_upper(pt));
        let Some(function) = self.function_type_in(upper) else { return Ok((false, None)) };
        if self.types().is_function_type(function) {
            return Ok((true, None));
        }

        let outside = Refusal::gap("method value of a single abstract method type");
        let Some(sam) = self.sam_type(function).map_err(|_| outside)?.filter(|sam| sam.fits) else {
            return Ok((false, None));
        };
        let dealiased = self.u.dealias(pt);
        let (unrefined, _) = self.u.without_refinements(dealiased);
        let class = self.u.class_symbol(unrefined).filter(|&c| !self.is_functional_interface(c));
        Ok((true, class.map(|_| sam.parent)))
    }

    /// Warns that method reference `tree` is eta-expanded to `parent`, of a class not
    /// `@FunctionalInterface`.
    pub fn warn_not_functional_interface(&mut self, tree: TNodeId, parent: TypeId) {
        let name = self
            .tpd
            .sym(self.tpd.meth_part(tree))
            .map_or_else(String::new, |s| self.u.symbol(s).name.clone());
        let name = if self.is_proxy_apply(tree) { names::nme::APPLY.to_owned() } else { name };
        let parent = self.zonk(parent);
        let parent = self.u.show_user(parent);
        let msg = format!(
            "method {name} is eta-expanded even though {parent} does not have the @FunctionalInterface annotation."
        );
        let span = self.tpd.span(tree);
        self.diags.warning_at(span.start(), span.end(), span.point(), msg);
    }
}
