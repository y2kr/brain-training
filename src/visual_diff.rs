use crate::model::ChoiceSource;
use image::{DynamicImage, GenericImageView, ImageReader, RgbaImage};
use std::collections::VecDeque;
use std::path::Path;

pub fn open_image_guessing_format(path: &Path) -> anyhow::Result<DynamicImage> {
    let reader = ImageReader::open(path)?.with_guessed_format()?;
    Ok(reader.decode()?)
}

#[derive(Debug, Clone)]
pub struct VisualComparison {
    pub matched_dimensions: Vec<String>,
    pub differed_dimensions: Vec<String>,
    pub detail_bullets: Vec<String>,
}

#[derive(Debug, Clone)]
struct TileFeatures {
    fg_pixels: usize,
    total_pixels: usize,
    bbox_w_frac: f32,
    bbox_h_frac: f32,
    centroid_x: f32,
    centroid_y: f32,
    mean_luma: f32,
    mean_sat: f32,
    mean_hue_deg: f32,
    is_chromatic: bool,
    components: usize,

    norm_mask: Vec<bool>,
}

pub fn load_choice_image(src: &ChoiceSource) -> anyhow::Result<RgbaImage> {
    match src {
        ChoiceSource::ImageFile(path) => {
            let img = open_image_guessing_format(path)?;
            Ok(img.to_rgba8())
        }
        ChoiceSource::SpriteGrid {
            sheet_path,
            col,
            row,
            cols,
            rows,
            inset_px,
        } => {
            let sheet = open_image_guessing_format(sheet_path)?;
            let (sw, sh) = sheet.dimensions();
            let cw = sw / (*cols).max(1);
            let ch = sh / (*rows).max(1);
            let x0 = (*col * cw).saturating_add(*inset_px).min(sw.saturating_sub(1));
            let y0 = (*row * ch).saturating_add(*inset_px).min(sh.saturating_sub(1));
            let x1 = ((*col + 1) * cw).saturating_sub(*inset_px).min(sw);
            let y1 = ((*row + 1) * ch).saturating_sub(*inset_px).min(sh);
            let w = x1.saturating_sub(x0).max(1);
            let h = y1.saturating_sub(y0).max(1);
            let cropped: DynamicImage = sheet.crop_imm(x0, y0, w, h);
            Ok(cropped.to_rgba8())
        }
    }
}

fn is_foreground(r: u8, g: u8, b: u8, a: u8) -> bool {
    if a < 40 {
        return false;
    }

    !(r > 238 && g > 238 && b > 238)
}

fn rgb_to_hsv(r: u8, g: u8, b: u8) -> (f32, f32, f32) {
    let rf = r as f32 / 255.0;
    let gf = g as f32 / 255.0;
    let bf = b as f32 / 255.0;
    let max = rf.max(gf).max(bf);
    let min = rf.min(gf).min(bf);
    let delta = max - min;
    let s = if max > 1e-5 { delta / max } else { 0.0 };
    let h = if delta < 1e-5 {
        0.0
    } else if (max - rf).abs() < 1e-5 {
        60.0 * (((gf - bf) / delta).rem_euclid(6.0))
    } else if (max - gf).abs() < 1e-5 {
        60.0 * (((bf - rf) / delta) + 2.0)
    } else {
        60.0 * (((rf - gf) / delta) + 4.0)
    };
    (h, s, max)
}

fn hue_name(hue: f32) -> &'static str {
    let h = hue.rem_euclid(360.0);
    if h < 18.0 || h >= 342.0 {
        "red/crimson"
    } else if h < 45.0 {
        "orange"
    } else if h < 72.0 {
        "yellow"
    } else if h < 165.0 {
        "green"
    } else if h < 205.0 {
        "cyan/teal"
    } else if h < 258.0 {
        "blue"
    } else if h < 305.0 {
        "purple/violet"
    } else {
        "magenta/pink"
    }
}

