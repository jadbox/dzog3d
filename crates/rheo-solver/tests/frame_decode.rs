use std::path::PathBuf;

fn temp_dir(label: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "rheo_motor_chain_{label}_{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("frames")).unwrap();
    dir
}

fn write_png_named_jpg(path: &PathBuf, color: [u8; 3]) {
    let image = image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(
        64,
        64,
        image::Rgb(color),
    ));
    let mut file = std::fs::File::create(path).unwrap();
    image
        .write_to(&mut file, image::ImageFormat::Png)
        .unwrap();
}

#[test]
fn motor_chain_decodes_png_content_named_jpg() {
    let work = temp_dir("png_jpg");
    write_png_named_jpg(&work.join("frames/0001.jpg"), [120, 80, 40]);
    write_png_named_jpg(&work.join("frames/0002.jpg"), [120, 84, 44]);
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_motor_chain"))
        .arg(&work)
        .args(["--no-oracle", "--width", "16", "--chain", "2"])
        .output()
        .unwrap();
    let _ = std::fs::remove_dir_all(&work);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}
