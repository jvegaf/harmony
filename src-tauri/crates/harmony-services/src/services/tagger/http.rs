//! HTTP adapter for the tagger providers. The only tagger module that names `reqwest`:
//! providers and the service see only the shared `HttpClient` port and its value types.

use std::future::Future;
use std::pin::Pin;
use std::time::Duration;

use harmony_ports::{HttpClient, HttpMethod, HttpRequest, HttpResponse, PortError};

use crate::error::HarmonyError;

/// Chrome User-Agent presented to the metadata providers (Beatport rejects
/// default clients; the system `curl` request to TraxSource reuses it).
pub(super) const USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/138.0.0.0 Safari/537.36";

/// Real transport for Beatport (bearer-token API), Bandcamp (public JSON) and the
/// artwork download. TraxSource does not use it — Cloudflare blocks `reqwest`'s
/// fingerprint, so it shells out to the system `curl` instead (see `traxsource`).
pub struct TaggerHttpClient {
    client: reqwest::Client,
}

impl TaggerHttpClient {
    /// The builder settings are the exact ones the pre-port `build_client()` used
    /// (10s connect, 20s total, Chrome UA).
    pub fn new() -> Result<Self, PortError> {
        let client = reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(10))
            .timeout(Duration::from_secs(20))
            .user_agent(USER_AGENT)
            .build()
            .map_err(|e| PortError::Tagger(format!("Failed to create HTTP client: {e}")))?;
        Ok(Self { client })
    }
}

impl HttpClient for TaggerHttpClient {
    fn send<'a>(
        &'a self,
        request: HttpRequest,
    ) -> Pin<Box<dyn Future<Output = harmony_ports::Result<HttpResponse>> + Send + 'a>> {
        Box::pin(async move {
            let method = match request.method {
                HttpMethod::Get => reqwest::Method::GET,
                HttpMethod::Post => reqwest::Method::POST,
            };
            let mut builder = self.client.request(method, &request.url);
            for (name, value) in &request.headers {
                builder = builder.header(name, value);
            }
            if !request.query.is_empty() {
                builder = builder.query(&request.query);
            }
            if !request.body.is_empty() {
                builder = builder.body(request.body);
            }
            let response = builder
                .send()
                .await
                .map_err(|e| PortError::Tagger(e.to_string()))?;
            let status = response.status();
            let status_text = status.to_string();
            let headers = response
                .headers()
                .iter()
                .map(|(name, value)| {
                    (
                        name.as_str().to_string(),
                        value.to_str().unwrap_or_default().to_string(),
                    )
                })
                .collect();
            let url = response.url().to_string();
            let body = response
                .bytes()
                .await
                .map_err(|e| PortError::TaggerBodyRead(e.to_string()))?
                .to_vec();
            Ok(HttpResponse {
                url,
                status: status.as_u16(),
                status_text,
                headers,
                body,
            })
        })
    }
}

/// Keep a provider's context prefix in front of the adapter's message, so the
/// rendered `HarmonyError::Tagger` text is byte-for-byte the pre-port wording.
/// A body read happens inside the adapter, so it carries its own marker and the
/// provider supplies the call-site context it used before the port split.
pub(crate) fn request_error(context: &str, read_context: &str, error: PortError) -> HarmonyError {
    match error {
        PortError::Tagger(message) => HarmonyError::Tagger(format!("{context}: {message}")),
        PortError::TaggerBodyRead(message) => {
            HarmonyError::Tagger(format!("{read_context}: {message}"))
        }
        other => other.into(),
    }
}
