// SPDX-License-Identifier: AGPL-3.0-only
//! A small ordered INI document for games that keep launcher settings in INI.
//!
//! Sections and keys keep their order. Comments and blank lines are dropped
//! on save, except the header comment the caller provides.

use std::{fs, io, path::Path};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct IniDocument {
    sections: Vec<(String, Vec<(String, String)>)>,
}

impl IniDocument {
    /// Parses `key = value` and `key: value` lines under `[section]` headers.
    /// Keys are case-insensitive and stored lower-case.
    pub fn parse(text: &str) -> Self {
        let mut document = Self::default();
        let mut section: Option<String> = None;
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with(';') || line.starts_with('#') {
                continue;
            }
            if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
                section = Some(name.trim().to_string());
                continue;
            }
            let Some(name) = &section else { continue };
            let Some((key, value)) = line.split_once(['=', ':']) else {
                continue;
            };
            document.set(name, key.trim(), value.trim());
        }
        document
    }

    /// Reads the file; a missing file yields an empty document.
    pub fn load(path: &Path) -> io::Result<Self> {
        match fs::read(path) {
            Ok(raw) => Ok(Self::parse(&String::from_utf8_lossy(&raw))),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(e),
        }
    }

    pub fn get(&self, section: &str, key: &str) -> Option<&str> {
        let key = key.to_ascii_lowercase();
        self.sections
            .iter()
            .find(|(name, _)| name == section)?
            .1
            .iter()
            .find(|(k, _)| *k == key)
            .map(|(_, v)| v.as_str())
    }

    pub fn set(&mut self, section: &str, key: &str, value: impl Into<String>) {
        let key = key.to_ascii_lowercase();
        let value = value.into();
        let index = match self.sections.iter().position(|(name, _)| name == section) {
            Some(index) => index,
            None => {
                self.sections.push((section.to_string(), Vec::new()));
                self.sections.len() - 1
            }
        };
        let entries = &mut self.sections[index].1;
        match entries.iter_mut().find(|(k, _)| *k == key) {
            Some(entry) => entry.1 = value,
            None => entries.push((key, value)),
        }
    }

    /// Renders the document after `header` lines, each written as a `; ` comment.
    pub fn render(&self, header: &[&str]) -> String {
        let mut out = String::new();
        for line in header {
            out.push_str("; ");
            out.push_str(line);
            out.push('\n');
        }
        for (name, entries) in &self.sections {
            out.push_str(&format!("[{name}]\n"));
            for (key, value) in entries {
                out.push_str(&format!("{key} = {value}\n"));
            }
            out.push('\n');
        }
        out
    }

    /// Writes the file atomically.
    pub fn save(&self, path: &Path, header: &[&str]) -> io::Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let temporary = path.with_extension("tmp");
        fs::write(&temporary, self.render(header))?;
        fs::rename(temporary, path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_update_and_render() {
        let mut ini =
            IniDocument::parse("; note\n[network]\nHost = 1.2.3.4\nport: 9400\n\n[client]\nx=1\n");
        assert_eq!(ini.get("network", "host"), Some("1.2.3.4"));
        assert_eq!(ini.get("network", "PORT"), Some("9400"));
        ini.set("network", "port", "9500");
        ini.set("server", "gm_mode", "1");
        assert_eq!(
            ini.render(&["header"]),
            "; header\n[network]\nhost = 1.2.3.4\nport = 9500\n\n[client]\nx = 1\n\n[server]\ngm_mode = 1\n\n"
        );
        assert_eq!(IniDocument::parse(&ini.render(&[])), ini);
    }
}
