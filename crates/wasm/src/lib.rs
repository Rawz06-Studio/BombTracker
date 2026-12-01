//! WebAssembly entry point exposed to the TypeScript renderer.
//!
//! Layer 4 of the Clean Architecture (docs/03-rules.md §2.3).

use wasm_bindgen::prelude::wasm_bindgen;

/// The version of the engine, as `x.y.build` (docs/03-rules.md §7.1).
#[wasm_bindgen(js_name = engineVersion)]
pub fn engine_version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn engine_version_is_the_workspace_version() {
        let version: String = engine_version();

        assert_eq!(version, env!("CARGO_PKG_VERSION"));
    }
}
