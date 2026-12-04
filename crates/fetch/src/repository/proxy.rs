//! The HTTP proxy for a URL, chosen from the environment as curl chooses it.

/// Determines the proxy for a request to `scheme://host` from the variables `env` returns, as
/// curl does:
///
/// - `no_proxy` / `NO_PROXY`: a comma- or space-separated list of hosts; `*` stands for every host,
///   an entry also matches its subdomains, a leading `.` is ignored. A listed host gets no proxy.
/// - `https_proxy` / `HTTPS_PROXY` for https; only `http_proxy` for http, never `HTTP_PROXY`.
/// - `all_proxy` / `ALL_PROXY` for both.
///
/// Empty variables count as unset; a proxy without a scheme is an http proxy.
pub fn proxy_for(scheme: &str, host: &str, env: impl Fn(&str) -> Option<String>) -> Option<String> {
    let var = |names: &[&str]| names.iter().find_map(|n| env(n).filter(|v| !v.trim().is_empty()));
    if let Some(list) = var(&["no_proxy", "NO_PROXY"])
        && bypasses(&list, host)
    {
        return None;
    }

    let scheme_vars: &[&str] = match scheme {
        "https" => &["https_proxy", "HTTPS_PROXY"],
        _ => &["http_proxy"],
    };
    let proxy = var(scheme_vars).or_else(|| var(&["all_proxy", "ALL_PROXY"]))?;
    let proxy = proxy.trim();
    Some(if proxy.contains("://") { proxy.to_owned() } else { format!("http://{proxy}") })
}

/// Determines whether `no_proxy` list `list` names `host` or one of its parent domains.
fn bypasses(list: &str, host: &str) -> bool {
    let host = host.to_ascii_lowercase();
    list.split([',', ' ']).map(str::trim).filter(|e| !e.is_empty()).any(|entry| {
        let entry = entry.trim_start_matches('.').to_ascii_lowercase();
        entry == "*" || host == entry || host.strip_suffix(&entry).is_some_and(|rest| rest.ends_with('.'))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pick(scheme: &str, host: &str, vars: &[(&str, &str)]) -> Option<String> {
        proxy_for(scheme, host, |n| vars.iter().find(|(k, _)| *k == n).map(|(_, v)| (*v).to_owned()))
    }

    #[test]
    fn chooses_the_proxy_as_curl() {
        let all = [("HTTPS_PROXY", "p:1"), ("ALL_PROXY", "socks5://q:2"), ("HTTP_PROXY", "r:3")];
        assert_eq!(pick("https", "repo1.maven.org", &all).as_deref(), Some("http://p:1"));
        assert_eq!(pick("http", "repo1.maven.org", &all).as_deref(), Some("socks5://q:2"));
        assert_eq!(pick("http", "a", &[("http_proxy", "h:1")]).as_deref(), Some("http://h:1"));
        assert_eq!(
            pick("https", "a", &[("https_proxy", ""), ("HTTPS_PROXY", "u:1")]).as_deref(),
            Some("http://u:1")
        );
        assert_eq!(pick("https", "a", &[]), None);
    }

    #[test]
    fn bypasses_the_hosts_no_proxy_names() {
        let vars = |list| [("https_proxy", "p:1"), ("NO_PROXY", list)];
        assert_eq!(pick("https", "repo1.maven.org", &vars(".maven.org")), None);
        assert_eq!(pick("https", "maven.org", &vars("maven.org, other")), None);
        assert_eq!(pick("https", "anything", &vars("*")), None);
        assert!(pick("https", "notmaven.org", &vars("maven.org")).is_some());
        assert!(pick("https", "maven.org.evil", &vars("maven.org")).is_some());
    }
}
