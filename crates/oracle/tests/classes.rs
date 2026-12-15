use classfile::{ACC_STATIC, ClassFile, Code};
use oracle::classes::{Outcome, compare_files, decode};

/// A class with a static method `choice(ZII)I` returning its parameter in slot `then` or 2, with
/// a `TASTY` attribute of `uuid`.
fn class(then: u16, uuid: u8) -> Vec<u8> {
    let mut cf = ClassFile::new(0, "C", "java/lang/Object", &[]);
    let mut code = Code::new(3);
    let (other, end) = (code.new_label(), code.new_label());
    code.load("I", 0);
    code.jump(0x99, other);
    code.load("I", then);
    code.jump(0xa7, end);
    code.place(other);
    code.load("I", 2);
    code.place(end);
    code.ret("I");
    cf.method(ACC_STATIC, "choice", "(ZII)I", Some(code));
    cf.source_file("C.scala");
    cf.custom_attribute("TASTY", vec![uuid; 16]);
    cf.bytes(&mut |_, _| None).expect("a class file")
}

#[test]
fn decodes_code_frames_and_attributes() {
    let tree = decode(&class(1, 0)).expect("decodes");
    let labels: Vec<_> = tree.parts.iter().map(|p| p.label.as_str()).collect();
    assert_eq!(labels, ["header", "method choice(ZII)I", "SourceFile", "TASTY"]);
    assert_eq!(tree.parts[0].entries[2..], ["this C", "super java/lang/Object", "interfaces "]);

    let code = &tree.parts[1].parts[0];
    assert_eq!(
        code.entries,
        ["0: iload_0", "1: ifeq 8", "4: iload_1", "5: goto 9", "8: iload_2", "9: ireturn"]
    );
    let parts: Vec<_> = code.parts.iter().map(|p| (p.label.as_str(), p.entries.clone())).collect();
    assert_eq!((parts[0].0, parts[0].1[1].as_str()), ("max", "locals 3"));
    assert_eq!(
        parts[2],
        ("StackMapTable", vec!["same +8".into(), "same_locals_1_stack_item +0 [int]".into()])
    );
    assert_eq!(tree.parts[2].entries, ["C.scala"]);
}

#[test]
fn equal_bytes_need_no_rule_and_a_tasty_uuid_is_explained() {
    assert_eq!(compare_files(&class(1, 0), &class(1, 0)), Outcome::Same(Vec::new()));
    assert_eq!(compare_files(&class(1, 0), &class(1, 7)), Outcome::Same(vec!["tasty-uuid"]));
}

#[test]
fn reports_a_differing_instruction_by_member_and_path() {
    let Outcome::Differs(differences) = compare_files(&class(1, 0), &class(2, 0)) else { panic!("differs") };
    assert_eq!(differences, ["method choice(ZII)I: Code[2]: dotty 4: iload_1 ours 4: iload_2"]);
}

#[test]
fn reports_an_unreadable_class_file() {
    let mut truncated = class(1, 0);
    truncated.truncate(40);
    let Outcome::Differs(differences) = compare_files(&class(1, 0), &truncated) else { panic!("differs") };
    assert_eq!(differences, ["ours unreadable: a truncated class file"]);
}
