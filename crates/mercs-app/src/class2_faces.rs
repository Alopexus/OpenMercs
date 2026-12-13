//! **The world's class 2 faces, found at assembly** (wave 5, V12; the
//! owner's Q8 of stage 7: "Yes", the world's class 2 faces drawn as the 8-bit
//! build animates them under Classic and with Enhanced's own treatment under
//! Enhanced, never flat).
//!
//! A class 2 surface word (`0x2xxx`) is a keyed image whose channel is the
//! word's low byte, biased by `0x100` as every textured class's is. **The
//! 8-bit build draws it**: its dispatcher's class 2 arm (`0x1003D125`, gated
//! on the textures-on flag) hands the texture submitter `0x10001090` the
//! channel, which shows the identifier's current frame. **The 16-bit build
//! draws nothing**: its dispatcher `0x10053040` has no class 2 arm. The
//! archive carries 452 such faces over four words, the same in both
//! archives: `0x2447` (the rotor discs and the rotor of the parked and
//! flying `S_1AHUEY`; the radar dish and helicopter vehicles' `V_BRADB`,
//! `VA1RADB`, `V_BHELOB`, `VA1HELOB`), `0x2070` (the force fields
//! `TL1HEXG*`, `TL1SHIEL`), `0x24C6` (the `*TFBSI` panels) and `0x24EC` (the
//! moon `S_1MOONA`). See `docs/formats/poly-surface-word.md`.
//!
//! This module only records which drawn faces they are; the image binding
//! refuses class 2 ([`mercs_assets::face_images::Unbound::NeverDrawn`]), so
//! the world assembles each in its flat class colour, and the client
//! (`mercs-client`'s `class2_world`) binds and animates them by the flight's
//! look.

/// Whether `surface_word` is class 2.
#[must_use]
pub const fn is_class2(surface_word: u16) -> bool {
    surface_word >> 12 == 2
}

/// One drawn class 2 face: its index in the face list it was drawn into and
/// its surface word.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Class2Face {
    pub index: usize,
    pub word: u16,
}

impl Class2Face {
    /// The registry identifier its channel names, biased (`0x2447` names
    /// `0x147`).
    #[must_use]
    pub const fn channel(self) -> u16 {
        mercs_formats::poly::SurfaceWord::new(self.word).biased_channel()
    }
}

/// **Every class 2 face a mission's world drew**, in face order.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Class2Faces {
    /// Into [`crate::world::MissionWorld::faces`].
    pub world: Vec<Class2Face>,
    /// Into [`crate::world::MissionWorld::backdrop_faces`].
    pub backdrop: Vec<Class2Face>,
}

impl Class2Faces {
    /// Record one resource's class 2 faces, `(place in its own faces, word)`,
    /// drawn into the world's faces from `base`.
    pub fn add_world(&mut self, base: usize, found: &[(usize, u16)]) {
        self.world
            .extend(found.iter().map(|&(index, word)| Class2Face {
                index: base + index,
                word,
            }));
    }

    /// As [`Self::add_world`], into the backdrop's faces.
    pub fn add_backdrop(&mut self, base: usize, found: &[(usize, u16)]) {
        self.backdrop
            .extend(found.iter().map(|&(index, word)| Class2Face {
                index: base + index,
                word,
            }));
    }

    /// Whether world face `index` is class 2.
    #[must_use]
    pub fn covers(&self, index: usize) -> bool {
        self.world
            .binary_search_by_key(&index, |face| face.index)
            .is_ok()
    }

    /// World face `index`'s word, if it is class 2.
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
    fn a_class_2_word_is_recorded_and_found_by_its_index() {
        assert!(is_class2(0x2447) && is_class2(0x2070) && is_class2(0x24EC));
        assert!(!is_class2(0x5047) && !is_class2(0x7447) && !is_class2(0x0447));
        let mut faces = Class2Faces::default();
        faces.add_world(10, &[(0, 0x2447), (3, 0x24C6)]);
        faces.add_world(40, &[(1, 0x2070)]);
        faces.add_backdrop(2, &[(0, 0x24EC)]);
        assert!(faces.covers(10) && faces.covers(13) && faces.covers(41));
        assert!(!faces.covers(11) && !faces.covers(2));
        assert_eq!(faces.word(13), Some(0x24C6));
        assert_eq!(faces.world[0].channel(), 0x147);
        assert_eq!(faces.backdrop[0].channel(), 0x1EC);
        assert!(!faces.is_empty());
    }
}
