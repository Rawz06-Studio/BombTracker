//! Room server and host of the web version.
//!
//! Layer 4 of the Clean Architecture (docs/03-rules.md §2.3). It knows no
//! game: it keeps and relays generic room states (docs/06-architecture.md §6).

pub mod config;
pub mod connection;
pub mod hub;
pub mod password;

use crate::hub::Hub;
use axum::Router;
use axum::extract::{ConnectInfo, State, WebSocketUpgrade};
use axum::http::HeaderMap;
use axum::response::Response;
use axum::routing::get;
use std::net::{IpAddr, SocketAddr};
use std::path::Path;
use std::sync::Arc;
use tokio::net::TcpListener;
use tower_http::services::{ServeDir, ServeFile};

/// The largest message accepted, in bytes: a whole room state fits easily.
const MAX_MESSAGE_SIZE: usize = 256 * 1024;

/// The addresses of the screens of the web app, other than `/`
/// (docs/07-interface.md §2). A reload there gets the app, which opens the
/// screen; any other missing file stays a 404.
const SCREEN_PATHS: [&str; 5] = [
    "/new",
    "/settings",
    "/packs",
    "/tracker/{session}",
    "/room/{room}",
];

/// The routes: `/ws` for rooms, and the web app if `web_dir` is given.
pub fn app(hub: Arc<Hub>, web_dir: Option<&Path>) -> Router {
    let router: Router = Router::new().route("/ws", get(upgrade)).with_state(hub);
    match web_dir {
        Some(folder) => with_web_app(router, folder),
        None => router,
    }
}

/// The files of the web app, and the app itself at each screen address.
fn with_web_app(router: Router, folder: &Path) -> Router {
    let page: ServeFile = ServeFile::new(folder.join("index.html"));
    let mut routed: Router = router;
    for path in SCREEN_PATHS {
        routed = routed.route_service(path, page.clone());
    }
    routed.fallback_service(ServeDir::new(folder))
}

/// Serves `app` on `listener` until it fails.
pub async fn serve(listener: TcpListener, app: Router) -> std::io::Result<()> {
    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .await
}

async fn upgrade(
    socket: WebSocketUpgrade,
    State(hub): State<Arc<Hub>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> Response {
    let address: IpAddr = client_address(peer.ip(), &headers);
    socket
        .max_message_size(MAX_MESSAGE_SIZE)
        .on_upgrade(move |socket| connection::serve(socket, hub, address))
}

/// The address of the player. Behind the reverse proxy (Traefik), the peer is
/// the proxy: the player is the last entry the proxy added to
/// `X-Forwarded-For`. Earlier entries come from the client and can be forged.
fn client_address(peer: IpAddr, headers: &HeaderMap) -> IpAddr {
    headers
        .get("x-forwarded-for")
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.rsplit(',').next())
        .and_then(|last| last.trim().parse::<IpAddr>().ok())
        .unwrap_or(peer)
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::HeaderValue;

    #[test]
    fn the_last_forwarded_address_is_the_player() {
        let mut headers = HeaderMap::new();
        headers.insert(
            "x-forwarded-for",
            HeaderValue::from_static("1.2.3.4, 5.6.7.8"),
        );

        let address = client_address(IpAddr::from([10, 0, 0, 1]), &headers);

        assert_eq!(address, IpAddr::from([5, 6, 7, 8]));
    }

    #[test]
    fn without_a_proxy_the_peer_is_the_player() {
        let address = client_address(IpAddr::from([10, 0, 0, 1]), &HeaderMap::new());

        assert_eq!(address, IpAddr::from([10, 0, 0, 1]));
    }
}
