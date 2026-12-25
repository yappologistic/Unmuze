//! Material's type scale (<https://m3.material.io/styles/typography/type-scale-tokens>) for the
//! font of this window.
//!
//! Material's letter spacing is made for Roboto. Inter stands wider by itself, so its text needs
//! none, its large sizes have to be drawn together, and only the smallest take some air.

use rune::TextStyle;
use rusty_glass::material3::type_scale as material;

/// `style` with its letters `share` of its size apart.
const fn spaced(style: TextStyle, share: f32) -> TextStyle {
    style.tracking(style.size * share)
}

macro_rules! scale {
    ($($name:ident $share:literal;)+) => {
        $(pub(crate) const $name: TextStyle = spaced(material::$name, $share);)+
    };
}

scale! {
    DISPLAY_SMALL_EMPHASIZED -0.03;
    HEADLINE_LARGE_EMPHASIZED -0.025;
    HEADLINE_SMALL -0.018;
    HEADLINE_SMALL_EMPHASIZED -0.018;
    TITLE_LARGE_EMPHASIZED -0.012;
    TITLE_LARGE -0.012;
    TITLE_MEDIUM_EMPHASIZED -0.006;
    TITLE_MEDIUM -0.006;
    TITLE_SMALL_EMPHASIZED 0.0;
    TITLE_SMALL 0.0;
    BODY_LARGE -0.004;
    BODY_MEDIUM 0.0;
    BODY_SMALL 0.004;
    LABEL_LARGE 0.0;
    LABEL_MEDIUM 0.01;
    LABEL_SMALL 0.014;
}
