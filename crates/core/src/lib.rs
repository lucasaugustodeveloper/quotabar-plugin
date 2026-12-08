//! Shared application types and behavior will be introduced in T03 and later tasks.

/// Confirms the core crate is linked into a workspace application.
#[must_use]
pub const fn workspace_ready() -> bool {
    true
}
