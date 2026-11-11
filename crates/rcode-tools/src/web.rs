use std::net::IpAddr;
use std::time::Duration;

use async_trait::async_trait;
use serde_json::{json, Value};
use url::Url;

use crate::{arg_opt_str, arg_str, Tool, ToolContext, ToolError, ToolOutput};

const MAX_BYTES: usize = 1024 * 1024;
const TIMEOUT: Duration = Duration::from_secs(25);

pub struct WebFetchTool;

#[async_trait]
impl Tool for WebFetchTool {
    fn name(&self) -> &str {
        "webfetch"
    }

    fn description(&self) -> &str {
        "Fetch an http(s) URL and return readable text. Blocks localhost and private networks (SSRF protection), caps size at 1 MiB."
    }

    fn parameters(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "url": {"type": "string"},
                "format": {"type": "string", "enum": ["text", "markdown"], "description": "Defaults to text"}
            },
            "required": ["url"],
            "additionalProperties": false
        })
    }

    async fn execute(&self, _ctx: &ToolContext, args: Value) -> Result<ToolOutput, ToolError> {
        let raw = arg_str(&args, "url")?;
        let _format = arg_opt_str(&args, "format")?.unwrap_or_else(|| "text".into());
        let url = Url::parse(&raw)
            .map_err(|error| ToolError::InvalidArgs(format!("invalid URL: {error}")))?;
        guard_url(&url).await?;

        let client = reqwest::Client::builder()
            .timeout(TIMEOUT)
            .redirect(reqwest::redirect::Policy::custom(|attempt| {
                if attempt.previous().len() >= 5 {
                    attempt.stop()
                } else {
                    attempt.follow()
                }
            }))
            .user_agent(concat!("R-Code/", env!("CARGO_PKG_VERSION"), " (webfetch)"))
            .build()
            .map_err(|error| ToolError::Failed(error.to_string()))?;
        let response = client
            .get(url.clone())
            .header(
                "accept",
                "text/html,application/xhtml+xml,text/plain;q=0.9,*/*;q=0.1",
            )
            .send()
            .await
            .map_err(|error| ToolError::Failed(format!("request failed: {error}")))?;
        let status = response.status();
        if !status.is_success() {
            return Err(ToolError::Failed(format!(
                "HTTP {} from {}",
                status.as_u16(),
                url
            )));
        }
        let content_type = response
            .headers()
            .get("content-type")
            .and_then(|value| value.to_str().ok())
            .unwrap_or("")
            .to_string();
        if !(content_type.contains("text/")
            || content_type.contains("json")
            || content_type.is_empty())
        {
            return Err(ToolError::Failed(format!(
                "unsupported content type: {content_type}"
            )));
        }
        let bytes = response
            .bytes()
            .await
            .map_err(|error| ToolError::Failed(error.to_string()))?;
        let truncated = bytes.len() > MAX_BYTES;
        let body = String::from_utf8_lossy(&bytes[..bytes.len().min(MAX_BYTES)]).to_string();
        let text = if content_type.contains("html") {
            html_to_text(&body)
        } else {
            body
        };
        let mut output = text.trim().to_string();
        if truncated {
            output.push_str("\n[truncated at 1 MiB]");
        }
        Ok(ToolOutput {
            title: format!("Fetch {url}"),
            output,
            metadata: json!({"url": url.as_str(), "status": status.as_u16()}),
        })
    }
}

/// Rejects non-http schemes and any host that resolves to a loopback, private,
/// link-local or otherwise non-public address.
pub async fn guard_url(url: &Url) -> Result<(), ToolError> {
    if !matches!(url.scheme(), "http" | "https") {
        return Err(ToolError::Denied(format!(
            "scheme `{}` is not allowed",
            url.scheme()
        )));
    }
    let host = url
        .host_str()
        .ok_or_else(|| ToolError::InvalidArgs("URL has no host".into()))?;
    if host.eq_ignore_ascii_case("localhost") {
        return Err(ToolError::Denied("localhost is blocked".into()));
    }
    if let Ok(ip) = host.parse::<IpAddr>() {
        if !is_public(ip) {
            return Err(ToolError::Denied(format!("address {ip} is not public")));
        }
        return Ok(());
    }
    let port = url.port_or_known_default().unwrap_or(80);
    let mut addresses = tokio::net::lookup_host((host, port))
        .await
        .map_err(|error| ToolError::Failed(format!("DNS resolution failed: {error}")))?;
    if addresses.all(|address| !is_public(address.ip())) {
        return Err(ToolError::Denied(format!(
            "host {host} resolves only to private addresses"
        )));
    }
    Ok(())
}

fn is_public(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => {
            !(ip.is_private()
                || ip.is_loopback()
                || ip.is_link_local()
                || ip.is_broadcast()
                || ip.is_unspecified()
                || ip.is_multicast()
                || ip.octets()[0] == 0
                || ip.octets()[0] >= 240
                || (ip.octets()[0] == 100 && (64..128).contains(&ip.octets()[1])))
        }
        IpAddr::V6(ip) => {
            !(ip.is_loopback()
                || ip.is_unspecified()
                || ip.is_multicast()
                || ip.is_unique_local()
                || ip.is_unicast_link_local()
                || ip
                    .to_ipv4_mapped()
                    .map(|v4| !is_public(IpAddr::V4(v4)))
                    .unwrap_or(false))
        }
    }
}

/// Very small HTML-to-text reducer: drops script/style, strips tags, decodes a
/// few entities. The UI performs real markdown rendering with a sanitizer.
pub fn html_to_text(html: &str) -> String {
    let mut out = String::with_capacity(html.len() / 2);
    let mut in_tag = false;
    let mut in_script = false;
    let mut tag = String::new();
    for ch in html.chars() {
        match ch {
            '<' => {
                in_tag = true;
                tag.clear();
            }
            '>' => {
                in_tag = false;
                let lowered = tag.trim().to_ascii_lowercase();
                if lowered.starts_with("script") || lowered.starts_with("style") {
                    in_script = true;
                } else if lowered.starts_with("/script") || lowered.starts_with("/style") {
                    in_script = false;
                }
                if matches!(
                    lowered.as_str(),
                    "p" | "/p"
                        | "br"
                        | "div"
                        | "/div"
                        | "li"
                        | "/li"
                        | "h1"
                        | "/h1"
                        | "h2"
                        | "/h2"
                        | "h3"
                        | "/h3"
                        | "tr"
                        | "/tr"
                ) {
                    out.push('\n');
                }
            }
            _ if in_tag => tag.push(ch),
            _ if in_script => {}
            _ => out.push(ch),
        }
    }
    let decoded = out
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&nbsp;", " ");
    decoded
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn blocks_private_and_non_http_targets() {
        for url in [
            "http://127.0.0.1:8080/",
            "http://localhost/",
            "http://10.0.0.1/",
            "http://169.254.169.254/latest/meta-data",
            "file:///etc/passwd",
        ] {
            let parsed = Url::parse(url).expect("url");
            assert!(guard_url(&parsed).await.is_err(), "{url} should be blocked");
        }
    }

    #[tokio::test]
    async fn allows_public_addresses() {
        let parsed = Url::parse("https://93.184.216.34/").expect("url");
        assert!(guard_url(&parsed).await.is_ok());
    }

    #[test]
    fn strips_markup_and_scripts() {
        let text = html_to_text("<h1>Title</h1><script>alert(1)</script><p>Hello &amp; bye</p>");
        assert!(text.contains("Title"));
        assert!(text.contains("Hello & bye"));
        assert!(!text.contains("alert"));
    }
}
