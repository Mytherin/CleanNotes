//! Software updates from the GitHub releases: "Check for Updates…" asks
//! GitHub for the latest release, and "Install and Relaunch" downloads this
//! platform's build of it, puts it in place of the running app and starts
//! it once this one has quit (and saved).
//!
//! Only the app itself is replaced: on Windows the .exe, on macOS the .app
//! bundle. The data folder (notes, settings, caches), the accounts and
//! their sign-ins in the system's credential store are elsewhere and are
//! never touched.

use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use anyhow::{bail, Context, Result};
use sha2::{Digest, Sha256};

/// Where the releases are.
const REPO: &str = "Mytherin/CleanNotes";

/// This build's release tag (`v0.3`), stamped by `build.rs`; empty for a
/// build that isn't from a tagged release and has no tags to go by.
pub const CURRENT: &str = env!("CLEANNOTES_VERSION");

/// The version to show for this build.
pub fn current_label() -> &'static str {
    if CURRENT.is_empty() {
        "(development build)"
    } else {
        CURRENT
    }
}

/// The newest release.
#[derive(Clone, Debug)]
pub struct Release {
    /// Its tag, e.g. `v0.3`.
    pub tag: String,
    /// Its page on GitHub (the release notes).
    pub page: String,
    /// This platform's download, if the release has one.
    pub asset: Option<Asset>,
}

impl Release {
    /// Newer than this build.
    pub fn is_newer(&self) -> bool {
        is_newer(&self.tag, CURRENT)
    }
}

#[derive(Clone, Debug)]
pub struct Asset {
    pub name: String,
    pub url: String,
    pub size: u64,
    /// The SHA-256 GitHub lists for it (hex), when it does.
    pub sha256: Option<String>,
}

/// The release file for this platform ends with this (see the release job
/// in `.github/workflows/build.yml`).
fn asset_suffix() -> Option<&'static str> {
    if cfg!(target_os = "windows") {
        Some("-Windows.exe")
    } else if cfg!(target_os = "macos") {
        Some("-macOS.dmg")
    } else {
        None
    }
}

fn client() -> Result<reqwest::blocking::Client> {
    Ok(reqwest::blocking::Client::builder()
        .user_agent(format!("CleanNotes/{}", current_label()))
        .connect_timeout(std::time::Duration::from_secs(15))
        .build()?)
}

/// Asks GitHub for the latest release (drafts and pre-releases aren't).
pub fn check() -> Result<Release> {
    let resp = client()?
        .get(format!("https://api.github.com/repos/{REPO}/releases/latest"))
        .header("Accept", "application/vnd.github+json")
        .timeout(std::time::Duration::from_secs(30))
        .send()
        .context("Couldn't reach GitHub")?;
    match resp.status() {
        s if s.is_success() => {}
        reqwest::StatusCode::NOT_FOUND => bail!("No release of CleanNotes was found on GitHub."),
        s => bail!("GitHub answered {s}"),
    }
    parse_release(&resp.json()?, asset_suffix())
}

fn parse_release(json: &serde_json::Value, suffix: Option<&str>) -> Result<Release> {
    let tag = json["tag_name"].as_str().context("The release has no tag")?.to_owned();
    let page = json["html_url"].as_str().map_or_else(|| format!("https://github.com/{REPO}/releases/latest"), str::to_owned);
    let asset = suffix.and_then(|suffix| {
        json["assets"].as_array()?.iter().find_map(|a| {
            let name = a["name"].as_str()?;
            if !name.ends_with(suffix) {
                return None;
            }
            Some(Asset {
                name: name.to_owned(),
                url: a["browser_download_url"].as_str()?.to_owned(),
                size: a["size"].as_u64().unwrap_or(0),
                sha256: a["digest"].as_str().and_then(|d| d.strip_prefix("sha256:")).map(str::to_ascii_lowercase),
            })
        })
    });
    Ok(Release { tag, page, asset })
}

