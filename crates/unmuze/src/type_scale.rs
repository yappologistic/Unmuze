//! Material's type scale (<https://m3.material.io/styles/typography/type-scale-tokens>) for the
//! font of this window.
//!
//! Material's letter spacing is made for Roboto. Google Sans Flex needs none in text, a little less
//! in large sizes, and only the smallest take some air.

use rune::TextStyle;
use rusty_glass::material3::type_scale as material;

/// `style` with its letters `share` of its size apart.
const fn spaced(style: TextStyle, share: f32) -> TextStyle {
    style.tracking(style.size * share)
}

/// The sizes of this window, for everything that is read while one works: one heading on a page,
/// text, a quieter second line, and what only has to be found.
pub(crate) const TITLE: TextStyle = spaced(TextStyle::new(20.0, 600.0).lh(28.0), -0.01);
pub(crate) const SECTION: TextStyle = TextStyle::new(14.0, 600.0).lh(20.0);
pub(crate) const LABEL: TextStyle = TextStyle::new(14.0, 500.0).lh(20.0);
pub(crate) const TEXT: TextStyle = TextStyle::new(14.0, 400.0).lh(20.0);
pub(crate) const SECOND: TextStyle = TextStyle::new(13.0, 400.0).lh(18.0);
pub(crate) const META: TextStyle = spaced(TextStyle::new(12.0, 400.0).lh(16.0), 0.008);

/// The font of figures: each is as wide as any other, so that they stand below each other and
/// stay in their place while they change.
pub(crate) fn figures(font: TextStyle) -> TextStyle {
    font.features("'tnum' 1")
}

macro_rules! scale {
    ($($name:ident $share:literal;)+) => {
        $(pub(crate) const $name: TextStyle = spaced(material::$name, $share);)+
    };
}

scale! {
    BODY_LARGE 0.0;
    BODY_MEDIUM 0.0;
    BODY_SMALL 0.008;
    LABEL_LARGE 0.0;
    LABEL_MEDIUM 0.01;
    LABEL_SMALL 0.014;
}
