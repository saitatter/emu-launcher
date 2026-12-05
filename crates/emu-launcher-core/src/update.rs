// SPDX-License-Identifier: AGPL-3.0-only
//! Self-update from GitHub Releases.
//!
//! A release publishes, for a package prefix such as `tera-emulator`:
//!
//! - `<prefix>-<version>-windows-x64-setup.exe`: the installer,
//! - `<prefix>-<version>-windows-x64-portable.zip`: the portable package, every file
//!   under one top-level folder,
//! - `SHA256SUMS.txt`: `<hex digest>  <file name>` lines for both.
//!
//! The launcher asks [`latest`] for a newer release, downloads the package that matches
//! its [`InstallKind`] with [`download_verified`], then either runs the installer
//! ([`run_installer`]) or unpacks the portable package over its own folder
//! ([`apply_portable`]) and restarts. Running executables cannot be overwritten on
//! Windows but can be renamed, so replaced files are moved aside as `*.old` and removed by
//! [`remove_leftovers`] on the next start. Nothing under the data folders a game names is
//! ever touched.

use std::{
    fs,
    io::{self, Read, Write},
    path::{Component, Path, PathBuf},
    process::Command,
    time::Duration,
};

use serde::Deserialize;
use sha2::{Digest, Sha256};

pub use semver::Version;

/// Where releases come from.
#[derive(Clone, Debug)]
pub struct UpdateSource {
    /// GitHub `owner/repository`.
    pub repository: String,
    /// Package file name prefix, for example `tera-emulator`.
    pub package: String,
    /// Offer pre-releases (alpha, beta). A pre-release build always sees pre-releases.
    pub prereleases: bool,
}

/// How this copy was installed, which decides the package to download.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InstallKind {
    /// Installed by the setup program (an uninstaller sits next to the executable).
    Installer,
    /// Unpacked from the portable zip.
    Portable,
}

/// A release newer than the running version.
#[derive(Clone, Debug)]
pub struct Release {
    pub version: Version,
    pub tag: String,
    pub notes: String,
    pub page: String,
    pub assets: Vec<Asset>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Asset {
    pub name: String,
    #[serde(rename = "browser_download_url")]
    pub url: String,
    pub size: u64,
}

#[derive(Deserialize)]
struct GithubRelease {
    tag_name: String,
    #[serde(default)]
    body: Option<String>,
    html_url: String,
    draft: bool,
    prerelease: bool,
    assets: Vec<Asset>,
}

const USER_AGENT: &str = concat!("emu-launcher/", env!("CARGO_PKG_VERSION"));
const SUMS: &str = "SHA256SUMS.txt";

/// Installer packages leave an Inno Setup uninstaller next to the executable.
pub fn install_kind(install_dir: &Path) -> InstallKind {
    if install_dir.join("unins000.exe").is_file() {
        InstallKind::Installer
    } else {
        InstallKind::Portable
    }
}

/// The newest published release above `current`, if any.
pub fn latest(source: &UpdateSource, current: &Version) -> io::Result<Option<Release>> {
    let url = format!(
        "https://api.github.com/repos/{}/releases?per_page=20",
        source.repository
    );
    let releases: Vec<GithubRelease> = agent()
        .get(&url)
        .header("Accept", "application/vnd.github+json")
        .call()
        .map_err(io::Error::other)?
        .body_mut()
        .read_json()
        .map_err(io::Error::other)?;
    Ok(newest(releases, current, source.prereleases))
}

fn newest(releases: Vec<GithubRelease>, current: &Version, prereleases: bool) -> Option<Release> {
    let prereleases = prereleases || !current.pre.is_empty();
    releases
        .into_iter()
        .filter(|release| !release.draft && (prereleases || !release.prerelease))
        .filter_map(|release| {
            let version = Version::parse(release.tag_name.trim_start_matches('v')).ok()?;
            (version > *current && (prereleases || version.pre.is_empty())).then(|| Release {
                version,
                tag: release.tag_name,
                notes: release.body.unwrap_or_default(),
                page: release.html_url,
                assets: release.assets,
            })
        })
        .max_by(|a, b| a.version.cmp(&b.version))
}

/// File name of the package for an install kind.
pub fn package_name(source: &UpdateSource, version: &Version, kind: InstallKind) -> String {
    let suffix = match kind {
        InstallKind::Installer => "setup.exe",
        InstallKind::Portable => "portable.zip",
    };
    format!("{}-{version}-windows-x64-{suffix}", source.package)
}

/// Downloads the package for `kind` into `directory` and checks it against the release's
/// `SHA256SUMS.txt`. `progress` receives the bytes written and the expected total.
pub fn download_verified(
    source: &UpdateSource,
    release: &Release,
    kind: InstallKind,
    directory: &Path,
    mut progress: impl FnMut(u64, u64),
) -> io::Result<PathBuf> {
    let name = package_name(source, &release.version, kind);
    let find = |name: &str| {
        release
            .assets
            .iter()
            .find(|asset| asset.name == name)
            .ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::NotFound,
                    format!("Release {} has no {name}", release.tag),
                )
            })
    };
    let package = find(&name)?;
    let mut sums = String::new();
    agent()
        .get(&find(SUMS)?.url)
        .call()
        .map_err(io::Error::other)?
        .body_mut()
        .as_reader()
        .read_to_string(&mut sums)?;
    let expected = expected_digest(&sums, &name).ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidData,
            format!("{SUMS} lists no digest for {name}"),
        )
    })?;
    fs::create_dir_all(directory)?;
    let path = directory.join(&name);
    let partial = directory.join(format!("{name}.part"));
    let mut response = agent().get(&package.url).call().map_err(io::Error::other)?;
    let mut reader = response.body_mut().as_reader();
    let mut file = fs::File::create(&partial)?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0; 64 * 1024];
    let mut written = 0;
    loop {
        let read = reader.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
        file.write_all(&buffer[..read])?;
        written += read as u64;
        progress(written, package.size);
    }
    file.sync_all()?;
    drop(file);
    let actual = hex(&hasher.finalize());
    if actual != expected {
        let _ = fs::remove_file(&partial);
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("{name}: SHA-256 {actual} does not match the published {expected}"),
        ));
    }
    fs::rename(&partial, &path)?;
    Ok(path)
}

