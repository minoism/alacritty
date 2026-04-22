//! Serializable snapshot of a [`Term`]'s private state, plus the inverse
//! reconstruction path.
//!
//! The types defined here bridge the gap between alacritty's internal state
//! model and foreign consumers (for example, an out-of-process session
//! multiplexer) that want to preserve a live `Term` across a serialization
//! boundary. Types from `vte::ansi` that lack serde derives upstream are
//! re-encoded as primitives so the whole `Snapshot` struct serializes under
//! the same feature gate as the rest of the crate's serde surface.
//!
//! [`Term`]: crate::term::Term

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

use crate::grid::Grid;
use crate::index::Line;
use crate::term::cell::Cell;
use crate::vte::ansi::{CharsetIndex, CursorShape, CursorStyle, KeyboardModes, Rgb};

/// Captured cursor style, encoded without relying on serde derives we do not
/// control upstream.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct CursorStyleSnapshot {
    /// Ordinal of [`CursorShape`]; see [`encode_cursor_shape`].
    pub shape: u8,
    pub blinking: bool,
}

impl From<CursorStyle> for CursorStyleSnapshot {
    fn from(style: CursorStyle) -> Self {
        Self { shape: encode_cursor_shape(style.shape), blinking: style.blinking }
    }
}

impl From<CursorStyleSnapshot> for CursorStyle {
    fn from(snapshot: CursorStyleSnapshot) -> Self {
        Self { shape: decode_cursor_shape(snapshot.shape), blinking: snapshot.blinking }
    }
}

pub fn encode_cursor_shape(shape: CursorShape) -> u8 {
    match shape {
        CursorShape::Block => 0,
        CursorShape::Underline => 1,
        CursorShape::Beam => 2,
        CursorShape::HollowBlock => 3,
        CursorShape::Hidden => 4,
    }
}

pub fn decode_cursor_shape(raw: u8) -> CursorShape {
    match raw {
        1 => CursorShape::Underline,
        2 => CursorShape::Beam,
        3 => CursorShape::HollowBlock,
        4 => CursorShape::Hidden,
        _ => CursorShape::Block,
    }
}

pub fn encode_charset_index(index: CharsetIndex) -> u8 {
    match index {
        CharsetIndex::G0 => 0,
        CharsetIndex::G1 => 1,
        CharsetIndex::G2 => 2,
        CharsetIndex::G3 => 3,
    }
}

pub fn decode_charset_index(raw: u8) -> CharsetIndex {
    match raw {
        1 => CharsetIndex::G1,
        2 => CharsetIndex::G2,
        3 => CharsetIndex::G3,
        _ => CharsetIndex::G0,
    }
}

/// Full snapshot of a [`Term`]'s state that affects rendering or subsequent
/// parser behavior. Deliberately excludes UI-local state (focus, vi-mode
/// cursor, selection) and regenerable state (damage tracking).
///
/// Applying [`Term::restore_from_snapshot`] to a `Snapshot` produced by
/// [`Term::snapshot`] must yield a `Term` whose subsequent byte-stream
/// processing is observationally indistinguishable from the original.
///
/// [`Term`]: crate::term::Term
/// [`Term::snapshot`]: crate::term::Term::snapshot
/// [`Term::restore_from_snapshot`]: crate::term::Term::restore_from_snapshot
#[derive(Clone, Debug)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct Snapshot {
    pub columns: usize,
    pub screen_lines: usize,
    /// Always the primary-buffer grid, regardless of which buffer is
    /// currently active. Pairs with [`Self::alternate_grid`] so the snapshot
    /// carries both buffers and the consumer can restore the full alt-screen
    /// toggle state.
    pub primary_grid: Grid<Cell>,
    pub alternate_grid: Grid<Cell>,
    /// Whether the alternate buffer is the currently drawn buffer. When
    /// `true`, `alternate_grid` is the active grid and `primary_grid` is the
    /// inactive grid.
    pub alt_screen_active: bool,
    /// Raw [`crate::term::TermMode`] bits. Bitflags types lack serde derives
    /// at the declaration site and the `bitflags/serde` feature only enables
    /// the ability to derive, so primitives are used on the wire.
    pub mode_bits: u32,
    /// Ordinal of [`CharsetIndex`].
    pub active_charset: u8,
    pub tabs: Vec<bool>,
    pub scroll_region_start: i32,
    pub scroll_region_end: i32,
    /// Modified terminal colors. Fixed length of [`crate::term::color::COUNT`].
    pub colors: Vec<Option<Rgb>>,
    pub cursor_style: Option<CursorStyleSnapshot>,
    pub title: Option<String>,
    pub title_stack: Vec<Option<String>>,
    /// [`KeyboardModes`] is a `u8` bitflags without a serde derive at its
    /// declaration site; encode the raw bits and reconstruct via
    /// [`KeyboardModes::from_bits_retain`] on restore.
    pub keyboard_mode_stack: Vec<u8>,
    pub inactive_keyboard_mode_stack: Vec<u8>,
}

impl Snapshot {
    /// Dimensions of the captured screen. Does not include scrollback.
    pub fn dimensions(&self) -> (usize, usize) {
        (self.screen_lines, self.columns)
    }

    /// Returns the currently-drawn grid.
    pub fn active_grid(&self) -> &Grid<Cell> {
        if self.alt_screen_active { &self.alternate_grid } else { &self.primary_grid }
    }

    pub fn keyboard_mode_stack_decoded(&self) -> Vec<KeyboardModes> {
        self.keyboard_mode_stack.iter().copied().map(KeyboardModes::from_bits_retain).collect()
    }

    pub fn inactive_keyboard_mode_stack_decoded(&self) -> Vec<KeyboardModes> {
        self.inactive_keyboard_mode_stack
            .iter()
            .copied()
            .map(KeyboardModes::from_bits_retain)
            .collect()
    }

    pub fn scroll_region(&self) -> std::ops::Range<Line> {
        Line(self.scroll_region_start)..Line(self.scroll_region_end)
    }
}
