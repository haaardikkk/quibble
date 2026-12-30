//! Finds a newer version on GitHub Releases, and installs it only when the user says so.
//! The repository is `repository` in Cargo.toml; while that is empty, updates are off.

use serde::Serialize;
use serde_json::Value;
use std::path::PathBuf;

const SETUP: &str = "Quibble-Setup.exe";

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Found {
    pub version: String,
    pub notes: String,
    /// The release's page, for people who would rather look first.
    pub page: String,
    #[serde(skip)]
    file: String,
    #[serde(skip)]
    sha: String,
}

/// A local stand-in for GitHub, for testing. Only this PC is accepted.
fn test_feed() -> Option<String> {
    std::env::var("QUIBBLE_UPDATES").ok().filter(|u| u.starts_with("http://127.0.0.1:"))
}
fn feed() -> Option<String> {
    let repo = env!("CARGO_PKG_REPOSITORY").strip_prefix("https://github.com/").map(|r| r.trim_end_matches('/')).filter(|r| r.contains('/'));
    test_feed().or(repo.map(|r| format!("https://api.github.com/repos/{r}/releases/latest")))
}
pub fn connected() -> bool {
    feed().is_some()
}
/// The portable folder has no uninstaller beside the program, and is replaced by hand.
pub fn installed() -> bool {
    std::env::current_exe().is_ok_and(|e| e.with_file_name("uninstall.exe").is_file())
}

fn number(v: &str) -> Option<(u32, u32, u32)> {
    let mut p = v.trim_start_matches('v').split('.').map(|x| x.parse().ok());
    let n = (p.next()??, p.next()??, p.next()??);
    p.next().is_none().then_some(n)
}

/// Reads GitHub's answer. None when there is nothing newer.
fn read(r: &Value, ours: &str, trusted: &str) -> Result<Option<Found>, String> {
    let text = |v: &Value| v.as_str().unwrap_or("").to_string();
    let version = text(&r["tag_name"]).trim_start_matches('v').to_string();
    if number(&version).ok_or("The latest release has no version number.")? <= number(ours).unwrap_or_default() {
        return Ok(None);
    }
    let a = r["assets"].as_array().and_then(|a| a.iter().find(|a| a["name"] == SETUP)).ok_or(format!("Version {version} has no installer yet."))?;
    let (file, sha) = (text(&a["browser_download_url"]), text(&a["digest"]).trim_start_matches("sha256:").to_string());
    if !file.starts_with(trusted) || sha.len() != 64 {
        return Err(format!("Version {version} could not be verified."));
    }
    Ok(Some(Found { version, notes: text(&r["body"]), page: text(&r["html_url"]), file, sha }))
}

pub fn check() -> Result<Option<Found>, String> {
    let url = feed().ok_or("Updates aren't set up in this copy of Quibble.")?;
    let wait = std::time::Duration::from_secs(20);
    let r = ureq::AgentBuilder::new().timeout(wait).build().get(&url).set("User-Agent", "Quibble").set("Accept", "application/vnd.github+json").call();
    let r = match r {
        Ok(r) => r.into_string().map_err(|e| e.to_string())?,
        // No release yet.
        Err(ureq::Error::Status(404, _)) => return Ok(None),
        Err(_) => return Err("Could not check for updates. Try again later.".into()),
    };
    let r: Value = serde_json::from_str(&r).map_err(|_| "Could not check for updates. Try again later.")?;
    let trusted = if test_feed().is_some() { "http://127.0.0.1:".to_string() } else { format!("{}/releases/download/", env!("CARGO_PKG_REPOSITORY").trim_end_matches('/')) };
    read(&r, env!("CARGO_PKG_VERSION"), &trusted)
}

/// Downloads the installer and makes sure it is the file GitHub lists.
pub fn download(f: &Found, progress: &dyn Fn(&str, u64, u64)) -> Result<PathBuf, String> {
    let dir = std::env::temp_dir().join("Quibble update");
    std::fs::create_dir_all(&dir).map_err(|e| format!("Could not save the update: {e}"))?;
    let name = format!("Quibble-Setup-{}", f.version);
    // Installers of versions that are long in place.
    for old in std::fs::read_dir(&dir).into_iter().flatten().flatten().filter(|e| !e.file_name().to_string_lossy().starts_with(&name)) {
        let _ = std::fs::remove_file(old.path());
    }
    let to = dir.join(name + ".exe");
    crate::models::fetch(&f.file, &f.sha, &to, progress)?;
    Ok(to)
}

/// Runs the installer, which starts the new version when it is done. It shows a small progress window unless `silent`.
pub fn run(setup: &std::path::Path, silent: bool) -> Result<(), String> {
    std::process::Command::new(setup).args([if silent { "/S" } else { "/P" }, "/R", "/UPDATE"]).spawn().map(|_| ()).map_err(|e| format!("The installer could not start: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn reading_a_release() {
        let ok = "https://github.com/a/b/releases/download/";
        let r = |tag: &str, url: &str, digest: &str| json!({ "tag_name": tag, "body": "", "html_url": "", "assets": [{ "name": SETUP, "browser_download_url": url, "digest": digest }] });
        let (url, sha) = (format!("{ok}v0.10.0/{SETUP}"), format!("sha256:{}", "a".repeat(64)));
        assert_eq!(read(&r("v0.10.0", &url, &sha), "0.9.1", ok).unwrap().unwrap().version, "0.10.0");
        assert_eq!(read(&r("v0.9.1", &url, &sha), "0.9.1", ok), Ok(None));
        assert_eq!(read(&r("v0.9.0", &url, &sha), "0.9.1", ok), Ok(None));
        assert!(read(&r("v1.0.0", "https://evil.example/x.exe", &sha), "0.9.1", ok).is_err());
        assert!(read(&r("v1.0.0", &url, ""), "0.9.1", ok).is_err());
        assert!(read(&json!({ "tag_name": "v1.0.0", "assets": [] }), "0.9.1", ok).is_err());
    }
}
