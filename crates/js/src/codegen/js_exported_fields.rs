// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/backend/sjs/JSCodeGen.scala
//! The fields of objects exported at the top level, static fields of type `any` (dotty's
//! `genAssignableField` of a top-level export and the static initializer of `genScalaClass`).

use super::{Gen, ir};
use lower::{JS_EXPORT_TOP_LEVEL, Result, annotations_of};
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

    /// Selects field `f` exported at the top level, a static field of type `any`.
    pub fn exported_field(&mut self, f: SymbolId, pos: &Position) -> Result<Tree> {
        let field = self.field_ident(f, pos)?;
        Ok(Tree::new(TreeKind::SelectStatic { field, tpe: Type::Any }, pos.clone()))
    }

    /// Reads field `f` exported at the top level, unboxed.
    pub fn exported_field_value(&mut self, f: SymbolId, pos: Position) -> Result<Tree> {
        let field = self.exported_field(f, &pos)?;
        let erased = self.symbol_erasure(f);
        self.js_unbox(field, &erased, Span::NONE, pos)
    }

    /// Generates the static initializer of object `class` loading it if `exports` export a field
    /// (dotty's `genStaticConstructorWithStats` of `genScalaClass`).
    pub fn export_initializer(
        &mut self,
        class: SymbolId,
        exports: &[TopLevelExportDef],
        pos: &Position,
    ) -> Result<Option<MethodDef>> {
        if !exports.iter().any(|e| matches!(e.kind, TopLevelExportKind::Field { .. })) {
            return Ok(None);
        }
        let simple = ir(SimpleMethodName::new(STATIC_INITIALIZER))?;
        let name = ir(MethodName::new(simple, Vec::new(), TypeRef::VOID))?;
        let load = Tree::new(TreeKind::LoadModule(self.class_name(class)?), pos.clone());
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
