//! Shared Squash archive validation and build metadata.

pub mod nap;
pub mod zip;

/// The version of this build: the release it was built for (`0.1.1`, `dev7`;
/// the release workflow sets SQUASH_RELEASE), else the version of the crate.
pub fn version() -> &'static str {
    match option_env!("SQUASH_RELEASE") {
        Some(v) if !v.is_empty() => v.strip_prefix('v').unwrap_or(v),
        _ => env!("CARGO_PKG_VERSION"),
    }
}
