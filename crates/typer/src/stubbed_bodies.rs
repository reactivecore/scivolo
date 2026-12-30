//! The members of the files another process compiles, their bodies left out (ADR 0158).

use names::name_kinds::DEFAULT_GETTER;
use names::nme::{CONSTRUCTOR, DEFERRED, ROOT_PKG, SCALA};
use names::tpnme;
use syntax::ast::flags::{ENUM, GIVEN, INLINE, MACRO, SEALED, SYNTHETIC};
use syntax::ast::{Ast, NodeId, Span, TName, Tree};
use syntax::names::Names;

/// The path of the body a left-out member gets, `_root_.scala.Predef.???`.
const STUB: [&str; 4] = [ROOT_PKG, SCALA, tpnme::PREDEF, "???"];

/// The bodies kept, by the name they select: a Scala.js facade's `js.native`, a JS trait member's
/// `js.undefined`, a deferred given's `deferred` and a field's `uninitialized`.
const KEPT_BODIES: [&str; 4] = ["native", "undefined", DEFERRED, "uninitialized"];

/// Leaves out the bodies of the definitions `stats` of a file whose classes another process
/// writes: each member with an explicit type gets the body `???`, and the statements of each
/// template are replaced by one `???`. Kept are what other files' output reads: inline and macro
/// members, members whose type is inferred, annotated and synthetic members, default getters,
/// constructors, bodies and statements that call `super` (a trait's super accessors) or, in a file
/// with a sealed class or enum, define a class (which may be its child), the bodies of
/// `KEPT_BODIES`, a given alias of `this` or a name (an uncached given), imports and exports.
pub fn stub_bodies(ast: &mut Ast, names: &mut Names, stats: &[NodeId]) {
    let sealed = stats.iter().any(|&stat| defines_sealed(ast, stat));
    stub_stats(ast, names, stats, sealed);
}

/// Leaves out the bodies of `stats` as `stub_bodies` does, those that define a class too unless the
/// file is `sealed`, with a class whose children count.
fn stub_stats(ast: &mut Ast, names: &mut Names, stats: &[NodeId], sealed: bool) {
    for &stat in stats {
        match ast.tree(stat).clone() {
            Tree::PackageDef { stats, .. } | Tree::Thicket { trees: stats } => {
                let items = ast.items(stats).to_vec();
                stub_stats(ast, names, &items, sealed);
            }
            Tree::TypeDef { rhs, .. } => stub_stats(ast, names, &[rhs], sealed),
            Tree::ModuleDef { imp, .. } => stub_stats(ast, names, &[imp], sealed),
            Tree::Template { constr, parents_or_derived, self_, body, derived } => {
                let items = ast.items(body).to_vec();
                let is_kept =
                    |ast: &Ast, i: NodeId| is_definition(ast, i) || is_read_elsewhere(ast, i, sealed);
                let mut kept: Vec<NodeId> = items.iter().copied().filter(|&i| is_kept(ast, i)).collect();
                stub_stats(ast, names, &kept, sealed);
                if let Some(&dropped) = items.iter().find(|&&i| !is_kept(ast, i)) {
                    kept.push(stub_body(ast, names, ast.get(dropped).span));
                }
                let body = ast.list(&kept);
                ast.get_mut(stat).tree = Tree::Template { constr, parents_or_derived, self_, body, derived };
            }
            Tree::ValDef { rhs: Some(rhs), .. } | Tree::DefDef { rhs: Some(rhs), .. }
                if is_stubbed(ast, names, (stat, rhs), sealed) =>
            {
                let body = stub_body(ast, names, ast.get(rhs).span);
                if let Tree::ValDef { rhs, .. } | Tree::DefDef { rhs, .. } = &mut ast.get_mut(stat).tree {
                    *rhs = Some(body);
                }
            }
            _ => {}
        }
    }
}

/// Makes the body of a left-out member at `span`, `_root_.scala.Predef.???`.
pub fn stub_body(ast: &mut Ast, names: &mut Names, span: Span) -> NodeId {
    let mut path = None;
    for part in STUB {
        let name = TName { name: names.intern(part), is_type: false };
        let tree = match path {
            None => Tree::Ident { name },
            Some(qualifier) => Tree::Select { qualifier, name },
        };
        let node = ast.node(tree);
        ast.get_mut(node).span = span;
        path = Some(node);
    }
    path.expect("a path of several names")
}

/// Whether template statement `t` is a definition, import or export, which a stubbed template keeps.
fn is_definition(ast: &Ast, t: NodeId) -> bool {
    matches!(
        ast.tree(t),
        Tree::ValDef { .. }
            | Tree::DefDef { .. }
            | Tree::TypeDef { .. }
            | Tree::ModuleDef { .. }
            | Tree::Import { .. }
            | Tree::Export { .. }
            | Tree::Thicket { .. }
    )
}

/// Whether member `def` with body `rhs` gets the body `???`: one with an explicit type, neither
/// inline, a macro, annotated, synthetic, a constructor, a default getter nor a given alias of
/// `is_this_path`, whose body is neither `is_read_elsewhere` nor one of `KEPT_BODIES`.
fn is_stubbed(ast: &Ast, names: &Names, (def, rhs): (NodeId, NodeId), sealed: bool) -> bool {
    let (Tree::ValDef { name, tpt, mods, .. } | Tree::DefDef { name, tpt, mods, .. }) = *ast.tree(def) else {
        return false;
    };
    let mods = ast.modifiers(mods);
    let text = names.text(name.name);
    let kept = matches!(ast.tree(rhs), Tree::Select { name, .. } | Tree::Ident { name }
        if KEPT_BODIES.contains(&names.text(name.name)));
    let given_alias = matches!(ast.tree(def), Tree::ValDef { .. }) && mods.flags.is_one_of(GIVEN);
    !matches!(ast.tree(tpt), Tree::TypeTree)
        && !(given_alias && is_this_path(ast, rhs))
        && !mods.flags.is_one_of(INLINE.or(MACRO).or(SYNTHETIC))
        && ast.items(mods.annotations).is_empty()
        && text != CONSTRUCTOR
        && !text.contains(DEFAULT_GETTER)
        && !kept
        && !is_read_elsewhere(ast, rhs, sealed)
}

/// Whether body `rhs` is `this`, a name or a member of `this`, which leaves a given alias
/// uncached (`UncacheGivenAliases`).
fn is_this_path(ast: &Ast, rhs: NodeId) -> bool {
    match *ast.tree(rhs) {
        Tree::Ident { .. } | Tree::This { .. } => true,
        Tree::Select { qualifier, .. } => matches!(ast.tree(qualifier), Tree::This { .. }),
        _ => false,
    }
}

/// Whether body or template statement `t` holds a `super` reference, which gives its trait a super
/// accessor, or, in a file `sealed`, a class, which may be a child of a sealed class of the file.
fn is_read_elsewhere(ast: &Ast, t: NodeId, sealed: bool) -> bool {
    ast.exists_subtree(t, &|ast, t| match ast.tree(t) {
        Tree::Super { .. } => true,
        Tree::Template { .. } => sealed,
        _ => false,
    })
}

/// Whether `t` holds a sealed class or an enum.
fn defines_sealed(ast: &Ast, t: NodeId) -> bool {
    ast.exists_subtree(t, &|ast, t| match *ast.tree(t) {
        Tree::TypeDef { mods, .. } => ast.modifiers(mods).flags.is_one_of(SEALED.or(ENUM)),
        _ => false,
    })
}
