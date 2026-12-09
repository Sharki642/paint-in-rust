//! Bilder öffnen und speichern (PNG, JPEG, BMP, GIF, TIFF).

use std::path::{Path, PathBuf};

use image::{ImageFormat, RgbaImage};

use crate::canvas::Canvas;

/// Formate fürs „Save as“-Untermenü: (Anzeigename, Endungen).
pub const SAVE_FORMATS: &[(&str, &[&str])] = &[
    ("PNG picture", &["png"]),
    ("JPEG picture", &["jpg", "jpeg", "jpe", "jfif"]),
    ("BMP picture", &["bmp", "dib"]),
    ("GIF picture", &["gif"]),
    ("TIFF picture", &["tif", "tiff"]),
];

const OPEN_EXTS: &[&str] = &["png", "jpg", "jpeg", "jpe", "jfif", "bmp", "dib", "gif", "tif", "tiff"];

pub fn load(path: &Path) -> Result<Canvas, String> {
    let img = image::open(path).map_err(|e| format!("Paint cannot read this file.\n{e}"))?;
    let rgba = img.to_rgba8();
    let (w, h) = rgba.dimensions();
    Ok(Canvas::from_rgba(w, h, rgba.into_raw()))
}

pub fn save(canvas: &Canvas, path: &Path) -> Result<(), String> {
    let format = ImageFormat::from_path(path).map_err(|_| "Unknown file type. Use .png, .jpg, .bmp, .gif or .tif.".to_string())?;
    let buf = RgbaImage::from_raw(canvas.width(), canvas.height(), canvas.pixels().to_vec())
        .ok_or("Internal error: invalid image buffer")?;
    let img = image::DynamicImage::ImageRgba8(buf);

    let res = match format {
        // Formate ohne (sinnvollen) Alphakanal: wie Paint als 24-Bit-RGB speichern
        ImageFormat::Jpeg | ImageFormat::Bmp => img.to_rgb8().save_with_format(path, format),
        _ => img.save_with_format(path, format),
    };
    res.map_err(|e| format!("Could not save the file.\n{e}"))
}

/// Datei-Dialog „Öffnen“.
pub fn pick_open() -> Option<PathBuf> {
    rfd::FileDialog::new()
        .set_title("Open")
        .add_filter("All Picture Files", OPEN_EXTS)
        .add_filter("All Files", &["*"])
        .pick_file()
}

/// Datei-Dialog „Speichern unter“. `format` = Index in SAVE_FORMATS, None = alle anbieten.
pub fn pick_save(current: Option<&Path>, format: Option<usize>) -> Option<PathBuf> {
    let mut dlg = rfd::FileDialog::new().set_title("Save As");
    let formats: Vec<usize> = match format {
        Some(i) => vec![i],
        None => (0..SAVE_FORMATS.len()).collect(),
    };
    for &i in &formats {
        let (name, exts) = SAVE_FORMATS[i];
        dlg = dlg.add_filter(name, exts);
    }
    let default_ext = SAVE_FORMATS[formats[0]].1[0];

    let stem = current
        .and_then(|p| p.file_stem())
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "Untitled".into());
    dlg = dlg.set_file_name(format!("{stem}.{default_ext}"));
    if let Some(dir) = current.and_then(|p| p.parent()) {
        dlg = dlg.set_directory(dir);
    }

    let mut path = dlg.save_file()?;
    // Ohne (passende) Endung die Endung des gewählten Formats anhängen
    let ext_ok = path
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .is_some_and(|e| formats.iter().any(|&i| SAVE_FORMATS[i].1.contains(&e.as_str())));
    if !ext_ok {
        let mut s = path.into_os_string();
        s.push(format!(".{default_ext}"));
        path = s.into();
    }
    Some(path)
}

pub fn display_name(path: Option<&Path>) -> String {
    path.and_then(|p| p.file_name())
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "Untitled".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::canvas::WHITE;

    #[test]
    fn roundtrip_png_and_bmp() {
        let dir = std::env::temp_dir().join(format!("paint-rs-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut c = Canvas::new(5, 4, WHITE);
        c.set_pixel(2, 3, [10, 20, 30, 255]);
        for ext in ["png", "bmp", "gif", "tif"] {
            let p = dir.join(format!("t.{ext}"));
            save(&c, &p).unwrap();
            let l = load(&p).unwrap();
            assert_eq!((l.width(), l.height()), (5, 4), "{ext}");
            assert_eq!(l.get_pixel(2, 3), Some([10, 20, 30, 255]), "{ext}");
        }
        let jpg = dir.join("t.jpg");
        save(&c, &jpg).unwrap();
        assert_eq!(load(&jpg).unwrap().width(), 5);
        std::fs::remove_dir_all(&dir).ok();
    }
}
