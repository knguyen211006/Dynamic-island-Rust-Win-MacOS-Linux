use crate::models::UpdateCheckResult;
use serde::Deserialize;
use std::time::Duration;

const RELEASES_LATEST_API: &str =
    "https://api.github.com/repos/knguyen211006/Dynamic-island-Rust-Win-MacOS-Linux/releases/latest";
const RELEASES_FALLBACK_URL: &str =
    "https://github.com/knguyen211006/Dynamic-island-Rust-Win-MacOS-Linux/releases";

#[derive(Debug, Deserialize)]
struct GithubRelease {
    tag_name: Option<String>,
    html_url: Option<String>,
    body: Option<String>,
}

/// Parses a version string such as `"v2.1.0"`, `"2.1"`, or `"2.1.0-beta.1"` into `(major, minor, patch)`.
pub fn parse_semver(raw: &str) -> Option<(u64, u64, u64)> {
    let cleaned = raw
        .trim()
        .trim_start_matches(['v', 'V'])
        .split(['-', '+'])
        .next()?
        .trim();
    if cleaned.is_empty() {
        return None;
    }
    let mut parts = cleaned.split('.');
    let major = parts.next()?.parse::<u64>().ok()?;
    let minor = parts
        .next()
        .map(|s| s.parse::<u64>().ok())
        .unwrap_or(Some(0))?;
    let patch = parts
        .next()
        .map(|s| s.parse::<u64>().ok())
        .unwrap_or(Some(0))?;
    Some((major, minor, patch))
}

/// Returns `true` strictly when `latest` is a higher semantic version than `current`.
pub fn is_newer_version(current: &str, latest: &str) -> bool {
    match (parse_semver(current), parse_semver(latest)) {
        (Some(c), Some(l)) => l > c,
        _ => false,
    }
}

pub async fn check_for_updates() -> Result<UpdateCheckResult, String> {
    let current = env!("CARGO_PKG_VERSION").to_string();
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(8))
        .user_agent(format!("axiom-island-rust/{current}"))
        .build()
        .map_err(|e| format!("Không tạo được HTTP client: {e}"))?;

    let resp = client
        .get(RELEASES_LATEST_API)
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .map_err(|e| format!("Không thể kết nối GitHub Releases: {e}"))?;

    if resp.status().as_u16() == 404 {
        return Ok(UpdateCheckResult {
            current_version: current.clone(),
            latest_version: current,
            has_update: false,
            release_url: RELEASES_FALLBACK_URL.to_string(),
            notes: "Chưa có bản phát hành mới trên GitHub Releases.".into(),
        });
    }

    if !resp.status().is_success() {
        return Err(format!("GitHub API trả về mã lỗi {}", resp.status()));
    }

    let release: GithubRelease = resp
        .json()
        .await
        .map_err(|e| format!("Lỗi đọc phản hồi GitHub Releases: {e}"))?;

    let latest_raw = release.tag_name.unwrap_or_else(|| current.clone());
    let latest_clean = latest_raw.trim().trim_start_matches(['v', 'V']).to_string();
    let has_update = is_newer_version(&current, &latest_raw);
    let release_url = release
        .html_url
        .filter(|u| u.starts_with("https://") || u.starts_with("http://"))
        .unwrap_or_else(|| RELEASES_FALLBACK_URL.to_string());
    let notes = release
        .body
        .unwrap_or_default()
        .trim()
        .chars()
        .take(1200)
        .collect();

    Ok(UpdateCheckResult {
        current_version: current,
        latest_version: if latest_clean.is_empty() {
            env!("CARGO_PKG_VERSION").to_string()
        } else {
            latest_clean
        },
        has_update,
        release_url,
        notes,
    })
}

pub fn is_safe_external_url(url: &str) -> bool {
    let trimmed = url.trim();
    trimmed.starts_with("https://") || trimmed.starts_with("http://")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_various_semver_formats() {
        assert_eq!(parse_semver("2.1.0"), Some((2, 1, 0)));
        assert_eq!(parse_semver("v2.1.3"), Some((2, 1, 3)));
        assert_eq!(parse_semver("V3.0.0-rc.1+build.9"), Some((3, 0, 0)));
        assert_eq!(parse_semver("2.2"), Some((2, 2, 0)));
        assert_eq!(parse_semver(""), None);
        assert_eq!(parse_semver("invalid"), None);
    }

    #[test]
    fn compares_versions_accurately() {
        assert!(is_newer_version("2.1.0", "v2.1.1"));
        assert!(is_newer_version("2.1.0", "2.2.0"));
        assert!(is_newer_version("2.1.9", "3.0.0"));
        assert!(!is_newer_version("2.1.0", "v2.1.0"));
        assert!(!is_newer_version("2.1.0", "2.0.9"));
        assert!(!is_newer_version("2.1.0", "v1.9.9"));
        assert!(!is_newer_version("2.1.0", "not-a-version"));
    }

    #[test]
    fn validates_external_urls() {
        assert!(is_safe_external_url("https://github.com/knguyen211006"));
        assert!(is_safe_external_url("http://localhost:3000"));
        assert!(!is_safe_external_url("file:///etc/passwd"));
        assert!(!is_safe_external_url("javascript:alert(1)"));
        assert!(!is_safe_external_url("cmd.exe /c calc"));
    }
}
