//! The words before an object's fields and an array's elements, as `ObjectHeader.h` of the C
//! runtime declares them.

/// The size of the lock word, a pointer.
const LOCK_WORD: u32 = 8;

/// The header of the objects of one executable: the class, with multithreading the lock word that
/// holds the object's monitor, and for an array its length and stride. The VM's objects always
/// have the header without a lock word (`vm::OBJECT_HEADER`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ObjectHeader {
    multithreading: bool,
}

impl ObjectHeader {
    /// Returns the header the C runtime built with or without `multithreading` expects.
    pub fn new(multithreading: bool) -> Self {
        ObjectHeader { multithreading }
    }

    /// Whether objects have a lock word; locking writes it, so no object may be read-only data.
    pub fn has_lock_word(self) -> bool {
        self.multithreading
    }

    fn lock_word_size(self) -> u32 {
        if self.multithreading { LOCK_WORD } else { 0 }
    }

    /// The size of the header of an object that is no array.
    pub fn object(self) -> u32 {
        vm::OBJECT_HEADER + self.lock_word_size()
    }

    /// The size of the header of an array, where its elements start.
    pub fn array(self) -> u32 {
        vm::ARRAY_HEADER + self.lock_word_size()
    }

    /// The offset of an array's length, an `Int`.
    pub fn array_length(self) -> i32 {
        (vm::ARRAY_LENGTH as u32 + self.lock_word_size()) as i32
    }

    /// The offset of an array's stride, an `Int`.
    pub fn array_stride(self) -> i32 {
        (vm::ARRAY_STRIDE as u32 + self.lock_word_size()) as i32
    }

    /// The options for `cc` that compile `c/*.c` for this header: the offsets as macros, and Scala
    /// Native's macro for multithreading.
    pub fn c_options(self) -> Vec<String> {
        let mut options = vec![
            format!("-DARRAY_LENGTH={}", self.array_length()),
            format!("-DARRAY_STRIDE={}", self.array_stride()),
            format!("-DARRAY_HEADER={}", self.array()),
        ];
        if self.multithreading {
            options.push(format!("-DLOCK_WORD={}", vm::OBJECT_HEADER));
            options.push("-DSCALANATIVE_MULTITHREADING_ENABLED".into());
        }
        options
    }
}

#[cfg(test)]
mod tests {
    use super::ObjectHeader;
    use std::io::Write;
    use std::path::Path;
    use std::process::{Command, Stdio};

    /// The runtime's `Rtti` members at the offsets of `vm::GC_RTTI_FIELDS`, in its order.
    const RTTI_MEMBERS: [&str; 5] = ["rt.flags", "rt.name", "size", "refFieldOffsets", "lineage"];

    /// C assertions that `header` and the offsets derived from it are those of `ObjectHeader.h`.
    fn assertions(header: ObjectHeader) -> String {
        let array_length = header.array_length() as u32;
        let mut offsets = vec![
            ("Object", "fields", header.object()),
            ("ReferenceObject", "referent", header.object()),
            ("CharArray", "values", header.array()),
            ("ArrayHeader", "length", array_length),
            ("ArrayHeader", "stride", header.array_stride() as u32),
        ];
        let rtti = RTTI_MEMBERS.iter().zip(vm::GC_RTTI_FIELDS);
        offsets.extend(rtti.map(|(member, (_, offset))| ("Rtti", *member, header.object() + offset)));
        if header.has_lock_word() {
            offsets.push(("Object", "lockWord", vm::OBJECT_HEADER));
            offsets.push(("ArrayHeader", "lockWord", vm::OBJECT_HEADER));
            offsets.push(("Rtti", "rt.lockWord", vm::OBJECT_HEADER));
        }
        let mut source = String::from("#include \"immix_commix/headers/ObjectHeader.h\"\n");
        for (ty, member, offset) in offsets {
            source += &format!("_Static_assert(offsetof({ty}, {member}) == {offset}, \"{ty}.{member}\");\n");
        }
        source += &format!("_Static_assert(sizeof(ArrayHeader) == {}, \"ArrayHeader\");\n", header.array());
        let lineage = vm::LINEAGE_SIZE;
        source + &format!("_Static_assert(SCALANATIVE_RTTI_LINEAGE_SIZE == {lineage}, \"lineage\");\n")
    }

    /// Compiles C source `source` with the options of `header` and the runtime's headers; fails
    /// with the compiler's messages.
    fn compile(header: ObjectHeader, source: &str) -> Result<(), String> {
        let native = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../native/nativelib/scala-native");
        let mut cc = Command::new(std::env::var("CC").unwrap_or_else(|_| "cc".into()));
        cc.args(["-std=gnu11", "-w", "-fsyntax-only"]).args(header.c_options());
        cc.arg("-I").arg(&native).arg("-I").arg(native.join("gc")).args(["-x", "c", "-"]);
        let mut child = cc.stdin(Stdio::piped()).stderr(Stdio::piped()).spawn().expect("running cc");
        let mut stdin = child.stdin.take().expect("piped stdin");
        stdin.write_all(source.as_bytes()).expect("writing the source");
        drop(stdin);
        let out = child.wait_with_output().expect("waiting for cc");
        out.status.success().then_some(()).ok_or_else(|| String::from_utf8_lossy(&out.stderr).into_owned())
    }

    #[test]
    fn offsets_are_those_of_the_c_runtime() {
        for multithreading in [false, true] {
            let header = ObjectHeader::new(multithreading);
            assert_eq!(compile(header, &assertions(header)), Ok(()));
            let other = ObjectHeader::new(!multithreading);
            let errors = compile(header, &assertions(other)).expect_err("assertions of the other header");
            assert!(errors.contains("ArrayHeader.length"), "{errors}");
        }
    }

    #[test]
    fn the_header_without_lock_word_is_the_vms() {
        let header = ObjectHeader::new(false);
        assert_eq!((header.object(), header.array()), (vm::OBJECT_HEADER, vm::ARRAY_HEADER));
        let offsets = (header.array_length() as usize, header.array_stride() as usize);
        assert_eq!(offsets, (vm::ARRAY_LENGTH, vm::ARRAY_STRIDE));
    }
}
