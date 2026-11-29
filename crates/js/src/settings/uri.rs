//! The URIs of `-scalajs-mapSourceURI`, with the parsing, relativization and resolution of
//! `java.net.URI` (RFC 2396).

/// A parsed URI, its components in their quoted form.
#[derive(Debug, PartialEq)]
pub struct Uri {
    scheme: Option<String>,
    /// The scheme-specific part of an opaque URI (`mailto:a@b`).
    opaque: Option<String>,
    authority: Option<String>,
    path: String,
    query: Option<String>,
    fragment: Option<String>,
}

/// The characters besides letters and digits a URI holds unquoted outside its authority.
const URIC: &str = "-_.!~*'();/?:@&=+$,";

impl Uri {
    /// Parses `s` as `new java.net.URI(s)` does; `None` where it throws `URISyntaxException`.
    pub fn parse(s: &str) -> Option<Uri> {
        let (rest, fragment) = match s.split_once('#') {
            Some((r, f)) => (r, Some(f)),
            None => (s, None),
        };
        if !fragment.is_none_or(legal) {
            return None;
        }
        let scheme_end = rest.find(|c| "/?#:".contains(c)).filter(|&i| rest[i..].starts_with(':'));
        let (scheme, ssp) = match scheme_end {
            Some(i) => (Some(&rest[..i]), &rest[i + 1..]),
            None => (None, rest),
        };
        if let Some(scheme) = scheme {
            let mut chars = scheme.chars();
            let valid = chars.next().is_some_and(|c| c.is_ascii_alphabetic())
                && chars.all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c));
            if !valid || ssp.is_empty() {
                return None;
            }
            if !ssp.starts_with('/') {
                let opaque = Some(ssp.to_owned()).filter(|s| legal(s));
                let (fragment, scheme) = (fragment.map(str::to_owned), Some(scheme.to_owned()));
                return opaque.map(|o| Uri { opaque: Some(o), scheme, fragment, ..Uri::path("") });
            }
        }
        let (hier, query) = match ssp.split_once('?') {
            Some((h, q)) => (h, Some(q)),
            None => (ssp, None),
        };
        let (authority, path) = match hier.strip_prefix("//") {
            Some(a) => a.split_at(a.find('/').unwrap_or(a.len())),
            None => ("", hier),
        };
        let authority_ok = authority.chars().all(|c| c != '/' && (c == '[' || c == ']' || uric(c)));
        if hier.starts_with("//") && authority.is_empty() && path.is_empty() && query.is_none() {
            return None;
        }
        if !authority_ok || !legal(path) || !query.is_none_or(legal) || !escapes_ok(authority) {
            return None;
        }
        Some(Uri {
            scheme: scheme.map(str::to_owned),
            opaque: None,
            authority: Some(authority.to_owned()).filter(|a| !a.is_empty()),
            path: path.to_owned(),
            query: query.map(str::to_owned),
            fragment: fragment.map(str::to_owned),
        })
    }

    /// Makes the relative URI of path `path` alone.
    pub fn path(path: &str) -> Uri {
        Uri {
            scheme: None,
            opaque: None,
            authority: None,
            path: path.to_owned(),
            query: None,
            fragment: None,
        }
    }

    /// Makes the `file:` URI of absolute path `path`, quoted as `java.io.File.toURI` does.
    pub fn file(path: &str) -> Uri {
        Uri { scheme: Some("file".to_owned()), ..Uri::path(&quote_path(path)) }
    }

    /// Relativizes `child` against `self` (`URI.relativize`): `None` where it gives `child`
    /// back, an opaque URI, another scheme or authority, or a path not under this one.
    pub fn relativize(&self, child: &Uri) -> Option<Uri> {
        let same_scheme = match (&self.scheme, &child.scheme) {
            (Some(a), Some(b)) => a.eq_ignore_ascii_case(b),
            (a, b) => a == b,
        };
        if self.opaque.is_some()
            || child.opaque.is_some()
            || !same_scheme
            || self.authority != child.authority
        {
            return None;
        }
        let (mut base, path) = (normalize(&self.path), normalize(&child.path));
        if base != path && !base.ends_with('/') {
            base.push('/');
        }
        let rest = path.strip_prefix(&base[..]).or((base == path).then_some(""))?;
        Some(Uri { query: child.query.clone(), fragment: child.fragment.clone(), ..Uri::path(rest) })
    }

    /// Resolves relative `child`, without scheme or authority, against `self` (`URI.resolve`).
    pub fn resolve(&self, child: Uri) -> Uri {
        if self.opaque.is_some() || child.opaque.is_some() || child.scheme.is_some() {
            return child;
        }
        let path = match child.path.starts_with('/') {
            true => child.path,
            false => resolve_path(&self.path, &child.path, self.scheme.is_some()),
        };
        let (scheme, authority) = (self.scheme.clone(), self.authority.clone());
        Uri { scheme, authority, path, ..child }
    }
}

