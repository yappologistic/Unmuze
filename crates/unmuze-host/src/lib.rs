//! What only the window's side may do: the network, signatures and the operating system.
//!
//! Every error here is a sentence for the person in front of the screen.

pub mod net;
pub mod sign;
pub mod system;
pub mod update;

use std::fmt::Write as _;

/// A short name for something long, such as an address.
pub fn sha256(bytes: &[u8]) -> [u8; 32] {
    let mut sum = [0; 32];
    sum.copy_from_slice(ring::digest::digest(&ring::digest::SHA256, bytes).as_ref());
    sum
}

/// Lower-case hex.
pub(crate) fn hex(bytes: &[u8]) -> String {
    bytes
        .iter()
        .fold(String::with_capacity(bytes.len() * 2), |mut text, byte| {
            // Writing to a string cannot fail.
            let _ = write!(text, "{byte:02x}");
            text
        })
}
