//! Shared application types and behavior.

pub mod contract;

/// Confirms the core crate is linked into a workspace application.
#[must_use]
pub const fn workspace_ready() -> bool {
    true
}
