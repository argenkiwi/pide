//! Cleaning up LLM server URLs and translating them for use inside a container.

use url::Url;

/// Host name a container uses to reach the machine it runs on.
pub const CONTAINER_HOST: &str = "host.docker.internal";

/// Port used when `--host` names no port: Ollama's.
pub const DEFAULT_PORT: u16 = 11434;

/// Turns a `--host <host[:port]>` value into a server URL: always `http`, with
/// [`DEFAULT_PORT`] when no port is given.
///
/// Returns `None` unless the host is non-empty and made of letters, digits, `.`, `-` and `_`,
/// and the port, if given, is a number from 1 to 65535.
#[must_use]
pub fn parse_host_arg(arg: &str) -> Option<String> {
    let (host, port) = match arg.split_once(':') {
        Some((host, port)) => (host, Some(port)),
        None => (arg, None),
    };
    let host_ok = !host.is_empty()
        && host
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'));
    if !host_ok {
        return None;
    }
    let port = match port {
        None => DEFAULT_PORT,
        Some(port) if !port.is_empty() && port.bytes().all(|b| b.is_ascii_digit()) => {
            port.parse::<u16>().ok().filter(|&p| p != 0)?
        }
        Some(_) => return None,
    };
    Some(format!("http://{host}:{port}"))
}

/// Host names that mean "this machine" and so must be rewritten inside a container.
const LOOPBACK_HOSTS: &[&str] = &["localhost", "127.0.0.1", "[::1]"];

/// Cleans up a server URL typed by the user.
///
/// Adds `http://` when no scheme is given, and drops trailing slashes, a trailing `/v1`, any
/// query and any fragment. Returns `None` unless the result is an `http` or `https` URL with a
/// host.
#[must_use]
pub fn normalise(input: &str) -> Option<String> {
    let input = input.trim();
    let with_scheme = if input.contains("://") {
        input.to_string()
    } else {
        format!("http://{input}")
    };
    let mut url = Url::parse(&with_scheme).ok()?;
    if !matches!(url.scheme(), "http" | "https") || url.host_str().is_none_or(str::is_empty) {
        return None;
    }
    let path = url.path().trim_end_matches('/');
    let path = path.strip_suffix("/v1").unwrap_or(path).to_string();
    url.set_path(&path);
    url.set_query(None);
    url.set_fragment(None);
    Some(url.as_str().trim_end_matches('/').to_string())
}

/// Rewrites a loopback host (`localhost`, `127.0.0.1`, `::1`) to [`CONTAINER_HOST`], so the
/// container reaches the server on the host. Other URLs are returned unchanged.
#[must_use]
pub fn for_container(url: &str) -> String {
    let Ok(mut parsed) = Url::parse(url) else {
        return url.to_string();
    };
    if parsed
        .host_str()
        .is_some_and(|host| LOOPBACK_HOSTS.contains(&host))
        && parsed.set_host(Some(CONTAINER_HOST)).is_ok()
    {
        return parsed.as_str().trim_end_matches('/').to_string();
    }
    url.to_string()
}

/// Reverses [`for_container`]: rewrites [`CONTAINER_HOST`] to `localhost`, so a URL saved for the
/// container can be used from the host. Other URLs are returned unchanged.
#[must_use]
pub fn from_container(url: &str) -> String {
    let Ok(mut parsed) = Url::parse(url) else {
        return url.to_string();
    };
    if parsed.host_str() == Some(CONTAINER_HOST) && parsed.set_host(Some("localhost")).is_ok() {
        return parsed.as_str().trim_end_matches('/').to_string();
    }
    url.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_host_arg_defaults_to_the_ollama_port_over_http() {
        assert_eq!(
            parse_host_arg("localhost").as_deref(),
            Some("http://localhost:11434")
        );
        assert_eq!(
            parse_host_arg("192.168.1.20:1234").as_deref(),
            Some("http://192.168.1.20:1234")
        );
        assert_eq!(
            parse_host_arg("gpu-box.lan:65535").as_deref(),
            Some("http://gpu-box.lan:65535")
        );
    }

    #[test]
    fn parse_host_arg_rejects_malformed_values() {
        for bad in [
            "",
            ":1234",
            "host:",
            "host:0",
            "host:65536",
            "host:abc",
            "host:+80",
            "http://host",
            "host/path",
            "a b",
            "host:1:2",
        ] {
            assert_eq!(parse_host_arg(bad), None, "{bad}");
        }
    }

    #[test]
    fn from_container_reverses_for_container() {
        assert_eq!(
            from_container("http://host.docker.internal:11434"),
            "http://localhost:11434"
        );
        assert_eq!(
            from_container("http://192.168.1.20:11434"),
            "http://192.168.1.20:11434"
        );
    }

    #[test]
    fn normalise_keeps_a_clean_url() {
        assert_eq!(
            normalise("http://localhost:11434").as_deref(),
            Some("http://localhost:11434")
        );
    }

    #[test]
    fn normalise_adds_a_missing_scheme() {
        assert_eq!(
            normalise(" localhost:1234 ").as_deref(),
            Some("http://localhost:1234")
        );
    }

    #[test]
    fn normalise_drops_trailing_slashes_and_v1() {
        assert_eq!(
            normalise("https://llm.example.com/api/v1/").as_deref(),
            Some("https://llm.example.com/api")
        );
    }

    #[test]
    fn normalise_rejects_other_schemes_and_garbage() {
        assert_eq!(normalise("ftp://host"), None);
        assert_eq!(normalise("http://"), None);
        assert_eq!(normalise("not a url"), None);
    }

    #[test]
    fn for_container_rewrites_loopback_hosts() {
        assert_eq!(
            for_container("http://localhost:11434"),
            "http://host.docker.internal:11434"
        );
        assert_eq!(
            for_container("http://127.0.0.1:1234/base"),
            "http://host.docker.internal:1234/base"
        );
        assert_eq!(
            for_container("http://[::1]:8080"),
            "http://host.docker.internal:8080"
        );
    }

    #[test]
    fn for_container_leaves_other_hosts_alone() {
        assert_eq!(
            for_container("http://192.168.1.20:11434"),
            "http://192.168.1.20:11434"
        );
    }
}
