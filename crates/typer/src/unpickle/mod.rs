// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/tasty/TreeUnpickler.scala
//   compiler/src/dotty/tools/dotc/typer/TypeAssigner.scala
//! dotty's `TreeUnpickler.readTree` for the bodies of the library's inline methods and for whole
//! files: TASTy trees read into typed trees, typed as `TypeAssigner` types them, in the spans of
//! the library's source. Bodies outside the subset read are refused.

mod admitted;
mod annotation_defaults;
mod assign;
mod cases;
mod class_defs;
mod closure_type;
mod concrete;
mod constructor_calls;
mod defs;
mod heal;
mod hole_selections;
mod imports;
mod legacy_patterns;
mod locals;
mod paths;
mod quote_patterns;
mod quote_signatures;
mod quoted_annotations;
mod quotes;
mod selections;
mod signed_members;
mod spans;
mod splices;
mod stubs;
mod supers;
mod symbols;
mod terms;
mod top_level;
mod tpts;
mod type_annotations;
mod type_binds;
mod type_holes;

use crate::tpd::{TNodeId, Tpd, Tree as T};
use syntax::ast::{Span, TName};
use syntax::names::Names;
use tasty::{Ast, FileId, NameRef, NodeId, SymbolId, TypeId, Universe};

pub use heal::{Quotes, called, class_evidence, evidence_type, import_evidence, level_zero_types};
pub use quote_patterns::{PatternBody, QuotePattern};
pub use quotes::{Quote, QuoteHole, QuotedType, Unpickled, quote, quoted_type};
pub use stubs::{Stubbed, UNSUPPORTED_PREFIX, throw_unsupported};
pub use top_level::{TopLevel, top_level};
pub use type_annotations::read_annotation;
pub use type_holes::type_hole_indices;

/// Why a body is outside the subset read.
pub type Refusal = &'static str;

pub struct Unpickler<'a> {
    pub u: &'a mut Universe,
    pub tpd: &'a mut Tpd,
    pub names: &'a mut Names,
    file: FileId,
    /// The inline method whose body is read.
    meth: SymbolId,
    /// The owner of the local definitions read.
    owner: SymbolId,
    /// The term holes of the quote read, if a quote is read.
    holes: Option<Vec<quotes::QuoteHole>>,
    /// The members whose bodies are replaced by throws, if a whole file is read.
    stubs: Option<stubs::Stubs>,
    /// The addresses of the trees of a whole file read that lie in another source than the file.
    foreign: rustc_hash::FxHashSet<u32>,
    /// The staging level of the tree read: its quotes around it less its splices.
    level: i32,
    /// The spliced type symbols of the quote read with abstract types bounded by the types of their
    /// pickled holes.
    pickled_holes: Vec<(SymbolId, TypeId)>,
    /// The annotations of the definitions in quotes.
    quoted: quoted_annotations::QuotedAnnotations,
    adapted_calls: constructor_calls::AdaptedCalls,
}