/// `v0.3` → `[0, 3]`.
fn version_parts(v: &str) -> Option<Vec<u64>> {
    let v = v.trim().trim_start_matches(['v', 'V']);
    let parts: Option<Vec<u64>> = v.split('.').map(|p| p.parse().ok()).collect();
    parts.filter(|p| !p.is_empty())
}

/// Whether the release tagged `tag` is newer than `current` (a build with
/// no version takes any release).
fn is_newer(tag: &str, current: &str) -> bool {
    match (version_parts(tag), version_parts(current)) {
        (Some(mut a), Some(mut b)) => {
            let n = a.len().max(b.len());
            a.resize(n, 0);
            b.resize(n, 0);
            a > b
        }
        (Some(_), None) => current.trim().is_empty(),
        _ => false,
    }
}

/// Downloads `asset` to `to`, checking its size and SHA-256; `progress`
/// gets the fraction done.
fn download(asset: &Asset, to: &Path, progress: &dyn Fn(f32)) -> Result<()> {
    let mut resp = client()?.get(&asset.url).send().context("Couldn't download the update")?.error_for_status()?;
    let total = resp.content_length().unwrap_or(asset.size).max(1);
    let mut file = fs::File::create(to).with_context(|| format!("Couldn't write {}", to.display()))?;
    let mut hash = Sha256::new();
    let mut done = 0u64;
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        let n = resp.read(&mut buf).context("The download was interrupted")?;
        if n == 0 {
            break;
        }
        file.write_all(&buf[..n])?;
        hash.update(&buf[..n]);
        done += n as u64;
        progress(done as f32 / total as f32);
    }
    file.sync_all()?;
    if asset.size > 0 && done != asset.size {
        bail!("The download is incomplete ({done} of {} bytes)", asset.size);
    }
    if let Some(want) = &asset.sha256 {
        let got: String = hash.finalize().iter().map(|b| format!("{b:02x}")).collect();
        if &got != want {
            bail!("The download is damaged (its checksum doesn't match)");
        }
    }
    Ok(())
}

/// What to start after quitting: set once an update is installed.
static RELAUNCH: Mutex<Option<PathBuf>> = Mutex::new(None);

/// Downloads and installs `asset` in place of the running app, and has
/// [`relaunch`] start it. `progress` gets the download's fraction done.
pub fn install(asset: &Asset, progress: &dyn Fn(f32)) -> Result<()> {
    let app = install_here(asset, progress)?;
    *RELAUNCH.lock().unwrap() = Some(app);
    Ok(())
}

/// After the app has quit (and its window, and the notes database, are
/// closed): starts the installed update, if there is one.
pub fn relaunch() {
    let Some(app) = RELAUNCH.lock().unwrap().take() else { return };
    let started = if cfg!(target_os = "macos") {
        // `-n`: a new instance, though this one hasn't quite ended yet.
        std::process::Command::new("open").arg("-n").arg(&app).spawn()
    } else {
        std::process::Command::new(&app).spawn()
    };
    if let Err(e) = started {
        eprintln!("couldn't start the update ({}): {e}", app.display());
    }
}

/// Removes what an earlier update left behind (Windows can't delete a
/// running .exe, so the replaced one goes on the next start).
pub fn clean_up() {
    if cfg!(target_os = "windows") {
        if let Ok(exe) = std::env::current_exe() {
            let _ = fs::remove_file(with_suffix(&exe, ".old"));
        }
    }
}

fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut s = path.as_os_str().to_owned();
    s.push(suffix);
    PathBuf::from(s)
}

#[cfg(target_os = "windows")]
fn install_here(asset: &Asset, progress: &dyn Fn(f32)) -> Result<PathBuf> {
    let exe = std::env::current_exe()?;
    // Next to the .exe, so it's moved into place (not copied) and a
    // download that fails leaves the app as it was.
    let new = with_suffix(&exe, ".new");
    let downloaded = download(asset, &new, progress);
    if let Err(e) = downloaded {
        let _ = fs::remove_file(&new);
        return Err(e.context(format!("Couldn't save the update next to {}", exe.display())));
    }
    swap_exe(&exe, &new)?;
    Ok(exe)
}

