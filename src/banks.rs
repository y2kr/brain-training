use crate::builtin_banks;
use crate::model::{
    ArcExample, BankInfo, ChoiceSource, CognitiveDomain, CustomPackManifest, ItemExplanation,
    QuestionItem, QuestionPayload,
};
use anyhow::{anyhow, Context, Result};
use calamine::{open_workbook_auto, Data, Reader};
use rand::rngs::StdRng;
use rand::seq::SliceRandom;
use rand::SeedableRng;
use serde::Deserialize;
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

pub const ARC_AGI_ZIP_URL: &str =
    "https://github.com/fchollet/ARC-AGI/archive/refs/heads/master.zip";
pub const ARC_AGI_CITATION: &str = "Chollet, F. (2019). On the Measure of Intelligence. arXiv:1911.01547. Abstraction and Reasoning Corpus (ARC-AGI). https://github.com/fchollet/ARC-AGI";

pub const MENTAL_ROT_ZIP_URL: &str = "https://ndownloader.figshare.com/files/3191717";
pub const MENTAL_ROT_CITATION: &str = "Ganis, G., & Kievit, R. A. (2015). A New Set of Three-Dimensional Shapes for Investigating Mental Rotation Processes: Validation Data and Stimulus Set. Journal of Open Psychology Data, 3(1), e3. https://doi.org/10.5334/jopd.ai";

pub fn legacy_data_dir() -> PathBuf {
    dirs::data_local_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("matrix_test")
}

pub fn app_data_dir() -> PathBuf {
    dirs::data_local_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("brain_training")
}

