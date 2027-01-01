use super::*;
use serde_json::{json, Value};

fn setup() -> (tempfile::TempDir, Store, PathBuf) {
    let temp = tempfile::tempdir().unwrap();
    let game = temp.path().join("GameMods");
    fs::create_dir(&game).unwrap();
    let store = serde_json::from_value(json!({
        "settings": { "mods_dir": game, "library_dir": temp.path().join("Library") },
        "mods": []
    }))
    .unwrap();
    (temp, store, game)
}

fn write(path: &Path, data: impl AsRef<[u8]>) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, data).unwrap();
}

fn manifest(path: &Path, project: &str, enabled: bool) {
    write(
        &path.join("mod_manifest.json"),
        json!({"ProjectName":project,"bEnable":enabled}).to_string(),
    );
}

fn patch(path: &Path, operations: &[Value]) {
    write(
        &path.join("non_ufs/JsonPatch/Object_patch.json"),
        json!({"Struct":"Object","PatchList":operations}).to_string(),
    );
}

fn change(method: &str, query: &str, value: Value) -> Value {
    json!({"Method": method, "Query": query, "Value": value, "Enabled": true})
}

#[test]
fn scans_live_paths_only_and_keeps_the_managed_id_for_navigation() {
    let (temp, mut store, game) = setup();
    let local = game.join("Local/Managed");
    let external = game.join("88849/Other");
    let source = temp.path().join("Library/Managed");
    let disabled = game.join("Disabled");
    manifest(&local, "Furniture", true);
    manifest(&external, "fUrniture", true);
    manifest(&source, "Furniture", true);
    manifest(&disabled, "Furniture", false);
    write(&local.join(".inzoimm-owner"), b"managed");
    patch(
        &source,
        &[change("Override", "Object[ID=Chair].Price", json!(30))],
    );
    patch(
        &local,
        &[change("Override", "Object[Id=Chair].Price", json!(50))],
    );
    patch(
        &external,
        &[change("Override", "Object[Id=Chair].Price", json!(30))],
    );
    let mut item = crate::read_mod(&source, "managed".into(), true).unwrap();
    item.deployed_path = Some(local.to_string_lossy().into_owned());
    store.mods.push(item);

    let report = scan(&store);
    assert_eq!(report.mods_scanned, 2);
    assert_eq!(report.findings.len(), 2);
    assert!(report
        .findings
        .iter()
        .any(|finding| finding.kind == Kind::Project));
    let finding = report
        .findings
        .iter()
        .find(|finding| finding.kind == Kind::Patch)
        .unwrap();
    let participant = finding
        .mods
        .iter()
        .find(|member| member.mod_id == "managed")
        .unwrap();
    assert!(crate::library::same_path(
        &participant.path,
        &local.to_string_lossy()
    ));
    assert_eq!(participant.detail, "Override 50");
    assert!(report.warnings.is_empty());
}

#[test]
fn disabling_the_reported_copy_clears_its_conflict_and_preserves_the_other_copy() {
    let (temp, store, game) = setup();
    let kept = game.join("Local/Furniture");
    let chosen = game.join("88849/Furniture");
    manifest(&kept, "Furniture", true);
    manifest(&chosen, "Furniture", true);
    write(&kept.join("data.txt"), b"kept content");
    write(&chosen.join("data.txt"), b"chosen content");
    let report = scan(&store);
    let participant = report.findings[0]
        .mods
        .iter()
        .find(|mod_| crate::library::same_path(&mod_.path, &chosen.to_string_lossy()))
        .unwrap();
    let state = State {
        file: temp.path().join("library.json"),
        store: std::sync::Mutex::new(store),
        pending: Default::default(),
        requests: Default::default(),
        mod_updates: Default::default(),
    };

    let id = crate::set_mod_enabled_core(participant.mod_id.clone(), false, &state).unwrap();
    let store = state.store.lock().unwrap();
    let disabled = store.mods.iter().find(|mod_| mod_.id == id).unwrap();
    assert!(!disabled.enabled);
    assert!(!chosen.exists());
    assert_eq!(fs::read(kept.join("data.txt")).unwrap(), b"kept content");
    assert_eq!(
        fs::read(Path::new(&disabled.path).join("data.txt")).unwrap(),
        b"chosen content"
    );
    let rescanned = scan(&store);
    assert_eq!(rescanned.mods_scanned, 1);
    assert!(rescanned.findings.is_empty());
}

