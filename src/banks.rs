use crate::model::{
    BankInfo, ChoiceSource, CustomPackManifest, ItemExplanation, MatrixItem,
};
use anyhow::{anyhow, Context, Result};
use calamine::{open_workbook_auto, Data, Reader};
use rand::rngs::StdRng;
use rand::seq::SliceRandom;
use rand::SeedableRng;
use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;
use std::time::Duration;

pub const SANDIA_ZIP_URL: &str =
    "https://raw.githubusercontent.com/sandialabs/Matrices/master/Matzen_et_al_2010_norming_stim.zip";
pub const SANDIA_CITATION: &str = "Matzen, L. E., Benz, Z. O., Dixon, K. R., Posey, J., Kroger, J. K., & Speed, A. E. (2010). Recreating Raven's: Software for systematically generating large numbers of Raven-like matrix problems with normed properties. Behavior Research Methods, 42(2), 525-541. https://doi.org/10.3758/BRM.42.2.525";

pub const MARS_DIM_URL: &str = "https://osf.io/download/29awv/";
pub const MARS_STATS_URL: &str = "https://osf.io/download/ur6h9/";
pub const MARS_TF1_URL: &str = "https://osf.io/download/nd7qs/";
pub const MARS_TF2_URL: &str = "https://osf.io/download/38a7j/";
pub const MARS_TF3_URL: &str = "https://osf.io/download/szbfe/";
pub const MARS_CITATION: &str = "Chierchia, G., Fuhrmann, D., Knoll, L. J., Pi-Sunyer, B. P., Sakhardande, A. L., & Blakemore, S. J. (2019). The matrix reasoning item bank (MaRs-IB): novel, open-access abstract reasoning items for adolescents and adults. Royal Society Open Science, 6(10), 190232. https://doi.org/10.1098/rsos.190232";

pub fn app_data_dir() -> PathBuf {
    dirs::data_local_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("matrix_test")
}

pub fn banks_dir() -> PathBuf {
    app_data_dir().join("banks")
}

pub fn sandia_dir() -> PathBuf {
    banks_dir().join("sandia")
}

pub fn mars_ib_dir() -> PathBuf {
    banks_dir().join("mars_ib")
}

pub fn custom_banks_dir() -> PathBuf {
    banks_dir().join("custom")
}

pub fn db_path() -> PathBuf {
    app_data_dir().join("progress.db")
}

#[derive(Debug, Clone)]
pub enum DownloadProgress {
    Status(String),
    Done(String),
    Error(String),
}

fn download_file_with_retry(url: &str, dest: &Path, label: &str, tx: &Sender<DownloadProgress>) -> Result<()> {
    if let Some(p) = dest.parent() {
        fs::create_dir_all(p)?;
    }
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(120))
        .user_agent("matrix_test/0.1 (Raven Progressive Matrices Open-Science Trainer)")
        .build()?;

    let mut last_err = None;
    for attempt in 1..=4 {
        let _ = tx.send(DownloadProgress::Status(format!(
            "Downloading {} (attempt {}/4)...",
            label, attempt
        )));
        match client.get(url).send() {
            Ok(resp) if resp.status().is_success() => {
                let bytes = resp.bytes()?;
                fs::write(dest, &bytes)?;
                return Ok(());
            }
            Ok(resp) => {
                last_err = Some(anyhow!("HTTP {} for {}", resp.status(), url));
            }
            Err(e) => {
                last_err = Some(anyhow!("Network error for {}: {}", url, e));
            }
        }
        std::thread::sleep(Duration::from_secs(attempt * 2));
    }
    Err(last_err.unwrap_or_else(|| anyhow!("Failed to download {}", url)))
}

pub fn extract_zip_safely(zip_path: &Path, dest_dir: &Path) -> Result<()> {
    fs::create_dir_all(dest_dir)?;
    let file = File::open(zip_path).with_context(|| format!("open zip {}", zip_path.display()))?;
    let mut archive = zip::ZipArchive::new(file)?;
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i)?;
        let Some(rel_path) = entry.enclosed_name().map(|p| p.to_path_buf()) else {
            continue;
        };
        let path_str = rel_path.to_string_lossy();
        if path_str.contains("__MACOSX") || path_str.ends_with(".DS_Store") || path_str.ends_with("Thumbs.db") {
            continue;
        }
        let out_path = dest_dir.join(&rel_path);
        if entry.is_dir() {
            fs::create_dir_all(&out_path)?;
        } else {
            if let Some(p) = out_path.parent() {
                fs::create_dir_all(p)?;
            }
            let mut out = File::create(&out_path)?;
            io::copy(&mut entry, &mut out)?;
        }
    }
    Ok(())
}

pub fn download_sandia_bank(tx: Sender<DownloadProgress>) {
    let run = || -> Result<String> {
        let dir = sandia_dir();
        let zip_path = dir.join("Matzen_et_al_2010_norming_stim.zip");
        let extracted = dir.join("extracted");
        download_file_with_retry(SANDIA_ZIP_URL, &zip_path, "Sandia Matrices (11.5 MB)", &tx)?;
        let _ = tx.send(DownloadProgress::Status("Extracting Sandia Matrices archive...".into()));
        extract_zip_safely(&zip_path, &extracted)?;
        let items = load_sandia_items()?;
        Ok(format!("Sandia Matrices ready: {} items loaded.", items.len()))
    };
    match run() {
        Ok(msg) => {
            let _ = tx.send(DownloadProgress::Done(msg));
        }
        Err(e) => {
            let _ = tx.send(DownloadProgress::Error(format!("Sandia download failed: {}", e)));
        }
    }
}

