// SPDX-License-Identifier: AGPL-3.0-only
//! GM command catalog, parameter composition and pinned macros.

use serde::{Deserialize, Serialize};
use std::{fs, io, path::Path};

/// Extracts the bare ID/value token from a `"id — description"` choice entry.
pub fn choice_value(entry: &str) -> &str {
    entry
        .split_once(" \u{2014} ")
        .map(|(id, _)| id.trim())
        .unwrap_or_else(|| entry.trim())
}

/// Splits a `"id — description"` choice entry into `(id, Some(description))`.
pub fn choice_parts(entry: &str) -> (&str, Option<&str>) {
    match entry.split_once(" \u{2014} ") {
        Some((id, desc)) => (id.trim(), Some(desc.trim())),
        None => (entry.trim(), None),
    }
}

/// How a command reaches the game.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Delivery {
    /// The launcher sends it to the server (HTTP bridge, hook channel, ...).
    Remote,
    /// It must be typed in the game chat; the launcher can only copy it.
    Chat,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ParamKind {
    /// A whole number in `min..=max`.
    Integer { min: i64, max: i64 },
    /// A floating-point number in `min..=max`.
    Float { min: f64, max: f64 },
    /// One of a fixed set of case-insensitive values (e.g. `on | off`).
    Choice(Vec<String>),
    /// One or more flag tokens (e.g. bitmask or flag names).
    Flags(Vec<String>),
    /// Free text. A text parameter in the last position may contain spaces.
    Text,
}

#[derive(Clone, Debug, PartialEq)]
pub struct GmParam {
    pub name: String,
    pub hint: String,
    pub kind: ParamKind,
    /// Prefilled value; also used when an optional parameter is left empty.
    pub default: String,
    pub optional: bool,
}

impl GmParam {
    pub fn integer(name: &str, hint: &str, min: i64, max: i64, default: &str) -> Self {
        Self {
            name: name.into(),
            hint: hint.into(),
            kind: ParamKind::Integer { min, max },
            default: default.into(),
            optional: false,
        }
    }

    pub fn float(name: &str, hint: &str, min: f64, max: f64, default: &str) -> Self {
        Self {
            name: name.into(),
            hint: hint.into(),
            kind: ParamKind::Float { min, max },
            default: default.into(),
            optional: false,
        }
    }

    pub fn choice(
        name: &str,
        hint: &str,
        choices: impl IntoIterator<Item = impl Into<String>>,
        default: &str,
    ) -> Self {
        Self {
            name: name.into(),
            hint: hint.into(),
            kind: ParamKind::Choice(choices.into_iter().map(Into::into).collect()),
            default: default.into(),
            optional: false,
        }
    }

    pub fn flags(
        name: &str,
        hint: &str,
        flags: impl IntoIterator<Item = impl Into<String>>,
        default: &str,
    ) -> Self {
        Self {
            name: name.into(),
            hint: hint.into(),
            kind: ParamKind::Flags(flags.into_iter().map(Into::into).collect()),
            default: default.into(),
            optional: false,
        }
    }

    pub fn text(name: &str, hint: &str, default: &str) -> Self {
        Self {
            name: name.into(),
            hint: hint.into(),
            kind: ParamKind::Text,
            default: default.into(),
            optional: false,
        }
    }

    pub fn optional(mut self) -> Self {
        self.optional = true;
        self
    }

    /// Human-readable description of the parameter's type and allowed range.
    pub fn format_limits(&self) -> String {
        match &self.kind {
            ParamKind::Integer { min, max } => {
                if *min == i64::MIN && *max == i64::MAX {
                    "int".into()
                } else if *max == i64::MAX {
                    format!("int ({min}+)")
                } else {
                    format!("int ({min}\u{2013}{max})")
                }
            }
            ParamKind::Float { min, max } => {
                if min.is_infinite() && max.is_infinite() {
                    "float".into()
                } else if max.is_infinite() {
                    format!("float ({min}+)")
                } else {
                    format!("float ({min}\u{2013}{max})")
                }
            }
            ParamKind::Choice(choices) => {
                if choices.is_empty() {
                    "choice".into()
                } else if choices.len() > 6 {
                    format!("catalog ({} entries)", choices.len())
                } else {
                    format!(
                        "choice: {}",
                        choices
                            .iter()
                            .map(|c| choice_value(c))
                            .collect::<Vec<_>>()
                            .join(" | ")
                    )
                }
            }
            ParamKind::Flags(flags) => {
                if flags.is_empty() {
                    "flags".into()
                } else {
                    format!("flags: {}", flags.join(", "))
                }
            }
            ParamKind::Text => "text".into(),
        }
    }

