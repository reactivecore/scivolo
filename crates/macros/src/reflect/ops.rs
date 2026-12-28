//! The `quotes.reflect` operations by name: the kinds of their arguments, the `Host` method that
//! runs each and its result.

use super::decode::{
    Args, At, Bits, Compared, Decode, Expr, KnownSym, KnownTy, Name, Num, OptSym, OptTree, Rest, Sym, Tree,
    Ty, TyShape, Units,
};
use super::encode::Encode;
use super::package_values::Seen;
use super::{Answer, Fallible, UNKNOWN};
use crate::host::Host;
use crate::show_code::printed::Printed;
use tasty::{SymbolId, TypeId};
use typer::tpd::TNodeId;
use vm::Reflected;

macro_rules! ops {
    ($($op:literal => $method:ident($($arg:ident: $kind:ty),*) -> $ret:ty;)*) => {
        impl Host {
            /// Runs `quotes.reflect` operation `op` on `args` and `text`.
            pub fn run_reflect(&mut self, op: &str, args: &[i32], text: &[u16]) -> Answer {
                let apart = self.on_type_term_ref(op, args);
                let apart = apart.or_else(|| self.on_term_type_ref(op, args));
                if let Some(answer) = apart.or_else(|| self.on_package_type(op, args)) {
                    return answer;
                }
                let mut args = Args::new(args, text, super::stubs::ANSWERED.contains(&op));
                let mut out = (Vec::new(), None);
                match op {
                    $($op => {
                        $(let $arg = <$kind as Decode>::decode(self, &mut args)?;)*
                        let result: $ret = self.$method($($arg),*);
                        result.put(self, &mut out)?;
                    })*
                    _ => return Err(UNKNOWN),
                }
                Ok(out)
            }
        }
    };
}