fn hue_distance(h1: f32, h2: f32) -> f32 {
    let d = (h1 - h2).abs().rem_euclid(360.0);
    d.min(360.0 - d)
}

fn extract_features(img: &RgbaImage) -> TileFeatures {
    let (w, h) = img.dimensions();
    let total_pixels = (w as usize * h as usize).max(1);
    let mut fg = vec![false; total_pixels];

    let mut min_x = w;
    let mut min_y = h;
    let mut max_x = 0u32;
    let mut max_y = 0u32;
    let mut fg_count = 0usize;
    let mut sum_x = 0.0f64;
    let mut sum_y = 0.0f64;
    let mut sum_luma = 0.0f64;
    let mut sum_sat = 0.0f64;
    let mut sin_h = 0.0f64;
    let mut cos_h = 0.0f64;
    let mut sat_count = 0usize;

    for y in 0..h {
        for x in 0..w {
            let p = img.get_pixel(x, y).0;
            if is_foreground(p[0], p[1], p[2], p[3]) {
                fg[(y * w + x) as usize] = true;
                fg_count += 1;
                min_x = min_x.min(x);
                min_y = min_y.min(y);
                max_x = max_x.max(x);
                max_y = max_y.max(y);
                sum_x += x as f64;
                sum_y += y as f64;
                let luma = (0.299 * p[0] as f64 + 0.587 * p[1] as f64 + 0.114 * p[2] as f64) / 255.0;
                sum_luma += luma;
                let (hue, sat, _v) = rgb_to_hsv(p[0], p[1], p[2]);
                sum_sat += sat as f64;
                if sat > 0.22 {
                    sat_count += 1;
                    let rad = (hue as f64).to_radians();
                    sin_h += rad.sin();
                    cos_h += rad.cos();
                }
            }
        }
    }

    let mut visited = vec![false; total_pixels];
    let mut components = 0usize;
    let min_comp_px = (total_pixels / 500).max(12);
    let mut q = VecDeque::new();
    for y in 0..h {
        for x in 0..w {
            let idx = (y * w + x) as usize;
            if fg[idx] && !visited[idx] {
                visited[idx] = true;
                q.push_back((x, y));
                let mut size = 0usize;
                while let Some((cx, cy)) = q.pop_front() {
                    size += 1;
                    let dirs = [(-1i32, 0), (1, 0), (0, -1), (0, 1)];
                    for (dx, dy) in dirs {
                        let nx = cx as i32 + dx;
                        let ny = cy as i32 + dy;
                        if nx >= 0 && ny >= 0 && nx < w as i32 && ny < h as i32 {
                            let nidx = (ny as u32 * w + nx as u32) as usize;
                            if fg[nidx] && !visited[nidx] {
                                visited[nidx] = true;
                                q.push_back((nx as u32, ny as u32));
                            }
                        }
                    }
                }
                if size >= min_comp_px {
                    components += 1;
                }
            }
        }
    }

    let grid = 32usize;
    let mut norm_mask = vec![false; grid * grid];
    if fg_count > 0 && max_x >= min_x && max_y >= min_y {
        let bw = (max_x - min_x + 1) as f32;
        let bh = (max_y - min_y + 1) as f32;
        for gy in 0..grid {
            for gx in 0..grid {
                let sx = min_x + ((gx as f32 + 0.5) / grid as f32 * bw) as u32;
                let sy = min_y + ((gy as f32 + 0.5) / grid as f32 * bh) as u32;
                let sx = sx.min(w - 1);
                let sy = sy.min(h - 1);
                norm_mask[gy * grid + gx] = fg[(sy * w + sx) as usize];
            }
        }
    }

    let (bbox_w_frac, bbox_h_frac) = if fg_count > 0 && max_x >= min_x && max_y >= min_y {
        (
            (max_x - min_x + 1) as f32 / w.max(1) as f32,
            (max_y - min_y + 1) as f32 / h.max(1) as f32,
        )
    } else {
        (0.0, 0.0)
    };

    let centroid_x = if fg_count > 0 {
        (sum_x / fg_count as f64) as f32 / w.max(1) as f32
    } else {
        0.5
    };
    let centroid_y = if fg_count > 0 {
        (sum_y / fg_count as f64) as f32 / h.max(1) as f32
    } else {
        0.5
    };
    let mean_luma = if fg_count > 0 {
        (sum_luma / fg_count as f64) as f32
    } else {
        1.0
    };
    let mean_sat = if fg_count > 0 {
        (sum_sat / fg_count as f64) as f32
    } else {
        0.0
    };
    let is_chromatic = fg_count > 0 && (sat_count as f32 / fg_count as f32) > 0.25;
    let mean_hue_deg = if sat_count > 0 {
        sin_h.atan2(cos_h).to_degrees().rem_euclid(360.0) as f32
    } else {
        0.0
    };

    TileFeatures {
        fg_pixels: fg_count,
        total_pixels,
        bbox_w_frac,
        bbox_h_frac,
        centroid_x,
        centroid_y,
        mean_luma,
        mean_sat,
        mean_hue_deg,
        is_chromatic,
        components,
        norm_mask,
    }
}

