//! Decoding the types of a file's type trees, types and paths.

mod annotations;
mod defs;
mod lambdas;
mod match_type;
mod refs;

pub use annotations::reference_nodes;
pub use defs::param_tree_clauses;

use super::{AnnotationTree, Binder, HeldAnnotation, NameId, Type, TypeId, Types};
use crate::shared_map::SharedMap;
use crate::tags::*;
use crate::{Ast, FileId, NodeId, SymbolId};
use names::nme;

/// What decoding a type of one file reads, and the arena it adds to.
pub struct Decoder<'a> {
    file: FileId,
    ast: &'a Ast,
    names: &'a [String],
    by_tree: &'a SharedMap<(FileId, NodeId), SymbolId>,
    packages: &'a SharedMap<String, SymbolId>,
    types: &'a mut Types,
    /// How many types are being decoded, one inside another.
    depth: u32,
    /// The refinements being decoded; a reference back to one but its `this` decodes as `Other`.
    refining: Vec<NodeId>,
    /// The captures of the match type cases, type lambdas and refined methods being decoded: the
    /// `BIND` or parameter tree, the binder and the index.
    captures: Vec<(NodeId, Binder, u32)>,
    /// The members of the refinements being decoded, by the binder of their recursive type, and
    /// whether a member refers to one of them.
    selves: Vec<(NodeId, Binder, bool)>,
    /// Whether a member of a package is referred to through the package's `this`, as a class file
    /// refers to classes (dotty's `ClassfileParser`): the file stands for the JDK's class files.
    package_this: bool,
}

/// How deep types nest at most; deeper ones decode as `Other`.
const MAX_DEPTH: u32 = 512;

impl<'a> Decoder<'a> {
    pub fn new(
        (file, ast, names): (FileId, &'a Ast, &'a [String]),
        by_tree: &'a SharedMap<(FileId, NodeId), SymbolId>,
        packages: &'a SharedMap<String, SymbolId>,
        types: &'a mut Types,
    ) -> Self {
        Self {
            file,
            ast,
            names,
            by_tree,
            packages,
            types,
            depth: 0,
            refining: Vec::new(),
            captures: Vec::new(),
            selves: Vec::new(),
            package_this: false,
        }
    }

    /// Makes the decoder refer to members of packages through the packages' `this` if
    /// `package_this`, as a class file does.
    pub fn with_package_this(mut self, package_this: bool) -> Self {
        self.package_this = package_this;
        self
    }

