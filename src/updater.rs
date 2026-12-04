use std::fs::File;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc::Sender;
use std::time::Duration;

use serde::Deserialize;
use sha2::{Digest, Sha256};

use crate::platform::{configure_background_command, is_elevated};

pub const GITHUB_REPO: &str = "pandumalik/kraken-vpn";
pub const LATEST_RELEASE_API: &str =
    "https://api.github.com/repos/pandumalik/kraken-vpn/releases/latest";
pub const RELEASES_PAGE_URL: &str = "https://github.com/pandumalik/kraken-vpn/releases";
pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReleaseInfo {
    pub version: String,
    pub tag_name: String,
    pub name: String,
    pub html_url: String,
    pub installer_name: Option<String>,
    pub installer_url: Option<String>,
    pub installer_size: Option<u64>,
    pub is_setup_installer: bool,
    pub checksums_url: Option<String>,
    pub published_at: Option<String>,
    pub notes_summary: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateCheckResult {
    UpToDate {
        current: String,
        latest: String,
        release_url: String,
    },
    UpdateAvailable {
        current: String,
        release: ReleaseInfo,
    },
    NoReleases {
        current: String,
        releases_url: String,
    },
    Error(String),
}

#[derive(Debug, Clone)]
pub enum UpdateDownloadEvent {
    Progress {
        downloaded: u64,
        total: Option<u64>,
    },
    Verifying,
    Ready {
        installer_path: PathBuf,
        verified_sha256: bool,
        is_setup_installer: bool,
    },
    Error(String),
}

#[derive(Debug, Clone)]
pub enum UpdateDownloadState {
    Idle,
    Downloading {
        downloaded: u64,
        total: Option<u64>,
    },
    Verifying,
    Ready {
        installer_path: PathBuf,
        verified_sha256: bool,
        is_setup_installer: bool,
    },
    Error(String),
}

#[derive(Debug, Deserialize)]
struct GithubReleasePayload {
    tag_name: String,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    html_url: String,
    #[serde(default)]
    body: Option<String>,
    #[serde(default)]
    published_at: Option<String>,
    #[serde(default)]
    assets: Vec<GithubAssetPayload>,
}

#[derive(Debug, Deserialize)]
struct GithubAssetPayload {
    name: String,
    browser_download_url: String,
    #[serde(default)]
    size: Option<u64>,
}

fn build_http_agent(read_timeout_secs: u64) -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(8))
        .timeout_read(Duration::from_secs(read_timeout_secs))
        .timeout_write(Duration::from_secs(8))
        .build()
}

pub fn check_for_updates() -> UpdateCheckResult {
    let agent = build_http_agent(12);
    let user_agent = format!("kraken-vpn/{CURRENT_VERSION}");
    let response = agent
        .get(LATEST_RELEASE_API)
        .set("User-Agent", &user_agent)
        .set("Accept", "application/vnd.github+json")
        .call();

    match response {
        Ok(resp) => match resp.into_string() {
            Ok(body) => evaluate_release_json(CURRENT_VERSION, &body),
            Err(e) => UpdateCheckResult::Error(format!("Failed to read GitHub response: {e}")),
        },
        Err(ureq::Error::Status(404, _)) => UpdateCheckResult::NoReleases {
            current: CURRENT_VERSION.to_string(),
            releases_url: RELEASES_PAGE_URL.to_string(),
        },
        Err(ureq::Error::Status(403, _)) => UpdateCheckResult::Error(
            "GitHub API rate limit reached. Try again later or check Releases directly."
                .to_string(),
        ),
        Err(ureq::Error::Status(code, _)) => {
            UpdateCheckResult::Error(format!("GitHub returned HTTP {code}."))
        }
        Err(ureq::Error::Transport(e)) => {
            UpdateCheckResult::Error(format!("Network error while checking updates: {e}"))
        }
    }
}