    /// Validates a single argument value against this parameter's type and limits.
    pub fn validate(&self, raw: &str) -> Result<(), String> {
        let value = raw.trim();
        if value.is_empty() {
            if self.optional {
                return Ok(());
            }
            return Err(format!("Parameter `{}` is required.", self.name));
        }
        match &self.kind {
            ParamKind::Integer { min, max } => {
                let parsed: i64 = value.parse().map_err(|_| {
                    format!(
                        "Parameter `{}` must be an integer (got `{value}`).",
                        self.name
                    )
                })?;
                if parsed < *min || parsed > *max {
                    return Err(format!(
                        "Parameter `{}` out of range: {parsed} (expected {min}\u{2013}{max}).",
                        self.name
                    ));
                }
            }
            ParamKind::Float { min, max } => {
                let parsed: f64 = value.parse().map_err(|_| {
                    format!(
                        "Parameter `{}` must be a number (got `{value}`).",
                        self.name
                    )
                })?;
                if !parsed.is_finite() || parsed < *min || parsed > *max {
                    return Err(format!(
                        "Parameter `{}` out of range: {parsed} (expected {min}\u{2013}{max}).",
                        self.name
                    ));
                }
            }
            ParamKind::Choice(choices) => {
                if !choices.is_empty()
                    && !choices
                        .iter()
                        .any(|c| choice_value(c).eq_ignore_ascii_case(value))
                {
                    if choices.len() > 8 {
                        return Err(format!(
                            "Parameter `{}` has unknown value `{value}` (pick from {} catalog entries).",
                            self.name,
                            choices.len()
                        ));
                    }
                    let allowed: Vec<&str> = choices.iter().map(|c| choice_value(c)).collect();
                    return Err(format!(
                        "Parameter `{}` must be one of [{}] (got `{value}`).",
                        self.name,
                        allowed.join(", ")
                    ));
                }
            }
            ParamKind::Flags(flags) => {
                if !flags.is_empty() {
                    let tokens: Vec<&str> = value
                        .split(|c: char| c == ',' || c == '|' || c.is_whitespace())
                        .filter(|s| !s.is_empty())
                        .collect();
                    for tok in tokens {
                        if !flags.iter().any(|f| f.eq_ignore_ascii_case(tok)) {
                            return Err(format!(
                                "Parameter `{}` contains unknown flag `{tok}` (expected one of: {}).",
                                self.name,
                                flags.join(", ")
                            ));
                        }
                    }
                }
            }
            ParamKind::Text => {}
        }
        Ok(())
    }

