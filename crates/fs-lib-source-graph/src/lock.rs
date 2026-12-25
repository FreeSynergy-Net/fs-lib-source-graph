//! Pattern: Parser – one `Cargo.lock` as the resolved versions it names; every text cleaned, every count limited.

use std::collections::BTreeMap;

use toml::Table;

use crate::limits::{Limits, Refused};
use crate::text::{clean, is_crate_name};

/// The resolved versions of a lock file: package name -> every version the lock holds, each once, sorted as text. Several
/// versions of one name stay several (nothing is guessed); the `source` of a package is not read.
pub(crate) type Locked = BTreeMap<String, Vec<String>>;

/// Read the `[[package]]` tables of a `Cargo.lock`.
///
/// A package without a plain crate name or without a version text is dropped (a lock file is data written by cargo, not
/// by the project, but a project may ship any file under that name).
///
/// # Errors
/// [`Refused::InputTooLarge`], [`Refused::NotALock`] (the bytes are not TOML or `package` is not a list of tables) and
/// [`Refused::TooMany`] (more packages than the limit).
pub(crate) fn parse(path: &str, bytes: &[u8], limits: &Limits) -> Result<Locked, Refused> {
    if bytes.len() > limits.lock_bytes {
        return Err(Refused::InputTooLarge {
            path: clean(path, limits.text_bytes),
            size: bytes.len(),
            limit: limits.lock_bytes,
        });
    }
    let bad = |reason: String| Refused::NotALock {
        path: clean(path, limits.text_bytes),
        reason: clean(&reason, limits.text_bytes),
    };
    let text = std::str::from_utf8(bytes).map_err(|e| bad(e.to_string()))?;
    let table: Table = text
        .parse()
        .map_err(|e: toml::de::Error| bad(e.to_string()))?;
    let Some(packages) = table.get("package") else {
        return Ok(Locked::new());
    };
    let list = packages
        .as_array()
        .ok_or_else(|| bad("`package` is not a list".to_owned()))?;
    if list.len() > limits.lock_packages {
        return Err(Refused::TooMany {
            what: "lock packages",
            limit: limits.lock_packages,
        });
    }
    let mut locked = Locked::new();
    for entry in list {
        let Some(entry) = entry.as_table() else {
            return Err(bad("a `package` entry is not a table".to_owned()));
        };
        let (Some(name), Some(version)) = (
            entry.get("name").and_then(toml::Value::as_str),
            entry.get("version").and_then(toml::Value::as_str),
        ) else {
            continue;
        };
        if !is_crate_name(name) {
            continue;
        }
        let versions = locked.entry(name.to_owned()).or_default();
        let version = clean(version, limits.text_bytes);
        if let Err(at) = versions.binary_search(&version) {
            versions.insert(at, version);
        }
    }
    Ok(locked)
}
