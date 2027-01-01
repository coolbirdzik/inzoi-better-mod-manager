# inZOI Better Mod Manager

English · [Tiếng Việt](README.vi.md)

A desktop mod library for **inZOI**, built with Svelte 5, Tauri 2 and Rust. Browse installed mods and source folders in one place, download from Nexus Mods or CurseForge, and keep previous versions when updating.

[Download the latest release](https://github.com/coolbirdzik/inzoi-better-mod-manager/releases/latest) · [Build status](https://github.com/coolbirdzik/inzoi-better-mod-manager/actions/workflows/release.yml) · [Report an issue](https://github.com/coolbirdzik/inzoi-better-mod-manager/issues) · [Support via PayPal](https://paypal.me/coolbirdv)

![All mods in the blue theme with the conflict summary and flagged mod cards](docs/images/library-grid.jpg)

I started this project after losing my mod collection while using Vortex. That experience motivated me to build a manager with more visible control over local files; it is not a technical finding about what caused that loss.

## What it does

- **One library:** installed game mods, managed mods, attached source folders and downloaded archives appear together. Filter by source, status or tags; search names, authors, projects and paths.
- **Grid and list views:** thumbnails, source badges, sorting, keyboard navigation, Back/Forward history, context menus and a resizable details panel.
- **Conflicts in All mods:** enabled mods are checked locally. The library marks affected cards and lists the projects, data patches and Unreal assets involved.
- **Enable and disable mods:** imported mods start disabled. Existing game mods get a library backup before the app manages them. Only one version of a ProjectName can be enabled at once.
- **Recoverable removal:** mod files go to the system Recycle Bin (Windows) or Trash (macOS). Removing a source folder only detaches it from the library.
- **Downloads:** receive inZOI Nexus `nxm://` links or paste a CurseForge file/project URL. Queue downloads, cancel, retry and open saved files. ZIP, 7z and RAR downloads are installed automatically: mods with `mod_manifest.json` are imported beside the archive, and loose legacy PAK files are copied into `~mods`.
- **Mod updates:** check Nexus/CurseForge metadata, review source files when a matching variant cannot be verified, apply compatible ZIP/7z/RAR updates and restore the previous version.
- **Metadata and tags:** read local manifests and source metadata, edit tags, open source links and inspect rich descriptions.
- **App updates:** signed packages are downloaded, installed and restarted automatically. Updates wait while settings, mod operations or downloads are active.
- **Ten interface languages:** English is the default. Settings also offers Vietnamese, Simplified Chinese, Korean, Japanese, French, German, Spanish, Brazilian Portuguese and Russian.

## Download and install

Get packages from [GitHub Releases](https://github.com/coolbirdzik/inzoi-better-mod-manager/releases/latest).

| Platform | Package filename suffix | Installation |
| --- | --- | --- |
| Windows x64 | `windows-x64-setup.exe` | Run the NSIS installer. Requires Microsoft WebView2 Runtime. |
| Windows x64 portable | `windows-x64-portable.zip` | Extract to a writable folder, keep `portable.json` beside the executable, then launch it. |
| macOS Apple Silicon | `macos-arm64.dmg` | Open the DMG and copy the app to Applications. |
| macOS Intel | `macos-x64.dmg` | Open the DMG and copy the app to Applications. |

Updater packages have Tauri signatures. Windows publisher signing and Apple notarization are not configured, so Windows SmartScreen or macOS Gatekeeper may show a warning. On macOS, use **System Settings → Privacy & Security → Open Anyway** if the app is blocked. The game itself is required to use mods; a macOS manager build does not imply that the game runs natively on macOS.

This is an actively developed project. Back up your mod folders before trying a new manager. UE4SS and `LogicMods` packages are not installed automatically. Multi-part or password-protected RAR/7z archives stay visible as archives and require manual extraction.

## First run

1. Open **Settings** and confirm **Game mod folder** and **Managed mods folder**. The Windows game folder defaults to `Documents\inZOI\Mods`; keep the managed folder separate.
2. Use **Add mod** or **Import archive** (ZIP, 7z or RAR), or open **Source folders → Add source folders** to attach an existing collection. Each source has its own **Scan subfolders** preference.
3. Select a mod to see its description, source, metadata and tags. Use its switch or the details panel to enable/disable it.
4. In **Settings**, add Nexus and/or CurseForge API keys when you want downloads or update checks. Both are optional for browsing local files.
5. Optionally register the app for Nexus `nxm` links. This changes which application receives those links on Windows.

### Check mod conflicts

Open **All mods** to run the read-only scan in the background. The **Mod conflicts** row shows the scan summary. Expand it to see affected mods, files and targets, or choose **Mod conflicts** in the **Status** filter to show only flagged cards. Use the refresh icon in the conflict row to scan again.

An affected card shows the warning and the name of a related mod. Select **Fix** to choose a copy when the project is duplicated, or choose a mod to disable for other overlaps. The library scans again after the change.

Copies with the same `ProjectName` share one card. Open **Copies** to compare thumbnails, version numbers, authors, sources, paths, activation status, and the date and time each copy was added. The file's release time also appears when the library has it from the provider. **View mod** opens that copy’s details. **Use this copy** enables the selected copy and disables the other active copies of the project, keeping them in the library.

The detector checks for duplicate `ProjectName` values, overlapping ModKit `JsonPatch` operations and shared Unreal asset paths in PAK/IoStore containers. The report shows coverage warnings for unreadable indexes and skips legacy PAKs when the Mod Enabler is missing. The results are based on files on disk. Actual load order and Lua behavior require in-game verification.

Stock skeleton, standard material and localization packages bundled by multiple ModKit cooks appear under **Shared ModKit dependencies**. The mod cards continue to flag explicit overrides and overlapping data patches.

### Nexus Mods and CurseForge

**Nexus Mods:** open the API-key page from Settings, paste a key, then use **Download with Manager** on an inZOI Nexus file. The app shows the selected file and destination before adding it to the queue. Free accounts need a current authorized NXM link; Premium accounts can request direct downloads through the API. You can also paste an NXM link in **Downloads**.

**CurseForge:** configure a separate key with access to inZOI, then paste an inZOI project or file URL into **Downloads**. If the author or API does not allow downloading, open the source page from the error instead.

Keys are stored in Windows Credential Manager or macOS Keychain, not the library JSON or mod metadata. They stay with the OS account and do not travel with a portable folder. The app does not include a shared secret API key.

Downloads default to `Downloads` inside the managed folder. Change the destination in Settings or Downloads. Each provider/project/file gets its own folder, preserving archives and versions. Changing the destination affects subsequent downloads and does not move earlier files. The queue belongs to the current app session; saved files remain discoverable after restarting.

### Updates and recovery

**Check mod updates** is user initiated. It checks only mods with recognized Nexus/CurseForge provenance and records outcomes under **View log**. Unknown variants are sent for manual review rather than choosing a file by its ID alone. Compatible updates retain the old version, tags and enabled/disabled state. Source API access and the author's file layout affect what can be updated automatically.

**Windows app updates:** the setup installs for the current user by default. App updates show installation progress and restart the app when finished. When setup cannot write to the installation folder, it requests administrator permission through Windows UAC and continues in the same location. The app itself does not need to run as administrator. If an older build gets stuck updating, install the fixed setup manually once.

The installed app stores its catalog under its app-data directory. Windows portable builds use the adjacent `data` folder. Removing a mod sends its files and any active deployment managed by the app to the system trash. Disabling a mod still moves its deployment to `.inzoimm-disabled` beside the game’s Mods folder. Scanning alone reads source files; enabling, disabling, editing or removing a selected mod changes files.

### Legacy PAK mods and the inZOI Mod Enabler

Older inZOI mods are loose `.pak` files (with `.utoc`, `.ucas` and sometimes `.sig`) that the game loads from `BlueClient/Content/Paks/~mods`, but only when the community **inZOI Mod Enabler** (`dsound.dll` and helpers in `BlueClient/Binaries/Win64`) is installed.

- Set **Settings → Legacy PAK folder (~mods)**; **Detect** finds Steam and Epic installations.
- Legacy mods have their own **Legacy PAK mods** group in the sidebar, separate from **All mods**. It shows whether the Mod Enabler was found and links to its [Nexus page](https://www.nexusmods.com/inzoi/mods/1) ("InZOI Mod Enabler (Engine Next)").
- Installing an archive, or choosing a folder of loose PAK files with **Add mod**, copies each PAK set into `~mods/<archive name>/`. Files arrive with a `_disabled` suffix, so variants in one package never load together; enable the one you want in the library. Existing PAK names are never overwritten.
- To load a downloaded mod through `~mods` instead of the library, use **Install to Legacy PAK mods** on its archive (details panel or right-click). Its `.pak/.utoc/.ucas` files are copied to `~mods` even when the package has `mod_manifest.json`.
- An archive that contains the Mod Enabler is installed into the game folder only after you confirm. Files it replaces are kept in `Content/.inzoimm-trash`. **Install Mod Enabler…** in Settings or the library notice does the same from an archive you choose.
- Close inZOI before installing or toggling PAK mods; the game locks files it has loaded.

## Screenshots

The grid and list screenshots show the current interface on Windows with a sample library. The source checkout can be ahead of a published release.

![All mods list filtered to affected mods, with the conflict report expanded](docs/images/library-list.jpg)

## Development

Install Node.js 22.12+ (CI uses Node.js 24), the pinned **pnpm 12.18.0**, Rust stable and the [Tauri platform prerequisites](https://v2.tauri.app/start/prerequisites/). Windows needs Visual Studio C++ Build Tools and WebView2; macOS needs Xcode Command Line Tools.

```sh
pnpm install --frozen-lockfile
pnpm run desktop
```

The Vite dev server uses `http://127.0.0.1:1430`. `pnpm run desktop` starts it or reuses the server belonging to the same checkout. An unrelated process on that port is reported instead of being stopped. Use `pnpm-lock.yaml`; do not create an npm lockfile.

```sh
pnpm run test:release
pnpm run test:dev
pnpm run test:i18n
pnpm run build
pnpm exec playwright install chromium
pnpm run test:ui
cargo test --locked --manifest-path src-tauri/Cargo.toml
cargo test --locked --manifest-path tools/verify-release/Cargo.toml
```

Playwright checks use a mocked desktop bridge. They cover UI behavior without changing your installed game mods. Rust tests use temporary mod fixtures. Tests needing real credentials, a chosen installation or an interactive file manager are opt-in. Automated checks do not replace a real Windows/macOS runtime check or an authenticated service download.

## Build and release

GitHub Actions follows the same release pattern as DebridDock (`realdebrid`): **test → bundle → verify → publish**.

- **`main`, PR or manual run:** tests on Windows/macOS, then downloadable Windows x64 installer/portable and macOS Apple Silicon/Intel artifacts.
- **Push `vX.Y.Z`:** the same checks, signed updater packages, a four-platform `latest.json`, SHA-256 checksums, signature verification and automatic publication after all jobs succeed.

After committing your changes on `main`:

```sh
pnpm run release patch --dry-run
pnpm run release patch
```

The helper runs checks, synchronizes package/Tauri/Cargo versions, commits, creates an annotated tag and atomically pushes `main` plus the tag. `minor`, `major` and exact stable versions are supported. Set `TAURI_SIGNING_PRIVATE_KEY` and, if needed, `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` in GitHub Actions secrets before a signed release.

For local packages, run `pnpm run build:release` on Windows or macOS. See [Building and releasing](docs/RELEASING.md) for the full workflow, required secrets, artifact names, VS Code tasks and retry behavior. The workflow must run on GitHub to confirm the current macOS builds.

## Author and support

Created by **[coolbirdzik](https://github.com/coolbirdzik)**.

If the app helps you manage your collection, you can [support development through PayPal](https://paypal.me/coolbirdv). Bug reports should include the app version, OS, reproduction steps and relevant redacted logs; never include API keys or signed download links.

This is an independent community project and is not affiliated with KRAFTON, inZOI, Nexus Mods, CurseForge or Vortex.


## Discover existing mods on this computer

Click **Scan computer** above the library or Source folders. Automatic scanning checks the configured game folder, library, Downloads, attached sources, and Vortex inZOI staging locations. Custom Vortex staging paths are read from a disposable copy of `state.v2` or from `vortex.deployment.*.json`; the original database is never opened or modified. **Scan a folder** covers custom locations, including another drive.

Review folder paths, origins, mod counts and sample names, then add selected sources. Adding sources remembers paths without moving files. Existing recursive sources are marked; selecting an existing nonrecursive source enables scanning its subfolders. Read errors, unavailable staging locations and scan limits remain visible. Quick scan skips nested links and recovery folders and has a 150,000-entry/32-level limit per root. Scan all drives removes both limits and queries Windows for every mounted local/USB drive letter. It reports visited entries, current path and mod count, and supports cancellation with partial results. Junctions, recovery folders, node_modules, .git, Recycle Bin and System Volume Information are skipped; read errors are reported. Network shares can be chosen explicitly with Scan a folder.

Discovery currently requires `mod_manifest.json`, including undeployed copies in Vortex staging. It does not import Vortex profiles or enable states or UE4SS mods. ZIP/7z/RAR archives in verified Vortex inZOI download roots or with a Nexus sidecar identifying inZOI appear separately. Archives are installed only after an explicit click. Avoid managing the same mod simultaneously in both applications. A read-only Windows smoke scan found 43 real game mods and reported the stale Vortex staging path recorded in deployment metadata. Automated tests cover temporary custom Vortex staging databases and preservation of original bytes; a populated real Vortex inZOI staging library has not been verified.


If the GitHub release download gateway cannot return `latest.json` (for example HTTP 504), the updater resolves the published stable release through the public GitHub API and reads the same manifest asset using `application/octet-stream`. Matching package assets can use their API download URLs as well. Both installed and portable builds keep the official Tauri signature verification. App-update failures have a separate notice with retry and do not overwrite mod-operation errors. A read-only Rust smoke test verified the live API manifest for 0.1.6; this does not establish a completed installed-app update cycle.


The Vortex locations are verified against its official [staging path resolver](https://github.com/Nexus-Mods/Vortex/blob/master/src/renderer/src/extensions/mod_management/util/getInstallPath.ts) and [download path resolver](https://github.com/Nexus-Mods/Vortex/blob/master/src/renderer/src/extensions/download_management/util/getDownloadPath.ts): `{USERDATA}/inzoi/mods` and `{USERDATA}/downloads/inzoi`, with custom paths in `settings.mods.installPath.inzoi` and `settings.downloads.path`. Full-drive scans also find moved staging markers and other users' readable Vortex data. Discovered sources are grouped by verified staging root or exact mod folder, so adding results never attaches the entire disk as a recurring library source. A read-only Windows smoke run enumerated 13 local/USB drives and exercised cancellation after 10 seconds; it did not complete an exhaustive whole-machine scan.
