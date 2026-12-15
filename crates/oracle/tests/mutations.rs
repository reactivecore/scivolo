//! Class files changed in one part, attribute or constant: the oracle reports each change.

use classfile::{
    ACC_STATIC, Bytes, ClassFile, Code, Entry, Pool, RawAttribute, RawClass, RawMember, read_attributes,
    read_raw,
};
use oracle::classes::{Outcome, compare_files};

/// A class with a static method `choice(ZII)I` and a `TASTY` attribute, read raw.
fn class() -> RawClass {
    let mut cf = ClassFile::new(0, "C", "java/lang/Object", &[]);
    let mut code = Code::new(3);
    let (other, end) = (code.new_label(), code.new_label());
    code.load("I", 0);
    code.jump(0x99, other);
    code.load("I", 1);
    code.jump(0xa7, end);
    code.place(other);
    code.load("I", 2);
    code.place(end);
    code.ret("I");
    cf.method(ACC_STATIC, "choice", "(ZII)I", Some(code));
    cf.custom_attribute("TASTY", vec![0; 16]);
    read_raw(&cf.bytes(&mut |_, _| None).expect("a class file")).expect("readable")
}

fn write_attributes(out: &mut Vec<u8>, pool: &mut Pool, attributes: &[RawAttribute]) {
    out.extend((attributes.len() as u16).to_be_bytes());
    for a in attributes {
        out.extend(pool.utf8(&a.name).to_be_bytes());
        out.extend((a.body.len() as u32).to_be_bytes());
        out.extend(&a.body);
    }
}

fn write_members(out: &mut Vec<u8>, pool: &mut Pool, members: &[RawMember]) {
    out.extend((members.len() as u16).to_be_bytes());
    for m in members {
        out.extend(m.access.to_be_bytes());
        out.extend(pool.utf8(&m.name).to_be_bytes());
        out.extend(pool.utf8(&m.descriptor).to_be_bytes());
        write_attributes(out, pool, &m.attributes);
    }
}

/// Writes `c` back, its pool's entries first at their indexes.
fn write(c: &RawClass) -> Vec<u8> {
    let mut pool = Pool::read(c.pool.entries().to_vec());
    let mut body = c.access.to_be_bytes().to_vec();
    body.extend(pool.class(&c.name).to_be_bytes());
    body.extend(c.superclass.as_deref().map_or(0, |s| pool.class(s)).to_be_bytes());
    body.extend((c.interfaces.len() as u16).to_be_bytes());
    for i in &c.interfaces {
        body.extend(pool.class(i).to_be_bytes());
    }
    write_members(&mut body, &mut pool, &c.fields);
    write_members(&mut body, &mut pool, &c.methods);
    write_attributes(&mut body, &mut pool, &c.attributes);
    let mut out = vec![0xca, 0xfe, 0xba, 0xbe];
    out.extend(c.minor.to_be_bytes());
    out.extend(c.major.to_be_bytes());
    pool.write(&mut out).expect("a pool");
    out.extend(body);
    out
}

/// Adds `e` to the pool of `c` and returns its index.
fn add(c: &mut RawClass, e: Entry) -> u16 {
    let mut entries = c.pool.entries().to_vec();
    entries.push(e);
    c.pool = Pool::read(entries);
    c.pool.entries().len() as u16
}

fn utf8(s: &str) -> Entry {
    Entry::Utf8(s.encode_utf16().collect())
}

fn attribute(name: &str, body: Vec<u8>) -> RawAttribute {
    RawAttribute { name: name.into(), body }
}

fn tasty(c: &mut RawClass) -> &mut RawAttribute {
    c.attributes.iter_mut().find(|a| a.name == "TASTY").expect("a TASTY attribute")
}

/// Compares `dotty` with `ours`, both written back.
fn outcome(dotty: &RawClass, ours: &RawClass) -> Outcome {
    compare_files(&write(dotty), &write(ours))
}

fn differences(dotty: &RawClass, ours: &RawClass) -> Vec<String> {
    match outcome(dotty, ours) {
        Outcome::Differs(differences) => differences,
        other => panic!("expected differences, got {other:?}"),
    }
}

#[test]
fn tasty_uuid_explains_only_a_uuid_of_the_class_attribute() {
    let mut uuid = class();
    tasty(&mut uuid).body = vec![7; 16];
    assert_eq!(outcome(&class(), &uuid), Outcome::Same(vec!["tasty-uuid"]));

    let mut missing = class();
    missing.attributes.retain(|a| a.name != "TASTY");
    assert_eq!(differences(&class(), &missing), ["TASTY: dotty TASTY ours -"]);

    let mut longer = class();
    tasty(&mut longer).body.push(0);
    assert_eq!(differences(&class(), &longer)[0], "TASTY[0]: dotty length 16 ours length 17");

    let (mut dotty, mut ours) = (class(), class());
    dotty.methods[0].attributes.push(attribute("TASTY", vec![0; 16]));
    ours.methods[0].attributes.push(attribute("TASTY", vec![1; 16]));
    assert_eq!(differences(&dotty, &ours).len(), 1);
}

