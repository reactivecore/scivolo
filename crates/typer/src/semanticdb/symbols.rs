// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/semanticdb/SemanticSymbolBuilder.scala
//   compiler/src/dotty/tools/dotc/semanticdb/Scala3.scala

use super::overloads::{is_field, is_java, is_var, overload_index};
use names::java_chars::{is_java_identifier_part, is_java_identifier_start};
use names::nme;
use rustc_hash::{FxHashMap, FxHashSet};
use tasty::{Kind, NameKind, SymbolId, Type, Universe};

/// The prefix of the names of local symbols.
const LOCAL_PREFIX: &str = "local";

/// The name of the empty package, which owns the top-level definitions outside a package clause.
const EMPTY_PACKAGE: &str = "_empty_/";

/// The constructor's name as the names of its default getters spell it.
pub const MANGLED_CONSTRUCTOR: &str = "$lessinit$greater";

/// The SemanticDB names of the symbols of one document, numbering its local symbols
/// (dotty's `SemanticSymbolBuilder`).
#[derive(Default)]
pub struct SymbolNames {
    /// The number the next new local symbol gets.
    next_local: usize,
    /// The number of each local symbol named so far.
    locals: FxHashMap<SymbolId, usize>,
    /// The local symbols named so far by the start of their definition.
    at_offset: FxHashMap<u32, Vec<SymbolId>>,
    /// The self symbols of classes, local symbols whatever their owner.
    selves: FxHashSet<SymbolId>,
    /// The start of the definitions named without a start, as primary constructors.
    starts: FxHashMap<SymbolId, u32>,
}

impl SymbolNames {
    /// Starts the names of a document whose classes have the self symbols `selves` and whose
    /// symbols named without a start have the starts `starts`.
    pub fn new(selves: impl IntoIterator<Item = SymbolId>, starts: FxHashMap<SymbolId, u32>) -> SymbolNames {
        SymbolNames { selves: selves.into_iter().collect(), starts, ..SymbolNames::default() }
    }

    /// Names `sym`, whose definition starts at offset `start` if known: a global symbol by its
    /// owners and descriptor (`global_name`), a local one `localN`, numbered in the order local
    /// symbols are first named, one with the name and start of one named before by its number
    /// (dotty's `symbolName`, `localIdx`).
    pub fn name(&mut self, u: &mut Universe, sym: SymbolId, start: Option<u32>) -> String {
        if is_global(u, sym) && !self.selves.contains(&sym) {
            return global_name(u, sym);
        }
        format!("{LOCAL_PREFIX}{}", self.local_index(u, sym, start))
    }

    /// Determines whether `sym` is the self symbol of a class (dotty's `isSelfSym`).
    pub fn is_self(&self, sym: SymbolId) -> bool {
        self.selves.contains(&sym)
    }

    /// Names a symbol of the document that has no symbol of the compiler, as the class of a
    /// refinement: the next `localN`.
    pub fn fresh_local(&mut self) -> String {
        self.next_local += 1;
        format!("{LOCAL_PREFIX}{}", self.next_local - 1)
    }

    /// Names the fake parameter or type parameter `name` of `owner`: `owner`'s name with `name`
    /// in the brackets `open` and `close` appended, nothing before them for the root, which
    /// stands for no owner (dotty's `symbolName` of a `FakeSymbol`).
    pub fn fake_param_name(
        &mut self,
        u: &mut Universe,
        owner: SymbolId,
        name: &str,
        open: char,
        close: char,
    ) -> String {
        let mut out = if owner == u.root() { String::new() } else { self.name(u, owner, None) };
        out.push(open);
        out.push_str(&quoted(name));
        out.push(close);
        out
    }

    /// Names parameter `param` of method `method`: `method`'s name with `(param)` appended if it
    /// is global, else the name of a local term parameter named so far that `method` owns, else
    /// `<?>` (dotty's `funParamSymbol`).
    pub fn param_name(&mut self, u: &mut Universe, method: SymbolId, param: &str) -> String {
        if is_global(u, method) {
            return format!("{}({param})", global_name(u, method));
        }
        let owned = |s: &SymbolId| {
            let s = u.symbol(*s);
            s.is_term() && s.owner == Some(method) && s.name == param
        };
        let found = self.locals.keys().filter(|s| owned(s)).map(|s| self.locals[s]).min();
        found.map_or_else(|| "<?>".to_owned(), |i| format!("{LOCAL_PREFIX}{i}"))
    }

    /// Numbers local symbol `sym`: as before, as a symbol of the same name and start, or anew.
    fn local_index(&mut self, u: &Universe, sym: SymbolId, start: Option<u32>) -> usize {
        if let Some(&i) = self.locals.get(&sym) {
            return i;
        }
        let start = start.or_else(|| self.starts.get(&sym).copied());
        let name = &u.symbol(sym).name;
        let same = start.and_then(|p| self.at_offset.get(&p)?.iter().find(|&&s| u.symbol(s).name == *name));
        if let Some(i) = same.and_then(|s| self.locals.get(s)) {
            return *i;
        }
        let i = self.next_local;
        self.next_local += 1;
        self.locals.insert(sym, i);
        if let Some(p) = start {
            self.at_offset.entry(p).or_default().push(sym);
        }
        i
    }
}

