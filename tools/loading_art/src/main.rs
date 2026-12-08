//! Builds the loading screen background, `assets/loading.png`: a collage of photos of Koszalin and the coast
//! from Wikimedia Commons, redrawn in the neon-sunset look of the game (painterly smoothing, posterized
//! colours, sunset skies, ink outlines and halftone shadows), with slanted comic-book panels.
//!
//! Run from anywhere: `cargo run --release --manifest-path tools/loading_art/Cargo.toml`.
//! The photos are downloaded once with `curl` into `target/loading-photos`. The credits for the photos
//! (all CC BY-SA, so the collage is CC BY-SA 4.0 as well) are written to `assets/loading-credits.md`.

use image::{imageops, Rgb, RgbImage};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};

const W: u32 = 1920;
const H: u32 = 1080;
/// Download size of the photos (Commons scales them on its side).
const PHOTO_WIDTH: u32 = 1600;
/// half the width of the black gutter between panels, and the cream rule inside it
const GUTTER: f32 = 6.0;
const RULE: f32 = 2.5;

struct Photo {
    /// file name on Wikimedia Commons
    file: &'static str,
    caption: &'static str,
    author: &'static str,
    license: &'static str,
    /// point of the photo (0..1) put in the middle of the panel, and how far to zoom in past "cover"
    focus: (f32, f32),
    zoom: f32,
}

const PHOTOS: [Photo; 8] = [
    Photo { file: "Koszalin katedra (01).jpg", caption: "Katedra", author: "Kapitel", license: "CC BY-SA 3.0 PL", focus: (0.62, 0.42), zoom: 1.15 },
    Photo { file: "After sunset in Mielno, Poland.jpg", caption: "Mielno beach", author: "Kaworu1992", license: "CC BY-SA 4.0", focus: (0.5, 0.5), zoom: 1.0 },
    Photo { file: "Koszalin radnice 1.jpg", caption: "Ratusz, Rynek Staromiejski", author: "VitVit", license: "CC BY-SA 4.0", focus: (0.54, 0.5), zoom: 1.05 },
    Photo { file: "Koszalin University of Technology 2010-08.jpg", caption: "Politechnika Koszalińska", author: "JDavid", license: "CC BY-SA 3.0", focus: (0.45, 0.45), zoom: 1.1 },
    Photo { file: "Koszalin, ulica Zwycięstwa.jpg", caption: "ulica Zwycięstwa", author: "Marcin.pw", license: "CC BY-SA 4.0", focus: (0.5, 0.55), zoom: 1.0 },
    Photo { file: "Mielno aerial.jpg", caption: "Mielno and Jezioro Jamno", author: "Petrb", license: "CC BY-SA 4.0", focus: (0.45, 0.5), zoom: 1.0 },
    Photo { file: "Koszalin - Amfiteatr.jpg", caption: "Amfiteatr", author: "Radosław Drożdżewski (Zwiadowca21)", license: "CC BY-SA 3.0", focus: (0.5, 0.42), zoom: 1.0 },
    Photo { file: "Koszalin - dworzec kolejowy (10).jpg", caption: "Dworzec PKP", author: "Dariusz Sieczkowski", license: "CC BY-SA 4.0", focus: (0.45, 0.4), zoom: 1.1 },
];

type V2 = (f32, f32);
type Line = (V2, V2);