#[test]
fn matches_patch_targets_and_handles_disjoint_rows_and_disabled_operations() {
    let (_temp, store, game) = setup();
    let a = game.join("A");
    let b = game.join("B");
    manifest(&a, "A", true);
    manifest(&b, "B", true);
    patch(
        &a,
        &[
            change("Append", "Object", json!({"ID":"Seat"})),
            change("Override", "Object[Id=Desk].Price", json!(10)),
            change("Remove", "Object[ID=Bed]", Value::Null),
            change("Override", "Object[*].Mass", json!(10)),
            change("Override", "Object[Id=Shelf].Color", json!("blue")),
            json!({"Method":"Override","Query":"Object[Id=Desk].Height","Value":1,"Enabled":false}),
        ],
    );
    patch(
        &b,
        &[
            change("Insert", "Object[B@Id=Lamp]", json!({"ID":"Seat"})),
            change("Append", "Object", json!({"ID":"Oven"})),
            change("Override", "Object[Id=Desk].Price", json!(10)),
            change("Override", "Object[Id=Bed].Price", json!(50)),
            change("Override", "Object[Id=Desk].Mass", json!(20)),
            change("Override", "Object[Id=Rack].Color", json!("green")),
            change("Override", "Object[Id=Desk].Height", json!(20)),
        ],
    );
    let report = scan(&store);
    // The wildcard can also see a row that another mod adds first.
    assert_eq!(report.findings.len(), 5);
    assert_eq!(
        report
            .findings
            .iter()
            .filter(|f| f.level == ConflictLevel::Conflict)
            .count(),
        1
    );
    assert!(report
        .findings
        .iter()
        .any(|f| f.level == ConflictLevel::Conflict && f.target == "Object[Id=Seat]"));
    assert!(report
        .findings
        .iter()
        .any(|f| f.target.contains("Object[Id=Bed].Price")));
    assert!(report
        .findings
        .iter()
        .any(|f| f.target.contains("Object[*].Mass")));
    assert!(report.warnings.is_empty());
}

fn put32(bytes: &mut Vec<u8>, number: u32) {
    bytes.extend(number.to_le_bytes());
}

fn string(bytes: &mut Vec<u8>, value: &str) {
    put32(bytes, (value.len() + 1) as u32);
    bytes.extend(value.bytes());
    bytes.push(0);
}

fn pak(mount: &str, folder: &str, files: &[&str]) -> Vec<u8> {
    let mut directory = Vec::new();
    put32(&mut directory, 1);
    string(&mut directory, folder);
    put32(&mut directory, files.len() as u32);
    for name in files {
        string(&mut directory, name);
        put32(&mut directory, 0);
    }
    let mut primary = Vec::new();
    string(&mut primary, mount);
    put32(&mut primary, files.len() as u32);
    primary.extend([0; 12]);
    put32(&mut primary, 1);
    primary.extend(0u64.to_le_bytes());
    primary.extend((directory.len() as u64).to_le_bytes());
    primary.extend([0; 20]);
    let mut result = directory;
    let offset = result.len() as u64;
    result.extend(&primary);
    result.extend([0; 17]);
    put32(&mut result, 0x5a6f12e1);
    put32(&mut result, 11);
    result.extend(offset.to_le_bytes());
    result.extend((primary.len() as u64).to_le_bytes());
    result.extend([0; 180]);
    result
}

fn toc(mount: &str, filename: &str, digest: u8) -> Vec<u8> {
    let mut directory = Vec::new();
    string(&mut directory, mount);
    for number in [1, u32::MAX, u32::MAX, u32::MAX, 0, 1, 0, u32::MAX, 0, 1] {
        put32(&mut directory, number);
    }
    string(&mut directory, filename);
    let mut bytes = vec![0; 144 + 22];
    bytes[..16].copy_from_slice(b"-==--==--==--==-");
    bytes[16] = 8;
    bytes[20..24].copy_from_slice(&144u32.to_le_bytes());
    bytes[24..28].copy_from_slice(&1u32.to_le_bytes());
    bytes[48..52].copy_from_slice(&(directory.len() as u32).to_le_bytes());
    bytes[80] = 8;
    bytes.extend(directory);
    bytes.extend([digest; 20]);
    bytes.extend([0; 4]);
    bytes
}

