use std::fmt;
use std::future::Future;
use std::pin::Pin;
use std::time::Duration;

use crate::error::CoreError;

pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

pub trait HttpClient: Send + Sync + fmt::Debug {
    fn get_text<'a>(&'a self, url: &'a str) -> BoxFuture<'a, Result<String, CoreError>>;

    fn get_bytes<'a>(&'a self, url: &'a str) -> BoxFuture<'a, Result<Vec<u8>, CoreError>> {
        Box::pin(async move { self.get_text(url).await.map(String::into_bytes) })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HttpMethod {
    Get,
    Post,
    Put,
    Patch,
    Delete,
}

#[derive(Debug, Clone, Copy)]
pub struct LocalRequest<'a> {
    pub method: HttpMethod,
    pub url: &'a str,
    pub basic_auth: Option<(&'a str, &'a str)>,
    pub json_body: Option<&'a str>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalResponse {
    pub status: u16,
    pub body: String,
}

#[derive(Debug, Clone, Copy)]
pub struct JsonHttpRequest<'a> {
    pub url: &'a str,
    pub headers: &'a [(&'a str, &'a str)],
    pub body: &'a str,
}

pub trait JsonHttpClient: Send + Sync + fmt::Debug {
    fn post_json<'a>(
        &'a self,
        req: JsonHttpRequest<'a>,
    ) -> BoxFuture<'a, Result<LocalResponse, CoreError>>;
}

pub trait LocalApiClient: Send + Sync + fmt::Debug {
    fn send<'a>(&'a self, req: LocalRequest<'a>)
    -> BoxFuture<'a, Result<LocalResponse, CoreError>>;
}

#[derive(Debug, Clone)]
pub struct ReqwestHttpClient {
    client: reqwest::Client,
    timeout: Duration,
}

impl ReqwestHttpClient {
    pub fn new(timeout: Duration) -> Result<Self, CoreError> {
        let client = reqwest::Client::builder()
            .timeout(timeout)
            .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) Scio/0.1")
            .build()
            .map_err(|err| CoreError::Http {
                url: String::from("client-init"),
                message: err.to_string(),
            })?;
        Ok(Self { client, timeout })
    }

    #[must_use]
    pub fn with_timeout(&self, timeout: Duration) -> Self {
        Self {
            client: self.client.clone(),
            timeout,
        }
    }

    async fn get_ok(&self, url: &str) -> Result<reqwest::Response, CoreError> {
        let response = self
            .client
            .get(url)
            .timeout(self.timeout)
            .send()
            .await
            .map_err(|err| CoreError::Http {
                url: url.to_owned(),
                message: err.to_string(),
            })?;
        let status = response.status();
        if !status.is_success() {
            return Err(CoreError::Http {
                url: url.to_owned(),
                message: format!("statut HTTP {}", status.as_u16()),
            });
        }
        Ok(response)
    }

    pub async fn get_bytes(&self, url: &str) -> Result<Vec<u8>, CoreError> {
        let response = self.get_ok(url).await?;
        response
            .bytes()
            .await
            .map(|bytes| bytes.to_vec())
            .map_err(|err| CoreError::Http {
                url: url.to_owned(),
                message: err.to_string(),
            })
    }
}

impl HttpClient for ReqwestHttpClient {
    fn get_text<'a>(&'a self, url: &'a str) -> BoxFuture<'a, Result<String, CoreError>> {
        Box::pin(async move {
            let response = self.get_ok(url).await?;
            response.text().await.map_err(|err| CoreError::Http {
                url: url.to_owned(),
                message: err.to_string(),
            })
        })
    }

    fn get_bytes<'a>(&'a self, url: &'a str) -> BoxFuture<'a, Result<Vec<u8>, CoreError>> {
        Box::pin(async move { Self::get_bytes(self, url).await })
    }
}

pub fn validate_loopback_url(url: &str) -> Result<reqwest::Url, CoreError> {
    let invalid = || CoreError::InvalidLoopbackUrl {
        url: url.to_owned(),
    };
    if url.contains('\\') {
        return Err(invalid());
    }
    let parsed = reqwest::Url::parse(url).map_err(|_| invalid())?;
    let valid_scheme = matches!(parsed.scheme(), "https" | "http");
    let no_userinfo = parsed.username().is_empty() && parsed.password().is_none();
    let valid_host = parsed
        .host_str()
        .is_some_and(|host| host == "127.0.0.1" || host.eq_ignore_ascii_case("localhost"));
    let valid_port = parsed.port() != Some(0);
    if !valid_scheme || !no_userinfo || !valid_host || !valid_port {
        return Err(invalid());
    }
    Ok(parsed)
}

#[derive(Debug, Clone)]
pub struct LoopbackHttpClient {
    client: reqwest::Client,
}

