//! The pack store, as the renderer sees it (docs/06-architecture.md §8,
//! docs/07-interface.md §3.9). The host downloads the index and the files;
//! the rules are in `tracker_application::store`.

use crate::dto::{CheckResult, PackFilesInput};
use crate::{Engine, diagnostic_view, js_error, pack_files};
use serde::{Deserialize, Serialize};
use tracker_application::store::{
    Installed, Need, Offer, OfferState, Origin, Version, can_uninstall, install_plan, offer_state,
};
use tracker_domain::id::{Identifier, PackId};
use tracker_pack::diagnostic::Severity;
use tracker_pack::files::PackFiles;
use tracker_pack::pack::{PackReport, read_pack_with};
use tracker_protocol::store::{StoreIndex, StorePack, read_index};
use tsify::{Ts, Tsify};
use wasm_bindgen::JsError;
use wasm_bindgen::prelude::wasm_bindgen;

/// Where a pack the player has comes from, as the host knows it.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, Tsify)]
#[serde(rename_all = "camelCase")]
pub enum PackSourceName {
    Official,
    User,
}

/// A pack the player has.
#[derive(Debug, Clone, Serialize, Deserialize, Tsify)]
#[serde(rename_all = "camelCase")]
pub struct InstalledPackInput {
    pub id: String,
    pub version: Option<String>,
    pub source: PackSourceName,
}

#[derive(Debug, Clone, Serialize, Deserialize, Tsify)]
#[serde(rename_all = "camelCase")]
pub struct InstalledPacksInput {
    pub packs: Vec<InstalledPackInput>,
}

/// The button of a store card.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, Tsify)]
#[serde(rename_all = "camelCase")]
pub enum StoreActionName {
    Install,
    Update,
    Installed,
}

/// One card of the *Store* tab.
#[derive(Debug, Clone, Serialize, Deserialize, Tsify)]
#[serde(rename_all = "camelCase")]
pub struct StoreCardView {
    pub id: String,
    pub name: String,
    pub version: String,
    pub authors: Vec<String>,
    pub description: Option<String>,
    pub games: Vec<String>,
    /// Such as `oot >= 0.2`.
    pub requires: Vec<String>,
    /// The illustration, relative to the index.
    pub illustration: Option<String>,
    pub action: StoreActionName,
    pub installed_version: Option<String>,
    /// Whether *Uninstall* is offered: not for the app's own packs.
    pub removable: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Tsify)]
#[serde(rename_all = "camelCase")]
pub struct StoreViewResult {
    pub packs: Vec<StoreCardView>,
    /// Why the index cannot be used, if it cannot.
    pub error: Option<String>,
}

/// A pack to download: its files, relative to `folder`.
#[derive(Debug, Clone, Serialize, Deserialize, Tsify)]
#[serde(rename_all = "camelCase")]
pub struct DownloadView {
    pub id: String,
    pub name: String,
    pub folder: String,
    pub files: Vec<String>,
}

/// The packs to download, those needed first; or why it cannot be done.
#[derive(Debug, Clone, Serialize, Deserialize, Tsify)]
#[serde(rename_all = "camelCase")]
pub struct InstallPlanResult {
    pub packs: Vec<DownloadView>,
    pub error: Option<String>,
}

fn pack_id(text: &str) -> Option<PackId> {
    Identifier::parse(text).ok().map(PackId::new)
}

fn offer_of(pack: &StorePack) -> Option<Offer> {
    let needs: Vec<Need> = pack
        .requires
        .iter()
        .map(|requirement| {
            Some(Need {
                pack: pack_id(&requirement.pack)?,
                minimum: Version::parse(&requirement.version)?,
            })
        })
        .collect::<Option<Vec<Need>>>()?;
    Some(Offer {
        pack: pack_id(&pack.id)?,
        version: Version::parse(&pack.version)?,
        needs,
    })
}

fn installed_of(input: &InstalledPackInput) -> Option<Installed> {
    Some(Installed {
        pack: pack_id(&input.id)?,
        version: input.version.as_deref().and_then(Version::parse),
        origin: match input.source {
            PackSourceName::Official => Origin::Shipped,
            PackSourceName::User => Origin::Added,
        },
    })
}

fn installed_list(input: Ts<InstalledPacksInput>) -> Result<Vec<Installed>, JsError> {
    let read: InstalledPacksInput = input.to_rust().map_err(js_error)?;
    Ok(read.packs.iter().filter_map(installed_of).collect())
}

/// The packs of the index the app can understand, with their offers; a
/// pack whose id or versions cannot be read is left out.
fn offers_of(index: &StoreIndex) -> Vec<(&StorePack, Offer)> {
    index
        .packs
        .iter()
        .filter_map(|pack| offer_of(pack).map(|offer| (pack, offer)))
        .collect()
}

