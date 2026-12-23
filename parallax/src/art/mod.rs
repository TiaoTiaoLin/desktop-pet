//! Mochi's drawings, from the same SVG and the same CSS files as the web
//! version: the looks and the animations have one source.

mod css;
mod geom;
pub use geom::clip_fill;
mod scene;
mod view;

pub use css::{Sheet, Vars};
pub use scene::{Scene, escape};
pub use view::{Art, FpsClock, reduced_motion};
