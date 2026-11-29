// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/backend/sjs/JSExportsGen.scala
//   compiler/src/dotty/tools/backend/sjs/JSCodeGen.scala
//! The static members of a non-native JS class its companion object exports (dotty's
//! `genStaticExports`, `staticExportsOf`).

use super::hash_order::{case_class_hash, hash_map_order, string_hash};
use super::js_exports::Members;
use super::js_names::JsName;
use super::{Gen, ir};
use lower::{JS_EXPORT_STATIC, Result, annotations_of};
use sjsir::{
    AnyFieldDef, JsFieldDef, JsMethodPropDef, MemberFlags, MemberNamespace, MethodDef, MethodIdent,
    MethodName, OptimizerHints, Position, SimpleMethodName, Tree, TreeKind, Type, TypeRef, Utf16String,
    Version,
};
use syntax::ast::Span;
use tasty::{Kind, SymbolId};
use typer::tpd::Tree as T;

/// The name of dotty's class of a static export, whose hash orders them.
const STATIC_EXPORT_INFO: &str = "StaticExportInfo";
/// The name of the class initializer (Scala.js's `ClassInitializerName`).
const CLASS_INITIALIZER: &str = "<clinit>";

/// The static members of a JS class: its fields, its methods and properties, and its class
/// initializer loading the companion object of the static fields.
#[derive(Default)]
pub struct StaticMembers {
    pub fields: Vec<AnyFieldDef>,
    pub method_props: Vec<JsMethodPropDef>,
    pub initializer: Option<MethodDef>,
}

impl Gen<'_, '_> {
    /// Generates the static members non-native JS class `class` gets from its companion object
    /// defined in this unit (dotty's `genStaticExports`): a static field per exported field, a
    /// static JS method or property per exported name of methods, in the order of dotty's hash
    /// map of their names, calling them on the object; a class initializer at `pos` if it has
    /// static fields.
    pub fn gen_static_exports(&mut self, class: SymbolId, pos: &Position) -> Result<StaticMembers> {
        let module = self.l.u.companion_module(class).and_then(|m| self.l.u.module_class(m));
        let Some(td) = module.and_then(|m| self.unit_classes.get(&m).copied()) else {
            return Ok(StaticMembers::default());
        };
        let module = module.expect("a companion object");
        let template = self.l.tpd.class_template(td).expect("a class template");
        let stats = self.l.tpd.items(template.body).to_vec();
        let mut groups: Vec<(String, Vec<Span>, Members)> = Vec::new();
        for stat in stats {
            let Some(sym) = self.l.tpd.sym(stat) else { continue };
            if !matches!(self.l.tpd.tree(stat), T::DefDef { .. } | T::ValDef { .. }) || self.is_accessor(sym)
            {
                continue;
            }
            for (_, annot) in annotations_of(self.l, sym, &[JS_EXPORT_STATIC]) {
                let default = || {
                    let name = &self.l.u.symbol(sym).name;
                    name.strip_suffix(names::name_kinds::SETTER_SUFFIX).unwrap_or(name).to_owned()
                };
                let name = annot.string(0).map_or_else(default, str::to_owned);
                match groups.iter_mut().find(|(n, ..)| *n == name) {
                    Some((_, spans, alts)) => {
                        spans.push(annot.span);
                        alts.push((sym, stat));
                    }
                    None => groups.push((name, vec![annot.span], vec![(sym, stat)])),
                }
            }
        }
        let keyed =
            groups.into_iter().map(|g| (case_class_hash(STATIC_EXPORT_INFO, &[string_hash(&g.0)]), g));

        let outer_class = self.class.replace(module);
        let out = self.gen_static_members(hash_map_order(keyed.collect()));
        self.class = outer_class;
        let mut out = out?;
        if !out.fields.is_empty() {
            out.initializer = Some(self.class_initializer(module, pos)?);
        }
        Ok(out)
    }

