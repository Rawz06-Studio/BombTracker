//! The server's settings, read from environment variables
//! (docs/06-architecture.md §9, "Déploiement du serveur").

use std::env;
use std::path::PathBuf;
use std::time::Duration;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    /// `BIND`: the listening address.
    pub bind: String,
    /// `ROOM_IDLE_TIMEOUT`: a room without activity for this long is deleted.
    pub room_idle_timeout: Duration,
    /// `MAX_ROOMS`: the most rooms the server holds at once.
    pub max_rooms: usize,
    /// `WEB_DIR`: the built web app to serve, if any.
    pub web_dir: Option<PathBuf>,
}

pub const DEFAULT_BIND: &str = "0.0.0.0:3000";
pub const DEFAULT_IDLE_TIMEOUT: Duration = Duration::from_secs(12 * 60 * 60);
pub const DEFAULT_MAX_ROOMS: usize = 1000;

impl Config {
    /// Reads the environment; a variable that cannot be read is an error.
    pub fn from_env() -> Result<Config, String> {
        let bind: String = env::var("BIND").unwrap_or_else(|_| DEFAULT_BIND.to_string());
        let room_idle_timeout: Duration = match env::var("ROOM_IDLE_TIMEOUT") {
            Ok(written) => parse_duration(&written).ok_or_else(|| {
                format!("ROOM_IDLE_TIMEOUT `{written}`: write it like 12h, 30m or 90s")
            })?,
            Err(_) => DEFAULT_IDLE_TIMEOUT,
        };
        let max_rooms: usize = match env::var("MAX_ROOMS") {
            Ok(written) => written
                .parse()
                .map_err(|_| format!("MAX_ROOMS `{written}` is not a whole number"))?,
            Err(_) => DEFAULT_MAX_ROOMS,
        };
        let web_dir: Option<PathBuf> = env::var("WEB_DIR").ok().map(PathBuf::from);
        Ok(Config {
            bind,
            room_idle_timeout,
            max_rooms,
            web_dir,
        })
    }
}

/// `12h`, `30m`, `90s` or `2d`.
pub fn parse_duration(written: &str) -> Option<Duration> {
    let written: &str = written.trim();
    let split: usize = written.find(|character: char| !character.is_ascii_digit())?;
    let (number, unit) = written.split_at(split);
    let number: u64 = number.parse().ok()?;
    let seconds: u64 = match unit {
        "s" => number,
        "m" => number.checked_mul(60)?,
        "h" => number.checked_mul(60 * 60)?,
        "d" => number.checked_mul(24 * 60 * 60)?,
        _ => return None,
    };
    Some(Duration::from_secs(seconds))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn durations_are_read_with_their_unit() {
        assert_eq!(parse_duration("12h"), Some(Duration::from_secs(43_200)));
        assert_eq!(parse_duration("30m"), Some(Duration::from_secs(1_800)));
        assert_eq!(parse_duration("90s"), Some(Duration::from_secs(90)));
        assert_eq!(parse_duration("12"), None);
        assert_eq!(parse_duration("h"), None);
    }
}
