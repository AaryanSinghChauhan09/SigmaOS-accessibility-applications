#![forbid(unsafe_code)]
//! SigmaOS-accessibility-applications: real assistive-technology
//! application management.
//!
//! Reads/writes GNOME a11y gsettings keys
//! (`org.gnome.desktop.a11y.applications`) and detects installed
//! AT tools (orca, onboard, xmag, emacspeak). Mirrors the
//! freedesktop/GNOME a11y conventions.
//!
//! Env overrides (tests):
//!   SIGMAOS_GSETTINGS  — gsettings binary (default `gsettings`)
//!   SIGMAOS_WHICH_DIRS — colon-separated PATH-like dirs to scan
//!                        for AT binaries (default $PATH)

use std::fmt;
use std::path::Path;
use std::process::Command;

const SCHEMA: &str = "org.gnome.desktop.a11y.applications";

/// A known assistive-technology tool.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AtTool {
    pub id: &'static str,
    pub binary: &'static str,
    pub description: &'static str,
}

/// Registry of AT tools we know how to detect.
pub const AT_TOOLS: &[AtTool] = &[
    AtTool {
        id: "screen-reader",
        binary: "orca",
        description: "GNOME Orca screen reader",
    },
    AtTool {
        id: "screen-keyboard",
        binary: "onboard",
        description: "Onboard on-screen keyboard",
    },
    AtTool {
        id: "screen-magnifier",
        binary: "xmag",
        description: "X magnifier",
    },
    AtTool {
        id: "emacspeak",
        binary: "emacspeak",
        description: "Emacspeak speech output",
    },
];

#[derive(Debug)]
pub enum AtError {
    Io(std::io::Error),
    Gsettings(String),
    InvalidKey(String),
}

impl fmt::Display for AtError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(e) => write!(f, "{e}"),
            Self::Gsettings(m) => write!(f, "gsettings: {m}"),
            Self::InvalidKey(k) => write!(f, "unknown a11y key: {k}"),
        }
    }
}

impl std::error::Error for AtError {}

impl From<std::io::Error> for AtError {
    fn from(e: std::io::Error) -> Self {
        Self::Io(e)
    }
}

fn gs_bin() -> String {
    std::env::var("SIGMAOS_GSETTINGS").unwrap_or_else(|_| "gsettings".into())
}

/// Run `gsettings get SCHEMA KEY`, returning trimmed stdout.
fn gsettings_get(key: &str) -> Result<String, AtError> {
    let out = Command::new(gs_bin()).args(["get", SCHEMA, key]).output()?;
    if !out.status.success() {
        return Err(AtError::Gsettings(
            String::from_utf8_lossy(&out.stderr).trim().to_string(),
        ));
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// Run `gsettings set SCHEMA KEY VALUE`.
pub fn gsettings_set(key: &str, value: &str) -> Result<(), AtError> {
    let out = Command::new(gs_bin())
        .args(["set", SCHEMA, key, value])
        .output()?;
    if !out.status.success() {
        return Err(AtError::Gsettings(
            String::from_utf8_lossy(&out.stderr).trim().to_string(),
        ));
    }
    Ok(())
}

/// Parse a gsettings boolean output (`true`/`false`).
pub fn parse_bool(s: &str) -> Option<bool> {
    match s.trim() {
        "true" => Some(true),
        "false" => Some(false),
        _ => None,
    }
}

/// Known boolean a11y keys under the schema.
pub const BOOL_KEYS: &[(&str, &str)] = &[
    ("screen-reader-enabled", "screen reader"),
    ("screen-keyboard-enabled", "screen keyboard"),
    ("screen-magnifier-enabled", "screen magnifier"),
    ("screen-reader", "screen reader (legacy)"),
];

/// Whether the GNOME a11y schema is available on this system.
pub fn schema_available() -> bool {
    Command::new(gs_bin())
        .args(["list-schemas"])
        .output()
        .map(|o| {
            o.status.success()
                && String::from_utf8_lossy(&o.stdout)
                    .lines()
                    .any(|l| l.trim() == SCHEMA)
        })
        .unwrap_or(false)
}

/// Get a boolean a11y setting; errors if the schema/key is missing.
pub fn get_enabled(key: &str) -> Result<bool, AtError> {
    if !BOOL_KEYS.iter().any(|(k, _)| *k == key) {
        return Err(AtError::InvalidKey(key.into()));
    }
    let raw = gsettings_get(key)?;
    parse_bool(&raw).ok_or_else(|| AtError::Gsettings(format!("bad bool: {raw}")))
}

/// Set a boolean a11y setting.
pub fn set_enabled(key: &str, enabled: bool) -> Result<(), AtError> {
    if !BOOL_KEYS.iter().any(|(k, _)| *k == key) {
        return Err(AtError::InvalidKey(key.into()));
    }
    gsettings_set(key, if enabled { "true" } else { "false" })
}

/// All known a11y toggles with current values (missing schema → empty).
pub fn list_settings() -> Result<Vec<(String, bool)>, AtError> {
    if !schema_available() {
        return Ok(Vec::new());
    }
    let mut out = Vec::new();
    for (key, _) in BOOL_KEYS {
        if let Ok(v) = get_enabled(key) {
            out.push((key.to_string(), v));
        }
    }
    Ok(out)
}

/// Find which AT binaries are installed. Searches PATH dirs.
pub fn detect_tools() -> Vec<(AtTool, bool)> {
    let mut dirs: Vec<String> = Vec::new();
    if let Ok(custom) = std::env::var("SIGMAOS_WHICH_DIRS") {
        dirs = custom.split(':').map(str::to_string).collect();
    } else if let Ok(path) = std::env::var("PATH") {
        dirs = path.split(':').map(str::to_string).collect();
    }
    AT_TOOLS
        .iter()
        .map(|t| {
            let found = dirs.iter().any(|d| Path::new(d).join(t.binary).is_file());
            (t.clone(), found)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    static ENV_LOCK: Mutex<()> = Mutex::new(());

    #[test]
    fn test_parse_bool() {
        assert_eq!(parse_bool("true"), Some(true));
        assert_eq!(parse_bool(" false "), Some(false));
        assert_eq!(parse_bool("yes"), None);
    }

    #[test]
    fn test_invalid_key_rejected() {
        assert!(matches!(
            get_enabled("not-a-key"),
            Err(AtError::InvalidKey(_))
        ));
        assert!(matches!(
            set_enabled("bogus", true),
            Err(AtError::InvalidKey(_))
        ));
    }

    #[test]
    fn test_gsettings_stub() {
        let _g = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = std::env::temp_dir().join(format!("sigmaos-at-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let stub = dir.join("gsettings");
        std::fs::write(
            &stub,
            "#!/bin/sh\nif [ \"$1\" = get ]; then echo true; exit 0; fi\nif [ \"$1\" = list-schemas ]; then echo org.gnome.desktop.a11y.applications; exit 0; fi\nexit 0\n",
        )
        .unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&stub, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        std::env::set_var("SIGMAOS_GSETTINGS", &stub);
        assert!(get_enabled("screen-reader-enabled").unwrap());
        std::env::remove_var("SIGMAOS_GSETTINGS");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
