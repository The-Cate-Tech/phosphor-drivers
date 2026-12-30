// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Dennis Walter Godowsky
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub look: String,
    /// Phosphor Link: let Phosphor and local AI models read what's in the PC.
    pub bus: bool,
    /// Say something after logging in when a card has no driver or stopped working.
    pub notice: bool,
    /// What was already said: the notice's name, and when it may come again (0: never).
    pub quiet: Vec<(String, u64)>,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings { look: "modern".into(), bus: false, notice: true, quiet: vec![] }
    }
}

fn file() -> PathBuf {
    let set = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).filter(|p| p.is_absolute());
    let home = || PathBuf::from(std::env::var_os("HOME").unwrap_or_else(|| "/root".into())).join(".config");
    set.unwrap_or_else(home).join("phosphor-drivers/settings.json")
}

impl Settings {
    pub fn read() -> Result<Settings, String> {
        match std::fs::read_to_string(file()) {
            Ok(t) => serde_json::from_str(&t).map_err(|e| format!("The settings can't be read ({}): {e}", file().display())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Settings::default()),
            Err(e) => Err(format!("The settings can't be read ({}): {e}", file().display())),
        }
    }
    pub fn save(&self) -> Result<(), String> {
        let f = file();
        let _ = std::fs::create_dir_all(f.parent().unwrap());
        write(&f, &serde_json::to_string_pretty(self).unwrap_or_default()).map_err(|e| format!("{}: {e}", f.display()))
    }
}

/// Whole or not at all, and only for you.
pub fn write(path: &Path, text: &str) -> std::io::Result<()> {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    let mut t = path.as_os_str().to_owned();
    t.push(format!(".{}.new", std::process::id()));
    let mut f = std::fs::OpenOptions::new().create(true).truncate(true).write(true).mode(0o600).open(&t)?;
    f.write_all(text.as_bytes())?;
    f.sync_all()?;
    std::fs::rename(&t, path)
}
