//! **How many starmates a mission allows**: the shell's own reader of a
//! briefing resource's `SDSC` chunk (`0x100229FA`), which takes the word at
//! the chunk's `+0x14` into the career record (`+0x2E5F`). The resource is
//! the scene's first four letters and `brf2`; a scene without one allows
//! [`UNAUTHORED`]. The count tested against it is the wingmen and an assigned
//! aerotech. See `docs/behavior/hired-aerotechs.md`.

/// What the shell takes for a scene with no `brf2` resource.
pub const UNAUTHORED: i32 = 4;

/// The briefing resource that authors `scene`'s limit.
#[must_use]
pub fn resource_of(scene: &str) -> String {
    let stem: String = scene.chars().take(4).collect();
    format!("{stem}brf2").to_ascii_lowercase()
}

/// The limit a `brf2` resource authors; `None` where it holds no whole
/// `SDSC`.
#[must_use]
pub fn limit(resource: &[u8]) -> Option<i32> {
    let parsed = crate::bwd::parse(resource).ok()?;
    let chunk = parsed.chunks.iter().find(|chunk| chunk.tag == "SDSC")?;
    let word = crate::bwd::chunk_bytes(resource, chunk)
        .ok()?
        .get(0x14..0x18)?;
    Some(i32::from_le_bytes(word.try_into().ok()?))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A resource of one chunk, as the archive frames it.
    fn resource(tag: &[u8; 4], body: &[u8]) -> Vec<u8> {
        let chunk = 8 + body.len() as u32;
        let mut bytes = b"BWD\0".to_vec();
        bytes.extend((12 + chunk).to_le_bytes());
        bytes.extend(chunk.to_le_bytes());
        bytes.extend(tag);
        bytes.extend(chunk.to_le_bytes());
        bytes.extend(body);
        bytes
    }

    #[test]
    fn the_limit_is_the_fourth_word_of_the_scene_description() {
        let mut body = [0u8; 64];
        body[12..16].copy_from_slice(&3i32.to_le_bytes());
        assert_eq!(limit(&resource(b"SDSC", &body)), Some(3));
        assert_eq!(limit(&resource(b"SUPS", &body)), None);
        assert_eq!(limit(&resource(b"SDSC", &body[..12])), None);
        assert_eq!(limit(b"BWD"), None);
        assert_eq!(resource_of("BET1scn1"), "bet1brf2");
    }
}