impl<'a> Unpickler<'a> {
    /// Creates an unpickler of `file` that reads the definitions of `owner`, outside a quote.
    fn new(
        (u, tpd, names): (&'a mut Universe, &'a mut Tpd, &'a mut Names),
        file: FileId,
        owner: SymbolId,
    ) -> Self {
        let (holes, stubs, foreign, pickled_holes, quoted, adapted_calls) = Default::default();
        let (meth, level) = (owner, 0);
        Unpickler {
            u,
            tpd,
            names,
            file,
            meth,
            owner,
            holes,
            stubs,
            foreign,
            level,
            pickled_holes,
            quoted,
            adapted_calls,
        }
    }
}

/// The definition of inline method `meth` of the library, with its body read from its TASTy.
pub fn inline_def(
    u: &mut Universe,
    tpd: &mut Tpd,
    names: &mut Names,
    meth: SymbolId,
) -> Result<TNodeId, Refusal> {
    let Some((file, id)) = u.symbol(meth).tree else { return Err("inline method without TASTy") };
    if u.body_info(file).is_err() {
        return Err("inline method of an unreadable TASTy file");
    }
    define_specials(u)?;
    Unpickler::new((u, tpd, names), file, meth).inline_def(id)
}

/// The definition of value or method `sym` of the classpath, read from its TASTy (dotty's
/// `Symbol.tree` under `-Yretain-trees`).
pub fn member_def(
    u: &mut Universe,
    tpd: &mut Tpd,
    names: &mut Names,
    sym: SymbolId,
) -> Result<TNodeId, Refusal> {
    let (file, id) = definition_tree(u, sym)?;
    Unpickler::new((u, tpd, names), file, sym).member_def(id)
}

/// The tree of definition `sym` of the classpath, in a readable TASTy file.
fn definition_tree(u: &mut Universe, sym: SymbolId) -> Result<(FileId, NodeId), Refusal> {
    let Some((file, id)) = u.symbol(sym).tree else { return Err("a definition without TASTy") };
    if u.body_info(file).is_err() {
        return Err("a definition of an unreadable TASTy file");
    }
    define_specials(u)?;
    Ok((file, id))
}

/// The annotations of definition `sym` of the classpath, read from its TASTy.
pub fn annotations(
    u: &mut Universe,
    tpd: &mut Tpd,
    names: &mut Names,
    sym: SymbolId,
) -> Result<Vec<TNodeId>, Refusal> {
    let (file, id) = definition_tree(u, sym)?;
    Unpickler::new((u, tpd, names), file, sym).annotations(id)
}

/// Defines the symbols of package `scala` that pickled trees name and no class file declares: the
/// class `<repeated>` of repeated parameter types and `summonFrom`'s scrutinee type `implicit`.
pub fn define_specials(u: &mut Universe) -> Result<(), Refusal> {
    let scala = u.package("scala").ok_or("a library without package scala")?;
    crate::special::repeated_param_class(u);
    crate::special::implicit_scrutinee(u, scala);
    Ok(())
}

impl Unpickler<'_> {
    fn ast(&self) -> &Ast {
        self.u.file(self.file).0
    }

    fn tag(&self, id: NodeId) -> u8 {
        self.ast().tag(id)
    }

    fn kids(&self, id: NodeId) -> Vec<NodeId> {
        self.ast().kids(id).to_vec()
    }

    /// The name the tree at `id` holds, shown without a signature or target name.
    fn name(&self, id: NodeId) -> String {
        let shown = self.shown_name(id);
        match shown.split_once(tasty::TARGET_MARK) {
            Some((name, _)) => name.to_owned(),
            None => shown,
        }
    }

    /// The target name of the target-signed name the tree at `id` holds (`f` of `@targetName("f")`).
    fn target_name(&self, id: NodeId) -> Option<String> {
        let shown = self.shown_name(id);
        let (_, target) = shown.split_once(tasty::TARGET_MARK)?;
        target.strip_suffix(')').map(str::to_owned)
    }

    fn shown_name(&self, id: NodeId) -> String {
        let (ast, names) = self.u.file(self.file);
        names.get(ast.node(id).a as usize).cloned().unwrap_or_default()
    }

    /// The kind of the name the tree at `id` holds.
    fn name_kind(&self, id: NodeId) -> tasty::NameKind {
        self.u.name_kind_at(self.file, self.ast().node(id).a as usize)
    }

    fn tname(&mut self, id: NodeId, is_type: bool) -> TName {
        let text = self.name(id);
        TName { name: self.names.intern(&text), is_type }
    }

    /// The parameter signature of the name the tree at `id` holds, if it is a signed name.
    fn signature(&mut self, id: NodeId) -> Option<Vec<String>> {
        let name = NameRef(self.ast().node(id).a as u32);
        self.u.body_info(self.file).ok()?.signature(name).map(<[String]>::to_vec)
    }

    /// The type of the type, type tree or path at `id`.
    fn ty(&mut self, id: NodeId) -> TypeId {
        self.u.type_at(self.file, id)
    }

    /// A tree without a span yet.
    fn bare(&mut self, tree: T, tpe: Option<TypeId>, sym: Option<SymbolId>) -> TNodeId {
        self.tpd.node(tree, Span::NONE, tpe, sym)
    }
}
