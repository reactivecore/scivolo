// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/reporting/messages.scala
//! The typer's error messages, as dotty's `reporting/messages.scala` words them.

use syntax::diag::ErrorMessageId::{self, *};
use syntax::diag::{Message, MessageId};

/// The text after which dotty's message lists what it explains (`Seen.explanations`).
pub const WHERE: &str = "where:    ";

/// Creates the message `text` of dotty's error `code`, labelled `kind`, with a longer explanation
/// if `explained`.
pub fn message(code: ErrorMessageId, kind: &'static str, explained: bool, text: String) -> Message {
    Message { text, id: Some(MessageId { code, kind, explained }) }
}

/// `AnonymousFunctionMissingParamType` for parameter `param` of a function written by hand, with
/// nothing inferred and `expected` the expected type of the function, if any.
pub fn missing_parameter_type(param: &str, expected: Option<&str>) -> Message {
    let expected = expected
        .map_or(String::new(), |e| format!("\nExpected type for the whole anonymous function:\n  {e}"));
    let text =
        format!("Missing parameter type\n\nI could not infer the type of the parameter {param}{expected}");
    message(AnonymousFunctionMissingParamType, "Type", false, text)
}

/// `WrongNumberOfParameters` for a function written by hand where one of `expected` parameters is
/// expected.
pub fn wrong_number_of_parameters(expected: usize) -> Message {
    let text = format!("Wrong number of parameters, expected: {expected}");
    message(WrongNumberOfParameters, "Syntax", true, text)
}

/// `MissingIdent` for identifier `name`, a type if `is_type`, followed by `hint`.
pub fn not_found(name: &str, is_type: bool, hint: &str) -> Message {
    let kind = if is_type { "type " } else { "" };
    message(MissingIdent, "Not Found", true, format!("Not found: {kind}{name}{hint}"))
}

/// `MissingIdent` for identifier `name`, a type if `is_type`, where only a binding of the other
/// kind has that name, an object if `module`.
pub fn wrong_kind(name: &str, is_type: bool, module: bool) -> Message {
    let text = match is_type {
        true if module => format!("Expected a type, but found a term: {name} - did you mean {name}.type?"),
        true => format!("Expected a type, but found a term: {name}"),
        false => format!("Expected a term, but found a type: {name}"),
    };
    message(MissingIdent, "Not Found", true, text)
}

/// `TypeMismatch` of a tree of the type shown as `found` with the type shown as `required`, with
/// no note and no addendum.
pub fn type_mismatch(found: &str, required: &str) -> Message {
    message(TypeMismatch, "Type Mismatch", true, format!("Found:    {found}\nRequired: {required}"))
}

/// Builds the note of a `TypeMismatch` that no implicit conversion was searched to the type shown
/// as `target` (dotty's `TooUnspecific`), as for `val n: Int = null`.
pub fn too_unspecific_note(target: &str) -> String {
    format!(
        "\nNote that implicit conversions were not tried because the result of an implicit conversion\nmust be more specific than {target}"
    )
}

/// `DoesNotConformToBound` for a type argument shown as `arg` outside its `which` bound, `upper`
/// or `lower`, shown as `bound`.
pub fn does_not_conform_to_bound(arg: &str, which: &str, bound: &str) -> Message {
    message(
        DoesNotConformToBound,
        "Type Mismatch",
        true,
        format!("Type argument {arg} does not conform to {which} bound {bound}"),
    )
}

/// `DoesNotConformToBound` for a wildcard type argument shown as `arg` whose bounds do not overlap
/// its `which` bound, `upper` or `lower`, shown as `bound`.
pub fn does_not_overlap_bound(arg: &str, which: &str, bound: &str) -> Message {
    message(
        DoesNotConformToBound,
        "Type Mismatch",
        true,
        format!("Type argument {arg} does not overlap with {which} bound {bound}"),
    )
}

/// `UnreducibleApplication` for the higher-kinded type shown as `tycon` applied to wildcards.
pub fn unreducible_application(tycon: &str) -> Message {
    let text = format!("unreducible application of higher-kinded type {tycon} to wildcard arguments");
    message(UnreducibleApplication, "Type", true, text)
}

