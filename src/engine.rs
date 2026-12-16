use anyhow::{Context, Result, ensure};
use fast_image_resize::{
    self as fir,
    images::{Image, ImageRef},
};
use image::{DynamicImage, ImageDecoder, ImageReader, RgbImage, imageops};
use rustface::{Detector, ImageData};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{ErrorKind, Write},
    path::{Path, PathBuf},
};

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
pub struct Size {
    pub width: u32,
    pub height: u32,
    pub quality: u8,
}
impl Size {
    pub fn validate(&self) -> Result<()> {
        ensure!(
            (1..=8192).contains(&self.width)
                && (1..=8192).contains(&self.height)
                && self.width * self.height <= 32_000_000,
            "Tamaño de salida fuera de límites"
        );
        ensure!((1..=100).contains(&self.quality), "Calidad inválida");
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Deserialize)]
pub struct Crop {
    pub id: u64,
    pub x: f64,
    pub y: f64,
    pub zoom: f64,
    pub turn: u8,
}

pub fn open(path: &Path) -> Result<RgbImage> {
    let decoder = ImageReader::open(path)
        .context("No se pudo abrir el archivo")?
        .with_guessed_format()?
        .into_decoder()
        .context("Formato no compatible o archivo dañado")?;
    let mut decoder = decoder;
    let (w, h) = decoder.dimensions();
    ensure!(
        w > 0 && h > 0 && u64::from(w) * u64::from(h) <= 100_000_000,
        "La foto debe tener hasta 100 megapíxeles"
    );
    let orientation = decoder
        .orientation()
        .unwrap_or(image::metadata::Orientation::NoTransforms);
    let mut img = DynamicImage::from_decoder(decoder).context("Error al leer la foto")?;
    img.apply_orientation(orientation);
    if !img.color().has_alpha() {
        return Ok(img.into_rgb8());
    }
    let rgba = img.into_rgba8();
    Ok(RgbImage::from_fn(rgba.width(), rgba.height(), |x, y| {
        let [r, g, b, a] = rgba.get_pixel(x, y).0;
        image::Rgb([r, g, b].map(|v| 255 - (((255 - v) as u16 * a as u16 + 127) / 255) as u8))
    }))
}

pub fn detector() -> Box<dyn Detector> {
    let model = rustface::read_model(&include_bytes!("../assets/seeta.bin")[..]).expect("Seeta");
    let mut face = rustface::create_detector_with_model(model);
    face.set_min_face_size(24);
    face.set_score_thresh(2.2);
    face.set_pyramid_scale_factor(0.8);
    face.set_slide_window_step(4, 4);
    face
}

pub fn faces(det: &mut dyn Detector, photo: &RgbImage) -> Vec<[f64; 4]> {
    let small = thumbnail(photo, 800);
    let (w, h) = small.dimensions();
    if w.min(h) < 25 {
        return vec![];
    }
    let gray = imageops::grayscale(&small);
    let data = ImageData::new(gray.as_raw(), w, h);
    let mut list = det.detect(&data);
    list.sort_by_key(|f| std::cmp::Reverse(f.bbox().width()));
    list.iter()
        .map(|face| {
            let b = face.bbox();
            [
                b.x() as f64 / w as f64,
                b.y() as f64 / h as f64,
                b.width() as f64 / w as f64,
                b.height() as f64 / h as f64,
            ]
        })
        .collect()
}

pub fn thumbnail(src: &RgbImage, limit: u32) -> RgbImage {
    let (w, h) = src.dimensions();
    if w.max(h) <= limit {
        return src.clone();
    }
    let ratio = limit as f64 / w.max(h) as f64;
    imageops::thumbnail(
        src,
        (ratio * w as f64).round().max(1.) as u32,
        (ratio * h as f64).round().max(1.) as u32,
    )
}
pub fn preview(photo: &RgbImage, limit: u32) -> Result<Vec<u8>> {
    let mut data = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut data, 93)
        .encode_image(&thumbnail(photo, limit))?;
    Ok(data)
}

pub fn rotated(photo: &RgbImage, turn: u8) -> std::borrow::Cow<'_, RgbImage> {
    use std::borrow::Cow::*;
    match turn % 4 {
        1 => Owned(imageops::rotate90(photo)),
        2 => Owned(imageops::rotate180(photo)),
        3 => Owned(imageops::rotate270(photo)),
        _ => Borrowed(photo),
    }
}

pub fn render(photo: &RgbImage, edit: Crop, size: Size) -> Result<Vec<u8>> {
    size.validate()?;
    ensure!(
        edit.x.is_finite() && edit.y.is_finite() && (1.0..=30.0).contains(&edit.zoom),
        "Recorte inválido"
    );
    let img = rotated(photo, edit.turn);
    let (w, h) = img.dimensions();
    let (sw, sh) = (w as f64, h as f64);
    let (ow, oh) = (size.width as f64, size.height as f64);
    let scale = (sw / ow).min(sh / oh) / edit.zoom;
    let (cw, ch) = ((ow * scale).min(sw), (oh * scale).min(sh));
    let x = (edit.x * sw - cw / 2.).clamp(0., sw - cw);
    let y = (edit.y * sh - ch / 2.).clamp(0., sh - ch);
    let src = ImageRef::new(w, h, img.as_raw(), fir::PixelType::U8x3)?;
    let mut dst = Image::new(size.width, size.height, fir::PixelType::U8x3);
    let opts = fir::ResizeOptions::new()
        .crop(x, y, cw, ch)
        .resize_alg(fir::ResizeAlg::Convolution(fir::FilterType::Lanczos3));
    fir::Resizer::new().resize(&src, &mut dst, &opts)?;
    let mut enc = mozjpeg::Compress::new(mozjpeg::ColorSpace::JCS_RGB);
    enc.set_size(size.width as usize, size.height as usize);
    enc.set_quality(size.quality as f32);
    enc.set_optimize_coding(true);
    if size.quality >= 92 {
        enc.set_chroma_sampling_pixel_sizes((1, 1), (1, 1));
    }
    let mut writer = enc.start_compress(Vec::new())?;
    writer.write_scanlines(dst.buffer())?;
    Ok(writer.finish()?)
}

