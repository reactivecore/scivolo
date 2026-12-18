//! The build mode of an executable, as Scala Native's `build.Mode` names it.

use crate::R;
use clap::ValueEnum;

const DEBUG_MODE: &str = "scala.scalanative.meta.linktimeinfo.debugMode";
const RELEASE_MODE: &str = "scala.scalanative.meta.linktimeinfo.releaseMode";

/// The environment variable naming the mode of a build that sets none.
const MODE_VAR: &str = "SCALANATIVE_MODE";

/// The build mode, which sets the link-time values `LinktimeInfo.debugMode` and `releaseMode`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum Mode {
    Debug,
    ReleaseFast,
    ReleaseSize,
    #[value(alias = "release")]
    ReleaseFull,
}

impl Mode {
    /// Determines the mode named `name` in a `//> using nativeMode` directive of `file`; refuses
    /// a name Scala Native's `Mode.apply` does not know.
    pub fn named(name: &str, file: &str) -> R<Mode> {
        Mode::from_str(name, false).map_err(|_| format!("{file}: unknown `//> using nativeMode {name}`"))
    }

    /// Determines the mode of a build that sets none: that of `SCALANATIVE_MODE` if it is set
    /// and not empty, else debug (Scala Native's `Discover.mode`, the default of sbt-scala-native
    /// and scala-cli). Refuses a name Scala Native's `Mode.apply` does not know.
    pub fn discovered() -> R<Mode> {
        match std::env::var(MODE_VAR) {
            Ok(name) if !name.is_empty() => {
                Mode::from_str(&name, false).map_err(|_| format!("unknown mode {MODE_VAR}={name}"))
            }
            _ => Ok(Mode::Debug),
        }
    }

    /// Determines the value of link-time property `name` if the mode sets it: `debugMode` or
    /// `releaseMode` (Scala Native's `LinktimeValueResolver`).
    pub fn property(self, name: &str) -> Option<bool> {
        match name {
            DEBUG_MODE => Some(self == Mode::Debug),
            RELEASE_MODE => Some(self != Mode::Debug),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{DEBUG_MODE, Mode, RELEASE_MODE};

    #[test]
    fn names_the_modes_as_scala_native() {
        assert_eq!(Mode::named("release", "a.scala"), Ok(Mode::ReleaseFull));
        assert_eq!(Mode::named("release-size", "a.scala"), Ok(Mode::ReleaseSize));
        assert!(Mode::named("fast", "a.scala").is_err());
    }

    #[test]
    fn sets_debug_and_release_mode() {
        let values = |m: Mode| (m.property(DEBUG_MODE), m.property(RELEASE_MODE));
        assert_eq!(values(Mode::Debug), (Some(true), Some(false)));
        assert_eq!(values(Mode::ReleaseSize), (Some(false), Some(true)));
        assert_eq!(Mode::Debug.property("scala.scalanative.meta.linktimeinfo.is32BitPlatform"), None);
    }
}