/// `DoesNotConformToSelfType` of "illegal inheritance" for class `class` of self type `own` and
/// parent `parent` of self type `other`, all shown with their kinds where a symbol.
pub fn illegal_self_inheritance(own: &str, class: &str, other: &str, parent: &str) -> Message {
    let text = format!(
        "illegal inheritance: self type {own} of {class} does not conform to self type {other}\nof parent {parent}"
    );
    message(DoesNotConformToSelfType, "Type Mismatch", true, text)
}

/// `ForwardReferenceExtendsOverDefinition` for a reference to `referred` defined on line
/// `referred_line` that extends over the definition of `value` on line `value_line`; no
/// `referred_line` if `value` refers to itself.
pub fn forward_reference(
    referred: &str,
    referred_line: Option<usize>,
    value: &str,
    value_line: usize,
) -> Message {
    let referred = match referred_line {
        Some(line) => format!("{referred} (defined on line {line})"),
        None => referred.to_owned(),
    };
    let text = format!(
        "forward reference to {referred} extends over the definition of {value} (on line {value_line})"
    );
    message(ForwardReferenceExtendsOverDefinition, "Reference", true, text)
}

/// `CannotExtendJavaEnum` for a class shown with its kind as `class`, e.g. `class E`.
pub fn cannot_extend_java_enum(class: &str) -> Message {
    message(
        CannotExtendJavaEnum,
        "Syntax",
        false,
        format!("{class} cannot extend java.lang.Enum: only enums defined with the enum syntax can"),
    )
}

/// `MissingImplicitArgument` for `CanEqual` of the types shown as `l` and `r`, worded by its
/// `implicitNotFound` annotation.
pub fn cannot_compare(l: &str, r: &str) -> Message {
    message(
        MissingImplicitArgument,
        "Type",
        false,
        format!("Values of types {l} and {r} cannot be compared with == or !="),
    )
}

/// `ImplicitSearchTooLargeWarning` for a search that tried `limit` candidates for `root`, the
/// outermost candidate and the type it was tried for.
pub fn implicit_search_too_large(limit: u32, root: &str) -> Message {
    let text = format!(
        "Implicit search problem too large.\n\
         an implicit search was terminated with failure after trying {limit} expressions.\n\
         The root candidate for the search was:\n\n  {root}\n\n\
         You can change the behavior by setting the `-Ximplicit-search-limit` value.\n\
         Smaller values cause the search to fail faster.\n\
         Larger values might make a very large search problem succeed.\n"
    );
    message(ImplicitSearchTooLarge, "Type", true, text)
}

/// `MissingImplicitArgument` with the text `text`.
pub fn missing_implicit(text: String) -> Message {
    message(MissingImplicitArgument, "Type", false, text)
}

/// `NotConstant` for `constValue` of the type shown as `tpe`.
pub fn not_constant(tpe: &str) -> Message {
    message(NotConstant, "Type", false, format!("{tpe} is not a constant type; cannot take constValue"))
}

/// The text of `MissingImplicitArgument` for candidates `a` and `b`, shown with location, both of
/// the type shown as `tpe`, searched for `place`, with no `implicitAmbiguous` message.
pub fn ambiguous_givens(a: &str, b: &str, tpe: &str, place: &str) -> String {
    format!("Ambiguous given instances: both {a} and {b} match type {tpe} of {place}")
}

/// `DuplicateBind` for pattern variable `name`.
pub fn duplicate_bind(name: &str) -> Message {
    message(DuplicateBind, "Naming", true, format!("duplicate pattern variable: {name}"))
}

/// `NoMatchingOverload` for the alternatives of `method`, shown with location, of types `types`,
/// none of which matches `unmatched`: `arguments (1)` or `expected type Int => Int`.
pub fn no_matching_overload(method: &str, types: &[String], unmatched: &str) -> Message {
    let types: String = types.iter().map(|t| format!("\n {t}")).collect();
    let text =
        format!("None of the overloaded alternatives of {method} with types{types}\nmatch {unmatched}");
    message(NoMatchingOverload, "Type", false, text)
}

/// `AmbiguousOverload` for the alternatives of `method`, shown with location, of types `types`,
/// which all match `args`.
pub fn ambiguous_overload(method: &str, types: &[String], args: &str) -> Message {
    let all = if types.len() == 2 { "both" } else { "all" };
    let types: String = types.iter().map(|t| format!("\n {t}")).collect();
    let text = format!(
        "Ambiguous overload. The overloaded alternatives of {method} with types{types}\n{all} match arguments {args}"
    );
    message(AmbiguousOverload, "Reference", true, text)
}

