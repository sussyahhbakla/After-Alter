//! For whatever keeps pictures it loaded into the interface.

use std::sync::{Arc, Weak};

use egui::epaint::{mutex::RwLock, textures::TextureManager};

/// The context the pictures somebody keeps ([`egui::TextureHandle`]) were loaded into. BAE goes
/// on with another one when it lost the graphics card: there their numbers are those of other
/// pictures, or of none.
#[derive(Debug, Default)]
pub struct LoadedInto(Option<Weak<RwLock<TextureManager>>>);

impl LoadedInto {
    /// Whether it was another one than `ctx`: what is kept has to be loaded again. From now on
    /// it is `ctx`.
    pub fn another(&mut self, ctx: &egui::Context) -> bool {
        let now = Arc::downgrade(&ctx.tex_manager());
        let before = self.0.replace(now.clone());
        before.is_some_and(|before| !before.ptr_eq(&now))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn another_context_is_noticed_once() {
        let mut loaded = LoadedInto::default();
        let (first, second) = (egui::Context::default(), egui::Context::default());
        assert!(!loaded.another(&first), "there is nothing yet");
        assert!(!loaded.another(&first.clone()));
        drop(first);
        assert!(loaded.another(&second));
        assert!(!loaded.another(&second));
    }
}
