//! Builds the elevation grid the game drapes the city over (`assets/koszalin_dem.bin`) from the
//! public Terrarium elevation tiles (Mapzen / AWS Open Data "Terrain Tiles", no key needed).
//!
//!     dem [--query scripts/query.overpassql] [--margin 3000] [--out assets/koszalin_dem.bin] [--preview dem.png]
//!
//! The area is the `[bbox:s,w,n,e]` of the query file plus a margin in metres on every side (the
//! game's ground reaches a few kilometres beyond the city). Tiles of zoom 13 (about 11 m per pixel
//! here) are downloaded once with `curl` into `target/dem-tiles` and averaged 2 x 2, giving a grid of
//! about 22 m, which is still finer than the 25-30 m of the underlying survey data.
//!
//! Output, little endian: `KDEM`, u32 version (1), u32 zoom, u32 x0, u32 y0, u32 width, u32 height,
//! then width x height i16 heights in decimetres, row by row from the north. Sample (i, j) is the
//! centre of Web Mercator pixel (x0 + i, y0 + j) at that zoom (256 pixels per tile).

use std::f64::consts::PI;
use std::io::Write;
use std::path::{Path, PathBuf};

const TILE_ZOOM: u32 = 13;
const URL: &str = "https://s3.amazonaws.com/elevation-tiles-prod/terrarium";

/// Global Web Mercator pixel coordinates at `zoom`.
fn to_pixel(lat: f64, lon: f64, zoom: u32) -> (f64, f64) {
    let n = 256.0 * (1u64 << zoom) as f64;
    let x = (lon + 180.0) / 360.0 * n;
    let r = lat.to_radians();
    let y = (1.0 - (r.tan() + 1.0 / r.cos()).ln() / PI) / 2.0 * n;
    (x, y)
}

fn read_bbox(query: &Path) -> [f64; 4] {
    let text = std::fs::read_to_string(query).unwrap_or_else(|e| panic!("{}: {e}", query.display()));
    let start = text.find("[bbox:").expect("no [bbox:s,w,n,e] in the query file") + 6;
    let end = start + text[start..].find(']').expect("unterminated [bbox:");
    let v: Vec<f64> = text[start..end].split(',').map(|s| s.trim().parse().expect("bbox number")).collect();
    assert_eq!(v.len(), 4, "bbox needs s,w,n,e");
    [v[0], v[1], v[2], v[3]]
}

