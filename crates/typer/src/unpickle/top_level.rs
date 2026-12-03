// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/tasty/TreeUnpickler.scala
//   compiler/src/dotty/tools/dotc/fromtasty/ReadTasty.scala
//! Whole TASTy files: package clauses with their imports, classes, objects and the definitions
//! of `x$package`, each class with its template.

use super::{Refusal, Stubbed, Unpickler, define_specials};
use crate::tpd::{TNodeId, Tpd, Tree as T};
use syntax::ast::{Span, TName};
use syntax::names::Names;
use tasty::tags::*;
use tasty::{FileId, NodeId, SymbolId, Type, Universe, View, view};

/// The attribute of a TASTy file pickled from Java sources (`file::attribute_name`).
const JAVA_ATTRIBUTE: u8 = 5;
/// The attribute of a TASTy file pickled with `-Youtline`, without method bodies.
const OUTLINE_ATTRIBUTE: u8 = 6;

/// A TASTy file read whole.
pub struct TopLevel {
    /// The package clause of the root package holding the file's package clauses.
    pub tree: TNodeId,
    /// The members whose bodies are refused, each replaced by a throw of its reason.
    pub stubbed: Vec<Stubbed>,
}

/// Reads TASTy file `file` whole into typed trees, as dotty's `-from-tasty` run reads a file
/// (`ReadTasty.readTASTY`, `TreeUnpickler.readTopLevel`, `readIndexedStats`, `readTemplate`):
/// its package clauses, imports, classes and objects with their templates, and the top-level
/// definitions of its `x$package` object. A member whose body is outside the subset read gets
/// a body that throws `java.lang.InternalError("scivolo: unsupported: <reason>")`, listed in
/// `stubbed`; a member whose signature names what is not admitted (a JDK class javalib lacks)
/// is left out of its class, listed in `stubbed` too; an import whose path is not read is left
/// out, a type alias whose right-hand side is not read gets a type tree of its info. Refused,
/// by reason: a file pickled from Java or as an outline, a refused signature of a member whose
/// type is admitted, a refused parent or template statement, and a refused top-level value.
pub fn top_level(
    u: &mut Universe,
    tpd: &mut Tpd,
    names: &mut Names,
    file: FileId,
) -> Result<TopLevel, Refusal> {
    if u.body_info(file).is_err() {
        return Err("an unreadable TASTy file");
    }
    if u.has_attribute(file, JAVA_ATTRIBUTE) || u.has_attribute(file, OUTLINE_ATTRIBUTE) {
        return Err("a TASTy file without trees");
    }
    define_specials(u)?;
    let scala = u.package("scala").ok_or("a library without package scala")?;
    crate::special::define_and_or(u, scala);
    let root = u.root();
    let mut p = Unpickler {
        u,
        tpd,
        names,
        file,
        meth: root,
        owner: root,
        holes: None,
        stubs: Some(super::stubs::Stubs::default()),
        level: 0,
    };
    let roots = p.ast().roots().to_vec();
    let stats = p.top_level_stats(roots)?;
    let pid = p.package_ident(root, names::nme::ROOT_PKG);
    let tree = p.package_def(pid, &stats);
    let stubbed = p.stubs.map(|s| s.stubbed).unwrap_or_default();
    super::heal::quote_tags(u, tpd, tree);
    Ok(TopLevel { tree, stubbed })
}

