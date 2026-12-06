// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Applications.scala

mod seq;

use super::Typer;
use super::extractor_members::{NON_EMPTY_TUPLE, SEQ, get_match, product_selectors};
use super::refusal::Refusal;
use crate::defn::{BOOLEAN, PRODUCT};
use tasty::TypeId;

/// The refusal of a sequence extractor whose result and its `get` are no sequence match.
const SEQ_RESULT_TYPE: Refusal = Refusal::gap("sequence extractor result type");

/// The expected types of the argument patterns of one extractor (dotty's `UnapplyArgs`): for
/// `unapply`, the product selectors of its result, as for `case class C(a: Int, b: String)`,
/// the `get` of an `isEmpty`/`get` result, or those of the `get`'s product selectors, none for a
/// `Boolean` result, the elements of a generic tuple, else a product's selectors, as one tuple
/// for `case E(x, y)` of `case class E(p: (Int, Int))`; for `unapplySeq`, the element type of a
/// sequence, after the product selectors before a last sequence one. Refuses other result types
/// and a number of patterns that matches none of these.
pub struct UnapplyArgs {
    /// The result type of the extractor applied to the scrutinee.
    pub result: TypeId,
    /// The number of patterns.
    pub n: usize,
    /// Whether several patterns may match one tuple type, unless `noAutoTupling` is enabled.
    pub auto_tupling: bool,
}

/// The types of the patterns of a sequence extractor.
pub struct SeqArgs {
    /// The expected type of each pattern.
    pub types: Vec<TypeId>,
    /// How many of them are those of product selectors before the sequence.
    pub leading: usize,
}

impl UnapplyArgs {
    /// Determines the expected types of the patterns of an `unapply` (dotty's
    /// `UnapplyArgs.argTypes`).
    pub fn arg_types(&self, t: &mut Typer<'_>) -> Result<Vec<TypeId>, Refusal> {
        let n = self.n;
        let result = t.strip_named_tuple(self.result);
        let types =
            if n > 0 && t.derives_from_named(result, PRODUCT) && product_selectors(t, result)?.len() == n {
                product_selectors(t, result)?
            } else if let Some(get) = get_match(t, result)? {
                let sels = if n > 1 && !t.derives_from_named(get, SEQ) {
                    let stripped = t.strip_named_tuple(get);
                    product_selectors(t, stripped)?
                } else {
                    Vec::new()
                };
                if sels.len() == n { sels } else { vec![get] }
            } else if t.derives_from_named(result, BOOLEAN) {
                Vec::new()
            } else if t.derives_from_named(result, NON_EMPTY_TUPLE) {
                let widened = t.u.widen(result);
                t.tuple_elements_within(widened, usize::MAX).unwrap_or_default()
            } else if t.derives_from_named(result, PRODUCT) && !product_selectors(t, result)?.is_empty() {
                product_selectors(t, result)?
            } else {
                return Err(Refusal::gap("extractor result type"));
            };

        if types.len() != n && !(self.auto_tupling && auto_tupled(t, &types, n)) {
            return Err(Refusal::gap("wrong number of patterns"));
        }
        Ok(types)
    }

    /// Determines the expected types of the patterns of an `unapplySeq`, against its result or
    /// the result's `get` (dotty's `UnapplyArgs.argTypes` for `unapplySeq`).
    pub fn seq_arg_types(&self, t: &mut Typer<'_>) -> Result<SeqArgs, Refusal> {
        if let Some(args) = self.seq_match(t, self.result)? {
            return Ok(args);
        }
        let get = get_match(t, self.result)?.ok_or(SEQ_RESULT_TYPE)?;
        self.seq_match(t, get)?.ok_or(SEQ_RESULT_TYPE)
    }
}

/// Whether `n` patterns, more than one, match `types` as one tuple pattern: `types` is a single
/// `TupleN` or a `*:` chain of `n` elements, at most 22, as `E(x, y)` against an extractor of
/// `Some[Int *: Int *: EmptyTuple]` (dotty's auto-tupling in `UnapplyArgs.typedPatterns`). Other
/// arities, which dotty rejects, are not.
pub fn auto_tupled(t: &mut Typer<'_>, types: &[TypeId], n: usize) -> bool {
    let &[single] = types else { return false };
    let normal = t.u.normalized(single);
    let tuple = t.normalized_tuple_type(normal);
    let tuple = t.u.dealias(tuple);
    let tuple_n = format!("{}{n}", crate::defn::TUPLE);
    n > 1
        && t.u.applied(tuple).map(|(c, args)| (c, args.len())).is_some_and(|(c, arity)| {
            arity == n && t.u.class_symbol(c).is_some_and(|c| t.u.full_name(c) == tuple_n)
        })
}
