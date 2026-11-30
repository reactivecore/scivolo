// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/sjs/PrepJSInterop.scala
//! The checks of `@JSName` annotations (dotty's `checkJSNameAnnots`, `checkJSNameArgument`) and
//! of the compiler's internal annotations.

use super::load_spec_args::{LoadSpecArg, LoadSpecValue, annotations_of};
use super::{JS_NAME, JS_NATIVE, is_js_type};
use crate::Lower;
use crate::symbols::has;
use tasty::SymbolId;
use tasty::defn::{EXPOSED_JS_MEMBER, JS_OPTIONAL, JS_TYPE};
use tasty::tags::{PRIVATE, PROTECTED};

/// The annotations the compiler adds, which user code may not write.
const INTERNAL_ANNOTATIONS: [&str; 3] = [EXPOSED_JS_MEMBER, JS_TYPE, JS_OPTIONAL];
/// dotty's warning on a `@JSName` naming a `js.Symbol` of the annotated member's own JS type.
const SAME_OBJECT: &str = "This symbol is defined in the same object as the annotation's target. This will cause a stackoverflow at runtime";

/// Reports each compiler internal annotation written on definition `s`, at it (dotty's
/// `checkInternalAnnotations`).
pub fn check_internal(l: &mut Lower, s: SymbolId) {
    for (i, annot) in annotations_of(l, s, &INTERNAL_ANNOTATIONS) {
        let message = format!(
            "@{} is for compiler internal use only. Do not use it yourself.",
            INTERNAL_ANNOTATIONS[i]
        );
        l.report_error(annot.span, message);
    }
}

/// Checks the `@JSName` annotations of definition `s`, each error at its annotation: the first
/// only on a public member of a JS type that is not a trait, with a literal string or a static
/// stable `js.Symbol`; no second one. Records the string or `js.Symbol` of the first for the backend, and
/// warns of one defined in the same non-native JS type as `s` (dotty's `checkJSNameArgument`).
pub fn check(l: &mut Lower, s: SymbolId) {
    let annots = annotations_of(l, s, &[JS_NAME]);
    let Some(((_, first), duplicates)) = annots.split_first() else { return };
    let owner = l.u.symbol(s).owner.expect("a definition's owner");
    let in_js_type = !l.u.is_local(s) && l.u.is_class(owner) && is_js_type(l, owner);
    let qualified = l.u.access_qualifier(s).is_some();
    let private = has(l.u, s, PRIVATE) || qualified && !has(l.u, s, PROTECTED);
    if !in_js_type {
        l.report_error(first.span, "@JSName can only be used on members of JS types.");
    } else if l.u.is_trait(s) {
        l.report_error(first.span, "@JSName cannot be used on traits.");
    } else if private {
        l.report_error(first.span, "@JSName cannot be used on private members.");
    } else if let Some(arg) = first.args.first() {
        match &arg.value {
            LoadSpecValue::String(name) => {
                l.js_name_strings.insert(s, name.clone());
            }
            _ if arg.is_string => {
                l.report_error(arg.span, "A String argument to JSName must be a literal string")
            }
            _ if !arg.static_stable => {
                l.report_error(
                    arg.span,
                    "A js.Symbol argument to JSName must be a static, stable identifier",
                );
            }
            _ => symbol_name(l, s, owner, arg),
        }
    }
    for (_, duplicate) in duplicates {
        l.report_error(duplicate.span, "Duplicate @JSName annotation.");
    }
}

/// Records static stable `js.Symbol` `arg` as the JS name of member `s` of JS type `owner`; warns
/// at it where it is a member of `owner` and `owner` is not native.
fn symbol_name(l: &mut Lower, s: SymbolId, owner: SymbolId, arg: &LoadSpecArg) {
    let Some(sym) = arg.sym else { return };
    l.js_name_symbols.insert(s, sym);
    if !l.u.is_annotated(owner, JS_NATIVE) && l.u.symbol(sym).owner == Some(owner) {
        let at = arg.span;
        l.warnings.warning_at(at.start(), at.end(), at.point(), SAME_OBJECT);
    }
}
