//! Bounded immutable label masks; never shares mutable host or GDI resources.
use crate::core::LabelRaster;
use std::{collections::VecDeque, sync::Arc};

struct Entry {
    text: String,
    scale: u32,
    style: u32,
    family: String,
    raster: Arc<LabelRaster>,
}
pub struct LabelCache {
    entries: VecDeque<Entry>,
    bytes: usize,
    max_entries: usize,
    max_bytes: usize,
}
impl Default for LabelCache {
    fn default() -> Self {
        Self::with_limits(32, 8_000_000)
    }
}
impl LabelCache {
    pub fn with_limits(max_entries: usize, max_bytes: usize) -> Self {
        Self {
            entries: VecDeque::new(),
            bytes: 0,
            max_entries,
            max_bytes,
        }
    }
    pub fn get_or_try_insert<E>(
        &mut self,
        text: &str,
        scale: f32,
        make: impl FnOnce() -> Result<LabelRaster, E>,
    ) -> Result<Arc<LabelRaster>, E> {
        self.get_or_try_insert_styled(text, scale, 0, make)
    }
    pub fn get_or_try_insert_styled<E>(
        &mut self,
        text: &str,
        scale: f32,
        style: u32,
        make: impl FnOnce() -> Result<LabelRaster, E>,
    ) -> Result<Arc<LabelRaster>, E> {
        self.get_or_try_insert_face(text, scale, style, "", make)
    }
    pub fn get_or_try_insert_face<E>(
        &mut self,
        text: &str,
        scale: f32,
        style: u32,
        family: &str,
        make: impl FnOnce() -> Result<LabelRaster, E>,
    ) -> Result<Arc<LabelRaster>, E> {
        if let Some(index) = self.entries.iter().position(|e| {
            e.text == text && e.scale == scale.to_bits() && e.style == style && e.family == family
        }) {
            let entry = self.entries.remove(index).expect("existing cache entry");
            let result = Arc::clone(&entry.raster);
            self.entries.push_front(entry);
            return Ok(result);
        }
        let raster = Arc::new(make()?);
        let size = raster
            .alpha
            .len()
            .saturating_add(text.len())
            .saturating_add(family.len());
        if self.max_entries > 0 && size <= self.max_bytes {
            while self.entries.len() >= self.max_entries
                || self.bytes.saturating_add(size) > self.max_bytes
            {
                let Some(old) = self.entries.pop_back() else {
                    break;
                };
                self.bytes -= old.raster.alpha.len() + old.text.len() + old.family.len();
            }
            self.bytes += size;
            self.entries.push_front(Entry {
                text: text.into(),
                scale: scale.to_bits(),
                style,
                family: family.into(),
                raster: Arc::clone(&raster),
            });
        }
        Ok(raster)
    }
}
