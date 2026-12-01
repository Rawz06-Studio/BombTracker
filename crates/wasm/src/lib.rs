//! WebAssembly entry point exposed to the TypeScript renderer.
//!
//! Layer 4 of the Clean Architecture (docs/03-rules.md §2.3). The API stays
//! small on purpose (docs/06-architecture.md §4.1): load a pack, read the
//! view, send inputs. Every type crossing the boundary has generated
//! TypeScript types.

pub mod dto;

use crate::dto::{DiagnosticView, InputEvent, LoadResult, PackFilesInput, ViewResult};
use tracker_application::session::Session;
use tracker_domain::id::{Identifier, ItemId};
use tracker_domain::layout::Action;
use tracker_domain::layout::Layout;
use tracker_domain::theme::Theme;
use tracker_pack::diagnostic::{Diagnostic, Location, Severity};
use tracker_pack::files::PackFiles;
use tracker_pack::pack::{LoadedPack, PackReport, read_pack};
use tracker_view::build_view;
use tracker_view::tree::ActionName;
use tsify::{Ts, Tsify};
use wasm_bindgen::JsError;
use wasm_bindgen::prelude::wasm_bindgen;

/// The version of the engine, as `x.y.build` (docs/03-rules.md §7.1).
#[wasm_bindgen(js_name = engineVersion)]
pub fn engine_version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

/// The engine, as the renderer sees it.
#[wasm_bindgen]
pub struct Engine {
    session: Option<Session>,
}

#[wasm_bindgen]
impl Engine {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Engine {
        Engine { session: None }
    }

    /// Reads a pack and opens its first layout. On errors, the session that
    /// was open stays open.
    #[wasm_bindgen(js_name = loadPack)]
    pub fn load_pack(&mut self, files: Ts<PackFilesInput>) -> Result<Ts<LoadResult>, JsError> {
        let input: PackFilesInput = files
            .to_rust()
            .map_err(|error| JsError::new(&error.to_string()))?;
        let read_files: PackFiles = pack_files(input);
        let report: PackReport = read_pack(&read_files);
        let diagnostics: Vec<DiagnosticView> = report
            .diagnostics
            .iter()
            .map(|diagnostic| diagnostic_view(diagnostic, &read_files))
            .collect();
        let result: LoadResult = match report.pack {
            Some(pack) => self.open(pack, diagnostics),
            None => LoadResult {
                ok: false,
                pack_name: None,
                layout_name: None,
                diagnostics,
            },
        };
        result
            .into_ts()
            .map_err(|error| JsError::new(&error.to_string()))
    }

    /// The current view, or nothing while no pack is open.
    pub fn view(&self) -> Result<Ts<ViewResult>, JsError> {
        let tree = self.session.as_ref().map(|session| {
            build_view(
                session.tracker(),
                session.layout(),
                session.theme(),
                session.open_popup(),
            )
        });
        ViewResult { tree }
            .into_ts()
            .map_err(|error| JsError::new(&error.to_string()))
    }

    /// Applies an input from the renderer.
    pub fn input(&mut self, event: Ts<InputEvent>) -> Result<(), JsError> {
        let event: InputEvent = event
            .to_rust()
            .map_err(|error| JsError::new(&error.to_string()))?;
        let Some(session) = self.session.as_mut() else {
            return Err(JsError::new("no pack is open"));
        };
        match event {
            InputEvent::Item { item, action } => {
                let id: ItemId =
                    ItemId::parse(&item).map_err(|error| JsError::new(&error.to_string()))?;
                session
                    .act(id, domain_action(action))
                    .map_err(|error| JsError::new(&error.to_string()))
            }
            InputEvent::Note { note, text } => {
                let note: Identifier =
                    Identifier::parse(&note).map_err(|error| JsError::new(&error.to_string()))?;
                session
                    .write_note(note, text)
                    .map_err(|error| JsError::new(&error.to_string()))
            }
            InputEvent::ClosePopup => {
                session.close_popup();
                Ok(())
            }
            InputEvent::Reset => session
                .reset()
                .map_err(|error| JsError::new(&error.to_string())),
        }
    }
}

impl Engine {
    fn open(&mut self, pack: LoadedPack, mut diagnostics: Vec<DiagnosticView>) -> LoadResult {
        let pack_name: String = pack.name.clone();
        let Some(layout) = pack.layouts.first().cloned() else {
            diagnostics.push(DiagnosticView {
                severity: dto::DiagnosticSeverity::Error,
                message: "this pack has no layout to show".to_string(),
                location: "pack.yaml".to_string(),
                full_text: "error: this pack has no layout to show\n  --> pack.yaml".to_string(),
            });
            return LoadResult {
                ok: false,
                pack_name: Some(pack_name),
                layout_name: None,
                diagnostics,
            };
        };
        let layout_name: String = layout.name.clone();
        match open_session(self.session.as_ref(), pack, layout) {
            Ok(session) => {
                self.session = Some(session);
                LoadResult {
                    ok: true,
                    pack_name: Some(pack_name),
                    layout_name: Some(layout_name),
                    diagnostics,
                }
            }
            Err(message) => {
                diagnostics.push(DiagnosticView {
                    severity: dto::DiagnosticSeverity::Error,
                    full_text: format!("error: {message}\n  --> pack.yaml"),
                    message,
                    location: "pack.yaml".to_string(),
                });
                LoadResult {
                    ok: false,
                    pack_name: Some(pack_name),
                    layout_name: None,
                    diagnostics,
                }
            }
        }
    }
}

fn open_session(
    previous: Option<&Session>,
    pack: LoadedPack,
    layout: Layout,
) -> Result<Session, String> {
    let theme: Theme = match &layout.theme {
        Some(name) => pack
            .themes
            .get(name)
            .cloned()
            .ok_or_else(|| format!("the theme `{name}` is not loaded"))?,
        None => Theme::standard(),
    };
    let session = match previous {
        Some(previous) => Session::reopen(previous, pack.games, layout, theme),
        None => Session::open(pack.games, layout, theme),
    };
    session.map_err(|error| error.to_string())
}

fn domain_action(action: ActionName) -> Action {
    match action {
        ActionName::Advance => Action::Advance,
        ActionName::Retreat => Action::Retreat,
        ActionName::CycleMark => Action::CycleMark,
        ActionName::TogglePopup => Action::TogglePopup,
        ActionName::Nothing => Action::Nothing,
    }
}

fn pack_files(input: PackFilesInput) -> PackFiles {
    let mut files: PackFiles = PackFiles::new();
    for path in input.paths {
        files.add_path(path);
    }
    for file in input.texts {
        files.add_text(file.path, file.content);
    }
    files
}

fn diagnostic_view(diagnostic: &Diagnostic, files: &PackFiles) -> DiagnosticView {
    let severity: dto::DiagnosticSeverity = match diagnostic.severity {
        Severity::Error => dto::DiagnosticSeverity::Error,
        Severity::Warning => dto::DiagnosticSeverity::Warning,
    };
    let location: String = match &diagnostic.location {
        Location::At(position) => position.to_string(),
        Location::File(file) => file.clone(),
    };
    DiagnosticView {
        severity,
        message: diagnostic.message.clone(),
        location,
        full_text: diagnostic.with_source(files),
    }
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
