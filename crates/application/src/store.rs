//! The rules of the pack store (docs/06-architecture.md §8): which packs can
//! be installed or updated, and which packs an installation brings with it.
//!
//! The host downloads and writes the files; it decides nothing.

use std::fmt;
use tracker_domain::id::PackId;

/// A pack version, `x.y.z`, as numbers; a missing part counts as 0.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version {
    major: u32,
    minor: u32,
    patch: u32,
}

impl Version {
    /// Reads `1.2.3`, `1.2` or `1`, with an optional `>=` in front; `None`
    /// when a part is not a number.
    pub fn parse(written: &str) -> Option<Version> {
        let numbers: Vec<u32> = written
            .trim()
            .trim_start_matches(">=")
            .trim()
            .split('.')
            .map(|part| part.parse::<u32>().ok())
            .collect::<Option<Vec<u32>>>()?;
        if numbers.is_empty() || numbers.len() > 3 {
            return None;
        }
        let at = |index: usize| -> u32 { numbers.get(index).copied().unwrap_or(0) };
        Some(Version {
            major: at(0),
            minor: at(1),
            patch: at(2),
        })
    }

    /// Whether this version meets a requirement whose lowest version is
    /// `minimum`: the same major version, since a new major version breaks
    /// the packs that use it (docs/03-rules.md §7.2), and no older.
    pub fn meets(&self, minimum: &Version) -> bool {
        self.major == minimum.major && self >= minimum
    }
}

impl fmt::Display for Version {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

/// A pack another pack needs, and its lowest version.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Need {
    pub pack: PackId,
    pub minimum: Version,
}

/// A pack the store offers, in its latest version.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offer {
    pub pack: PackId,
    pub version: Version,
    pub needs: Vec<Need>,
}

/// Where an installed pack comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    /// Shipped with the app: it stays installed (docs/07-interface.md §3.9).
    Shipped,
    /// Added by the player, by hand or from the store.
    Added,
}

/// A pack the player has.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Installed {
    pub pack: PackId,
    /// `None` when its `pack.yaml` cannot be read.
    pub version: Option<Version>,
    pub origin: Origin,
}

/// What the store card of a pack offers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OfferState {
    /// Not installed: *Install*.
    NotInstalled,
    /// An older version, or one that cannot be read, is installed: *Update*.
    UpdateAvailable,
    /// The same version or a newer one is installed: *Installed*.
    UpToDate,
}

/// Why the store cannot install a pack.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlanError {
    /// The store does not offer this pack.
    NotOffered(PackId),
    /// A pack needs a version of another that neither the store nor the
    /// player has.
    NeedUnmet {
        by: PackId,
        need: PackId,
        minimum: Version,
    },
}

impl fmt::Display for PlanError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PlanError::NotOffered(pack) => {
                write!(formatter, "The store has no pack called {}.", pack.as_str())
            }
            PlanError::NeedUnmet { by, need, minimum } => write!(
                formatter,
                "{} needs {} {minimum} or a newer {}.x, which the store does not have.",
                by.as_str(),
                need.as_str(),
                minimum.major
            ),
        }
    }
}

/// Why a pack cannot be uninstalled.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UninstallError {
    NotInstalled(PackId),
    /// Packs shipped with the app stay installed.
    Shipped(PackId),
}

impl fmt::Display for UninstallError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            UninstallError::NotInstalled(pack) => {
                write!(formatter, "{} is not installed.", pack.as_str())
            }
            UninstallError::Shipped(pack) => write!(
                formatter,
                "{} comes with the app and stays installed.",
                pack.as_str()
            ),
        }
    }
}

fn installed_of<'a>(pack: &PackId, installed: &'a [Installed]) -> Option<&'a Installed> {
    installed.iter().find(|candidate| &candidate.pack == pack)
}

/// What the card of `offer` shows, given the packs the player has.
pub fn offer_state(offer: &Offer, installed: &[Installed]) -> OfferState {
    match installed_of(&offer.pack, installed) {
        None => OfferState::NotInstalled,
        Some(have) => match &have.version {
            Some(version) if version >= &offer.version => OfferState::UpToDate,
            Some(_) | None => OfferState::UpdateAvailable,
        },
    }
}

/// Whether the player already has a version of `need` that fits.
fn has_fitting(need: &Need, installed: &[Installed]) -> bool {
    installed_of(&need.pack, installed)
        .and_then(|have| have.version.as_ref())
        .is_some_and(|version| version.meets(&need.minimum))
}

/// The packs to download to install `pack`, the packs it needs first; a
/// pack the player has in a fitting version is left out.
pub fn install_plan(
    pack: &PackId,
    offers: &[Offer],
    installed: &[Installed],
) -> Result<Vec<PackId>, PlanError> {
    let mut visiting: Vec<PackId> = Vec::new();
    let mut plan: Vec<PackId> = Vec::new();
    visit(pack, offers, installed, &mut visiting, &mut plan)?;
    Ok(plan)
}