ops! {
    // reports
    "error" => error(at: OptTree, message: Name) -> ();
    "errorAt" => error_at(at: At, message: Name) -> Fallible<()>;
    "warning" => warning(at: OptTree, message: Name) -> ();
    "warningAt" => warning_at(at: At, message: Name) -> Fallible<()>;
    // type members
    "typeMembers" => type_members(s: KnownSym) -> Fallible<Vec<SymbolId>>;
    "fieldMembers" => field_members(s: Sym, name: Name) -> Fallible<Vec<Seen>>;
    "isAliasType" => is_alias_type(s: KnownSym) -> bool;
    "requiredModule" => required_module(name: Name) -> Fallible<Seen>;
    // copies
    "copy" => copy(original: Expr, parts: Rest<OptTree>, name: Name) -> Fallible<i32>;
    "copyAs" => copy_as(original: Expr, kind: Num, parts: Rest<OptTree>, name: Name) -> Fallible<i32>;
    // type kinds
    "typeKind" => type_kind(t: TyShape) -> i32;
    "typeParts" => type_parts(t: TyShape) -> Fallible<Vec<TypeId>>;
    "paramNum" => param_num(t: TyShape) -> Fallible<i32>;
    "paramBinder" => param_binder(t: TyShape) -> Fallible<TypeId>;
    "typeOfParts" => type_of_parts(kind: Num, parts: Rest<Ty>, name: Name) -> Fallible<TypeId>;
    "lambdaParts" => lambda_parts(t: TyShape) -> Answer;
    "paramVariances" => param_variances(t: TyShape) -> Fallible<Vec<i32>>;
    // lambda types
    "lambdaBinder" => lambda_binder(kind: Num) -> TypeId;
    "lambdaType" => lambda_type(binder: Ty, types: Rest<Ty>, names: Name) -> Fallible<TypeId>;
    "paramRef" => param_ref(t: Ty, i: Num) -> Fallible<TypeId>;
    "erasedParams" => erased_params(t: Ty) -> Vec<i32>;
    // definitions
    "annotations" => annotations(s: Sym, cls: OptSym) -> Fallible<Vec<TNodeId>>;
    "symbolTree" => symbol_tree(s: Sym) -> Fallible<Option<TNodeId>>;
    "docstring" => docstring(s: Sym) -> Fallible<Option<String>>;
    "classBody" => class_body(t: Tree) -> Fallible<Vec<TNodeId>>;
    "defClauses" => def_clauses(t: Tree) -> Fallible<Vec<i32>>;
    "classParts" => class_parts(t: Tree) -> Answer;
    "copyClass" => copy_class(t: Tree, constr: Tree, self_: OptTree, n: Num, rest: Rest<Tree>, name: Name)
        -> Fallible<TNodeId>;
    "definitions" => set_definitions(defs: Rest<Expr>) -> ();
    // made definitions
    "freshName" => fresh_name(name: Name) -> String;
    "newVal" => new_val(owner: Sym, info: Ty, flags: Bits, name: Name) -> Fallible<SymbolId>;
    "newMethod" => new_method(owner: Sym, info: Ty, flags: Bits, name: Name) -> Fallible<SymbolId>;
    "newTypeAlias" => new_type_alias(owner: Sym, alias: Ty, flags: Bits, name: Name) -> Fallible<SymbolId>;
    "typeDef" => type_def(s: Sym) -> Fallible<TNodeId>;
    "newBind" => new_bind(owner: Sym, info: Ty, flags: Bits, name: Name) -> SymbolId;
    "bind" => bind(s: Sym, pattern: Tree) -> Fallible<TNodeId>;
    "valDef" => val_def(s: Sym, rhs: OptTree) -> Fallible<TNodeId>;
    "defParams" => def_params(s: Sym) -> Fallible<Vec<i32>>;
    "defDef" => def_def(s: Sym, rhs: OptTree) -> Fallible<TNodeId>;
    "closure" => closure(def: Tree) -> Fallible<TNodeId>;
    "etaExpand" => eta_expand(t: Expr, owner: Sym) -> Fallible<i32>;
    "lambdaOf" => lambda_of(t: Tree) -> Vec<TNodeId>;
    "copyDef" => copy_def(original: Tree, tpt: Tree, rhs: OptTree, params: Rest<Tree>, name: Name)
        -> Fallible<TNodeId>;
    // classes
    "newClass" => new_class(owner: Sym, flags: Bits, name: Name) -> Fallible<SymbolId>;
    "newModule" => new_module(owner: Sym, name: Name) -> [SymbolId; 2];
    "classParents" => class_parents(cls: Sym, parents: Rest<KnownTy>) -> Fallible<()>;
    "classConstructor" => class_constructor(cls: Sym, info: Ty) -> Fallible<Vec<i32>>;
    "classSelfType" => class_self_type(cls: Sym, self_type: Ty) -> ();
    "classAnnotations" => class_annotations(cls: Sym, annots: Rest<Tree>) -> Fallible<()>;
    "enterDecls" => enter_decls(cls: Sym, decls: Rest<Sym>) -> Fallible<()>;
    "classDef" => class_def(cls: Sym, n: Num, trees: Rest<Tree>) -> Fallible<TNodeId>;
    "typeIdent" => type_ident(s: Sym) -> Fallible<TNodeId>;
    "applied" => applied(tpt: Tree, args: Rest<Tree>) -> Fallible<TNodeId>;
    "typeBoundsTree" => type_bounds_tree(lo: Tree, hi: Tree) -> TNodeId;
    "this" => seen_this(cls: Seen) -> Fallible<TNodeId>;
    "fieldMember" => field_member(cls: Sym, name: Name) -> Fallible<Option<Seen>>;
    "overridingSymbol" => overriding_symbol(m: Sym, cls: Sym) -> Fallible<Option<SymbolId>>;
    "allOverriddenSymbols" => all_overridden_symbols(m: Sym) -> Fallible<Vec<SymbolId>>;
    "new" => new_(tpt: Tree) -> TNodeId;
    // declarations
    "declared" => declared(s: Sym, what: Name) -> Fallible<Vec<Seen>>;
    "requiredClass" => required_class(name: Name) -> Fallible<SymbolId>;
    "requiredMethod" => required_method(name: Name) -> Fallible<Seen>;
    "requiredPackage" => required_package_value(name: Name) -> Fallible<Seen>;
    "typeMember" => type_member(s: Sym, name: Name) -> Fallible<Option<SymbolId>>;
    // implicits
    "isWhileTyping" => is_while_typing() -> bool;
    "searchExplanation" => search_explanation(k: Num) -> Fallible<String>;
    "macroSettings" => macro_settings() -> String;
    "retainTrees" => retains_trees() -> bool;
    "search" => search(pt: Ty, owner: Num, rest: Rest<Num>) -> Fallible<Vec<i32>>;
    // imports
    "importSelector" => import_selector(bound: OptTree, names: Name) -> TNodeId;
    "import" => import(expr: Tree, selectors: Rest<Tree>) -> TNodeId;
    // type patterns
    "matchType" => match_type(scrutinee: Ty, pattern: Num) -> Fallible<i32>;
    // type reprs
    "showType" => show_type(t: Ty) -> Fallible<String>;
    "showTypeAnsi" => show_type_ansi(t: Ty) -> Fallible<String>;
    "showTypeShort" => show_type_short(t: Ty) -> Fallible<String>;
    "showTypeStructure" => show_type_structure(t: Ty) -> Fallible<Printed>;
    "typeString" => type_string(t: Ty) -> Fallible<Printed>;
    "typeName" => type_name(t: Ty) -> Fallible<String>;
    "appliedTo" => applied_to(tycon: KnownTy, targs: Rest<Ty>) -> Fallible<TypeId>;
    "dealias" => dealias(t: KnownTy) -> TypeId;
    "translucentSuperType" => translucent_super_type(t: Ty) -> Fallible<TypeId>;
    "simplified" => simplified(t: KnownTy) -> Fallible<TypeId>;
    "byName" => by_name(t: Ty) -> TypeId;
    "isSingleton" => is_singleton(t: Ty) -> bool;
    "baseClasses" => base_classes(t: Ty) -> Fallible<Vec<SymbolId>>;
    "memberType" => member_type(t: Ty, s: Sym) -> Fallible<TypeId>;
    "termRef" => term_ref(qual: KnownTy, name: Name) -> Fallible<TypeId>;
    "annotation" => annotation(t: Ty) -> Fallible<TNodeId>;
    "annotatedType" => annotated_type(underlying: Ty, annot: Tree) -> TypeId;
    "symbolRef" => symbol_type_ref(s: Seen) -> Fallible<i32>;
    "symbolTermRef" => symbol_term_ref(s: Seen) -> Fallible<i32>;
    // members
    "primaryConstructor" => primary_constructor(s: KnownSym) -> Option<SymbolId>;
    "paramSymss" => param_symss(s: Sym) -> Fallible<Vec<i32>>;
    "signature" => signature(s: KnownSym) -> Fallible<Reflected>;
    "caseFields" => case_fields(s: KnownSym) -> Vec<SymbolId>;
    "companionClass" => companion_class(s: OptSym) -> Option<SymbolId>;
    "methodMembers" => method_members(s: Sym, name: Name) -> Fallible<Vec<SymbolId>>;
    "children" => children(s: Sym) -> Fallible<Vec<SymbolId>>;
    "symbolPos" => symbol_pos(s: Sym) -> Answer;
    // trees
    "treeKind" => tree_kind(t: Tree) -> i32;
    "treeIdentity" => tree_identity(t: Tree) -> i32;
    "tree" => shape(t: Tree) -> Answer;
    "showTree" => show_tree(t: Tree) -> Fallible<Printed>;
    "showTreeShort" => show_tree_short(t: Tree) -> Fallible<Printed>;
    "showTreeAnsi" => show_tree_ansi(t: Tree) -> Fallible<Printed>;
    "showStructure" => show_structure(t: Tree) -> Fallible<Printed>;
    "treeSymbol" => seen_tree_symbol(t: Tree) -> Fallible<Option<Seen>>;
    "changeOwner" => change_owner(t: Expr, owner: Sym) -> Fallible<i32>;
    "if" => if_(trees: Rest<Tree>) -> Fallible<TNodeId>;
    // terms
    "underlying" => underlying(t: Tree) -> TNodeId;
    "underlyingArgument" => underlying_argument(t: Tree) -> TNodeId;
    "tpe" => tpe_number(t: Tree) -> Fallible<i32>;
    "isExprOf" => is_expr_of(t: Tree, of: Ty) -> Fallible<bool>;
    "typeTree" => type_tree(t: Ty) -> TNodeId;
    "typeTreeOf" => type_tree_of(n: Num) -> Fallible<TNodeId>;
    "asType" => as_type(n: Num) -> Fallible<i32>;
    "typeRepr" => type_repr(n: Num) -> Fallible<i32>;
    "repeated" => repeated(trees: Rest<Tree>) -> Fallible<TNodeId>;
    "ref" => seen_ref(s: Seen) -> Fallible<TNodeId>;
    "closureOf" => closure_of(meth: Tree) -> Fallible<TNodeId>;
    "identRef" => ident_ref(t: Ty) -> Fallible<TNodeId>;
    "selectUnique" => select_unique(qual: Tree, name: Name) -> Fallible<Vec<TNodeId>>;
    "selectOverloaded" => select_overloaded(qual: Tree, n: Num, rest: Rest<Num>, name: Name)
        -> Fallible<TNodeId>;
    "selectOverloadedReturning" =>
        select_overloaded_returning(qual: Tree, n: Num, to: Ty, rest: Rest<Num>, name: Name) -> Fallible<TNodeId>;
    "select" => select(qual: Tree, s: Sym) -> Fallible<TNodeId>;
    "appliedToTypes" => applied_to_types(fun: Tree, targs: Rest<Ty>) -> Fallible<TNodeId>;
    "match" => match_(selector: Tree, cases: Rest<Tree>) -> TNodeId;
    "apply" => apply(fun: Tree, args: Rest<Tree>) -> Fallible<TNodeId>;
    "typed" => typed(expr: Tree, tpts: Rest<Tree>) -> Fallible<TNodeId>;
    "caseDef" => case_def(pat: Tree, guard: OptTree, body: Tree) -> TNodeId;
    "return" => return_(expr: Tree, from: Sym) -> Fallible<TNodeId>;
    "wildcard" => wildcard() -> TNodeId;
    "assign" => assign(lhs: Tree, rhs: Tree) -> TNodeId;
    "namedArg" => named_arg(arg: Tree, name: Name) -> TNodeId;
    "let" => let_(owner: Sym, rhs: Tree, flags: Bits, name: Name) -> Fallible<[TNodeId; 2]>;
    "betaReduce" => beta_reduce(t: Tree) -> Fallible<Option<TNodeId>>;
    "block" => block(trees: Rest<Tree>) -> Fallible<TNodeId>;
    "inlined" => inlined(call: OptTree, expansion: Tree, bindings: Rest<Tree>) -> Fallible<TNodeId>;
    // types
    "typeSymbol" => type_symbol(t: Ty) -> Fallible<Option<SymbolId>>;
    "termSymbol" => seen_term_symbol(t: Ty) -> Fallible<Option<Seen>>;
    "typeArgs" => type_args(t: Ty) -> Vec<TypeId>;
    "widenTermRefByName" => widen_term_ref_by_name(t: Ty) -> Fallible<TypeId>;
    "classSymbol" => class_symbol(t: Ty) -> Fallible<Option<SymbolId>>;
    "baseType" => base_type(t: Ty, base: Sym) -> Fallible<TypeId>;
    "selectType" => select_type(t: KnownTy, s: Sym) -> TypeId;
    "widen" => widen(t: Ty) -> Fallible<TypeId>;
    "refined" => refined(tpt: Tree, cls: Sym, defs: Rest<Tree>) -> Fallible<TNodeId>;
    "dealiasKeepOpaques" => dealias_keep_opaques(t: KnownTy) -> TypeId;
    "isSubtype" => is_subtype(a: Compared, b: Compared) -> Fallible<bool>;
    "isSameType" => is_same_type(a: Compared, b: Compared) -> Fallible<bool>;
    "typeIdentity" => type_identity(t: Ty) -> i32;
    "constantType" => constant_type(t: Ty) -> Fallible<Reflected>;
    "typeConstructorOf" => type_constructor_of(name: Name) -> Fallible<TypeId>;
    "substituteTypes" => substitute_types(t: Ty, pairs: Rest<(Sym, Ty)>) -> TypeId;
    "isErasedFunctionType" => is_erased_function_type(t: KnownTy) -> bool;
    // constants
    "constant" => constant(t: Tree) -> Fallible<Reflected>;
    "literal" => literal(kind: Num, bits: Bits, text: Units) -> Fallible<TNodeId>;
    "constantTypeOf" => constant_type_of(kind: Num, bits: Bits, text: Units) -> Fallible<TypeId>;
    // symbols
    "companionModule" => companion_module_seen(s: OptSym) -> Option<Seen>;
    "declaredMethod" => declared_method(s: OptSym, name: Name) -> Fallible<Vec<SymbolId>>;
    "spliceOwner" => splice_owner(owner: Num, holes: Rest<Num>) -> Fallible<SymbolId>;
    "root" => root() -> SymbolId;
    "rootPackage" => root_package_value() -> Seen;
    "emptyPackage" => empty_package() -> SymbolId;
    "anyRefAlias" => any_ref_alias() -> Fallible<SymbolId>;
    "predefClassOf" => predef_class_of() -> Fallible<SymbolId>;
    "owner" => seen_owner(s: Seen) -> Option<SymbolId>;
    "name" => name(s: Sym) -> String;
    "fullName" => full_name(s: Sym) -> String;
    "info" => seen_info(s: Seen) -> Fallible<TypeId>;
    "flags" => seen_flags(s: Seen) -> Fallible<u64>;
    "flagsKnown" => seen_flags_known(s: Seen) -> Fallible<bool>;
    "kind" => seen_kind(s: Seen) -> i32;
    "moduleClass" => module_class(s: Sym) -> Option<SymbolId>;
    // quotes of Scala 3.0 and 3.1
    "typeHoles" => type_holes(pickled: Name) -> Fallible<Vec<i32>>;
    // positions
    "expansionPos" => expansion_pos() -> Answer;
    "pos" => pos(t: Tree) -> Answer;
    "position" => position(file: Num, start: Num, end: Num) -> Answer;
    "sourcePath" => source_path(file: Num) -> Fallible<String>;
    "sourceContent" => source_content(file: Num) -> Fallible<String>;
}
