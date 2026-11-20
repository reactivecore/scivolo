//! Builds dotty's `hello;V` of `@main def hello() = println("Hello, world!")` by hand and checks
//! its name and hash against dotty's output in `tests/fixtures`: the `.sjsir` files
//! `just js-fixture crates/sjsir/tests/fixtures/sjsir_hello.scala` writes to
//! `tmp/js/sjsir_hello/ref`, copied there.

use std::path::Path;

use sjsir::{
    ApplyFlags, ClassName, MemberFlags, MethodDef, MethodIdent, MethodName, OptimizerHints, Position,
    SimpleMethodName, Tree, TreeKind, Type, TypeRef, Version, hash_method_def,
};

const SOURCE: &str = "crates/sjsir/tests/fixtures/sjsir_hello.scala";

fn pos(line: i32, column: i32) -> Position {
    Position::new(SOURCE.into(), line, column)
}

fn method_name(simple: &str, params: Vec<TypeRef>) -> MethodName {
    MethodName::new(SimpleMethodName::new(simple).unwrap(), params, TypeRef::VOID).unwrap()
}

/// Builds `def hello;V() { mod:scala.Predef$.println;Ljava.lang.Object;V("Hello, world!") }`.
fn hello() -> MethodDef {
    let object = TypeRef::Class(ClassName::new(sjsir::OBJECT_CLASS).unwrap());
    let println = Tree::new(
        TreeKind::Apply {
            flags: ApplyFlags::default(),
            receiver: Box::new(Tree::new(
                TreeKind::LoadModule(ClassName::new("scala.Predef$").unwrap()),
                Position::none(),
            )),
            method: MethodIdent { name: method_name("println", vec![object]), pos: pos(1, 33) },
            args: vec![Tree::new(TreeKind::StringLiteral("Hello, world!".into()), pos(1, 34))],
            tpe: Type::Void,
        },
        pos(1, 33),
    );
    MethodDef {
        flags: MemberFlags::default(),
        name: MethodIdent { name: method_name("hello", vec![]), pos: pos(1, 10) },
        original_name: None,
        args: vec![],
        result_type: Type::Void,
        body: Some(println),
        optimizer_hints: OptimizerHints::default(),
        version: Version::Unversioned,
        pos: pos(1, 33),
    }
}

#[test]
fn hand_built_hello_has_dotty_name_and_hash() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/sjsir_hello$package$.sjsir");
    let class = sjsir::deserialize(&std::fs::read(path).unwrap()).unwrap();
    let mut built = hello();
    assert_eq!(built.name.name.display(), "hello;V");

    let dotty = class.methods.iter().find(|m| m.name.name == built.name.name).unwrap();
    assert!(dotty.version.is_hash());
    hash_method_def(&mut built).unwrap();
    assert_eq!(&built, dotty);
}

#[test]
fn hand_built_hello_body_prints_as_scala_js_does() {
    let Some(Tree { kind: TreeKind::Apply { method, .. }, .. }) = hello().body else {
        panic!("body is an Apply");
    };
    assert_eq!(method.name.display(), "println;Ljava.lang.Object;V");
}