    /// Clamps numeric values to their range; returns the trimmed text otherwise.
    pub fn normalize(&self, raw: &str) -> String {
        let raw = raw.trim();
        match self.kind {
            ParamKind::Integer { min, max } => match raw.parse::<i64>() {
                Ok(value) => value.clamp(min, max).to_string(),
                Err(_) => raw
                    .chars()
                    .filter(|c| c.is_ascii_digit() || *c == '-')
                    .collect(),
            },
            ParamKind::Float { min, max } => match raw.parse::<f64>() {
                Ok(value) if value.is_finite() => value.clamp(min, max).to_string(),
                _ => raw
                    .chars()
                    .filter(|c| c.is_ascii_digit() || *c == '-' || *c == '.')
                    .collect(),
            },
            ParamKind::Choice(_) | ParamKind::Flags(_) | ParamKind::Text => raw.to_string(),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct GmCommand {
    /// The command word, including any prefix (`!gold`, `/item`).
    pub name: String,
    pub category: String,
    pub summary: String,
    pub params: Vec<GmParam>,
    pub delivery: Delivery,
    /// Separator placed between arguments when composing or parsing (default `" "`).
    pub separator: String,
    /// A ready-to-run example line, used when the command has no structured parameters.
    pub example: String,
}

impl GmCommand {
    pub fn new(name: &str, category: &str, summary: &str, delivery: Delivery) -> Self {
        Self {
            name: name.into(),
            category: category.into(),
            summary: summary.into(),
            params: Vec::new(),
            delivery,
            separator: " ".into(),
            example: String::new(),
        }
    }

    pub fn separator(mut self, separator: &str) -> Self {
        self.separator = separator.into();
        self
    }

    pub fn example(mut self, example: &str) -> Self {
        self.example = example.into();
        self
    }

    pub fn param(mut self, param: GmParam) -> Self {
        self.params.push(param);
        self
    }

    /// `!gold <amount>` / `!item <item_id> [amount]` / `/item <id>,[count]`.
    pub fn usage(&self) -> String {
        if self.params.is_empty() {
            return self.name.clone();
        }
        let sep = if self.separator.is_empty() {
            " "
        } else {
            &self.separator
        };
        let args: Vec<String> = self
            .params
            .iter()
            .map(|param| {
                let (open, close) = if param.optional {
                    ('[', ']')
                } else {
                    ('<', '>')
                };
                format!("{open}{}{close}", param.name)
            })
            .collect();
        format!("{} {}", self.name, args.join(sep))
    }

    /// Builds the command line from parameter values. Empty optional values
    /// are dropped when nothing follows them.
    pub fn compose(&self, values: &[String]) -> String {
        let mut args: Vec<String> = self
            .params
            .iter()
            .enumerate()
            .map(|(index, param)| {
                let value = values.get(index).map(String::as_str).unwrap_or("");
                let value = param.normalize(value);
                if value.is_empty() && !param.optional {
                    param.default.clone()
                } else {
                    value
                }
            })
            .collect();
        while args.last().is_some_and(String::is_empty) {
            args.pop();
        }
        if args.is_empty() {
            return self.name.clone();
        }
        let sep = if self.separator.is_empty() {
            " "
        } else {
            &self.separator
        };
        format!("{} {}", self.name, args.join(sep))
    }

    /// Validates a full command line against this command's parameter schema.
    pub fn validate(&self, line: &str) -> Result<(), String> {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            return Err("Command cannot be empty.".into());
        }
        if self.params.is_empty() {
            return Ok(());
        }
        let rest = trimmed
            .split_once(char::is_whitespace)
            .map(|(_, r)| r.trim())
            .unwrap_or("");
        let sep = if self.separator.is_empty() {
            " "
        } else {
            &self.separator
        };
        let args: Vec<&str> = if rest.is_empty() {
            Vec::new()
        } else if sep == " " {
            let mut out = Vec::new();
            let mut rem = rest;
            for (idx, param) in self.params.iter().enumerate() {
                if rem.is_empty() {
                    break;
                }
                let is_last = idx + 1 == self.params.len();
                if is_last && matches!(param.kind, ParamKind::Text) {
                    out.push(rem.trim());
                    rem = "";
                } else if let Some((head, tail)) = rem.split_once(char::is_whitespace) {
                    out.push(head);
                    rem = tail.trim_start();
                } else {
                    out.push(rem);
                    rem = "";
                }
            }
            if !rem.is_empty() {
                out.push(rem);
            }
            out
        } else {
            rest.split(sep).map(str::trim).collect()
        };

        let required = self.params.iter().filter(|p| !p.optional).count();
        if args.len() < required {
            return Err(format!(
                "Expected at least {required} argument(s) for `{}` (got {}).",
                self.usage(),
                args.len()
            ));
        }
        for (param, value) in self.params.iter().zip(args.iter()) {
            param.validate(value)?;
        }
        Ok(())
    }

    /// Whether the command name, category or summary contains every word of `query`.
    pub fn matches(&self, query: &str) -> bool {
        let haystack = format!("{} {} {}", self.name, self.category, self.summary).to_lowercase();
        query
            .split_whitespace()
            .all(|word| haystack.contains(&word.to_lowercase()))
    }
}

/// Finds the catalog entry for the first word of a command line.
pub fn find<'a>(catalog: &'a [GmCommand], line: &str) -> Option<&'a GmCommand> {
    let word = line.split_whitespace().next()?;
    catalog.iter().find(|c| c.name.eq_ignore_ascii_case(word))
}

/// Splits `cmd1; cmd2` into separate commands.
pub fn split_macro(text: &str) -> Vec<String> {
    text.split(';')
        .map(str::trim)
        .filter(|command| !command.is_empty())
        .map(str::to_string)
        .collect()
}

