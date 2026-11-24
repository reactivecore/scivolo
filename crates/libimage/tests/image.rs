use libimage::{Image, Source, Spec};
use std::path::Path;

const JAR: &[u8] = include_bytes!("../../../libs/javalib-tasty-0.5.12.jar");

#[test]
fn a_truncated_image_is_rebuilt() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tmp/libimage-test")
        .join(std::process::id().to_string());
    let sources = [Source::Bytes("javalib-tasty.jar", JAR)];
    let spec = Spec {
        sources: &sources,
        keep: |n| n.ends_with(".tasty"),
        extra: &|_, _| Vec::new(),
        derived: &[],
        tag: "test",
        build: "test",
    };
    let string = "java/lang/_String.tasty";
    let size = {
        let image = Image::open(&spec, &dir).unwrap();
        image.find(string).expect("String's TASTy").0.len()
    };
    let path = std::fs::read_dir(&dir)
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .find(|p| p.extension().is_some_and(|e| e == "img"))
        .unwrap();
    let full = std::fs::read(&path).unwrap();
    let mapped = Image::open(&spec, &dir).unwrap();
    let read = Image::from_bytes(Vec::leak(full.clone())).unwrap();
    assert!(read.names().eq(mapped.names()));
    assert_eq!(read.find(string), mapped.find(string));
    assert!(Image::from_bytes(Vec::leak(full[..full.len() / 2].to_vec())).is_err());
    drop(mapped);
    std::fs::write(&path, &full[..full.len() / 2]).unwrap();
    let image = Image::open(&spec, &dir).unwrap();
    assert_eq!(image.find(string).expect("String's TASTy").0.len(), size);
    drop(image);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn another_build_gets_another_image_and_a_removed_image_stays_mapped() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tmp/libimage-build-test")
        .join(std::process::id().to_string());
    let sources = [Source::Bytes("javalib-tasty.jar", JAR)];
    let spec = |build| Spec {
        sources: &sources,
        keep: |n| n.ends_with(".tasty"),
        extra: &|_, _| Vec::new(),
        derived: &[],
        tag: "test",
        build,
    };
    let (old, new) = (Image::open(&spec("0001"), &dir).unwrap(), Image::open(&spec("0002"), &dir).unwrap());
    let images = || {
        std::fs::read_dir(&dir)
            .unwrap()
            .flatten()
            .filter(|e| e.path().extension().is_some_and(|e| e == "img"))
    };
    let built = images().count();
    images().for_each(|e| std::fs::remove_file(e.path()).unwrap());
    let string = "java/lang/_String.tasty";
    let found = (old.find(string).is_some(), new.find(string).is_some());
    let _ = std::fs::remove_dir_all(&dir);
    assert_ne!(old.key, new.key);
    assert_eq!((built, found), (2, (true, true)));
}
