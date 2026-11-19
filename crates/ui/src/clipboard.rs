//! The `Clipboard` port: copying a code to share it (E1-6, E1-8, E3-5).

/// The system clipboard. Copying may fail (no permission, an old browser):
/// then the person copies the code by hand from the screen.
#[allow(async_fn_in_trait)]
pub trait Clipboard {
    /// Whether the text reached the clipboard.
    async fn copy(&self, text: &str) -> bool;
}
