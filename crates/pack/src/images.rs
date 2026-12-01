//! Finds images by name (docs/05-format-packs.md §5).

use crate::files::PackFiles;
use tracker_domain::id::GameId;

/// The image formats a pack may use.
const IMAGE_EXTENSIONS: [&str; 3] = ["png", "svg", "webp"];

/// Why an image name cannot be used.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImageLookupError {
    NotFound { searched: Vec<String> },
    Ambiguous { found: Vec<String> },
}

/// The path of the image called `name`, searched in the game's `images/`
/// folder, then in the pack's. A name found twice is an error, never a choice.
pub fn find_image(
    name: &str,
    game: &GameId,
    files: &PackFiles,
) -> Result<String, ImageLookupError> {
    let folders: [String; 2] = [format!("games/{game}/images"), "images".to_string()];
    let mut searched: Vec<String> = Vec::new();
    let mut found: Vec<String> = Vec::new();
    for folder in &folders {
        for extension in IMAGE_EXTENSIONS {
            let path: String = format!("{folder}/{name}.{extension}");
            if files.contains(&path) {
                found.push(path.clone());
            }
            searched.push(path);
        }
    }
    match found.len() {
        0 => Err(ImageLookupError::NotFound { searched }),
        1 => match found.pop() {
            Some(path) => Ok(path),
            None => Err(ImageLookupError::NotFound { searched }),
        },
        _ => Err(ImageLookupError::Ambiguous { found }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tracker_domain::id::Identifier;

    fn oot() -> GameId {
        GameId::new(Identifier::parse("oot").unwrap())
    }

    #[test]
    fn an_image_is_found_in_the_game_folder() {
        let mut files = PackFiles::new();
        files.add_path("games/oot/images/hookshot.png".to_string());

        let path = find_image("hookshot", &oot(), &files);

        assert_eq!(path, Ok("games/oot/images/hookshot.png".to_string()));
    }

    #[test]
    fn an_image_is_found_in_the_pack_folder() {
        let mut files = PackFiles::new();
        files.add_path("images/separator.svg".to_string());

        let path = find_image("separator", &oot(), &files);

        assert_eq!(path, Ok("images/separator.svg".to_string()));
    }

    #[test]
    fn an_image_found_twice_is_ambiguous() {
        let mut files = PackFiles::new();
        files.add_path("games/oot/images/bow.png".to_string());
        files.add_path("images/bow.svg".to_string());

        let result = find_image("bow", &oot(), &files);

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
        let files = PackFiles::new();

        let result = find_image("bow", &oot(), &files);

        let Err(ImageLookupError::NotFound { searched }) = result else {
            panic!("expected a missing image");
        };
        assert_eq!(searched.len(), 6);
        assert_eq!(searched[0], "games/oot/images/bow.png");
    }
}
