//! Files of a pack that the renderer displays: images, later fonts.

use crate::id::PackId;
use std::fmt;

/// A file inside a pack, such as `games/oot/images/hookshot.png` in `oot-standard`.
///
/// The domain does not read files: the host turns this path into a URL.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct AssetPath {
    pack: PackId,
    path: String,
}

impl AssetPath {
    pub fn new(pack: PackId, path: String) -> AssetPath {
        AssetPath { pack, path }
    }

    pub fn pack(&self) -> &PackId {
        &self.pack
    }

    /// The path inside the pack folder, with `/` separators.
    pub fn path(&self) -> &str {
        &self.path
    }
}

impl fmt::Display for AssetPath {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}/{}", self.pack, self.path)
    }
}