fn expected_digest(sums: &str, name: &str) -> Option<String> {
    sums.lines().find_map(|line| {
        let (digest, file) = line.trim().split_once(char::is_whitespace)?;
        (file.trim().trim_start_matches('*') == name && digest.len() == 64)
            .then(|| digest.to_ascii_lowercase())
    })
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// Starts the downloaded installer silently; the caller should exit right away so the
/// installer can replace its files. The installer restarts the launcher when it finishes.
pub fn run_installer(installer: &Path) -> io::Result<()> {
    Command::new(installer)
        .args([
            "/SILENT",
            "/SUPPRESSMSGBOXES",
            "/NORESTART",
            "/CLOSEAPPLICATIONS",
        ])
        .spawn()
        .map(drop)
}

/// Unpacks a portable package over `install_dir`. The zip's single top-level folder is
/// stripped. Paths that start with one of `protected` (such as `data`) are never written.
/// Existing files are renamed to `*.old` first, so running executables can be replaced.
/// Returns the number of files written.
pub fn apply_portable(zip: &Path, install_dir: &Path, protected: &[&str]) -> io::Result<usize> {
    let mut archive = zip::ZipArchive::new(fs::File::open(zip)?).map_err(io::Error::other)?;
    let mut written = 0;
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).map_err(io::Error::other)?;
        let Some(relative) = entry.enclosed_name().and_then(|path| strip_root(&path)) else {
            continue;
        };
        if protected.iter().any(|folder| relative.starts_with(folder)) {
            continue;
        }
        let target = install_dir.join(&relative);
        if entry.is_dir() {
            fs::create_dir_all(&target)?;
            continue;
        }
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent)?;
        }
        if target.exists() {
            let old = old_path(&target);
            let _ = fs::remove_file(&old);
            fs::rename(&target, &old)?;
        }
        let mut file = fs::File::create(&target)?;
        io::copy(&mut entry, &mut file)?;
        written += 1;
    }
    Ok(written)
}

fn strip_root(path: &Path) -> Option<PathBuf> {
    let mut components = path.components();
    match components.next()? {
        Component::Normal(_) => {}
        _ => return None,
    }
    let rest: PathBuf = components.collect();
    (!rest.as_os_str().is_empty()).then_some(rest)
}

fn old_path(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(".old");
    PathBuf::from(name)
}

