use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum CognitiveDomain {
    Matrix,
    ArcAgi,
    MentalRotation,
    WordInsight,
    LogicBayes,
    DiscoveryPlanning,
}

impl CognitiveDomain {
    pub fn all() -> &'static [CognitiveDomain] {
        &[
            CognitiveDomain::Matrix,
            CognitiveDomain::ArcAgi,
            CognitiveDomain::MentalRotation,
            CognitiveDomain::WordInsight,
            CognitiveDomain::LogicBayes,
            CognitiveDomain::DiscoveryPlanning,
        ]
    }

    pub fn id(self) -> &'static str {
        match self {
            CognitiveDomain::Matrix => "matrix",
            CognitiveDomain::ArcAgi => "arc_agi",
            CognitiveDomain::MentalRotation => "mental_rotation",
            CognitiveDomain::WordInsight => "word_insight",
            CognitiveDomain::LogicBayes => "logic_bayes",
            CognitiveDomain::DiscoveryPlanning => "discovery_planning",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            CognitiveDomain::Matrix => "Matrices",
            CognitiveDomain::ArcAgi => "ARC-AGI",
            CognitiveDomain::MentalRotation => "3D Rotation",
            CognitiveDomain::WordInsight => "Word Insight",
            CognitiveDomain::LogicBayes => "Logic & Bayes",
            CognitiveDomain::DiscoveryPlanning => "Discovery & Planning",
        }
    }

    pub fn short_label(self) -> &'static str {
        match self {
            CognitiveDomain::Matrix => "Matrices",
            CognitiveDomain::ArcAgi => "ARC-AGI",
            CognitiveDomain::MentalRotation => "3D Rot",
            CognitiveDomain::WordInsight => "Word RAT",
            CognitiveDomain::LogicBayes => "Logic/Bayes",
            CognitiveDomain::DiscoveryPlanning => "Discovery",
        }
    }
}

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
pub struct ArcExample {
    pub input: Vec<Vec<u8>>,
    pub output: Vec<Vec<u8>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EulerCircle {
    pub label: String,
    pub cx: f32,
    pub cy: f32,
    pub r: f32,
    pub color_hex: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EulerDiagram {
    pub valid_caption: String,
    pub valid_circles: Vec<EulerCircle>,
    pub counter_caption: Option<String>,
    pub counter_circles: Vec<EulerCircle>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BayesTree {
    pub population: u32,
    pub population_label: String,
    pub pos_label: String,
    pub neg_label: String,
    pub pos_count: u32,
    pub neg_count: u32,
    pub tp_label: String,
    pub fn_label: String,
    pub fp_label: String,
    pub tn_label: String,
    pub tp_count: u32,
    pub fn_count: u32,
    pub fp_count: u32,
    pub tn_count: u32,
    pub formula_line: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum WasonRuleKind {
    StrictlyAscending,
    AllEven,
    ConstantStep,
    FirstLessThanThird,
    SumUnderTwenty,
    AllPositive,
    StrictlyDescending,
    AscendingDiffIncreasing,
    MultiplesOfTwoOrThree,
    MiddleIsAverage,
    AllDistinct,
    NonDecreasing,
    AlternatingParity,
    IncreasingRatio,
    SumIsEven,
    LastExceedsSumOfFirstTwo,
}

impl WasonRuleKind {
    pub fn matches(self, t: [i32; 3]) -> bool {
        let [a, b, c] = t;
        match self {
            WasonRuleKind::StrictlyAscending => a < b && b < c,
            WasonRuleKind::AllEven => a % 2 == 0 && b % 2 == 0 && c % 2 == 0,
            WasonRuleKind::ConstantStep => (b - a) == (c - b) && b > a,
            WasonRuleKind::FirstLessThanThird => a < c,
            WasonRuleKind::SumUnderTwenty => a + b + c < 20,
            WasonRuleKind::AllPositive => a > 0 && b > 0 && c > 0,
            WasonRuleKind::StrictlyDescending => a > b && b > c,
            WasonRuleKind::AscendingDiffIncreasing => a < b && b < c && (c - b) > (b - a),
            WasonRuleKind::MultiplesOfTwoOrThree => {
                (a % 2 == 0 || a % 3 == 0)
                    && (b % 2 == 0 || b % 3 == 0)
                    && (c % 2 == 0 || c % 3 == 0)
            }
            WasonRuleKind::MiddleIsAverage => a + c == 2 * b,
            WasonRuleKind::AllDistinct => a != b && b != c && a != c,
            WasonRuleKind::NonDecreasing => a <= b && b <= c,
            WasonRuleKind::AlternatingParity => {
                a.rem_euclid(2) != b.rem_euclid(2) && b.rem_euclid(2) != c.rem_euclid(2)
            }
            WasonRuleKind::IncreasingRatio => a > 0 && b > a && c > b && b * b <= a * c,
            WasonRuleKind::SumIsEven => (a + b + c).rem_euclid(2) == 0,
            WasonRuleKind::LastExceedsSumOfFirstTwo => c > a + b,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WasonRuleSpec {
    pub title: String,
    pub seed: [i32; 3],
    pub rule_kind: WasonRuleKind,
    pub candidate_descriptions: Vec<String>,
    pub correct_candidate: usize,
    pub diagnostic_triples: Vec<([i32; 3], bool)>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TolSpec {
    pub peg_capacities: [usize; 3],
    pub start: [Vec<u8>; 3],
    pub goal: [Vec<u8>; 3],
    pub optimal_moves: usize,
    pub optimal_path: Vec<(usize, usize)>,
    pub is_normed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum QuestionPayload {
    Matrix {
        matrix_image: PathBuf,
        choices: Vec<ChoiceSource>,
        correct_index: usize,
    },
    MentalRotation {
        image_path: PathBuf,
        angle_deg: u16,
        is_mirrored: bool,
    },
    WordInsight {
        cues: [String; 3],
        accepted_answers: Vec<String>,
        compounds: [String; 3],
    },
    TextChoice {
        prompt: String,
        context_lines: Vec<String>,
        choices: Vec<String>,
        correct_index: usize,
        euler: Option<EulerDiagram>,
        bayes: Option<BayesTree>,
        intuitive_trap_index: Option<usize>,
        trap_label: Option<String>,
    },
    ArcGrid {
        train_examples: Vec<ArcExample>,
        test_input: Vec<Vec<u8>>,
        expected_output: Vec<Vec<u8>>,
    },
    WasonDiscovery(WasonRuleSpec),
    TowerOfLondon(TolSpec),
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
pub struct QuestionItem {
    pub id: String,
    pub domain: CognitiveDomain,
    pub bank_id: String,
    pub bank_name: String,
    pub display_code: String,
    pub payload: QuestionPayload,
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

impl QuestionItem {
    pub fn difficulty_tier(&self) -> DifficultyTier {
        if self.difficulty < 0.30 {
            DifficultyTier::Easy
        } else if self.difficulty < 0.62 {
            DifficultyTier::Medium
        } else {
            DifficultyTier::Hard
        }
    }

    pub fn choice_count(&self) -> usize {
        match &self.payload {
            QuestionPayload::Matrix { choices, .. } => choices.len(),
            QuestionPayload::MentalRotation { .. } => 2,
            QuestionPayload::TextChoice { choices, .. } => choices.len(),
            _ => 0,
        }
    }

    pub fn correct_choice_index(&self) -> Option<usize> {
        match &self.payload {
            QuestionPayload::Matrix { correct_index, .. } => Some(*correct_index),
            QuestionPayload::MentalRotation { is_mirrored, .. } => {
                Some(if *is_mirrored { 1 } else { 0 })
            }
            QuestionPayload::TextChoice { correct_index, .. } => Some(*correct_index),
            _ => None,
        }
    }

    pub fn supports_timed_test(&self) -> bool {
        matches!(
            self.payload,
            QuestionPayload::Matrix { .. }
                | QuestionPayload::MentalRotation { .. }
                | QuestionPayload::TextChoice { .. }
                | QuestionPayload::WordInsight { .. }
        )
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
    pub domain: CognitiveDomain,
    pub name: String,
    pub short_name: String,
    pub description: String,
    pub citation: String,
    pub license: String,
    pub source_url: String,
    pub installed: bool,
    pub built_in: bool,
    pub downloadable: bool,
    pub size_hint: String,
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
    pub domain: String,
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
    pub domain: String,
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
    #[allow(dead_code)]
    pub domain: String,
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

#[derive(Debug, Clone, Default)]
pub struct DomainStats {
    pub domain: String,
    pub attempts: usize,
    pub correct: usize,
    pub avg_ms: f64,
    pub unique_mastered: usize,
}

impl DomainStats {
    pub fn accuracy(&self) -> f32 {
        if self.attempts == 0 {
            0.0
        } else {
            self.correct as f32 / self.attempts as f32
        }
    }
}
