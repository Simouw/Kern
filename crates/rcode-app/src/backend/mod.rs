//! HTTP + SSE transport to the embedded R-Code server.
//!
//! The GPUI app never touches the engine directly: it talks to the same local
//! HTTP API as the web client, so every backend capability (agents, tools,
//! permissions, Git, Studio, MCP) keeps working unchanged.

pub mod dto;

use std::time::Duration;

use anyhow::{anyhow, Result};
use futures::StreamExt;
use reqwest::{Method, StatusCode};
use serde::de::DeserializeOwned;
use serde_json::Value;
use tokio::sync::{mpsc, oneshot};

/// Cloneable handle to the local server.
#[derive(Clone)]
pub struct Backend {
    base: String,
    token: String,
    client: reqwest::Client,
    runtime: tokio::runtime::Handle,
}

impl Backend {
    pub fn new(
        base: impl Into<String>,
        token: impl Into<String>,
        runtime: &tokio::runtime::Runtime,
    ) -> Self {
        Self {
            base: base.into(),
            token: token.into(),
            client: reqwest::Client::builder()
                .connect_timeout(Duration::from_secs(5))
                .build()
                .expect("build http client"),
            runtime: runtime.handle().clone(),
        }
    }

    /// Runs a future on the tokio runtime and hands the result back to the GPUI
    /// thread through a oneshot channel.
    pub fn spawn<F, T>(&self, future: F) -> oneshot::Receiver<T>
    where
        F: std::future::Future<Output = T> + Send + 'static,
        T: Send + 'static,
    {
        let (tx, rx) = oneshot::channel();
        self.runtime.spawn(async move {
            let _ = tx.send(future.await);
        });
        rx
    }

    fn request(&self, method: Method, path: &str) -> reqwest::RequestBuilder {
        self.client
            .request(method, format!("{}{}", self.base, path))
            .bearer_auth(&self.token)
            .header("accept", "application/json")
    }

    pub async fn get<T: DeserializeOwned>(&self, path: &str) -> Result<T> {
        self.send::<T>(self.request(Method::GET, path), None).await
    }

    pub async fn post<T: DeserializeOwned>(&self, path: &str, body: Value) -> Result<T> {
        self.send::<T>(self.request(Method::POST, path), Some(body))
            .await
    }

    pub async fn patch<T: DeserializeOwned>(&self, path: &str, body: Value) -> Result<T> {
        self.send::<T>(self.request(Method::PATCH, path), Some(body))
            .await
    }

    pub async fn delete<T: DeserializeOwned>(&self, path: &str) -> Result<T> {
        self.send::<T>(self.request(Method::DELETE, path), None)
            .await
    }

    async fn send<T: DeserializeOwned>(
        &self,
        request: reqwest::RequestBuilder,
        body: Option<Value>,
    ) -> Result<T> {
        let request = match body {
            Some(body) => request.json(&body),
            None => request,
        };
        let response = request.send().await.map_err(|e| anyhow!(e.to_string()))?;
        let status = response.status();
        let text = response.text().await.unwrap_or_default();
        if status == StatusCode::UNAUTHORIZED {
            return Err(anyhow!("unauthorized"));
        }
        if !status.is_success() {
            let message = serde_json::from_str::<Value>(&text)
                .ok()
                .and_then(|v| v.get("error").and_then(Value::as_str).map(str::to_owned))
                .unwrap_or_else(|| format!("HTTP {}", status.as_u16()));
            return Err(anyhow!(message));
        }
        if text.trim().is_empty() {
            return serde_json::from_str::<T>("null").map_err(|e| anyhow!(e.to_string()));
        }
        serde_json::from_str::<T>(&text).map_err(|e| anyhow!(e.to_string()))
    }

    /// Starts the durable event stream. Reconnects with backoff; the receiver
    /// closes only when the app drops it.
    pub fn subscribe_events(&self) -> mpsc::UnboundedReceiver<dto::WireEvent> {
        let (tx, rx) = mpsc::unbounded_channel();
        let client = self.client.clone();
        let url = format!("{}/api/event", self.base);
        let token = self.token.clone();
        self.runtime.spawn(async move {
            let mut attempt = 0u32;
            loop {
                if tx.is_closed() {
                    return;
                }
                let result = read_stream(&client, &url, &token, &tx).await;
                if tx.is_closed() {
                    return;
                }
                attempt = attempt.saturating_add(1);
                let wait = Duration::from_millis(match result {
                    Ok(()) => 250,
                    Err(_) => (400u64 * attempt.min(10) as u64).min(5_000),
                });
                tokio::time::sleep(wait).await;
            }
        });
        rx
    }
}

async fn read_stream(
    client: &reqwest::Client,
    url: &str,
    token: &str,
    tx: &mpsc::UnboundedSender<dto::WireEvent>,
) -> Result<()> {
    let response = client
        .get(url)
        .bearer_auth(token)
        .header("accept", "text/event-stream")
        .send()
        .await?;
    if !response.status().is_success() {
        return Err(anyhow!("event stream rejected: {}", response.status()));
    }
    let mut stream = response.bytes_stream();
    let mut buffer = String::new();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk?;
        buffer.push_str(&String::from_utf8_lossy(&chunk));
        loop {
            let boundary = buffer
                .find("\n\n")
                .map(|index| (index, 2))
                .or_else(|| buffer.find("\r\n\r\n").map(|index| (index, 4)));
            let Some((index, width)) = boundary else {
                break;
            };
            let frame: String = buffer.drain(..index + width).collect();
            let mut data = String::new();
            for line in frame.lines() {
                if let Some(rest) = line.strip_prefix("data:") {
                    if !data.is_empty() {
                        data.push('\n');
                    }
                    data.push_str(rest.trim_start());
                }
            }
            if data.is_empty() || data == "keep-alive" {
                continue;
            }
            let Ok(value) = serde_json::from_str::<Value>(&data) else {
                continue;
            };
            let kind = value
                .get("type")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string();
            if kind == "server.connected" {
                continue;
            }
            let event = dto::WireEvent {
                kind,
                seq: value.get("seq").and_then(Value::as_u64).unwrap_or(0),
                properties: value.get("properties").cloned().unwrap_or(Value::Null),
            };
            if tx.send(event).is_err() {
                return Ok(());
            }
        }
        if buffer.len() > 1_000_000 {
            buffer.clear();
        }
    }
    Ok(())
}
