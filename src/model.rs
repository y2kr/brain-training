use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum ChoiceSource {

    ImageFile(PathBuf),

    SpriteGrid {
        sheet_path: PathBuf,
        col: u32,
        row: u32,
        cols: u32,
        rows: u32,

        inset_px: u32,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ItemExplanation {
    pub summary: String,
    pub rule_bullets: Vec<String>,
    pub distractor_notes: Vec<Option<String>>,
    pub study_tip: String,
    pub citation: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MatrixItem {
    pub id: String,
    pub bank_id: String,
    pub bank_name: String,
    pub display_code: String,
    pub matrix_image: PathBuf,
    pub choices: Vec<ChoiceSource>,
    pub correct_index: usize,

    pub difficulty: f32,

    pub norm_accuracy: Option<f32>,

    pub norm_rt_ms: Option<f32>,

    pub norm_n: Option<u32>,

    pub dimensionality: Option<u8>,

    pub rule_category: String,

    pub rule_tags: Vec<String>,

    pub hints: Vec<String>,
    pub explanation: ItemExplanation,
}

impl MatrixItem {
    pub fn difficulty_tier(&self) -> DifficultyTier {
        if self.difficulty < 0.30 {
            DifficultyTier::Easy
        } else if self.difficulty < 0.62 {
            DifficultyTier::Medium
        } else {
            DifficultyTier::Hard
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DifficultyTier {
    Easy,
    Medium,
    Hard,
}

impl DifficultyTier {
    pub fn label(self) -> &'static str {
        match self {
            DifficultyTier::Easy => "Easy",
            DifficultyTier::Medium => "Medium",
            DifficultyTier::Hard => "Hard",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BankInfo {
    pub id: String,
    pub name: String,
    pub short_name: String,
    pub description: String,
    pub citation: String,
    pub license: String,
    pub source_url: String,
    pub installed: bool,
    pub item_count: usize,
    pub data_dir: PathBuf,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CustomPackManifest {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub citation: String,
    #[serde(default)]
    pub license: String,
    pub items: Vec<CustomPackItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CustomPackItem {
    pub id: String,

    pub matrix_image: String,

    #[serde(default)]
    pub choice_images: Vec<String>,

    pub choices_sheet: Option<String>,
    #[serde(default = "default_cols")]
    pub sheet_cols: u32,
    #[serde(default = "default_rows")]
    pub sheet_rows: u32,

    pub correct_index: usize,
    #[serde(default)]
    pub rule_category: Option<String>,
    #[serde(default)]
    pub rule_tags: Vec<String>,
    #[serde(default)]
    pub norm_accuracy: Option<f32>,
    #[serde(default)]
    pub norm_rt_ms: Option<f32>,
    #[serde(default)]
    pub dimensionality: Option<u8>,
    #[serde(default)]
    pub hints: Vec<String>,
    #[serde(default)]
    pub explanation_summary: Option<String>,
    #[serde(default)]
    pub rule_bullets: Vec<String>,
    #[serde(default)]
    pub distractor_notes: Vec<Option<String>>,
    #[serde(default)]
    pub study_tip: Option<String>,
}

fn default_cols() -> u32 {
    4
}

fn default_rows() -> u32 {
    2
}

#[allow(dead_code)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AttemptRecord {
    pub id: i64,
    pub item_id: String,
    pub bank_id: String,
    pub rule_category: String,
    pub mode: String,
    pub session_id: Option<i64>,
    pub selected_index: usize,
    pub correct_index: usize,
    pub is_correct: bool,
    pub elapsed_ms: u64,
    pub hints_used: u32,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TestSessionRecord {
    pub id: i64,
    pub preset_name: String,
    pub bank_id: String,
    pub total_items: usize,
    pub correct_items: usize,
    pub elapsed_ms: u64,
    pub time_limit_ms: u64,
    pub norm_expected_correct: Option<f32>,
    pub created_at: String,
}

#[derive(Debug, Clone, Default)]
pub struct RuleStats {
    pub rule_category: String,
    pub attempts: usize,
    pub correct: usize,
    pub avg_ms: f64,
}

impl RuleStats {
    pub fn accuracy(&self) -> f32 {
        if self.attempts == 0 {
            0.0
        } else {
            self.correct as f32 / self.attempts as f32
        }
    }
}
