//! Concrete IO adapters used by `DiscoveryService` and the discovery scrapers.
//!
//! These are the only discovery modules that name `reqwest` or `std::fs` for network
//! and cache-file work. Service and scraper code depends only on the ports implemented
//! here, so fakes can replace the whole IO boundary in tests.

use std::future::Future;
use std::path::Path;
use std::pin::Pin;
use std::time::Duration;

use harmony_ports::{
    DiscoveryFileSystem, HttpClient, HttpMethod, HttpRequest, HttpResponse, PortError, Result,
};

use super::metadata::CHROME_USER_AGENT;

/// Shared client for ordinary scraper requests. The builder settings are the exact
/// ones the pre-port `metadata::build_client()` used (10s connect, 15s total, Chrome UA).
#[derive(Clone)]
pub struct RealHttpClient {
    client: reqwest::Client,
}

impl RealHttpClient {
    pub fn new() -> Result<Self> {
        let client = reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(10))
            .timeout(Duration::from_secs(15))
            .user_agent(CHROME_USER_AGENT)
            .build()
            .map_err(|e| PortError::Discovery(format!("Failed to create HTTP client: {e}")))?;
        Ok(Self { client })
    }
}

impl Default for RealHttpClient {
    fn default() -> Self {
        Self {
            client: reqwest::Client::builder()
                .timeout(Duration::from_secs(15))
                .build()
                .unwrap_or_default(),
        }
    }
}

impl HttpClient for RealHttpClient {
    fn send<'a>(
        &'a self,
        request: HttpRequest,
    ) -> Pin<Box<dyn Future<Output = Result<HttpResponse>> + Send + 'a>> {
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
                builder = builder
                    .header("Content-Type", "application/json")
                    .body(request.body);
            }
            let response = builder
                .send()
                .await
                .map_err(|e| PortError::Discovery(e.to_string()))?;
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
            let final_url = response.url().to_string();
            let body = response
                .bytes()
                .await
                .map_err(|e| PortError::Discovery(e.to_string()))?
                .to_vec();
            Ok(HttpResponse {
                url: final_url,
                status: status.as_u16(),
                status_text,
                headers,
                body,
            })
        })
    }
}

/// Filesystem operations for the three device-local discovery caches.
#[derive(Clone, Copy, Default)]
pub struct RealDiscoveryFileSystem;

impl DiscoveryFileSystem for RealDiscoveryFileSystem {
    fn exists(&self, path: &Path) -> bool {
        path.exists()
    }

    fn is_file(&self, path: &Path) -> bool {
        path.is_file()
    }

    fn create_dir_all(&self, path: &Path) -> Result<()> {
        std::fs::create_dir_all(path).map_err(|e| PortError::Io(e.to_string()))
    }

    fn read_dir_files(&self, path: &Path) -> Vec<std::path::PathBuf> {
        match std::fs::read_dir(path) {
            Ok(entries) => entries.flatten().map(|entry| entry.path()).collect(),
            Err(_) => Vec::new(),
        }
    }

    fn remove_file(&self, path: &Path) -> Result<()> {
        match std::fs::remove_file(path) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(PortError::Io(e.to_string())),
        }
    }

    fn remove_dir_all(&self, path: &Path) -> Result<()> {
        match std::fs::remove_dir_all(path) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(PortError::Io(e.to_string())),
        }
    }

    fn metadata_len(&self, path: &Path) -> Option<u64> {
        std::fs::metadata(path).ok().map(|m| m.len())
    }

    fn write(&self, path: &Path, bytes: &[u8]) -> Result<()> {
        std::fs::write(path, bytes).map_err(|e| PortError::Io(e.to_string()))
    }

    fn read(&self, path: &Path) -> Option<Vec<u8>> {
        std::fs::read(path).ok()
    }
}
