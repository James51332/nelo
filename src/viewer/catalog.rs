//! A source is a playback generator, which can be refreshed.

use crate::scene::Playback;

/// A catalog of playbacks.
pub trait Catalog {
    fn names(&self) -> Vec<String>;

    fn playback(&mut self, name: &String) -> Option<Playback>;

    /// Whether the current playback must be regenerated. When this returns
    /// true the viewer drops its current playback before calling `playback`.
    fn stale(&self) -> bool {
        false
    }
}
