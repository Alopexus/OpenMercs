//! Generated worlds include terrain, buildings and NAVP inside translated blocks.
use super::*;

fn chunk(tag: &[u8; 4], size: usize) -> Vec<u8> {
    let mut bytes = vec![0; size];
    bytes[..4].copy_from_slice(tag);
    bytes[4..8].copy_from_slice(&(size as u32).to_le_bytes());
    bytes
}

fn file(chunks: Vec<Vec<u8>>) -> Vec<u8> {
    let mut bytes = chunk(b"BWD\0", 12);
    let largest = chunks.iter().map(Vec::len).max().unwrap_or(0) as u32;
    bytes[8..12].copy_from_slice(&largest.to_le_bytes());
    bytes.extend(chunks.into_iter().flatten());
    let len = bytes.len() as u32;
    bytes[4..8].copy_from_slice(&len.to_le_bytes());
    bytes
}

fn include(name: &str) -> Vec<u8> {
    let mut bytes = chunk(b"INCL", 20);
    bytes[8..10].copy_from_slice(&(-1_i16).to_le_bytes());
    bytes[10..10 + name.len()].copy_from_slice(name.as_bytes());
    bytes
}

fn transform(translation: [i32; 3], yaw: i32) -> Vec<u8> {
    let mut bytes = chunk(b"BLKX", 44);
    for (i, value) in [1, 1, 1, 0, yaw * 65536, 0]
        .into_iter()
        .chain(translation)
        .enumerate()
    {
        bytes[8 + i * 4..12 + i * 4].copy_from_slice(&value.to_le_bytes());
    }
    bytes
}

fn block() -> Vec<u8> {
    // A symmetric box gives a zero pivot, making the rotated expectations exact.
    let mut bytes = chunk(b"BLK\0", 32);
    for (i, value) in [-1_i32, -1, -1, 2, 2, 2].into_iter().enumerate() {
        bytes[8 + i * 4..12 + i * 4].copy_from_slice(&value.to_le_bytes());
    }
    bytes
}

fn object(position: [i32; 3]) -> Vec<u8> {
    let mut bytes = chunk(b"OBJ\0", bwd_scene::PLACEMENT_CHUNK_LEN);
    bytes[10..12].copy_from_slice(&(-1_i16).to_le_bytes());
    for (i, value) in [1, 1, 1, 0, 0, 0].into_iter().chain(position).enumerate() {
        bytes[14 + i * 4..18 + i * 4].copy_from_slice(&value.to_le_bytes());
    }
    bytes
}

fn marker(position: [i32; 3]) -> Vec<u8> {
    let mut bytes = chunk(b"NAVP", 80);
    for (i, value) in position.into_iter().enumerate() {
        bytes[8 + i * 4..12 + i * 4].copy_from_slice(&value.to_le_bytes());
    }
    bytes[20..24].copy_from_slice(&(45_i32 * 65536).to_le_bytes());
    bytes[24..26].copy_from_slice(&1_i16.to_le_bytes());
    bytes
}

fn resolved(resources: Vec<(&str, Vec<u8>)>) -> (Vec<(String, Vec<u8>)>, Vec<ResolvedResource>) {
    let resources = resources
        .into_iter()
        .map(|(n, b)| (n.to_owned(), b))
        .collect();
    let closure = crate::mission_runtime::closure_of(&resources, "root");
    let resolutions = resolve_closure(&closure);
    (closure, resolutions)
}

#[test]
fn included_blocks_and_markers_inherit_each_outer_cell_without_leaking_to_siblings() {
    let leaf = file(vec![
        block(),
        object([10, 20, 30]),
        marker([10, 20, 30]),
        chunk(b"ENDB", 8),
        marker([0, 0, 0]),
    ]);
    let root = file(vec![
        transform([1000, 0, 2000], 0),
        block(),
        include("leaf"),
        chunk(b"ENDB", 8),
        transform([-4000, 0, 5000], 0),
        block(),
        include("leaf"),
        chunk(b"ENDB", 8),
        marker([7, 8, 9]),
    ]);
    let (closure, resolutions) = resolved(vec![("root", root), ("leaf", leaf)]);
    assert_eq!(closure.len(), 3);
    for (index, expected) in [(1, [1010., 20., -2030.]), (2, [-3990., 20., -5030.])] {
        let resolution = resolutions[index].resolution.as_ref().unwrap();
        let origins = placement_origins(resolution, SCENE_BASIS);
        assert_eq!(origins[0], Some(expected));
        let bytes = &closure[index].1;
        let mut markers = bwd::navigation_markers(bytes, &bwd::parse(bytes).unwrap()).unwrap();
        transform_markers(&mut markers, resolution);
        assert_eq!(crate::instantiate::marker_position(&markers[0]), expected);
        assert_eq!(
            crate::instantiate::marker_position(&markers[1]),
            [expected[0] - 10., 0., expected[2] + 30.]
        );
        assert_eq!(
            markers[0].scalar_16_16,
            45 * 65536,
            "heading stays authored"
        );
    }
    let mut outside =
        bwd::navigation_markers(&closure[0].1, &bwd::parse(&closure[0].1).unwrap()).unwrap();
    transform_markers(&mut outside, resolutions[0].resolution.as_ref().unwrap());
    assert_eq!(
        crate::instantiate::marker_position(&outside[0]),
        [7., 8., -9.]
    );
}

#[test]
fn nested_include_rotates_inner_translation_and_unblocked_placements_once() {
    let root = file(vec![
        transform([1000, 0, 2000], 90),
        block(),
        transform([100, 0, 200], 0),
        include("middle"),
        chunk(b"ENDB", 8),
    ]);
    let middle = file(vec![block(), include("leaf"), chunk(b"ENDB", 8)]);
    // No local BLK at all: both OBJ and NAVP still belong to the inherited block.
    let leaf = file(vec![object([10, 20, 30]), marker([10, 20, 30])]);
    let (closure, resolutions) = resolved(vec![("root", root), ("middle", middle), ("leaf", leaf)]);
    let resolution = resolutions[2].resolution.as_ref().unwrap();
    // Authored +Y rotation: (110,20,230) -> (230,20,-110), then outer translation.
    let expected = [1230., 20., -1890.];
    assert_eq!(
        placement_origins(resolution, SCENE_BASIS)[0],
        Some(expected)
    );
    let bytes = &closure[2].1;
    let mut markers = bwd::navigation_markers(bytes, &bwd::parse(bytes).unwrap()).unwrap();
    transform_markers(&mut markers, resolution);
    assert_eq!(crate::instantiate::marker_position(&markers[0]), expected);
    assert_eq!(markers[0].scalar_16_16, 45 * 65536);
}
