//! Room passwords: only a salted Argon2 hash is kept, never the password
//! (docs/06-architecture.md §6.3).

use argon2::Argon2;
use argon2::password_hash::phc::PasswordHash;
use argon2::password_hash::{PasswordHasher, PasswordVerifier};

/// The hash to keep for `password`, or `None` if hashing failed.
pub fn hash(password: &str) -> Option<String> {
    Argon2::default()
        .hash_password(password.as_bytes())
        .ok()
        .map(|hashed| hashed.to_string())
}

/// Whether `password` matches the kept `hash`.
pub fn verify(password: &str, hash: &str) -> bool {
    PasswordHash::new(hash).ok().is_some_and(|parsed| {
        Argon2::default()
            .verify_password(password.as_bytes(), &parsed)
            .is_ok()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_password_matches_its_hash_only() {
        let kept = hash("zelda").unwrap();

        assert!(!kept.contains("zelda"));
        assert!(verify("zelda", &kept));
        assert!(!verify("ganon", &kept));
    }
}