/// `CannotHaveSameNameAs` for type member `sym` named as class `cls` of the self type, both shown
/// by kind and name, `cls` with location, and `self_name` the name of the self.
pub fn cannot_have_same_name_in_self(sym: &str, cls: &str, self_name: &str) -> Message {
    let kind = |shown: &str| shown.split(' ').next().unwrap_or_default().to_owned();
    let (sym_kind, cls_kind) = (kind(sym), kind(cls));
    let text = format!(
        "{sym} cannot have the same name as {cls} -- cannot define {sym_kind} member with the same name as a \
         {cls_kind} member in self reference {self_name}.\n(Note: this can be resolved by using another name)\n"
    );
    message(CannotHaveSameNameAs, "Naming", false, text)
}

/// `WrongNumberOfTypeArgs` for type constructor `tycon` of type parameters `expected` applied to
/// type arguments `actual`.
pub fn wrong_number_of_type_args(tycon: &str, expected: &[String], actual: &[String]) -> Message {
    let prefix = if actual.len() > expected.len() { "Too many" } else { "Not enough" };
    let (expected, actual) = (expected.join(", "), actual.join(", "));
    let text = format!(
        "{prefix} type arguments for {tycon}[{expected}]\nexpected: [{expected}]\nactual:   [{actual}]"
    );
    message(WrongNumberOfTypeArgs, "Syntax", true, text)
}

/// `MissingTypeParameterFor` for the type constructor shown as `tycon`, used as a type.
pub fn missing_type_parameter(tycon: &str) -> Message {
    message(MissingTypeParameterFor, "Syntax", false, format!("Missing type parameter for {tycon}"))
}

/// `MissingTypeParameterInTypeApp` for the type constructor shown as `tycon`, the argument of a
/// type application.
pub fn missing_type_parameter_in_type_app(tycon: &str) -> Message {
    message(MissingTypeParameterInTypeApp, "Type", false, format!("Missing type parameter for {tycon}"))
}

/// The error of a type argument shown as `arg` of another kind than its type parameter, whose
/// bounds are shown as `bounds` where known.
pub fn wrong_kind_of_type_arg(arg: &str, bounds: Option<&str>) -> Message {
    let bounds = bounds.map(|b| format!(" {b}")).unwrap_or_default();
    format!("Type argument {arg} does not have the same kind as its bound{bounds}").into()
}

/// `TypeDoesNotTakeParameters` for the type shown as `tpe`, not an F-bounded type parameter.
pub fn type_does_not_take_parameters(tpe: &str) -> Message {
    message(TypeDoesNotTakeParameters, "Type", true, format!("{tpe} does not take type parameters"))
}

/// `MethodDoesNotTakeParameters` for a reference to `what`, shown with location, applied before
/// if `more`.
pub fn does_not_take_parameters(what: &str, more: bool) -> Message {
    let more = if more { " more" } else { "" };
    message(MethodDoesNotTakeParameters, "Type", true, format!("{what} does not take{more} parameters"))
}

/// `MissingEmptyArgumentList` for method `what`, shown with location.
pub fn missing_empty_argument_list(what: &str) -> Message {
    message(MissingEmptyArgumentList, "Syntax", true, format!("{what} must be called with () argument"))
}

/// `MissingArgumentList` for method `what`, shown with location.
pub fn missing_argument_list(what: &str) -> Message {
    message(MissingArgumentList, "Type", true, format!("missing argument list for {what}"))
}

/// `ReassignmentToVal` for `name`, where a `Boolean` is expected if `boolean`.
pub fn reassignment_to_val(name: &str, boolean: bool) -> Message {
    let note = if boolean { ". Maybe you meant to write an equality test using `==`?" } else { "" };
    message(ReassignmentToVal, "Type", true, format!("Reassignment to val {name}{note}"))
}

/// `CantInstantiateAbstractClassOrTrait` for class `name`, a trait if `is_trait`.
pub fn cannot_instantiate(name: &str, is_trait: bool) -> Message {
    let what = if is_trait { "a trait" } else { "abstract" };
    message(
        CantInstantiateAbstractClassOrTrait,
        "Type",
        true,
        format!("{name} is {what}; it cannot be instantiated"),
    )
}

