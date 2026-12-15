//! Reading class files (JVMS §4.1): the class's names, flags, members, `Signature`
//! attributes, annotations and inner classes, other attributes skipped.

mod attributes;
mod constants;
mod jdk;
mod jimage;
mod raw;
mod var_handle_api;

use attributes::{Attributes, attributes};
use constants::{Constants, constants};

pub use attributes::{Annotation, Scala};
pub use constants::ConstantValue;
pub use jdk::{Jdk, SharedJdk};
pub use raw::{RawAttribute, RawClass, RawMember, read_attributes, read_raw};

/// A field or method of a class read: its flags, name, descriptor, generic signature and a
/// field's constant value, whether an annotation element has a default value, a method's
/// parameter names by position, those its source or `MethodParameters` attribute gives (a class
/// file's method with type parameters of its own has none, dotty's `fillInParamNames`), and the
/// annotations of a class file's member.
#[derive(Clone)]
pub struct MemberInfo {
    pub access: u16,
    pub name: String,
    pub descriptor: String,
    pub signature: Option<String>,
    pub constant: Option<ConstantValue>,
    pub annotation_default: bool,
    pub param_names: Vec<Option<String>>,
    pub annotations: Vec<Annotation>,
}

/// A class read from a class file; names are internal names.
#[derive(Clone)]
pub struct ClassInfo {
    pub access: u16,
    pub name: String,
    pub superclass: Option<String>,
    pub interfaces: Vec<String>,
    pub fields: Vec<MemberInfo>,
    pub methods: Vec<MemberInfo>,
    pub signature: Option<String>,
    pub annotations: Vec<Annotation>,
    pub inner_classes: Vec<crate::InnerClass>,
    /// The permitted subclasses of a sealed class, empty for another.
    pub permitted: Vec<String>,
    /// What a `Scala`, `ScalaSig` or `TASTY` attribute marks it as, none for a Java class.
    pub scala: Option<Scala>,
}

/// The bytes of a class file or attribute after an offset, read big-endian.
pub struct Bytes<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Bytes<'a> {
    /// Starts reading `bytes` at offset `at`.
    pub fn new(bytes: &'a [u8], at: usize) -> Bytes<'a> {
        Bytes { bytes, at }
    }

    /// The offset of the next byte.
    pub fn at(&self) -> usize {
        self.at
    }

    /// Tells whether all bytes are read.
    pub fn done(&self) -> bool {
        self.at >= self.bytes.len()
    }

    /// Reads the next `n` bytes; refuses to read past the end.
    pub fn take(&mut self, n: usize) -> Result<&'a [u8], String> {
        let got = self.bytes.get(self.at..self.at + n).ok_or("a truncated class file")?;
        self.at += n;
        Ok(got)
    }

    /// Reads a byte, a `u1` of JVMS §4; `u2` and `u4` read two and four bytes.
    pub fn u1(&mut self) -> Result<u8, String> {
        Ok(self.take(1)?[0])
    }

    pub fn u2(&mut self) -> Result<u16, String> {
        let b = self.take(2)?;
        Ok(u16::from_be_bytes([b[0], b[1]]))
    }

    pub fn u4(&mut self) -> Result<u32, String> {
        let b = self.take(4)?;
        Ok(u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
    }
}

fn members(b: &mut Bytes, c: &Constants) -> Result<Vec<MemberInfo>, String> {
    (0..b.u2()?)
        .map(|_| {
            let access = b.u2()?;
            let (name, descriptor) = (c.utf8(b.u2()?)?, c.utf8(b.u2()?)?);
            let Attributes { signature, constant, annotation_default, mut param_names, annotations, .. } =
                attributes(b, c)?;
            if signature.as_ref().is_some_and(|s| s.starts_with('<')) {
                param_names.clear();
            }
            Ok(MemberInfo {
                access,
                name,
                descriptor,
                signature,
                constant,
                annotation_default,
                param_names,
                annotations,
            })
        })
        .collect()
}

/// The class of class file `bytes`.
pub fn read(bytes: &[u8]) -> Result<ClassInfo, String> {
    let mut b = Bytes { bytes, at: 0 };
    if b.u4()? != 0xCAFE_BABE {
        return Err("no class file".into());
    }
    b.take(4)?;
    let c = constants(&mut b)?;
    let access = b.u2()?;
    let name = c.class(b.u2()?)?.ok_or("a class without a name")?;
    let superclass = c.class(b.u2()?)?;
    let interfaces = (0..b.u2()?).map(|_| c.class(b.u2()?)?.ok_or_else(|| "interface 0".into()));
    let interfaces = interfaces.collect::<Result<_, String>>()?;
    let fields = members(&mut b, &c)?;
    let methods = members(&mut b, &c)?;
    let Attributes { signature, annotations, inner_classes, permitted, scala, .. } = attributes(&mut b, &c)?;
    Ok(ClassInfo {
        access,
        name,
        superclass,
        interfaces,
        fields,
        methods,
        signature,
        annotations,
        inner_classes,
        permitted,
        scala,
    })
}
