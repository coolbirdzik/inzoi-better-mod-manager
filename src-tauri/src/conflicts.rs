mod containers;
mod modkit;
mod patches;

use crate::{err, legacy, scan_with_options, Mod, Result, State, Store};
use serde::Serialize;
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
};
use walkdir::WalkDir;

const MAX_FINDINGS: usize = 5_000;
const MAX_WARNINGS: usize = 100;
const MAX_COMPARISONS: usize = 1_000_000;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
enum ConflictLevel {
    Conflict,
    Overlap,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
enum Kind {
    Project,
    Patch,
    Asset,
}

#[derive(Serialize)]
struct Participant {
    mod_id: String,
    name: String,
    path: String,
    file: String,
    detail: String,
}

#[derive(Serialize)]
struct Finding {
    kind: Kind,
    level: ConflictLevel,
    target: String,
    mods: Vec<Participant>,
}

#[derive(Serialize)]
struct SharedDependency {
    target: String,
    mods: usize,
}

#[derive(Default, Serialize)]
pub(crate) struct Report {
    mods_scanned: usize,
    legacy_without_enabler: usize,
    findings: Vec<Finding>,
    warnings: Vec<String>,
    omitted: usize,
    omitted_warnings: usize,
    shared_dependencies: Vec<SharedDependency>,
}

impl Report {
    fn warn(&mut self, warning: String) {
        if self.warnings.len() < MAX_WARNINGS {
            self.warnings.push(warning);
        } else {
            self.omitted_warnings += 1;
        }
    }
}

#[derive(Default)]
struct Findings {
    conflicts: Vec<Finding>,
    overlaps: Vec<Finding>,
    omitted: usize,
}

impl Findings {
    fn push(&mut self, finding: Finding) {
        let group = match finding.level {
            ConflictLevel::Conflict => &mut self.conflicts,
            ConflictLevel::Overlap => &mut self.overlaps,
        };
        if group.len() < MAX_FINDINGS {
            group.push(finding);
        } else {
            self.omitted += 1;
        }
    }