/// `NotClassType` for the type shown as `tpe`.
pub fn not_class_type(tpe: &str) -> Message {
    message(NotClassType, "Type", true, format!("{tpe} is not a class type"))
}

/// `OverloadInRefinement` for a refinement whose method overloads a member of its parent.
pub fn overload_in_refinement() -> Message {
    message(
        OverloadInRefinement,
        "Declaration",
        true,
        "Refinements cannot introduce overloaded definitions".into(),
    )
}

/// `StaticOverridingNonStaticMembers` for an `@static` member overriding another.
pub fn static_overriding_non_static() -> Message {
    message(
        StaticOverridingNonStaticMembers,
        "Syntax",
        false,
        "@static members cannot override or implement non-static ones".into(),
    )
}

/// `IllegalUnrollPlacement` for an `@unroll` parameter of a method that cannot be unrolled, with
/// its text.
pub fn illegal_unroll_placement(text: String) -> Message {
    message(IllegalUnrollPlacement, "Declaration", false, text)
}

/// `SymbolIsNotAValue` for a package or Java class shown as `shown`.
pub fn not_a_value(shown: &str) -> Message {
    message(SymbolIsNotAValue, "Type", false, format!("{shown} is not a value"))
}

/// `NotAMember` for member `name`, a type if `is_type`, of a type shown as `site`, empty for the
/// root package, followed by `hint`.
pub fn not_a_member(name: &str, is_type: bool, site: &str, hint: &str) -> Message {
    let kind = if is_type { "type" } else { "value" };
    let site = if site.is_empty() { names::nme::ROOT } else { site };
    message(NotAMember, "Not Found", false, format!("{kind} {name} is not a member of {site}{hint}"))
}

/// `CannotBeAccessed` for the private constructor of class `class`, selected from a path of the
/// type shown as `pre` in the class or object shown as `from`.
pub fn private_constructor(class: &str, pre: &str, from: &str) -> Message {
    let text = format!(
        "constructor {class} cannot be accessed as a member of {pre} from {from}.\n  private constructor {class} can only be accessed from class {class}."
    );
    message(CannotBeAccessed, "Reference", false, text)
}

/// `CannotBeAccessed` for the members that `what_cannot` names with its verb (`value x cannot`),
/// selected from a path of the type shown as `pre` in the class shown as `from`, if any,
/// inaccessible for the reasons `why`.
pub fn cannot_be_accessed(what_cannot: &str, pre: &str, from: Option<&str>, why: &str) -> Message {
    let from = from.map_or(String::new(), |f| format!(" from {f}"));
    let text = format!("{what_cannot} be accessed as a member of {pre}{from}.{why}");
    message(CannotBeAccessed, "Reference", false, text)
}

/// `DoubleDefinition` with its text, `text`.
pub fn double_definition(text: String) -> Message {
    message(DoubleDefinition, "Naming", true, text)
}

/// `NotAPath` for the type shown as `tpe`, used as `usage`, e.g. "type prefix", a reference to
/// inline parameter `inline_param` if any.
pub fn not_a_path(tpe: &str, usage: &str, inline_param: Option<&str>) -> Message {
    let addendum = inline_param.map_or(String::new(), |p| {
        format!(
            "\nInline parameters are not considered immutable paths and cannot be used as\nsingleton types.\n\nHint: Removing the `inline` qualifier from the `{p}` parameter\nmay help resolve this issue."
        )
    });
    let text = format!("{tpe} is not a valid {usage}, since it is not an immutable path{addendum}");
    message(NotAPath, "Type", true, text)
}

/// The hint of dotty's `didYouMean` for the best name `first` and the names of the other bindings
/// at its distance, `alts`, sorted; a type and a term of one name are two bindings.
pub fn did_you_mean(first: &str, alts: &[String]) -> String {
    let mut shown: Vec<&str> = alts.iter().map(String::as_str).take(3).collect();
    shown.dedup();
    match shown.is_empty() {
        true => format!(" - did you mean {first}?"),
        false => format!(" - did you mean {first}? or perhaps {}?", shown.join(" or ")),
    }
}