impl LoopbackHttpClient {
    pub fn new(timeout: Duration) -> Result<Self, CoreError> {
        // shortcut: self-signed TLS accepted strictly for validated 127.0.0.1/localhost URLs, pin Riot CA if rustls webpki accepts Riot leaf SANs
        let client = reqwest::Client::builder()
            .timeout(timeout)
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .danger_accept_invalid_certs(true)
            .build()
            .map_err(|err| CoreError::Http {
                url: String::from("loopback-client-init"),
                message: err.to_string(),
            })?;
        Ok(Self { client })
    }
}

impl LocalApiClient for LoopbackHttpClient {
    fn send<'a>(
        &'a self,
        req: LocalRequest<'a>,
    ) -> BoxFuture<'a, Result<LocalResponse, CoreError>> {
        let url_owned = req.url.to_owned();
        let auth_owned = req
            .basic_auth
            .map(|(user, pass)| (user.to_owned(), pass.to_owned()));
        let body_owned = req.json_body.map(str::to_owned);
        let method = req.method;

        Box::pin(async move {
            let parsed_url = validate_loopback_url(&url_owned)?;
            let mut builder = match method {
                HttpMethod::Get => self.client.get(parsed_url),
                HttpMethod::Post => self.client.post(parsed_url),
                HttpMethod::Put => self.client.put(parsed_url),
                HttpMethod::Patch => self.client.patch(parsed_url),
                HttpMethod::Delete => self.client.delete(parsed_url),
            };
            if let Some((user, pass)) = auth_owned {
                builder = builder.basic_auth(user, Some(pass));
            }
            if let Some(body) = body_owned {
                builder = builder
                    .header("Content-Type", "application/json")
                    .body(body);
            }
            let response = builder.send().await.map_err(|err| CoreError::Http {
                url: url_owned.clone(),
                message: err.to_string(),
            })?;
            let status = response.status().as_u16();
            let body = response.text().await.map_err(|err| CoreError::Http {
                url: url_owned,
                message: err.to_string(),
            })?;
            Ok(LocalResponse { status, body })
        })
    }
}

#[derive(Debug, Clone)]
pub struct AiHttpClient {
    client: reqwest::Client,
    timeout: Duration,
}

impl AiHttpClient {
    pub fn new(timeout: Duration) -> Result<Self, CoreError> {
        let client = reqwest::Client::builder()
            .timeout(timeout)
            .redirect(reqwest::redirect::Policy::none())
            .user_agent("Scio/0.1")
            .build()
            .map_err(|err| CoreError::Http {
                url: String::from("ai-client-init"),
                message: err.to_string(),
            })?;
        Ok(Self { client, timeout })
    }

    #[must_use]
    pub fn with_timeout(&self, timeout: Duration) -> Self {
        Self {
            client: self.client.clone(),
            timeout,
        }
    }
}

impl JsonHttpClient for AiHttpClient {
    fn post_json<'a>(
        &'a self,
        req: JsonHttpRequest<'a>,
    ) -> BoxFuture<'a, Result<LocalResponse, CoreError>> {
        let url_owned = req.url.to_owned();
        let headers_owned: Vec<(String, String)> = req
            .headers
            .iter()
            .map(|&(k, v)| (k.to_owned(), v.to_owned()))
            .collect();
        let body_owned = req.body.to_owned();

        Box::pin(async move {
            if url_owned.trim().is_empty() {
                return Err(CoreError::InvalidPayload {
                    source_name: "ai.url",
                    reason: String::from("URL API IA vide"),
                });
            }
            crate::config::validate_ai_base_url(&url_owned)?;
            let mut builder = self
                .client
                .post(&url_owned)
                .timeout(self.timeout)
                .header("Content-Type", "application/json")
                .body(body_owned);
            for (name, value) in headers_owned {
                builder = builder.header(&name, &value);
            }
            let response = builder.send().await.map_err(|err| CoreError::Http {
                url: url_owned.clone(),
                message: err.to_string(),
            })?;
            let status = response.status().as_u16();
            let body = response.text().await.map_err(|err| CoreError::Http {
                url: url_owned,
                message: err.to_string(),
            })?;
            Ok(LocalResponse { status, body })
        })
    }
}

#[cfg(test)]
#[derive(Debug, Default)]
pub(crate) struct StubHttp {
    routes: std::collections::BTreeMap<String, String>,
    bytes_routes: std::collections::BTreeMap<String, Vec<u8>>,
    delay: Duration,
    calls: std::sync::atomic::AtomicUsize,
}

#[cfg(test)]
impl StubHttp {
    pub(crate) fn new(routes: std::collections::BTreeMap<String, String>) -> Self {
        Self {
            routes,
            ..Self::default()
        }
    }

    pub(crate) fn with_bytes(mut self, url: &str, bytes: Vec<u8>) -> Self {
        let _ = self.bytes_routes.insert(url.to_owned(), bytes);
        self
    }

