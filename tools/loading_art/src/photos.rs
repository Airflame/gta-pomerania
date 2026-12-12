//! The photos of the collage: which ones (with their credits), downloading them from Wikimedia
//! Commons, and cropping them to a panel.

use image::{imageops, RgbImage};
use std::path::Path;

/// Download width of the photos (Commons scales them on its side).
const PHOTO_WIDTH: u32 = 1600;
const FILE_PATH_URL: &str = "https://commons.wikimedia.org/wiki/Special:FilePath";
const FILE_PAGE_URL: &str = "https://commons.wikimedia.org/wiki/File:";
const USER_AGENT: &str = "gta-pomerania-loading-art/0.1";
/// Pause after each download, to be gentle with the Commons servers.
const DOWNLOAD_PAUSE: std::time::Duration = std::time::Duration::from_secs(2);
/// Bytes that stay as they are in a file name in a URL (besides letters and digits).
const URL_SAFE: &[u8] = b"-_.~(),";

pub struct Photo {
    /// file name on Wikimedia Commons
    pub file: &'static str,
    pub caption: &'static str,
    author: &'static str,
    license: &'static str,
    /// point of the photo (0..1) put in the middle of the panel, and how far to zoom in past "cover"
    pub focus: (f32, f32),
    pub zoom: f32,
}

/// The photos of the eight panels, the four above the divider first, left to right.
pub const PHOTOS: [Photo; 8] = [
    Photo { file: "Koszalin katedra (01).jpg", caption: "Katedra", author: "Kapitel", license: "CC BY-SA 3.0 PL", focus: (0.62, 0.42), zoom: 1.15 },
    Photo { file: "After sunset in Mielno, Poland.jpg", caption: "Mielno beach", author: "Kaworu1992", license: "CC BY-SA 4.0", focus: (0.5, 0.5), zoom: 1.0 },
    Photo { file: "Koszalin radnice 1.jpg", caption: "Ratusz, Rynek Staromiejski", author: "VitVit", license: "CC BY-SA 4.0", focus: (0.54, 0.5), zoom: 1.05 },
    Photo { file: "Koszalin University of Technology 2010-08.jpg", caption: "Politechnika Koszalińska", author: "JDavid", license: "CC BY-SA 3.0", focus: (0.45, 0.45), zoom: 1.1 },
    Photo { file: "Koszalin, ulica Zwycięstwa.jpg", caption: "ulica Zwycięstwa", author: "Marcin.pw", license: "CC BY-SA 4.0", focus: (0.5, 0.55), zoom: 1.0 },
    Photo { file: "Mielno aerial.jpg", caption: "Mielno and Jezioro Jamno", author: "Petrb", license: "CC BY-SA 4.0", focus: (0.45, 0.5), zoom: 1.0 },
    Photo { file: "Koszalin - Amfiteatr.jpg", caption: "Amfiteatr", author: "Radosław Drożdżewski (Zwiadowca21)", license: "CC BY-SA 3.0", focus: (0.5, 0.42), zoom: 1.0 },
    Photo { file: "Koszalin - dworzec kolejowy (10).jpg", caption: "Dworzec PKP", author: "Dariusz Sieczkowski", license: "CC BY-SA 4.0", focus: (0.45, 0.4), zoom: 1.1 },
];

/// The photo `file`, downloaded into `cache` the first time.
pub fn load(cache: &Path, file: &str) -> RgbImage {
    let path = cache.join(file.replace(' ', "_"));
    if !path.exists() {
        let url = format!("{FILE_PATH_URL}/{}?width={PHOTO_WIDTH}", url_encode(file));
        println!("downloading {file}");
        let partial = path.with_extension("part");
        let status = std::process::Command::new("curl")
            .args(["-sSfL", "--retry", "3", "-A", USER_AGENT, "-o"])
            .arg(&partial)
            .arg(&url)
            .status()
            .expect("run curl");
        assert!(status.success(), "download failed: {url}");
        std::fs::rename(&partial, &path).expect("move the download into place");
        std::thread::sleep(DOWNLOAD_PAUSE);
    }
    image::open(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display())).to_rgb8()
}

/// A Commons file name as it appears in its URLs.
fn url_encode(file: &str) -> String {
    let mut encoded = String::new();
    for byte in file.replace(' ', "_").bytes() {
        if byte.is_ascii_alphanumeric() || URL_SAFE.contains(&byte) {
            encoded.push(byte as char);
        } else {
            encoded.push_str(&format!("%{byte:02X}"));
        }
    }
    encoded
}

/// Crops the photo to cover a `width` x `height` panel around the focus point.
pub fn fit(photo: &RgbImage, width: u32, height: u32, focus: (f32, f32), zoom: f32) -> RgbImage {
    let (photo_width, photo_height) = (photo.width() as f32, photo.height() as f32);
    let scale = (width as f32 / photo_width).max(height as f32 / photo_height) * zoom;
    let (crop_width, crop_height) = ((width as f32 / scale).min(photo_width), (height as f32 / scale).min(photo_height));
    let crop_left = (focus.0 * photo_width - crop_width * 0.5).clamp(0.0, photo_width - crop_width);
    let crop_top = (focus.1 * photo_height - crop_height * 0.5).clamp(0.0, photo_height - crop_height);
    let crop = imageops::crop_imm(photo, crop_left as u32, crop_top as u32, crop_width as u32, crop_height as u32).to_image();
    imageops::resize(&crop, width, height, imageops::FilterType::Lanczos3)
}

/// Writes the credits of the photos (a Markdown table) to `path`.
pub fn write_credits(path: &Path) {
    let mut credits = String::from(
        "# Loading screen credits\n\n\
         `loading.png` is a collage of the photos below, redrawn by `tools/loading_art`. Like the photos, it is licensed\n\
         under [CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/).\n\n\
         | Panel | Photo | Author | License |\n|---|---|---|---|\n",
    );
    for photo in &PHOTOS {
        credits += &format!("| {} | [{}]({FILE_PAGE_URL}{}) | {} | {} |\n", photo.caption, photo.file, url_encode(photo.file), photo.author, photo.license);
    }
    std::fs::write(path, credits).expect("write the credits");
    println!("wrote {}", path.display());
}
