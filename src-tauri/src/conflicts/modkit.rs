use super::containers::Package;
use crate::Mod;
use std::{collections::HashSet, path::Path};

pub(super) struct Cook {
    project: String,
    assets: HashSet<String>,
}

impl Cook {
    pub(super) fn from_mod(item: &Mod, root: &Path) -> Option<Self> {
        let manifest = item.metadata.get("mod_manifest.json")?;
        let assets = crate::value(manifest, "Assets")?.as_array()?;
        if !root.join(format!("{}.uplugin", item.project)).is_file() {
            return None;
        }
        let assets = assets
            .iter()
            .map(|asset| {
                let path = asset.as_str()?.replace('\\', "/").to_ascii_lowercase();
                Some(path.split('.').next()?.to_owned())
            })
            .collect::<Option<HashSet<_>>>()?;
        Some(Self {
            project: item.project.to_ascii_lowercase(),
            assets,
        })
    }

    pub(super) fn matches_container(&self, relative: &Path) -> bool {
        let parts: Vec<_> = relative
            .iter()
            .map(|part| part.to_string_lossy().to_ascii_lowercase())
            .collect();
        let [content, paks, platform, file] = parts.as_slice() else {
            return false;
        };
        if content != "content" || paks != "paks" || !matches!(platform.as_str(), "windows" | "mac")
        {
            return false;
        }
        file.rsplit_once('.')
            .is_some_and(|(stem, _)| stem == format!("{}inzoimodkit-{platform}", self.project))
    }

    pub(super) fn shared_dependency(
        &self,
        package: &Package,
        package_paths: &HashSet<&str>,
    ) -> bool {
        if !package.modkit_base {
            return false;
        }
        let Some(relative) = package.target.strip_prefix("/game/") else {
            return false;
        };
        // ModKit cooks these stock CAZ references and localization tables
        // into many plugins. Other game packages still use the normal rules.
        let common = matches!(
            relative,
            "characters/skeletons/sk_base"
                | "characters/materials/mastermaterials/common/m_char_standard_master"
        ) || ["data/string_e01/data/", "data/string_e01/ui/"]
            .iter()
            .any(|prefix| {
                relative
                    .strip_prefix(prefix)
                    .is_some_and(|leaf| leaf.starts_with("st_") && !leaf.contains('/'))
            });
        if !common || self.assets.contains(&package.target) {
            return false;
        }
        // Manifest entries are plugin-relative. If a relative declaration
        // also matches the stock path, resolve it against this cook's own
        // namespace before deciding whether the base copy is incidental.
        let declared_relative =
            self.assets.contains(relative) || self.assets.contains(&format!("/{relative}"));
        !declared_relative
            || package_paths.contains(format!("/{}/{relative}", self.project).as_str())
    }
}
