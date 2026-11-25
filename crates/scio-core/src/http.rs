use std::fmt;
use std::future::Future;
use std::pin::Pin;
use std::time::Duration;

use crate::error::CoreError;

pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

pub trait HttpClient: Send + Sync + fmt::Debug {
    fn get_text<'a>(&'a self, url: &'a str) -> BoxFuture<'a, Result<String, CoreError>>;
}

#[derive(Debug, Clone)]
pub struct ReqwestHttpClient {
    client: reqwest::Client,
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
        Ok(Self { client })
    }
}

impl HttpClient for ReqwestHttpClient {
    fn get_text<'a>(&'a self, url: &'a str) -> BoxFuture<'a, Result<String, CoreError>> {
        Box::pin(async move {
            let response = self
                .client
                .get(url)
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

            response.text().await.map_err(|err| CoreError::Http {
                url: url.to_owned(),
                message: err.to_string(),
            })
        })
    }
}