pub fn download_mars_ib_bank(tx: Sender<DownloadProgress>) {
    let run = || -> Result<String> {
        let dir = mars_ib_dir();
        let extracted = dir.join("extracted");
        download_file_with_retry(
            MARS_DIM_URL,
            &dir.join("item_dimensionality.csv"),
            "MaRs-IB dimensionality CSV",
            &tx,
        )?;
        download_file_with_retry(
            MARS_STATS_URL,
            &dir.join("item_stats_by_test_form.csv"),
            "MaRs-IB item norming stats CSV",
            &tx,
        )?;
        for (name, url) in [
            ("tf1.zip", MARS_TF1_URL),
            ("tf2.zip", MARS_TF2_URL),
            ("tf3.zip", MARS_TF3_URL),
        ] {
            let zpath = dir.join(name);
            download_file_with_retry(url, &zpath, &format!("MaRs-IB {}", name), &tx)?;
            let _ = tx.send(DownloadProgress::Status(format!("Extracting {}...", name)));
            extract_zip_safely(&zpath, &extracted)?;

            std::thread::sleep(Duration::from_millis(600));
        }
        let items = load_mars_ib_items()?;
        Ok(format!("MaRs-IB ready: {} items loaded across 3 test forms.", items.len()))
    };
    match run() {
        Ok(msg) => {
            let _ = tx.send(DownloadProgress::Done(msg));
        }
        Err(e) => {
            let _ = tx.send(DownloadProgress::Error(format!("MaRs-IB download failed: {}", e)));
        }
    }
}

pub fn import_local_pack(path: &Path) -> Result<String> {
    if !path.exists() {
        return Err(anyhow!("Path does not exist: {}", path.display()));
    }

    if path.is_file() && path.extension().and_then(|e| e.to_str()).map(|s| s.eq_ignore_ascii_case("zip")).unwrap_or(false) {
        let fname = path.file_name().and_then(|s| s.to_str()).unwrap_or("").to_lowercase();
        if fname.contains("matzen") || fname.contains("sandia") {
            let dest = sandia_dir().join("extracted");
            extract_zip_safely(path, &dest)?;
            let n = load_sandia_items()?.len();
            return Ok(format!("Imported Sandia archive ({} items).", n));
        }
        if fname == "tf1.zip" || fname == "tf2.zip" || fname == "tf3.zip" {
            let dest = mars_ib_dir().join("extracted");
            extract_zip_safely(path, &dest)?;
            let n = load_mars_ib_items()?.len();
            return Ok(format!("Imported MaRs-IB form archive ({} total MaRs-IB items).", n));
        }

        let stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("imported_pack")
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() || c == '_' || c == '-' { c } else { '_' })
            .collect::<String>();
        let dest = custom_banks_dir().join(&stem);
        if dest.exists() {
            fs::remove_dir_all(&dest)?;
        }
        extract_zip_safely(path, &dest)?;
        let manifest_path = find_file_recursive(&dest, "manifest.json")
            .ok_or_else(|| anyhow!("No manifest.json found inside zip. See Bank Manager for the ICAR/custom pack schema."))?;
        let manifest = read_custom_manifest(&manifest_path)?;
        return Ok(format!(
            "Imported custom pack '{}' ({} items).",
            manifest.name,
            manifest.items.len()
        ));
    }

    if path.is_dir() {

        if find_file_recursive(path, "Matzen_et_al_2010_norming_stimuli.xls").is_some() {
            let dest = sandia_dir().join("extracted");
            copy_dir_recursive(path, &dest)?;
            let n = load_sandia_items()?.len();
            return Ok(format!("Imported Sandia directory ({} items).", n));
        }
        let manifest_path = find_file_recursive(path, "manifest.json")
            .ok_or_else(|| anyhow!("Folder must contain manifest.json (or Sandia stimuli XLS)."))?;
        let manifest = read_custom_manifest(&manifest_path)?;
        let safe_id: String = manifest
            .id
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() || c == '_' || c == '-' { c } else { '_' })
            .collect();
        let dest = custom_banks_dir().join(if safe_id.is_empty() { "custom_pack" } else { &safe_id });
        if dest.exists() {
            fs::remove_dir_all(&dest)?;
        }
        let root_of_manifest = manifest_path.parent().unwrap_or(path);
        copy_dir_recursive(root_of_manifest, &dest)?;
        return Ok(format!(
            "Imported custom pack '{}' ({} items).",
            manifest.name,
            manifest.items.len()
        ));
    }

    Err(anyhow!("Please select a .zip file or a folder."))
}

fn copy_dir_recursive(src: &Path, dst: &Path) -> Result<()> {
    fs::create_dir_all(dst)?;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let ty = entry.file_type()?;
        let dst_path = dst.join(entry.file_name());
        if ty.is_dir() {
            copy_dir_recursive(&entry.path(), &dst_path)?;
        } else if ty.is_file() {
            fs::copy(entry.path(), dst_path)?;
        }
    }
    Ok(())
}

fn find_file_recursive(root: &Path, target_filename: &str) -> Option<PathBuf> {
    if !root.exists() {
        return None;
    }
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        if let Ok(entries) = fs::read_dir(&dir) {
            for entry in entries.flatten() {
                let p = entry.path();
                if p.is_dir() {
                    stack.push(p);
                } else if p
                    .file_name()
                    .and_then(|n| n.to_str())
                    .map(|n| n.eq_ignore_ascii_case(target_filename))
                    .unwrap_or(false)
                {
                    return Some(p);
                }
            }
        }
    }
    None
}

