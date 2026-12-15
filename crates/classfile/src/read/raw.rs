//! A class file read as it is laid out (JVMS §4.1): its whole constant pool, its members and
//! their attributes with undecoded bodies.

use super::Bytes;
use crate::Pool;
use crate::modified_utf8::{decode_units, encode};
use crate::pool::Entry;

/// An attribute: its name and body.
pub struct RawAttribute {
    pub name: String,
    pub body: Vec<u8>,
}

/// A field or method: its flags, name, descriptor and attributes in file order.
pub struct RawMember {
    pub access: u16,
    pub name: String,
    pub descriptor: String,
    pub attributes: Vec<RawAttribute>,
}

/// A class file with its parts in file order; names are internal names.
pub struct RawClass {
    pub minor: u16,
    pub major: u16,
    pub pool: Pool,
    pub access: u16,
    pub name: String,
    pub superclass: Option<String>,
    pub interfaces: Vec<String>,
    pub fields: Vec<RawMember>,
    pub methods: Vec<RawMember>,
    pub attributes: Vec<RawAttribute>,
}

/// Reads class file `bytes` with all its parts; refuses a truncated or malformed one.
pub fn read_raw(bytes: &[u8]) -> Result<RawClass, String> {
    let mut b = Bytes { bytes, at: 0 };
    if b.u4()? != 0xCAFE_BABE {
        return Err("no class file".into());
    }
    let (minor, major) = (b.u2()?, b.u2()?);
    let pool = pool(&mut b)?;
    let access = b.u2()?;
    let name = pool.read_class(b.u2()?)?;
    let superclass = match b.u2()? {
        0 => None,
        i => Some(pool.read_class(i)?),
    };
    let interfaces = (0..b.u2()?).map(|_| pool.read_class(b.u2()?)).collect::<Result<_, String>>()?;
    let fields = members(&mut b, &pool)?;
    let methods = members(&mut b, &pool)?;
    let attributes = read_attributes(&mut b, &pool)?;
    if b.at != bytes.len() {
        return Err("bytes after the class file".into());
    }
    Ok(RawClass { minor, major, pool, access, name, superclass, interfaces, fields, methods, attributes })
}

fn members(b: &mut Bytes, pool: &Pool) -> Result<Vec<RawMember>, String> {
    (0..b.u2()?)
        .map(|_| {
            let access = b.u2()?;
            let (name, descriptor) = (pool.read_utf8(b.u2()?)?, pool.read_utf8(b.u2()?)?);
            Ok(RawMember { access, name, descriptor, attributes: read_attributes(b, pool)? })
        })
        .collect()
}

/// Reads a count and that many attributes at the cursor, e.g. those of a `Code` attribute.
pub fn read_attributes(b: &mut Bytes, pool: &Pool) -> Result<Vec<RawAttribute>, String> {
    (0..b.u2()?)
        .map(|_| {
            let name = pool.read_utf8(b.u2()?)?;
            let n = b.u4()? as usize;
            Ok(RawAttribute { name, body: b.take(n)?.to_vec() })
        })
        .collect()
}

/// Reads the constant pool at the cursor, every entry kept.
fn pool(b: &mut Bytes) -> Result<Pool, String> {
    let count = usize::from(b.u2()?);
    let mut entries = Vec::with_capacity(count);
    while entries.len() + 1 < count {
        let tag = b.take(1)?[0];
        let entry = match tag {
            1 => {
                let n = usize::from(b.u2()?);
                let bytes = b.take(n)?;
                let units = decode_units(bytes).filter(|units| encode(units) == bytes);
                Entry::Utf8(units.ok_or("a malformed Utf8 constant")?.into())
            }
            3 => Entry::Integer(b.u4()? as i32),
            4 => Entry::Float(b.u4()?),
            5 => Entry::Long((u64::from(b.u4()?) << 32 | u64::from(b.u4()?)) as i64),
            6 => Entry::Double(u64::from(b.u4()?) << 32 | u64::from(b.u4()?)),
            7 => Entry::Class(b.u2()?),
            8 => Entry::String(b.u2()?),
            9 => Entry::Fieldref(b.u2()?, b.u2()?),
            10 => Entry::Methodref(b.u2()?, b.u2()?),
            11 => Entry::InterfaceMethodref(b.u2()?, b.u2()?),
            12 => Entry::NameAndType(b.u2()?, b.u2()?),
            15 => Entry::MethodHandle(b.take(1)?[0], b.u2()?),
            16 => Entry::MethodType(b.u2()?),
            17 => Entry::Dynamic(b.u2()?, b.u2()?),
            18 => Entry::InvokeDynamic(b.u2()?, b.u2()?),
            19 => Entry::Module(b.u2()?),
            20 => Entry::Package(b.u2()?),
            _ => return Err(format!("constant tag {tag}")),
        };
        entries.push(entry);
        if matches!(tag, 5 | 6) {
            entries.push(Entry::Gap);
        }
    }
    Ok(Pool::read(entries))
}

impl Pool {
    /// Reads `Utf8` entry `i` as text, lone surrogates as escaped units; refuses another entry.
    pub fn read_utf8(&self, i: u16) -> Result<String, String> {
        let Some(Entry::Utf8(units)) = self.entry(i) else { return Err(format!("constant #{i} is no Utf8")) };
        Ok(String::from_utf16(units).unwrap_or_else(|_| format!("{units:x?}")))
    }

    /// Reads `Class` entry `i` as its internal name; refuses another entry.
    pub fn read_class(&self, i: u16) -> Result<String, String> {
        let Some(&Entry::Class(n)) = self.entry(i) else { return Err(format!("constant #{i} is no Class")) };
        self.read_utf8(n)
    }
}
