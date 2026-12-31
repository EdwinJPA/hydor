//! Neutral model and pure logic of Hydor.
//!
//! Nothing in this crate reads the disk, runs processes or uses the network.

pub mod blocks;
pub mod diagnostic;
pub mod document;
mod entries;
pub mod git;
pub mod id;
pub mod interpolate;
pub mod ir;
pub mod json;
pub mod lock;
pub mod manifest;
pub mod pack;
pub mod profile;
pub mod reconcile;
pub mod select;
pub mod state;
pub mod target;
pub mod trust;
pub mod validate;
