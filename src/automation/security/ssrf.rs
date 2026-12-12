//! DNS-pinned SSRF-safe outbound HTTP policy (SEC-201).
//!
//! Resolves DNS up front, validates every returned IP against loopback, RFC1918,
//! link-local / cloud metadata (169.254.169.254), ULA, CGNAT, and IPv4-mapped IPv6
//! bypasses, disables HTTP redirects by default, and pins the validated socket
//! addresses onto `laravel::http::client::Client` to prevent DNS rebinding.

use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::time::Duration;

use laravel::http::client::{Client, reqwest};
use thiserror::Error;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum SsrfError {
    #[error("outbound URL is invalid")]
    InvalidUrl,
    #[error("outbound URL scheme `{0}` is not allowed (only http and https are permitted)")]
    DisallowedScheme(String),
    #[error("outbound URL must not embed credentials")]
    EmbeddedCredentials,
    #[error("outbound destination `{0}` is blocked by SSRF policy")]
    BlockedDestination(String),
    #[error("outbound host `{0}` could not be resolved")]
    DnsResolutionFailed(String),
}

pub fn allowlist_from_env() -> Vec<String> {
    std::env::var("AUTOMATION_HTTP_ALLOWLIST")
        .unwrap_or_default()
        .split(',')
        .map(|entry| entry.trim().to_ascii_lowercase())
        .filter(|entry| !entry.is_empty())
        .collect()
}

pub fn is_restricted_ip(address: IpAddr) -> bool {
    match address {
        IpAddr::V4(v4) => is_restricted_ipv4(v4),
        IpAddr::V6(v6) => {
            if let Some(mapped_v4) = v6.to_ipv4_mapped() {
                return is_restricted_ipv4(mapped_v4);
            }
            v6.is_loopback()
                || v6.is_unspecified()
                || v6.is_unique_local()
                || v6.is_unicast_link_local()
                || v6.is_multicast()
                || (v6.segments()[0] == 0x2001 && v6.segments()[1] == 0x0db8)
        }
    }
}

fn is_restricted_ipv4(address: Ipv4Addr) -> bool {
    let octets = address.octets();
    address.is_loopback()
        || address.is_private()
        || address.is_link_local()
        || address.is_unspecified()
        || address.is_multicast()
        || address.is_broadcast()
        || octets[0] == 0
        || octets[0] == 169
        || octets[0] >= 240
        || (octets[0] == 100 && (64..=127).contains(&octets[1]))
        || (octets[0] == 192 && octets[1] == 0 && octets[2] == 0)
        || (octets[0] == 192 && octets[1] == 0 && octets[2] == 2)
        || (octets[0] == 192 && octets[1] == 88 && octets[2] == 99)
        || (octets[0] == 198 && (18..=19).contains(&octets[1]))
        || (octets[0] == 198 && octets[1] == 51 && octets[2] == 100)
        || (octets[0] == 203 && octets[1] == 0 && octets[2] == 113)
}

fn is_explicitly_allowlisted(host: &str, port: u16, allowlist: &[String]) -> bool {
    let lower = host.to_ascii_lowercase();
    let host_port = format!("{lower}:{port}");
    allowlist
        .iter()
        .any(|entry| entry == &lower || entry == &host_port)
}

/// Validates a URL statically against SSRF rules (before DNS lookup).
pub fn validate_url(url: &str, allowlist: &[String]) -> Result<(String, u16), SsrfError> {
    let parsed = reqwest::Url::parse(url).map_err(|_| SsrfError::InvalidUrl)?;
    let scheme = parsed.scheme();
    if scheme != "https" && scheme != "http" {
        return Err(SsrfError::DisallowedScheme(scheme.to_string()));
    }

    if !parsed.username().is_empty() || parsed.password().is_some() {
        return Err(SsrfError::EmbeddedCredentials);
    }

    let host = parsed
        .host_str()
        .ok_or(SsrfError::InvalidUrl)?
        .trim_start_matches('[')
        .trim_end_matches(']')
        .to_ascii_lowercase();

    let port = parsed
        .port_or_known_default()
        .ok_or(SsrfError::InvalidUrl)?;

    if is_explicitly_allowlisted(&host, port, allowlist) {
        return Ok((host, port));
    }

    if host == "localhost"
        || host.ends_with(".localhost")
        || host.ends_with(".local")
        || host.ends_with(".internal")
        || host == "metadata.google.internal"
    {
        return Err(SsrfError::BlockedDestination(host));
    }

    if let Ok(ip) = host.parse::<IpAddr>()
        && is_restricted_ip(ip)
    {
        return Err(SsrfError::BlockedDestination(host));
    }

    Ok((host, port))
}

/// Resolves DNS, validates every returned address, and returns a DNS-pinned
/// `laravel::http::client::Client` with redirects disabled and timeout applied.
pub async fn build_pinned_client(
    url: &str,
    timeout: Duration,
    allowlist: &[String],
) -> Result<Client, SsrfError> {
    let (host, port) = validate_url(url, allowlist)?;
    let allowlisted = is_explicitly_allowlisted(&host, port, allowlist);

    let addresses = match host.parse::<IpAddr>() {
        Ok(ip) => vec![SocketAddr::new(ip, port)],
        Err(_) => tokio::net::lookup_host((host.as_str(), port))
            .await
            .map_err(|_| SsrfError::DnsResolutionFailed(host.clone()))?
            .collect::<Vec<_>>(),
    };

    if addresses.is_empty() {
        return Err(SsrfError::DnsResolutionFailed(host));
    }

    if !allowlisted && addresses.iter().any(|addr| is_restricted_ip(addr.ip())) {
        return Err(SsrfError::BlockedDestination(host));
    }

    Ok(Client::new().configure_transport(move |transport| {
        transport
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .resolve_to_addrs(&host, &addresses)
            .timeout(timeout)
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks_loopback_private_metadata_and_ipv4_mapped_ipv6() {
        let blocked = [
            "http://127.0.0.1/secret",
            "http://localhost:8000/admin",
            "http://169.254.169.254/latest/meta-data/",
            "http://10.0.0.1/internal",
            "http://172.16.0.1/internal",
            "http://192.168.1.1/router",
            "http://100.64.0.1/cgnat",
            "http://[::1]/loopback",
            "http://[::ffff:127.0.0.1]/bypass",
            "http://[::ffff:169.254.169.254]/metadata",
            "http://metadata.google.internal/computeMetadata/v1/",
            "file:///etc/passwd",
            "https://user:pass@example.com/",
        ];

        for url in blocked {
            assert!(
                validate_url(url, &[]).is_err(),
                "SSRF guard MUST block `{url}`"
            );
        }
    }

    #[test]
    fn allows_public_urls_and_explicit_operator_allowlist() {
        assert!(validate_url("https://api.example.com/v1/orders", &[]).is_ok());
        assert!(validate_url("http://127.0.0.1:9999/hook", &["127.0.0.1:9999".into()]).is_ok());
        assert!(validate_url("http://127.0.0.1:8888/hook", &["127.0.0.1:9999".into()]).is_err());
    }
}