pub fn ensure_data_dir_migrated() {
    let target = app_data_dir();
    let legacy = legacy_data_dir();
    if !target.exists() && legacy.exists() {
        let _ = copy_dir_recursive(&legacy, &target);
    }
    let _ = fs::create_dir_all(&target);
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

pub fn arc_agi_dir() -> PathBuf {
    banks_dir().join("arc_agi")
}

pub fn mental_rotation_dir() -> PathBuf {
    banks_dir().join("mental_rotation")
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

fn download_file_with_retry(
    url: &str,
    dest: &Path,
    label: &str,
    tx: &Sender<DownloadProgress>,
) -> Result<()> {
    if let Some(p) = dest.parent() {
        fs::create_dir_all(p)?;
    }
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(180))
        .user_agent("brain_training/0.2 (Open-Science Cognitive Trainer)")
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
        if path_str.contains("__MACOSX")
            || path_str.ends_with(".DS_Store")
            || path_str.ends_with("Thumbs.db")
        {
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

fn fetch_sandia_inner(tx: &Sender<DownloadProgress>) -> Result<String> {
    let dir = sandia_dir();
    let zip_path = dir.join("Matzen_et_al_2010_norming_stim.zip");
    let extracted = dir.join("extracted");
    download_file_with_retry(SANDIA_ZIP_URL, &zip_path, "Sandia Matrices (11.5 MB)", tx)?;
    let _ = tx.send(DownloadProgress::Status(
        "Extracting Sandia Matrices archive...".into(),
    ));
    extract_zip_safely(&zip_path, &extracted)?;
    let items = load_sandia_items()?;
    Ok(format!("Sandia Matrices ready: {} items loaded.", items.len()))
}

fn fetch_mars_inner(tx: &Sender<DownloadProgress>) -> Result<String> {
    let dir = mars_ib_dir();
    let extracted = dir.join("extracted");
    download_file_with_retry(
        MARS_DIM_URL,
        &dir.join("item_dimensionality.csv"),
        "MaRs-IB dimensionality CSV",
        tx,
    )?;
    download_file_with_retry(
        MARS_STATS_URL,
        &dir.join("item_stats_by_test_form.csv"),
        "MaRs-IB item norming stats CSV",
        tx,
    )?;
    for (name, url) in [
        ("tf1.zip", MARS_TF1_URL),
        ("tf2.zip", MARS_TF2_URL),
        ("tf3.zip", MARS_TF3_URL),
    ] {
        let zpath = dir.join(name);
        download_file_with_retry(url, &zpath, &format!("MaRs-IB {}", name), tx)?;
        let _ = tx.send(DownloadProgress::Status(format!("Extracting {}...", name)));
        extract_zip_safely(&zpath, &extracted)?;
        std::thread::sleep(Duration::from_millis(600));
    }
    let items = load_mars_ib_items()?;
    Ok(format!(
        "MaRs-IB ready: {} items loaded across 3 test forms.",
        items.len()
    ))
}

fn fetch_arc_inner(tx: &Sender<DownloadProgress>) -> Result<String> {
    let dir = arc_agi_dir();
    let zip_path = dir.join("arc_agi_master.zip");
    let extracted = dir.join("extracted");
    download_file_with_retry(ARC_AGI_ZIP_URL, &zip_path, "ARC-AGI Corpus (~1.5 MB)", tx)?;
    let _ = tx.send(DownloadProgress::Status("Extracting ARC-AGI tasks...".into()));
    extract_zip_safely(&zip_path, &extracted)?;
    let items = load_arc_agi_items()?;
    Ok(format!("ARC-AGI ready: {} grid-induction tasks loaded.", items.len()))
}

fn fetch_mental_rotation_inner(tx: &Sender<DownloadProgress>) -> Result<String> {
    let dir = mental_rotation_dir();
    let zip_path = dir.join("ganis_kievit_2015_jpg.zip");
    let extracted = dir.join("extracted");
    download_file_with_retry(
        MENTAL_ROT_ZIP_URL,
        &zip_path,
        "Ganis & Kievit 3D Mental Rotation (30 MB)",
        tx,
    )?;
    let _ = tx.send(DownloadProgress::Status(
        "Extracting 3D Mental Rotation stimuli...".into(),
    ));
    extract_zip_safely(&zip_path, &extracted)?;
    let items = load_mental_rotation_items()?;
    Ok(format!(
        "3D Mental Rotation ready: {} normed stimuli loaded.",
        items.len()
    ))
}

pub fn download_sandia_bank(tx: Sender<DownloadProgress>) {
    match fetch_sandia_inner(&tx) {
        Ok(msg) => {
            let _ = tx.send(DownloadProgress::Done(msg));
        }
        Err(e) => {
            let _ = tx.send(DownloadProgress::Error(format!(
                "Sandia download failed: {}",
                e
            )));
        }
    }
}

pub fn download_mars_ib_bank(tx: Sender<DownloadProgress>) {
    match fetch_mars_inner(&tx) {
        Ok(msg) => {
            let _ = tx.send(DownloadProgress::Done(msg));
        }
        Err(e) => {
            let _ = tx.send(DownloadProgress::Error(format!(
                "MaRs-IB download failed: {}",
                e
            )));
        }
    }
}

pub fn download_arc_agi_bank(tx: Sender<DownloadProgress>) {
    match fetch_arc_inner(&tx) {
        Ok(msg) => {
            let _ = tx.send(DownloadProgress::Done(msg));
        }
        Err(e) => {
            let _ = tx.send(DownloadProgress::Error(format!(
                "ARC-AGI download failed: {}",
                e
            )));
        }
    }
}

pub fn download_mental_rotation_bank(tx: Sender<DownloadProgress>) {
    match fetch_mental_rotation_inner(&tx) {
        Ok(msg) => {
            let _ = tx.send(DownloadProgress::Done(msg));
        }
        Err(e) => {
            let _ = tx.send(DownloadProgress::Error(format!(
                "3D Mental Rotation download failed: {}",
                e
            )));
        }
    }
}

pub fn download_all_missing_banks(tx: Sender<DownloadProgress>) {
    let mut completed = Vec::new();
    let mut errors = Vec::new();

    if load_arc_agi_items().unwrap_or_default().is_empty() {
        match fetch_arc_inner(&tx) {
            Ok(m) => completed.push(m),
            Err(e) => errors.push(format!("ARC-AGI: {}", e)),
        }
    }
    if load_sandia_items().unwrap_or_default().is_empty() {
        match fetch_sandia_inner(&tx) {
            Ok(m) => completed.push(m),
            Err(e) => errors.push(format!("Sandia: {}", e)),
        }
    }
    if load_mars_ib_items().unwrap_or_default().is_empty() {
        match fetch_mars_inner(&tx) {
            Ok(m) => completed.push(m),
            Err(e) => errors.push(format!("MaRs-IB: {}", e)),
        }
    }
    if load_mental_rotation_items().unwrap_or_default().is_empty() {
        match fetch_mental_rotation_inner(&tx) {
            Ok(m) => completed.push(m),
            Err(e) => errors.push(format!("3D Mental Rotation: {}", e)),
        }
    }

    if errors.is_empty() {
        if completed.is_empty() {
            let _ = tx.send(DownloadProgress::Done(
                "All open-science banks are already installed.".into(),
            ));
        } else {
            let _ = tx.send(DownloadProgress::Done(format!(
                "Downloaded {} bank(s): {}",
                completed.len(),
                completed.join(" | ")
            )));
        }
    } else {
        let _ = tx.send(DownloadProgress::Error(format!(
            "Completed {}, failed {}: {}",
            completed.len(),
            errors.len(),
            errors.join(" | ")
        )));
    }
}

pub fn import_local_pack(path: &Path) -> Result<String> {
    if !path.exists() {
        return Err(anyhow!("Path does not exist: {}", path.display()));
    }

    if path.is_file()
        && path
            .extension()
            .and_then(|e| e.to_str())
            .map(|s| s.eq_ignore_ascii_case("zip"))
            .unwrap_or(false)
    {
        let fname = path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_lowercase();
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
            return Ok(format!(
                "Imported MaRs-IB form archive ({} total MaRs-IB items).",
                n
            ));
        }
        if fname.contains("arc") {
            let dest = arc_agi_dir().join("extracted");
            extract_zip_safely(path, &dest)?;
            let n = load_arc_agi_items()?.len();
            return Ok(format!("Imported ARC-AGI archive ({} tasks).", n));
        }

        let stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("imported_pack")
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                    c
                } else {
                    '_'
                }
            })
            .collect::<String>();
        let dest = custom_banks_dir().join(&stem);
        if dest.exists() {
            fs::remove_dir_all(&dest)?;
        }
        extract_zip_safely(path, &dest)?;
        let manifest_path = find_file_recursive(&dest, "manifest.json").ok_or_else(|| {
            anyhow!("No manifest.json found inside zip. See Bank Manager for the ICAR/custom pack schema.")
        })?;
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
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        let dest = custom_banks_dir().join(if safe_id.is_empty() {
            "custom_pack"
        } else {
            &safe_id
        });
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

fn collect_json_files_recursive(root: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    if !root.exists() {
        return out;
    }
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        if let Ok(entries) = fs::read_dir(&dir) {
            for entry in entries.flatten() {
                let p = entry.path();
                if p.is_dir() {
                    stack.push(p);
                } else if p
                    .extension()
                    .and_then(|e| e.to_str())
                    .map(|e| e.eq_ignore_ascii_case("json"))
                    .unwrap_or(false)
                {
                    out.push(p);
                }
            }
        }
    }
    out.sort();
    out
}