fn tile(cache: &Path, x: u32, y: u32) -> image::RgbImage {
    let path = cache.join(format!("{TILE_ZOOM}_{x}_{y}.png"));
    if !path.exists() {
        let url = format!("{URL}/{TILE_ZOOM}/{x}/{y}.png");
        println!("downloading {url}");
        let tmp = path.with_extension("part");
        let status = std::process::Command::new("curl")
            .args(["-sSfL", "--retry", "3", "-A", "gta-pomerania-dem/0.1", "-o"])
            .arg(&tmp)
            .arg(&url)
            .status()
            .expect("run curl");
        assert!(status.success(), "download failed: {url}");
        std::fs::rename(&tmp, &path).expect("move the download into place");
    }
    image::open(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display())).to_rgb8()
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let arg = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned();
    let query = PathBuf::from(arg("--query").unwrap_or_else(|| "scripts/query.overpassql".into()));
    let margin: f64 = arg("--margin").map(|m| m.parse().expect("--margin metres")).unwrap_or(3000.0);
    let out = PathBuf::from(arg("--out").unwrap_or_else(|| "assets/koszalin_dem.bin".into()));
    let cache = PathBuf::from("target/dem-tiles");
    std::fs::create_dir_all(&cache).expect("create target/dem-tiles");

    let [s, w, n, e] = read_bbox(&query);
    let dlat = margin / 111_220.0;
    let dlon = margin / (111_320.0 * ((s + n) * 0.5).to_radians().cos());
    let (s, w, n, e) = (s - dlat, w - dlon, n + dlat, e + dlon);
    println!("area {s:.4}..{n:.4} N, {w:.4}..{e:.4} E");

    // output grid: pixels of zoom TILE_ZOOM - 1, each the mean of 2 x 2 tile pixels
    let zoom = TILE_ZOOM - 1;
    let (x0, y0) = to_pixel(n, w, zoom);
    let (x1, y1) = to_pixel(s, e, zoom);
    let (x0, y0, x1, y1) = (x0.floor() as u32, y0.floor() as u32, x1.ceil() as u32, y1.ceil() as u32);
    let (gw, gh) = (x1 - x0, y1 - y0);
    println!("grid {gw} x {gh} at zoom {zoom}");

    // source pixels 2*x0 .. 2*x1 at TILE_ZOOM
    let (sx0, sy0, sx1, sy1) = (2 * x0, 2 * y0, 2 * x1, 2 * y1);
    let (sw, sh) = ((sx1 - sx0) as usize, (sy1 - sy0) as usize);
    let mut src = vec![0f32; sw * sh];
    for ty in sy0 / 256..=(sy1 - 1) / 256 {
        for tx in sx0 / 256..=(sx1 - 1) / 256 {
            let img = tile(&cache, tx, ty);
            for (px, py, p) in img.enumerate_pixels() {
                let (gx, gy) = (tx * 256 + px, ty * 256 + py);
                if gx < sx0 || gy < sy0 || gx >= sx1 || gy >= sy1 {
                    continue;
                }
                let h = p[0] as f32 * 256.0 + p[1] as f32 + p[2] as f32 / 256.0 - 32768.0;
                src[(gy - sy0) as usize * sw + (gx - sx0) as usize] = h;
            }
        }
    }
    let mut grid = vec![0i16; (gw * gh) as usize];
    let (mut lo, mut hi) = (f32::MAX, f32::MIN);
    for j in 0..gh as usize {
        for i in 0..gw as usize {
            let at = |dx: usize, dy: usize| src[(2 * j + dy) * sw + 2 * i + dx];
            let h = (at(0, 0) + at(1, 0) + at(0, 1) + at(1, 1)) * 0.25;
            lo = lo.min(h);
            hi = hi.max(h);
            grid[j * gw as usize + i] = (h * 10.0).round().clamp(-32000.0, 32000.0) as i16;
        }
    }
    println!("heights {lo:.1} .. {hi:.1} m");

    let mut f = std::io::BufWriter::new(std::fs::File::create(&out).unwrap_or_else(|e| panic!("{}: {e}", out.display())));
    f.write_all(b"KDEM").unwrap();
    for v in [1, zoom, x0, y0, gw, gh] {
        f.write_all(&v.to_le_bytes()).unwrap();
    }
    for h in &grid {
        f.write_all(&h.to_le_bytes()).unwrap();
    }
    f.flush().unwrap();
    println!("wrote {}", out.display());

    // optional shaded relief, to check the data by eye
    if let Some(p) = arg("--preview") {
        let mut img = image::GrayImage::new(gw, gh);
        let at = |i: i64, j: i64| grid[(j.clamp(0, gh as i64 - 1) * gw as i64 + i.clamp(0, gw as i64 - 1)) as usize] as f32 * 0.1;
        for j in 0..gh as i64 {
            for i in 0..gw as i64 {
                let (dx, dy) = (at(i + 1, j) - at(i - 1, j), at(i, j + 1) - at(i, j - 1));
                let shade = 0.5 + (-dx + dy) * 0.08;
                let tone = (at(i, j) - lo) / (hi - lo).max(1.0);
                let v = (shade * 0.6 + tone * 0.5).clamp(0.0, 1.0);
                img.put_pixel(i as u32, j as u32, image::Luma([(v * 255.0) as u8]));
            }
        }
        img.save(&p).expect("save preview");
        println!("preview {p}");
    }
}