/// Puts `new` in place of the running `exe`. Windows lets a running .exe be
/// renamed (not deleted): it becomes `.old`, removed on the next start.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
fn swap_exe(exe: &Path, new: &Path) -> Result<()> {
    let old = with_suffix(exe, ".old");
    let _ = fs::remove_file(&old);
    fs::rename(exe, &old).with_context(|| format!("Couldn't replace {}", exe.display()))?;
    if let Err(e) = fs::rename(new, exe) {
        let _ = fs::rename(&old, exe);
        let _ = fs::remove_file(new);
        return Err(anyhow::Error::from(e).context(format!("Couldn't replace {}", exe.display())));
    }
    Ok(())
}

#[cfg(target_os = "macos")]
fn install_here(asset: &Asset, progress: &dyn Fn(f32)) -> Result<PathBuf> {
    let bundle = running_bundle()?;
    install_dmg(asset, &bundle, progress)?;
    Ok(bundle)
}

/// Downloads the disk image `asset` and puts its app in place of `bundle`.
#[cfg(target_os = "macos")]
fn install_dmg(asset: &Asset, bundle: &Path, progress: &dyn Fn(f32)) -> Result<()> {
    let tmp = std::env::temp_dir().join(format!("CleanNotes-update-{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&tmp)?;
    let result = (|| {
        let dmg = tmp.join(&asset.name);
        download(asset, &dmg, progress)?;
        let mount = tmp.join("mnt");
        fs::create_dir_all(&mount)?;
        run("hdiutil", &["attach".as_ref(), "-nobrowse".as_ref(), "-noautoopen".as_ref(), "-readonly".as_ref(), "-mountpoint".as_ref(), mount.as_os_str(), dmg.as_os_str()])
            .context("Couldn't open the downloaded disk image")?;
        let replaced = find_app(&mount).and_then(|app| replace_bundle(&app, bundle));
        let _ = run("hdiutil", &["detach".as_ref(), "-force".as_ref(), mount.as_os_str()]);
        replaced
    })();
    let _ = fs::remove_dir_all(&tmp);
    result
}

#[cfg(not(any(target_os = "windows", target_os = "macos")))]
fn install_here(_asset: &Asset, _progress: &dyn Fn(f32)) -> Result<PathBuf> {
    bail!("Updates can't be installed on this system: download the new version from its release page.")
}

/// The .app bundle this runs from.
#[cfg(target_os = "macos")]
fn running_bundle() -> Result<PathBuf> {
    let exe = std::env::current_exe()?.canonicalize()?;
    // …/CleanNotes.app/Contents/MacOS/CleanNotes
    let bundle = exe.ancestors().nth(3).filter(|b| b.extension().is_some_and(|e| e == "app")).map(Path::to_path_buf);
    let Some(bundle) = bundle else {
        bail!("CleanNotes isn't running from CleanNotes.app, so it can't update itself: download the new version from its release page.");
    };
    let path = bundle.to_string_lossy();
    if path.contains("/AppTranslocation/") || path.starts_with("/Volumes/") {
        bail!("Move CleanNotes to the Applications folder, open it from there, and check for updates again.");
    }
    Ok(bundle)
}

/// The app in a mounted disk image.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn find_app(dir: &Path) -> Result<PathBuf> {
    let preferred = dir.join("CleanNotes.app");
    if preferred.is_dir() {
        return Ok(preferred);
    }
    fs::read_dir(dir)?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .find(|p| p.extension().is_some_and(|e| e == "app") && p.is_dir())
        .context("The disk image has no app in it")
}

/// Puts a copy of `new_app` in place of `bundle`. The copy is made next to
/// the bundle first, so a failure (say, a full disk) leaves the app as it
/// was, and the swap itself is two renames.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn replace_bundle(new_app: &Path, bundle: &Path) -> Result<()> {
    let parent = bundle.parent().context("The app has no folder")?;
    let staging = parent.join(".CleanNotes-update.app");
    let old = parent.join(".CleanNotes-old.app");
    let _ = fs::remove_dir_all(&staging);
    let _ = fs::remove_dir_all(&old);
    // `ditto` keeps the bundle as it is: symbolic links, attributes, the
    // code signature.
    if let Err(e) = run("ditto", &[new_app.as_os_str(), staging.as_os_str()]) {
        let _ = fs::remove_dir_all(&staging);
        return Err(e.context(format!("Couldn't write to {} (move CleanNotes to the Applications folder and try again)", parent.display())));
    }
    if !staging.join("Contents/Info.plist").is_file() {
        let _ = fs::remove_dir_all(&staging);
        bail!("The downloaded app is incomplete");
    }
    fs::rename(bundle, &old).with_context(|| format!("Couldn't replace {}", bundle.display()))?;
    if let Err(e) = fs::rename(&staging, bundle) {
        let _ = fs::rename(&old, bundle);
        let _ = fs::remove_dir_all(&staging);
        return Err(anyhow::Error::from(e).context(format!("Couldn't replace {}", bundle.display())));
    }
    // The running copy's files stay readable until it quits.
    let _ = fs::remove_dir_all(&old);
    Ok(())
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn run(program: &str, args: &[&std::ffi::OsStr]) -> Result<()> {
    let out = std::process::Command::new(program).args(args).output().with_context(|| format!("Couldn't run {program}"))?;
    if !out.status.success() {
        bail!("{program} failed: {}", String::from_utf8_lossy(&out.stderr).trim());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_compare_by_number() {
        assert!(is_newer("v0.3", "v0.2"));
        assert!(is_newer("v0.10", "v0.9"));
        assert!(is_newer("v1.0", "v0.9.9"));
        assert!(is_newer("v0.2.1", "v0.2"));
        assert!(!is_newer("v0.2", "v0.2.0"));
        assert!(!is_newer("v0.2", "v0.3"));
        assert!(!is_newer("v0.3", "v0.3"));
        // A build without a version takes any release; an odd tag none.
        assert!(is_newer("v0.3", ""));
        assert!(!is_newer("nightly", "v0.3"));
    }

    #[test]
    fn the_release_has_this_platforms_file() {
        let json = serde_json::json!({
            "tag_name": "v0.4",
            "html_url": "https://github.com/Mytherin/CleanNotes/releases/tag/v0.4",
            "assets": [
                {"name": "CleanNotes-v0.4-iPhone-unsigned.ipa", "browser_download_url": "https://x/ipa", "size": 3},
                {"name": "CleanNotes-v0.4-macOS.dmg", "browser_download_url": "https://x/dmg", "size": 5, "digest": "sha256:ABCD"},
                {"name": "CleanNotes-v0.4-Windows.exe", "browser_download_url": "https://x/exe", "size": 7},
            ],
        });
        let mac = parse_release(&json, Some("-macOS.dmg")).unwrap();
        assert_eq!(mac.tag, "v0.4");
        let a = mac.asset.unwrap();
        assert_eq!((a.url.as_str(), a.size, a.sha256.as_deref()), ("https://x/dmg", 5, Some("abcd")));
        let win = parse_release(&json, Some("-Windows.exe")).unwrap().asset.unwrap();
        assert_eq!((win.url.as_str(), win.sha256), ("https://x/exe", None));
        assert!(parse_release(&json, None).unwrap().asset.is_none());
    }

    #[test]
    fn the_exe_is_swapped_and_the_old_one_kept_until_the_next_start() {
        let dir = tempfile::tempdir().unwrap();
        let exe = dir.path().join("CleanNotes.exe");
        let new = with_suffix(&exe, ".new");
        fs::write(&exe, "old").unwrap();
        fs::write(&new, "new").unwrap();
        swap_exe(&exe, &new).unwrap();
        assert_eq!(fs::read_to_string(&exe).unwrap(), "new");
        assert_eq!(fs::read_to_string(with_suffix(&exe, ".old")).unwrap(), "old");
        assert!(!new.exists());
    }

    #[test]
    fn a_failed_swap_leaves_the_exe() {
        let dir = tempfile::tempdir().unwrap();
        let exe = dir.path().join("CleanNotes.exe");
        fs::write(&exe, "old").unwrap();
        assert!(swap_exe(&exe, &dir.path().join("missing")).is_err());
        assert_eq!(fs::read_to_string(&exe).unwrap(), "old");
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn the_bundle_is_replaced_and_nothing_else() {
        let dir = tempfile::tempdir().unwrap();
        let apps = dir.path().join("Applications");
        let bundle = apps.join("My CleanNotes.app");
        fs::create_dir_all(bundle.join("Contents/MacOS")).unwrap();
        fs::write(bundle.join("Contents/Info.plist"), "old").unwrap();
        fs::write(bundle.join("Contents/MacOS/stale"), "old only").unwrap();
        fs::write(apps.join("Other.txt"), "kept").unwrap();
        let mount = dir.path().join("mnt");
        let new = mount.join("CleanNotes.app");
        fs::create_dir_all(new.join("Contents/MacOS")).unwrap();
        fs::write(new.join("Contents/Info.plist"), "new").unwrap();
        fs::write(new.join("Contents/MacOS/CleanNotes"), "binary").unwrap();

        replace_bundle(&find_app(&mount).unwrap(), &bundle).unwrap();
        assert_eq!(fs::read_to_string(bundle.join("Contents/Info.plist")).unwrap(), "new");
        assert!(bundle.join("Contents/MacOS/CleanNotes").exists());
        assert!(!bundle.join("Contents/MacOS/stale").exists());
        let mut left: Vec<_> = fs::read_dir(&apps).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
        left.sort();
        assert_eq!(left, ["My CleanNotes.app", "Other.txt"]);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn an_incomplete_app_leaves_the_bundle() {
        let dir = tempfile::tempdir().unwrap();
        let bundle = dir.path().join("CleanNotes.app");
        fs::create_dir_all(bundle.join("Contents")).unwrap();
        fs::write(bundle.join("Contents/Info.plist"), "old").unwrap();
        let new = dir.path().join("mnt/CleanNotes.app");
        fs::create_dir_all(&new).unwrap();
        assert!(replace_bundle(&new, &bundle).is_err());
        assert_eq!(fs::read_to_string(bundle.join("Contents/Info.plist")).unwrap(), "old");
        assert!(!dir.path().join(".CleanNotes-update.app").exists());
    }

    /// Installs the latest release's disk image over a stand-in app, as
    /// Install and Relaunch does (`cargo test update -- --ignored`).
    #[cfg(target_os = "macos")]
    #[test]
    #[ignore]
    fn installs_the_latest_release() {
        let asset = check().unwrap().asset.expect("the release has a macOS build");
        let dir = tempfile::tempdir().unwrap();
        let bundle = dir.path().join("CleanNotes.app");
        fs::create_dir_all(bundle.join("Contents/MacOS")).unwrap();
        fs::write(bundle.join("Contents/Info.plist"), "old").unwrap();
        let last = std::cell::Cell::new(0.0);
        install_dmg(&asset, &bundle, &|f| last.set(f)).unwrap();
        assert_eq!(last.get(), 1.0);
        assert!(fs::read_to_string(bundle.join("Contents/Info.plist")).unwrap().contains("com.cleannotes.CleanNotes.mac"));
        assert!(bundle.join("Contents/MacOS/CleanNotes").is_file());
        run("codesign", &["--verify".as_ref(), "--deep".as_ref(), bundle.as_os_str()]).unwrap();
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1, "only the app is left");
    }

    /// Asks GitHub (`cargo test update -- --ignored`).
    #[test]
    #[ignore]
    fn checks_github() {
        let r = check().unwrap();
        println!("{} {} {:?}", r.tag, r.page, r.asset);
        assert!(version_parts(&r.tag).is_some());
    }
}
