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

/// A rectangle of an image file, in pixels: one cell of a sprite sheet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ImageRegion {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

/// An image to display: a whole file, or one cell of a sprite sheet.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Image {
    pub asset: AssetPath,
    pub region: Option<ImageRegion>,
}

impl Image {
    /// A whole image file.
    pub fn whole(asset: AssetPath) -> Image {
        Image {
            asset,
            region: None,
        }
    }

    /// One cell of a sprite sheet.
    pub fn cell(asset: AssetPath, region: ImageRegion) -> Image {
        Image {
            asset,
            region: Some(region),
        }
    }
}
