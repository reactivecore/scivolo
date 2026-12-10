//! The Java release a class file is written for (`-java-output-version`).

#[test]
fn release_of_empty_bytes_leaves_them_empty() {
    let mut bytes: Vec<u8> = Vec::new();
    classfile::set_release(&mut bytes, 21);
    assert!(bytes.is_empty());
}

#[test]
fn release_21_sets_major_version_65() {
    let mut bytes = vec![0xca, 0xfe, 0xba, 0xbe, 0, 0, 0, 61, 0];
    classfile::set_release(&mut bytes, 21);
    assert_eq!(bytes[6..8], [0, 65]);
}
