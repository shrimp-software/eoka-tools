use std::convert::Infallible;
use std::sync::Arc;

use http_body_util::{combinators::BoxBody, BodyExt, Empty, Limited};
use hyper::body::{Bytes, Incoming};
use hyper::header::{AUTHORIZATION, WWW_AUTHENTICATE};
use hyper::{Request, Response, StatusCode};
use hyper_util::rt::{TokioExecutor, TokioIo};
use hyper_util::server::conn::auto::Builder;
use rmcp::transport::streamable_http_server::{
    session::local::LocalSessionManager, StreamableHttpServerConfig, StreamableHttpService,
};
use tokio::net::TcpListener;
use tower_service::Service;

use super::token::Token;
use crate::mcp::EokaServer;

pub const PATH: &str = "/mcp";
const REFUSED_BODY_LIMIT: usize = 64 * 1024;

type Reply = Response<BoxBody<Bytes, Infallible>>;

pub async fn serve(listener: TcpListener, token: Token, server: EokaServer) {
    let config = StreamableHttpServerConfig::default()
        .disable_allowed_hosts()
        .with_legacy_session_mode(false)
        .with_json_response(true);
    let mcp = StreamableHttpService::new(
        move || Ok(server.clone()),
        Arc::new(LocalSessionManager::default()),
        config,
    );
    let token = Arc::new(token);
    loop {
        let Ok((stream, _)) = listener.accept().await else {
            continue;
        };
        let token = Arc::clone(&token);
        let mcp = mcp.clone();
        tokio::spawn(async move {
            let service = hyper::service::service_fn(move |request| {
                answer(Arc::clone(&token), mcp.clone(), request)
            });
            let _ = Builder::new(TokioExecutor::new())
                .serve_connection(TokioIo::new(stream), service)
                .await;
        });
    }
}

async fn answer(
    token: Arc<Token>,
    mut mcp: StreamableHttpService<EokaServer, LocalSessionManager>,
    request: Request<Incoming>,
) -> Result<Reply, Infallible> {
    let authorization = request
        .headers()
        .get(AUTHORIZATION)
        .map(hyper::header::HeaderValue::as_bytes);
    if !token.admits(authorization) {
        discard(request).await;
        let mut refused = status(StatusCode::UNAUTHORIZED);
        refused.headers_mut().insert(
            WWW_AUTHENTICATE,
            hyper::header::HeaderValue::from_static("Bearer"),
        );
        return Ok(refused);
    }
    if request.uri().path() != PATH {
        discard(request).await;
        return Ok(status(StatusCode::NOT_FOUND));
    }
    mcp.call(request).await
}

async fn discard(request: Request<Incoming>) {
    let _ = Limited::new(request.into_body(), REFUSED_BODY_LIMIT)
        .collect()
        .await;
}

fn status(code: StatusCode) -> Reply {
    let mut reply = Response::new(Empty::new().boxed());
    *reply.status_mut() = code;
    reply
}
