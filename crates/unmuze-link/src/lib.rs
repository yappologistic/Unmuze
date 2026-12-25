//! The line between the window and the core.
//!
//! [`Core`] is the child process, [`State`] what it last said, [`protocol`] the words they use.

mod core;
pub mod protocol;
mod state;

pub use self::core::{Core, Death, Output, core_name, find_core};
pub use self::state::State;