impl Unpickler<'_> {
    /// A statement of a package clause (dotty's `readIndexedStat`).
    fn top_level_stat(&mut self, id: NodeId) -> Result<Option<TNodeId>, Refusal> {
        match self.tag(id) {
            PACKAGE => self.package_clause(id).map(Some),
            TYPEDEF => self.type_def(id).map(Some),
            VALDEF | DEFDEF => self.member_kept(id),
            IMPORT | EXPORT => self.import_kept(id),
            _ => self.term(id).map(Some),
        }
    }

    /// The import or export at `id`; in a whole file, none for an import whose path is not read.
    pub fn import_kept(&mut self, id: NodeId) -> Result<Option<TNodeId>, Refusal> {
        match self.import_or_export(id) {
            Err(_) if self.stubs.is_some() && self.tag(id) == IMPORT => Ok(None),
            read => read.map(Some),
        }
    }

    /// The statements at `ids` of a package clause, the imports not kept left out.
    fn top_level_stats(&mut self, ids: Vec<NodeId>) -> Result<Vec<TNodeId>, Refusal> {
        let read = ids.into_iter().map(|s| self.top_level_stat(s)).collect::<Result<Vec<_>, _>>()?;
        Ok(read.into_iter().flatten().collect())
    }

    /// `PACKAGE`: a package clause with its statements, owned by the package.
    fn package_clause(&mut self, id: NodeId) -> Result<TNodeId, Refusal> {
        let View::Package { pid, stats } = view(self.ast(), id) else {
            return Err("a package clause of another kind");
        };
        let stats = stats.to_vec();
        let (ast, names) = self.u.file(self.file);
        let full = names.get(ast.node(ast.deref(pid)).a as usize).cloned().unwrap_or_default();
        let pkg = self.u.enter_package(&full);
        let outer = std::mem::replace(&mut self.owner, pkg);
        let read = self.top_level_stats(stats);
        self.owner = outer;
        let simple = self.u.symbol(pkg).name.clone();
        let pid = self.package_ident(pkg, &simple);
        let t = self.package_def(pid, &read?);
        Ok(self.positioned(id, t))
    }

    /// An identifier of package `pkg`, named `name`.
    fn package_ident(&mut self, pkg: SymbolId, name: &str) -> TNodeId {
        let tpe = self.u.intern_type(Type::Package(pkg));
        let name = TName { name: self.names.intern(name), is_type: false };
        self.bare(T::Ident { name }, Some(tpe), Some(pkg))
    }

    /// The package clause of package identifier `pid` with `stats`.
    fn package_def(&mut self, pid: TNodeId, stats: &[TNodeId]) -> TNodeId {
        let tpe = self.tpd.tpe(pid);
        let stats = self.tpd.list(stats);
        self.tpd.node(T::PackageDef { pid, stats }, Span::NONE, Some(tpe), None)
    }

    /// The value or method at `id` of a class or package; when a whole file is read, the body
    /// read is the member's own, so that its parameters keep the types they are entered with.
    pub fn member(&mut self, id: NodeId) -> Result<TNodeId, Refusal> {
        let Some(sym) = self.stubs.as_ref().and(self.u.defined_at(self.file, id)) else {
            return self.local_def(id);
        };
        let outer = std::mem::replace(&mut self.meth, sym);
        let def = self.local_def(id);
        self.meth = outer;
        def
    }

    /// The value or method at `id` of a class or package as `member` reads it; in a whole file,
    /// none for one whose signature is not admitted, as `def f(c: javax.crypto.Cipher)` where
    /// javalib lacks the class: left out of its owner, its refusal in `stubs`. Refused as
    /// `member` refuses it where leaving it out changes what the code does (`is_separable`).
    pub fn member_kept(&mut self, id: NodeId) -> Result<Option<TNodeId>, Refusal> {
        match self.member(id) {
            Err(reason) if self.stubs.is_some() => {
                let Some(member) = self.u.defined_at(self.file, id) else { return Err(reason) };
                let info = self.u.info(member);
                if self.check(info).is_ok() || !self.is_separable(id, member) {
                    return Err(reason);
                }
                self.stubs.as_mut().expect("stubs").stubbed.push(Stubbed { member, reason });
                self.u.unenter(member);
                Ok(None)
            }
            read => read.map(Some),
        }
    }

    /// Determines whether member `member` at `id` can be left out of its owner with only its
    /// calls refused: not a value initialized with its owner (`val r = new SecureRandom`), not a
    /// given or implicit, and not overriding a member of a base class, as
    /// `override def make(): SecureRandom` does `def make(): Object`.
    fn is_separable(&mut self, id: NodeId, member: SymbolId) -> bool {
        let flags = self.u.symbol(member).flags;
        let initialized =
            matches!(view(self.ast(), id), View::ValDef { rhs: Some(_), .. }) && !flags.has(LAZY);
        if initialized || flags.has(GIVEN) || flags.has(IMPLICIT) {
            return false;
        }
        let name = self.u.symbol(member).name.clone();
        let owner = self.u.symbol(member).owner.filter(|&o| self.u.is_class(o));
        let Some(owner) = owner.filter(|_| name != names::nme::CONSTRUCTOR) else { return true };
        let bases = self.u.linearization(owner).into_iter().skip(1).collect::<Vec<_>>();
        !bases.into_iter().any(|base| {
            let named = self.u.decls_named(base, name.as_str());
            named.into_iter().any(|m| self.u.symbol(m).kind.is_term() && !self.u.symbol(m).flags.has(PRIVATE))
        })
    }
}
