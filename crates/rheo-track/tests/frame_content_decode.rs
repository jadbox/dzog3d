use std::path::PathBuf;

use image::{Rgba, RgbaImage};

#[test]
fn mask_frame_file_decodes_mislabeled_png_content() {
    let mut path: PathBuf = std::env::temp_dir();
    path.push(format!("rheo_mask_frame_content_{}.jpg", std::process::id()));
    let mut image = RgbaImage::new(4, 3);
    for pixel in image.pixels_mut() {
        *pixel = Rgba([40, 80, 120, 255]);
    }
    image
        .save_with_format(&path, image::ImageFormat::Png)
        .expect("write png bytes under .jpg name");
    let mut mask = vec![false; 12];
    mask[5] = true;
    let result = rheo_track::observer::mask_frame_file(&path, &mask, 4, 3);
    let bytes = std::fs::read(&path).expect("read masked frame");
    let decoded = image::load_from_memory(&bytes).expect("decode by content");
    let _ = std::fs::remove_file(&path);
    result.expect("PNG bytes named .jpg must decode by content, not extension");
    assert_eq!(decoded.to_rgba8().get_pixel(1, 1)[3], 0);
    assert_eq!(decoded.to_rgba8().get_pixel(0, 0)[3], 255);
}