#[derive(Deserialize)]
struct RawArcPair {
    input: Vec<Vec<u8>>,
    output: Vec<Vec<u8>>,
}

#[derive(Deserialize)]
struct RawArcTask {
    train: Vec<RawArcPair>,
    test: Vec<RawArcPair>,
}

pub fn load_arc_agi_items() -> Result<Vec<QuestionItem>> {
    let extracted = arc_agi_dir().join("extracted");
    if !extracted.exists() {
        return Ok(Vec::new());
    }
    let files = collect_json_files_recursive(&extracted);
    let mut items = Vec::new();

    for path in files {
        let p_str = path.to_string_lossy().to_lowercase();
        let is_eval = p_str.contains("evaluation");
        let is_train = p_str.contains("training");
        if !is_eval && !is_train {
            continue;
        }
        let Ok(raw) = fs::read_to_string(&path) else {
            continue;
        };
        let Ok(task) = serde_json::from_str::<RawArcTask>(&raw) else {
            continue;
        };
        let Some(test_case) = task.test.first() else {
            continue;
        };
        if task.train.is_empty() || test_case.input.is_empty() || test_case.output.is_empty() {
            continue;
        }
        let out_h = test_case.output.len();
        let out_w = test_case.output.first().map(|r| r.len()).unwrap_or(0);
        if out_h == 0 || out_w == 0 || out_h > 20 || out_w > 20 {
            continue;
        }

        let stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("task")
            .to_string();

        let mut colors: HashSet<u8> = HashSet::new();
        for row in &test_case.input {
            for &c in row {
                colors.insert(c);
            }
        }
        for row in &test_case.output {
            for &c in row {
                colors.insert(c);
            }
        }
        let same_size = test_case.input.len() == out_h
            && test_case.input.first().map(|r| r.len()).unwrap_or(0) == out_w;
        let area = (out_h * out_w) as f32;
        let base_diff = if is_eval { 0.56 } else { 0.24 };
        let size_factor = ((area / 225.0).min(1.0)) * 0.28;
        let color_factor = ((colors.len() as f32 / 8.0).min(1.0)) * 0.12;
        let shape_penalty = if same_size { 0.0 } else { 0.08 };
        let difficulty = (base_diff + size_factor + color_factor + shape_penalty).clamp(0.10, 0.96);

        let train_examples: Vec<ArcExample> = task
            .train
            .into_iter()
            .map(|p| ArcExample {
                input: p.input,
                output: p.output,
            })
            .collect();

        let split_label = if is_eval { "Evaluation" } else { "Training" };
        let rule_category = if !same_size {
            "ARC-AGI (Resize / Crop / Tile)".into()
        } else if out_h <= 6 && out_w <= 6 {
            "ARC-AGI (Compact Grid Logic)".into()
        } else {
            "ARC-AGI (Object & Spatial Rules)".into()
        };

        let hints = vec![
            format!(
                "Expected output dimensions are {} rows × {} columns ({}).",
                out_h,
                out_w,
                if same_size {
                    "same size as the test input — try 'Copy Input' to start!"
                } else {
                    "different size from the test input — adjust Rows/Cols first."
                }
            ),
            format!(
                "The target output uses {} distinct color(s): check what stays invariant vs. what moves, reflects, fills, or recolors across the {} training examples.",
                colors.len(),
                train_examples.len()
            ),
            "Compare each training input and output object-by-object: look for symmetry, gravity, bounding boxes, color mapping, or counting rules.".into(),
        ];

        items.push(QuestionItem {
            id: format!("arc_agi:{}", stem),
            domain: CognitiveDomain::ArcAgi,
            bank_id: "arc_agi".into(),
            bank_name: "ARC-AGI Grid Induction".into(),
            display_code: format!("ARC {}", stem),
            payload: QuestionPayload::ArcGrid {
                train_examples,
                test_input: test_case.input.clone(),
                expected_output: test_case.output.clone(),
            },
            difficulty,
            norm_accuracy: Some(if is_eval { 0.62 } else { 0.80 }),
            norm_rt_ms: Some(if is_eval { 55000.0 } else { 32000.0 }),
            norm_n: Some(40),
            dimensionality: Some(colors.len().min(9) as u8),
            rule_category,
            rule_tags: vec![
                format!("Split: {}", split_label),
                format!("Output: {}x{}", out_h, out_w),
                format!("{} colors", colors.len()),
            ],
            hints,
            explanation: ItemExplanation {
                summary: format!(
                    "ARC-AGI {} task '{}' ({}×{} target grid). Inspect the side-by-side target grid and mismatch diff below to verify the exact core-knowledge transformation.",
                    split_label, stem, out_h, out_w
                ),
                rule_bullets: vec![
                    format!("Target output size: {} rows × {} columns.", out_h, out_w),
                    format!("Active colors in puzzle: {}.", colors.len()),
                    "ARC-AGI tests human Core Knowledge priors: object persistence, symmetry, spatial containment, counting, and goal-directed transformations.".into(),
                ],
                distractor_notes: Vec::new(),
                study_tip: "Before painting, state your hypothesized rule in one crisp sentence and check that it explains EVERY training pair with zero exceptions.".into(),
                citation: ARC_AGI_CITATION.into(),
            },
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

fn ganis_kievit_norm(angle: u16, mirrored: bool) -> (f32, f32) {
    match (angle, mirrored) {
        (0, false) => (0.981, 1317.0),
        (0, true) => (0.912, 2020.0),
        (50, false) => (0.846, 2170.0),
        (50, true) => (0.937, 2162.0),
        (100, false) => (0.863, 2701.0),
        (100, true) => (0.869, 2919.0),
        (150, false) => (0.782, 3076.0),
        (150, true) => (0.841, 2949.0),
        _ => (0.86, 2400.0),
    }
}

fn parse_mental_rotation_stem(stem: &str) -> Option<(String, u16, bool)> {
    let parts: Vec<&str> = stem.split('_').collect();
    if parts.len() >= 2 {
        if let (Ok(shape_num), Ok(angle)) = (parts[0].parse::<u32>(), parts[1].parse::<u16>()) {
            let is_mirrored = parts
                .get(2)
                .map(|s| s.eq_ignore_ascii_case("r"))
                .unwrap_or(false);
            return Some((format!("Shape #{:02}", shape_num), angle, is_mirrored));
        }
    }
    let upper = stem.to_uppercase();
    if let Some(y_pos) = upper.rfind('Y') {
        if let Ok(angle) = upper[y_pos + 1..].parse::<u16>() {
            let is_mirrored = upper.starts_with('R');
            let shape_tag = stem[..y_pos].trim_start_matches(['R', 'r']).to_string();
            return Some((shape_tag, angle, is_mirrored));
        }
    }
    None
}

pub fn load_mental_rotation_items() -> Result<Vec<QuestionItem>> {
    let extracted = mental_rotation_dir().join("extracted");
    if !extracted.exists() {
        return Ok(Vec::new());
    }
    let images = collect_images_recursive(&extracted);
    let mut items = Vec::new();

    for (stem, path) in images {
        let Some((shape_label, angle_deg, is_mirrored)) = parse_mental_rotation_stem(&stem) else {
            continue;
        };
        let (norm_acc, norm_rt) = ganis_kievit_norm(angle_deg, is_mirrored);
        let angle_diff = match angle_deg {
            0 => 0.12,
            50 => 0.36,
            100 => 0.62,
            150 => 0.84,
            _ => 0.50,
        };
        let difficulty = (0.55 * angle_diff + 0.45 * (1.0 - norm_acc)).clamp(0.08, 0.94);
        let rule_category = format!("3D Rotation ({}° Disparity)", angle_deg);
        let verdict = if is_mirrored {
            "Mirrored (Different)"
        } else {
            "Same (Rotated)"
        };

        items.push(QuestionItem {
            id: format!("mental_rot:{}", stem),
            domain: CognitiveDomain::MentalRotation,
            bank_id: "mental_rotation".into(),
            bank_name: "3D Mental Rotation (Ganis & Kievit, 2015)".into(),
            display_code: format!("{} · {}°", shape_label, angle_deg),
            payload: QuestionPayload::MentalRotation {
                image_path: path,
                angle_deg,
                is_mirrored,
            },
            difficulty,
            norm_accuracy: Some(norm_acc),
            norm_rt_ms: Some(norm_rt),
            norm_n: Some(54),
            dimensionality: Some(3),
            rule_category,
            rule_tags: vec![
                format!("Angle: {}°", angle_deg),
                if is_mirrored { "Mirrored Foil".into() } else { "Identical Rotated".into() },
                "Shepard-Metzler 3D".into(),
            ],
            hints: vec![
                format!("Angular disparity between the two 3D figures is {}° around the vertical axis.", angle_deg),
                "Pick ONE distinctive end-arm (count its cubes!) on the left figure, find the matching end on the right, and trace the right-hand turn to the next arm.".into(),
                "Check chirality (handedness): mentally rotate the main spine first, then check whether the final elbow bends the same way or opposite!".into(),
            ],
            explanation: ItemExplanation {
                summary: format!(
                    "Answer: {} ({}° vertical-axis disparity). In Ganis & Kievit (2015, N=54), participants averaged {:.0}% accuracy and {:.2}s median RT at {}°.",
                    verdict,
                    angle_deg,
                    norm_acc * 100.0,
                    norm_rt / 1000.0,
                    angle_deg
                ),
                rule_bullets: vec![
                    format!("Trial type: {}.", verdict),
                    format!("Angular disparity: {}° around the Y-axis.", angle_deg),
                    "Shepard & Metzler (1971) / Ganis & Kievit (2015) showed human RT grows linearly with rotation angle (~1.3s at 0° up to ~3.1s at 150°).".into(),
                ],
                distractor_notes: Vec::new(),
                study_tip: "Don't try to rotate the entire cube sculpture at once: anchor on the longest straight segment, align it, then check the direction of just one end-hook (left vs. right chirality).".into(),
                citation: MENTAL_ROT_CITATION.into(),
            },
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
        _ => (
            "Pattern",
            "follows a systematic matrix relation",
            "Check both rows and columns carefully.",
        ),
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
            .map(|(f, d)| {
                format!(
                    "{} → {}",
                    describe_sandia_feature(*f).0,
                    describe_sandia_direction(*d).0
                )
            })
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
        Some(a) => {
            (0.60 * (1.0 - a.clamp(0.0, 1.0)) + 0.40 * (base_diff + dir_bonus).min(0.96))
                .clamp(0.03, 0.99)
        }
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
            format!(
                "In the Matzen et al. (2010) human norming study, {:.0}% of participants solved this exact matrix.",
                a * 100.0
            )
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

pub fn load_sandia_items() -> Result<Vec<QuestionItem>> {
    let extracted = sandia_dir().join("extracted");
    let Some(xls_path) = find_file_recursive(&extracted, "Matzen_et_al_2010_norming_stimuli.xls")
    else {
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

        items.push(QuestionItem {
            id: format!("sandia:{}", stim_name),
            domain: CognitiveDomain::Matrix,
            bank_id: "sandia".to_string(),
            bank_name: "Sandia Progressive Matrices".to_string(),
            display_code: stim_name,
            payload: QuestionPayload::Matrix {
                matrix_image: matrix_img.clone(),
                choices,
                correct_index: (ans_1based - 1) as usize,
            },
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

pub fn load_mars_ib_items() -> Result<Vec<QuestionItem>> {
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
                    if let (Ok(item), Ok(dim)) = (
                        item_s.trim().parse::<u32>(),
                        dim_s.trim().parse::<u8>(),
                    ) {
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
                let n = rec
                    .get(2)
                    .and_then(|s| s.trim().parse::<u32>().ok())
                    .unwrap_or(0);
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
        let correct_index = target_paths
            .iter()
            .position(|(is_corr, _)| *is_corr)
            .unwrap_or(0);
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

        items.push(QuestionItem {
            id: item_id,
            domain: CognitiveDomain::Matrix,
            bank_id: "mars_ib".to_string(),
            bank_name: "MaRs-IB (Open Science)".to_string(),
            display_code: format!("{} #{:02}", tf.to_uppercase(), item_num),
            payload: QuestionPayload::Matrix {
                matrix_image: matrix_path.clone(),
                choices,
                correct_index,
            },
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

pub fn load_custom_banks() -> Result<(Vec<BankInfo>, Vec<QuestionItem>)> {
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

            all_items.push(QuestionItem {
                id: format!("{}:{}", bank_id, ci.id),
                domain: CognitiveDomain::Matrix,
                bank_id: bank_id.clone(),
                bank_name: manifest.name.clone(),
                display_code: ci.id.clone(),
                payload: QuestionPayload::Matrix {
                    matrix_image: matrix_path,
                    choices,
                    correct_index: ci.correct_index,
                },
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
                        "Use the Row/Column/Diagonal visual guides to isolate each rule axis.".into()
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
            domain: CognitiveDomain::Matrix,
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
            built_in: false,
            downloadable: false,
            size_hint: "Local import".into(),
            item_count: count,
            data_dir: dir,
        });
    }

    Ok((infos, all_items))
}

pub fn load_all_banks() -> (Vec<BankInfo>, Vec<QuestionItem>) {
    ensure_data_dir_migrated();
    let sandia_items = load_sandia_items().unwrap_or_default();
    let mars_items = load_mars_ib_items().unwrap_or_default();
    let arc_items = load_arc_agi_items().unwrap_or_default();
    let rot_items = load_mental_rotation_items().unwrap_or_default();
    let (builtin_infos, builtin_items) = builtin_banks::load_all_builtin_banks();
    let (custom_infos, custom_items) = load_custom_banks().unwrap_or_default();

    let mut banks = vec![
        BankInfo {
            id: "arc_agi".into(),
            domain: CognitiveDomain::ArcAgi,
            name: "ARC-AGI Grid Induction Corpus (Chollet, 2019)".into(),
            short_name: "ARC-AGI".into(),
            description: "800 visual grid-transformation puzzles testing core-knowledge priors (symmetry, objectness, counting, spatial rules) with an interactive grid painter.".into(),
            citation: ARC_AGI_CITATION.into(),
            license: "Apache-2.0 (GitHub)".into(),
            source_url: "https://github.com/fchollet/ARC-AGI".into(),
            installed: !arc_items.is_empty(),
            built_in: false,
            downloadable: true,
            size_hint: "~1.5 MB".into(),
            item_count: arc_items.len(),
            data_dir: arc_agi_dir(),
        },
        BankInfo {
            id: "mental_rotation".into(),
            domain: CognitiveDomain::MentalRotation,
            name: "3D Mental Rotation (Ganis & Kievit, 2015)".into(),
            short_name: "3D Rotation".into(),
            description: "384 open-access 3D Shepard-Metzler block pairs across 0°, 50°, 100°, and 150° disparities with N=54 human RT & accuracy norms.".into(),
            citation: MENTAL_ROT_CITATION.into(),
            license: "Open research data (Journal of Open Psychology Data / Figshare)".into(),
            source_url: "https://doi.org/10.6084/m9.figshare.1045385".into(),
            installed: !rot_items.is_empty(),
            built_in: false,
            downloadable: true,
            size_hint: "~30 MB".into(),
            item_count: rot_items.len(),
            data_dir: mental_rotation_dir(),
        },
        BankInfo {
            id: "sandia".into(),
            domain: CognitiveDomain::Matrix,
            name: "Sandia Progressive Matrices (Matzen et al., 2010)".into(),
            short_name: "Sandia".into(),
            description: "800+ Raven-like 3×3 matrices (8 choices) across 1-Relation, 2-Relation, 3-Relation, and Logic (OR/AND/XOR) categories, normed directly against Raven's APM.".into(),
            citation: SANDIA_CITATION.into(),
            license: "Open research release (Sandia National Laboratories)".into(),
            source_url: "https://github.com/sandialabs/Matrices".into(),
            installed: !sandia_items.is_empty(),
            built_in: false,
            downloadable: true,
            size_hint: "~11.5 MB".into(),
            item_count: sandia_items.len(),
            data_dir: sandia_dir(),
        },
        BankInfo {
            id: "mars_ib".into(),
            domain: CognitiveDomain::Matrix,
            name: "MaRs-IB Matrix Reasoning Item Bank (Chierchia et al., 2019)".into(),
            short_name: "MaRs-IB".into(),
            description: "240 open-access 3×3 matrices (3 parallel 80-item test forms, 4 choices) normed on 659 humans with dimensionality scores & reaction-time norms.".into(),
            citation: MARS_CITATION.into(),
            license: "CC Attribution-NonCommercial 3.0 (OSF)".into(),
            source_url: "https://osf.io/g96f4/".into(),
            installed: !mars_items.is_empty(),
            built_in: false,
            downloadable: true,
            size_hint: "~15 MB".into(),
            item_count: mars_items.len(),
            data_dir: mars_ib_dir(),
        },
    ];
    banks.extend(builtin_infos);
    banks.extend(custom_infos);

    let mut all_items = Vec::with_capacity(
        sandia_items.len()
            + mars_items.len()
            + arc_items.len()
            + rot_items.len()
            + builtin_items.len()
            + custom_items.len(),
    );
    all_items.extend(builtin_items);
    all_items.extend(arc_items);
    all_items.extend(rot_items);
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