fn collect_images_recursive(root: &Path) -> HashMap<String, PathBuf> {
    let mut map = HashMap::new();
    if !root.exists() {
        return map;
    }
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        if let Ok(entries) = fs::read_dir(&dir) {
            for entry in entries.flatten() {
                let p = entry.path();
                if p.is_dir() {
                    stack.push(p);
                } else if let Some(ext) = p.extension().and_then(|e| e.to_str()) {
                    let ext_l = ext.to_lowercase();
                    if matches!(ext_l.as_str(), "png" | "jpg" | "jpeg" | "bmp" | "webp") {
                        if let Some(stem) = p.file_stem().and_then(|s| s.to_str()) {
                            map.insert(stem.to_string(), p);
                        }
                    }
                }
            }
        }
    }
    map
}

fn cell_to_string(cell: &Data) -> String {
    match cell {
        Data::Empty => String::new(),
        Data::String(s) => s.trim().to_string(),
        Data::Float(f) => {
            if (f.fract()).abs() < 1e-9 {
                format!("{}", *f as i64)
            } else {
                format!("{}", f)
            }
        }
        Data::Int(i) => format!("{}", i),
        Data::Bool(b) => format!("{}", b),
        other => format!("{}", other).trim().to_string(),
    }
}

fn cell_to_f32(cell: &Data) -> Option<f32> {
    match cell {
        Data::Float(f) => Some(*f as f32),
        Data::Int(i) => Some(*i as f32),
        Data::String(s) => s.trim().parse::<f32>().ok(),
        _ => None,
    }
}

fn describe_sandia_feature(code: char) -> (&'static str, &'static str) {
    match code {
        'A' => ("Shape", "geometric shape"),
        'B' => ("Shading", "shading / fill tone"),
        'C' => ("Orientation", "rotation / orientation"),
        'D' => ("Size", "figure size / scale"),
        'E' => ("Number", "element count (numerosity)"),
        _ => ("Feature", "visual attribute"),
    }
}

fn describe_sandia_direction(code: char) -> (&'static str, &'static str, &'static str) {
    match code {
        '1' => (
            "Horizontal",
            "repeats horizontally across each row",
            "Look across Row 3 — this feature stays constant from left to right across the row.",
        ),
        '2' => (
            "Vertical",
            "repeats vertically down each column",
            "Look down Column 3 — this feature stays constant from top to bottom down the column.",
        ),
        '3' => (
            "Anti-Diagonal (↗)",
            "repeats along bottom-left → top-right diagonals (wrapping around the 3×3 grid)",
            "Trace the ↗ diagonal: cell (3,3) matches the wrap-around diagonal through cells (1,2) and (2,1).",
        ),
        '4' => (
            "Main Diagonal (↘)",
            "repeats along the top-left → bottom-right main diagonal",
            "Trace the ↘ main diagonal: cell (3,3) shares this feature with cells (1,1) and (2,2).",
        ),
        '5' => (
            "Outward Progression",
            "progresses systematically outward from the top-left corner across rows & columns",
            "Track the stepwise progression from cell (1,1) outward toward (3,3) — both across Row 3 and down Column 3.",
        ),
        _ => ("Pattern", "follows a systematic matrix relation", "Check both rows and columns carefully."),
    }
}