pub fn evaluate_release_json(current_version: &str, json_body: &str) -> UpdateCheckResult {
    let payload: GithubReleasePayload = match serde_json::from_str(json_body) {
        Ok(p) => p,
        Err(e) => {
            return UpdateCheckResult::Error(format!("Invalid release metadata from GitHub: {e}"));
        }
    };

    let normalized_latest = normalize_version(&payload.tag_name);
    let release_url = if payload.html_url.trim().is_empty() {
        RELEASES_PAGE_URL.to_string()
    } else {
        payload.html_url.trim().to_string()
    };

    let installer_asset = pick_installer_asset(&payload.assets);
    let (installer_name, installer_url, installer_size, is_setup_installer) = match installer_asset
    {
        Some(a) => {
            let is_setup = a.name.to_ascii_lowercase().contains("setup");
            (
                Some(a.name.clone()),
                Some(a.browser_download_url.clone()),
                a.size,
                is_setup,
            )
        }
        None => (None, None, None, false),
    };
    let checksums_url = pick_checksums_asset(&payload.assets);
    let notes_summary = summarize_notes(payload.body.as_deref().unwrap_or_default());
    let name = payload
        .name
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned)
        .unwrap_or_else(|| payload.tag_name.clone());

    let release = ReleaseInfo {
        version: normalized_latest.clone(),
        tag_name: payload.tag_name,
        name,
        html_url: release_url.clone(),
        installer_name,
        installer_url,
        installer_size,
        is_setup_installer,
        checksums_url,
        published_at: payload.published_at,
        notes_summary,
    };

    if is_newer_version(current_version, &release.version) {
        UpdateCheckResult::UpdateAvailable {
            current: normalize_version(current_version),
            release,
        }
    } else {
        UpdateCheckResult::UpToDate {
            current: normalize_version(current_version),
            latest: normalized_latest,
            release_url,
        }
    }
}

pub fn download_update(release: &ReleaseInfo, dest_dir: &Path, tx: &Sender<UpdateDownloadEvent>) {
    let Some(ref url) = release.installer_url else {
        let _ = tx.send(UpdateDownloadEvent::Error(
            "No downloadable Windows .exe asset found in this release.".to_string(),
        ));
        return;
    };

    let file_name = release
        .installer_name
        .as_deref()
        .map(sanitize_filename)
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| format!("KrakenVPN-Setup-{}.exe", release.version));

    if let Err(e) = std::fs::create_dir_all(dest_dir) {
        let _ = tx.send(UpdateDownloadEvent::Error(format!(
            "Failed to create update directory: {e}"
        )));
        return;
    }

    let part_path = dest_dir.join(format!("{file_name}.part"));
    let final_path = dest_dir.join(&file_name);

    let agent = build_http_agent(60);
    let user_agent = format!("kraken-vpn/{CURRENT_VERSION}");
    let resp = match agent.get(url).set("User-Agent", &user_agent).call() {
        Ok(r) => r,
        Err(e) => {
            let _ = tx.send(UpdateDownloadEvent::Error(format!(
                "Failed to download update: {e}"
            )));
            return;
        }
    };

    let total = resp
        .header("Content-Length")
        .and_then(|v| v.parse::<u64>().ok())
        .or(release.installer_size);

    let mut file = match File::create(&part_path) {
        Ok(f) => f,
        Err(e) => {
            let _ = tx.send(UpdateDownloadEvent::Error(format!(
                "Failed to create temporary installer file: {e}"
            )));
            return;
        }
    };

    let mut reader = resp.into_reader();
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 32 * 1024];
    let mut downloaded: u64 = 0;
    let mut last_emitted: u64 = 0;

    let _ = tx.send(UpdateDownloadEvent::Progress { downloaded, total });

    loop {
        match reader.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => {
                if let Err(e) = file.write_all(&buf[..n]) {
                    let _ = std::fs::remove_file(&part_path);
                    let _ = tx.send(UpdateDownloadEvent::Error(format!(
                        "Failed writing installer to disk: {e}"
                    )));
                    return;
                }
                hasher.update(&buf[..n]);
                downloaded += n as u64;
                if downloaded.saturating_sub(last_emitted) >= 64 * 1024 {
                    last_emitted = downloaded;
                    let _ = tx.send(UpdateDownloadEvent::Progress { downloaded, total });
                }
            }
            Err(e) => {
                let _ = std::fs::remove_file(&part_path);
                let _ = tx.send(UpdateDownloadEvent::Error(format!(
                    "Download interrupted: {e}"
                )));
                return;
            }
        }
    }

    if let Err(e) = file.flush() {
        let _ = std::fs::remove_file(&part_path);
        let _ = tx.send(UpdateDownloadEvent::Error(format!(
            "Failed to finalize downloaded file: {e}"
        )));
        return;
    }
    drop(file);

    let _ = tx.send(UpdateDownloadEvent::Progress { downloaded, total });

    let actual_sha256 = hex_lower(&hasher.finalize());
    let mut verified_sha256 = false;

    if let Some(ref sums_url) = release.checksums_url {
        let _ = tx.send(UpdateDownloadEvent::Verifying);
        if let Ok(sums_resp) = agent.get(sums_url).set("User-Agent", &user_agent).call() {
            if let Ok(sums_body) = sums_resp.into_string() {
                if let Some(expected) = find_expected_sha256(&sums_body, &file_name) {
                    if !expected.eq_ignore_ascii_case(&actual_sha256) {
                        let _ = std::fs::remove_file(&part_path);
                        let _ = tx.send(UpdateDownloadEvent::Error(
                            "SHA-256 checksum mismatch! Downloaded file was discarded for safety."
                                .to_string(),
                        ));
                        return;
                    }
                    verified_sha256 = true;
                }
            }
        }
    }

    let _ = std::fs::remove_file(&final_path);
    if let Err(e) = std::fs::rename(&part_path, &final_path) {
        let _ = std::fs::remove_file(&part_path);
        let _ = tx.send(UpdateDownloadEvent::Error(format!(
            "Failed to finalize update file: {e}"
        )));
        return;
    }

    let _ = tx.send(UpdateDownloadEvent::Ready {
        installer_path: final_path,
        verified_sha256,
        is_setup_installer: release.is_setup_installer,
    });
}

