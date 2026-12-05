//! The web app served next to the rooms: its files, and the app itself at
//! each screen address (docs/07-interface.md §2).

// Tests may stop on unexpected I/O errors (docs/03-rules.md §3).
#![allow(clippy::unwrap_used)]

use std::path::PathBuf;
use std::sync::Arc;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tracker_server::hub::Hub;

/// A web folder with the app page and one pack file, unique to this run.
fn web_folder() -> PathBuf {
    let folder: PathBuf =
        std::env::temp_dir().join(format!("bombtracker-web-{}", std::process::id()));
    std::fs::create_dir_all(folder.join("packs")).unwrap();
    std::fs::write(folder.join("index.html"), "the app").unwrap();
    std::fs::write(folder.join("packs/index.json"), "[]").unwrap();
    folder
}

async fn start_server(folder: PathBuf) -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let app = tracker_server::app(Arc::new(Hub::new(10)), Some(&folder));
    tokio::spawn(async move { tracker_server::serve(listener, app).await.unwrap() });
    address.to_string()
}

/// The status line and the body of `GET path`.
async fn get(address: &str, path: &str) -> (String, String) {
    let mut stream = TcpStream::connect(address).await.unwrap();
    let request = format!("GET {path} HTTP/1.1\r\nHost: {address}\r\nConnection: close\r\n\r\n");
    stream.write_all(request.as_bytes()).await.unwrap();
    let mut response = String::new();
    stream.read_to_string(&mut response).await.unwrap();
    let status: String = response.lines().next().unwrap().to_string();
    let body: String = response
        .split("\r\n\r\n")
        .nth(1)
        .unwrap_or_default()
        .to_string();
    (status, body)
}

#[tokio::test]
async fn every_screen_address_gets_the_app() {
    let address = start_server(web_folder()).await;

    for path in [
        "/",
        "/new",
        "/settings",
        "/packs",
        "/tracker/s-abc-12",
        "/room/zelda-cup",
        "/room/zelda%20cup",
    ] {
        let (status, body) = get(&address, path).await;
        assert!(status.contains("200"), "{path}: {status}");
        assert_eq!(body, "the app", "{path}");
    }
}

#[tokio::test]
async fn files_are_served_and_missing_ones_stay_missing() {
    let address = start_server(web_folder()).await;

    let (status, body) = get(&address, "/packs/index.json").await;
    assert!(status.contains("200"), "{status}");
    assert_eq!(body, "[]");
    let (missing, _) = get(&address, "/packs/missing.png").await;
    assert!(missing.contains("404"), "{missing}");
}
