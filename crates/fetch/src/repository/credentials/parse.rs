// Derived from Coursier 2.1.26 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   modules/util/jvm/src/main/scala/coursier/parse/CredentialsParser.scala
//   modules/util/jvm/src/main/scala/coursier/credentials/FileCredentials.scala (parse)
//   modules/cache/jvm/src/main/scala/coursier/cache/CacheUrl.scala (BasicRealm)

use super::Credentials;
use super::properties::parse_properties;

/// The suffix of the property that starts an entry of a credentials file.
const USERNAME: &str = ".username";

/// Reads credentials lines `host(realm) user:password` from `origin`, the realm optional, as
/// Coursier's `CredentialsParser`: the host is letters, digits, `.` and `-`; the realm runs to
/// the last `)` that spaces follow; the user to the first `:`. Refuses other lines by number,
/// without echoing them.
pub fn parse_credentials(text: &str, origin: &str) -> Result<Vec<Credentials>, String> {
    let lines = text.lines().map(|l| l.trim_start_matches(char::is_whitespace)).filter(|l| !l.is_empty());
    let entry =
        |(n, line)| entry(line).ok_or_else(|| format!("{origin}: malformed credentials in line {}", n + 1));
    lines.enumerate().map(entry).collect()
}

/// Reads one credentials line, if it is well-formed.
fn entry(line: &str) -> Option<Credentials> {
    let host_len =
        line.find(|c: char| !(c.is_ascii_alphanumeric() || c == '.' || c == '-')).unwrap_or(line.len());
    let (host, rest) = line.split_at(host_len);
    let with_realm = rest.strip_prefix('(').and_then(|inner| {
        inner
            .rmatch_indices(')')
            .find_map(|(i, _)| Some((Some(&inner[..i]), user_password(&inner[i + 1..])?)))
    });
    let (realm, (user, password)) = with_realm.or_else(|| Some((None, user_password(rest)?)))?;
    let (host, realm) = (host.to_owned(), realm.map(str::to_owned));
    let (user, password) = (user.to_owned(), password.to_owned());
    Some(Credentials { host, user, password, realm, auto: true, https_only: false })
}

/// Reads ` user:password` after a host or realm: one space or more, a user not starting with
/// `:`, the first `:`, the password.
fn user_password(text: &str) -> Option<(&str, &str)> {
    let after = text.trim_start_matches(' ');
    if after.len() == text.len() || after.starts_with(':') {
        return None;
    }
    after.split_once(':')
}

/// Reads the credentials in properties `text` from `origin`: for each `PREFIX.username`,
/// `PREFIX.password` and `PREFIX.host`, optional `PREFIX.realm`, `PREFIX.auto` and
/// `PREFIX.https-only`; the prefixes in sorted order. Refuses entries without password or host
/// and flags other than `true` or `false`.
pub fn parse_file(text: &str, origin: &str) -> Result<Vec<Credentials>, String> {
    let props = parse_properties(text).map_err(|e| format!("{origin}: {e}"))?;
    let get = |p: &str, key: &str| {
        props.iter().rev().find(|(k, _)| *k == format!("{p}{key}")).map(|(_, v)| v.clone())
    };
    let mut prefixes: Vec<&str> = props.iter().filter_map(|(k, _)| k.strip_suffix(USERNAME)).collect();
    prefixes.sort_unstable();
    prefixes.dedup();
    let entry = |p: &str| {
        let missing = |what: &str| format!("{origin}: property {p}.{what} not found");
        let flag = |key: &str, default: bool| match get(p, key).as_deref() {
            None => Ok(default),
            Some(v) if v.eq_ignore_ascii_case("true") => Ok(true),
            Some(v) if v.eq_ignore_ascii_case("false") => Ok(false),
            Some(v) => Err(format!("{origin}: property {p}{key} is {v:?}, not true or false")),
        };
        Ok(Credentials {
            user: get(p, USERNAME).unwrap_or_default(),
            password: get(p, ".password").ok_or_else(|| missing("password"))?,
            host: get(p, ".host").ok_or_else(|| missing("host"))?,
            realm: get(p, ".realm"),
            auto: flag(".auto", true)?,
            https_only: flag(".https-only", false)?,
        })
    };
    prefixes.into_iter().map(entry).collect()
}

/// Reads the realm of a `WWW-Authenticate: Basic realm="…"` challenge, as Coursier's
/// `BasicRealm`: the parameters are `name="value"`, separated by commas, the value without `"`.
pub fn basic_realm(challenge: &str) -> Option<String> {
    let (scheme, mut params) = challenge.trim().split_once(' ')?;
    if !scheme.eq_ignore_ascii_case("basic") {
        return None;
    }
    loop {
        let (name, rest) = params.trim_start().split_once("=\"")?;
        let (value, rest) = rest.split_once('"')?;
        if name.eq_ignore_ascii_case("realm") {
            return Some(value.to_owned());
        }
        params = rest.trim_start().strip_prefix(',')?;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_credentials_lines_as_coursier() {
        let text = "  repo.example.com(Sonatype Nexus (a)) alice:s3:cret\nother  bob :pw\n";
        let lines = parse_credentials(text, "t").unwrap();
        assert_eq!(
            format!("{lines:?}"),
            "[repo.example.com(Sonatype Nexus (a)) alice:****, other bob :****]"
        );
        assert_eq!(lines[0].password, "s3:cret");
        for bad in ["nohost", "h :pw", "repo:8443 alice:pw", "h(r)alice:pw"] {
            assert_eq!(parse_credentials(bad, "t").unwrap_err(), "t: malformed credentials in line 1");
        }
    }

    #[test]
    fn reads_credentials_files_as_coursier() {
        let text = "b.username=bob\nb.password=pw\nb.host=h\nb.https-only=true\nb.auto=false\n\
                    a.username=alice\na.password=s3cret\na.host=repo.example.com\na.realm=Nexus\n";
        let creds = parse_file(text, "f").unwrap();
        assert_eq!((creds[0].user.as_str(), creds[0].realm.as_deref()), ("alice", Some("Nexus")));
        assert!(creds[0].auto && !creds[0].https_only && !creds[1].auto && creds[1].https_only);
        assert!(parse_file("x.username=u\nx.host=h", "f").unwrap_err().contains("x.password not found"));
        assert!(
            parse_file("x.username=u\nx.host=h\nx.password=p\nx.auto=yes", "f")
                .unwrap_err()
                .contains("x.auto")
        );
    }

    #[test]
    fn reads_the_realm_of_a_challenge() {
        assert_eq!(basic_realm("Basic realm=\"Sonatype Nexus\"").as_deref(), Some("Sonatype Nexus"));
        assert_eq!(basic_realm("BASIC charset=\"UTF-8\", realm=\"R\"").as_deref(), Some("R"));
        assert_eq!(basic_realm("Basic realm=\"Acme, Inc.\"").as_deref(), Some("Acme, Inc."));
        assert_eq!(basic_realm("Bearer realm=\"R\""), None);
    }
}