#[test]
fn compares_pak_and_iostore_paths_and_lowers_confidence_for_unverified_payloads() {
    let (temp, mut store, game) = setup();
    let legacy = temp.path().join("Game/BlueClient/Content/Paks/~mods");
    store.settings.paks_dir = Some(legacy.to_string_lossy().into_owned());
    write(
        &temp.path().join("Game").join(legacy::ENABLER_DLL),
        b"fixture",
    );
    write(
        &legacy.join("legacy.pak"),
        pak(
            "../../../BlueClient/",
            "/Content/Shared/",
            &["Chair.uasset", "Chair.uexp"],
        ),
    );
    write(
        &legacy.join("disabled.pak_disabled"),
        pak(
            "../../../BlueClient/",
            "/Content/Shared/",
            &["Chair.uasset"],
        ),
    );
    for (name, digest) in [("A", 1), ("B", 2), ("Copy", 1)] {
        let folder = game.join(name);
        manifest(&folder, name, true);
        write(
            &folder.join("assets.utoc"),
            toc(
                "../../../BlueClient/Content/Shared/",
                "Chair.uasset",
                digest,
            ),
        );
        write(&folder.join("assets.ucas"), b"fixture");
        write(
            &folder.join("private.pak"),
            pak(
                "../../../BlueClient/Plugins/",
                &format!("/{name}/Content/Shared/"),
                &["Chair.uasset"],
            ),
        );
    }
    let report = scan(&store);
    assert_eq!(report.mods_scanned, 4);
    assert!(report.warnings.is_empty(), "{:?}", report.warnings);
    assert_eq!(report.findings.len(), 5);
    assert!(report
        .findings
        .iter()
        .all(|f| f.kind == Kind::Asset && f.target == "/game/shared/chair"));
    assert_eq!(
        report
            .findings
            .iter()
            .filter(|f| f.level == ConflictLevel::Conflict)
            .count(),
        2
    );

    fs::remove_file(temp.path().join("Game").join(legacy::ENABLER_DLL)).unwrap();
    let report = scan(&store);
    assert_eq!(report.legacy_without_enabler, 1);
    assert_eq!(report.mods_scanned, 3);
    assert_eq!(report.findings.len(), 2);
}

#[test]
fn invalid_containers_and_unknown_patches_report_incomplete_coverage() {
    let (_temp, store, game) = setup();
    let folder = game.join("A");
    manifest(&folder, "A", true);
    patch(&folder, &[change("Unknown", "Object", Value::Null)]);
    write(
        &folder.join("missing.utoc"),
        toc("../../../BlueClient/Content/", "Chair.uasset", 1),
    );
    write(&folder.join("broken.pak"), [1, 2, 3]);
    let report = scan(&store);
    assert!(report.findings.is_empty());
    assert_eq!(report.warnings.len(), 3);
}

#[test]
fn common_modkit_dependencies_are_informational_and_explicit_overrides_still_conflict() {
    let (_temp, store, game) = setup();
    let platform = if cfg!(target_os = "macos") {
        "Mac"
    } else {
        "Windows"
    };
    let install = |project: &str, digest, assets: Value| {
        let root = game.join(project);
        write(
            &root.join("mod_manifest.json"),
            json!({"ProjectName":project,"Assets":assets}).to_string(),
        );
        write(&root.join(format!("{project}.uplugin")), "{}");
        let container = root
            .join("Content/Paks")
            .join(platform)
            .join(format!("{project}inZOIModKit-{platform}"));
        write(
            &container.with_extension("utoc"),
            toc(
                "../../../inZOIModKit/Content/Characters/Skeletons/",
                "SK_Base.uasset",
                digest,
            ),
        );
        write(&container.with_extension("ucas"), b"fixture");
    };
    install("A", 1, json!(["Mesh/DressA"]));
    install("B", 2, json!(["Mesh/DressB"]));
    let report = scan(&store);
    assert!(report.findings.is_empty());
    assert_eq!(report.shared_dependencies.len(), 1);
    assert_eq!(
        report.shared_dependencies[0].target,
        "/game/characters/skeletons/sk_base"
    );
    assert_eq!(report.shared_dependencies[0].mods, 2);

    install(
        "Override",
        3,
        json!(["/Game/Characters/Skeletons/SK_Base.SK_Base"]),
    );
    let report = scan(&store);
    assert_eq!(report.shared_dependencies.len(), 1);
    assert_eq!(report.findings.len(), 2);
    assert!(report
        .findings
        .iter()
        .all(|finding| finding.kind == Kind::Asset
            && finding.level == ConflictLevel::Conflict
            && finding
                .mods
                .iter()
                .any(|participant| participant.name == "Override")));
}

#[test]
#[ignore = "Read-only smoke test using INZOIMM_CONFLICT_MODS and optional INZOIMM_CONFLICT_PAKS"]
fn scans_selected_installation() {
    let (_temp, mut store, _) = setup();
    if let Some(path) = std::env::var_os("INZOIMM_CONFLICT_STORE") {
        store = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
    }
    store.settings.mods_dir = std::env::var("INZOIMM_CONFLICT_MODS").unwrap();
    store.settings.paks_dir = std::env::var("INZOIMM_CONFLICT_PAKS").ok();
    let start = std::time::Instant::now();
    let report = scan(&store);
    let strong = report
        .findings
        .iter()
        .filter(|finding| finding.level == ConflictLevel::Conflict)
        .count();
    eprintln!(
        "Scanned {} enabled mods in {:?}: {} findings ({} likely conflicts), {} warnings, {} omitted findings",
        report.mods_scanned, start.elapsed(), report.findings.len(), strong, report.warnings.len() + report.omitted_warnings, report.omitted,
    );
    if let Some(path) = std::env::var_os("INZOIMM_CONFLICT_REPORT") {
        fs::write(path, serde_json::to_vec(&report).unwrap()).unwrap();
    }
    assert!(report.mods_scanned > 0);
}
