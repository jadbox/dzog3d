//! Ingest field evidence.
//!
//! `rheo-ingest` carries the panel, illuminant, sun, and lamp estimators plus
//! the one quaternion-to-rotation convention (`rot`) they share. It does not
//! read sparse or dense reconstruction artifacts.

pub mod illuminant;
pub mod lamp;
pub mod panel;
pub mod rot;
pub mod stage;
pub mod sun;

#[cfg(test)]
mod tests {
    /// A clip must not fail on its container. The formats a game capture may
    /// arrive in are all loadable; the engine is not allowed to know the game,
    /// and it is not allowed to know the encoder either.
    #[test]
    fn every_capture_container_loads() {
        let dir = std::env::temp_dir().join("rheo_ingest_formats");
        std::fs::create_dir_all(&dir).expect("temp dir");
        let frame = image::RgbImage::from_fn(8, 8, |x, y| {
            image::Rgb([(x * 30) as u8, (y * 30) as u8, 128])
        });
        for format in [
            image::ImageFormat::Png,
            image::ImageFormat::Jpeg,
            image::ImageFormat::Bmp,
            image::ImageFormat::Tga,
            image::ImageFormat::WebP,
            image::ImageFormat::Gif,
        ] {
            let path = dir.join(format!("frame.{:?}", format));
            frame.save_with_format(&path, format).expect("write frame");
            let loaded = image::open(&path).expect("load frame");
            assert_eq!((loaded.width(), loaded.height()), (8, 8), "{format:?}");
        }
    }
}
