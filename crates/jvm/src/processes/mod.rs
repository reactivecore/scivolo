//! A run split over processes, each writing the output of one group of the files and typing the
//! others with their bodies left out (ADR 0158).

mod children;
mod group;
mod messages;
mod parent;
mod talk;

pub use children::{count, fan_out};
pub use group::Group;
pub use messages::print;
