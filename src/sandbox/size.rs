//! Dimensions of a terminal.

/// Number of character cells of a terminal.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Size {
    /// Width in cells.
    pub columns: u16,
    /// Height in cells.
    pub rows: u16,
}