    fn finish(mut self, report: &mut Report) {
        self.conflicts.append(&mut self.overlaps);
        self.conflicts
            .sort_by(|a, b| (a.level, a.kind, &a.target).cmp(&(b.level, b.kind, &b.target)));
        report.omitted = self.omitted + self.conflicts.len().saturating_sub(MAX_FINDINGS);
        self.conflicts.truncate(MAX_FINDINGS);
        report.findings = self.conflicts;
    }
}

#[tauri::command]
pub(crate) async fn scan_mod_conflicts(state: tauri::State<'_, State>) -> Result<Report> {
    let store = state.store.lock().map_err(err)?.clone();
    tauri::async_runtime::spawn_blocking(move || scan(&store))
        .await
        .map_err(err)
}

fn installed_mods(store: &Store, report: &mut Report) -> Vec<Mod> {
    let game = Path::new(&store.settings.mods_dir);
    let (mut mods, warnings) = scan_with_options(game, true);
    for warning in warnings {
        report.warn(warning);
    }
    mods.retain(|item| item.enabled);

    // Keep the live path and manifest data. The manager ID lets the report
    // open the matching library card, including adopted and updated mods.
    let managed: HashMap<_, _> = store
        .mods
        .iter()
        .filter(|item| !item.archive && item.superseded_by.is_none())
        .map(|item| (item.id.as_str(), item))
        .collect();
    for item in &mut mods {
        let path = Path::new(&item.path);
        if let Ok(owner) = fs::read_to_string(path.join(".inzoimm-owner")) {
            if let Some(saved) = managed.get(owner.trim()) {
                let deployed = saved
                    .deployed_path
                    .as_ref()
                    .map(PathBuf::from)
                    .unwrap_or_else(|| game.join(&saved.project));
                if crate::library::same_path(&deployed.to_string_lossy(), &item.path) {
                    item.id.clone_from(&saved.id);
                    item.name.clone_from(&saved.name);
                }
            }
        }
    }

    let paks = Path::new(store.settings.paks());
    if !store.settings.paks().is_empty() {
        if !paks.is_dir() {
            report.warn(format!(
                "Legacy PAK folder is unavailable: {}",
                paks.display()
            ));
        } else {
            let (mut legacy_mods, warnings) = legacy::scan(paks);
            for warning in warnings {
                report.warn(warning);
            }
            legacy_mods.retain(|item| item.enabled);
            if legacy::enabler_installed(&store.settings) == Some(true) {
                mods.append(&mut legacy_mods);
            } else {
                report.legacy_without_enabler = legacy_mods.len();
            }
        }
    }
    mods.sort_by(|a, b| (&a.path, &a.id).cmp(&(&b.path, &b.id)));
    mods
}

struct LocatedChange {
    owner: usize,
    file: String,
    change: patches::Change,
}

#[derive(Default)]
struct AssetCopy {
    members: BTreeMap<&'static str, Option<containers::Digest>>,
    file: String,
    shared_dependency: bool,
}

type AssetIndex = BTreeMap<String, BTreeMap<usize, AssetCopy>>;

fn scan(store: &Store) -> Report {
    let mut report = Report::default();
    let mods = installed_mods(store, &mut report);
    report.mods_scanned = mods.len();
    let mut projects = BTreeMap::<_, Vec<_>>::new();
    let mut patches = BTreeMap::<_, Vec<_>>::new();
    let mut assets = AssetIndex::new();
    for (owner, item) in mods.iter().enumerate() {
        let path = Path::new(&item.path);
        if item.legacy {
            scan_legacy(owner, path, &mut assets, &mut report);
            continue;
        }
        projects
            .entry(item.project.to_ascii_lowercase())
            .or_default()
            .push(owner);
        scan_mod(owner, item, &mut patches, &mut assets, &mut report);
    }

    let mut findings = Findings::default();
    for group in projects.into_values().filter(|group| group.len() > 1) {
        findings.push(Finding {
            kind: Kind::Project,
            level: ConflictLevel::Conflict,
            target: mods[group[0]].project.clone(),
            mods: group
                .into_iter()
                .map(|owner| participant(&mods[owner], "mod_manifest.json", String::new()))
                .collect(),
        });
    }
    if !compare_patches(patches, &mods, &mut findings) {
        report.warn("JsonPatch comparison stopped at the scan limit".into());
    }
    if !compare_assets(
        assets,
        &mods,
        &mut findings,
        &mut report.shared_dependencies,
    ) {
        report.warn("Asset comparison stopped at the scan limit".into());
    }
    findings.finish(&mut report);
    report
}

fn participant(item: &Mod, file: &str, detail: String) -> Participant {
    Participant {
        mod_id: item.id.clone(),
        name: if item.name.is_empty() {
            &item.project
        } else {
            &item.name
        }
        .clone(),
        path: item.path.clone(),
        file: file.to_owned(),
        detail,
    }
}

fn scan_mod(
    owner: usize,
    item: &Mod,
    changes: &mut BTreeMap<(String, String), Vec<LocatedChange>>,
    assets: &mut AssetIndex,
    report: &mut Report,
) {
    let root = Path::new(&item.path);
    let cook = modkit::Cook::from_mod(item, root);
    for entry in WalkDir::new(root)
        .follow_links(false)
        .sort_by_file_name()
        .into_iter()
        .filter_entry(|entry| {
            if entry.depth() == 0 || !entry.file_type().is_dir() {
                return true;
            }
            let name = entry.file_name().to_string_lossy();
            !name.starts_with('.')
                && !entry.path().join("mod_manifest.json").is_file()
                && platform_matches(entry.path(), root)
        })
    {
        let entry = match entry {
            Ok(entry) => entry,
            Err(error) => {
                report.warn(error.to_string());
                continue;
            }
        };
        if !entry.file_type().is_file() {
            continue;
        }
        let relative = entry.path().strip_prefix(root).unwrap_or(entry.path());
        let file = relative.to_string_lossy().into_owned();
        if relative.starts_with(Path::new("non_ufs").join("JsonPatch"))
            && has_extension(relative, "json")
        {
            match patches::read(entry.path()) {
                Ok((parsed, unknown)) => {
                    for change in parsed {
                        changes
                            .entry(change.scope.clone())
                            .or_default()
                            .push(LocatedChange {
                                owner,
                                file: file.clone(),
                                change,
                            });
                    }
                    if unknown > 0 {
                        report.warn(format!(
                            "{}: {unknown} unsupported JsonPatch operation(s)",
                            entry.path().display()
                        ));
                    }
                }
                Err(error) => report.warn(format!("{}: {error}", entry.path().display())),
            }
        } else if has_extension(relative, "pak") || has_extension(relative, "utoc") {
            let cook = cook
                .as_ref()
                .filter(|cook| cook.matches_container(relative));
            scan_container(owner, entry.path(), &file, cook, assets, report);
        }
    }
}

fn platform_matches(path: &Path, root: &Path) -> bool {
    let Some(relative) = path.strip_prefix(root).ok() else {
        return false;
    };
    let mut components = relative.iter();
    let Some(folder) = components.next_back() else {
        return true;
    };
    if !components
        .next_back()
        .is_some_and(|part| part.eq_ignore_ascii_case("Paks"))
    {
        return true;
    }
    if folder.eq_ignore_ascii_case("Mac") || folder.eq_ignore_ascii_case("MacNoEditor") {
        cfg!(target_os = "macos")
    } else if folder.eq_ignore_ascii_case("Windows")
        || folder.eq_ignore_ascii_case("WindowsNoEditor")
    {
        !cfg!(target_os = "macos")
    } else {
        true
    }
}

fn has_extension(path: &Path, suffix: &str) -> bool {
    path.extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case(suffix))
}