fn main() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let cache = root.join("target/loading-photos");
    std::fs::create_dir_all(&cache).expect("create the photo cache");

    // panel layout: a slanted divider across the screen, four panels above and four below it
    let big = 60.0;
    let top: Line = ((0.0, -big), (1.0, -big));
    let bottom: Line = ((0.0, H as f32 + big), (1.0, H as f32 + big));
    let left: Line = ((-big, 0.0), (-big, 1.0));
    let right: Line = ((W as f32 + big, 0.0), (W as f32 + big, 1.0));
    let div: Line = ((0.0, 600.0), (W as f32, 505.0));
    let t = |x0: f32, x1: f32| -> Line { ((x0, 0.0), (x1, 560.0)) };
    let b = |x0: f32, x1: f32| -> Line { ((x0, 560.0), (x1, H as f32)) };
    let (v1, v2, v3) = (t(505.0, 462.0), t(1015.0, 1062.0), t(1445.0, 1398.0));
    let (w1, w2, w3) = (b(590.0, 545.0), b(1085.0, 1128.0), b(1502.0, 1462.0));
    // each panel: its boundary lines in order around it, and the photo it shows
    let panels: [([Line; 4], usize); 8] = [
        ([top, v1, div, left], 0),
        ([top, v2, div, v1], 1),
        ([top, v3, div, v2], 2),
        ([top, right, div, v3], 3),
        ([div, w1, bottom, left], 4),
        ([div, w2, bottom, w1], 5),
        ([div, w3, bottom, w2], 6),
        ([div, right, bottom, w3], 7),
    ];

    let mut canvas = RgbImage::from_pixel(W, H, Rgb([10, 4, 16]));
    let mut dist = vec![f32::NEG_INFINITY; (W * H) as usize];
    for (lines, photo_idx) in panels.iter() {
        let poly: Vec<V2> = (0..4).map(|i| intersect(lines[(i + 3) % 4], lines[i])).collect();
        let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for p in &poly {
            x0 = x0.min(p.0);
            y0 = y0.min(p.1);
            x1 = x1.max(p.0);
            y1 = y1.max(p.1);
        }
        let (bx0, by0) = (x0.max(0.0) as u32, y0.max(0.0) as u32);
        let (bx1, by1) = ((x1.ceil() as u32).min(W), (y1.ceil() as u32).min(H));
        let (bw, bh) = (bx1 - bx0, by1 - by0);

        let photo = &PHOTOS[*photo_idx];
        let src = load_photo(&cache, photo.file);
        let tile = stylize(&fit(&src, bw, bh, photo.focus, photo.zoom));
        println!("{:<28} {}x{}", photo.caption, bw, bh);

        let centroid = poly.iter().fold((0.0, 0.0), |a, p| (a.0 + p.0 * 0.25, a.1 + p.1 * 0.25));
        let edges: Vec<(V2, f32)> = lines.iter().map(|l| inward_edge(*l, centroid)).collect();
        for y in by0..by1 {
            for x in bx0..bx1 {
                let p = (x as f32 + 0.5, y as f32 + 0.5);
                let d = edges.iter().map(|(n, c)| n.0 * p.0 + n.1 * p.1 - c).fold(f32::MAX, f32::min);
                let i = (y * W + x) as usize;
                if d <= dist[i] {
                    continue;
                }
                dist[i] = d;
                let px = tile.get_pixel(x - bx0, y - by0).0;
                let gutter = [10.0, 4.0, 16.0];
                let rule = [255.0, 236.0, 214.0];
                // black gutter, then a thin cream rule, then the picture (anti-aliased transitions)
                let a_rule = smoothstep(GUTTER - 0.5, GUTTER + 0.5, d);
                let a_pic = smoothstep(GUTTER + RULE - 0.5, GUTTER + RULE + 0.5, d);
                let mut c = [0u8; 3];
                for k in 0..3 {
                    let v = gutter[k] + (rule[k] - gutter[k]) * a_rule;
                    c[k] = (v + (px[k] as f32 - v) * a_pic).round() as u8;
                }
                canvas.put_pixel(x, y, Rgb(c));
            }
        }
    }

    let out = root.join("assets/loading.png");
    canvas.save(&out).expect("write assets/loading.png");
    println!("wrote {}", out.display());
    write_credits(&root.join("assets/loading-credits.md"));
}

fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn intersect(a: Line, b: Line) -> V2 {
    let (p, r) = (a.0, (a.1 .0 - a.0 .0, a.1 .1 - a.0 .1));
    let (q, s) = (b.0, (b.1 .0 - b.0 .0, b.1 .1 - b.0 .1));
    let den = r.0 * s.1 - r.1 * s.0;
    let t = ((q.0 - p.0) * s.1 - (q.1 - p.1) * s.0) / den;
    (p.0 + r.0 * t, p.1 + r.1 * t)
}