#[test]
fn reports_bytes_after_code_frames_and_bootstrap_methods() {
    let mut code = class();
    code.methods[0].attributes[0].body.push(0);
    assert_eq!(differences(&class(), &code), ["ours unreadable: bytes after the Code attribute"]);

    let mut frames = class();
    let body = &frames.methods[0].attributes[0].body;
    let mut b = Bytes::new(body, 4);
    let len = b.u4().expect("a code length") as usize;
    b.take(len + 2).expect("code without handlers");
    let at = b.at();
    let mut attributes = read_attributes(&mut b, &frames.pool).expect("code attributes");
    assert_eq!(attributes[0].name, "StackMapTable");
    attributes[0].body.push(0);
    let mut code = body[..at].to_vec();
    write_attributes(&mut code, &mut frames.pool, &attributes);
    frames.methods[0].attributes[0].body = code;
    assert_eq!(differences(&class(), &frames), ["ours unreadable: bytes after the StackMapTable attribute"]);

    let (mut dotty, mut ours) = (class(), class());
    dotty.attributes.push(attribute("BootstrapMethods", vec![0, 0]));
    ours.attributes.push(attribute("BootstrapMethods", vec![0, 0, 9]));
    assert_eq!(differences(&dotty, &ours), ["ours unreadable: bytes after the BootstrapMethods attribute"]);
}

#[test]
fn compares_the_constants_an_undecoded_attribute_may_point_to() {
    let (mut dotty, mut ours) = (class(), class());
    let (d, o) = (add(&mut dotty, utf8("LFoo;")), add(&mut ours, utf8("LBar;")));
    assert_eq!(d, o);
    let body = |i: u16| [vec![0, 1, 0x13, 0], i.to_be_bytes().to_vec(), vec![0, 0]].concat();
    dotty.attributes.push(attribute("RuntimeVisibleTypeAnnotations", body(d)));
    ours.attributes.push(attribute("RuntimeVisibleTypeAnnotations", body(o)));
    let shown = differences(&dotty, &ours);
    assert!(shown[0].starts_with("constant pool["), "{shown:?}");
}

#[test]
fn decodes_the_methods_of_scala3_inline_info() {
    let (mut dotty, mut ours) = (class(), class());
    let (d, o) = (add(&mut dotty, utf8("f")), add(&mut ours, utf8("g")));
    let body = |name: u16| {
        [vec![1, 0, 0, 1], name.to_be_bytes().to_vec(), name.to_be_bytes().to_vec(), vec![0]].concat()
    };
    dotty.attributes.push(attribute("Scala3InlineInfo", body(d)));
    ours.attributes.push(attribute("Scala3InlineInfo", body(o)));
    assert_eq!(differences(&dotty, &ours), ["Scala3InlineInfo[1]: dotty ff 0x00 ours gg 0x00"]);
}

#[test]
fn compares_parts_of_the_same_label_by_their_number() {
    let (mut dotty, mut ours) = (class(), class());
    dotty.attributes.extend([attribute("Foo", vec![1]), attribute("Foo", vec![1])]);
    ours.attributes.extend([attribute("Foo", vec![1]), attribute("Foo", vec![2])]);
    assert_eq!(differences(&dotty, &ours), ["Foo[1]: dotty 01 ours 02"]);
}

#[test]
fn tells_lone_surrogates_apart_and_refuses_a_constant_of_the_wrong_kind() {
    let (mut dotty, mut ours) = (class(), class());
    let (d, o) =
        (add(&mut dotty, Entry::Utf8([0xd800].into())), add(&mut ours, Entry::Utf8([0xd801].into())));
    dotty.attributes.push(attribute("Signature", d.to_be_bytes().to_vec()));
    ours.attributes.push(attribute("Signature", o.to_be_bytes().to_vec()));
    assert_eq!(differences(&dotty, &ours), ["Signature[0]: dotty [d800] ours [d801]"]);

    let mut wrong = class();
    let i = add(&mut wrong, Entry::Integer(5));
    wrong.attributes.push(attribute("SourceFile", i.to_be_bytes().to_vec()));
    let mut right = class();
    let i = add(&mut right, utf8(""));
    right.attributes.push(attribute("SourceFile", i.to_be_bytes().to_vec()));
    assert_eq!(differences(&right, &wrong), [format!("ours unreadable: constant #{i} is no Utf8")]);
}

#[test]
fn refuses_a_string_constant_that_points_to_itself() {
    let mut ours = class();
    let i = ours.pool.entries().len() as u16 + 1;
    add(&mut ours, Entry::String(i));
    ours.attributes.push(attribute("AnnotationDefault", [vec![b's'], i.to_be_bytes().to_vec()].concat()));
    assert_eq!(differences(&class(), &ours), [format!("ours unreadable: constant #{i} is no Utf8")]);
}
