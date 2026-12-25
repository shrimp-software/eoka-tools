use std::fmt;

use percent_encoding::percent_decode_str;
use url::Url;

#[derive(Clone, Eq, PartialEq)]
pub struct ProxyConfig {
    pub server: String,
    pub username: Option<String>,
    pub password: Option<String>,
    pub country: Option<String>,
}

impl ProxyConfig {
    pub fn located(&self, server: String) -> eoka::Proxy {
        let proxy = eoka::Proxy::new(server);
        match &self.country {
            Some(country) => proxy.with_country(country),
            None => proxy,
        }
    }
}

impl From<ProxyConfig> for eoka::Proxy {
    fn from(proxy: ProxyConfig) -> Self {
        let mut converted = proxy.located(proxy.server.clone());
        converted.username = proxy.username;
        converted.password = proxy.password;
        converted
    }
}

impl fmt::Debug for ProxyConfig {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ProxyConfig")
            .field("server", &self.server)
            .field("authenticated", &self.username.is_some())
            .field("country", &self.country)
            .finish()
    }
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum ProxyError {
    InvalidUrl,
    UnsupportedScheme,
    MissingHost,
    MissingPort,
    InvalidPath,
    InvalidCredentials,
    InvalidCountry,
}

impl fmt::Display for ProxyError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            Self::InvalidUrl => "proxy URL is invalid",
            Self::UnsupportedScheme => "proxy URL must use socks5:// or http://",
            Self::MissingHost => "proxy URL must include a host",
            Self::MissingPort => "proxy URL must include a port",
            Self::InvalidPath => "proxy URL cannot include a path, query, or fragment",
            Self::InvalidCredentials => {
                "proxy credentials must include both a username and password"
            }
            Self::InvalidCountry => {
                "proxy country must be a two-letter code after the URL, such as `http://host:8080 DE`"
            }
        };
        formatter.write_str(message)
    }
}

impl std::error::Error for ProxyError {}

pub fn parse_server(
    server: &str,
    username: Option<String>,
    password: Option<String>,
) -> Result<ProxyConfig, ProxyError> {
    let parsed = parse(server)?;
    if parsed.username.is_some() || parsed.password.is_some() {
        return Err(ProxyError::InvalidCredentials);
    }
    if username.is_some() != password.is_some() {
        return Err(ProxyError::InvalidCredentials);
    }
    Ok(ProxyConfig {
        server: parsed.server,
        username,
        password,
        country: None,
    })
}

pub fn parse(value: &str) -> Result<ProxyConfig, ProxyError> {
    let mut fields = value.split_whitespace();
    let address = fields.next().ok_or(ProxyError::InvalidUrl)?;
    let country = fields.next().map(parse_country).transpose()?;
    if fields.next().is_some() {
        return Err(ProxyError::InvalidCountry);
    }
    let mut proxy = if address.contains("://") {
        parse_url(address)?
    } else {
        parse_listed(address)?
    };
    proxy.country = country;
    Ok(proxy)
}

fn parse_country(code: &str) -> Result<String, ProxyError> {
    if code.len() == 2 && code.bytes().all(|byte| byte.is_ascii_alphabetic()) {
        Ok(code.to_ascii_uppercase())
    } else {
        Err(ProxyError::InvalidCountry)
    }
}

fn parse_listed(address: &str) -> Result<ProxyConfig, ProxyError> {
    let mut parts = address.splitn(4, ':');
    let (Some(host), Some(port), Some(username), Some(password)) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return Err(ProxyError::InvalidUrl);
    };
    if username.is_empty() || password.is_empty() {
        return Err(ProxyError::InvalidCredentials);
    }
    let parsed = parse_url(&format!("http://{host}:{port}"))?;
    Ok(ProxyConfig {
        username: Some(username.to_owned()),
        password: Some(password.to_owned()),
        ..parsed
    })
}

