// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/backend/sjs/JSCodeGen.scala
//! The parts of an inlined anonymous JS class (dotty's `memberLambda` and the members and class
//! of `genNewAnonJSClass`).

use super::ir;
use lower::Result;
use sjsir::{
    ClassDef, ClassIdent, ClassKind, ClassName, Closure, ClosureFlags, JsMethodPropDef, ParamDef, Position,
    Tree, TreeKind, TreeOrJsSpread, Type, Utf16String,
};

/// Builds string literal `s` at `pos`.
pub fn string(s: &str, pos: &Position) -> Tree {
    Tree::new(TreeKind::StringLiteral(Utf16String::from(s)), pos.clone())
}

pub fn assign(lhs: Tree, rhs: Tree, pos: &Position) -> Tree {
    Tree::new(TreeKind::Assign { lhs: Box::new(lhs), rhs: Box::new(rhs) }, pos.clone())
}

/// `Object.defineProperty(target, key, descriptor)`.
pub fn define_property(target: Tree, key: Tree, descriptor: Tree, pos: &Position) -> Tree {
    let receiver = Box::new(Tree::new(TreeKind::JsGlobalRef(Utf16String::from("Object")), pos.clone()));
    let method = Box::new(string("defineProperty", pos));
    let args = [target, key, descriptor].into_iter().map(TreeOrJsSpread::Tree).collect();
    Tree::new(TreeKind::JsMethodApply { receiver, method, args }, pos.clone())
}

/// A JS function closure of `params`, `rest` and `body` at `pos` (dotty's `memberLambda`).
fn member_lambda(params: Vec<ParamDef>, rest: Option<ParamDef>, body: Tree, pos: &Position) -> Tree {
    let closure = Closure {
        flags: ClosureFlags::FUNCTION,
        capture_params: Vec::new(),
        params,
        rest_param: rest,
        result_type: Type::Any,
        body,
        capture_values: Vec::new(),
    };
    Tree::new(TreeKind::Closure(Box::new(closure)), pos.clone())
}

/// Defines JS method or property `p` on the instance `self_ref` gives: a method assigned, a
/// property with `Object.defineProperty`.
pub fn member_definition(p: JsMethodPropDef, self_ref: &dyn Fn(&Position) -> Tree) -> Tree {
    match p {
        JsMethodPropDef::Method(m) => {
            let target = TreeKind::JsSelect { qualifier: Box::new(self_ref(&m.pos)), item: Box::new(m.name) };
            let lambda = member_lambda(m.args, m.rest_param, m.body, &m.pos);
            assign(Tree::new(target, m.pos.clone()), lambda, &m.pos)
        }
        JsMethodPropDef::Property(p) => {
            let pos = p.pos.clone();
            let mut entries = Vec::new();
            if let Some(body) = p.getter_body {
                entries.push((string("get", &pos), member_lambda(Vec::new(), None, body, &pos)));
            }
            if let Some((arg, body)) = p.setter_arg_and_body {
                entries.push((string("set", &pos), member_lambda(vec![arg], None, body, &pos)));
            }
            let configurable = Tree::new(TreeKind::BooleanLiteral(true), pos.clone());
            entries.push((string("configurable", &pos), configurable));
            let descriptor = Tree::new(TreeKind::JsObjectConstr(entries), pos.clone());
            define_property(self_ref(&pos), p.name, descriptor, &pos)
        }
    }
}

/// Builds the abstract JS type of the methods of anonymous JS class `def`.
pub fn abstract_type(def: ClassDef) -> Result<ClassDef> {
    let pos = def.pos.clone();
    let object = ClassIdent { name: ir(ClassName::new(sjsir::OBJECT_CLASS))?, pos: pos.clone() };
    let mut class = ClassDef {
        name: def.name,
        original_name: def.original_name,
        kind: ClassKind::AbstractJsType,
        js_class_captures: None,
        super_class: Some(object),
        interfaces: Vec::new(),
        js_super_class: None,
        js_native_load_spec: None,
        fields: Vec::new(),
        methods: def.methods,
        js_constructor: None,
        js_method_props: Vec::new(),
        js_native_members: Vec::new(),
        top_level_export_defs: Vec::new(),
        optimizer_hints: def.optimizer_hints,
        pos,
    };
    ir(sjsir::hash_class_def(&mut class))?;
    Ok(class)
}
