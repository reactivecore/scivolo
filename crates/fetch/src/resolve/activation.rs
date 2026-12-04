// Derived from Coursier 2.1.26 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   modules/core/shared/src/main/scala/coursier/core/Activation.scala
//   modules/core/shared/src/main/scala/coursier/core/Resolution.scala (profileIsActive0)

use super::properties::Properties;
use crate::pom::{Activation, Profile};
use crate::version::Version;

/// The Java version `<jdk>` conditions are tested against, where Coursier takes that of the JVM
/// running it.
const JDK_VERSION: &str = "21";

/// The OS families an OS belongs to when its name contains them.
const NAMED_FAMILIES: [&str; 6] = ["windows", "os/2", "netware", "mac", "os/400", "openvms"];

/// The other OS families Coursier knows; an unknown family name matches as part of the OS name.
const OTHER_FAMILIES: [&str; 5] = ["dos", "tandem", "unix", "win9x", "z/os"];

/// Determines whether `profile` is active: by `<activeByDefault>true</activeByDefault>`, else when
/// its activation has conditions and all hold against `props`, this machine's OS and Java
/// [`JDK_VERSION`].
pub fn is_active(profile: &Profile, props: &Properties) -> bool {
    if profile.active_by_default == Some(true) {
        return true;
    }
    let a = &profile.activation;
    *a != Activation::default() && properties_hold(a, props) && os_holds(a) && jdk_holds(a)
}

/// Whether the `<property>` conditions of `a` hold: `name` set, `!name` unset, `value` equal,
/// `!value` absent or different.
fn properties_hold(a: &Activation, props: &Properties) -> bool {
    a.properties.iter().all(|(name, value)| match (name.strip_prefix('!'), value) {
        (Some(unset), _) => !props.contains_key(unset),
        (None, None) => props.contains_key(name),
        (None, Some(v)) => match v.strip_prefix('!') {
            Some(other) => props.get(name).is_none_or(|found| found != other),
            None => props.get(name) == Some(v),
        },
    })
}

/// Whether the `<os>` conditions of `a` hold on this machine, with Java's names for it.
fn os_holds(a: &Activation) -> bool {
    let lower = |s: &Option<String>| s.as_ref().map(|s| s.to_lowercase());
    let (name, arch) = java_os();
    let families = families(name);
    let arch_ok = lower(&a.os_arch).is_none_or(|want| {
        let want = if want == "x86-64" { "x86_64".to_owned() } else { want };
        want == arch
    });
    let family_ok = lower(&a.os_family).is_none_or(|f| {
        let known = NAMED_FAMILIES.contains(&&*f) || OTHER_FAMILIES.contains(&&*f);
        if known { families.contains(&&*f) } else { name.contains(&*f) }
    });
    arch_ok && family_ok && lower(&a.os_name).is_none_or(|n| n == name) && a.os_version.is_none()
}

/// This machine's OS name and architecture, lowercased, as Java's `os.name` and `os.arch` give them.
fn java_os() -> (&'static str, &'static str) {
    let name = match std::env::consts::OS {
        "macos" => "mac os x",
        "windows" => "windows",
        other => other,
    };
    let arch = match (std::env::consts::OS, std::env::consts::ARCH) {
        ("linux" | "windows", "x86_64") => "amd64",
        (_, arch) => arch,
    };
    (name, arch)
}

/// The OS families of OS `name`, as Coursier's `Os.families` with Java's path separator.
fn families(name: &str) -> Vec<&'static str> {
    let mut families: Vec<_> = NAMED_FAMILIES.into_iter().filter(|f| name.contains(f)).collect();
    if cfg!(windows) && !name.contains("netware") {
        families.push("dos");
    }
    if !cfg!(windows) && !name.contains("openvms") && (!name.contains("mac") || name.ends_with('x')) {
        families.push("unix");
    }
    families
}

/// Whether the `<jdk>` condition of `a` holds for [`JDK_VERSION`]: an interval such as `[1.8,)`
/// that contains it, or a version equal to it or a prefix of it before a `.`.
fn jdk_holds(a: &Activation) -> bool {
    let Some(jdk) = &a.jdk else { return true };
    let Some(inner) = jdk.strip_prefix(['[', '(']) else {
        return JDK_VERSION == jdk || JDK_VERSION.starts_with(&format!("{jdk}."));
    };
    let Some((from, to)) = inner[..inner.len().saturating_sub(1)].split_once(',') else { return false };
    let version = |v: &str| (!v.trim().is_empty()).then(|| Version::parse(v.trim()).ok()).flatten();
    let current = Version::parse(JDK_VERSION).expect("a fixed version");
    let above = version(from).is_none_or(|f| if jdk.starts_with('[') { current >= f } else { current > f });
    let below = version(to).is_none_or(|t| if jdk.ends_with(']') { current <= t } else { current < t });
    above && below
}
