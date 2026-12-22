// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/config/ScalaSettings.scala
//! The choices of `-Wunused` and what they enable (dotty's `WunusedHas`).

/// The choices `-Wunused:` lists and `-Wall`.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub struct Unused(u16);

/// The choices of `-Wunused`, in dotty's order.
const CHOICES: [&str; 9] =
    ["nowarn", "all", "imports", "privates", "locals", "explicits", "implicits", "params", "patvars"];

/// The bit of `-Wall`.
const WALL: u16 = 1 << CHOICES.len();

/// The bit of `-Wunused:linted`.
const LINTED: u16 = 1 << (CHOICES.len() + 1);

impl Unused {
    /// Adds the choices of `-Wunused:value`, a comma-separated list; `false` if one is none of
    /// dotty's.
    pub fn apply(&mut self, value: &str) -> bool {
        for choice in value.split(',') {
            match CHOICES.iter().position(|&c| c == choice) {
                Some(i) => self.0 |= 1 << i,
                None if choice == "linted" => self.0 |= LINTED,
                None => return false,
            }
        }
        true
    }

    /// Adds `-Wall`, which enables every choice.
    pub fn apply_wall(&mut self) {
        self.0 |= WALL;
    }

    /// Whether any choice is given: the check runs.
    pub fn any(self) -> bool {
        self.0 != 0
    }

    fn all_or(self, choice: &str) -> bool {
        let bit = |c: &str| CHOICES.iter().position(|&x| x == c).map_or(0, |i| 1 << i);
        let linted = if choice == "linted" { LINTED } else { bit(choice) };
        self.0 & (WALL | bit("all") | linted) != 0
    }

    /// Whether unused imports are reported.
    pub fn imports(self) -> bool {
        self.all_or("imports") || self.all_or("linted")
    }

    /// Whether unused private members are reported.
    pub fn privates(self) -> bool {
        self.all_or("privates") || self.all_or("linted")
    }

    /// Whether unused local definitions are reported.
    pub fn locals(self) -> bool {
        self.all_or("locals") || self.all_or("linted")
    }

    /// Whether unused explicit parameters are reported.
    pub fn explicits(self) -> bool {
        self.all_or("explicits") || self.all_or("params")
    }

    /// Whether unused implicit parameters are reported.
    pub fn implicits(self) -> bool {
        self.all_or("implicits") || self.all_or("params") || self.all_or("linted")
    }

    /// Whether unused pattern variables are reported.
    pub fn patvars(self) -> bool {
        self.all_or("patvars")
    }

    /// Whether `@nowarn` annotations that suppress nothing are reported.
    pub fn nowarn(self) -> bool {
        self.all_or("nowarn")
    }
}

#[cfg(test)]
mod tests {
    use super::Unused;

    #[test]
    fn choices_enable_their_checks() {
        let mut u = Unused::default();
        assert!(!u.any());
        assert!(u.apply("imports,patvars"));
        assert!(u.imports() && u.patvars() && !u.locals());
        let mut linted = Unused::default();
        assert!(linted.apply("linted"));
        assert!(linted.imports() && linted.privates() && linted.implicits() && !linted.explicits());
        let mut all = Unused::default();
        assert!(all.apply("all"));
        assert!(all.imports() && all.explicits() && all.patvars() && all.nowarn());
        let mut wall = Unused::default();
        wall.apply_wall();
        assert!(wall.any() && wall.locals());
        assert!(!Unused::default().apply("imports,strict-no-implicit-warn"));
    }
}
