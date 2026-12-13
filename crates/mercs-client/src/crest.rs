//! Player-authored insignia on the archive's own decal geometry.
use mercs_assets::chassis_model::ChassisModel;
use mercs_campaign::crest::{CompanyCrest, SIZE};
use mercs_render::{raster::Face, texture::Texture};

pub fn import(path: &std::path::Path) -> Result<CompanyCrest, String> {
    use std::io::Read;
    let file = std::fs::File::open(path).map_err(|e| format!("Cannot open image: {e}"))?;
    let mut bytes = Vec::new();
    file.take(16 * 1024 * 1024 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() > 16 * 1024 * 1024 {
        return Err("Choose an image smaller than 16 MB.".into());
    }
    decode(&bytes)
}
/// One row of the insignia page's folder browser, the pad's way to an image
/// where a mouse drops one (ADR 0034).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BrowseEntry {
    pub path: std::path::PathBuf,
    pub name: String,
    pub folder: bool,
}
/// The most rows a folder shows; the rest are counted.
pub const BROWSE_LIMIT: usize = 400;
/// Where the browser opens: the folder of the typed path when there is one,
/// else the home folder, else the working folder.
pub fn browse_start(typed: &str) -> std::path::PathBuf {
    let typed = std::path::Path::new(typed.trim().trim_matches('"'));
    let from_typed = if typed.is_dir() {
        Some(typed)
    } else {
        typed.parent().filter(|parent| parent.is_dir())
    };
    from_typed
        .filter(|folder| !folder.as_os_str().is_empty())
        .map(std::path::Path::to_path_buf)
        .or_else(|| std::env::var_os("HOME").map(std::path::PathBuf::from))
        .or_else(|| std::env::var_os("USERPROFILE").map(std::path::PathBuf::from))
        .unwrap_or_else(|| std::path::PathBuf::from("."))
}
/// A folder's sub-folders, then the images it can import, each by name
/// without regard to case; hidden entries are left out. The count is every
/// entry shown or not, when more than [`BROWSE_LIMIT`].
pub fn browse(folder: &std::path::Path) -> Result<(Vec<BrowseEntry>, usize), String> {
    let mut entries: Vec<BrowseEntry> = std::fs::read_dir(folder)
        .map_err(|e| format!("Cannot open folder: {e}"))?
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') {
                return None;
            }
            let path = entry.path();
            let folder = path.is_dir();
            let image = path
                .extension()
                .and_then(|extension| extension.to_str())
                .is_some_and(|extension| {
                    ["png", "jpg", "jpeg", "bmp"]
                        .iter()
                        .any(|known| extension.eq_ignore_ascii_case(known))
                });
            (folder || image).then_some(BrowseEntry { path, name, folder })
        })
        .collect();
    entries.sort_by_cached_key(|entry| (!entry.folder, entry.name.to_lowercase()));
    let count = entries.len();
    entries.truncate(BROWSE_LIMIT);
    Ok((entries, count))
}
fn decode(bytes: &[u8]) -> Result<CompanyCrest, String> {
    let mut reader = image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|e| e.to_string())?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(4096);
    limits.max_image_height = Some(4096);
    limits.max_alloc = Some(128 * 1024 * 1024);
    reader.limits(limits);
    let source = reader
        .decode()
        .map_err(|e| format!("Cannot decode PNG, JPEG or BMP image: {e}"))?;
    let resized = source
        .resize(SIZE, SIZE, image::imageops::FilterType::Lanczos3)
        .to_rgba8();
    let mut canvas = image::RgbaImage::new(SIZE, SIZE);
    image::imageops::replace(
        &mut canvas,
        &resized,
        i64::from((SIZE - resized.width()) / 2),
        i64::from((SIZE - resized.height()) / 2),
    );
    Ok(CompanyCrest {
        rgba: canvas.into_raw(),
    })
}
pub fn texture(crest: &CompanyCrest) -> Texture {
    Texture {
        width: SIZE as u16,
        height: SIZE as u16,
        mode_word: 1,
        texels: crest
            .rgba
            .chunks_exact(4)
            .map(|p| [p[0], p[1], p[2], p[3]])
            .collect(),
    }
}
/// Reuses authored decal part faces and their UV orientation. No hull geometry
/// or enemy material is changed. Returns the number of marked faces.
pub fn bind(model: &ChassisModel, faces: &mut [Face], image: usize) -> usize {
    let mut count = 0;
    for (name, node) in model.part_names.iter().zip(&model.part_nodes) {
        let name = name.to_ascii_uppercase();
        if !(name.contains("DECL") || name.contains("DECAL") || name.contains("LOGO")) {
            continue;
        }
        let Some(part) = faces.get_mut(node.faces.clone()) else {
            continue;
        };
        let mut lo = [f32::MAX; 2];
        let mut hi = [f32::MIN; 2];
        for f in part.iter() {
            for uv in &f.texels[..f.corners] {
                for axis in 0..2 {
                    lo[axis] = lo[axis].min(uv[axis]);
                    hi[axis] = hi[axis].max(uv[axis]);
                }
            }
        }
        if (hi[0] - lo[0]).abs() < 0.001 || (hi[1] - lo[1]).abs() < 0.001 {
            continue;
        }
        for face in part {
            for uv in &mut face.texels[..face.corners] {
                for axis in 0..2 {
                    uv[axis] = (uv[axis] - lo[axis]) / (hi[axis] - lo[axis]);
                }
            }
            face.image = Some(image);
            face.channel = 0x100;
            face.texels_normalised = true;
            count += 1;
        }
    }
    count
}

