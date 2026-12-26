//! Environment variables that a project defines for its commands.

use std::{
    collections::BTreeMap,
    env::var_os,
    ffi::OsString,
    io::{Error, ErrorKind, Result},
};

/// Mark around the name of a variable of the user inside a value, as in `%PATH%`.
const MARK: char = '%';

/// Variables by name. The values keep their references to variables of the user, so that
/// the approval shows which ones are exposed.
#[derive(Clone, Default)]
pub struct Variables {
    /// Values by name, in uppercase because Windows does not distinguish the case.
    values: BTreeMap<String, String>,
}

impl Variables {
    /// Checks the variables of a configuration file.
    ///
    /// Control characters are rejected: a null one would end the variable early, and a new
    /// line could imitate another permission in the approval.
    pub fn new(values: BTreeMap<String, String>) -> Result<Self> {
        for (name, value) in &values {
            if name.is_empty() || name.contains('=') || name.contains(char::is_control) {
                return Err(Self::invalid(name, "the name is not valid"));
            }
            if value.contains(char::is_control) {
                return Err(Self::invalid(name, "the value has control characters"));
            }
            if value.matches(MARK).count() % 2 != 0 {
                return Err(Self::invalid(
                    name,
                    "a '%' is not closed; write '%%' for one",
                ));
            }
        }
        Ok(Self {
            values: values
                .into_iter()
                .map(|(name, value): (String, String)| (name.to_uppercase(), value))
                .collect(),
        })
    }

    /// Returns whether there are no variables.
    pub fn is_empty(&self) -> bool {
        self.values.is_empty()
    }

    /// Returns the names, separated by commas.
    pub fn names(&self) -> String {
        let names: Vec<&str> = self.values.keys().map(String::as_str).collect();
        names.join(", ")
    }

    /// Describes each variable without replacing its references.
    pub fn describe(&self) -> Vec<String> {
        self.values
            .iter()
            .map(|(name, value): (&String, &String)| format!("{name}={value}"))
            .collect()
    }

    /// Returns the final values, with the references replaced.
    pub fn expand(&self) -> Result<BTreeMap<String, OsString>> {
        self.values
            .iter()
            .map(|(name, value): (&String, &String)| {
                Self::replace(name, value).map(|value: OsString| (name.clone(), value))
            })
            .collect()
    }

    /// Replaces the references of a value. The marks are paired, so every second part is a
    /// name, and an empty one is an escaped mark.
    fn replace(name: &str, value: &str) -> Result<OsString> {
        let mut result: OsString = OsString::new();
        for (index, part) in value.split(MARK).enumerate() {
            if index % 2 == 0 {
                result.push(part);
            } else if part.is_empty() {
                result.push(MARK.to_string());
            } else {
                let found: OsString = var_os(part)
                    .ok_or_else(|| Self::invalid(name, &format!("%{part}% is not defined")))?;
                result.push(found);
            }
        }
        Ok(result)
    }

    /// Builds the error for a variable that cannot be used.
    fn invalid(name: &str, problem: &str) -> Error {
        Error::new(
            ErrorKind::InvalidData,
            format!("environment variable {name:?}: {problem}"),
        )
    }
}