/// Unit normal of the line pointing towards `inside`, and the offset: n·p - c is the signed distance.
fn inward_edge(l: Line, inside: V2) -> (V2, f32) {
    let d = (l.1 .0 - l.0 .0, l.1 .1 - l.0 .1);
    let len = (d.0 * d.0 + d.1 * d.1).sqrt();
    let mut n = (-d.1 / len, d.0 / len);
    let mut c = n.0 * l.0 .0 + n.1 * l.0 .1;
    if n.0 * inside.0 + n.1 * inside.1 - c < 0.0 {
        n = (-n.0, -n.1);
        c = -c;
    }
    (n, c)
}

fn load_photo(cache: &Path, file: &str) -> RgbImage {
    let path = cache.join(file.replace(' ', "_"));
    if !path.exists() {
        let url = format!("https://commons.wikimedia.org/wiki/Special:FilePath/{}?width={PHOTO_WIDTH}", url_encode(file));
        println!("downloading {file}");
        let tmp = path.with_extension("part");
        let status = std::process::Command::new("curl")
            .args(["-sSfL", "--retry", "3", "-A", "gta-pomerania-loading-art/0.1", "-o"])
            .arg(&tmp)
            .arg(&url)
            .status()
            .expect("run curl");
        assert!(status.success(), "download failed: {url}");
        std::fs::rename(&tmp, &path).expect("move the download into place");
        // be gentle with the Commons servers
        std::thread::sleep(std::time::Duration::from_secs(2));
    }
    image::open(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display())).to_rgb8()
}

