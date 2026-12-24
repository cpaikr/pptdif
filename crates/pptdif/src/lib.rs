//! `pptdif`: reading and content-aligned comparison of PowerPoint
//! presentations.
//!
//! The library owns every presentation rule and has no process I/O; the
//! `pptdif-cli` crate adapts it to the process contract. See
//! `ARCHITECTURE.md` for the module map and `PLAN.md` for the milestones.

mod animation;
mod chart;
pub mod diff;
pub mod html;
mod inherit;
pub mod model;
mod node;
pub mod reader;
pub mod views;

pub use dif_core::{Error, ErrorCode};
pub use reader::{Limits, read_bytes, read_bytes_with, read_path, read_path_with};
