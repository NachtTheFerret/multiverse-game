//! Loads and checks the content files: TOML written by hand, where rows name each other.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::Deserialize;
use thiserror::Error;

pub mod compile;
pub mod files;
pub mod galaxy;
pub mod world;

use files::File;

/// Why the content was refused.
#[derive(Debug, Error)]
pub enum ContentError {
    /// A file or the folder could not be read.
    #[error("cannot read {path}: {source}")]
    Read {
        /// What was being read.
        path: PathBuf,
        /// Why.
        source: io::Error,
    },
    /// A file is not written as expected.
    #[error("{path}: {source}")]
    Format {
        /// The file.
        path: PathBuf,
        /// Where and why.
        source: Box<toml::de::Error>,
    },
    /// A row names something that no file defines.
    #[error("`{by}` names an unknown {table}: `{name}`")]
    Unknown {
        /// The row that names it.
        by: String,
        /// The table it was looked up in.
        table: &'static str,
        /// The name that was not found.
        name: String,
    },
    /// Systems or what goes between them written wrong.
    #[error("{0}")]
    Galaxy(String),
    /// A number of points too large to hold.
    #[error("`{0}`: this number is too large")]
    TooLarge(String),
    /// An action or a condition that does not say one thing.
    #[error("`{0}`: an action does one thing, and a condition tests one thing")]
    Unclear(String),
    /// The settings of the world are given twice.
    #[error("`[rules]` is written twice")]
    TwiceRules,
    /// A link that says how its push changes, not fully.
    #[error("link `{name}`: {reason}")]
    Wear {
        /// The link.
        name: String,
        /// What is wrong.
        reason: &'static str,
    },
    /// An entity that is not a group says what only a group says.
    #[error("entity `{0}`: only a group, with a `headcount`, has `parent` or `spread`")]
    NotAGroup(String),
    /// A tag goes with reserved access, and only with it.
    #[error("{0}: `pass_tag` goes with `access = \"reserved\"`, and only with it")]
    Access(String),
    /// A zone past the whole speed, or whose ring is inside out.
    #[error(
        "{0}: a zone keeps and risks 100 percent at most, starts no farther than it ends, and names an \\
             effect when it has a danger, only then"
    )]
    Zone(String),
    /// A segment of temperament not written as a whole number, or written twice.
    #[error("entity `{name}`: `{segment}` is not a segment, or is written twice")]
    Segment {
        /// The entity.
        name: String,
        /// What was written.
        segment: String,
    },
    /// Two entities of the files share a name.
    #[error("entity `{0}` is written twice")]
    TwiceEntity(String),
    /// An entity of the files takes a name that only a room has.
    #[error("entity `{0}`: ` / ` is kept for the names of rooms")]
    RoomName(String),
    /// The world refused an entity.
    #[error("entity `{name}`: {source}")]
    Entity {
        /// The entity.
        name: String,
        /// Why.
        source: sim::region::EntityError,
    },
    /// The catalogue does not hold together.
    #[error(transparent)]
    Catalog(#[from] sim::catalog::CatalogError),
}

/// What a world should hold to is written beside its content, in this file, which is not part
/// of it.
pub const OBJECTIVES_FILE: &str = "objectives.toml";

/// Reads every `.toml` file of a folder but the objectives, in the order of their names, as one
/// content.
pub fn read_folder(folder: &Path) -> Result<File, ContentError> {
    let failed = |path: &Path| {
        let path = path.to_owned();
        move |source| ContentError::Read { path, source }
    };
    let mut paths = Vec::new();
    for entry in fs::read_dir(folder).map_err(failed(folder))? {
        let path = entry.map_err(failed(folder))?.path();
        if path
            .extension()
            .is_some_and(|extension| extension == "toml")
            && !path.ends_with(OBJECTIVES_FILE)
        {
            paths.push(path);
        }
    }
    paths.sort();
    let mut content = File::default();
    for path in paths {
        let text = fs::read_to_string(&path).map_err(failed(&path))?;
        content.append(parse(&text).map_err(|source| ContentError::Format {
            path,
            source: Box::new(source),
        })?);
    }
    Ok(content)
}

/// Reads the text of one content file.
pub fn parse(text: &str) -> Result<File, toml::de::Error> {
    File::deserialize(toml::Deserializer::parse(text)?)
}
