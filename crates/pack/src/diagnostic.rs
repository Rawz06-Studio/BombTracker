//! Errors and warnings about a pack, with the place they come from
//! (docs/05-format-packs.md §9).

use std::fmt;

/// A place in a pack file. Lines and columns start at 1.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Position {
    pub file: String,
    pub line: u32,
    pub column: u32,
}

impl fmt::Display for Position {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}:{}:{}", self.file, self.line, self.column)
    }
}

/// An error stops the pack from loading; a warning does not.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity {
    Error,
    Warning,
}

/// One problem found in a pack.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    pub severity: Severity,
    /// Where the problem is: a position in a file, or a whole file.
    pub location: Location,
    pub message: String,
}

/// Where a diagnostic points.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Location {
    At(Position),
    File(String),
}

impl Diagnostic {
    pub fn error(position: Position, message: String) -> Diagnostic {
        Diagnostic {
            severity: Severity::Error,
            location: Location::At(position),
            message,
        }
    }

    pub fn file_error(file: String, message: String) -> Diagnostic {
        Diagnostic {
            severity: Severity::Error,
            location: Location::File(file),
            message,
        }
    }

    pub fn file_warning(file: String, message: String) -> Diagnostic {
        Diagnostic {
            severity: Severity::Warning,
            location: Location::File(file),
            message,
        }
    }
}

impl fmt::Display for Diagnostic {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let label: &str = match self.severity {
            Severity::Error => "error",
            Severity::Warning => "warning",
        };
        match &self.location {
            Location::At(position) => {
                write!(formatter, "{label}: {}\n  --> {position}", self.message)
            }
            Location::File(file) => write!(formatter, "{label}: {}\n  --> {file}", self.message),
        }
    }
}

/// The problems found so far. Reading goes on after an error, so that the
/// author sees every problem at once, not only the first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostics(Vec<Diagnostic>);

impl Diagnostics {
    pub fn new() -> Diagnostics {
        Diagnostics(Vec::new())
    }

    pub fn push(&mut self, diagnostic: Diagnostic) {
        self.0.push(diagnostic);
    }

    pub fn error(&mut self, position: &Position, message: String) {
        self.0.push(Diagnostic::error(position.clone(), message));
    }

    pub fn has_errors(&self) -> bool {
        self.0
            .iter()
            .any(|diagnostic| diagnostic.severity == Severity::Error)
    }

    pub fn into_vec(self) -> Vec<Diagnostic> {
        self.0
    }

    pub fn as_slice(&self) -> &[Diagnostic] {
        &self.0
    }
}
