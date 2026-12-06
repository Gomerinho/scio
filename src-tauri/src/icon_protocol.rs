use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use scio_core::data::icon_cache::IconCache;
use scio_core::http::ReqwestHttpClient;
use tauri::http::{Response, StatusCode, header};
use tauri::{AppHandle, Manager, Runtime};

pub const SCHEME: &str = "scio-icon";
const PRUNE_DELAY: Duration = Duration::from_secs(30);

struct IconState {
    cache: IconCache,
    http: ReqwestHttpClient,
}

pub fn install<R: Runtime>(app: &AppHandle<R>, cache_dir: PathBuf, http: ReqwestHttpClient) {
    let cache = IconCache::new(cache_dir.join("icons"));
    let pruned = cache.clone();
    drop(tauri::async_runtime::spawn(async move {
        tokio::time::sleep(PRUNE_DELAY).await;
        drop(tauri::async_runtime::spawn_blocking(move || pruned.prune()));
    }));
    let _ = app.manage(Arc::new(IconState { cache, http }));
}

fn respond(status: StatusCode, image: Option<(Vec<u8>, &'static str)>) -> Response<Vec<u8>> {
    let builder = Response::builder().status(status);
    let (body, builder) = match image {
        Some((bytes, mime)) => (
            bytes,
            builder
                .header(header::CONTENT_TYPE, mime)
                .header(header::CACHE_CONTROL, "max-age=86400"),
        ),
        None => (Vec::new(), builder),
    };
    builder
        .body(body)
        .unwrap_or_else(|_| Response::new(Vec::new()))
}

async fn serve(state: Arc<IconState>, path: String) -> Response<Vec<u8>> {
    let Some(target) = state.cache.target(&path) else {
        return respond(StatusCode::NOT_FOUND, None);
    };
    let image = state.cache.load(&state.http, &target).await;
    match image {
        Some(image) => respond(StatusCode::OK, Some((image.bytes, image.mime.as_str()))),
        None => respond(StatusCode::NOT_FOUND, None),
    }
}

pub fn register(builder: tauri::Builder<tauri::Wry>) -> tauri::Builder<tauri::Wry> {
    builder.register_asynchronous_uri_scheme_protocol(SCHEME, |ctx, request, responder| {
        let state = ctx
            .app_handle()
            .try_state::<Arc<IconState>>()
            .map(|state| Arc::clone(state.inner()));
        let path = request.uri().path().to_owned();
        drop(tauri::async_runtime::spawn(async move {
            let response = match state {
                Some(state) => serve(state, path).await,
                None => respond(StatusCode::NOT_FOUND, None),
            };
            responder.respond(response);
        }));
    })
}