pub fn save(folder: &Path, original: &Path, ext: &str, data: &[u8]) -> Result<PathBuf> {
    ensure!(matches!(ext, "jpg" | "jpeg"), "Extensión inválida");
    let stem = original
        .file_stem()
        .context("Nombre no válido")?
        .to_string_lossy();
    for seq in 1..=99999 {
        let suffix = if seq == 1 {
            String::new()
        } else {
            format!(" ({seq})")
        };
        let path = folder.join(format!("{stem}{suffix}.{ext}"));
        match fs::File::create_new(&path) {
            Ok(mut file) => {
                if let Err(e) = file.write_all(data).and_then(|_| file.flush()) {
                    drop(file);
                    let _ = fs::remove_file(&path);
                    return Err(e.into());
                }
                return Ok(path);
            }
            Err(e) if e.kind() == ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e.into()),
        }
    }
    anyhow::bail!("No se encontró un nombre disponible")
}

#[cfg(test)]
mod tests {
    use super::*;
    const SIZE: Size = Size {
        width: 111,
        height: 96,
        quality: 85,
    };
    const EDIT: Crop = Crop {
        id: 1,
        x: 0.5,
        y: 0.5,
        zoom: 1.0,
        turn: 0,
    };

    #[test]
    fn ratio_preserves_circle_and_size() -> Result<()> {
        let image = RgbImage::from_fn(800, 400, |x, y| {
            let r = (x as f64 - 400.).hypot(y as f64 - 200.);
            image::Rgb([if r < 100. { 255 } else { 0 }; 3])
        });
        for turn in 0..4 {
            let jpeg = render(&image, Crop { turn, ..EDIT }, SIZE)?;
            let output = image::load_from_memory(&jpeg)?.into_luma8();
            assert_eq!(output.dimensions(), (111, 96));
            let width = (0..111)
                .filter(|&x| output.get_pixel(x, 48)[0] > 128)
                .count();
            let height = (0..96)
                .filter(|&y| output.get_pixel(55, y)[0] > 128)
                .count();
            assert!(width.abs_diff(height) <= 1);
        }
        Ok(())
    }
    #[test]
    fn edges_zoom_and_quality() -> Result<()> {
        let image = RgbImage::from_fn(700, 500, |x, y| {
            image::Rgb([(x % 211) as u8, (y % 233) as u8, ((x * y) % 127) as u8])
        });
        let edit = Crop {
            x: 0.,
            y: 1.,
            zoom: 1.42,
            ..EDIT
        };
        let low = render(
            &image,
            edit,
            Size {
                quality: 35,
                ..SIZE
            },
        )?;
        let high = render(
            &image,
            edit,
            Size {
                quality: 96,
                ..SIZE
            },
        )?;
        assert!(low.len() < high.len());
        assert_eq!(
            high,
            render(
                &image,
                edit,
                Size {
                    quality: 96,
                    ..SIZE
                }
            )?
        );
        assert!(render(&image, edit, Size { width: 0, ..SIZE }).is_err());
        assert!(
            render(
                &image,
                edit,
                Size {
                    height: 8193,
                    ..SIZE
                }
            )
            .is_err()
        );
        Ok(())
    }
    #[test]
    fn no_overwrite_and_extensions() -> Result<()> {
        let dir = std::env::temp_dir().join(format!(
            "idphoto-test-{}-{:?}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)?
                .as_nanos()
        ));
        fs::create_dir(&dir)?;
        let original = dir.join("María.jpg");
        fs::write(&original, b"original")?;
        let a = save(&dir, &original, "jpg", b"primera")?;
        let b = save(&dir, &original, "jpeg", b"segunda")?;
        assert_eq!(fs::read(&original)?, b"original");
        assert_eq!(fs::read(&a)?, b"primera");
        assert_eq!(b.extension().unwrap(), "jpeg");
        for path in [original, a, b] {
            fs::remove_file(path)?
        }
        fs::remove_dir(dir)?;
        Ok(())
    }
    #[test]
    fn neutral_image_has_no_face() {
        assert!(faces(detector().as_mut(), &RgbImage::new(150, 110)).is_empty());
    }
    #[test]
    #[ignore = "requiere una foto de prueba en qa/portrait.jpg"]
    fn portrait() -> Result<()> {
        let photo = open(Path::new("qa/portrait.jpg"))?;
        let found = faces(detector().as_mut(), &photo);
        println!("{:?} {:?}", photo.dimensions(), found);
        assert!(!found.is_empty());
        let [x, y, w, h] = found[0];
        let fit = (photo.width() as f64 / 111.).min(photo.height() as f64 / 96.);
        let zoom = (0.51 * 96. * fit / (photo.height() as f64 * h))
            .min(0.68 * 111. * fit / (photo.width() as f64 * w))
            .max(1.);
        let bytes = render(
            &photo,
            Crop {
                x: x + w / 2.,
                y: y + h / 2.,
                zoom,
                ..EDIT
            },
            SIZE,
        )?;
        println!("{} bytes", bytes.len());
        fs::write("qa/crop.jpg", bytes)?;
        Ok(())
    }
}