pub fn launch_downloaded_update(
    installer_path: &Path,
    is_setup_installer: bool,
) -> Result<(), String> {
    if !installer_path.is_file() {
        return Err("Downloaded installer file is missing.".to_string());
    }

    #[cfg(windows)]
    {
        if is_setup_installer {
            if is_elevated() {
                let installed_exe = PathBuf::from(r"C:\Program Files\Kraken VPN\kraken-vpn.exe");
                let relaunch_target = if installed_exe.is_file() {
                    installed_exe
                } else {
                    std::env::current_exe().unwrap_or(installed_exe)
                };
                let script = format!(
                    "\"{}\" /SP- /SILENT /CLOSEAPPLICATIONS /NORESTART && if exist \"{}\" start \"\" \"{}\"",
                    installer_path.display(),
                    relaunch_target.display(),
                    relaunch_target.display()
                );
                let mut cmd = Command::new("cmd.exe");
                cmd.args(["/C", &script]);
                configure_background_command(&mut cmd);
                cmd.spawn()
                    .map_err(|e| format!("Failed to launch installer: {e}"))?;
            } else {
                let mut cmd = Command::new("powershell.exe");
                let escaped = installer_path.to_string_lossy().replace('\'', "''");
                cmd.args([
                    "-NoProfile",
                    "-WindowStyle",
                    "Hidden",
                    "-Command",
                    &format!(
                        "Start-Process -FilePath '{}' -ArgumentList '/SP-','/SILENT','/CLOSEAPPLICATIONS','/NORESTART' -Verb RunAs",
                        escaped
                    ),
                ]);
                configure_background_command(&mut cmd);
                cmd.spawn()
                    .map_err(|e| format!("Failed to launch elevated installer: {e}"))?;
            }
            Ok(())
        } else {
            let current_exe = std::env::current_exe()
                .map_err(|e| format!("Cannot resolve current executable path: {e}"))?;
            let pid = std::process::id();
            let src = installer_path.to_string_lossy().replace('\'', "''");
            let dst = current_exe.to_string_lossy().replace('\'', "''");
            let ps_script = format!(
                "for ($i=0; $i -lt 40; $i++) {{ if (-not (Get-Process -Id {pid} -ErrorAction SilentlyContinue)) {{ break }}; Start-Sleep -Milliseconds 250 }}; Copy-Item -LiteralPath '{src}' -Destination '{dst}' -Force; Start-Process -FilePath '{dst}'"
            );
            let mut cmd = Command::new("powershell.exe");
            cmd.args([
                "-NoProfile",
                "-WindowStyle",
                "Hidden",
                "-Command",
                &ps_script,
            ]);
            configure_background_command(&mut cmd);
            cmd.spawn()
                .map_err(|e| format!("Failed to launch self-updater: {e}"))?;
            Ok(())
        }
    }

    #[cfg(not(windows))]
    {
        let _ = (installer_path, is_setup_installer, is_elevated());
        Err("In-app installer execution is only supported on Windows.".to_string())
    }
}

pub fn normalize_version(raw: &str) -> String {
    raw.trim().trim_start_matches(['v', 'V']).trim().to_string()
}

pub fn parse_semver(raw: &str) -> Option<(u64, u64, u64, bool)> {
    let cleaned = normalize_version(raw);
    let without_build = cleaned.split('+').next().unwrap_or(&cleaned);
    let (core, has_prerelease) = match without_build.split_once('-') {
        Some((c, pre)) => (c, !pre.trim().is_empty()),
        None => (without_build, false),
    };

    let mut parts = core.split('.');
    let major = parts.next()?.parse::<u64>().ok()?;
    let minor = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    let patch = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    Some((major, minor, patch, !has_prerelease))
}

pub fn is_newer_version(current: &str, latest: &str) -> bool {
    match (parse_semver(current), parse_semver(latest)) {
        (Some(cur), Some(lat)) => lat > cur,
        _ => false,
    }
}

