//! The platforms libraries from Maven are built for, and the coordinates of their artifacts.

/// The Scala Native libraries never fetched besides those of the library image: scala3lib, which
/// its scalalib replaces, and windowslib, which only Windows links.
const NOT_FETCHED: [&str; 2] = ["scala3lib", "windowslib"];

/// The Scala versions of the Scala Native libraries a Scala 3 library may depend on.
const SCALA_BINARIES: [&str; 2] = ["3", "2.13"];

/// The artifacts of group `org.scala-lang` that hold Scala's standard library, which a program
/// takes in the interpreter's version: Scala 2.13's, Scala 3's, and Scala 3's for Scala.js.
const SCALA_LIBRARY: [&str; 3] = ["scala-library", "scala3-library_3", "scala3-library_sjs1_3"];

/// The platform a program runs on, whose build of a Scala library it links.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Platform {
    /// The JVM, for `scivolo-jvm`.
    Jvm,
    /// JavaScript through Scala.js, for `scivolo-js`.
    Js,
    /// Scala Native, for `scivolo` and `scivolo-aot`.
    Native,
}

impl Platform {
    /// Returns the suffix of the artifact names of Scala 3 libraries built for this platform.
    pub fn suffix(self) -> &'static str {
        match self {
            Platform::Jvm => "_3",
            Platform::Js => "_sjs1_3",
            Platform::Native => "_native0.5_3",
        }
    }

    /// Returns the Maven coordinate of `dep`: `g::a::v` and `g::a:v` name the library
    /// `g:a<suffix>:v` of this platform; `g:a:v` stays. A comma stands only inside a version
    /// range; parameters such as `,exclude=…` are refused.
    pub fn coordinate(self, dep: &str) -> Result<String, String> {
        let parts: Vec<&str> = dep.split(':').collect();
        let range = |v: &str| v.starts_with(['[', '(']) && v.ends_with([']', ')']);
        let named = |ps: &[&str]| {
            ps.iter().all(|p| !p.is_empty() && !p.contains(['=', '%']) && (!p.contains(',') || range(p)))
        };
        match parts[..] {
            [g, "", a, "", v] | [g, "", a, v] if named(&[g, a, v]) => {
                Ok(format!("{g}:{a}{}:{v}", self.suffix()))
            }
            [g, a, v] if named(&[g, a, v]) => Ok(dep.to_owned()),
            _ => Err(format!(
                "{dep}: expected group::artifact::version, group::artifact:version or group:artifact:version"
            )),
        }
    }

    /// Returns the `scivolo-fetch` options that leave out the Scala library and the platform's
    /// libraries the program links anyway: the Scala Native libraries of the library image, or
    /// the Scala.js libraries `scivolo-js` links.
    pub fn fetch_options(self) -> Vec<String> {
        let platform: Vec<String> = match self {
            Platform::Jvm => Vec::new(),
            Platform::Js => {
                crate::SCALA_JS_LIBS.iter().map(|(lib, _)| format!("org.scala-js:{lib}")).collect()
            }
            Platform::Native => (crate::LIBS.iter().chain(&NOT_FETCHED))
                .flat_map(|lib| SCALA_BINARIES.map(|b| format!("org.scala-native:{lib}_native0.5_{b}")))
                .collect(),
        };
        let excluded = SCALA_LIBRARY.iter().map(|lib| format!("org.scala-lang:{lib}")).chain(platform);
        excluded.flat_map(|e| ["--exclude".to_owned(), e]).collect()
    }

    /// Returns the extension of the files a library of this platform holds and others do not,
    /// with their name: NIR, Scala.js IR; none for the JVM.
    pub fn marker(self) -> Option<(&'static str, &'static str)> {
        match self {
            Platform::Jvm => None,
            Platform::Js => Some((".sjsir", "Scala.js IR")),
            Platform::Native => Some((".nir", "NIR")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Platform::{self, Js, Jvm, Native};

    #[test]
    fn scala_coordinates_name_native_artifacts() {
        let native = Ok("com.lihaoyi:geny_native0.5_3:1.1.0".to_owned());
        assert_eq!(Native.coordinate("com.lihaoyi::geny::1.1.0"), native);
        assert_eq!(Native.coordinate("com.lihaoyi::geny:1.1.0"), native);
        assert_eq!(Native.coordinate("org.x:y:1"), Ok("org.x:y:1".into()));
        let malformed = ["geny", "a::b", "a::b:", "a::b:1,", "a::b:1,intransitive"];
        assert!(malformed.iter().all(|d| Native.coordinate(d).is_err()));
        assert_eq!(Native.coordinate("a:b:[1.0,2.0)"), Ok("a:b:[1.0,2.0)".into()));
        assert!(
            Native.coordinate("a::b:1,exclude=c%d").is_err() && Native.coordinate("a:b,url=x:1").is_err()
        );
    }

    #[test]
    fn scala_coordinates_name_the_artifacts_of_each_platform() {
        let name = |p: Platform| p.coordinate("com.lihaoyi::upickle::4.4.3").unwrap();
        assert_eq!(name(Jvm), "com.lihaoyi:upickle_3:4.4.3");
        assert_eq!(name(Js), "com.lihaoyi:upickle_sjs1_3:4.4.3");
        assert_eq!(name(Native), "com.lihaoyi:upickle_native0.5_3:4.4.3");
        assert_eq!(Js.coordinate("org.x:y_sjs1_3:1"), Ok("org.x:y_sjs1_3:1".into()));
        assert!(Jvm.coordinate("a::b").is_err());
    }

    #[test]
    fn fetching_leaves_out_the_libraries_each_platform_links_anyway() {
        let excluded = |p: Platform| p.fetch_options().into_iter().skip(1).step_by(2).collect::<Vec<_>>();
        let scala = ["org.scala-lang:scala-library", "org.scala-lang:scala3-library_3"];
        assert!(scala.iter().all(|s| excluded(Jvm).contains(&s.to_string())));
        let toolkit = |e: &String| e.ends_with(":*") || e.starts_with("org.scala-lang:toolkit");
        assert!([Jvm, Js, Native].into_iter().all(|p| !excluded(p).iter().any(toolkit)));
        assert!(excluded(Js).contains(&"org.scala-js:scalajs-library_2.13".to_owned()));
        assert!(excluded(Native).contains(&"org.scala-native:nativelib_native0.5_3".to_owned()));
    }
}