fn url_encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.replace(' ', "_").bytes() {
        if b.is_ascii_alphanumeric() || b"-_.~(),".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// Crops the photo to cover a `w`×`h` panel around the focus point.
fn fit(src: &RgbImage, w: u32, h: u32, focus: (f32, f32), zoom: f32) -> RgbImage {
    let (pw, ph) = (src.width() as f32, src.height() as f32);
    let scale = (w as f32 / pw).max(h as f32 / ph) * zoom;
    let (cw, ch) = ((w as f32 / scale).min(pw), (h as f32 / scale).min(ph));
    let cx = (focus.0 * pw - cw * 0.5).clamp(0.0, pw - cw);
    let cy = (focus.1 * ph - ch * 0.5).clamp(0.0, ph - ch);
    let crop = imageops::crop_imm(src, cx as u32, cy as u32, cw as u32, ch as u32).to_image();
    imageops::resize(&crop, w, h, imageops::FilterType::Lanczos3)
}

type Px = [f32; 3];

fn lum(c: Px) -> f32 {
    0.299 * c[0] + 0.587 * c[1] + 0.114 * c[2]
}

fn mix(a: Px, b: Px, t: f32) -> Px {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

fn hex(v: u32) -> Px {
    [((v >> 16) & 255) as f32 / 255.0, ((v >> 8) & 255) as f32 / 255.0, (v & 255) as f32 / 255.0]
}

fn gradient(stops: &[(f32, u32)], t: f32) -> Px {
    let t = t.clamp(0.0, 1.0);
    for w in stops.windows(2) {
        if t <= w[1].0 {
            return mix(hex(w[0].1), hex(w[1].1), (t - w[0].0) / (w[1].0 - w[0].0));
        }
    }
    hex(stops[stops.len() - 1].1)
}

/// sunset gradient map for the shading of everything that is not sky
const SHADE: [(f32, u32); 6] = [(0.0, 0x14052a), (0.25, 0x4a1466), (0.5, 0xb8327a), (0.7, 0xff6f5a), (0.86, 0xffbe6e), (1.0, 0xfff4d6)];
/// sky from the top of the panel to the horizon
const SKY: [(f32, u32); 5] = [(0.0, 0x2a0d57), (0.3, 0x6b1f86), (0.6, 0xe0457f), (0.85, 0xff8a5c), (1.0, 0xffc773)];

fn rgb_to_hsv(c: Px) -> Px {
    let max = c[0].max(c[1]).max(c[2]);
    let min = c[0].min(c[1]).min(c[2]);
    let d = max - min;
    let h = if d < 1e-6 {
        0.0
    } else if max == c[0] {
        60.0 * ((c[1] - c[2]) / d).rem_euclid(6.0)
    } else if max == c[1] {
        60.0 * ((c[2] - c[0]) / d + 2.0)
    } else {
        60.0 * ((c[0] - c[1]) / d + 4.0)
    };
    [h, if max > 0.0 { d / max } else { 0.0 }, max]
}

fn hsv_to_rgb(c: Px) -> Px {
    let (h, s, v) = (c[0].rem_euclid(360.0), c[1].clamp(0.0, 1.0), c[2].clamp(0.0, 1.0));
    let cc = v * s;
    let x = cc * (1.0 - ((h / 60.0).rem_euclid(2.0) - 1.0).abs());
    let (r, g, b) = match (h / 60.0) as u32 {
        0 => (cc, x, 0.0),
        1 => (x, cc, 0.0),
        2 => (0.0, cc, x),
        3 => (0.0, x, cc),
        4 => (x, 0.0, cc),
        _ => (cc, 0.0, x),
    };
    let m = v - cc;
    [r + m, g + m, b + m]
}

/// Kuwahara filter: every pixel takes the mean of the least varied of its four neighbouring quadrants.
/// Flattens texture into painted patches while keeping the edges sharp.
fn kuwahara(img: &[Px], w: usize, h: usize, r: usize) -> Vec<Px> {
    // summed-area tables of the colour and of the squared luminance
    let (sw, sh) = (w + 1, h + 1);
    let mut s = vec![[0f64; 4]; sw * sh];
    for y in 0..h {
        let mut row = [0f64; 4];
        for x in 0..w {
            let c = img[y * w + x];
            let l = lum(c) as f64;
            row[0] += c[0] as f64;
            row[1] += c[1] as f64;
            row[2] += c[2] as f64;
            row[3] += l * l;
            let above = s[y * sw + x + 1];
            s[(y + 1) * sw + x + 1] = [above[0] + row[0], above[1] + row[1], above[2] + row[2], above[3] + row[3]];
        }
    }
    let rect = |x0: usize, y0: usize, x1: usize, y1: usize| -> [f64; 4] {
        let (a, b, c, d) = (s[y0 * sw + x0], s[y0 * sw + x1], s[y1 * sw + x0], s[y1 * sw + x1]);
        [d[0] - b[0] - c[0] + a[0], d[1] - b[1] - c[1] + a[1], d[2] - b[2] - c[2] + a[2], d[3] - b[3] - c[3] + a[3]]
    };
    let mut out = vec![[0f32; 3]; w * h];
    for y in 0..h {
        for x in 0..w {
            let (xl, xr) = (x.saturating_sub(r), (x + r + 1).min(w));
            let (yt, yb) = (y.saturating_sub(r), (y + r + 1).min(h));
            let mut best = (f64::MAX, [0f32; 3]);
            for (x0, x1, y0, y1) in [(xl, x + 1, yt, y + 1), (x, xr, yt, y + 1), (xl, x + 1, y, yb), (x, xr, y, yb)] {
                let n = ((x1 - x0) * (y1 - y0)) as f64;
                let q = rect(x0, y0, x1, y1);
                let m = [q[0] / n, q[1] / n, q[2] / n];
                let ml = 0.299 * m[0] + 0.587 * m[1] + 0.114 * m[2];
                let var = q[3] / n - ml * ml;
                if var < best.0 {
                    best = (var, [m[0] as f32, m[1] as f32, m[2] as f32]);
                }
            }
            out[y * w + x] = best.1;
        }
    }
    out
}

/// Pixels of the sky: bright and bluish or pale grey, connected to the top of the picture.
fn sky_mask(img: &[Px], w: usize, h: usize) -> Vec<bool> {
    let skyish = |c: Px| {
        let l = lum(c);
        let hsv = rgb_to_hsv(c);
        let blue = c[2] > c[0] + 0.04 && hsv[0] > 180.0 && hsv[0] < 260.0 && l > 0.3;
        // deep blue sky (polarised, or late in the day)
        let deep = c[2] > c[0] + 0.15 && hsv[0] > 190.0 && hsv[0] < 250.0 && hsv[1] > 0.5 && l > 0.1;
        let cloud = hsv[1] < 0.16 && l > 0.62;
        blue || deep || cloud
    };
    let mut mask = vec![false; w * h];
    let mut queue = VecDeque::new();
    // seed from a few rows: the very edge of a photo is often lighter or darker than the sky below it
    for i in 0..w * 6.min(h) {
        if skyish(img[i]) {
            mask[i] = true;
            queue.push_back(i);
        }
    }
    let max_y = h * 3 / 4;
    while let Some(i) = queue.pop_front() {
        let (x, y) = (i % w, i / w);
        let c = img[i];
        let mut visit = |j: usize| {
            let d = img[j];
            let diff = (c[0] - d[0]).abs() + (c[1] - d[1]).abs() + (c[2] - d[2]).abs();
            if !mask[j] && diff < 0.09 && skyish(d) {
                mask[j] = true;
                queue.push_back(j);
            }
        };
        if x > 0 {
            visit(i - 1);
        }
        if x + 1 < w {
            visit(i + 1);
        }
        if y > 0 {
            visit(i - w);
        }
        if y + 1 < max_y {
            visit(i + w);
        }
    }
    mask
}

/// Redraws a photo: painterly patches, sunset sky, posterized neon colours, ink lines and halftone shadows.
fn stylize(src: &RgbImage) -> RgbImage {
    let (w, h) = (src.width() as usize, src.height() as usize);
    let img: Vec<Px> = src.pixels().map(|p| [p.0[0] as f32 / 255.0, p.0[1] as f32 / 255.0, p.0[2] as f32 / 255.0]).collect();
    let painted = kuwahara(&kuwahara(&img, w, h, 4), w, h, 2);
    let sky = sky_mask(&painted, w, h);
    // the horizon of the sky gradient: the lowest sky pixel (or half the picture when there is no sky)
    let horizon = (0..w * h).filter(|&i| sky[i]).map(|i| i / w).max().unwrap_or(h / 2).max(h / 4) as f32;
    // soften the sky edge a little
    let soft = box_blur(&sky.iter().map(|&s| if s { 1.0 } else { 0.0 }).collect::<Vec<_>>(), w, h, 2);

    // ink: Sobel edges of the painted luminance
    let l: Vec<f32> = painted.iter().map(|&c| lum(c)).collect();
    let at = |x: isize, y: isize| l[(y.clamp(0, h as isize - 1) as usize) * w + x.clamp(0, w as isize - 1) as usize];

    let ink = hex(0x16051f);
    let levels = 5.0;
    let mut out = RgbImage::new(w as u32, h as u32);
    for y in 0..h {
        for x in 0..w {
            let i = y * w + x;
            let c = painted[i];
            let lv = l[i];

            // posterized value with soft steps between the bands
            let q = lv * levels;
            let band = (q.floor() + smoothstep(0.35, 0.65, q.fract())) / levels;
            let mut hsv = rgb_to_hsv(c);
            // foliage drifts to teal, water and glass to turquoise, reds to magenta, everything more saturated
            if hsv[0] > 65.0 && hsv[0] < 170.0 {
                hsv[0] += 28.0 * (1.0 - ((hsv[0] - 117.0) / 52.0).abs()).max(0.0);
            } else if hsv[0] >= 170.0 && hsv[0] < 250.0 {
                hsv[0] = 186.0 + (hsv[0] - 186.0) * 0.35;
                hsv[1] = hsv[1] * 1.3 + 0.1;
            } else if hsv[0] < 30.0 || hsv[0] > 330.0 {
                hsv[0] -= 10.0;
            }
            hsv[1] = (hsv[1] * 1.5 + 0.06).min(1.0);
            hsv[2] = (band * 1.1 + 0.07).min(1.0);
            let colour = hsv_to_rgb(hsv);
            let mapped = gradient(&SHADE, band);
            // grey things take the sunset map, colourful things keep most of their colour
            let mut p = mix(colour, mapped, 0.45 - 0.25 * hsv[1]);
            // purple shadows, warm light
            let shadow = (1.0 - lv).powi(2);
            p = mix(p, hex(0x2a0a4a), shadow * 0.28);

            // sky: sunset gradient, clouds kept as pink highlights
            let s = soft[i];
            if s > 0.0 {
                let t = (y as f32 / horizon).powf(0.85);
                let mut sk = gradient(&SKY, t);
                let cloud = smoothstep(0.62, 0.92, lv) * (1.0 - rgb_to_hsv(c)[1] * 2.0).max(0.0);
                sk = mix(sk, hex(0xffd6e4), cloud * 0.75);
                p = mix(p, sk, s);
            }

            // halftone dots in the shadows (45° screen)
            let (u, v) = ((x as f32 + y as f32) * 0.7071, (x as f32 - y as f32) * 0.7071);
            let period = 7.0;
            let (du, dv) = ((u / period).fract() - 0.5, (v / period).fract() - 0.5);
            let r = ((0.5 - lv) / 0.5).clamp(0.0, 1.0) * 0.42 * (1.0 - s);
            if (du * du + dv * dv).sqrt() < r {
                p = mix(p, hex(0x12031c), 0.45);
            }

            // ink outlines
            let (xi, yi) = (x as isize, y as isize);
            let gx = at(xi + 1, yi - 1) + 2.0 * at(xi + 1, yi) + at(xi + 1, yi + 1) - at(xi - 1, yi - 1) - 2.0 * at(xi - 1, yi) - at(xi - 1, yi + 1);
            let gy = at(xi - 1, yi + 1) + 2.0 * at(xi, yi + 1) + at(xi + 1, yi + 1) - at(xi - 1, yi - 1) - 2.0 * at(xi, yi - 1) - at(xi + 1, yi - 1);
            let edge = smoothstep(0.16, 0.42, (gx * gx + gy * gy).sqrt());
            p = mix(p, ink, edge * 0.85);

            // gentle vignette inside each panel
            let (nx, ny) = (x as f32 / w as f32 - 0.5, y as f32 / h as f32 - 0.5);
            let vig = 1.0 - (nx * nx + ny * ny) * 0.45;
            out.put_pixel(x as u32, y as u32, Rgb([to8(p[0] * vig), to8(p[1] * vig), to8(p[2] * vig)]));
        }
    }
    out
}

fn to8(v: f32) -> u8 {
    (v.clamp(0.0, 1.0) * 255.0).round() as u8
}

fn box_blur(m: &[f32], w: usize, h: usize, r: usize) -> Vec<f32> {
    let mut tmp = vec![0.0; w * h];
    let mut out = vec![0.0; w * h];
    for y in 0..h {
        for x in 0..w {
            let (a, b) = (x.saturating_sub(r), (x + r + 1).min(w));
            tmp[y * w + x] = m[y * w + a..y * w + b].iter().sum::<f32>() / (b - a) as f32;
        }
    }
    for y in 0..h {
        for x in 0..w {
            let (a, b) = (y.saturating_sub(r), (y + r + 1).min(h));
            out[y * w + x] = (a..b).map(|yy| tmp[yy * w + x]).sum::<f32>() / (b - a) as f32;
        }
    }
    out
}

fn write_credits(path: &Path) {
    let mut s = String::from(
        "# Loading screen credits\n\n\
         `loading.png` is a collage of the photos below, redrawn by `tools/loading_art`. Like the photos, it is licensed\n\
         under [CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/).\n\n\
         | Panel | Photo | Author | License |\n|---|---|---|---|\n",
    );
    for p in &PHOTOS {
        s += &format!(
            "| {} | [{}](https://commons.wikimedia.org/wiki/File:{}) | {} | {} |\n",
            p.caption,
            p.file,
            url_encode(p.file),
            p.author,
            p.license
        );
    }
    std::fs::write(path, s).expect("write the credits");
    println!("wrote {}", path.display());
}
