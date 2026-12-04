//! A Maven POM as written: its fields before parents, properties and profiles apply.

mod entities;
mod read;
#[cfg(test)]
mod tests;

/// A Maven module: group and artifact id; `*` stands for any in an exclusion.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Module {
    pub group: String,
    pub artifact: String,
}

/// A module at a version, as a `<parent>` or `<relocation>` names it.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Coordinate {
    pub module: Module,
    pub version: String,
}

/// A `<dependency>` element; absent fields are empty strings, `${…}` stay unexpanded.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Dependency {
    pub module: Module,
    pub version: String,
    pub scope: String,
    /// The `<type>`.
    pub kind: String,
    pub classifier: String,
    pub optional: Option<bool>,
    pub exclusions: Vec<Module>,
}

/// A `<distributionManagement><relocation>`: the fields it names; the rest stays the project's.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Relocation {
    pub group: Option<String>,
    pub artifact: Option<String>,
    pub version: Option<String>,
}

/// A `<profile>`: its activation and what it adds when active.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Profile {
    pub id: String,
    pub active_by_default: Option<bool>,
    pub activation: Activation,
    pub dependencies: Vec<Dependency>,
    pub managed: Vec<Dependency>,
    pub properties: Vec<(String, String)>,
}

/// A profile's `<activation>` conditions, as written.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Activation {
    pub properties: Vec<(String, Option<String>)>,
    pub os_arch: Option<String>,
    pub os_family: Option<String>,
    pub os_name: Option<String>,
    pub os_version: Option<String>,
    pub jdk: Option<String>,
}

/// A POM: the project's coordinates (group and version taken from the parent when absent), its
/// parent, dependencies, managed dependencies (`<dependencyManagement>`), properties, profiles
/// and relocation.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Pom {
    pub module: Module,
    pub version: String,
    pub parent: Option<Coordinate>,
    pub packaging: Option<String>,
    pub dependencies: Vec<Dependency>,
    pub managed: Vec<Dependency>,
    pub properties: Vec<(String, String)>,
    pub profiles: Vec<Profile>,
    pub relocation: Option<Relocation>,
}

impl Pom {
    /// Reads the POM in `text` as Coursier's `PomParser` does: HTML entities such as `&copy;`
    /// accepted, elements by their local name, a repeated section's entries all kept, a repeated
    /// field's last one, texts trimmed but property values. A `<parent>` without group or
    /// artifact, or with `/` or `\` in them, is left out. Refuses a POM without group, artifact or
    /// version, a parent without version, a dependency without group or artifact, an activation
    /// property without name, and project coordinates with `/` or `\`.
    pub fn parse(text: &str) -> Result<Pom, String> {
        read::pom(text)
    }
}