fn card(pack: &StorePack, offer: &Offer, installed: &[Installed]) -> StoreCardView {
    let have: Option<&Installed> = installed.iter().find(|have| have.pack == offer.pack);
    StoreCardView {
        id: pack.id.clone(),
        name: pack.name.clone(),
        version: pack.version.clone(),
        authors: pack.authors.clone(),
        description: pack.description.clone(),
        games: pack.games.clone(),
        requires: pack
            .requires
            .iter()
            .map(|requirement| format!("{} {}", requirement.pack, requirement.version))
            .collect(),
        illustration: pack
            .illustration
            .as_ref()
            .map(|file| format!("{}{file}", pack.folder)),
        action: match offer_state(offer, installed) {
            OfferState::NotInstalled => StoreActionName::Install,
            OfferState::UpdateAvailable => StoreActionName::Update,
            OfferState::UpToDate => StoreActionName::Installed,
        },
        installed_version: have.and_then(|have| have.version.as_ref().map(Version::to_string)),
        removable: can_uninstall(&offer.pack, installed).is_ok(),
    }
}

#[wasm_bindgen]
impl Engine {
    /// The cards of the *Store* tab, from the text of `index.json`.
    #[wasm_bindgen(js_name = storeView)]
    pub fn store_view(
        &self,
        index_text: &str,
        installed: Ts<InstalledPacksInput>,
    ) -> Result<Ts<StoreViewResult>, JsError> {
        let installed: Vec<Installed> = installed_list(installed)?;
        let result: StoreViewResult = match read_index(index_text) {
            Ok(index) => StoreViewResult {
                packs: offers_of(&index)
                    .iter()
                    .map(|(pack, offer)| card(pack, offer, &installed))
                    .collect(),
                error: None,
            },
            Err(error) => StoreViewResult {
                packs: Vec::new(),
                error: Some(error.to_string()),
            },
        };
        result.into_ts().map_err(js_error)
    }

    /// What to download to install or update the pack `id`.
    #[wasm_bindgen(js_name = storePlan)]
    pub fn store_plan(
        &self,
        index_text: &str,
        id: &str,
        installed: Ts<InstalledPacksInput>,
    ) -> Result<Ts<InstallPlanResult>, JsError> {
        let installed: Vec<Installed> = installed_list(installed)?;
        let refused = |error: String| InstallPlanResult {
            packs: Vec::new(),
            error: Some(error),
        };
        let result: InstallPlanResult = match (read_index(index_text), pack_id(id)) {
            (Err(error), _) => refused(error.to_string()),
            (Ok(_), None) => refused(format!("{id} is not a pack name.")),
            (Ok(index), Some(wanted)) => {
                let offers: Vec<(&StorePack, Offer)> = offers_of(&index);
                // Updating a pack downloads it even when a version is there.
                let others: Vec<Installed> = installed
                    .into_iter()
                    .filter(|have| have.pack != wanted)
                    .collect();
                let plain: Vec<Offer> = offers.iter().map(|(_, offer)| offer.clone()).collect();
                match install_plan(&wanted, &plain, &others) {
                    Err(error) => refused(error.to_string()),
                    Ok(plan) => InstallPlanResult {
                        packs: plan
                            .iter()
                            .filter_map(|planned| {
                                offers.iter().find(|(_, offer)| &offer.pack == planned)
                            })
                            .map(|(pack, _)| DownloadView {
                                id: pack.id.clone(),
                                name: pack.name.clone(),
                                folder: pack.folder.clone(),
                                files: pack.files.clone(),
                            })
                            .collect(),
                        error: None,
                    },
                }
            }
        };
        result.into_ts().map_err(js_error)
    }

    /// Reads a downloaded pack with the loaded ones, without keeping it: the
    /// app installs only a pack without errors (docs/06-architecture.md §8).
    #[wasm_bindgen(js_name = checkPack)]
    pub fn check_pack(&self, files: Ts<PackFilesInput>) -> Result<Ts<CheckResult>, JsError> {
        let input: PackFilesInput = files.to_rust().map_err(js_error)?;
        let read_files: PackFiles = pack_files(input);
        let report: PackReport = read_pack_with(&read_files, &self.packs);
        CheckResult {
            ok: report.pack.is_some(),
            diagnostics: report
                .diagnostics
                .iter()
                .filter(|diagnostic| diagnostic.severity == Severity::Error)
                .map(|diagnostic| diagnostic_view(diagnostic, &read_files))
                .collect(),
        }
        .into_ts()
        .map_err(js_error)
    }

    /// Why the pack `id` cannot be uninstalled, or nothing if it can.
    #[wasm_bindgen(js_name = uninstallRefusal)]
    pub fn uninstall_refusal(
        &self,
        id: &str,
        installed: Ts<InstalledPacksInput>,
    ) -> Result<Option<String>, JsError> {
        let installed: Vec<Installed> = installed_list(installed)?;
        Ok(match pack_id(id) {
            None => Some(format!("{id} is not a pack name.")),
            Some(pack) => can_uninstall(&pack, &installed)
                .err()
                .map(|error| error.to_string()),
        })
    }
}