fn build_sandia_metadata(
    num_rel_str: &str,
    subtype: &str,
    structure: &str,
    norm_acc: Option<f32>,
) -> (String, Option<u8>, Vec<String>, Vec<String>, ItemExplanation, f32) {
    let mut tags = Vec::new();
    let mut rule_bullets = Vec::new();
    let mut hints = Vec::new();

    let s_upper = structure.trim().to_uppercase();
    let is_logic = num_rel_str.to_lowercase().contains("logic")
        || matches!(s_upper.as_str(), "X" | "Y" | "Z");

    if is_logic {
        let (op_name, op_explain, op_hint, tip) = match s_upper.as_str() {
            "X" => (
                "Logic: OR (Union)",
                "Each row combines the first two cells via logical OR (addition/union): every segment or element present in Column 1 OR Column 2 appears in Column 3.",
                "Overlay cell (3,1) and cell (3,2) together — keep EVERY visual component that appears in either cell.",
                "For OR problems, verify no segment from Cell 1 or Cell 2 was accidentally dropped in your answer.",
            ),
            "Y" => (
                "Logic: AND (Intersection)",
                "Each row combines the first two cells via logical AND (intersection): ONLY elements present in BOTH Column 1 AND Column 2 survive into Column 3.",
                "Compare cell (3,1) and cell (3,2) — keep ONLY the overlapping features shared by BOTH cells.",
                "For AND problems, eliminate any option that contains an element appearing in only one of the first two cells.",
            ),
            _ => (
                "Logic: XOR (Exclusive-OR)",
                "Each row combines the first two cells via logical XOR (symmetric difference): elements in EITHER Column 1 OR Column 2 stay, while elements overlapping in BOTH cancel out and disappear.",
                "Superimpose cell (3,1) onto cell (3,2): keep non-overlapping parts, and ERASE any part present in both cells.",
                "XOR is one of the hardest classic Raven APM rules — scan one sub-feature at a time (e.g. outer border, inner lines, dots) and ask 'present in 1 cell or 2 cells?'.",
            ),
        };
        tags.push(op_name.to_string());
        tags.push("Overlay / Boolean".to_string());
        tags.push("Dir: Horizontal".to_string());
        rule_bullets.push(format!("Boolean operation: {} (Code '{}').", op_name, s_upper));
        rule_bullets.push(op_explain.to_string());
        rule_bullets.push("Verify the same boolean rule on Row 1 and Row 2 first, then apply it to Row 3.".to_string());

        hints.push("This is a Logic / Overlay matrix (boolean combination across each row, not simple feature repetition).".into());
        hints.push(format!("Look at how Column 1 and Column 2 combine into Column 3 in Rows 1 and 2 — this item uses {}.", op_name));
        hints.push(op_hint.to_string());

        let base_diff = match s_upper.as_str() {
            "X" => 0.55,
            "Y" => 0.72,
            _ => 0.85,
        };
        let diff = match norm_acc {
            Some(a) => (0.65 * (1.0 - a.clamp(0.0, 1.0)) + 0.35 * base_diff).clamp(0.05, 0.99),
            None => base_diff,
        };

        let explanation = ItemExplanation {
            summary: format!("Sandia Logic Matrix — {}. {}", op_name, op_explain),
            rule_bullets,
            distractor_notes: vec![None; 8],
            study_tip: tip.to_string(),
            citation: SANDIA_CITATION.to_string(),
        };
        return (
            "Logic (OR/AND/XOR)".to_string(),
            Some(3),
            tags,
            hints,
            explanation,
            diff,
        );
    }

    let chars: Vec<char> = s_upper.chars().collect();
    let mut parsed_pairs = Vec::new();
    let mut i = 0;
    while i + 1 < chars.len() {
        let feat = chars[i];
        let dir = chars[i + 1];
        if matches!(feat, 'A'..='E') && matches!(dir, '1'..='5') {
            parsed_pairs.push((feat, dir));
            i += 2;
        } else {
            i += 1;
        }
    }

    let dim = if !parsed_pairs.is_empty() {
        parsed_pairs.len() as u8
    } else if num_rel_str.to_lowercase().contains("three") {
        3
    } else if num_rel_str.to_lowercase().contains("two") {
        2
    } else {
        1
    };

    let rule_category = match dim {
        1 => "1-Relation".to_string(),
        2 => "2-Relation".to_string(),
        _ => "3-Relation".to_string(),
    };

    let mut feature_names = Vec::new();
    for (feat, dir) in &parsed_pairs {
        let (fname, fdesc) = describe_sandia_feature(*feat);
        let (dname, dverb, dguide) = describe_sandia_direction(*dir);
        feature_names.push(fname.to_string());
        if !tags.iter().any(|t| t == fname) {
            tags.push(fname.to_string());
        }
        let dir_tag = format!("Dir: {}", dname);
        if !tags.iter().any(|t| t == &dir_tag) {
            tags.push(dir_tag);
        }
        rule_bullets.push(format!(
            "{} ({}{}): The {} {}. {}",
            fname, feat, dir, fdesc, dverb, dguide
        ));
    }

    if rule_bullets.is_empty() && !subtype.is_empty() {
        rule_bullets.push(format!("Governing feature(s): {}.", subtype.trim()));
    }

    hints.push(format!(
        "This is a {}-relation problem: track {} independent visual attribute(s) simultaneously.",
        dim, dim
    ));
    if !feature_names.is_empty() {
        hints.push(format!(
            "Focus on these exact visual dimension(s): {}. Ignore irrelevant noise.",
            feature_names.join(" + ")
        ));
    }
    if !parsed_pairs.is_empty() {
        let dir_summary: Vec<String> = parsed_pairs
            .iter()
            .map(|(f, d)| format!("{} → {}", describe_sandia_feature(*f).0, describe_sandia_direction(*d).0))
            .collect();
        hints.push(format!(
            "Check each repetition/progression axis: {}.",
            dir_summary.join(" | ")
        ));
    }

    let base_diff = match dim {
        1 => 0.18,
        2 => 0.48,
        _ => 0.76,
    };

    let dir_bonus: f32 = parsed_pairs
        .iter()
        .map(|(_, d)| match d {
            '5' => 0.08,
            '3' | '4' => 0.04,
            _ => 0.0,
        })
        .sum();
    let diff = match norm_acc {
        Some(a) => (0.60 * (1.0 - a.clamp(0.0, 1.0)) + 0.40 * (base_diff + dir_bonus).min(0.96)).clamp(0.03, 0.99),
        None => (base_diff + dir_bonus).clamp(0.05, 0.96),
    };

    let study_tip = match dim {
        1 => "Single-relation items reward fast scanning: lock onto the one invariant axis (row, column, or diagonal) and eliminate non-matching tiles immediately.".to_string(),
        2 => "Solve 2-relation matrices one attribute at a time: use the easier feature to eliminate 4–6 distractors, then apply the second rule to pick the survivor.".to_string(),
        _ => "For 3-relation APM-level matrices, decompose strictly one feature at a time — never try to synthesize all 3 dimensions mentally at once. Use the Row/Col/Diagonal overlays to isolate each axis.".to_string(),
    };

    let summary = format!(
        "Sandia {} ({}) — Structure code '{}'. {}",
        rule_category,
        if feature_names.is_empty() {
            subtype.trim().to_string()
        } else {
            feature_names.join(" + ")
        },
        s_upper,
        if let Some(a) = norm_acc {
            format!("In the Matzen et al. (2010) human norming study, {:.0}% of participants solved this exact matrix.", a * 100.0)
        } else {
            String::new()
        }
    );

    let explanation = ItemExplanation {
        summary,
        rule_bullets,
        distractor_notes: vec![None; 8],
        study_tip,
        citation: SANDIA_CITATION.to_string(),
    };

    (rule_category, Some(dim), tags, hints, explanation, diff)
}

