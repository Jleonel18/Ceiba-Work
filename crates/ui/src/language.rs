//! The language of the interface (E13-5, D35): which one is chosen, never
//! its words, which the views put (D34).

/// A language the interface is written in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Language {
    /// The default of the product.
    #[default]
    Spanish,
    English,
}

impl Language {
    /// The language to start with: the one this browser remembers, else
    /// the first of the browser's preferred languages (`navigator.languages`,
    /// in order) that is Spanish or English, else Spanish.
    pub fn choose<T: AsRef<str>>(remembered: Option<Self>, preferred: &[T]) -> Self {
        // TODO(E13-5): not implemented yet; the scenarios fail until it is.
        let _ = (remembered, preferred);
        Self::Spanish
    }
}
