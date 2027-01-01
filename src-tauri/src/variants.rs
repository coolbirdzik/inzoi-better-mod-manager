use crate::{
    deployment_target, enable_manifest, err, library, manage_catalogue_mod, move_deployed_error,
    set_mod_enabled_core, staging, write_store, Mod, Result, State, Store,
};
use std::{
    fs,
    path::{Path, PathBuf},
};

fn versions(store: &Store, id: &str) -> Result<(Mod, Vec<Mod>)> {
    let mods = library::catalogue(store).0;
    let eligible = |item: &Mod| !item.legacy && !item.archive && item.superseded_by.is_none();
    let selected = mods
        .iter()
        .find(|item| item.id == id && eligible(item))
        .ok_or("This mod copy is no longer available")?
        .clone();
    let other_active = mods
        .into_iter()
        .filter(|item| {
            item.id != id
                && eligible(item)
                && item.enabled
                && item.project.eq_ignore_ascii_case(&selected.project)
        })
        .collect();
    Ok((selected, other_active))
}

#[tauri::command(async)]
pub(crate) fn use_mod_variant(id: String, state: tauri::State<State>) -> Result<String> {
    use_variant(id, &state)
}

fn use_variant(id: String, state: &State) -> Result<String> {
    let (_, active) = {
        let store = state.store.lock().map_err(err)?;
        versions(&store, &id)?
    };
    if active.is_empty() {
        return set_mod_enabled_core(id, true, state);
    }

    // Recognize external copies before editing their deployments. Adoption
    // gives each copy a library backup and the same ownership checks as toggle.
    let id = manage_catalogue_mod(id, state)?;
    for item in active {
        manage_catalogue_mod(item.id, state)?;
    }

    let mut store = state.store.lock().map_err(err)?;
    let (selected, active) = versions(&store, &id)?;
    if !selected.managed || active.iter().any(|item| !item.managed) {
        return Err("The installed copies changed. Refresh and choose a copy again.".into());
    }
    let target = deployment_target(&store.settings, &selected)?;
    let game = Path::new(&store.settings.mods_dir)
        .canonicalize()
        .map_err(err)?;
    let recovery = game
        .parent()
        .ok_or("Missing Mods parent")?
        .join(".inzoimm-disabled");
    fs::create_dir_all(&recovery).map_err(err)?;

    let mut moves = Vec::new();
    for item in &active {
        let path = deployment_target(&store.settings, item)?;
        verify_owner(&path, &item.id)?;
        moves.push((path, recovery.join(uuid::Uuid::new_v4().to_string())));
    }

    let existing = target.exists()
        && !moves.iter().any(|(path, _)| {
            library::same_path(&path.to_string_lossy(), &target.to_string_lossy())
        });
    let mut activation = if existing {
        verify_owner(&target, &id)?;
        Activation::Existing {
            original: fs::read(target.join("mod_manifest.json")).map_err(err)?,
            touched: false,
        }
    } else {
        let staged = staging::prepare_deployment(&store.settings, &selected)?;
        Activation::Staged {
            staged,
            published: false,
        }
    };

    let previous = store.mods.clone();
    let mut moved = 0;
    let result = (|| -> Result<()> {
        for (item, (path, backup)) in active.iter().zip(&moves) {
            fs::rename(path, backup).map_err(|error| move_deployed_error(error, item, path))?;
            moved += 1;
        }
        match &mut activation {
            Activation::Existing { touched, .. } => {
                *touched = true;
                enable_manifest(&target)?;
            }
            Activation::Staged { staged, published } => {
                if target.exists() {
                    return Err("The deployment target is occupied".into());
                }
                fs::rename(staged, &target).map_err(err)?;
                *published = true;
            }
        }
        for item in &mut store.mods {
            if item.id == id {
                item.enabled = true;
            } else if active.iter().any(|other| other.id == item.id) {
                item.enabled = false;
            }
        }
        write_store(state, &store)
    })();
    if let Err(error) = result {
        store.mods = previous;
        let mut rollback_errors = Vec::new();
        activation.rollback(&target, &mut rollback_errors);
        for (path, backup) in moves[..moved].iter().rev() {
            if let Err(rollback) = fs::rename(backup, path) {
                rollback_errors.push(format!(
                    "{} → {}: {rollback}",
                    backup.display(),
                    path.display()
                ));
            }
        }
        return if rollback_errors.is_empty() {
            Err(error)
        } else {
            Err(format!(
                "{error}\nRecovery incomplete:\n{}",
                rollback_errors.join("\n")
            ))
        };
    }
    Ok(id)
}

fn verify_owner(path: &Path, id: &str) -> Result<()> {
    if fs::read_to_string(path.join(".inzoimm-owner"))
        .ok()
        .as_deref()
        == Some(id)
    {
        Ok(())
    } else {
        Err(format!("Ownership marker mismatch: {}", path.display()))
    }
}

