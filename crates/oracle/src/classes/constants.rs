//! The constant pool entries of a class file as text without pool indexes.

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

/// A class file's constant pool with its bootstrap methods as text.
pub struct Constants<'a> {
    pub pool: &'a Pool,
    pub bootstraps: Vec<String>,
}

impl<'a> Constants<'a> {
    /// Reads the bootstrap methods of `BootstrapMethods` attribute `body` (empty without one).
    pub fn new(pool: &'a Pool, body: Option<&[u8]>) -> Result<Constants<'a>, String> {
        let mut c = Constants { pool, bootstraps: Vec::new() };
        let Some(body) = body else { return Ok(c) };
        let mut b = Bytes::new(body, 0);
        for _ in 0..b.u2()? {
            let handle = c.text(b.u2()?);
            let args = (0..b.u2()?).map(|_| Ok(c.text(b.u2()?))).collect::<Result<Vec<_>, String>>()?;
            c.bootstraps.push(format!("{handle} [{}]", args.join(", ")));
        }
        Ok(c)
    }

    /// Formats entry `i` as `javap` comments it, e.g. `Method A.f:()V` or `int 3`; a call site
    /// or dynamic constant with its bootstrap method.
    pub fn text(&self, i: u16) -> String {
        let p = self.pool;
        let Some(entry) = p.entry(i) else { return format!("#{i}?") };
        match *entry {
            Entry::Utf8(ref s) => utf16(s),
            Entry::Integer(v) => format!("int {v}"),
            Entry::Float(v) => format!("float {} ({v:#x})", f32::from_bits(v)),
            Entry::Long(v) => format!("long {v}"),
            Entry::Double(v) => format!("double {} ({v:#x})", f64::from_bits(v)),
            Entry::Gap => "gap".into(),
            Entry::Class(n) => format!("class {}", p.text(n)),
            Entry::String(s) => format!("String {}", self.text(s)),
            Entry::Fieldref(..) => format!("Field {}", self.member(i)),
            Entry::Methodref(..) => format!("Method {}", self.member(i)),
            Entry::InterfaceMethodref(..) => format!("InterfaceMethod {}", self.member(i)),
            Entry::NameAndType(n, d) => format!("{}:{}", p.text(n), p.text(d)),
            Entry::MethodHandle(kind, m) => {
                let kind = HANDLE_KINDS.get(usize::from(kind).wrapping_sub(1)).copied().unwrap_or("REF_?");
                format!("MethodHandle {kind} {}", self.text(m))
            }
            Entry::MethodType(d) => format!("MethodType {}", p.text(d)),
            Entry::InvokeDynamic(bsm, nt) | Entry::Dynamic(bsm, nt) => {
                let bootstrap = self.bootstraps.get(usize::from(bsm)).map_or("?", String::as_str);
                let kind = if matches!(entry, Entry::Dynamic(..)) { "Dynamic" } else { "InvokeDynamic" };
                format!("{kind} {} {bootstrap}", self.text(nt))
            }
            Entry::Module(n) => format!("module {}", p.text(n)),
            Entry::Package(n) => format!("package {}", p.text(n)),
        }
    }

    /// Formats `Class` entry `i` as its internal name, `any` for 0.
    pub fn class(&self, i: u16) -> String {
        if i == 0 { "any".into() } else { self.pool.class_name(i) }
    }

    /// Formats a `Utf8` entry, `-` for 0.
    pub fn utf8(&self, i: u16) -> String {
        if i == 0 { "-".into() } else { self.pool.text(i) }
    }

    fn member(&self, i: u16) -> String {
        let (class, name, descriptor) = self.pool.member_parts(i);
        format!("{class}.{name}:{descriptor}")
    }
}

/// Formats UTF-16 units as a quoted string, lone surrogates as escapes.
fn utf16(units: &[u16]) -> String {
    match String::from_utf16(units) {
        Ok(s) => format!("{s:?}"),
        Err(_) => format!("{units:x?}"),
    }
}
