use crate::model::ChoiceSource;
use crate::visual_diff::{load_choice_image, open_image_guessing_format};
use rune::Pixels;
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::Path;

pub struct TextureCache {
    pixels: RefCell<HashMap<String, Pixels>>,
    failed: RefCell<HashMap<String, String>>,
}

impl TextureCache {
    pub fn new() -> Self {
        Self {
            pixels: RefCell::new(HashMap::new()),
            failed: RefCell::new(HashMap::new()),
        }
    }

    fn maybe_evict(&self) {
        let mut map = self.pixels.borrow_mut();
        if map.len() > 220 {
            map.clear();
        }
    }

    pub fn get_matrix_pixels(&self, path: &Path) -> Option<Pixels> {
        let key = format!("m:{}", path.display());
        if let Some(p) = self.pixels.borrow().get(&key) {
            return Some(p.clone());
        }
        if self.failed.borrow().contains_key(&key) {
            return None;
        }
        self.maybe_evict();
        match open_image_guessing_format(path) {
            Ok(img) => {
                let rgba = img.to_rgba8();
                let (w, h) = rgba.dimensions();
                let handle = Pixels::from_rgba(w, h, rgba.into_raw());
                self.pixels.borrow_mut().insert(key, handle.clone());
                Some(handle)
            }
            Err(e) => {
                self.failed.borrow_mut().insert(key, e.to_string());
                None
            }
        }
    }

    pub fn get_choice_pixels(
        &self,
        item_id: &str,
        choice_idx: usize,
        src: &ChoiceSource,
    ) -> Option<Pixels> {
        let key = format!("c:{}:{}", item_id, choice_idx);
        if let Some(p) = self.pixels.borrow().get(&key) {
            return Some(p.clone());
        }
        if self.failed.borrow().contains_key(&key) {
            return None;
        }
        self.maybe_evict();
        match load_choice_image(src) {
            Ok(rgba) => {
                let (w, h) = rgba.dimensions();
                let handle = Pixels::from_rgba(w, h, rgba.into_raw());
                self.pixels.borrow_mut().insert(key, handle.clone());
                Some(handle)
            }
            Err(e) => {
                self.failed.borrow_mut().insert(key, e.to_string());
                None
            }
        }
    }

    pub fn get_icon_preview_pixels(&self, id: &str, png_bytes: &[u8]) -> Option<Pixels> {
        let key = format!("appicon:{}", id);
        if let Some(p) = self.pixels.borrow().get(&key) {
            return Some(p.clone());
        }
        match image::load_from_memory(png_bytes) {
            Ok(img) => {
                let rgba = img.to_rgba8();
                let (w, h) = rgba.dimensions();
                let handle = Pixels::from_rgba(w, h, rgba.into_raw());
                self.pixels.borrow_mut().insert(key, handle.clone());
                Some(handle)
            }
            Err(_) => None,
        }
    }

    pub fn clear(&self) {
        self.pixels.borrow_mut().clear();
        self.failed.borrow_mut().clear();
    }
}
