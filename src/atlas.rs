//! A growing texture atlas with a CPU copy. Slots are in pixels, not in 0..1, so
//! they stay valid when the atlas grows in the middle of a frame.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct AtlasSlot {
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
}

struct Shelf {
    y: u32,
    height: u32,
    x: u32,
}

pub(crate) struct Atlas {
    pub width: u32,
    pub height: u32,
    pub bpp: u32,
    pub data: Vec<u8>,
    shelves: Vec<Shelf>,
    /// Rows changed since the last upload.
    dirty: Option<(u32, u32)>,
    /// Counts the resets. After one, the same place holds something else.
    pub epoch: u32,
    /// Nothing more fits; reset before the next frame.
    pub full: bool,
    /// It was nearly full at the start of the last frame.
    crowded: bool,
}

const WIDTH: u32 = 2048;
const MAX_HEIGHT: u32 = 8192;

/// Rows at first. It grows when needed: most windows show few emoji or none.
fn least(bpp: u32) -> u32 {
    if bpp == 1 { 256 } else { 64 }
}

impl Atlas {
    pub fn new(bpp: u32) -> Self {
        Atlas::with_height(bpp, least(bpp))
    }
    /// Never used.
    pub fn empty() -> Self {
        Atlas::with_height(1, 0)
    }
    fn with_height(bpp: u32, height: u32) -> Self {
        Atlas {
            width: WIDTH,
            height,
            bpp,
            data: vec![0; (WIDTH * height * bpp) as usize],
            shelves: Vec::new(),
            dirty: Some((0, height)),
            epoch: 0,
            full: false,
            crowded: false,
        }
    }

    /// Upload everything with the next frame.
    pub fn mark_all(&mut self) {
        self.dirty = (!self.data.is_empty()).then_some((0, self.height));
    }

    /// As small as at first and without content. The epoch goes on, so that places in the old
    /// one are not taken for places in this one. The memory comes with the first bitmap.
    pub fn release(&mut self) {
        *self = Atlas { data: Vec::new(), dirty: None, height: least(self.bpp), shelves: Vec::new(), epoch: self.epoch + 1, full: false, crowded: false, ..*self };
    }

    /// Asked once before each frame. Yes when it is full, and also when little room is left,
    /// because what does not fit is missing in that frame. Not twice in a row, though: then
    /// what is on screen needs that much.
    pub fn wants_reset(&mut self) -> bool {
        let much = self.full || self.shelves.last().is_some_and(|s| s.y + s.height > MAX_HEIGHT / 4 * 3);
        let again = std::mem::replace(&mut self.crowded, much);
        self.full || (much && !again)
    }

    pub fn reset(&mut self) {
        self.epoch += 1;
        self.shelves.clear();
        self.data.fill(0);
        self.mark_all();
        self.full = false;
    }

    /// Copy a bitmap in. One pixel of padding keeps neighbours from bleeding.
    pub fn insert(&mut self, w: u32, h: u32, pixels: &[u8]) -> Option<AtlasSlot> {
        debug_assert_eq!(pixels.len(), (w * h * self.bpp) as usize);
        let (pw, ph) = (w + 2, h + 2);
        if pw > self.width || ph > MAX_HEIGHT {
            return None;
        }
        if self.data.is_empty() {
            self.data = vec![0; (self.width * self.height * self.bpp) as usize];
            self.dirty = Some((0, self.height));
        }
        let (x, y) = self.allocate(pw, ph)?;
        let (x, y) = (x + 1, y + 1);
        let row = (w * self.bpp) as usize;
        for r in 0..h {
            let dst = (((y + r) * self.width + x) * self.bpp) as usize;
            let src = r as usize * row;
            self.data[dst..dst + row].copy_from_slice(&pixels[src..src + row]);
        }
        let (a, b) = self.dirty.unwrap_or((y, y + h));
        self.dirty = Some((a.min(y), b.max(y + h)));
        Some(AtlasSlot { x, y, w, h })
    }

    fn allocate(&mut self, w: u32, h: u32) -> Option<(u32, u32)> {
        let width = self.width;
        // The tightest shelf that is not wastefully tall.
        if let Some(s) = self
            .shelves
            .iter_mut()
            .filter(|s| s.height >= h && s.height <= h + h / 3 + 4 && s.x + w <= width)
            .min_by_key(|s| s.height)
        {
            let at = (s.x, s.y);
            s.x += w;
            return Some(at);
        }
        let y = self.shelves.last().map_or(0, |s| s.y + s.height);
        while y + h > self.height {
            if self.height >= MAX_HEIGHT {
                self.full = true;
                return None;
            }
            self.height *= 2;
            self.data.resize((self.width * self.height * self.bpp) as usize, 0);
            self.dirty = Some((0, self.height));
        }
        self.shelves.push(Shelf { y, height: h, x: w });
        Some((0, y))
    }

    /// Rows `start..end` to upload, if any. Clears the mark.
    pub fn take_dirty(&mut self) -> Option<(u32, u32)> {
        self.dirty.take()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slots_do_not_overlap_and_survive_growth() {
        let mut a = Atlas::new(1);
        let mut slots: Vec<(AtlasSlot, u8)> = Vec::new();
        for i in 0..1500u32 {
            let (w, h) = (10 + i % 57, 8 + (i * 7) % 43);
            let v = (i % 250 + 1) as u8;
            slots.push((a.insert(w, h, &vec![v; (w * h) as usize]).unwrap(), v));
        }
        assert!(a.height > 512);
        for (s, v) in slots {
            for y in s.y..s.y + s.h {
                for x in s.x..s.x + s.w {
                    assert_eq!(a.data[(y * a.width + x) as usize], v);
                }
            }
        }
    }

    #[test]
    fn released_it_holds_nothing_and_goes_on_from_there() {
        let mut a = Atlas::new(4);
        while a.height < 512 {
            a.insert(200, 60, &[7; 200 * 60 * 4]).unwrap();
        }
        let before = a.epoch;
        a.release();
        assert!(a.data.capacity() == 0 && a.height == 64 && a.epoch > before);
        a.mark_all();
        assert_eq!(a.take_dirty(), None, "there is nothing to upload");
        let s = a.insert(3, 2, &[9; 24]).unwrap();
        assert_eq!(a.take_dirty(), Some((0, 64)), "the whole new texture");
        assert_eq!((s.w, s.h, a.data.iter().filter(|v| **v == 9).count()), (3, 2, 24));
        // Also without anything in between.
        let before = a.epoch;
        (a.release(), a.release(), a.reset());
        assert!(a.epoch == before + 3 && a.take_dirty().is_none());
    }

    #[test]
    fn reports_full_instead_of_panicking() {
        let mut a = Atlas::new(1);
        let px = vec![1u8; 1000 * 1000];
        while a.insert(1000, 1000, &px).is_some() {}
        assert!(a.full);
        a.reset();
        assert!(a.insert(1000, 1000, &px).is_some());
        assert!(a.insert(5000, 1, &[0; 5000]).is_none() && !a.full);
    }
}