enum Activation {
    Existing { original: Vec<u8>, touched: bool },
    Staged { staged: PathBuf, published: bool },
}

impl Activation {
    fn rollback(&self, target: &Path, errors: &mut Vec<String>) {
        match self {
            Self::Existing { original, touched } => {
                let manifest = target.join("mod_manifest.json");
                if *touched && fs::read(&manifest).ok().as_deref() != Some(original.as_slice()) {
                    if let Err(error) = fs::write(manifest, original) {
                        errors.push(format!("{}: {error}", target.display()));
                    }
                }
            }
            Self::Staged { staged, published } => {
                if *published {
                    if let Err(error) = fs::rename(target, staged) {
                        errors.push(format!("{}: {error}", target.display()));
                        return;
                    }
                }
                let _ = fs::remove_dir_all(staged);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn fixture() -> (tempfile::TempDir, State, PathBuf, PathBuf) {
        let temp = tempfile::tempdir().unwrap();
        let game = temp.path().join("Game");
        let library = temp.path().join("Library");
        fs::create_dir_all(&game).unwrap();
        let mut store: Store = serde_json::from_value(json!({
            "settings":{"mods_dir":game,"library_dir":library},"mods":[]
        }))
        .unwrap();
        let active = game.join("Furniture");
        let other = game.join("Local").join("Furniture");
        for (id, deployed) in [
            ("old", Some(&active)),
            ("other", Some(&other)),
            ("chosen", None),
        ] {
            let path = library.join(id);
            fs::create_dir_all(&path).unwrap();
            let manifest = json!({"ProjectName":"Furniture","Version":id}).to_string();
            fs::write(path.join("mod_manifest.json"), &manifest).unwrap();
            fs::write(path.join("payload.txt"), id).unwrap();
            let mut record = crate::read_mod(&path, id.to_string(), true).unwrap();
            if let Some(deployed) = deployed {
                fs::create_dir_all(deployed).unwrap();
                fs::write(deployed.join("mod_manifest.json"), &manifest).unwrap();
                fs::write(deployed.join(".inzoimm-owner"), id).unwrap();
                fs::write(deployed.join("payload.txt"), id).unwrap();
                record.enabled = true;
                record.deployed_path = Some(deployed.to_string_lossy().into_owned());
            }
            store.mods.push(record);
        }
        let state = State {
            file: temp.path().join("library.json"),
            store: std::sync::Mutex::new(store),
            pending: Default::default(),
            requests: Default::default(),
            mod_updates: Default::default(),
        };
        (temp, state, active, other)
    }

    #[test]
    fn choosing_a_copy_disables_the_other_deployments_and_keeps_all_library_entries() {
        let (_temp, state, deployed, other) = fixture();
        assert_eq!(use_variant("chosen".into(), &state).unwrap(), "chosen");
        let store = state.store.lock().unwrap();
        assert_eq!(
            store
                .mods
                .iter()
                .filter(|m| m.enabled)
                .map(|m| m.id.as_str())
                .collect::<Vec<_>>(),
            ["chosen"]
        );
        assert!(store
            .mods
            .iter()
            .all(|m| Path::new(&m.path).is_dir() && m.superseded_by.is_none()));
        assert_eq!(
            fs::read_to_string(deployed.join("payload.txt")).unwrap(),
            "chosen"
        );
        assert!(!other.exists());
    }

    #[test]
    fn failed_store_commit_restores_both_original_deployments() {
        let (_temp, state, deployed, other) = fixture();
        fs::create_dir(&state.file).unwrap();
        assert!(use_variant("chosen".into(), &state).is_err());
        let store = state.store.lock().unwrap();
        assert_eq!(
            store
                .mods
                .iter()
                .filter(|m| m.enabled)
                .map(|m| m.id.as_str())
                .collect::<Vec<_>>(),
            ["old", "other"]
        );
        assert_eq!(
            fs::read_to_string(deployed.join("payload.txt")).unwrap(),
            "old"
        );
        assert_eq!(
            fs::read_to_string(other.join("payload.txt")).unwrap(),
            "other"
        );
    }

    #[test]
    fn keeping_an_enabled_copy_disables_only_the_other_deployment() {
        let (_temp, state, deployed, other) = fixture();
        assert_eq!(use_variant("old".into(), &state).unwrap(), "old");
        let store = state.store.lock().unwrap();
        assert_eq!(
            store
                .mods
                .iter()
                .filter(|m| m.enabled)
                .map(|m| m.id.as_str())
                .collect::<Vec<_>>(),
            ["old"]
        );
        assert_eq!(
            fs::read_to_string(deployed.join("payload.txt")).unwrap(),
            "old"
        );
        assert!(!other.exists());
    }
}
