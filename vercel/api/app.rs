//! Point d'entrée Vercel : toutes les routes passent par `ndi::handle`.

use axum::body::{to_bytes, Body, Bytes};
use axum::extract::Request;
use axum::response::{IntoResponse, Response};
use axum::Router;
use ndi::data::Store;
use std::sync::OnceLock;
use std::time::Duration;
use tower::ServiceBuilder;
use vercel_runtime::axum::{stream_response, VercelLayer};
use vercel_runtime::Error;

/// Même limite que le serveur autonome.
const MAX_BODY: usize = 16 * 1024;

fn store() -> &'static Store {
    static STORE: OnceLock<Store> = OnceLock::new();
    STORE.get_or_init(Store::demo)
}

async fn app(req: Request) -> Response {
    let (parts, body) = req.into_parts();
    let target = parts.uri.path_and_query().map_or("/", |p| p.as_str());
    let mut r = ndi::http::Request::new(parts.method.as_str(), target);
    for (name, value) in &parts.headers {
        r = r.with_header(name.as_str(), value.to_str().unwrap_or(""));
    }
    let resp = match to_bytes(body, MAX_BODY).await {
        Ok(b) => ndi::handle(store(), &r.with_body(b.to_vec())),
        Err(_) => ndi::http::Response::new(413, "text/plain; charset=utf-8", "Corps trop grand\n"),
    };
    convert(resp)
}

fn convert(resp: ndi::http::Response) -> Response {
    let mut out = if resp.frames.is_empty() {
        Response::new(Body::from(resp.body))
    } else {
        // Animation : chaque image est envoyée après sa pause.
        let (first, frames) = (resp.body, resp.frames);
        let mut s = stream_response(|tx| async move {
            if tx.send(Ok(Bytes::from(first))).await.is_err() {
                return;
            }
            for (ms, bytes) in frames {
                tokio::time::sleep(Duration::from_millis(ms)).await;
                if tx.send(Ok(Bytes::from(bytes))).await.is_err() {
                    break;
                }
            }
        })
        .into_response();
        s.headers_mut().clear();
        s
    };
    *out.status_mut() = axum::http::StatusCode::from_u16(resp.status).unwrap_or_default();
    for (k, v) in resp.headers {
        if let (Ok(k), Ok(v)) = (
            axum::http::HeaderName::try_from(k),
            axum::http::HeaderValue::try_from(v),
        ) {
            out.headers_mut().append(k, v);
        }
    }
    out
}

fn router() -> Router {
    Router::new().fallback(app)
}

#[tokio::main]
async fn main() -> Result<(), Error> {
    let svc = ServiceBuilder::new()
        .layer(VercelLayer::new())
        .service(router());
    vercel_runtime::run(svc).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use http_body_util::BodyExt;
    use tower::ServiceExt;

    async fn call(req: axum::http::Request<Body>) -> (u16, axum::http::HeaderMap, String) {
        let res = router().oneshot(req).await.unwrap();
        let (status, headers) = (res.status().as_u16(), res.headers().clone());
        let body = res.into_body().collect().await.unwrap().to_bytes();
        (status, headers, String::from_utf8_lossy(&body).into_owned())
    }

    fn get(path: &str, ua: &str, accept: &str) -> axum::http::Request<Body> {
        axum::http::Request::get(path)
            .header("host", "ndi.vercel.app")
            .header("x-forwarded-proto", "https")
            .header("user-agent", ua)
            .header("accept", accept)
            .body(Body::empty())
            .unwrap()
    }

    #[tokio::test]
    async fn curl_recoit_du_texte_et_le_navigateur_du_html() {
        let (s, h, b) = call(get("/", "curl/8.10.1", "*/*")).await;
        assert_eq!(s, 200);
        assert_eq!(h["content-type"], "text/plain; charset=utf-8");
        assert!(b.contains("curl -sL https://ndi.vercel.app/items"));
        let (_, h, b) = call(get("/items/new", "Mozilla/5.0", "text/html")).await;
        assert!(h["content-type"].to_str().unwrap().starts_with("text/html"));
        assert!(h.contains_key("content-security-policy"));
        assert!(b.contains("<form"));
    }

    #[tokio::test]
    async fn ajout_puis_lecture() {
        let post = axum::http::Request::post("/items")
            .header("host", "ndi.vercel.app")
            .header("content-type", "application/x-www-form-urlencoded")
            .body(Body::from("name=Vercel&category=Test&value=4"))
            .unwrap();
        let (s, h, _) = call(post).await;
        assert_eq!(s, 303);
        assert!(h["location"].to_str().unwrap().starts_with("/items/"));
        let (_, _, b) = call(get("/items", "curl/8", "*/*")).await;
        assert!(b.contains("Vercel"));
    }

    #[tokio::test]
    async fn animation_en_flux() {
        let t = std::time::Instant::now();
        let (s, h, b) = call(get("/anim", "curl/8", "*/*")).await;
        assert_eq!(s, 200);
        assert!(!h.contains_key("content-length"));
        assert!(b.contains("15.2"));
        assert!((1000..5000).contains(&t.elapsed().as_millis()));
    }

    #[tokio::test]
    async fn erreurs() {
        assert_eq!(call(get("/nope", "curl/8", "*/*")).await.0, 404);
        let big = axum::http::Request::post("/items")
            .header("content-type", "application/x-www-form-urlencoded")
            .body(Body::from(vec![b'a'; MAX_BODY + 1]))
            .unwrap();
        assert_eq!(call(big).await.0, 413);
    }
}
