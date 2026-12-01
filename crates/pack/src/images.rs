//! Finds images by name, in sprite sheets and in `images/` folders
//! (docs/05-format-packs.md §5).

use crate::diagnostic::{Diagnostics, Position};
use crate::files::PackFiles;
use crate::read::{self, MapReader};
use crate::yaml::{Node, Value};
use std::collections::BTreeMap;
use tracker_domain::asset::{AssetPath, Image, ImageRegion};
use tracker_domain::id::{GameId, PackId};

/// The image formats a pack may use.
const IMAGE_EXTENSIONS: [&str; 3] = ["png", "svg", "webp"];

/// The name written for an empty cell of a sheet. Not `-`, which YAML does
/// not accept alone inside `[ ]`.
const EMPTY_CELL: &str = "_";

/// Why an image name cannot be used.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImageLookupError {
    NotFound {
        searched: Vec<String>,
    },
    /// Each entry says where the name was found: a file, or a sheet.
    Ambiguous {
        found: Vec<String>,
    },
}

/// One named cell of a sprite sheet.
#[derive(Debug, Clone, PartialEq, Eq)]
struct SheetCell {
    sheet: String,
    image: Image,
}

/// The named cells of every sprite sheet of a game.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sheets {
    cells: BTreeMap<String, Vec<SheetCell>>,
}

impl Sheets {
    pub fn new() -> Sheets {
        Sheets {
            cells: BTreeMap::new(),
        }
    }

    fn add(&mut self, name: String, cell: SheetCell) {
        self.cells.entry(name).or_default().push(cell);
    }
}

/// Where a game finds its images.
pub struct ImageSource<'a> {
    pub pack: &'a PackId,
    /// The game whose `images/` folder is searched first, if any.
    pub game: Option<&'a GameId>,
    pub files: &'a PackFiles,
    pub sheets: &'a Sheets,
}

/// The image called `name`: a sheet cell, or a file of the game's `images/`
/// folder or of the pack's. A name found twice is an error, never a choice.
pub fn find_image(name: &str, source: &ImageSource<'_>) -> Result<Image, ImageLookupError> {
    let mut found: Vec<(String, Image)> = Vec::new();
    for cell in source.sheets.cells.get(name).into_iter().flatten() {
        found.push((format!("the sheet `{}`", cell.sheet), cell.image.clone()));
    }
    let mut folders: Vec<String> = Vec::new();
    if let Some(game) = source.game {
        folders.push(format!("games/{game}/images"));
    }
    folders.push("images".to_string());
    let mut searched: Vec<String> = Vec::new();
    for folder in &folders {
        for extension in IMAGE_EXTENSIONS {
            let path: String = format!("{folder}/{name}.{extension}");
            if source.files.contains(&path) {
                let image: Image = Image::whole(AssetPath::new(source.pack.clone(), path.clone()));
                found.push((path.clone(), image));
            }
            searched.push(path);
        }
    }
    let mut found = found.into_iter();
    match (found.next(), found.next()) {
        (None, _) => Err(ImageLookupError::NotFound { searched }),
        (Some((_, image)), None) => Ok(image),
        (Some(first), Some(second)) => {
            let places: Vec<String> = [first, second]
                .into_iter()
                .chain(found)
                .map(|(place, _)| place)
                .collect();
            Err(ImageLookupError::Ambiguous { found: places })
        }
    }
}

/// Reads `sheets:`: each sheet names its cells row by row.
///
/// ```yaml
/// sheets:
///   items:
///     file: images/items.png
///     cell: 32x32
///     names:
///       - [deku-stick, deku-nut, _, bow]
/// ```
pub fn read_sheets(
    node: &Node,
    pack: &PackId,
    game: &GameId,
    files: &PackFiles,
    sheets: &mut Sheets,
    diagnostics: &mut Diagnostics,
) {
    let Value::Map(entries) = &node.value else {
        diagnostics.error(
            &node.position,
            format!(
                "`sheets` must be a map of sheets, not {}",
                node.value.kind()
            ),
        );
        return;
    };
    for (key, value) in entries {
        let Some(name) = read::identifier_from(&key.text, &key.position, diagnostics) else {
            continue;
        };
        let Some(mut map) = MapReader::of(value, &format!("the sheet `{name}`"), diagnostics)
        else {
            continue;
        };
        let file: Option<String> = map
            .required("file", diagnostics)
            .and_then(|file_node| sheet_file(file_node, game, files, diagnostics));
        let cell: Option<(u32, u32)> = map
            .required("cell", diagnostics)
            .and_then(|cell_node| cell_size(cell_node, diagnostics));
        let rows: Option<&Node> = map.required("names", diagnostics);
        map.finish(diagnostics);
        let (Some(file), Some((width, height)), Some(rows)) = (file, cell, rows) else {
            continue;
        };
        let asset: AssetPath = AssetPath::new(pack.clone(), file);
        let Some(rows) = read::list(rows, diagnostics) else {
            continue;
        };
        for (row_index, row) in (0u32..).zip(rows) {
            let Some(names) = read::list(row, diagnostics) else {
                continue;
            };
            for (column_index, cell_name) in (0u32..).zip(names) {
                let Some(written) = read::text(cell_name, diagnostics) else {
                    continue;
                };
                if written == EMPTY_CELL {
                    continue;
                }
                if read::identifier_from(&written, &cell_name.position, diagnostics).is_none() {
                    continue;
                }
                let region: ImageRegion = ImageRegion {
                    x: column_index.saturating_mul(width),
                    y: row_index.saturating_mul(height),
                    width,
                    height,
                };
                sheets.add(
                    written,
                    SheetCell {
                        sheet: name.as_str().to_string(),
                        image: Image::cell(asset.clone(), region),
                    },
                );
            }
        }
    }
}