pub fn find_expected_sha256(checksums_text: &str, filename: &str) -> Option<String> {
    let target = filename.trim().to_ascii_lowercase();
    for line in checksums_text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let mut parts = trimmed.split_whitespace();
        let hash = parts.next()?;
        let name = parts.next()?.trim_start_matches('*').to_ascii_lowercase();
        let base_name = name.rsplit(['/', '\\']).next().unwrap_or(&name);
        if hash.len() == 64 && hash.chars().all(|c| c.is_ascii_hexdigit()) && base_name == target {
            return Some(hash.to_ascii_lowercase());
        }
    }
    None
}

fn hex_lower(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

fn sanitize_filename(name: &str) -> String {
    name.chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
        .collect()
}

fn pick_installer_asset(assets: &[GithubAssetPayload]) -> Option<&GithubAssetPayload> {
    assets
        .iter()
        .find(|a| {
            let lower = a.name.to_ascii_lowercase();
            lower.ends_with(".exe") && lower.contains("setup")
        })
        .or_else(|| {
            assets
                .iter()
                .find(|a| a.name.to_ascii_lowercase().ends_with(".exe"))
        })
}

fn pick_checksums_asset(assets: &[GithubAssetPayload]) -> Option<String> {
    assets
        .iter()
        .find(|a| {
            let lower = a.name.to_ascii_lowercase();
            lower.contains("sha256") && lower.ends_with(".txt")
        })
        .map(|a| a.browser_download_url.clone())
}

fn summarize_notes(raw: &str) -> String {
    let lines: Vec<&str> = raw
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with("<!--"))
        .take(4)
        .collect();
    let joined = lines.join("\n");
    if joined.chars().count() > 260 {
        let prefix: String = joined.chars().take(259).collect();
        format!("{prefix}…")
    } else {
        joined
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_semantic_versions_accurately() {
        assert!(is_newer_version("2.0.0", "2.0.1"));
        assert!(is_newer_version("2.0.0", "v2.1.0"));
        assert!(is_newer_version("2.0.0", "V3.0.0"));
        assert!(is_newer_version("2.0.0-beta.1", "2.0.0"));
        assert!(!is_newer_version("2.0.0", "2.0.0"));
        assert!(!is_newer_version("2.0.0", "v2.0.0"));
        assert!(!is_newer_version("2.1.0", "2.0.9"));
        assert!(!is_newer_version("2.0.0", "2.0.0-rc.1"));
    }

    #[test]
    fn parses_github_release_payload_and_finds_setup_installer() {
        let body = r###"{
            "tag_name": "v2.1.0",
            "name": "Kraken VPN v2.1.0",
            "html_url": "https://github.com/pandumalik/kraken-vpn/releases/tag/v2.1.0",
            "published_at": "2026-11-28T12:00:00Z",
            "body": "## Changes\n- Added update checker\n- Fixed tray menu",
            "assets": [
                {
                    "name": "SHA256SUMS.txt",
                    "browser_download_url": "https://example.com/SHA256SUMS.txt",
                    "size": 128
                },
                {
                    "name": "KrakenVPN-Setup-2.1.0-windows-x86_64.exe",
                    "browser_download_url": "https://example.com/KrakenVPN-Setup-2.1.0-windows-x86_64.exe",
                    "size": 6500000
                }
            ]
        }"###;

        let res = evaluate_release_json("2.0.0", body);
        match res {
            UpdateCheckResult::UpdateAvailable { current, release } => {
                assert_eq!(current, "2.0.0");
                assert_eq!(release.version, "2.1.0");
                assert!(release.is_setup_installer);
                assert_eq!(release.installer_size, Some(6_500_000));
                assert_eq!(
                    release.installer_url.as_deref(),
                    Some("https://example.com/KrakenVPN-Setup-2.1.0-windows-x86_64.exe")
                );
                assert_eq!(
                    release.checksums_url.as_deref(),
                    Some("https://example.com/SHA256SUMS.txt")
                );
                assert!(release.notes_summary.contains("Added update checker"));
            }
            other => panic!("expected UpdateAvailable, got {other:?}"),
        }

        let up_to_date = evaluate_release_json("2.1.0", body);
        assert!(matches!(up_to_date, UpdateCheckResult::UpToDate { .. }));
    }

    #[test]
    fn parses_sha256sums_lines() {
        let sums = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa  KrakenVPN-Setup-2.1.0-windows-x86_64.exe\n\
                    bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb *other.exe\n";
        assert_eq!(
            find_expected_sha256(sums, "KrakenVPN-Setup-2.1.0-windows-x86_64.exe").as_deref(),
            Some("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa")
        );
        assert_eq!(
            find_expected_sha256(sums, "other.exe").as_deref(),
            Some("bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb")
        );
        assert_eq!(find_expected_sha256(sums, "missing.exe"), None);
    }
}