pub fn cache_context(context: &egui::Context, crest: Option<&CompanyCrest>) {
    let id = egui::Id::new("company-crest");
    let wanted = crest.map(CompanyCrest::fingerprint);
    let present = from_context(context).as_ref().map(|c| c.fingerprint());
    if wanted != present {
        context.data_mut(|d| d.insert_temp(id, crest.cloned().map(std::sync::Arc::new)));
    }
}
pub fn from_context(context: &egui::Context) -> Option<std::sync::Arc<CompanyCrest>> {
    context
        .data(|d| {
            d.get_temp::<Option<std::sync::Arc<CompanyCrest>>>(egui::Id::new("company-crest"))
        })
        .flatten()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn import_rejects_bad_images_and_preserves_transparent_aspect() {
        assert!(decode(b"not an image").is_err());
        let pixels = vec![[240, 40, 10, 255]; 32 * 16];
        let bytes = mercs_render::png::encode_rgba(32, 16, &pixels);
        let crest = decode(&bytes).unwrap();
        assert!(crest.valid());
        assert_eq!(&crest.rgba[..4], &[0, 0, 0, 0]);
        assert_eq!(
            &crest.rgba[(128 * 256 + 128) * 4..(128 * 256 + 128) * 4 + 4],
            &[240, 40, 10, 255]
        );
    }
    #[test]
    fn the_browser_lists_folders_then_images_and_nothing_else() {
        let root = std::env::temp_dir().join(format!("mercs-crest-browse-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("Zeta")).unwrap();
        std::fs::create_dir_all(root.join("alpha")).unwrap();
        std::fs::create_dir_all(root.join(".hidden")).unwrap();
        for file in ["b.PNG", "a.jpeg", "c.bmp", "notes.txt", ".d.png"] {
            std::fs::write(root.join(file), b"").unwrap();
        }
        let (entries, count) = browse(&root).unwrap();
        let names: Vec<_> = entries.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, ["alpha", "Zeta", "a.jpeg", "b.PNG", "c.bmp"]);
        assert_eq!(count, 5);
        assert!(entries[1].folder && !entries[2].folder);
        assert_eq!(
            browse_start(&root.join("b.PNG").display().to_string()),
            root
        );
        assert_eq!(browse_start(&format!("\"{}\"", root.display())), root);
        std::fs::remove_dir_all(&root).unwrap();
        assert!(browse(&root).is_err());
    }
    #[test]
    #[ignore = "needs original MW2.PRJ; set MERCS_PRJ"]
    fn authored_insignia_census() {
        let bytes = std::fs::read(std::env::var("MERCS_PRJ").unwrap()).unwrap();
        let mut covered = 0;
        let mut total = 0;
        for row in &mercs_campaign::catalog::CHASSIS {
            if row.tonnage <= 0 {
                continue;
            }
            let chassis: String = row.stem.chars().take(8).collect();
            let model = mercs_assets::chassis_model::geometry(&bytes, &chassis, 1);
            if model.faces.is_empty() {
                continue;
            }
            total += 1;
            let names: Vec<_> = model
                .part_names
                .iter()
                .filter(|n| {
                    let n = n.to_ascii_uppercase();
                    n.contains("DECL") || n.contains("DECAL") || n.contains("LOGO")
                })
                .collect();
            let mut faces: Vec<Face> = model
                .faces
                .iter()
                .map(|f| {
                    let mut face =
                        Face::triangle([mercs_render::math::Vec3::new(0.0, 0.0, 0.0); 3], [128; 3]);
                    face.corners = f.corner_count;
                    for (uv, vertex) in face
                        .texels
                        .iter_mut()
                        .zip(f.corners.iter())
                        .take(face.corners)
                    {
                        *uv = [f32::from(vertex.texel_u), f32::from(vertex.texel_v)];
                    }
                    face
                })
                .collect();
            let before = faces.clone();
            let changed = bind(&model, &mut faces, 999);
            assert!(changed > 0, "{chassis}: usable decal faces");
            for (i, face) in faces.iter().enumerate() {
                if face.image == Some(999) {
                    assert!(
                        model
                            .part_names
                            .iter()
                            .zip(&model.part_nodes)
                            .any(|(n, p)| p.faces.contains(&i)
                                && (n.to_ascii_uppercase().contains("DECL")
                                    || n.to_ascii_uppercase().contains("DECAL")
                                    || n.to_ascii_uppercase().contains("LOGO")))
                    );
                    assert!(face.texels_normalised);
                } else {
                    assert_eq!(face.texels, before[i].texels);
                }
            }
            if !names.is_empty() {
                covered += 1;
            }
            println!("INSIGNIA {} / {} / {:?}", row.key, chassis, names);
        }
        println!("INSIGNIA coverage {covered}/{total}");
        assert_eq!((covered, total), (63, 63));
    }
}