/// The sheet file, relative to the game folder.
fn sheet_file(
    node: &Node,
    game: &GameId,
    files: &PackFiles,
    diagnostics: &mut Diagnostics,
) -> Option<String> {
    let written: String = read::text(node, diagnostics)?;
    let path: String = format!("games/{game}/{written}");
    if !files.contains(&path) {
        diagnostics.error(&node.position, format!("the file `{path}` does not exist"));
        return None;
    }
    Some(path)
}

/// `32x32`: the width and height of every cell, in pixels.
fn cell_size(node: &Node, diagnostics: &mut Diagnostics) -> Option<(u32, u32)> {
    let written: String = read::text(node, diagnostics)?;
    let parsed: Option<(u32, u32)> = written.split_once('x').and_then(|(width, height)| {
        let width: u32 = width.trim().parse().ok()?;
        let height: u32 = height.trim().parse().ok()?;
        (width > 0 && height > 0).then_some((width, height))
    });
    if parsed.is_none() {
        report_cell_size(&node.position, &written, diagnostics);
    }
    parsed
}

fn report_cell_size(position: &Position, written: &str, diagnostics: &mut Diagnostics) {
    diagnostics.error(
        position,
        format!("`{written}` is not a cell size: write it like 32x32"),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::yaml::parse;
    use tracker_domain::id::Identifier;

    fn pack() -> PackId {
        PackId::new(Identifier::parse("oot-test").unwrap())
    }

    fn oot() -> GameId {
        GameId::new(Identifier::parse("oot").unwrap())
    }

    fn find(name: &str, files: &PackFiles, sheets: &Sheets) -> Result<Image, ImageLookupError> {
        let pack = pack();
        let game = oot();
        find_image(
            name,
            &ImageSource {
                pack: &pack,
                game: Some(&game),
                files,
                sheets,
            },
        )
    }

    fn sheets_from(yaml: &str, files: &PackFiles) -> (Sheets, Diagnostics) {
        let node = parse("games/oot/sheets.yaml", yaml).unwrap();
        let mut sheets = Sheets::new();
        let mut diagnostics = Diagnostics::new();
        read_sheets(&node, &pack(), &oot(), files, &mut sheets, &mut diagnostics);
        (sheets, diagnostics)
    }

    #[test]
    fn an_image_is_found_in_the_game_folder() {
        let mut files = PackFiles::new();
        files.add_path("games/oot/images/hookshot.png".to_string());

        let image = find("hookshot", &files, &Sheets::new()).unwrap();

        assert_eq!(image.asset.path(), "games/oot/images/hookshot.png");
        assert_eq!(image.region, None);
    }

    #[test]
    fn an_image_is_found_in_the_pack_folder() {
        let mut files = PackFiles::new();
        files.add_path("images/separator.svg".to_string());

        let image = find("separator", &files, &Sheets::new()).unwrap();

        assert_eq!(image.asset.path(), "images/separator.svg");
    }

    #[test]
    fn an_image_found_twice_is_ambiguous() {
        let mut files = PackFiles::new();
        files.add_path("games/oot/images/bow.png".to_string());
        files.add_path("images/bow.svg".to_string());

        let result = find("bow", &files, &Sheets::new());

        assert_eq!(
            result,
            Err(ImageLookupError::Ambiguous {
                found: vec![
                    "games/oot/images/bow.png".to_string(),
                    "images/bow.svg".to_string()
                ]
            })
        );
    }

    #[test]
    fn a_missing_image_lists_where_it_was_searched() {
        let result = find("bow", &PackFiles::new(), &Sheets::new());

        let Err(ImageLookupError::NotFound { searched }) = result else {
            panic!("expected a missing image");
        };
        assert_eq!(searched.len(), 6);
        assert_eq!(searched[0], "games/oot/images/bow.png");
    }

    #[test]
    fn sheet_cells_are_named_row_by_row() {
        let mut files = PackFiles::new();
        files.add_path("games/oot/images/items.png".to_string());
        let (sheets, diagnostics) = sheets_from(
            "items:\n  file: images/items.png\n  cell: 32x32\n  names:\n    - [stick, nut]\n    - [_, bow]\n",
            &files,
        );

        let bow = find("bow", &files, &sheets).unwrap();

        assert!(diagnostics.as_slice().is_empty());
        assert_eq!(bow.asset.path(), "games/oot/images/items.png");
        assert_eq!(
            bow.region,
            Some(ImageRegion {
                x: 32,
                y: 32,
                width: 32,
                height: 32
            })
        );
    }

    #[test]
    fn a_name_in_a_sheet_and_a_file_is_ambiguous() {
        let mut files = PackFiles::new();
        files.add_path("games/oot/images/items.png".to_string());
        files.add_path("games/oot/images/bow.png".to_string());
        let (sheets, _) = sheets_from(
            "items:\n  file: images/items.png\n  cell: 32x32\n  names: [[bow]]\n",
            &files,
        );

        let result = find("bow", &files, &sheets);

        assert_eq!(
            result,
            Err(ImageLookupError::Ambiguous {
                found: vec![
                    "the sheet `items`".to_string(),
                    "games/oot/images/bow.png".to_string()
                ]
            })
        );
    }

    #[test]
    fn a_wrong_cell_size_is_reported() {
        let mut files = PackFiles::new();
        files.add_path("games/oot/images/items.png".to_string());

        let (_, diagnostics) = sheets_from(
            "items:\n  file: images/items.png\n  cell: big\n  names: [[bow]]\n",
            &files,
        );

        assert_eq!(
            diagnostics.as_slice()[0].message,
            "`big` is not a cell size: write it like 32x32"
        );
    }
}
