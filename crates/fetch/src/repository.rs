//! Maven repositories and the paths of the files in them.

use std::path::PathBuf;

use crate::pom::Module;

/// A Maven repository: a directory on this machine.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Repository {
    Local(PathBuf),
}

impl Repository {
    /// Reads repository `spec`: a `file://` URL or a directory path. Refuses other URLs.
    pub fn parse(spec: &str) -> Result<Repository, String> {
        if let Some(path) = spec.strip_prefix("file://") {
            return Ok(Repository::Local(PathBuf::from(path)));
        }
        if spec.contains("://") {
            return Err(format!("repository {spec}: only file:// repositories are supported"));
        }
        Ok(Repository::Local(PathBuf::from(spec)))
    }

    /// Returns the file at repository path `path` on this machine, if the repository has it.
    pub fn file(&self, path: &str) -> Result<Option<PathBuf>, String> {
        match self {
            Repository::Local(dir) => {
                let file = dir.join(path);
                Ok(file.is_file().then_some(file))
            }
        }
    }
}

impl std::fmt::Display for Repository {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            Repository::Local(dir) => write!(f, "file://{}", dir.display()),
        }
    }
}

/// Determines the repository path of file `name` of `module` at `version`:
/// `group/as/dirs/artifact/version/name`. Refuses parts that are empty, `.` or `..`, or hold `/`,
/// `\`, `:` or control characters.
pub fn file_path(module: &Module, version: &str, name: &str) -> Result<String, String> {
    let mut parts: Vec<&str> = module.group.split('.').collect();
    parts.extend([module.artifact.as_str(), version, name]);
    let bad = |p: &&&str| {
        let p: &str = p;
        p.is_empty()
            || p == "."
            || p == ".."
            || p.chars().any(|c| matches!(c, '/' | '\\' | ':') || c.is_control())
    };
    match parts.iter().find(bad) {
        Some(part) => {
            Err(format!("{}:{}:{version}: invalid path part `{part}`", module.group, module.artifact))
        }
        None => Ok(parts.join("/")),
    }
}