fn mask_iou(a: &[bool], b: &[bool], rot_90: usize) -> f32 {
    let n = 32usize;
    let mut inter = 0usize;
    let mut uni = 0usize;
    for y in 0..n {
        for x in 0..n {
            let (rx, ry) = match rot_90 % 4 {
                0 => (x, y),
                1 => (n - 1 - y, x),
                2 => (n - 1 - x, n - 1 - y),
                _ => (y, n - 1 - x),
            };
            let va = a[y * n + x];
            let vb = b[ry * n + rx];
            if va && vb {
                inter += 1;
            }
            if va || vb {
                uni += 1;
            }
        }
    }
    if uni == 0 {
        1.0
    } else {
        inter as f32 / uni as f32
    }
}

pub fn compare_choices(selected: &ChoiceSource, correct: &ChoiceSource) -> Option<VisualComparison> {
    let img_sel = load_choice_image(selected).ok()?;
    let img_cor = load_choice_image(correct).ok()?;
    let f_sel = extract_features(&img_sel);
    let f_cor = extract_features(&img_cor);

    let mut matched = Vec::new();
    let mut differed = Vec::new();
    let mut bullets = Vec::new();

    if f_sel.is_chromatic || f_cor.is_chromatic {
        let h_diff = hue_distance(f_sel.mean_hue_deg, f_cor.mean_hue_deg);
        let sat_diff = (f_sel.mean_sat - f_cor.mean_sat).abs();
        let luma_diff = (f_sel.mean_luma - f_cor.mean_luma).abs();
        if (f_sel.is_chromatic != f_cor.is_chromatic) || h_diff > 28.0 || sat_diff > 0.28 || luma_diff > 0.22 {
            differed.push("Color".into());
            if f_sel.is_chromatic && f_cor.is_chromatic && h_diff > 28.0 {
                bullets.push(format!(
                    "Color mismatch: your choice is mostly {}, whereas the correct tile is {}.",
                    hue_name(f_sel.mean_hue_deg),
                    hue_name(f_cor.mean_hue_deg)
                ));
            } else {
                bullets.push("Color / brightness differs from the required row/column progression.".into());
            }
        } else {
            matched.push("Color".into());
        }
    } else {

        let bbox_area_sel = (f_sel.bbox_w_frac * f_sel.bbox_h_frac).max(0.01);
        let bbox_area_cor = (f_cor.bbox_w_frac * f_cor.bbox_h_frac).max(0.01);
        let density_sel = (f_sel.fg_pixels as f32 / f_sel.total_pixels as f32) / bbox_area_sel;
        let density_cor = (f_cor.fg_pixels as f32 / f_cor.total_pixels as f32) / bbox_area_cor;
        let luma_diff = (f_sel.mean_luma - f_cor.mean_luma).abs();
        let density_diff = (density_sel - density_cor).abs();
        if luma_diff > 0.14 || density_diff > 0.22 {
            differed.push("Shading / Fill".into());
            let describe_fill = |density: f32, luma: f32| -> &'static str {
                if density < 0.32 {
                    "white / hollow-outlined"
                } else if luma > 0.58 {
                    "light-gray shaded"
                } else if luma > 0.25 {
                    "dark-gray shaded"
                } else {
                    "solid black-filled"
                }
            };
            bullets.push(format!(
                "Shading/fill mismatch: your pick is {}, while the correct answer is {}.",
                describe_fill(density_sel, f_sel.mean_luma),
                describe_fill(density_cor, f_cor.mean_luma)
            ));
        } else {
            matched.push("Shading / Fill".into());
        }
    }

    let size_sel = (f_sel.bbox_w_frac + f_sel.bbox_h_frac) * 0.5;
    let size_cor = (f_cor.bbox_w_frac + f_cor.bbox_h_frac) * 0.5;
    let size_rel_diff = if size_cor > 0.02 {
        (size_sel - size_cor).abs() / size_cor
    } else {
        0.0
    };
    if size_rel_diff > 0.16 {
        differed.push("Size".into());
        let dir = if size_sel > size_cor { "larger" } else { "smaller" };
        bullets.push(format!(
            "Size mismatch: your choice's figure span is ~{:.0}% {} than the correct answer.",
            size_rel_diff * 100.0,
            dir
        ));
    } else {
        matched.push("Size".into());
    }

    let dx = f_sel.centroid_x - f_cor.centroid_x;
    let dy = f_sel.centroid_y - f_cor.centroid_y;
    let pos_dist = (dx * dx + dy * dy).sqrt();
    if pos_dist > 0.09 {
        differed.push("Position".into());
        bullets.push("Position mismatch: the figure sits in a different region of the cell than the matrix rule predicts.".into());
    } else {
        matched.push("Position".into());
    }

    if f_sel.components != f_cor.components && (f_sel.components > 1 || f_cor.components > 1) {
        differed.push("Element Count".into());
        bullets.push(format!(
            "Numerosity/structure mismatch: detected ~{} separate visual region(s) in your pick vs. ~{} in the correct answer.",
            f_sel.components, f_cor.components
        ));
    }

    let iou0 = mask_iou(&f_sel.norm_mask, &f_cor.norm_mask, 0);
    let iou90 = mask_iou(&f_sel.norm_mask, &f_cor.norm_mask, 1);
    let iou180 = mask_iou(&f_sel.norm_mask, &f_cor.norm_mask, 2);
    let iou270 = mask_iou(&f_sel.norm_mask, &f_cor.norm_mask, 3);
    let best_rot_iou = iou90.max(iou180).max(iou270);

    if iou0 < 0.72 {
        if best_rot_iou > iou0 + 0.14 && best_rot_iou > 0.70 {
            differed.push("Orientation".into());
            let deg = if (best_rot_iou - iou90).abs() < 1e-4 {
                "90°"
            } else if (best_rot_iou - iou180).abs() < 1e-4 {
                "180°"
            } else {
                "270°"
            };
            bullets.push(format!(
                "Orientation mismatch: your choice has a very similar shape, but rotated by roughly {} relative to the correct answer.",
                deg
            ));
        } else {
            differed.push("Shape / Pattern".into());
            bullets.push(
                "Shape/pattern mismatch: the geometric form or internal overlay does not satisfy the row/column rule.".into(),
            );
        }
    } else {
        matched.push("Shape & Orientation".into());
    }

    if bullets.is_empty() {
        bullets.push("Subtle detail difference — compare fine borders, orientation, or overlay segments side-by-side.".into());
    }

    Some(VisualComparison {
        matched_dimensions: matched,
        differed_dimensions: differed,
        detail_bullets: bullets,
    })
}