/// Removes `*.old` files a previous update left in `install_dir` and its subfolders,
/// skipping the `protected` folders. Files still in use are left for the next start.
pub fn remove_leftovers(install_dir: &Path, protected: &[&str]) {
    let mut pending = vec![install_dir.to_path_buf()];
    while let Some(directory) = pending.pop() {
        let Ok(entries) = fs::read_dir(&directory) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                let relative = path.strip_prefix(install_dir).unwrap_or(&path);
                if !protected.iter().any(|folder| relative.starts_with(folder)) {
                    pending.push(path);
                }
            } else if path.extension().is_some_and(|ext| ext == "old") {
                let _ = fs::remove_file(path);
            }
        }
    }
}

/// Starts a fresh copy of the running executable with the same arguments.
pub fn restart() -> io::Result<()> {
    Command::new(std::env::current_exe()?)
        .args(std::env::args_os().skip(1))
        .spawn()
        .map(drop)
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .user_agent(USER_AGENT)
        .timeout_global(Some(Duration::from_secs(600)))
        .build()
        .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn release(tag: &str, prerelease: bool) -> GithubRelease {
        GithubRelease {
            tag_name: tag.into(),
            body: None,
            html_url: String::new(),
            draft: false,
            prerelease,
            assets: Vec::new(),
        }
    }

    #[test]
    fn picks_the_newest_release_and_respects_prereleases() {
        let stable = Version::parse("0.1.0").unwrap();
        let releases = || {
            vec![
                release("v0.1.0", false),
                release("v0.2.0-alpha.1", true),
                release("v0.1.1", false),
                release("not-a-version", false),
            ]
        };
        assert_eq!(
            newest(releases(), &stable, false).unwrap().version,
            Version::parse("0.1.1").unwrap()
        );
        assert_eq!(
            newest(releases(), &stable, true).unwrap().version,
            Version::parse("0.2.0-alpha.1").unwrap()
        );
        // An alpha build follows the alpha channel.
        let alpha = Version::parse("0.2.0-alpha.0").unwrap();
        assert_eq!(
            newest(releases(), &alpha, false).unwrap().tag,
            "v0.2.0-alpha.1"
        );
        let newest_known = Version::parse("0.2.0-alpha.1").unwrap();
        assert!(newest(releases(), &newest_known, true).is_none());
    }

    #[test]
    fn reads_digests_and_names_packages() {
        let source = UpdateSource {
            repository: "owner/repo".into(),
            package: "game".into(),
            prereleases: false,
        };
        let version = Version::parse("1.2.3-alpha.1").unwrap();
        let name = package_name(&source, &version, InstallKind::Portable);
        assert_eq!(name, "game-1.2.3-alpha.1-windows-x64-portable.zip");
        let digest = "AB".repeat(32);
        let sums = format!("{}  other.exe\n{digest} *{name}\n", "0".repeat(64));
        assert_eq!(expected_digest(&sums, &name), Some("ab".repeat(32)));
        assert_eq!(expected_digest(&sums, "missing.zip"), None);
        assert_eq!(hex(&[0x00, 0xff, 0x1a]), "00ff1a");
    }

    #[test]
    fn portable_update_replaces_files_keeps_data_and_cleans_up() {
        let temp = tempfile::tempdir().unwrap();
        let install = temp.path().join("install");
        fs::create_dir_all(install.join("data")).unwrap();
        fs::write(install.join("app.exe"), b"old").unwrap();
        fs::write(install.join("data/save.db"), b"mine").unwrap();
        let zip_path = temp.path().join("package.zip");
        {
            let mut writer = zip::ZipWriter::new(fs::File::create(&zip_path).unwrap());
            let options = zip::write::SimpleFileOptions::default();
            for (name, body) in [
                ("Game/app.exe", &b"new"[..]),
                ("Game/config/rules.json", b"{}"),
                ("Game/data/save.db", b"theirs"),
                ("../escape.txt", b"no"),
            ] {
                writer.start_file(name, options).unwrap();
                writer.write_all(body).unwrap();
            }
            writer.finish().unwrap();
        }
        assert_eq!(apply_portable(&zip_path, &install, &["data"]).unwrap(), 2);
        assert_eq!(fs::read(install.join("app.exe")).unwrap(), b"new");
        assert_eq!(fs::read(install.join("app.exe.old")).unwrap(), b"old");
        assert_eq!(fs::read(install.join("config/rules.json")).unwrap(), b"{}");
        assert_eq!(fs::read(install.join("data/save.db")).unwrap(), b"mine");
        assert!(!temp.path().join("escape.txt").exists());
        assert_eq!(install_kind(&install), InstallKind::Portable);
        remove_leftovers(&install, &["data"]);
        assert!(!install.join("app.exe.old").exists());
    }
}
