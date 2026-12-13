//! **The world's class 0 and class 1 faces, found at assembly** (wave 5, E6;
//! the owner on stage 9's sol1 read: "for classic yes. For enhanced, Perhaps
//! we can apply a more modern lighting technique to achieve a similar effect
//! that looks substantially better").
//!
//! A class 0 or class 1 surface word binds no image: both builds draw it in
//! a palette entry the word names, class 0 at its entry whatever the light,
//! class 1 on a ramp the light steps
//! ([`mercs_render::palette_shade`]). The world assembles every such face in
//! [`crate::world`]'s invented class colour; this module only records which
//! drawn faces they are and their words, so the client can colour them from
//! the mission's palette (`mercs-client`'s `palette_world`).

pub use mercs_render::palette_shade::is_palette_class;

/// One drawn class 0 or class 1 face: its index in the face list it was
/// drawn into and its surface word.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PaletteFace {
    pub index: usize,
    pub word: u16,
}

/// **Every class 0 and class 1 face a mission's world drew**, in face order.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PaletteFaces {
    /// Into [`crate::world::MissionWorld::faces`].
    pub world: Vec<PaletteFace>,
    /// Into [`crate::world::MissionWorld::backdrop_faces`].
    pub backdrop: Vec<PaletteFace>,
}

impl PaletteFaces {
    /// Record one resource's faces, `(place in its own faces, word)`, drawn
    /// into the world's faces from `base`.
    pub fn add_world(&mut self, base: usize, found: &[(usize, u16)]) {
        self.world
            .extend(found.iter().map(|&(index, word)| PaletteFace {
                index: base + index,
                word,
            }));
    }

    /// As [`Self::add_world`], into the backdrop's faces.
    pub fn add_backdrop(&mut self, base: usize, found: &[(usize, u16)]) {
        self.backdrop
            .extend(found.iter().map(|&(index, word)| PaletteFace {
                index: base + index,
                word,
            }));
    }

    /// World face `index`'s word, if it is class 0 or class 1.
    #[must_use]
    pub fn word(&self, index: usize) -> Option<u16> {
        self.world
            .binary_search_by_key(&index, |face| face.index)
            .ok()
            .map(|at| self.world[at].word)
    }

    /// Whether the world drew none.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.world.is_empty() && self.backdrop.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_class_0_or_1_word_is_recorded_and_found_by_its_index() {
        assert!(is_palette_class(0x00B0) && is_palette_class(0x1C80));
        assert!(!is_palette_class(0x2447) && !is_palette_class(0x47F0));
        let mut faces = PaletteFaces::default();
        faces.add_world(10, &[(0, 0x00B0), (3, 0x1440)]);
        faces.add_world(40, &[(1, 0x0FF0)]);
        faces.add_backdrop(2, &[(0, 0x1000)]);
        assert_eq!(faces.word(10), Some(0x00B0));
        assert_eq!(faces.word(13), Some(0x1440));
        assert_eq!(faces.word(41), Some(0x0FF0));
        assert_eq!(faces.word(11), None);
        assert_eq!(faces.backdrop[0].index, 2);
        assert!(!faces.is_empty());
    }
}