    /// Generates the static members of the exported names `groups`, each with the span of its
    /// annotation and the members it exports, of the object being generated.
    fn gen_static_members(&mut self, groups: Vec<(String, Vec<Span>, Members)>) -> Result<StaticMembers> {
        let mut out = StaticMembers::default();
        for (name, spans, alts) in groups {
            if !self.check_same_kind(&spans, &alts) {
                continue;
            }
            let first = alts[0].0;
            let outer = std::mem::take(&mut self.locals);
            let member = if self.l.u.symbol(first).kind != Kind::Def {
                let pos = self.pos(spans[0]);
                let flags =
                    MemberFlags::default().with_namespace(MemberNamespace::PublicStatic).with_mutable(true);
                let erased = self.symbol_erasure(first);
                let ftpe = self.ir_type(&erased)?;
                let name = Tree::new(TreeKind::StringLiteral(Utf16String::from(name.as_str())), pos.clone());
                out.fields.push(AnyFieldDef::JsField(JsFieldDef { flags, name, ftpe, pos }));
                Ok(None)
            } else if self.is_js_property(first) {
                let name = JsName::Literal(name);
                self.gen_export_property(&name, &alts, true).map(|p| Some(JsMethodPropDef::Property(p)))
            } else {
                let name = JsName::Literal(name);
                self.gen_export_method(&name, &alts, true).map(|m| Some(JsMethodPropDef::Method(m)))
            };
            self.locals = outer;
            out.method_props.extend(member?);
        }
        Ok(out)
    }

    /// Reports each of `alts`, exported under one static or top-level name by annotations at
    /// `spans`, of another kind than the first (an object, a JS class, a constructor, a field, a
    /// property or a method), or a second of a field (dotty's `checkSameKind`,
    /// `checkSingleField`); whether the first are all of one kind.
    pub fn check_same_kind(&mut self, spans: &[Span], alts: &Members) -> bool {
        let kind = |g: &mut Self, m: SymbolId| {
            let def = g.l.u.symbol(m).kind == Kind::Def;
            match def {
                _ if g.l.u.is_static_module(m) => "Module",
                _ if g.l.u.is_class(m) => "JSClass",
                true if g.l.u.is_constructor(m) => "Constructor",
                true if g.is_js_property(m) => "Property",
                true => "Method",
                false => "Field",
            }
        };
        let first = alts[0].0;
        let first_kind = kind(self, first);
        let shown = {
            let s = self.l.u.symbol(first);
            let what = match s.kind {
                Kind::Def => "method",
                _ if s.flags.has(tasty::tags::MUTABLE) => "variable",
                _ => "value",
            };
            format!("{what} {}", s.name)
        };
        let mut same = true;
        for (&(m, _), &at) in alts.iter().zip(spans).skip(1) {
            let k = kind(self, m);
            if k != first_kind {
                same = false;
                let message = format!(
                    "export overload conflicts with export of {shown}: they are of different types ({k} / {first_kind})"
                );
                self.l.report_error(at, message);
            }
        }
        if same && first_kind == "Field" {
            for &at in &spans[1..] {
                let message = format!(
                    "export overload conflicts with export of {shown}: a field may not share its exported name with another export"
                );
                self.l.report_error(at, message);
            }
        }
        same
    }

    /// Generates the class initializer at `pos` loading object `module`.
    fn class_initializer(&mut self, module: SymbolId, pos: &Position) -> Result<MethodDef> {
        let pos = pos.clone();
        let simple = ir(SimpleMethodName::new(CLASS_INITIALIZER))?;
        let name = ir(MethodName::new(simple, Vec::new(), TypeRef::VOID))?;
        let load = self.load_module(module, pos.clone())?;
        Ok(MethodDef {
            flags: MemberFlags::default().with_namespace(MemberNamespace::StaticConstructor),
            name: MethodIdent { name, pos: pos.clone() },
            original_name: None,
            args: Vec::new(),
            result_type: Type::Void,
            body: Some(load),
            optimizer_hints: OptimizerHints::default(),
            version: Version::Unversioned,
            pos,
        })
    }
}