fn scan_legacy(owner: usize, pak: &Path, assets: &mut AssetIndex, report: &mut Report) {
    let Some(folder) = pak.parent() else { return };
    let Ok(members) = fs::read_dir(folder) else {
        report.warn(format!(
            "Could not list container companions in {}",
            folder.display()
        ));
        return;
    };
    let stem = pak.file_stem().unwrap_or_default();
    let mut companions = Vec::new();
    for entry in members {
        let entry = match entry {
            Ok(entry) => entry,
            Err(error) => {
                report.warn(error.to_string());
                continue;
            }
        };
        let path = entry.path();
        if !has_extension(&path, "utoc")
            || !path
                .file_stem()
                .is_some_and(|part| part.eq_ignore_ascii_case(stem))
        {
            continue;
        }
        if entry.file_type().is_ok_and(|kind| kind.is_file()) {
            companions.push(path);
        }
    }
    companions.sort();
    for container in std::iter::once(pak).chain(companions.iter().map(PathBuf::as_path)) {
        let file = container.file_name().unwrap_or_default().to_string_lossy();
        scan_container(owner, container, &file, None, assets, report);
    }
}

fn scan_container(
    owner: usize,
    path: &Path,
    file: &str,
    cook: Option<&modkit::Cook>,
    assets: &mut AssetIndex,
    report: &mut Report,
) {
    let entries = if has_extension(path, "pak") {
        containers::pak(path)
    } else {
        if !has_companion(path, "ucas") {
            report.warn(format!(
                "{}: .ucas companion is missing or disabled",
                path.display()
            ));
            return;
        }
        containers::iostore(path)
    };
    let entries = match entries {
        Ok(entries) => entries,
        Err(error) => {
            report.warn(format!("{}: {error}", path.display()));
            return;
        }
    };
    let packages: Vec<_> = entries
        .into_iter()
        .filter_map(|entry| {
            let package = containers::package(&entry.path)?;
            Some((package, entry.digest))
        })
        .collect();
    let paths = if cook.is_some() {
        packages
            .iter()
            .map(|(package, _)| package.target.as_str())
            .collect()
    } else {
        HashSet::new()
    };
    for (package, digest) in &packages {
        let dependency = cook.is_some_and(|cook| cook.shared_dependency(package, &paths));
        let copy = assets
            .entry(package.target.clone())
            .or_default()
            .entry(owner)
            .or_default();
        copy.shared_dependency = dependency && (copy.members.is_empty() || copy.shared_dependency);
        if copy.file.is_empty() || digest.is_some() && copy.members.values().all(Option::is_none) {
            copy.file = file.to_owned();
        }
        copy.members
            .entry(package.member)
            .and_modify(|old| {
                // Multiple entries inside one mod can make the effective content
                // ambiguous. Treat it as unknown unless the fingerprints agree.
                if old != digest {
                    *old = None;
                }
            })
            .or_insert(*digest);
    }
}