pub fn load_sandia_items() -> Result<Vec<MatrixItem>> {
    let extracted = sandia_dir().join("extracted");
    let Some(xls_path) = find_file_recursive(&extracted, "Matzen_et_al_2010_norming_stimuli.xls") else {
        return Ok(Vec::new());
    };
    let images = collect_images_recursive(&extracted);
    let mut wb = open_workbook_auto(&xls_path)
        .with_context(|| format!("Failed to open {}", xls_path.display()))?;
    let range = wb
        .worksheet_range("Stimuli")
        .context("Missing 'Stimuli' sheet in Sandia XLS")?;

    let mut items = Vec::new();
    let mut seen_stems = HashSet::new();

    for row in range.rows() {
        if row.len() < 5 {
            continue;
        }
        let num_rel = cell_to_string(&row[0]);
        let subtype = cell_to_string(&row[1]);
        let structure = cell_to_string(&row[2]);
        let stim_name = cell_to_string(&row[3]);
        if stim_name.is_empty()
            || stim_name.eq_ignore_ascii_case("Stimulus Name")
            || !seen_stems.insert(stim_name.clone())
        {
            continue;
        }
        let Some(ans_1based) = cell_to_f32(&row[4]).map(|v| v.round() as i32) else {
            continue;
        };
        if !(1..=8).contains(&ans_1based) {
            continue;
        }
        let norm_acc = row.get(5).and_then(cell_to_f32).map(|v| v.clamp(0.0, 1.0));

        let Some(matrix_img) = images.get(&stim_name) else {
            continue;
        };
        let answers_stem = format!("{}_Answers", stim_name);
        let Some(answers_img) = images.get(&answers_stem) else {
            continue;
        };

        let mut choices = Vec::with_capacity(8);
        for idx in 0..8u32 {
            choices.push(ChoiceSource::SpriteGrid {
                sheet_path: answers_img.clone(),
                col: idx % 4,
                row: idx / 4,
                cols: 4,
                rows: 2,
                inset_px: 3,
            });
        }

        let (rule_category, dim, rule_tags, hints, explanation, difficulty) =
            build_sandia_metadata(&num_rel, &subtype, &structure, norm_acc);

        items.push(MatrixItem {
            id: format!("sandia:{}", stim_name),
            bank_id: "sandia".to_string(),
            bank_name: "Sandia Progressive Matrices".to_string(),
            display_code: stim_name,
            matrix_image: matrix_img.clone(),
            choices,
            correct_index: (ans_1based - 1) as usize,
            difficulty,
            norm_accuracy: norm_acc,
            norm_rt_ms: None,
            norm_n: Some(4),
            dimensionality: dim,
            rule_category,
            rule_tags,
            hints,
            explanation,
        });
    }

    items.sort_by(|a, b| {
        a.difficulty
            .partial_cmp(&b.difficulty)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.display_code.cmp(&b.display_code))
    });
    Ok(items)
}