/// Adds what `pack` needs to the plan, then `pack`. A pack being visited is
/// not visited again, which stops packs that need each other.
fn visit(
    pack: &PackId,
    offers: &[Offer],
    installed: &[Installed],
    visiting: &mut Vec<PackId>,
    plan: &mut Vec<PackId>,
) -> Result<(), PlanError> {
    if plan.contains(pack) || visiting.contains(pack) {
        return Ok(());
    }
    let offer: &Offer = offers
        .iter()
        .find(|candidate| &candidate.pack == pack)
        .ok_or_else(|| PlanError::NotOffered(pack.clone()))?;
    visiting.push(pack.clone());
    for need in &offer.needs {
        if has_fitting(need, installed) {
            continue;
        }
        let offered_fits: bool = offers
            .iter()
            .any(|candidate| candidate.pack == need.pack && candidate.version.meets(&need.minimum));
        if !offered_fits {
            return Err(PlanError::NeedUnmet {
                by: pack.clone(),
                need: need.pack.clone(),
                minimum: need.minimum.clone(),
            });
        }
        visit(&need.pack, offers, installed, visiting, plan)?;
    }
    plan.push(pack.clone());
    Ok(())
}

/// Checks that the player may uninstall `pack`.
pub fn can_uninstall(pack: &PackId, installed: &[Installed]) -> Result<(), UninstallError> {
    match installed_of(pack, installed) {
        None => Err(UninstallError::NotInstalled(pack.clone())),
        Some(have) => match have.origin {
            Origin::Shipped => Err(UninstallError::Shipped(pack.clone())),
            Origin::Added => Ok(()),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tracker_domain::id::Identifier;

    fn id(name: &str) -> PackId {
        PackId::new(Identifier::parse(name).unwrap())
    }

    fn version(written: &str) -> Version {
        Version::parse(written).unwrap()
    }

    fn offer(pack: &str, at: &str, needs: &[(&str, &str)]) -> Offer {
        Offer {
            pack: id(pack),
            version: version(at),
            needs: needs
                .iter()
                .map(|(need, minimum)| Need {
                    pack: id(need),
                    minimum: version(minimum),
                })
                .collect(),
        }
    }

    fn have(pack: &str, at: &str, origin: Origin) -> Installed {
        Installed {
            pack: id(pack),
            version: Some(version(at)),
            origin,
        }
    }

    #[test]
    fn versions_compare_part_by_part() {
        assert!(version("1.10.0") > version("1.9.3"));
        assert_eq!(version(">= 0.2"), version("0.2.0"));
        assert_eq!(Version::parse("1.x"), None);
        assert_eq!(Version::parse("1.2.3.4"), None);
    }

    #[test]
    fn a_new_major_version_does_not_meet_an_old_requirement() {
        assert!(version("1.4.0").meets(&version("1.2")));
        assert!(!version("2.0.0").meets(&version("1.2")));
        assert!(!version("1.1.9").meets(&version("1.2")));
    }

    #[test]
    fn the_card_says_install_update_or_installed() {
        let store: Offer = offer("zelda", "1.2.0", &[]);
        assert_eq!(offer_state(&store, &[]), OfferState::NotInstalled);
        let older: Vec<Installed> = vec![have("zelda", "1.1.0", Origin::Shipped)];
        assert_eq!(offer_state(&store, &older), OfferState::UpdateAvailable);
        let same: Vec<Installed> = vec![have("zelda", "1.2.0", Origin::Added)];
        assert_eq!(offer_state(&store, &same), OfferState::UpToDate);
    }

    #[test]
    fn installing_a_pack_installs_what_it_needs_first() {
        let offers: Vec<Offer> = vec![
            offer("compact", "1.0.0", &[("items", "2.0")]),
            offer("items", "2.1.0", &[("base", "1.0")]),
            offer("base", "1.0.0", &[]),
        ];
        let plan: Vec<PackId> = install_plan(&id("compact"), &offers, &[]).unwrap();
        assert_eq!(plan, vec![id("base"), id("items"), id("compact")]);
    }

    #[test]
    fn a_need_already_met_is_not_downloaded_again() {
        let offers: Vec<Offer> = vec![
            offer("compact", "1.0.0", &[("oot", "0.2")]),
            offer("oot", "0.3.0", &[]),
        ];
        let installed: Vec<Installed> = vec![have("oot", "0.2.0", Origin::Shipped)];
        let plan: Vec<PackId> = install_plan(&id("compact"), &offers, &installed).unwrap();
        assert_eq!(plan, vec![id("compact")]);
    }

    #[test]
    fn a_need_nobody_has_stops_the_installation() {
        let offers: Vec<Offer> = vec![offer("compact", "1.0.0", &[("oot", "1.0")])];
        let installed: Vec<Installed> = vec![have("oot", "0.2.0", Origin::Shipped)];
        assert_eq!(
            install_plan(&id("compact"), &offers, &installed),
            Err(PlanError::NeedUnmet {
                by: id("compact"),
                need: id("oot"),
                minimum: version("1.0"),
            })
        );
    }

    #[test]
    fn packs_that_need_each_other_are_planned_once() {
        let offers: Vec<Offer> = vec![
            offer("left", "1.0.0", &[("right", "1.0")]),
            offer("right", "1.0.0", &[("left", "1.0")]),
        ];
        let plan: Vec<PackId> = install_plan(&id("left"), &offers, &[]).unwrap();
        assert_eq!(plan, vec![id("right"), id("left")]);
    }

    #[test]
    fn shipped_packs_stay_installed() {
        let installed: Vec<Installed> = vec![
            have("oot", "0.2.0", Origin::Shipped),
            have("compact", "1.0.0", Origin::Added),
        ];
        assert_eq!(
            can_uninstall(&id("oot"), &installed),
            Err(UninstallError::Shipped(id("oot")))
        );
        assert_eq!(can_uninstall(&id("compact"), &installed), Ok(()));
        assert_eq!(
            can_uninstall(&id("zelda"), &installed),
            Err(UninstallError::NotInstalled(id("zelda")))
        );
    }
}