    pub(crate) const fn with_delay(mut self, delay: Duration) -> Self {
        self.delay = delay;
        self
    }

    pub(crate) fn call_count(&self) -> usize {
        self.calls.load(std::sync::atomic::Ordering::SeqCst)
    }

    fn finish<T: Send + 'static>(
        &self,
        url: &str,
        value: Option<T>,
    ) -> BoxFuture<'_, Result<T, CoreError>> {
        let _ = self.calls.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let reply = value.ok_or_else(|| CoreError::Http {
            url: url.to_owned(),
            message: String::from("hors-ligne"),
        });
        let delay = self.delay;
        Box::pin(async move {
            if !delay.is_zero() {
                tokio::time::sleep(delay).await;
            }
            reply
        })
    }
}

#[cfg(test)]
impl HttpClient for StubHttp {
    fn get_text<'a>(&'a self, url: &'a str) -> BoxFuture<'a, Result<String, CoreError>> {
        self.finish(url, self.routes.get(url).cloned())
    }

    fn get_bytes<'a>(&'a self, url: &'a str) -> BoxFuture<'a, Result<Vec<u8>, CoreError>> {
        let bytes = self
            .bytes_routes
            .get(url)
            .cloned()
            .or_else(|| self.routes.get(url).map(|s| s.as_bytes().to_vec()));
        self.finish(url, bytes)
    }
}

#[cfg(test)]
#[derive(Debug, Clone)]
pub(crate) struct RecordedCall {
    pub(crate) method: String,
    pub(crate) url: String,
    pub(crate) auth: Option<(String, String)>,
    pub(crate) body: Option<String>,
}

#[cfg(test)]
#[derive(Debug, Default)]
pub(crate) struct FakeLocalApi {
    routes: std::sync::Mutex<std::collections::BTreeMap<(String, String), LocalResponse>>,
    calls: std::sync::Mutex<Vec<RecordedCall>>,
}

#[cfg(test)]
impl FakeLocalApi {
    pub(crate) fn set(&self, method: &str, url: &str, status: u16, body: &str) {
        if let Ok(mut map) = self.routes.lock() {
            let _ = map.insert(
                (method.to_owned(), url.to_owned()),
                LocalResponse {
                    status,
                    body: body.to_owned(),
                },
            );
        }
    }

    pub(crate) fn remove(&self, method: &str, url: &str) {
        if let Ok(mut map) = self.routes.lock() {
            let _ = map.remove(&(method.to_owned(), url.to_owned()));
        }
    }

    pub(crate) fn calls(&self) -> Vec<RecordedCall> {
        self.calls.lock().map_or_default(|guard| guard.clone())
    }
}

#[cfg(test)]
impl LocalApiClient for FakeLocalApi {
    fn send<'a>(
        &'a self,
        req: LocalRequest<'a>,
    ) -> BoxFuture<'a, Result<LocalResponse, CoreError>> {
        let method = match req.method {
            HttpMethod::Get => "GET",
            HttpMethod::Post => "POST",
            HttpMethod::Put => "PUT",
            HttpMethod::Patch => "PATCH",
            HttpMethod::Delete => "DELETE",
        }
        .to_owned();
        let url = req.url.to_owned();
        let auth = req.basic_auth.map(|(u, p)| (u.to_owned(), p.to_owned()));
        let body = req.json_body.map(str::to_owned);
        if let Ok(mut log) = self.calls.lock() {
            log.push(RecordedCall {
                method: method.clone(),
                url: url.clone(),
                auth,
                body,
            });
        }
        let found = self
            .routes
            .lock()
            .ok()
            .and_then(|map| map.get(&(method, url.clone())).cloned());
        Box::pin(async move {
            found.ok_or_else(|| CoreError::Http {
                url,
                message: String::from("connexion refusée"),
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::validate_loopback_url;

    #[test]
    fn loopback_url_validation_blocks_external_and_spoofed_hosts() {
        assert!(validate_loopback_url("https://127.0.0.1:2999/liveclientdata/allgamedata").is_ok());
        assert!(validate_loopback_url("https://127.0.0.1:54321/lol-perks/v1/pages").is_ok());
        assert!(validate_loopback_url("http://localhost:1421/snapshot").is_ok());

        assert!(validate_loopback_url("https://example.com/lol-perks/v1/pages").is_err());
        assert!(validate_loopback_url("https://127.0.0.1.evil.com:2999/test").is_err());
        assert!(validate_loopback_url("https://127.0.0.1@evil.com/test").is_err());
        assert!(validate_loopback_url("ftp://127.0.0.1:2999/test").is_err());
        assert!(validate_loopback_url("https://127.0.0.1:0/test").is_err());
        assert!(validate_loopback_url("https://127.0.0.1:99999/test").is_err());
        assert!(validate_loopback_url(r"https://127.0.0.1\evil.com/test").is_err());
    }
}
