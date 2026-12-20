//! The reference implementation of md-mesh Level 0 (`docs/spec.md` §3):
//! finding a note's mesh, the names in it, its links, headings and front
//! matter. `tests/cases.rs` runs every case in `fixtures/cases.json`.

pub mod frontmatter;
pub mod headings;
pub mod links;
mod tree;
pub mod mesh;

/// The Markdown parser md-mesh uses, so a client can share its trees.
pub use markdown;

pub use links::{Kind, Link, Resolved};
pub use tree::parse;
pub use mesh::{Clashes, Limits, Mesh};
