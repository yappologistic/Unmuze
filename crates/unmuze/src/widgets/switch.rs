//! On or off.

use rune::{El, IntoPressHandler};

use super::RING;
use crate::theme::Look;

/// The switch and the round handle in it. Material's own is made for a finger and stands higher
/// than the other controls of a row.
const TRACK: [f32; 2] = [36.0, 20.0];
const HANDLE: f32 = 14.0;

/// A switch that says `label`.
pub(crate) fn switch<M>(
    look: &Look,
    key: &str,
    label: &str,
    on: bool,
    press: impl IntoPressHandler<M>,
) -> El {
    let scheme = &look.scheme;
    let [width, height] = TRACK;
    let inset = (height - HANDLE) * 0.5;
    let (track, handle, left) = if on {
        (scheme.primary, scheme.on_primary, width - HANDLE - inset)
    } else {
        (scheme.outline, look.sheet(), inset)
    };
    let face = rune::el()
        .size(width, height)
        .radius(height * 0.5)
        .fill(track)
        .motion(look.motion.fast_effects)
        .focus_ring_for(key, RING[0], RING[1], scheme.primary)
        .child(
            rune::el()
                .absolute(left, inset)
                .size(HANDLE, HANDLE)
                .radius(HANDLE * 0.5)
                .fill(handle)
                .frame_motion(look.motion.fast_spatial),
        );
    // It answers around itself, as high as the other controls.
    let switch = rune::row()
        .key(key)
        .h(look.control())
        .items_center()
        .shrink_by(0.0)
        .role("switch")
        .label(label)
        .checked(on)
        .focusable(true)
        .press_on_return()
        .no_focus_ring()
        .press_group()
        .on_press(press)
        .child(face);
    if look.env.reduced_motion {
        switch.instant_changes()
    } else {
        switch
    }
}