/// A pinned command or macro.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pin {
    pub label: String,
    pub commands: Vec<String>,
}

impl Pin {
    /// A pin labelled after its first command.
    pub fn from_text(text: &str) -> Option<Self> {
        let commands = split_macro(text);
        let first = commands.first()?;
        let label = if commands.len() > 1 {
            format!("{first} (+{})", commands.len() - 1)
        } else {
            first.clone()
        };
        Some(Self { label, commands })
    }
}

/// Reads pins; a missing file yields none.
pub fn load_pins(path: &Path) -> io::Result<Vec<Pin>> {
    match fs::read(path) {
        Ok(raw) => serde_json::from_slice(&raw).map_err(io::Error::from),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(e) => Err(e),
    }
}

/// Replaces the pin file only after the full JSON is written.
pub fn save_pins(path: &Path, pins: &[Pin]) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let temporary = path.with_extension("tmp");
    fs::write(&temporary, serde_json::to_vec_pretty(pins)?)?;
    fs::rename(temporary, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item() -> GmCommand {
        GmCommand::new("!item", "Items", "Grant an item", Delivery::Remote)
            .param(GmParam::integer("item_id", "", 1, 999_999, "6552"))
            .param(GmParam::integer("amount", "", 1, 9999, "1").optional())
    }

    #[test]
    fn compose_fills_defaults_and_clamps() {
        let command = item();
        assert_eq!(command.usage(), "!item <item_id> [amount]");
        assert_eq!(command.compose(&[]), "!item 6552");
        assert_eq!(
            command.compose(&["7".into(), "123456".into()]),
            "!item 7 9999"
        );
        assert_eq!(command.compose(&["x8".into()]), "!item 8");
    }

    #[test]
    fn search_and_lookup() {
        let catalog = [item()];
        assert!(catalog[0].matches("grant ITEM"));
        assert!(!catalog[0].matches("gold"));
        assert_eq!(
            find(&catalog, "!ITEM 5").map(|c| c.name.as_str()),
            Some("!item")
        );
    }

    #[test]
    fn macros_and_pins_round_trip() {
        assert_eq!(split_macro(" !gold 1 ;; !item 5 "), ["!gold 1", "!item 5"]);
        let pin = Pin::from_text("!gold 1; !item 5").unwrap();
        assert_eq!(pin.label, "!gold 1 (+1)");
        assert!(Pin::from_text(" ; ").is_none());
        let path =
            std::env::temp_dir().join(format!("emu-launcher-pins-{}.json", std::process::id()));
        assert!(load_pins(&path).unwrap().is_empty());
        save_pins(&path, std::slice::from_ref(&pin)).unwrap();
        assert_eq!(load_pins(&path).unwrap(), [pin]);
        fs::remove_file(path).unwrap();
    }

    #[test]
    fn validates_typed_params_choices_floats_and_separators() {
        let cmd = GmCommand::new("/item", "Items", "Grant an item", Delivery::Remote)
            .separator(",")
            .param(GmParam::integer("id", "Item ID", 1, 999_999, "1001"))
            .param(GmParam::integer("count", "Stack count", 1, 999, "1").optional());
        assert_eq!(cmd.usage(), "/item <id>,[count]");
        assert_eq!(cmd.compose(&["42".into(), "5".into()]), "/item 42,5");
        assert!(cmd.validate("/item 42,5").is_ok());
        assert!(cmd.validate("/item 42").is_ok());
        assert!(cmd.validate("/item 0,5").is_err());
        assert!(cmd.validate("/item 42,1000").is_err());
        assert!(cmd.validate("/item").is_err());

        let toggle = GmCommand::new("/god", "Combat", "Toggle invulnerability", Delivery::Remote)
            .param(GmParam::choice("mode", "", ["on", "off"], "on"));
        assert!(toggle.validate("/god on").is_ok());
        assert!(toggle.validate("/god OFF").is_ok());
        assert!(toggle.validate("/god maybe").is_err());

        let speed = GmCommand::new("/speed", "Movement", "Set speed", Delivery::Remote)
            .param(GmParam::float("mult", "", 0.5, 5.0, "1.0"));
        assert!(speed.validate("/speed 2.5").is_ok());
        assert!(speed.validate("/speed 9.0").is_err());
    }
}
