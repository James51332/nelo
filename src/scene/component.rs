//! A collection of components which are used by the renderers.

pub mod axes;
pub mod latex;
pub mod spline;
pub mod text;
pub mod transform;

pub use spline::{Arrow, Spline};
pub use transform::{Step, Transform, Transformable};

use crate::scene::{Color, EntityRef, Scene};
use crate::timeline::{Along, Path, Timeline, TimelineAlong};
use std::f32::consts::PI;

// ----- Label -----

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Label {
    Char(char),
    Line,
    Rect,
    Path,
    Name(String),
}

impl From<char> for Label {
    fn from(c: char) -> Self {
        Self::Char(c)
    }
}

impl From<String> for Label {
    fn from(value: String) -> Self {
        Self::Name(value)
    }
}

impl From<&str> for Label {
    fn from(value: &str) -> Self {
        Self::Name(value.to_string())
    }
}

// ----- Circle -----

/// A circle has no attached data. It has a radius of 1 but can
/// be scaled using a transform.
pub struct Circle;

impl Scene {
    /// Returns an `EntityRef` with a solid dot attached.
    pub fn dot(&mut self) -> EntityRef<'_> {
        self.create().attach(Circle).attach(Fill::solid())
    }

    /// Returns an `EntityRef` with circle geometry attached. The default
    /// circle is at the world origin with a radius of one and white fill.
    pub fn circle(&mut self) -> EntityRef<'_> {
        self.create()
            .attach(Circle)
            .attach(Fill::default())
            .attach(Stroke::default())
    }

    /// Returns an `EntityRef` with a square attached.
    pub fn square(&mut self) -> EntityRef<'_> {
        self.spline(Path::square()).attach(Fill::default())
    }

    /// Returns an `EntityRef` with a square attached.
    pub fn triangle(&mut self) -> EntityRef<'_> {
        self.spline(Path::triangle()).attach(Fill::default())
    }

    /// Returns an `EntityRef` with a star attached.
    pub fn star(&mut self) -> EntityRef<'_> {
        self.spline(Path::star(5, None).rotate(PI / 2.0))
            .attach(Fill::default())
    }
}

// ----- Fill -----

/// A fill is a color over time.
pub struct Fill {
    pub color: Timeline<Color>,
}

impl Fill {
    /// Constructs a new fill with the specified color.
    pub fn new(color: impl Into<Timeline<Color>>) -> Self {
        Self {
            color: color.into(),
        }
    }

    pub fn solid() -> Self {
        Self {
            color: Color::WHITE.into(),
        }
    }
}

impl Default for Fill {
    fn default() -> Self {
        Self {
            color: Color::WHITE.with_alpha(0.5).into(),
        }
    }
}

// ----- Stroke -----

#[derive(Clone)]
pub struct Stroke {
    pub color: Timeline<Along<Color>>,
    pub weight: Timeline<Along<f32>>,

    /// Fraction of the spline, from `start_alpha` to `end_alpha`, that the stroke draws.
    pub trace: Timeline<f32>,
}

impl Stroke {
    pub fn new<T, U>(color: T, weight: U) -> Self
    where
        T: Into<TimelineAlong<Color>>,
        U: Into<TimelineAlong<f32>>,
    {
        Self {
            color: color.into().inner(),
            weight: weight.into().inner(),
            trace: 1.0.into(),
        }
    }

    pub fn color<T>(color: T) -> Self
    where
        T: Into<TimelineAlong<Color>>,
    {
        Self {
            color: color.into().inner(),
            ..Stroke::default()
        }
    }

    pub fn weight<T>(weight: T) -> Self
    where
        T: Into<TimelineAlong<f32>>,
    {
        Self {
            weight: weight.into().inner(),
            ..Stroke::default()
        }
    }
}

impl Default for Stroke {
    fn default() -> Self {
        Self {
            weight: Timeline::constant(0.025).along().into(),
            color: Timeline::constant(Color::WHITE).along().into(),
            trace: 1.0.into(),
        }
    }
}

// ----- Visibility -----

/// Struct that renderers can opt into. Commonly animated by story
/// system to introduce an object.
pub struct Visibility {
    /// Ranges from zero to one based on how visible the object is.
    pub amount: Timeline<f32>,

    /// Z_index is the depth of an object. Higher z_index means higher view
    /// priority.
    pub z_index: Timeline<f32>,
}

impl Default for Visibility {
    fn default() -> Self {
        Self {
            amount: 1.0.into(),
            z_index: 0.0.into(),
        }
    }
}

// ----- Glyph -----

/// A collection of contours
pub struct Glyph {
    pub contours: Vec<Spline>,
}