/// Determines whether `sym` gets a global name: a package, or a symbol of a global owner that is
/// a parameter or owned by a class, a package, a type or a type parameter that is no match type,
/// as a refinement's member (dotty's `isGlobal`).
pub fn is_global(u: &Universe, sym: SymbolId) -> bool {
    let s = u.symbol(sym);
    if s.kind == Kind::Package {
        return true;
    }
    let Some(owner) = s.owner else { return false };
    let param = matches!(s.kind, Kind::Param | Kind::TypeParam);
    let member = match u.symbol(owner).kind {
        Kind::Class | Kind::Package => true,
        Kind::Type | Kind::TypeParam => !defines_match_type(u, owner),
        _ => false,
    };
    (param || member) && is_global(u, owner)
}

/// Determines whether type member `t`'s upper bound is a match type, also as a type lambda's
/// result (dotty's `info.hiBound.isMatch`).
fn defines_match_type(u: &Universe, t: SymbolId) -> bool {
    let Some(mut hi) = u.known_info(t) else { return false };
    loop {
        match *u.ty(hi) {
            Type::Alias(x) | Type::Bounds(_, x) => hi = x,
            Type::Lambda { result, .. } => hi = result,
            Type::Match { .. } => return true,
            _ => return false,
        }
    }
}

/// Names `sym` by its owners and descriptor, also a local symbol: a package `p/`, a type `T#`,
/// a method or a `var` `m().` with `(+n)` inside the parentheses for the n-th overload, a term
/// `t.`, a type parameter `[T]`, a parameter `(p)`; an object's class as the object, the members
/// of a Java class's object as those of the class, a refinement's members as those of the type
/// it defines (dotty's `addSymName`).
pub fn global_name(u: &mut Universe, sym: SymbolId) -> String {
    let mut out = String::new();
    add_global_name(u, &mut out, sym);
    out
}

fn add_global_name(u: &mut Universe, out: &mut String, sym: SymbolId) {
    let mut owner = u.symbol(sym).owner;
    while let Some(o) = owner.filter(|&o| u.symbol(o).name == nme::REFINE_CLASS) {
        owner = u.symbol(o).owner;
    }
    match owner {
        Some(owner) if owner != u.root() => add_global_name(u, out, owner),
        Some(_) if u.symbol(sym).kind != Kind::Package => out.push_str(EMPTY_PACKAGE),
        _ => {}
    }
    add_descriptor(u, out, sym);
}

/// Appends the descriptor of `sym`, the part of its name after its owner's.
fn add_descriptor(u: &mut Universe, out: &mut String, sym: SymbolId) {
    if u.is_module_class(sym)
        && let Some(module) = u.source_module(sym)
    {
        return add_descriptor(u, out, module);
    }
    let s = u.symbol(sym);
    let (kind, mut name, mutable, field) = (s.kind, s.name.clone(), is_var(u, sym), is_field(u, sym));
    if matches!(s.name_kind, NameKind::DefaultGetter(_)) && name.starts_with(nme::CONSTRUCTOR) {
        name = name.replacen(nme::CONSTRUCTOR, MANGLED_CONSTRUCTOR, 1);
    }
    let package_owner = s.owner.is_some_and(|o| u.symbol(o).kind == Kind::Package);
    match kind {
        Kind::TypeParam => out.extend(["[", &quoted(&name), "]"]),
        Kind::Param if !field => out.extend(["(", &quoted(&name), ")"]),
        Kind::Package if sym == u.root() => out.push_str("_root_/"),
        Kind::Package if name == nme::EMPTY_PACKAGE => out.push_str(EMPTY_PACKAGE),
        Kind::Package => out.extend([&quoted(&name), "/"]),
        _ if name == nme::PACKAGE && package_owner && u.is_module(sym) => out.push_str("package."),
        _ if kind.is_type() || u.is_module(sym) && is_java(u, sym) => out.extend([&quoted(&name), "#"]),
        _ if kind == Kind::Def || mutable && !is_java(u, sym) => {
            out.extend([&quoted(&name), "("]);
            if let Some(i) = overload_index(u, sym) {
                out.push_str(&format!("+{i}"));
            }
            out.push_str(").");
        }
        _ => out.extend([&quoted(&name), "."]),
    }
}

/// Quotes `name` in backquotes unless it is a Java identifier, one of no character outside the
/// Basic Multilingual Plane, with its `$uXXXX` escapes replaced by their characters (dotty's
/// `addName`).
pub fn quoted(name: &str) -> String {
    let name = unescape_unicode(name);
    let in_bmp = |c: char| c.len_utf16() == 1;
    let mut chars = name.chars();
    let ident = chars.next().is_some_and(|c| in_bmp(c) && is_java_identifier_start(c))
        && chars.all(|c| in_bmp(c) && is_java_identifier_part(c));
    if ident { name } else { format!("`{name}`") }
}

/// Replaces the `$uXXXX` escapes of `name` by their characters (dotty's `unescapeUnicode`).
fn unescape_unicode(name: &str) -> String {
    let (mut out, mut rest) = (String::new(), name);
    while let Some(at) = rest.find("$u") {
        let hex = rest.get(at + 2..at + 6).filter(|h| h.chars().all(|c| c.is_ascii_hexdigit()));
        let c = hex.and_then(|h| char::from_u32(u32::from_str_radix(h, 16).ok()?));
        out.push_str(&rest[..at]);
        let skipped = if let Some(c) = c {
            out.push(c);
            6
        } else {
            out.push_str("$u");
            2
        };
        rest = &rest[at + skipped..];
    }
    out + rest
}

#[cfg(test)]
mod tests {
    use super::quoted;

    #[test]
    fn names_other_than_java_identifiers_are_quoted_after_unescaping() {
        assert_eq!(quoted("x$u0041"), "xA");
        assert_eq!(quoted("$u002B"), "`+`");
        assert_eq!(quoted("1a"), "`1a`");
        assert_eq!(quoted("a$u00"), "a$u00");
    }
}
