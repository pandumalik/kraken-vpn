fn main() {
    #[cfg(windows)]
    embed_windows_icon();
}

#[cfg(windows)]
fn embed_windows_icon() {
    use std::fs::File;
    use std::io::{Cursor, Write};
    use std::path::{Path, PathBuf};

    println!("cargo:rerun-if-changed=icon-2.png");

    let icon_png = Path::new("icon-2.png");
    if !icon_png.is_file() {
        return;
    }

    let out_dir = PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR not set"));
    let ico_path = out_dir.join("kraken-vpn.ico");

    let img = image::open(icon_png).expect("failed to open icon-2.png");
    let sizes: &[u32] = &[16, 32, 48, 256];
    let mut frames: Vec<(u32, Vec<u8>)> = Vec::with_capacity(sizes.len());

    for &size in sizes {
        let resized = img.resize_exact(size, size, image::imageops::FilterType::Lanczos3);
        let mut png_bytes = Cursor::new(Vec::new());
        resized
            .write_to(&mut png_bytes, image::ImageFormat::Png)
            .expect("failed to encode PNG icon frame");
        frames.push((size, png_bytes.into_inner()));
    }

    let mut ico = File::create(&ico_path).expect("failed to create kraken-vpn.ico");
    let count = frames.len() as u16;
    ico.write_all(&0u16.to_le_bytes()).unwrap();
    ico.write_all(&1u16.to_le_bytes()).unwrap();
    ico.write_all(&count.to_le_bytes()).unwrap();

    let mut offset: u32 = 6 + (frames.len() as u32) * 16;
    for (size, data) in &frames {
        let dim = if *size >= 256 { 0u8 } else { *size as u8 };
        ico.write_all(&[dim, dim, 0, 0]).unwrap();
        ico.write_all(&1u16.to_le_bytes()).unwrap();
        ico.write_all(&32u16.to_le_bytes()).unwrap();
        ico.write_all(&(data.len() as u32).to_le_bytes()).unwrap();
        ico.write_all(&offset.to_le_bytes()).unwrap();
        offset += data.len() as u32;
    }
    for (_, data) in &frames {
        ico.write_all(data).unwrap();
    }
    drop(ico);

    let mut res = winresource::WindowsResource::new();
    res.set_icon(ico_path.to_str().expect("valid UTF-8 ico path"));
    res.set("ProductName", "Kraken VPN");
    res.set(
        "FileDescription",
        "Kraken VPN — Multi-Protocol Desktop VPN Manager",
    );
    res.compile().expect("failed to compile Windows resources");
}
