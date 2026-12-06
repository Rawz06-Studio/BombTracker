//! The `pack://` protocol: serves the files of a pack to the webview, such as
//! `pack://localhost/oot-standard%2Fgames%2Foot%2Fimages%2Fbow.png`.
//!
//! Reading the files here, rather than through file URLs, works the same on
//! every system, whatever its path separators.

use crate::packs::PackFolders;
use std::borrow::Cow;
use std::fs;
use std::path::Path;
use tauri::http::{Request, Response, StatusCode, header};

/// The name of the protocol, as the web host uses it.
pub const SCHEME: &str = "pack";

/// Answers a request for a pack file.
pub fn serve(folders: &PackFolders, request: &Request<Vec<u8>>) -> Response<Cow<'static, [u8]>> {
    let requested: String = percent_decode(request.uri().path().trim_start_matches('/'));
    let Some((pack, path)) = requested.split_once('/') else {
        return status(StatusCode::BAD_REQUEST);
    };
    let Some(file) = folders.file(pack, path) else {
        return status(StatusCode::NOT_FOUND);
    };
    match fs::read(&file) {
        Ok(content) => Response::builder()
            .header(header::CONTENT_TYPE, content_type(&file))
            .body(Cow::Owned(content))
            .unwrap_or_else(|_| status(StatusCode::INTERNAL_SERVER_ERROR)),
        Err(_) => status(StatusCode::NOT_FOUND),
    }
}

fn status(code: StatusCode) -> Response<Cow<'static, [u8]>> {
    let mut response: Response<Cow<'static, [u8]>> = Response::new(Cow::Borrowed(&[]));
    *response.status_mut() = code;
    response
}

fn content_type(file: &Path) -> &'static str {
    let extension: String = file
        .extension()
        .map(|found| found.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    match extension.as_str() {
        "png" => "image/png",
        "svg" => "image/svg+xml",
        "webp" => "image/webp",
        "ttf" => "font/ttf",
        "otf" => "font/otf",
        "woff2" => "font/woff2",
        "yaml" => "text/yaml; charset=utf-8",
        _ => "application/octet-stream",
    }
}

/// Turns `%2F` back into `/`, and so on; invalid sequences stay as written.
fn percent_decode(text: &str) -> String {
    let bytes: &[u8] = text.as_bytes();
    let mut decoded: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut index: usize = 0;
    while let Some(byte) = bytes.get(index) {
        let hex: Option<u8> = (*byte == b'%')
            .then(|| bytes.get(index + 1..index + 3))
            .flatten()
            .and_then(|digits| std::str::from_utf8(digits).ok())
            .and_then(|digits| u8::from_str_radix(digits, 16).ok());
        match hex {
            Some(value) => {
                decoded.push(value);
                index += 3;
            }
            None => {
                decoded.push(*byte);
                index += 1;
            }
        }
    }
    String::from_utf8_lossy(&decoded).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encoded_paths_are_decoded() {
        assert_eq!(
            percent_decode("oot-standard%2Fgames%2Foot%2Fimages%2Fbow.png"),
            "oot-standard/games/oot/images/bow.png"
        );
        assert_eq!(percent_decode("a%2"), "a%2");
    }
}