impl std::fmt::Display for Uri {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if let Some(s) = &self.scheme {
            write!(f, "{s}:")?;
        }
        match &self.opaque {
            Some(ssp) => f.write_str(ssp)?,
            None => {
                if let Some(a) = &self.authority {
                    write!(f, "//{a}")?;
                }
                f.write_str(&self.path)?;
                if let Some(q) = &self.query {
                    write!(f, "?{q}")?;
                }
            }
        }
        match &self.fragment {
            Some(frag) => write!(f, "#{frag}"),
            None => Ok(()),
        }
    }
}

/// Whether URI part `s` holds only legal characters and escapes (`%` and two hex digits).
fn legal(s: &str) -> bool {
    s.chars().all(uric) && escapes_ok(s)
}

fn uric(c: char) -> bool {
    c.is_ascii_alphanumeric() || URIC.contains(c) || c == '%' || !c.is_ascii() && !quoted_other(c)
}

fn escapes_ok(s: &str) -> bool {
    let bytes = s.as_bytes();
    let hex = |i: usize| bytes.get(i).is_some_and(u8::is_ascii_hexdigit);
    bytes.iter().enumerate().all(|(i, &b)| b != b'%' || hex(i + 1) && hex(i + 2))
}

/// Whether non-ASCII `c` is quoted in a URI: a control or space character.
fn quoted_other(c: char) -> bool {
    c.is_control() || c.is_whitespace()
}

/// Quotes the characters a URI path may not hold, as `java.net.URI`'s constructors do.
fn quote_path(path: &str) -> String {
    let mut out = String::with_capacity(path.len());
    for c in path.chars() {
        let quoted = match c.is_ascii() {
            true => !(c.is_ascii_alphanumeric() || "-_.!~*'();/:@&=+$,".contains(c)),
            false => quoted_other(c),
        };
        match quoted {
            true => c.encode_utf8(&mut [0; 4]).bytes().for_each(|b| out.push_str(&format!("%{b:02X}"))),
            false => out.push(c),
        }
    }
    out
}

/// Resolves relative path `child` against path `base` (RFC 2396, 5.2 step 6).
fn resolve_path(base: &str, child: &str, absolute: bool) -> String {
    let dir = base.rfind('/').map_or("", |i| &base[..=i]);
    let path = match child.is_empty() || !dir.is_empty() || !absolute {
        true => format!("{dir}{child}"),
        false => format!("/{child}"),
    };
    normalize(&path)
}

/// Normalizes `path` as `URI.normalize`: no empty or `.` segments, no `..` after another
/// segment, a trailing slash kept.
fn normalize(path: &str) -> String {
    let absolute = path.starts_with('/');
    let mut segments: Vec<&str> = Vec::new();
    let mut trailing = path.ends_with('/');
    for s in path.split('/').filter(|s| !s.is_empty()) {
        trailing = s == "." || s == "..";
        match s {
            "." => {}
            ".." if segments.last().is_some_and(|l| *l != "..") => {
                segments.pop();
            }
            _ => segments.push(s),
        }
    }
    trailing |= path.ends_with('/');
    let mut out = String::from(if absolute { "/" } else { "" });
    if !absolute && segments.first().is_some_and(|s| s.contains(':')) {
        out.push_str("./");
    }
    out.push_str(&segments.join("/"));
    if trailing && !segments.is_empty() {
        out.push('/');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::Uri;

    fn mapped(from: &str, to: Option<&str>, file: &str) -> Option<String> {
        let rel = Uri::parse(from)?.relativize(&Uri::file(file))?;
        Some(match to {
            Some(to) => Uri::parse(to).unwrap().resolve(rel).to_string(),
            None => rel.to_string(),
        })
    }

    #[test]
    fn maps_as_dotty() {
        let file = "/w/tmp/sjs-uri/Main.scala";
        assert_eq!(mapped("file:/w/tmp/sjs-uri/", None, file).as_deref(), Some("Main.scala"));
        assert_eq!(mapped("file:/w/tmp/sjs-uri", Some("rel/x/"), file).as_deref(), Some("rel/x/Main.scala"));
        assert_eq!(mapped("file:/w/tmp/", Some("../up/"), file).as_deref(), Some("../up/sjs-uri/Main.scala"));
        assert_eq!(
            mapped("file:/w/tmp/sjs-uri/Main.scala", Some("http://h/a/b"), file).as_deref(),
            Some("http://h/a/")
        );
        assert_eq!(
            mapped("file:///w/", Some("https://example.com/src/"), file).as_deref(),
            Some("https://example.com/src/tmp/sjs-uri/Main.scala")
        );
        assert_eq!(mapped("file:/nowhere/", None, file), None);
        assert_eq!(mapped("a_b", None, file), None);
        assert_eq!(mapped("file:/w/tm", None, file), None);
    }

    #[test]
    fn refuses_what_java_refuses() {
        for bad in ["a{b", "a b", ":x", "file:", "%zz", "http://"] {
            assert_eq!(Uri::parse(bad), None, "{bad}");
        }
        assert_eq!(Uri::file("/a b/%.scala").to_string(), "file:/a%20b/%25.scala");
    }
}