fn has_companion(path: &Path, extension: &str) -> bool {
    if fs::symlink_metadata(path.with_extension(extension)).is_ok_and(|meta| meta.is_file()) {
        return true;
    }
    path.parent()
        .and_then(|parent| fs::read_dir(parent).ok())
        .is_some_and(|entries| {
            entries.flatten().any(|entry| {
                has_extension(&entry.path(), extension)
                    && entry
                        .path()
                        .file_stem()
                        .zip(path.file_stem())
                        .is_some_and(|(a, b)| a.eq_ignore_ascii_case(b))
                    && entry.file_type().is_ok_and(|kind| kind.is_file())
            })
        })
}

fn compare_patches(
    groups: BTreeMap<(String, String), Vec<LocatedChange>>,
    mods: &[Mod],
    findings: &mut Findings,
) -> bool {
    let mut remaining = MAX_COMPARISONS;
    for changes in groups.into_values() {
        let mut seen = std::collections::HashSet::new();
        for (index, a) in changes.iter().enumerate() {
            for b in &changes[index + 1..] {
                if a.owner == b.owner {
                    continue;
                }
                if remaining == 0 {
                    return false;
                }
                remaining -= 1;
                let Some(level) = patches::overlaps(&a.change, &b.change) else {
                    continue;
                };
                let a_key = (a.owner, &a.change.target, &a.change.method_name, &a.file);
                let b_key = (b.owner, &b.change.target, &b.change.method_name, &b.file);
                if !seen.insert((a_key, b_key, level)) {
                    continue;
                }
                let target = if a.change.target == b.change.target {
                    a.change.target.clone()
                } else {
                    format!("{} ↔ {}", a.change.target, b.change.target)
                };
                findings.push(Finding {
                    kind: Kind::Patch,
                    level,
                    target,
                    mods: vec![
                        participant(&mods[a.owner], &a.file, patches::evidence(&a.change)),
                        participant(&mods[b.owner], &b.file, patches::evidence(&b.change)),
                    ],
                });
            }
        }
    }
    true
}

fn compare_assets(
    assets: AssetIndex,
    mods: &[Mod],
    findings: &mut Findings,
    shared: &mut Vec<SharedDependency>,
) -> bool {
    let mut remaining = MAX_COMPARISONS;
    for (target, copies) in assets.into_iter().filter(|(_, copies)| copies.len() > 1) {
        let mut dependency_owners = HashSet::new();
        for (&a, left) in &copies {
            for (&b, right) in
                copies.range((std::ops::Bound::Excluded(a), std::ops::Bound::Unbounded))
            {
                if remaining == 0 {
                    return false;
                }
                remaining -= 1;
                let mut equal = left.members.len() == right.members.len();
                let mut different = false;
                for (member, left) in &left.members {
                    match (*left, right.members.get(member).copied().flatten()) {
                        (Some(left), Some(right)) if left.comparable(right) => {
                            different |= left != right;
                            equal &= left == right;
                        }
                        _ => equal = false,
                    }
                }
                if equal {
                    continue;
                }
                if left.shared_dependency && right.shared_dependency {
                    dependency_owners.extend([a, b]);
                    continue;
                }
                findings.push(Finding {
                    kind: Kind::Asset,
                    level: if different {
                        ConflictLevel::Conflict
                    } else {
                        ConflictLevel::Overlap
                    },
                    target: target.clone(),
                    mods: vec![
                        participant(&mods[a], &left.file, String::new()),
                        participant(&mods[b], &right.file, String::new()),
                    ],
                });
            }
        }
        if !dependency_owners.is_empty() {
            shared.push(SharedDependency {
                target,
                mods: dependency_owners.len(),
            });
        }
    }
    true
}

#[cfg(test)]
mod tests;