fn parse_url(value: &str) -> Result<ProxyConfig, ProxyError> {
    let parsed = Url::parse(value).map_err(|_| ProxyError::InvalidUrl)?;
    let scheme = parsed.scheme();
    if scheme != "socks5" && scheme != "http" {
        return Err(ProxyError::UnsupportedScheme);
    }
    if (parsed.path() != "" && parsed.path() != "/")
        || parsed.query().is_some()
        || parsed.fragment().is_some()
    {
        return Err(ProxyError::InvalidPath);
    }
    let host = parsed.host_str().ok_or(ProxyError::MissingHost)?;
    let port = parsed.port().ok_or(ProxyError::MissingPort)?;
    let username = decode_optional(parsed.username())?;
    let password = parsed.password().map(decode).transpose()?;
    if username.is_some() != password.is_some() {
        return Err(ProxyError::InvalidCredentials);
    }
    Ok(ProxyConfig {
        server: format!("{scheme}://{host}:{port}"),
        username,
        password,
        country: None,
    })
}

fn decode_optional(value: &str) -> Result<Option<String>, ProxyError> {
    if value.is_empty() {
        Ok(None)
    } else {
        decode(value).map(Some)
    }
}

fn decode(value: &str) -> Result<String, ProxyError> {
    percent_decode_str(value)
        .decode_utf8()
        .map(std::borrow::Cow::into_owned)
        .map_err(|_| ProxyError::InvalidUrl)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_authenticated_socks5_url() {
        let proxy = parse("socks5://name%40example:pass%3Aword@127.0.0.1:1080").unwrap();
        assert_eq!(proxy.server, "socks5://127.0.0.1:1080");
        assert_eq!(proxy.username.as_deref(), Some("name@example"));
        assert_eq!(proxy.password.as_deref(), Some("pass:word"));
        assert!(!format!("{proxy:?}").contains("pass:word"));
    }

    #[test]
    fn parses_a_country_after_the_url() {
        let proxy = parse("http://user:pass@127.0.0.1:8080 de").unwrap();
        assert_eq!(proxy.server, "http://127.0.0.1:8080");
        assert_eq!(proxy.country.as_deref(), Some("DE"));
        let converted: eoka::Proxy = proxy.into();
        assert_eq!(converted.country.as_deref(), Some("DE"));
        assert_eq!(
            parse("http://127.0.0.1:8080 Germany").unwrap_err(),
            ProxyError::InvalidCountry
        );
        assert_eq!(
            parse("http://127.0.0.1:8080 DE extra").unwrap_err(),
            ProxyError::InvalidCountry
        );
    }

    #[test]
    fn parses_provider_host_port_user_pass_lines() {
        let proxy = parse("127.0.0.1:8080:user:pa:ss JP").unwrap();
        assert_eq!(proxy.server, "http://127.0.0.1:8080");
        assert_eq!(proxy.username.as_deref(), Some("user"));
        assert_eq!(proxy.password.as_deref(), Some("pa:ss"));
        assert_eq!(proxy.country.as_deref(), Some("JP"));
        assert_eq!(
            parse("127.0.0.1:8080::pass").unwrap_err(),
            ProxyError::InvalidCredentials
        );
    }

    #[test]
    fn keeps_an_ipv6_host_in_one_pair_of_brackets() {
        let proxy = parse("http://[::1]:8080").unwrap();
        assert_eq!(proxy.server, "http://[::1]:8080");
    }

    #[test]
    fn rejects_bare_proxy_host_port() {
        assert_eq!(parse("127.0.0.1:8080").unwrap_err(), ProxyError::InvalidUrl);
    }

    #[test]
    fn rejects_incomplete_credentials() {
        assert_eq!(
            parse("socks5://user@127.0.0.1:1080").unwrap_err(),
            ProxyError::InvalidCredentials
        );
    }

    #[test]
    fn rejects_unsupported_scheme() {
        assert_eq!(
            parse("https://127.0.0.1:1080").unwrap_err(),
            ProxyError::UnsupportedScheme
        );
    }
}
