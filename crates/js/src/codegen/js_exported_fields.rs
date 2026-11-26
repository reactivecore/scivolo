// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/backend/sjs/JSCodeGen.scala
//! The fields of objects exported at the top level, static fields of type `any`, or as static
//! members of their companion JS classes (dotty's `genAssignableField` of exports and the static
//! initializer of `genScalaClass`).

use super::{Gen, ir};
use lower::{JS_EXPORT_STATIC, JS_EXPORT_TOP_LEVEL, Result, annotations_of};
use sjsir::{
    MemberFlags, MemberNamespace, MethodDef, MethodIdent, MethodName, OptimizerHints, Position,
    SimpleMethodName, TopLevelExportDef, TopLevelExportKind, Tree, TreeKind, Type, TypeRef, Version,
};
use syntax::ast::Span;
use tasty::{Kind, SymbolId};

/// The name of the static initializer of a class (Scala.js's `StaticInitializerName`).
const STATIC_INITIALIZER: &str = "<stinit>";

impl Gen<'_, '_> {
    /// Tells whether field `f` is exported at the top level, which makes it a static field of
    /// type `any` (dotty's `topLevelExportsOf` of a field): it or the value it holds annotated.
    pub fn is_top_level_exported_field(&mut self, f: SymbolId) -> bool {
        let value = self.l.field_getter(f).unwrap_or(f);
        self.l.u.symbol(f).kind == Kind::Val
            && !self.l.u.is_module(f)
            && !annotations_of(self.l, value, &[JS_EXPORT_TOP_LEVEL]).is_empty()
    }

    /// Finds the field holding value `v` of a class.
    pub fn backing_field(&mut self, v: SymbolId) -> Option<SymbolId> {
        let owner = self.l.u.symbol(v).owner.expect("a member's class");
        let decls = self.l.u.symbol(owner).decls.clone();
        decls.into_iter().find(|&f| self.l.field_getter(f) == Some(v))
    }

    /// Determines the JS name field `f` of an object is exported under as a static member of its
    /// companion JS class, if it is (dotty's `staticExportsOf` of a field).
    pub fn static_export_name(&mut self, f: SymbolId) -> Option<String> {
        if self.l.u.symbol(f).kind != Kind::Val || self.l.u.is_module(f) {
            return None;
        }
        let value = self.l.field_getter(f).unwrap_or(f);
        let (_, annot) = annotations_of(self.l, value, &[JS_EXPORT_STATIC]).into_iter().next()?;
        Some(annot.string(0).map_or_else(|| self.l.u.symbol(value).name.clone(), str::to_owned))
    }

    /// Tells whether field `f` is exported, at the top level or as a static member.
    pub fn is_exported_field(&mut self, f: SymbolId) -> bool {
        self.is_top_level_exported_field(f) || self.static_export_name(f).is_some()
    }

    /// Selects field `f` exported at the top level, a static field of type `any`, or as a static
    /// member, a member of the companion JS class (dotty's `genAssignableField`).
    pub fn exported_field(&mut self, f: SymbolId, pos: &Position) -> Result<Tree> {
        if let Some(name) = self.static_export_name(f) {
            let module = self.l.u.symbol(f).owner.expect("a field's object");
            let class = self.l.u.companion_class(module).expect("a static export's companion class");
            let qualifier = Box::new(self.load_js_constructor(class, Span::NONE, pos)?);
            let item = Box::new(Tree::new(TreeKind::StringLiteral(name.as_str().into()), pos.clone()));
            return Ok(Tree::new(TreeKind::JsSelect { qualifier, item }, pos.clone()));
        }
        let field = self.field_ident(f, pos)?;
        Ok(Tree::new(TreeKind::SelectStatic { field, tpe: Type::Any }, pos.clone()))
    }

    /// Reads exported field `f`, unboxed.
    pub fn exported_field_value(&mut self, f: SymbolId, pos: Position) -> Result<Tree> {
        let field = self.exported_field(f, &pos)?;
        let erased = self.field_erasure(f);
        self.js_unbox(field, &erased, pos)
    }

    /// Generates the static initializer of class `class` defined at `span`: its registration
    /// for reflective instantiation, then, for an object if `exports` export a field, loading it
    /// (dotty's `genStaticConstructorWithStats` of `genScalaClass`).
    pub fn static_initializer(
        &mut self,
        (class, span): (SymbolId, Span),
        exports: &[TopLevelExportDef],
        pos: &Position,
    ) -> Result<Option<MethodDef>> {
        let mut stats: Vec<Tree> = self.reflective_registration(class, span, pos)?.into_iter().collect();
        if exports.iter().any(|e| matches!(e.kind, TopLevelExportKind::Field { .. })) {
            stats.push(Tree::new(TreeKind::LoadModule(self.class_name(class)?), pos.clone()));
        }
        if stats.is_empty() {
            return Ok(None);
        }
        let simple = ir(SimpleMethodName::new(STATIC_INITIALIZER))?;
        let name = ir(MethodName::new(simple, Vec::new(), TypeRef::VOID))?;
        let load = Tree::block(stats, pos.clone());
        Ok(Some(MethodDef {
            flags: MemberFlags::default().with_namespace(MemberNamespace::StaticConstructor),
            name: MethodIdent { name, pos: pos.clone() },
            original_name: None,
            args: Vec::new(),
            result_type: Type::Void,
            body: Some(load),
            optimizer_hints: OptimizerHints::default(),
            version: Version::Unversioned,
            pos: pos.clone(),
        }))
    }
}
