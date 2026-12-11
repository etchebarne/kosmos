use url::Url;

/// Where a standing server listens unless it was told otherwise.
const STANDING_PORT: u16 = 7717;

/// The WebSocket addresses a typed server address may mean, likeliest first. A bare `host` or
/// `host:port` is tried over TLS and then plain, since a server inside a VPN often has no certificate.
pub fn server_urls(address: &str) -> Vec<String> {
    let typed = address.trim();
    if typed.is_empty() {
        return Vec::new();
    }
    match split_scheme(typed) {
        Some((scheme, rest)) => websocket_scheme(scheme).and_then(|known| url_with(known, rest)).into_iter().collect(),
        None => ["wss", "ws"].into_iter().filter_map(|scheme| url_with(scheme, typed)).collect(),
    }
}

fn split_scheme(typed: &str) -> Option<(&str, &str)> {
    let (scheme, rest) = typed.split_once("://")?;
    let named = scheme.starts_with(|first: char| first.is_ascii_alphabetic())
        && scheme.chars().all(|part| part.is_ascii_alphanumeric() || "+.-".contains(part));
    named.then_some((scheme, rest))
}

/// A web address means its WebSocket twin.
fn websocket_scheme(scheme: &str) -> Option<&'static str> {
    match scheme.to_ascii_lowercase().as_str() {
        "ws" | "http" => Some("ws"),
        "wss" | "https" => Some("wss"),
        _ => None,
    }
}

fn url_with(scheme: &str, rest: &str) -> Option<String> {
    let mut url = Url::parse(&format!("{scheme}://{rest}")).ok()?;
    if !names_port(rest) {
        url.set_port(Some(STANDING_PORT)).ok()?;
    }
    let host = url.host_str()?;
    Some(match url.port() {
        Some(port) => format!("{scheme}://{host}:{port}"),
        None => format!("{scheme}://{host}"),
    })
}

/// A port the scheme implies reads back as none, so whether one was typed is asked of the text.
fn names_port(rest: &str) -> bool {
    let authority = rest.split('/').next().unwrap_or(rest);
    let port = authority.rsplit_once(':').map(|(_, port)| port);
    port.is_some_and(|port| !port.is_empty() && port.bytes().all(|digit| digit.is_ascii_digit()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bare_host_is_tried_over_tls_then_plain_on_the_standing_port() {
        assert_eq!(server_urls(" home.local "), ["wss://home.local:7717", "ws://home.local:7717"]);
        assert_eq!(server_urls("100.64.0.7:9000"), ["wss://100.64.0.7:9000", "ws://100.64.0.7:9000"]);
    }

    #[test]
    fn a_scheme_is_taken_at_its_word_web_ones_meaning_their_websocket_twins() {
        assert_eq!(server_urls("ws://box:7717"), ["ws://box:7717"]);
        assert_eq!(server_urls("https://kosmos.example.com"), ["wss://kosmos.example.com:7717"]);
        assert_eq!(server_urls("wss://kosmos.example.com:443/"), ["wss://kosmos.example.com"]);
    }

    #[test]
    fn nothing_usable_gives_nothing_to_try() {
        assert_eq!(server_urls(""), Vec::<String>::new());
        assert_eq!(server_urls("ftp://box"), Vec::<String>::new());
        assert_eq!(server_urls("not a host"), Vec::<String>::new());
    }

    #[test]
    fn a_host_is_read_as_a_browser_reads_it() {
        assert_eq!(server_urls("HTTPS://Kosmos.Example.COM:8443/path?x=1"), ["wss://kosmos.example.com:8443"]);
        assert_eq!(server_urls("ws://box:80"), ["ws://box"]);
        assert_eq!(server_urls("[::1]"), ["wss://[::1]:7717", "ws://[::1]:7717"]);
        assert_eq!(server_urls("box:99999"), Vec::<String>::new());
    }
}
