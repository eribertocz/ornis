//! The kind of version of `ornis` a new row needs (CMP-1.4).

use crate::precedence::{self, Parts};
use crate::row::{BundledProvider, PlatformSet};
use ornis_findings::{Module, Version};
use std::cmp::Ordering;

/// The kind of version of `ornis` a row needs, from the smallest to the largest.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum VersionKind {
    /// A patch version.
    Patch,
    /// A minor version.
    Minor,
    /// A major version.
    Major,
}

/// What changed in `ornis` itself from the previous row, which the platform sets cannot show.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum OrnisChange {
    /// No change of `ornis`, or none visible to the customer.
    Invisible,
    /// A new feature of `ornis`.
    Feature,
    /// A change that needs the customer to act.
    CustomerAction,
}

/// A change from the previous row that the table of CMP-1.4 does not classify, so that no kind
/// of version is given for it (PRI-10).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum UnclassifiedChange {
    /// A module of the previous row is not in the new one.
    ModuleRemoved(Module),
    /// A module has an earlier release than in the previous row, or another pre-release of the
    /// same version.
    ModuleNotNewer(Module),
    /// A new minor version of C6 under the same major version.
    ContractMinor,
    /// The required platforms tested changed.
    Platforms,
    /// The bundled provider was added or removed, or changed other than by a patch release.
    BundledProvider,
}

/// The kind of version of `ornis` the row of `next` needs after the row of `previous` (CMP-1.4):
/// the largest kind any change needs. Only patch releases, or only an invisible change of
/// `ornis`, is a patch; a minor release of a module, a module added or a new feature is a minor;
/// a major release of a module, a new major version of C6 or a change that needs the customer to
/// act is a major. A change the table does not classify is returned as such.
pub fn version_kind(
    previous: &PlatformSet,
    next: &PlatformSet,
    ornis: OrnisChange,
) -> Result<VersionKind, UnclassifiedChange> {
    let mut kind = match ornis {
        OrnisChange::Invisible => VersionKind::Patch,
        OrnisChange::Feature => VersionKind::Minor,
        OrnisChange::CustomerAction => VersionKind::Major,
    };
    kind = kind.max(contract_kind(previous, next)?);
    if previous.platforms != next.platforms {
        return Err(UnclassifiedChange::Platforms);
    }
    kind = kind.max(provider_kind(
        previous.bundled_provider.as_ref(),
        next.bundled_provider.as_ref(),
    )?);
    if let Some((removed, _)) = previous
        .modules
        .iter()
        .find(|(module, _)| next.release(*module).is_none())
    {
        return Err(UnclassifiedChange::ModuleRemoved(*removed));
    }
    for (module, version) in &next.modules {
        let module_kind = match previous.release(*module) {
            None => VersionKind::Minor,
            Some(earlier) => release_kind(earlier, version).ok_or(UnclassifiedChange::ModuleNotNewer(*module))?,
        };
        kind = kind.max(module_kind);
    }
    Ok(kind)
}

fn contract_kind(previous: &PlatformSet, next: &PlatformSet) -> Result<VersionKind, UnclassifiedChange> {
    let (earlier, later) = (previous.delivery_contract, next.delivery_contract);
    if earlier.major() != later.major() {
        Ok(VersionKind::Major)
    } else if earlier.minor() != later.minor() {
        Err(UnclassifiedChange::ContractMinor)
    } else {
        Ok(VersionKind::Patch)
    }
}

fn provider_kind(
    previous: Option<&BundledProvider>,
    next: Option<&BundledProvider>,
) -> Result<VersionKind, UnclassifiedChange> {
    match (previous, next) {
        (None, None) => Ok(VersionKind::Patch),
        (Some(earlier), Some(later)) if earlier == later => Ok(VersionKind::Patch),
        (Some(earlier), Some(later)) if earlier.name == later.name => {
            let parse = |text: &str| Version::parse(text);
            let versions = parse(earlier.version.as_str()).zip(parse(later.version.as_str()));
            match versions.and_then(|(earlier, later)| release_kind(&earlier, &later)) {
                Some(VersionKind::Patch) => Ok(VersionKind::Patch),
                _ => Err(UnclassifiedChange::BundledProvider),
            }
        }
        _ => Err(UnclassifiedChange::BundledProvider),
    }
}

/// The kind of a release from `earlier` to `later`: no change is a patch; `None` when `later` is
/// not newer, or differs only in its pre-release.
fn release_kind(earlier: &Version, later: &Version) -> Option<VersionKind> {
    if earlier == later {
        return Some(VersionKind::Patch);
    }
    let (Some(Parts { numbers: from, .. }), Some(Parts { numbers: to, .. })) =
        (precedence::parts(earlier), precedence::parts(later))
    else {
        return None;
    };
    if precedence::compare(earlier, later) != Ordering::Less || from == to {
        return None;
    }
    Some(if to.0 != from.0 {
        VersionKind::Major
    } else if to.1 != from.1 {
        VersionKind::Minor
    } else {
        VersionKind::Patch
    })
}
