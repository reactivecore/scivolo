//! Quirks (ADR 0152): named compatibility behaviours for libraries that rely on what a standard
//! Scala compiler need not support, each on or off by default; one module per quirk.

mod enumeratum;
mod izumi_reflect;

use crate::natives::NativeFn;

/// A quirk of the registry.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Quirk {
    /// izumi-reflect's macro calls dotty compiler members by Java reflection.
    IzumiReflect,
    /// enumeratum's value enum macro asks dotty's compiler context for `-Yretain-trees`.
    Enumeratum,
}

impl Quirk {
    /// Lists every quirk.
    pub const ALL: [Quirk; 2] = [Quirk::IzumiReflect, Quirk::Enumeratum];

    /// Names the quirk as the command line does.
    pub fn name(self) -> &'static str {
        match self {
            Quirk::IzumiReflect => "izumi-reflect",
            Quirk::Enumeratum => "enumeratum",
        }
    }

    /// Determines whether the quirk is on unless switched off.
    pub fn on_by_default(self) -> bool {
        match self {
            Quirk::IzumiReflect | Quirk::Enumeratum => true,
        }
    }

    /// Finds the quirk named `name`.
    pub fn named(name: &str) -> Option<Quirk> {
        Quirk::ALL.into_iter().find(|q| q.name() == name)
    }

    fn bit(self) -> u32 {
        1 << self as u32
    }
}

/// The quirks switched on.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Quirks(u32);

impl Default for Quirks {
    fn default() -> Self {
        Quirks(Quirk::ALL.into_iter().filter(|q| q.on_by_default()).fold(0, |bits, q| bits | q.bit()))
    }
}

impl Quirks {
    /// Determines whether `quirk` is on.
    pub fn has(self, quirk: Quirk) -> bool {
        self.0 & quirk.bit() != 0
    }

    /// Switches the default quirks on by the names `on` and off by the names `off`; refuses an
    /// unknown name and a name in both.
    pub fn switched(on: &[String], off: &[String]) -> Result<Quirks, String> {
        let mut bits = Quirks::default().0;
        for (names, set) in [(on, true), (off, false)] {
            for name in names {
                let Some(q) = Quirk::named(name) else {
                    let known: Vec<_> = Quirk::ALL.iter().map(|q| q.name()).collect();
                    return Err(format!("unknown quirk `{name}`; known: {}", known.join(", ")));
                };
                if set && off.contains(name) {
                    return Err(format!("quirk `{name}` both switched on and off"));
                }
                bits = if set { bits | q.bit() } else { bits & !q.bit() };
            }
        }
        Ok(Quirks(bits))
    }
}

/// Finds the native that a quirk on in `quirks` puts in place of method `sig` of `owner`.
pub fn method(quirks: Quirks, owner: &str, sig: &str) -> Option<NativeFn> {
    let izumi = izumi_reflect::method(owner, sig).filter(|_| quirks.has(Quirk::IzumiReflect));
    izumi.or_else(|| enumeratum::method(owner, sig).filter(|_| quirks.has(Quirk::Enumeratum)))
}

#[cfg(test)]
mod tests {
    use super::{Quirk, Quirks};

    fn names(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn switches_quirks_by_name() {
        assert!(Quirks::default().has(Quirk::IzumiReflect));
        let off = Quirks::switched(&[], &names(&["izumi-reflect"])).unwrap();
        assert!(!off.has(Quirk::IzumiReflect));
        assert!(Quirks::switched(&names(&["izumi-reflect"]), &[]).unwrap().has(Quirk::IzumiReflect));
    }

    #[test]
    fn refuses_unknown_and_contradicting_names() {
        let unknown = Quirks::switched(&names(&["shapeless"]), &[]).unwrap_err();
        assert!(unknown.contains("unknown quirk `shapeless`") && unknown.contains("izumi-reflect"));
        let both = names(&["izumi-reflect"]);
        assert!(Quirks::switched(&both, &both).unwrap_err().contains("both"));
    }
}
