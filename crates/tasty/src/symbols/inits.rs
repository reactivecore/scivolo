// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/ast/TreeInfo.scala
//   compiler/src/dotty/tools/dotc/core/tasty/TreeUnpickler.scala
//! Whether constructing a class read from TASTy runs no initialization code: from its parents'
//! arguments and its body, as dotty's `Namer` computes `NoInits` from source (`parentsKind`,
//! `bodyKind`), and from its body alone, as dotty's `TreeUnpickler` sets the flag.

use super::{FileId, SymbolId, Universe};
use crate::tags::{
    APPLY, BLOCK, DEFDEF, EXPORT, IMPORT, LAZY, OBJECT, PARAM, SPLITCLAUSE, TEMPLATE, TRAIT, TYPEDEF,
    TYPEPARAM, VALDEF,
};
use crate::{Ast, NodeId, View, view};
use names::nme;

impl Universe {
    /// Whether class `c` has no initialization code: a trait whose body defines only methods,
    /// lazy or abstract values, types and classes; a class that also calls no parent
    /// constructor with arguments, as dotty's `Namer` decides from source (`parentsKind`), where
    /// dotty's flag read from TASTy ignores the parents (`has_no_inits_flag`). Classes without TASTy (`Any`, `Object`, a script's) have none
    /// unless `set_inits` recorded some. While the Scala library is built, a class of a Scala 2
    /// library TASTy file initializes as its source does (`TreeInfo.defKind`): also a lazy value,
    /// a concrete method or a class does.
    pub fn no_inits(&self, c: SymbolId) -> bool {
        let Some((file, template)) = self.template(c) else { return !self.outside.with_inits.contains(&c) };
        let scala2 = self.compiles_scala_library() && self.loaded(file).scala2;
        if !self.body_initializes_nothing(file, template, scala2) {
            return false;
        }
        if self.symbol(c).flags.has(TRAIT) {
            return true;
        }
        let ast = self.file(file).0;
        let kids = ast.kids(template);
        let parents = kids[..body_start(ast, kids)]
            .iter()
            .map(|&k| ast.deref(k))
            .filter(|&k| !matches!(ast.tag(k), TYPEPARAM | PARAM));
        parents.into_iter().all(|p| !calls_with_arguments(ast, p))
    }

    /// Determines whether class `c` read from TASTy has the flag `NoInits` as dotty's
    /// `TreeUnpickler` gives it (`indexStats`, `setNoInitsFlags`): its body initializes nothing,
    /// whatever its parents, which `readParents` reads without their arguments.
    pub fn has_no_inits_flag(&self, c: SymbolId) -> bool {
        self.template(c).is_some_and(|(file, template)| self.body_initializes_nothing(file, template, false))
    }

    /// Finds the TASTy file and template of class `c`.
    fn template(&self, c: SymbolId) -> Option<(FileId, NodeId)> {
        let (file, typedef) = self.symbol(c).tree?;
        let &template = self.file(file).0.kids(typedef).first()?;
        (self.file(file).0.tag(template) == TEMPLATE).then_some((file, template))
    }

    /// Determines whether no statement of the body of `template` in `file` initializes anything.
    fn body_initializes_nothing(&self, file: FileId, template: NodeId, scala2: bool) -> bool {
        let (ast, names) = self.file(file);
        let kids = ast.kids(template);
        kids[body_start(ast, kids)..].iter().all(|&s| !initializes(ast, names, s, scala2))
    }

    /// Whether class `c` is `Some`, one of `Tuple1` to `Tuple22`, or the module class of one,
    /// which initialize nothing whatever `no_inits` says (dotty's `isAssuredNoInits`).
    pub fn is_assured_no_inits(&self, c: SymbolId) -> bool {
        let name = self.full_name(c);
        let name = name.strip_suffix('$').unwrap_or(&name);
        let tuple = name.strip_prefix("scala.Tuple").and_then(|n| n.parse::<u8>().ok());
        name == "scala.Some" || tuple.is_some_and(|n| (1..=22).contains(&n))
    }
}

/// Whether statement `s` of a template body runs code when an instance is made: a concrete,
/// value neither lazy nor an object's, or an expression; if `scala2`, also a lazy value, a
/// concrete method other than the constructor, or a class.
fn initializes(ast: &Ast, names: &[String], s: NodeId, scala2: bool) -> bool {
    match ast.tag(s) {
        VALDEF => match view(ast, s) {
            View::ValDef { rhs, mods, .. } => {
                let lazy = |m: &NodeId| ast.tag(*m) == LAZY && !scala2;
                rhs.is_some() && !mods.iter().any(|m| ast.tag(*m) == OBJECT || lazy(m))
            }
            _ => true,
        },
        DEFDEF if scala2 => match view(ast, s) {
            View::DefDef { name, parts } => {
                parts.body.len() > 1 && names[name.0 as usize] != nme::CONSTRUCTOR
            }
            _ => true,
        },
        TYPEDEF if scala2 => matches!(view(ast, s), View::TypeDef { is_class: true, .. }),
        DEFDEF | TYPEDEF | TYPEPARAM | PARAM | IMPORT | EXPORT | SPLITCLAUSE => false,
        _ => true,
    }
}

/// Finds where the body of template kids `kids` starts: at the constructor.
fn body_start(ast: &Ast, kids: &[NodeId]) -> usize {
    kids.iter().position(|&k| matches!(ast.tag(k), DEFDEF | SPLITCLAUSE)).unwrap_or(kids.len())
}

/// Whether parent tree `p` calls a constructor with arguments or is a block (dotty's
/// `parentsKind`).
fn calls_with_arguments(ast: &Ast, p: NodeId) -> bool {
    match ast.tag(p) {
        APPLY => ast.kids(p).len() > 1,
        BLOCK => true,
        _ => false,
    }
}
