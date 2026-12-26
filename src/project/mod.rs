//! Permissions that a project asks for in its configuration file.
//!
//! The file may come from a stranger, or be changed by a program that can modify the
//! project. So it is only a request: nothing applies until the user approves it.

mod approvals;
mod variables;

pub use variables::Variables;

use std::{
    collections::BTreeMap,
    env::current_dir,
    fs::{canonicalize, read_to_string},
    io::{Error, ErrorKind, Result},
    ops::Range,
    path::{Path, PathBuf},
};

use serde::Deserialize;
use toml::{de::Error as TomlError, from_str};

use approvals::Approvals;

/// Name of the configuration file.
pub const FILE: &str = "pangolin.toml";
/// Prefix of the full paths that Windows returns, which is confusing for the user.
const VERBATIM: &str = r"\\?\";

/// Content of the configuration file. Mistyped options are rejected instead of ignored.
#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Config {
    /// Whether internet connections are allowed.
    network: bool,
    /// Folder that the command can modify, relative to the file.
    workspace: Option<PathBuf>,
    /// Folders that the command can only read, relative to the file.
    read: Vec<PathBuf>,
    /// Name of the persistent profile.
    profile: Option<String>,
    /// Environment variables, whose values can refer to those of the user.
    env: BTreeMap<String, String>,
}

/// Permissions requested by a project, with the real location of every folder.
pub struct Project {
    /// Folder that contains the configuration file.
    folder: PathBuf,
    /// Whether internet connections are allowed.
    pub network: bool,
    /// Folder that the command can modify.
    pub workspace: Option<PathBuf>,
    /// Folders that the command can only read.
    pub read: Vec<PathBuf>,
    /// Name of the persistent profile.
    pub profile: Option<String>,
    /// Environment variables for the command.
    pub env: Variables,
}

impl Project {
    /// Reads the configuration of the current folder, or returns `None` if it has none.
    pub fn find() -> Result<Option<Self>> {
        let folder: PathBuf = Self::resolve(&current_dir()?)?;
        let text: String = match read_to_string(folder.join(FILE)) {
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(Error::new(error.kind(), format!("{FILE}: {error}"))),
            Ok(text) => text,
        };
        let config: Config = from_str(&text).map_err(|error: TomlError| {
            let start: usize = error.span().map_or(0, |span: Range<usize>| span.start);
            let line: usize = text
                .bytes()
                .take(start)
                .filter(|byte: &u8| *byte == b'\n')
                .count()
                + 1;
            Error::new(
                ErrorKind::InvalidData,
                visible(&format!("{FILE}, line {line}: {}", error.message())),
            )
        })?;
        let locate = |path: PathBuf| -> Result<PathBuf> { Self::resolve(&folder.join(path)) };
        Ok(Some(Self {
            network: config.network,
            workspace: config.workspace.map(locate).transpose()?,
            read: config
                .read
                .into_iter()
                .map(locate)
                .collect::<Result<Vec<PathBuf>>>()?,
            profile: config.profile,
            env: Variables::new(config.env).map_err(|error: Error| {
                Error::new(error.kind(), visible(&format!("{FILE}: {error}")))
            })?,
            folder,
        }))
    }

    /// Returns whether the user already accepted these permissions.
    pub fn is_approved(&self) -> Result<bool> {
        Ok(Approvals::load()?.contains(&self.folder, &self.permissions()))
    }

    /// Remembers that the user accepts these permissions.
    pub fn approve(&self) -> Result<()> {
        Approvals::load()?.insert(&self.folder, self.permissions())
    }

    /// Describes the permissions, one per line and safe to show in a terminal.
    pub fn describe(&self) -> Vec<String> {
        self.permissions().split('\n').map(visible).collect()
    }

    /// Describes the permissions. An approval is valid while this text does not change, so
    /// it also stops being valid if a folder is replaced by a link to another place.
    fn permissions(&self) -> String {
        let workspace: String = self
            .workspace
            .as_ref()
            .map_or("none".to_owned(), |path: &PathBuf| {
                path.display().to_string()
            });
        let mut lines: Vec<String> = vec![
            format!(
                "Network: {}",
                if self.network { "allowed" } else { "denied" }
            ),
            format!(
                "Profile: {}",
                self.profile.as_deref().unwrap_or("temporary")
            ),
            format!("Read and modify: {workspace}"),
            format!("Read-only folders: {}", self.read.len()),
        ];
        lines.extend(
            self.read
                .iter()
                .map(|path: &PathBuf| format!("  {}", path.display())),
        );
        if !self.env.is_empty() {
            lines.push("Environment variables:".to_owned());
            lines.extend(
                self.env
                    .describe()
                    .into_iter()
                    .map(|variable: String| format!("  {variable}")),
            );
        }
        lines.join("\n")
    }

    /// Returns the real location of a folder, following links.
    fn resolve(path: &Path) -> Result<PathBuf> {
        let full: PathBuf = canonicalize(path).map_err(|error: Error| {
            Error::new(
                error.kind(),
                visible(&format!("{}: {error}", path.display())),
            )
        })?;
        let short: Option<PathBuf> = full
            .to_str()
            .and_then(|text: &str| text.strip_prefix(VERBATIM))
            .filter(|text: &&str| !text.starts_with("UNC"))
            .map(PathBuf::from);
        Ok(short.unwrap_or(full))
    }
}

/// Replaces the characters that could disguise a text in the terminal: control ones,
/// invisible ones and those that change the direction of the writing.
fn visible(text: &str) -> String {
    text.chars()
        .map(|character: char| match character {
            '\u{200B}'..='\u{200F}' | '\u{2028}'..='\u{202E}' | '\u{2060}'..='\u{2069}' => {
                '\u{FFFD}'
            }
            _ if character.is_control() => '\u{FFFD}',
            _ => character,
        })
        .collect()
}
