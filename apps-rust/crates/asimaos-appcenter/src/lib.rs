//! Asima App Center's software engine for Cosmic (D56, D87): the shared library behind Asima App
//! Center and Asima Setup.

pub mod actions;
pub mod devtools;
pub mod engine;
pub mod jobs;
pub mod net;
pub mod snapd;
pub mod sysbus;
pub mod types;
pub mod worker;

pub use engine::Engine;
pub use types::*;

/// A message for people from a service error.
pub fn service_error_text(s: &str) -> String {
    let lower = s.to_lowercase();
    if lower.contains("accessdenied")
        || lower.contains("not authorized")
        || lower.contains("permission")
    {
        "Not changed: permission wasn't given.".to_string()
    } else {
        s.to_string()
    }
}