    /// The text of the name the node at `id` refers to.
    pub fn text(&self, id: NodeId) -> &'a str {
        self.names.get(self.ast.node(id).a as usize).map_or("", String::as_str)
    }

    /// The name the node at `id` refers to, interned.
    pub fn name(&mut self, id: NodeId) -> NameId {
        self.types.intern_name(self.text(id))
    }

    pub fn intern(&mut self, t: Type) -> TypeId {
        self.types.intern(t)
    }

    /// Interns `tycon[args]`.
    pub fn intern_applied(&mut self, tycon: TypeId, args: &[TypeId]) -> TypeId {
        self.types.intern_applied(tycon, args)
    }

    pub fn get(&self, t: TypeId) -> &Type {
        self.types.get(t)
    }

    fn binder(&self, id: NodeId) -> Binder {
        Binder(self.file, self.ast.node(id).addr)
    }

    /// The type of the type, type tree or path at `id`.
    pub fn ty(&mut self, id: NodeId) -> TypeId {
        if self.depth >= MAX_DEPTH {
            return self.types.intern(Type::Other(self.ast.tag(id)));
        }
        self.depth += 1;
        let t = self.decode(id);
        self.depth -= 1;
        if let (Type::Annotated(_, class), &[_, tree]) = (t, self.ast.kids(id))
            && matches!(self.ast.tag(id), ANNOTATEDtype | ANNOTATEDtpt)
            && !matches!(self.types.get(class), Type::Other(_))
            && !self.is_retains_like(class)
        {
            let refs: Vec<_> = reference_nodes(self.ast, tree).into_iter().map(|r| self.ty(r)).collect();
            let (tree, refs) =
                (AnnotationTree { file: self.file, node: tree }, self.types.intern_types(&refs));
            return self.types.annotated_with(t, HeldAnnotation { tree, refs });
        }
        self.types.intern(t)
    }

    /// Whether `tycon` is `scala.&` (`true`) or `scala.|` (`false`).
    fn and_or(&self, tycon: TypeId) -> Option<bool> {
        let Type::TypeRef(prefix, name) = *self.types.get(tycon) else { return None };
        let scala = self.packages.get("scala");
        let package = match *self.types.get(prefix) {
            Type::This(p) => *self.types.get(p),
            t => t,
        };
        if !matches!(package, Type::Package(p) if Some(&p) == scala) {
            return None;
        }
        match self.types.name(name) {
            nme::AND => Some(true),
            nme::OR => Some(false),
            _ => None,
        }
    }

    /// The type of child `i` of `id`, `Other` if it has none.
    fn kid(&mut self, id: NodeId, i: usize) -> TypeId {
        match self.ast.kids(id).get(i) {
            Some(&k) => self.ty(k),
            None => self.types.intern(Type::Other(self.ast.tag(id))),
        }
    }

    fn decode(&mut self, id: NodeId) -> Type {
        let ast = self.ast;
        let (n, k) = (ast.node(id), ast.kids(id));
        match n.tag {
            SHAREDtype | SHAREDterm => self.decode(ast.deref(id)),
            REFINEDtpt if self.refining.contains(&id) => Type::Other(n.tag),
            REFINEDtpt if !k.is_empty() => self.refined_tpt(id),
            IDENTtpt | IDENT | SINGLETONtpt | INLINED if !k.is_empty() => self.decode(k[0]),
            FLEXIBLEtype if !k.is_empty() => Type::Flexible(self.kid(id, 0)),
            SUPERtype if k.len() > 1 => self.decode(k[1]),
            TYPEREF | SELECTtpt | TYPEREFin => Type::TypeRef(self.type_prefix(id), self.name(id)),
            TERMREF | SELECT | TERMREFin | SELECTin => Type::TermRef(self.prefix(id), self.name(id)),
            TYPEREFdirect | TERMREFdirect | TYPEREFsymbol | TERMREFsymbol => self.symbol_ref(id),
            TYPEREFpkg | TERMREFpkg => self.package_ref(id),
            THIS | QUALTHIS => self.refinement_this(id).unwrap_or_else(|| Type::This(self.kid(id, 0))),
            RECthis => Type::RecThis(Binder(self.file, n.a as u32)),
            RECtype => Type::Rec(self.binder(id), self.kid(id, 0)),
            APPLIEDtype | APPLIEDtpt if !k.is_empty() => {
                let args: Vec<TypeId> = k[1..].iter().map(|&a| self.ty(a)).collect();
                let tycon = self.ty(k[0]);
                match (self.and_or(tycon), &args[..]) {
                    (Some(true), &[a, b]) => Type::And(a, b),
                    (Some(false), &[a, b]) => Type::Or(a, b, false),
                    _ => Type::Applied(tycon, self.types.intern_types(&args)),
                }
            }
            TYPEBOUNDS | TYPEBOUNDStpt => {
                let types: Vec<NodeId> = k.iter().copied().filter(|&c| !is_modifier(ast.tag(c))).collect();
                match types[..] {
                    [alias] if n.tag == TYPEBOUNDS => Type::Alias(self.ty(alias)),
                    [lo] => Type::Bounds(self.ty(lo), self.ty(lo)),
                    [lo, hi] => Type::Bounds(self.ty(lo), self.ty(hi)),
                    [_, _, alias, ..] => Type::Alias(self.ty(alias)),
                    [] => Type::Other(n.tag),
                }
            }
            ANNOTATEDtype | ANNOTATEDtpt => Type::Annotated(self.kid(id, 0), self.annotation(id)),
            ANDtype => Type::And(self.kid(id, 0), self.kid(id, 1)),
            ORtype => Type::Or(self.kid(id, 0), self.kid(id, 1), false),
            BYNAMEtype | BYNAMEtpt => Type::ByName(self.kid(id, 0)),
            REFINEDtype => Type::Refined(self.kid(id, 0), self.name(id), self.kid(id, 1)),
            MATCHtype if k.len() > 1 => {
                let (bound, scrutinee) = (self.ty(k[0]), self.ty(k[1]));
                let cases: Vec<_> = k[2..].iter().map(|&c| self.ty(c)).collect();
                Type::Match { bound, scrutinee, cases: self.types.intern_types(&cases) }
            }
            MATCHCASEtype => Type::MatchCase(self.kid(id, 0), self.kid(id, 1)),
            MATCHtpt => self.match_tpt(id),
            BIND => match self.capture(id) {
                Some((binder, i)) => Type::Param(binder, i),
                None => Type::Other(n.tag),
            },
            PARAMtype => Type::Param(Binder(self.file, n.a as u32), n.b as u32),
            POLYtype | METHODtype | TYPELAMBDAtype if !k.is_empty() => self.lambda_type(id),
            LAMBDAtpt if !k.is_empty() => self.lambda_tpt(id),
            STRINGconst => Type::Str(self.name(id)),
            CLASSconst if !k.is_empty() => Type::Constant(CLASSconst, i64::from(self.ty(k[0]).0)),
            tag if crate::constant(tag, n.a).is_some() => Type::Constant(tag, n.a),
            tag => Type::Other(tag),
        }
    }
}
