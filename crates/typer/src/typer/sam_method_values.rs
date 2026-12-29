// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//! Method references eta-expanded against a single abstract method type (dotty's `adaptNoArgs`).

use super::{Refusal, Typer};
use crate::tpd::TNodeId;
use tasty::TypeId;

impl Typer<'_> {
    /// Whether the parameters of a method of `n` parameters eta-expanded against `pt` take their
    /// types from it: it is a single abstract method type of as many parameters, or of one, whose
    /// tuple they then take (`untupled_function`), or a union with such a type or function type, as
    /// `S | Null`, or a type variable below one. With the parent of `pt` if its class is not
    /// `@FunctionalInterface`, none for a JDK interface of one parameter not known to be; `Err` for
    /// one of `n` parameters.
    pub fn sam_method_value(&mut self, pt: TypeId, n: usize) -> Result<(bool, Option<TypeId>), Refusal> {
        let outside = Refusal::gap("method value of a single abstract method type");
        let (pt, upper) = (self.zonk(pt), self.var_upper(pt));
        let Some(function) = self.function_type_in(upper) else { return Ok((false, None)) };
        let arities = if n > 1 { vec![n, 1] } else { vec![n] };
        if arities.iter().any(|&n| self.function_parts(function, n).is_some()) {
            return Ok((true, None));
        }
        let mut sam = None;
        for n in arities {
            sam = sam.or(self.sam_parts(function, n, true).map_err(|_| outside)?);
        }
        let (Some(sam), Some(class)) = (sam, self.u.class_symbol(function)) else { return Ok((false, None)) };
        if self.u.class_symbol(pt) != Some(class) {
            return Ok((true, None));
        }
        let java = self.is_java_class_name(class);
        if java && !super::java_classes::is_functional_interface(&self.u.full_name(class)) {
            return if sam.params.len() == n { Err(outside) } else { Ok((true, None)) };
        }
        let annotated = self.u.has_recorded_annotation(class, crate::defn::FUNCTIONAL_INTERFACE);
        Ok((true, (!java && !annotated).then_some(sam.parent)))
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
