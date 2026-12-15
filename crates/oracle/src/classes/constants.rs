//! The constant pool entries of a class file as text without pool indexes.

use std::cell::Cell;

use classfile::{Bytes, Entry, Pool};

/// The names of method handle kinds by reference kind (JVMS §5.4.3.5), from kind 1.
const HANDLE_KINDS: [&str; 9] = [
    "REF_getField",
    "REF_getStatic",
    "REF_putField",
    "REF_putStatic",
    "REF_invokeVirtual",
    "REF_invokeStatic",
    "REF_invokeSpecial",
    "REF_newInvokeSpecial",
    "REF_invokeInterface",
];

/// A class file's constant pool with its bootstrap methods as text, and whether an attribute
/// was kept undecoded with possible pool indexes.
pub struct Constants<'a> {
    pub pool: &'a Pool,
    pub bootstraps: Vec<String>,
    pub undecoded: Cell<bool>,
}

impl<'a> Constants<'a> {
    /// Reads the bootstrap methods of `BootstrapMethods` attribute `body` (empty without one);
    /// refuses bytes after them and an argument that needs a later bootstrap method.
    pub fn new(pool: &'a Pool, body: Option<&[u8]>) -> Result<Constants<'a>, String> {
        let mut c = Constants { pool, bootstraps: Vec::new(), undecoded: Cell::new(false) };
        let Some(body) = body else { return Ok(c) };
        let mut b = Bytes::new(body, 0);
        for _ in 0..b.u2()? {
            let handle = c.text(b.u2()?)?;
            let args = (0..b.u2()?).map(|_| c.text(b.u2()?)).collect::<Result<Vec<_>, String>>()?;
            c.bootstraps.push(format!("{handle} [{}]", args.join(", ")));
        }
        if !b.done() {
            return Err("bytes after the BootstrapMethods attribute".into());
        }
        Ok(c)
    }

    /// Formats entry `i` as `javap` comments it, e.g. `Method A.f:()V` or `int 3`; a call site
    /// or dynamic constant with its bootstrap method. Refuses an index without an entry and a
    /// reference to an entry of the wrong kind.
    pub fn text(&self, i: u16) -> Result<String, String> {
        let entry = self.pool.entry(i).ok_or_else(|| format!("no constant #{i}"))?;
        Ok(match *entry {
            Entry::Utf8(ref s) => utf16(s),
            Entry::Integer(v) => format!("int {v}"),
            Entry::Float(v) => format!("float {} ({v:#x})", f32::from_bits(v)),
            Entry::Long(v) => format!("long {v}"),
            Entry::Double(v) => format!("double {} ({v:#x})", f64::from_bits(v)),
            Entry::Gap => return Err(format!("constant #{i} is the gap after a long or double")),
            Entry::Class(_) => format!("class {}", self.class(i)?),
            Entry::String(s) => {
                self.pool.read_utf8(s)?;
                format!("String {}", self.text(s)?)
            }
            Entry::Fieldref(c, nt) => format!("Field {}", self.member(c, nt)?),
            Entry::Methodref(c, nt) => format!("Method {}", self.member(c, nt)?),
            Entry::InterfaceMethodref(c, nt) => format!("InterfaceMethod {}", self.member(c, nt)?),
            Entry::NameAndType(..) => self.name_and_type(i)?,
            Entry::MethodHandle(kind, m) => {
                let kind = HANDLE_KINDS.get(usize::from(kind).wrapping_sub(1)).copied().unwrap_or("REF_?");
                let member = self.pool.entry(m);
                let member = matches!(
                    member,
                    Some(Entry::Fieldref(..) | Entry::Methodref(..) | Entry::InterfaceMethodref(..))
                );
                if !member {
                    return Err(format!("constant #{m} is no member reference"));
                }
                format!("MethodHandle {kind} {}", self.text(m)?)
            }
            Entry::MethodType(d) => format!("MethodType {}", self.utf8(d)?),
            Entry::InvokeDynamic(bsm, nt) | Entry::Dynamic(bsm, nt) => {
                let bootstrap = self.bootstraps.get(usize::from(bsm));
                let bootstrap = bootstrap.ok_or_else(|| format!("no bootstrap method {bsm} before #{i}"))?;
                let kind = if matches!(entry, Entry::Dynamic(..)) { "Dynamic" } else { "InvokeDynamic" };
                format!("{kind} {} {bootstrap}", self.name_and_type(nt)?)
            }
            Entry::Module(n) => format!("module {}", self.utf8(n)?),
            Entry::Package(n) => format!("package {}", self.utf8(n)?),
        })
    }

    /// Formats `Class` entry `i` as its internal name, `any` for 0.
    pub fn class(&self, i: u16) -> Result<String, String> {
        if i == 0 { Ok("any".into()) } else { self.pool.read_class(i) }
    }

    /// Formats a `Utf8` entry, `-` for 0.
    pub fn utf8(&self, i: u16) -> Result<String, String> {
        if i == 0 { Ok("-".into()) } else { self.pool.read_utf8(i) }
    }

    fn name_and_type(&self, i: u16) -> Result<String, String> {
        let Some(&Entry::NameAndType(n, d)) = self.pool.entry(i) else {
            return Err(format!("constant #{i} is no NameAndType"));
        };
        Ok(format!("{}:{}", self.pool.read_utf8(n)?, self.pool.read_utf8(d)?))
    }

    fn member(&self, class: u16, nt: u16) -> Result<String, String> {
        Ok(format!("{}.{}", self.pool.read_class(class)?, self.name_and_type(nt)?))
    }
}

/// Formats UTF-16 units as a quoted string, lone surrogates as escapes.
fn utf16(units: &[u16]) -> String {
    match String::from_utf16(units) {
        Ok(s) => format!("{s:?}"),
        Err(_) => format!("{units:x?}"),
    }
}