fn stable_seed(text: &str) -> u64 {

    let mut h: u64 = 0xcbf29ce484222325;
    for b in text.as_bytes() {
        h ^= *b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

pub fn load_mars_ib_items() -> Result<Vec<MatrixItem>> {
    let dir = mars_ib_dir();
    let extracted = dir.join("extracted");
    if !extracted.exists() {
        return Ok(Vec::new());
    }

    let mut dim_map: HashMap<u32, u8> = HashMap::new();
    let dim_csv = dir.join("item_dimensionality.csv");
    if dim_csv.exists() {
        if let Ok(mut rdr) = csv::Reader::from_path(&dim_csv) {
            for rec in rdr.records().flatten() {
                if let (Some(item_s), Some(dim_s)) = (rec.get(0), rec.get(1)) {
                    if let (Ok(item), Ok(dim)) = (item_s.trim().parse::<u32>(), dim_s.trim().parse::<u8>()) {
                        dim_map.insert(item, dim);
                    }
                }
            }
        }
    }

    #[derive(Clone)]
    struct MarsStat {
        n: u32,
        acc: f32,
        rt_ms: Option<f32>,
    }
    let mut stats_map: HashMap<(String, u32), MarsStat> = HashMap::new();
    let stats_csv = dir.join("item_stats_by_test_form.csv");
    if stats_csv.exists() {
        if let Ok(raw) = fs::read_to_string(&stats_csv) {
            let normalized = raw.replace("\r\n", "\n").replace('\r', "\n");
            let mut rdr = csv::Reader::from_reader(normalized.as_bytes());
            for rec in rdr.records().flatten() {
                let grp = rec.get(0).unwrap_or("").trim().to_lowercase();
                let item_num = rec.get(1).and_then(|s| s.trim().parse::<u32>().ok());
                let n = rec.get(2).and_then(|s| s.trim().parse::<u32>().ok()).unwrap_or(0);
                let pct = rec.get(3).and_then(|s| s.trim().parse::<f32>().ok());
                let rt = rec.get(5).and_then(|s| s.trim().parse::<f32>().ok());
                if let (Some(item), Some(pct)) = (item_num, pct) {
                    stats_map.insert(
                        (grp, item),
                        MarsStat {
                            n,
                            acc: (pct / 100.0).clamp(0.0, 1.0),
                            rt_ms: rt,
                        },
                    );
                }
            }
        }
    }

    let images = collect_images_recursive(&extracted);
    let mut items = Vec::new();

    for (stem, matrix_path) in &images {
        let parts: Vec<&str> = stem.split('_').collect();
        if parts.len() != 4 || parts[2] != "M" {
            continue;
        }
        let tf = parts[0].to_lowercase();
        let Ok(item_num) = parts[1].parse::<u32>() else {
            continue;
        };
        let ss = parts[3];

        let mut strategy = "md";
        let mut target_paths = Vec::with_capacity(4);
        for t in 1..=4 {
            let key_md = format!("{}_{}_T{}_{}_md", tf, item_num, t, ss);
            if let Some(p) = images.get(&key_md) {
                target_paths.push((t == 1, p.clone()));
            }
        }
        if target_paths.len() != 4 {
            strategy = "pd";
            target_paths.clear();
            for t in 1..=4 {
                let key_pd = format!("{}_{}_T{}_{}_pd", tf, item_num, t, ss);
                if let Some(p) = images.get(&key_pd) {
                    target_paths.push((t == 1, p.clone()));
                }
            }
        }
        if target_paths.len() != 4 {
            continue;
        }

        let item_id = format!("mars_ib:{}_{:02}", tf, item_num);
        let mut rng = StdRng::seed_from_u64(stable_seed(&item_id));
        target_paths.shuffle(&mut rng);
        let correct_index = target_paths.iter().position(|(is_corr, _)| *is_corr).unwrap_or(0);
        let choices: Vec<ChoiceSource> = target_paths
            .into_iter()
            .map(|(_, p)| ChoiceSource::ImageFile(p))
            .collect();

        let dim = dim_map.get(&item_num).copied();
        let stat = stats_map
            .get(&(tf.clone(), item_num))
            .or_else(|| stats_map.get(&("total".to_string(), item_num)));
        let norm_acc = stat.map(|s| s.acc);
        let norm_rt = stat.and_then(|s| s.rt_ms);
        let norm_n = stat.map(|s| s.n);

        let rule_category = match dim.unwrap_or(2) {
            1..=2 => "MaRs-IB Low Complexity (1-2D)".to_string(),
            3..=4 => "MaRs-IB Medium Complexity (3-4D)".to_string(),
            _ => "MaRs-IB High Complexity (5-8D)".to_string(),
        };

        let dim_norm = (dim.unwrap_or(3) as f32 / 8.0).clamp(0.1, 1.0);
        let difficulty = match norm_acc {
            Some(a) => (0.65 * (1.0 - a) + 0.35 * dim_norm).clamp(0.03, 0.99),
            None => dim_norm,
        };

        let strat_label = if strategy == "md" {
            "Minimal-Difference Distractors"
        } else {
            "Paired-Difference Distractors"
        };

        let mut rule_tags = vec![
            format!("Form: {}", tf.to_uppercase()),
            format!("Shape Set: {}", ss.to_uppercase()),
            strat_label.to_string(),
        ];
        if let Some(d) = dim {
            rule_tags.push(format!("Dimensionality: {}", d));
        }

        let hints = vec![
            format!(
                "MaRs-IB items govern 4 dimensions: Color, Size, Position, and Shape. This item has a relational complexity (dimensionality) score of {}.",
                dim.map(|d| d.to_string()).unwrap_or_else(|| "?".into())
            ),
            "Check each of the 4 dimensions independently across rows AND down columns: (1) Color, (2) Size, (3) Position inside the cell, (4) Shape.".into(),
            if strategy == "md" {
                "Minimal-Difference trap alert: distractors closely match the target and often break only ONE dimension (e.g., right shape & size, wrong color or position). Verify ALL 4 dimensions before clicking!".into()
            } else {
                "Paired-Difference distractors pair partially matching attributes — eliminate any tile that breaks either the row or column invariant.".into()
            },
        ];

        let mut distractor_notes = vec![None; 4];
        for (idx, note) in distractor_notes.iter_mut().enumerate() {
            if idx == correct_index {
                *note = Some("Target (_T1_): satisfies all active Color, Size, Position, and Shape relations simultaneously.".into());
            } else if strategy == "md" {
                *note = Some("Minimal-Difference distractor: intentionally matches most dimensions while breaking a subtle relation.".into());
            } else {
                *note = Some("Paired-Difference distractor: fails at least one row/column transformation rule.".into());
            }
        }

        let rule_bullets = vec![
            format!(
                "Relational complexity (Dimensionality Score): {} — higher scores mean more simultaneous changes across Color, Size, Position, and/or Shape.",
                dim.map(|d| d.to_string()).unwrap_or_else(|| "N/A".into())
            ),
            "Verify Color across Row 3 & Column 3 (constant, cycling, or alternating).".into(),
            "Verify Size progression or invariance across Row 3 & Column 3.".into(),
            "Verify Shape identity and Position within the cell (center vs. offset/quadrant).".into(),
            format!(
                "Distractor design: {} (Chierchia et al., 2019).",
                strat_label
            ),
        ];

        let summary = format!(
            "MaRs-IB {} Item #{} (Dimensionality {}). {}",
            tf.to_uppercase(),
            item_num,
            dim.map(|d| d.to_string()).unwrap_or_else(|| "?".into()),
            match (norm_acc, norm_rt) {
                (Some(a), Some(rt)) => format!(
                    "Published human norming (N={}): {:.0}% solved correctly, median RT {:.1}s.",
                    norm_n.unwrap_or(0),
                    a * 100.0,
                    rt / 1000.0
                ),
                (Some(a), None) => format!(
                    "Published human norming: {:.0}% solved correctly.",
                    a * 100.0
                ),
                _ => "Open-access validated matrix reasoning item.".into(),
            }
        );

        items.push(MatrixItem {
            id: item_id,
            bank_id: "mars_ib".to_string(),
            bank_name: "MaRs-IB (Open Science)".to_string(),
            display_code: format!("{} #{:02}", tf.to_uppercase(), item_num),
            matrix_image: matrix_path.clone(),
            choices,
            correct_index,
            difficulty,
            norm_accuracy: norm_acc,
            norm_rt_ms: norm_rt,
            norm_n,
            dimensionality: dim,
            rule_category,
            rule_tags,
            hints,
            explanation: ItemExplanation {
                summary,
                rule_bullets,
                distractor_notes,
                study_tip: "In MaRs-IB, use a 4-point checklist on every puzzle: Color → Size → Position → Shape. Checking all four prevents falling for Minimal-Difference traps.".into(),
                citation: format!("{} (Note: MaRs-IB is an open research instrument, not a clinical IQ test.)", MARS_CITATION),
            },
        });
    }

    items.sort_by(|a, b| a.display_code.cmp(&b.display_code));
    Ok(items)
}

fn read_custom_manifest(manifest_path: &Path) -> Result<CustomPackManifest> {
    let raw = fs::read_to_string(manifest_path)
        .with_context(|| format!("Failed to read {}", manifest_path.display()))?;
    let manifest: CustomPackManifest = serde_json::from_str(&raw)
        .with_context(|| format!("Invalid JSON in {}", manifest_path.display()))?;
    Ok(manifest)
}

pub fn load_custom_banks() -> Result<(Vec<BankInfo>, Vec<MatrixItem>)> {
    let root = custom_banks_dir();
    let mut infos = Vec::new();
    let mut all_items = Vec::new();
    if !root.exists() {
        return Ok((infos, all_items));
    }

    for entry in fs::read_dir(&root)?.flatten() {
        let dir = entry.path();
        if !dir.is_dir() {
            continue;
        }
        let Some(manifest_path) = find_file_recursive(&dir, "manifest.json") else {
            continue;
        };
        let Ok(manifest) = read_custom_manifest(&manifest_path) else {
            continue;
        };
        let base_dir = manifest_path.parent().unwrap_or(&dir);
        let bank_id = format!("custom:{}", manifest.id);
        let mut count = 0usize;

        for ci in &manifest.items {
            let matrix_path = base_dir.join(&ci.matrix_image);
            if !matrix_path.exists() {
                continue;
            }
            let choices: Vec<ChoiceSource> = if !ci.choice_images.is_empty() {
                ci.choice_images
                    .iter()
                    .map(|rel| ChoiceSource::ImageFile(base_dir.join(rel)))
                    .collect()
            } else if let Some(sheet) = &ci.choices_sheet {
                let sheet_path = base_dir.join(sheet);
                let total = ci.sheet_cols.saturating_mul(ci.sheet_rows);
                (0..total)
                    .map(|idx| ChoiceSource::SpriteGrid {
                        sheet_path: sheet_path.clone(),
                        col: idx % ci.sheet_cols.max(1),
                        row: idx / ci.sheet_cols.max(1),
                        cols: ci.sheet_cols.max(1),
                        rows: ci.sheet_rows.max(1),
                        inset_px: 2,
                    })
                    .collect()
            } else {
                continue;
            };

            if choices.is_empty() || ci.correct_index >= choices.len() {
                continue;
            }
            count += 1;
            let rule_cat = ci
                .rule_category
                .clone()
                .unwrap_or_else(|| format!("{} General", manifest.name));
            let diff = ci
                .norm_accuracy
                .map(|a| (1.0 - a.clamp(0.0, 1.0)).clamp(0.05, 0.99))
                .unwrap_or(0.5);
            let mut distractor_notes = ci.distractor_notes.clone();
            distractor_notes.resize(choices.len(), None);

            all_items.push(MatrixItem {
                id: format!("{}:{}", bank_id, ci.id),
                bank_id: bank_id.clone(),
                bank_name: manifest.name.clone(),
                display_code: ci.id.clone(),
                matrix_image: matrix_path,
                choices,
                correct_index: ci.correct_index,
                difficulty: diff,
                norm_accuracy: ci.norm_accuracy,
                norm_rt_ms: ci.norm_rt_ms,
                norm_n: None,
                dimensionality: ci.dimensionality,
                rule_category: rule_cat,
                rule_tags: ci.rule_tags.clone(),
                hints: if ci.hints.is_empty() {
                    vec!["Inspect rows, columns, and diagonals for invariant vs. progressive visual features.".into()]
                } else {
                    ci.hints.clone()
                },
                explanation: ItemExplanation {
                    summary: ci
                        .explanation_summary
                        .clone()
                        .unwrap_or_else(|| format!("{} — Item {}", manifest.name, ci.id)),
                    rule_bullets: if ci.rule_bullets.is_empty() {
                        vec!["Compare your chosen tile side-by-side with the correct tile below to spot the violated rule.".into()]
                    } else {
                        ci.rule_bullets.clone()
                    },
                    distractor_notes,
                    study_tip: ci.study_tip.clone().unwrap_or_else(|| {
                        "Use the Row/Column/Diagonal visual guides and add your own note below for future review.".into()
                    }),
                    citation: if manifest.citation.is_empty() {
                        "User-imported research / custom pack.".into()
                    } else {
                        manifest.citation.clone()
                    },
                },
            });
        }

        infos.push(BankInfo {
            id: bank_id,
            name: manifest.name.clone(),
            short_name: manifest.id.clone(),
            description: if manifest.description.is_empty() {
                "Imported custom / ICAR matrix reasoning bank.".into()
            } else {
                manifest.description.clone()
            },
            citation: manifest.citation.clone(),
            license: if manifest.license.is_empty() {
                "User-supplied local pack".into()
            } else {
                manifest.license.clone()
            },
            source_url: String::new(),
            installed: count > 0,
            item_count: count,
            data_dir: dir,
        });
    }

    Ok((infos, all_items))
}

pub fn load_all_banks() -> (Vec<BankInfo>, Vec<MatrixItem>) {
    let sandia_items = load_sandia_items().unwrap_or_default();
    let mars_items = load_mars_ib_items().unwrap_or_default();
    let (custom_infos, custom_items) = load_custom_banks().unwrap_or_default();

    let mut banks = vec![
        BankInfo {
            id: "sandia".into(),
            name: "Sandia Progressive Matrices (Matzen et al., 2010)".into(),
            short_name: "Sandia".into(),
            description: "800+ Raven-like 3×3 matrices (8 choices) across 1-Relation, 2-Relation, 3-Relation, and Logic (OR/AND/XOR) categories, normed directly against Raven's APM.".into(),
            citation: SANDIA_CITATION.into(),
            license: "Open research release (Sandia National Laboratories)".into(),
            source_url: "https://github.com/sandialabs/Matrices".into(),
            installed: !sandia_items.is_empty(),
            item_count: sandia_items.len(),
            data_dir: sandia_dir(),
        },
        BankInfo {
            id: "mars_ib".into(),
            name: "MaRs-IB Matrix Reasoning Item Bank (Chierchia et al., 2019)".into(),
            short_name: "MaRs-IB".into(),
            description: "240 open-access 3×3 matrices (3 parallel 80-item test forms, 4 choices) normed on 659 humans with dimensionality scores & reaction-time norms.".into(),
            citation: MARS_CITATION.into(),
            license: "CC Attribution-NonCommercial 3.0 (OSF)".into(),
            source_url: "https://osf.io/g96f4/".into(),
            installed: !mars_items.is_empty(),
            item_count: mars_items.len(),
            data_dir: mars_ib_dir(),
        },
    ];
    banks.extend(custom_infos);

    let mut all_items = Vec::with_capacity(sandia_items.len() + mars_items.len() + custom_items.len());
    all_items.extend(sandia_items);
    all_items.extend(mars_items);
    all_items.extend(custom_items);
    (banks, all_items)
}

pub const CUSTOM_MANIFEST_EXAMPLE: &str = r#"{
  "id": "icar_mr",
  "name": "ICAR Matrix Reasoning (Local Academic Pack)",
  "description": "Local academic import of ICAR Matrix Reasoning items.",
  "citation": "Condon, D. M., & Revelle, W. (2014). The International Cognitive Ability Resource. Intelligence, 43, 52-64.",
  "license": "Scientific Use License (PsychArchives - local only)",
  "items": [
    {
      "id": "MR_01",
      "matrix_image": "images/mr_01_matrix.png",
      "choice_images": [
        "images/mr_01_a.png",
        "images/mr_01_b.png",
        "images/mr_01_c.png",
        "images/mr_01_d.png",
        "images/mr_01_e.png",
        "images/mr_01_f.png"
      ],
      "correct_index": 2,
      "rule_category": "ICAR Matrix Reasoning",
      "rule_tags": ["Shape", "Progression"],
      "norm_accuracy": 0.72,
      "hints": ["Track how the inner shape rotates across each row."],
      "explanation_summary": "Inner figure rotates 90° clockwise from left to right."
    }
  ]
}"#;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::visual_diff::compare_choices;

    #[test]
    fn verify_prefetched_sandia_and_mars_ib_banks() {
        let (banks, items) = load_all_banks();
        let sandia_items: Vec<&MatrixItem> = items.iter().filter(|i| i.bank_id == "sandia").collect();
        let mars_items: Vec<&MatrixItem> = items.iter().filter(|i| i.bank_id == "mars_ib").collect();

        println!(
            "Loaded banks: {:?} | Sandia={} | MaRs-IB={}",
            banks.iter().map(|b| (&b.short_name, b.item_count)).collect::<Vec<_>>(),
            sandia_items.len(),
            mars_items.len()
        );

        assert!(
            sandia_items.len() >= 750,
            "Expected >=750 Sandia items, got {}",
            sandia_items.len()
        );
        assert_eq!(
            mars_items.len(),
            240,
            "Expected 240 MaRs-IB items (3 forms x 80), got {}",
            mars_items.len()
        );

        let a1_1 = sandia_items
            .iter()
            .find(|i| i.display_code == "A1_1")
            .expect("Sandia A1_1 missing");
        assert_eq!(a1_1.choices.len(), 8);
        assert_eq!(a1_1.correct_index, 5);
        assert_eq!(a1_1.rule_category, "1-Relation");
        let diff_sandia = compare_choices(&a1_1.choices[0], &a1_1.choices[a1_1.correct_index])
            .expect("Sandia visual diff failed");
        println!("Sandia A1_1 choice #1 vs #6 diff: {:?}", diff_sandia);
        assert!(!diff_sandia.differed_dimensions.is_empty());

        let logic_count = sandia_items
            .iter()
            .filter(|i| i.rule_category == "Logic (OR/AND/XOR)")
            .count();
        assert_eq!(logic_count, 60, "Expected 60 Sandia logic items (20 OR, 20 AND, 20 XOR)");

        let mut slot_counts = [0usize; 4];
        for it in &mars_items {
            assert_eq!(it.choices.len(), 4);
            assert!(it.norm_accuracy.is_some());
            assert!(it.dimensionality.is_some());
            slot_counts[it.correct_index] += 1;
        }
        println!("MaRs-IB correct_index distribution: {:?}", slot_counts);
        assert!(slot_counts.iter().all(|&c| c >= 30));

        let tf1_1 = mars_items
            .iter()
            .find(|i| i.display_code == "TF1 #01")
            .expect("MaRs-IB TF1 #01 missing");
        let wrong_slot = (tf1_1.correct_index + 1) % 4;
        let diff_mars = compare_choices(&tf1_1.choices[wrong_slot], &tf1_1.choices[tf1_1.correct_index])
            .expect("MaRs-IB visual diff failed");
        println!("MaRs-IB TF1 #01 visual diff: {:?}", diff_mars);
        assert!(!diff_mars.differed_dimensions.is_empty());
    }
}
