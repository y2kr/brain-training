use crate::banks::{self, DownloadProgress, CUSTOM_MANIFEST_EXAMPLE};
use crate::icons::{self, APP_ICON_CHOICES};
use crate::model::{BankInfo, DifficultyTier, MatrixItem, RuleStats, TestSessionRecord};
use crate::storage::{OverallSummary, Storage};
use crate::textures::TextureCache;
use crate::ui_widgets::{
    choice_grid_view, explanation_panel_view, font_bold, font_medium, font_regular, font_semibold,
    matrix_view, OverlayMode,
};
use crate::visual_diff::{compare_choices, VisualComparison};
use rand::seq::SliceRandom;
use rand::thread_rng;
use rune::{
    col, el, icon, row, text, Color, ColorScheme, Cursor, Cx, El, Icon, Key, KeyEvent, ScrollSpec,
    SurfaceFit, TextEdit, Tx, WakeKey,
};
use rune_kit::{Button, ButtonVariant, ControlSize, Kit, PaletteSeed, TextInput};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActiveTab {
    Learn,
    Test,
    Analytics,
    Banks,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LearnQueueMode {
    Smart,
    EasyToHard,
    MissedOnly,
    Shuffled,
}

impl LearnQueueMode {
    fn label(self) -> &'static str {
        match self {
            LearnQueueMode::Smart => "Smart Queue",
            LearnQueueMode::EasyToHard => "Easy to Hard",
            LearnQueueMode::MissedOnly => "Missed Only",
            LearnQueueMode::Shuffled => "Shuffled",
        }
    }

    fn next(self) -> Self {
        match self {
            LearnQueueMode::Smart => LearnQueueMode::EasyToHard,
            LearnQueueMode::EasyToHard => LearnQueueMode::MissedOnly,
            LearnQueueMode::MissedOnly => LearnQueueMode::Shuffled,
            LearnQueueMode::Shuffled => LearnQueueMode::Smart,
        }
    }
}

pub struct LearnState {
    bank_filter: String,
    rule_filter: String,
    diff_filter: Option<DifficultyTier>,
    queue_mode: LearnQueueMode,
    instant_reveal_on_wrong: bool,
    queue: Vec<usize>,
    pos: usize,
    selected_choice: Option<usize>,
    revealed: bool,
    retry_wrong_choice: Option<usize>,
    hints_shown: usize,
    overlay: OverlayMode,
    item_started_at: Instant,
    solved_rt_ms: Option<u64>,
    cached_diff: Option<(String, usize, VisualComparison)>,
    recorded_for_current: bool,
}

impl Default for LearnState {
    fn default() -> Self {
        Self {
            bank_filter: "all".into(),
            rule_filter: "all".into(),
            diff_filter: None,
            queue_mode: LearnQueueMode::Smart,
            instant_reveal_on_wrong: false,
            queue: Vec::new(),
            pos: 0,
            selected_choice: None,
            revealed: false,
            retry_wrong_choice: None,
            hints_shown: 0,
            overlay: OverlayMode::None,
            item_started_at: Instant::now(),
            solved_rt_ms: None,
            cached_diff: None,
            recorded_for_current: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TestPreset {
    ApmStyle,
    MarsSprint,
    QuickDiag,
    Custom,
}

pub struct ActiveTest {
    preset_name: String,
    bank_id: String,
    item_indices: Vec<usize>,
    answers: Vec<Option<usize>>,
    flagged: Vec<bool>,
    item_elapsed_ms: Vec<u64>,
    current_idx: usize,
    started_at: Instant,
    item_entered_at: Instant,
    time_limit_secs: u64,
    confirm_submit: bool,
}

pub struct FinishedTest {
    preset_name: String,
    item_indices: Vec<usize>,
    answers: Vec<Option<usize>>,
    item_elapsed_ms: Vec<u64>,
    total_elapsed_ms: u64,
    time_limit_secs: u64,
    correct_count: usize,
    norm_expected_correct: Option<f32>,
    review_idx: usize,
    review_overlay: OverlayMode,
    cached_diff: Option<(String, usize, VisualComparison)>,
}

pub enum TestPhase {
    Setup,
    Running(ActiveTest),
    Finished(FinishedTest),
}

pub struct TestState {
    phase: TestPhase,
    selected_preset: TestPreset,
    mars_form: String,
    custom_bank: String,
    custom_count: usize,
    custom_minutes: u64,
    custom_ordered: bool,
}

impl Default for TestState {
    fn default() -> Self {
        Self {
            phase: TestPhase::Setup,
            selected_preset: TestPreset::ApmStyle,
            mars_form: "TF1".into(),
            custom_bank: "sandia".into(),
            custom_count: 20,
            custom_minutes: 20,
            custom_ordered: true,
        }
    }
}

pub struct AppState {
    tab: ActiveTab,
    dark_mode: bool,
    color_scheme_synced: bool,
    app_icon_id: String,
    banks: Vec<BankInfo>,
    items: Vec<MatrixItem>,
    storage: Storage,
    textures: TextureCache,
    learn: LearnState,
    test: TestState,
    overall_summary: OverallSummary,
    rule_stats: Vec<RuleStats>,
    test_sessions: Vec<TestSessionRecord>,
    missed_ids: HashSet<String>,
    item_history: HashMap<String, (usize, usize)>,
    download_rx: Option<Receiver<DownloadProgress>>,
    bank_status_msg: Option<(bool, String)>,
    import_path_edit: TextEdit,
    show_manifest_schema: bool,
}

impl AppState {
    pub fn init() -> Self {
        let storage = Storage::open(&banks::db_path()).expect("Failed to open SQLite database");
        let dark_mode = storage
            .get_setting("dark_mode")
            .map(|v| v != "false")
            .unwrap_or(true);
        let instant_reveal = storage
            .get_setting("instant_reveal_on_wrong")
            .map(|v| v == "true")
            .unwrap_or(false);
        let app_icon_id = storage
            .get_setting("app_icon_id")
            .unwrap_or_else(|| "brain_6_mono".to_string());

        let _ = rune::set_app_icon(icons::app_icon_bytes(&app_icon_id));

        let (banks, items) = banks::load_all_banks();
        let mut app = Self {
            tab: if items.is_empty() {
                ActiveTab::Banks
            } else {
                ActiveTab::Learn
            },
            dark_mode,
            color_scheme_synced: false,
            app_icon_id,
            banks,
            items,
            storage,
            textures: TextureCache::new(),
            learn: LearnState {
                instant_reveal_on_wrong: instant_reveal,
                ..Default::default()
            },
            test: TestState::default(),
            overall_summary: OverallSummary::default(),
            rule_stats: Vec::new(),
            test_sessions: Vec::new(),
            missed_ids: HashSet::new(),
            item_history: HashMap::new(),
            download_rx: None,
            bank_status_msg: None,
            import_path_edit: TextEdit::new(""),
            show_manifest_schema: false,
        };
        app.refresh_analytics();
        app.rebuild_learn_queue();
        app
    }

    fn kit(&self) -> Kit {
        if self.dark_mode {
            Kit::from_palette(PaletteSeed {
                bg: Color::srgb(0x0f1117),
                fg: Color::srgb(0xf1f5f9),
                accent: Color::srgb(0x6366f1),
            })
        } else {
            Kit::from_palette(PaletteSeed {
                bg: Color::srgb(0xf8fafc),
                fg: Color::srgb(0x0f172a),
                accent: Color::srgb(0x4f46e5),
            })
        }
    }

    fn refresh_analytics(&mut self) {
        self.overall_summary = self.storage.get_overall_summary();
        self.rule_stats = self.storage.get_rule_stats();
        self.test_sessions = self.storage.get_test_sessions();
        self.missed_ids = self.storage.get_missed_item_ids();
        self.item_history = self.storage.get_item_history_map();
    }

    fn reload_banks(&mut self) {
        let (banks, items) = banks::load_all_banks();
        self.banks = banks;
        self.items = items;
        self.textures.clear();
        self.refresh_analytics();
        self.rebuild_learn_queue();
    }

    fn all_rule_categories(&self) -> Vec<String> {
        let mut set: Vec<String> = self
            .items
            .iter()
            .filter(|it| self.learn.bank_filter == "all" || it.bank_id == self.learn.bank_filter)
            .map(|it| it.rule_category.clone())
            .collect();
        set.sort();
        set.dedup();
        set
    }

    fn installed_bank_ids(&self) -> Vec<(String, String)> {
        let mut out = vec![("all".to_string(), "All Banks".to_string())];
        for b in &self.banks {
            if b.installed {
                out.push((b.id.clone(), format!("{} ({})", b.short_name, b.item_count)));
            }
        }
        out
    }

    fn rebuild_learn_queue(&mut self) {
        let rule_acc_map: HashMap<String, f32> = self
            .rule_stats
            .iter()
            .map(|r| (r.rule_category.clone(), r.accuracy()))
            .collect();

        let mut indices: Vec<usize> = self
            .items
            .iter()
            .enumerate()
            .filter(|(_, it)| {
                if self.learn.bank_filter != "all" && it.bank_id != self.learn.bank_filter {
                    return false;
                }
                if self.learn.rule_filter != "all" && it.rule_category != self.learn.rule_filter {
                    return false;
                }
                if let Some(dt) = self.learn.diff_filter {
                    if it.difficulty_tier() != dt {
                        return false;
                    }
                }
                if self.learn.queue_mode == LearnQueueMode::MissedOnly
                    && !self.missed_ids.contains(&it.id)
                {
                    return false;
                }
                true
            })
            .map(|(i, _)| i)
            .collect();

        match self.learn.queue_mode {
            LearnQueueMode::EasyToHard | LearnQueueMode::MissedOnly => {
                indices.sort_by(|&a, &b| {
                    self.items[a]
                        .difficulty
                        .partial_cmp(&self.items[b].difficulty)
                        .unwrap_or(std::cmp::Ordering::Equal)
                });
            }
            LearnQueueMode::Shuffled => {
                let mut rng = thread_rng();
                indices.shuffle(&mut rng);
            }
            LearnQueueMode::Smart => {
                indices.sort_by(|&a, &b| {
                    let ia = &self.items[a];
                    let ib = &self.items[b];
                    let ma = self.missed_ids.contains(&ia.id);
                    let mb = self.missed_ids.contains(&ib.id);
                    let seen_a = self.item_history.contains_key(&ia.id);
                    let seen_b = self.item_history.contains_key(&ib.id);
                    let ra = rule_acc_map.get(&ia.rule_category).copied().unwrap_or(0.6);
                    let rb = rule_acc_map.get(&ib.rule_category).copied().unwrap_or(0.6);
                    let prio_a = if ma {
                        0
                    } else if !seen_a {
                        1
                    } else {
                        2
                    };
                    let prio_b = if mb {
                        0
                    } else if !seen_b {
                        1
                    } else {
                        2
                    };
                    prio_a
                        .cmp(&prio_b)
                        .then_with(|| ra.partial_cmp(&rb).unwrap_or(std::cmp::Ordering::Equal))
                        .then_with(|| {
                            ia.difficulty
                                .partial_cmp(&ib.difficulty)
                                .unwrap_or(std::cmp::Ordering::Equal)
                        })
                });
            }
        }

        self.learn.queue = indices;
        self.learn.pos = 0;
        self.reset_learn_item_state();
    }

    fn reset_learn_item_state(&mut self) {
        self.learn.selected_choice = None;
        self.learn.revealed = false;
        self.learn.retry_wrong_choice = None;
        self.learn.hints_shown = 0;
        self.learn.overlay = OverlayMode::None;
        self.learn.item_started_at = Instant::now();
        self.learn.solved_rt_ms = None;
        self.learn.cached_diff = None;
        self.learn.recorded_for_current = false;
    }

    fn current_learn_item(&self) -> Option<&MatrixItem> {
        let idx = *self.learn.queue.get(self.learn.pos)?;
        self.items.get(idx)
    }

    fn handle_learn_choice(&mut self, choice_idx: usize) {
        let Some(item) = self.current_learn_item().cloned() else {
            return;
        };
        if self.learn.revealed || choice_idx >= item.choices.len() {
            return;
        }
        let elapsed_ms = self.learn.item_started_at.elapsed().as_millis() as u64;
        let is_correct = choice_idx == item.correct_index;

        if !self.learn.recorded_for_current {
            let _ = self.storage.record_attempt(
                &item.id,
                &item.bank_id,
                &item.rule_category,
                "learn",
                None,
                choice_idx,
                item.correct_index,
                elapsed_ms,
                self.learn.hints_shown as u32,
            );
            self.learn.recorded_for_current = true;
            self.learn.solved_rt_ms = Some(elapsed_ms);
            self.refresh_analytics();
        }

        if is_correct || self.learn.instant_reveal_on_wrong {
            self.learn.selected_choice = Some(choice_idx);
            self.learn.revealed = true;
            self.learn.retry_wrong_choice = None;
            if !is_correct {
                if let Some(diff) = compare_choices(
                    &item.choices[choice_idx],
                    &item.choices[item.correct_index],
                ) {
                    self.learn.cached_diff = Some((item.id.clone(), choice_idx, diff));
                }
            }
        } else {
            self.learn.selected_choice = Some(choice_idx);
            self.learn.retry_wrong_choice = Some(choice_idx);
            if self.learn.hints_shown < item.hints.len() {
                self.learn.hints_shown += 1;
            }
        }
    }

    fn reveal_learn_solution(&mut self) {
        let Some(item) = self.current_learn_item().cloned() else {
            return;
        };
        self.learn.revealed = true;
        self.learn.overlay = OverlayMode::suggested_for(&item);
        if let Some(sel) = self.learn.selected_choice {
            if sel != item.correct_index && sel < item.choices.len() {
                if let Some(diff) =
                    compare_choices(&item.choices[sel], &item.choices[item.correct_index])
                {
                    self.learn.cached_diff = Some((item.id.clone(), sel, diff));
                }
            }
        }
    }

    fn learn_prev(&mut self) {
        if self.learn.pos > 0 {
            self.learn.pos -= 1;
            self.reset_learn_item_state();
        }
    }

    fn learn_next(&mut self) {
        if self.learn.pos + 1 < self.learn.queue.len() {
            self.learn.pos += 1;
            self.reset_learn_item_state();
        }
    }

    fn learn_hint(&mut self) {
        if let Some(item) = self.current_learn_item() {
            if !self.learn.revealed && self.learn.hints_shown < item.hints.len() {
                self.learn.hints_shown += 1;
            }
        }
    }

    fn jump_to_drill_rule(&mut self, rule_category: String) {
        self.learn.bank_filter = "all".into();
        self.learn.diff_filter = None;
        self.learn.rule_filter = rule_category;
        self.learn.queue_mode = LearnQueueMode::Smart;
        self.rebuild_learn_queue();
        self.tab = ActiveTab::Learn;
    }

    fn jump_to_missed_queue(&mut self) {
        self.learn.bank_filter = "all".into();
        self.learn.diff_filter = None;
        self.learn.rule_filter = "all".into();
        self.learn.queue_mode = LearnQueueMode::MissedOnly;
        self.rebuild_learn_queue();
        self.tab = ActiveTab::Learn;
    }

    fn start_test_preset(&mut self) {
        let mut rng = thread_rng();
        let (preset_name, bank_id, time_limit_secs, mut indices) = match self.test.selected_preset {
            TestPreset::ApmStyle => {
                let pick_bucket = |items: &[MatrixItem],
                                   hist: &HashMap<String, (usize, usize)>,
                                   cat: &str,
                                   want: usize,
                                   rng: &mut rand::rngs::ThreadRng|
                 -> Vec<usize> {
                    let mut unseen: Vec<usize> = items
                        .iter()
                        .enumerate()
                        .filter(|(_, it)| {
                            it.bank_id == "sandia"
                                && it.rule_category == cat
                                && !hist.contains_key(&it.id)
                        })
                        .map(|(i, _)| i)
                        .collect();
                    let mut seen: Vec<usize> = items
                        .iter()
                        .enumerate()
                        .filter(|(_, it)| {
                            it.bank_id == "sandia"
                                && it.rule_category == cat
                                && hist.contains_key(&it.id)
                        })
                        .map(|(i, _)| i)
                        .collect();
                    unseen.shuffle(rng);
                    seen.shuffle(rng);
                    unseen.extend(seen);
                    unseen.truncate(want);
                    unseen
                };

                let mut chosen = Vec::new();
                chosen.extend(pick_bucket(
                    &self.items,
                    &self.item_history,
                    "1-Relation",
                    6,
                    &mut rng,
                ));
                chosen.extend(pick_bucket(
                    &self.items,
                    &self.item_history,
                    "2-Relation",
                    10,
                    &mut rng,
                ));
                chosen.extend(pick_bucket(
                    &self.items,
                    &self.item_history,
                    "3-Relation",
                    14,
                    &mut rng,
                ));
                chosen.extend(pick_bucket(
                    &self.items,
                    &self.item_history,
                    "Logic (OR/AND/XOR)",
                    6,
                    &mut rng,
                ));
                chosen.sort_by(|&a, &b| {
                    self.items[a]
                        .difficulty
                        .partial_cmp(&self.items[b].difficulty)
                        .unwrap_or(std::cmp::Ordering::Equal)
                });
                (
                    "APM-Style Exam (36 items)".to_string(),
                    "sandia".to_string(),
                    40 * 60,
                    chosen,
                )
            }
            TestPreset::MarsSprint => {
                let prefix = format!("{} ", self.test.mars_form);
                let mut chosen: Vec<usize> = self
                    .items
                    .iter()
                    .enumerate()
                    .filter(|(_, it)| {
                        it.bank_id == "mars_ib" && it.display_code.starts_with(&prefix)
                    })
                    .map(|(i, _)| i)
                    .collect();
                chosen.sort_by(|&a, &b| {
                    self.items[a].display_code.cmp(&self.items[b].display_code)
                });
                (
                    format!("MaRs-IB Standard Sprint ({})", self.test.mars_form),
                    "mars_ib".to_string(),
                    8 * 60,
                    chosen,
                )
            }
            TestPreset::QuickDiag => {
                let mut pool: Vec<usize> = self
                    .items
                    .iter()
                    .enumerate()
                    .filter(|(_, it)| {
                        self.test.custom_bank == "all" || it.bank_id == self.test.custom_bank
                    })
                    .map(|(i, _)| i)
                    .collect();
                pool.shuffle(&mut rng);
                pool.truncate(12);
                pool.sort_by(|&a, &b| {
                    self.items[a]
                        .difficulty
                        .partial_cmp(&self.items[b].difficulty)
                        .unwrap_or(std::cmp::Ordering::Equal)
                });
                (
                    "Quick Diagnostic (12 items)".to_string(),
                    self.test.custom_bank.clone(),
                    15 * 60,
                    pool,
                )
            }
            TestPreset::Custom => {
                let mut pool: Vec<usize> = self
                    .items
                    .iter()
                    .enumerate()
                    .filter(|(_, it)| {
                        self.test.custom_bank == "all" || it.bank_id == self.test.custom_bank
                    })
                    .map(|(i, _)| i)
                    .collect();
                pool.shuffle(&mut rng);
                pool.truncate(self.test.custom_count.max(1));
                if self.test.custom_ordered {
                    pool.sort_by(|&a, &b| {
                        self.items[a]
                            .difficulty
                            .partial_cmp(&self.items[b].difficulty)
                            .unwrap_or(std::cmp::Ordering::Equal)
                    });
                }
                (
                    format!("Custom Exam ({} items)", pool.len()),
                    self.test.custom_bank.clone(),
                    self.test.custom_minutes.max(1) * 60,
                    pool,
                )
            }
        };

        if indices.is_empty() {
            indices = (0..self.items.len().min(12)).collect();
        }
        if indices.is_empty() {
            return;
        }

        let n = indices.len();
        let now = Instant::now();
        self.test.phase = TestPhase::Running(ActiveTest {
            preset_name,
            bank_id,
            item_indices: indices,
            answers: vec![None; n],
            flagged: vec![false; n],
            item_elapsed_ms: vec![0; n],
            current_idx: 0,
            started_at: now,
            item_entered_at: now,
            time_limit_secs,
            confirm_submit: false,
        });
    }

    fn finish_active_test(&mut self) {
        let prev = std::mem::replace(&mut self.test.phase, TestPhase::Setup);
        let TestPhase::Running(mut active) = prev else {
            self.test.phase = prev;
            return;
        };

        let cur = active.current_idx;
        if cur < active.item_elapsed_ms.len() {
            active.item_elapsed_ms[cur] += active.item_entered_at.elapsed().as_millis() as u64;
        }
        let total_elapsed_ms = active.started_at.elapsed().as_millis() as u64;

        let mut correct_count = 0usize;
        let mut norm_sum = 0.0f32;
        let mut norm_count = 0usize;

        for (i, &item_idx) in active.item_indices.iter().enumerate() {
            let item = &self.items[item_idx];
            if let Some(ans) = active.answers[i] {
                if ans == item.correct_index {
                    correct_count += 1;
                }
            }
            if let Some(a) = item.norm_accuracy {
                norm_sum += a;
                norm_count += 1;
            }
        }
        let norm_expected = if norm_count > 0 {
            Some(norm_sum * (active.item_indices.len() as f32 / norm_count as f32))
        } else {
            None
        };

        let session_id = self
            .storage
            .record_test_session(
                &active.preset_name,
                &active.bank_id,
                active.item_indices.len(),
                correct_count,
                total_elapsed_ms,
                active.time_limit_secs * 1000,
                norm_expected,
            )
            .ok();

        for (i, &item_idx) in active.item_indices.iter().enumerate() {
            let item = &self.items[item_idx];
            if let Some(ans) = active.answers[i] {
                let _ = self.storage.record_attempt(
                    &item.id,
                    &item.bank_id,
                    &item.rule_category,
                    "test",
                    session_id,
                    ans,
                    item.correct_index,
                    active.item_elapsed_ms[i],
                    0,
                );
            }
        }
        self.refresh_analytics();

        let mut fin = FinishedTest {
            preset_name: active.preset_name,
            item_indices: active.item_indices,
            answers: active.answers,
            item_elapsed_ms: active.item_elapsed_ms,
            total_elapsed_ms,
            time_limit_secs: active.time_limit_secs,
            correct_count,
            norm_expected_correct: norm_expected,
            review_idx: 0,
            review_overlay: OverlayMode::None,
            cached_diff: None,
        };
        Self::compute_review_diff(&self.items, &mut fin);
        self.test.phase = TestPhase::Finished(fin);
    }

    fn compute_review_diff(items: &[MatrixItem], fin: &mut FinishedTest) {
        fin.cached_diff = None;
        if let Some(&item_idx) = fin.item_indices.get(fin.review_idx) {
            let item = &items[item_idx];
            if let Some(sel) = fin.answers[fin.review_idx] {
                if sel != item.correct_index && sel < item.choices.len() {
                    if let Some(d) =
                        compare_choices(&item.choices[sel], &item.choices[item.correct_index])
                    {
                        fin.cached_diff = Some((item.id.clone(), sel, d));
                    }
                }
            }
        }
    }

    fn set_review_index(&mut self, idx: usize) {
        if let TestPhase::Finished(fin) = &mut self.test.phase {
            if idx < fin.item_indices.len() {
                fin.review_idx = idx;
                fin.review_overlay = OverlayMode::None;
                Self::compute_review_diff(&self.items, fin);
            }
        }
    }

    fn test_jump(&mut self, idx: usize) {
        if let TestPhase::Running(active) = &mut self.test.phase {
            if idx < active.item_indices.len() && idx != active.current_idx {
                let cur = active.current_idx;
                active.item_elapsed_ms[cur] += active.item_entered_at.elapsed().as_millis() as u64;
                active.current_idx = idx;
                active.item_entered_at = Instant::now();
            }
        }
    }

    fn test_pick(&mut self, choice_idx: usize) {
        if let TestPhase::Running(active) = &mut self.test.phase {
            let cur = active.current_idx;
            active.answers[cur] = Some(choice_idx);
        }
    }

    fn select_app_icon(&mut self, id: &str) {
        self.app_icon_id = id.to_string();
        let _ = self.storage.set_setting("app_icon_id", id);
        let _ = rune::set_app_icon(icons::app_icon_bytes(id));
    }

    fn import_path(&mut self, path: PathBuf) {
        match banks::import_local_pack(&path) {
            Ok(msg) => {
                self.bank_status_msg = Some((false, msg));
                self.reload_banks();
            }
            Err(e) => {
                self.bank_status_msg = Some((true, format!("Import failed: {}", e)));
            }
        }
    }
}

pub fn poll_app(s: &mut AppState, _t: f64, tx: &mut Tx) -> bool {
    let mut changed = false;

    if !s.color_scheme_synced {
        s.color_scheme_synced = true;
        tx.set_color_scheme(if s.dark_mode {
            ColorScheme::Dark
        } else {
            ColorScheme::Light
        });
    }

    let mut finished_dl = false;
    if let Some(rx) = &s.download_rx {
        while let Ok(msg) = rx.try_recv() {
            changed = true;
            match msg {
                DownloadProgress::Status(st) => s.bank_status_msg = Some((false, st)),
                DownloadProgress::Done(st) => {
                    s.bank_status_msg = Some((false, st));
                    finished_dl = true;
                }
                DownloadProgress::Error(e) => {
                    s.bank_status_msg = Some((true, e));
                    finished_dl = true;
                }
            }
        }
        tx.wake_after_key(WakeKey::new(1), Duration::from_millis(120));
    }
    if finished_dl {
        s.download_rx = None;
        s.reload_banks();
        changed = true;
    }

    let mut auto_finish = false;
    if let TestPhase::Running(active) = &s.test.phase {
        let elapsed = active.started_at.elapsed().as_secs();
        if elapsed >= active.time_limit_secs {
            auto_finish = true;
        } else {
            tx.wake_after_key(WakeKey::new(2), Duration::from_millis(500));
            changed = true;
        }
    }
    if auto_finish {
        s.finish_active_test();
        changed = true;
    }

    changed
}

pub fn handle_key(s: &mut AppState, ev: &KeyEvent, tx: &mut Tx) -> bool {
    if tx.text_focused() {
        return false;
    }
    if ev.mods.ctrl || ev.mods.alt || ev.mods.cmd {
        return false;
    }

    match &ev.key {
        Key::Text(ch) => match ch.as_str() {
            "f" | "F" => {
                tx.toggle_full_screen();
                true
            }
            "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" => {
                let idx = (ch.as_bytes()[0] - b'1') as usize;
                match s.tab {
                    ActiveTab::Learn => {
                        s.handle_learn_choice(idx);
                        true
                    }
                    ActiveTab::Test => {
                        if let TestPhase::Running(active) = &s.test.phase {
                            let max_c = s
                                .items
                                .get(active.item_indices[active.current_idx])
                                .map(|it| it.choices.len())
                                .unwrap_or(0);
                            if idx < max_c {
                                s.test_pick(idx);
                                return true;
                            }
                        }
                        false
                    }
                    _ => false,
                }
            }
            "h" | "H" if s.tab == ActiveTab::Learn => {
                s.learn_hint();
                true
            }
            "r" | "R" if s.tab == ActiveTab::Learn => {
                s.reveal_learn_solution();
                true
            }
            "m" | "M" if s.tab == ActiveTab::Test => {
                if let TestPhase::Running(active) = &mut s.test.phase {
                    let cur = active.current_idx;
                    active.flagged[cur] = !active.flagged[cur];
                    return true;
                }
                false
            }
            _ => false,
        },
        Key::Left => match s.tab {
            ActiveTab::Learn => {
                s.learn_prev();
                true
            }
            ActiveTab::Test => {
                if let TestPhase::Running(active) = &s.test.phase {
                    if active.current_idx > 0 {
                        let target = active.current_idx - 1;
                        s.test_jump(target);
                        return true;
                    }
                }
                false
            }
            _ => false,
        },
        Key::Right => match s.tab {
            ActiveTab::Learn => {
                s.learn_next();
                true
            }
            ActiveTab::Test => {
                if let TestPhase::Running(active) = &s.test.phase {
                    if active.current_idx + 1 < active.item_indices.len() {
                        let target = active.current_idx + 1;
                        s.test_jump(target);
                        return true;
                    }
                }
                false
            }
            _ => false,
        },
        _ => false,
    }
}

fn nav_btn(label: &str, ic: &'static Icon, active: bool, target: ActiveTab, k: &Kit) -> El {
    Button::new(label)
        .icon(ic)
        .control_size(ControlSize::Large)
        .variant(if active {
            ButtonVariant::Contrast
        } else {
            ButtonVariant::Ghost
        })
        .pressed(active)
        .on_press(move |s: &mut AppState| s.tab = target)
        .build(k)
}

fn chip_btn(
    label: String,
    ic: &'static Icon,
    active: bool,
    k: &Kit,
    handler: impl Fn(&mut AppState) + 'static,
) -> El {
    Button::new(label)
        .icon(ic)
        .control_size(ControlSize::Regular)
        .variant(if active {
            ButtonVariant::Contrast
        } else {
            ButtonVariant::Neutral
        })
        .pressed(active)
        .on_press(handler)
        .build(k)
}

fn card_frame(k: &Kit) -> El {
    col()
        .padding(14.0)
        .gap(8.0)
        .radius(10.0)
        .fill(k.c.layer_01)
        .border(1.0, k.c.border_base)
}

pub fn view(s: &AppState, cx: &mut Cx<AppState>) -> El {
    let k = s.kit();
    let is_fs = cx.is_full_screen();

    let mut brand = row().gap(10.0).center_y();
    if let Some(px) = s
        .textures
        .get_icon_preview_pixels(&s.app_icon_id, icons::app_icon_bytes(&s.app_icon_id))
    {
        brand = brand.child(
            el().size(28.0, 28.0)
                .radius(6.0)
                .pixels_fit(&px, SurfaceFit::Fit),
        );
    } else {
        brand = brand.child(icon(&icons::BRAIN, 22.0).color(k.c.icon_accent));
    }
    brand = brand.child(
        text("Raven Matrix Trainer")
            .font(font_bold(16.0))
            .color(k.c.text_base),
    );

    let tabs = row()
        .gap(6.0)
        .center_y()
        .child(nav_btn("Learn", &icons::BOOK, s.tab == ActiveTab::Learn, ActiveTab::Learn, &k))
        .child(nav_btn("Test", &icons::TIMER, s.tab == ActiveTab::Test, ActiveTab::Test, &k))
        .child(nav_btn(
            "Analytics",
            &icons::CHART,
            s.tab == ActiveTab::Analytics,
            ActiveTab::Analytics,
            &k,
        ))
        .child(nav_btn(
            "Banks",
            &icons::DATABASE,
            s.tab == ActiveTab::Banks,
            ActiveTab::Banks,
            &k,
        ));

    let right_controls = row()
        .gap(8.0)
        .center_y()
        .child(
            el().px(9.0)
                .py(4.0)
                .radius(999.0)
                .fill(k.c.layer_02)
                .border(1.0, k.c.border_muted)
                .child(
                    text(format!("{} items", s.items.len()))
                        .font(font_medium(11.5))
                        .color(k.c.text_muted),
                ),
        )
        .child(
            Button::new(if is_fs { "Exit Full" } else { "Fullscreen" })
                .icon(if is_fs {
                    &icons::MINIMIZE
                } else {
                    &icons::MAXIMIZE
                })
                .shortcut("F")
                .control_size(ControlSize::Regular)
                .variant(ButtonVariant::Neutral)
                .on_press(|_: &mut AppState, tx: &mut Tx| tx.toggle_full_screen())
                .build(&k),
        )
        .child(
            Button::new(if s.dark_mode { "Light" } else { "Dark" })
                .icon(if s.dark_mode {
                    &icons::SUN
                } else {
                    &icons::MOON
                })
                .control_size(ControlSize::Regular)
                .variant(ButtonVariant::Neutral)
                .on_press(|s: &mut AppState, tx: &mut Tx| {
                    s.dark_mode = !s.dark_mode;
                    let _ = s.storage.set_setting(
                        "dark_mode",
                        if s.dark_mode { "true" } else { "false" },
                    );
                    tx.set_color_scheme(if s.dark_mode {
                        ColorScheme::Dark
                    } else {
                        ColorScheme::Light
                    });
                })
                .build(&k),
        );

    let insets = cx.chrome_insets();
    let top_bar = row()
        .w_full()
        .px(16.0)
        .pl(16.0 + insets.leading)
        .pt(10.0 + insets.top)
        .pb(10.0)
        .justify_between()
        .center_y()
        .fill(k.c.layer_01)
        .border_sides([0.0, 0.0, 1.0, 0.0], k.c.border_base)
        .window_drag()
        .child(row().gap(18.0).center_y().child(brand).child(tabs))
        .child(right_controls.mr(insets.trailing));

    let body = match s.tab {
        ActiveTab::Learn => view_learn(s, &k),
        ActiveTab::Test => view_test(s, &k),
        ActiveTab::Analytics => view_analytics(s, &k),
        ActiveTab::Banks => view_banks(s, &k),
    };

    col()
        .w_full()
        .h_full()
        .fill(k.c.bg_base)
        .child(top_bar)
        .child(body.grow(1.0).min_h(0.0).w_full())
}

fn view_learn(s: &AppState, k: &Kit) -> El {
    if s.items.is_empty() {
        return col()
            .w_full()
            .h_full()
            .center()
            .gap(12.0)
            .child(icon(&icons::DATABASE, 36.0).color(k.c.icon_muted))
            .child(
                text("No Question Banks Installed")
                    .font(font_bold(18.0))
                    .color(k.c.text_base),
            )
            .child(
                text("Open the Banks tab to download Sandia Matrices or MaRs-IB, or import a local pack.")
                    .font(font_regular(13.5))
                    .color(k.c.text_muted),
            )
            .child(
                Button::new("Open Question Banks")
                    .icon(&icons::DATABASE)
                    .variant(ButtonVariant::Contrast)
                    .control_size(ControlSize::Large)
                    .on_press(|s: &mut AppState| s.tab = ActiveTab::Banks)
                    .build(k),
            );
    }

    let bank_label = if s.learn.bank_filter == "all" {
        "Bank: All".to_string()
    } else {
        let name = s
            .banks
            .iter()
            .find(|b| b.id == s.learn.bank_filter)
            .map(|b| b.short_name.as_str())
            .unwrap_or(&s.learn.bank_filter);
        format!("Bank: {}", name)
    };

    let rule_label = if s.learn.rule_filter == "all" {
        "Rule: All".to_string()
    } else {
        format!("Rule: {}", s.learn.rule_filter)
    };

    let diff_label = format!(
        "Difficulty: {}",
        s.learn.diff_filter.map(|d| d.label()).unwrap_or("All")
    );

    let filter_bar = row()
        .w_full()
        .px(16.0)
        .py(8.0)
        .gap(8.0)
        .flex_wrap()
        .center_y()
        .fill(k.c.layer_01)
        .border_sides([0.0, 0.0, 1.0, 0.0], k.c.border_muted)
        .child(chip_btn(
            bank_label,
            &icons::DATABASE,
            s.learn.bank_filter != "all",
            k,
            |s: &mut AppState| {
                let ids = s.installed_bank_ids();
                let cur = ids
                    .iter()
                    .position(|(id, _)| *id == s.learn.bank_filter)
                    .unwrap_or(0);
                let next = (cur + 1) % ids.len().max(1);
                s.learn.bank_filter = ids[next].0.clone();
                s.learn.rule_filter = "all".into();
                s.rebuild_learn_queue();
            },
        ))
        .child(chip_btn(
            rule_label,
            &icons::LAYERS,
            s.learn.rule_filter != "all",
            k,
            |s: &mut AppState| {
                let mut cats = vec!["all".to_string()];
                cats.extend(s.all_rule_categories());
                let cur = cats
                    .iter()
                    .position(|c| *c == s.learn.rule_filter)
                    .unwrap_or(0);
                let next = (cur + 1) % cats.len().max(1);
                s.learn.rule_filter = cats[next].clone();
                s.rebuild_learn_queue();
            },
        ))
        .child(chip_btn(
            diff_label,
            &icons::TARGET,
            s.learn.diff_filter.is_some(),
            k,
            |s: &mut AppState| {
                s.learn.diff_filter = match s.learn.diff_filter {
                    None => Some(DifficultyTier::Easy),
                    Some(DifficultyTier::Easy) => Some(DifficultyTier::Medium),
                    Some(DifficultyTier::Medium) => Some(DifficultyTier::Hard),
                    Some(DifficultyTier::Hard) => None,
                };
                s.rebuild_learn_queue();
            },
        ))
        .child(chip_btn(
            format!("Queue: {}", s.learn.queue_mode.label()),
            &icons::SPARKLES,
            s.learn.queue_mode != LearnQueueMode::Smart,
            k,
            |s: &mut AppState| {
                s.learn.queue_mode = s.learn.queue_mode.next();
                s.rebuild_learn_queue();
            },
        ))
        .child(chip_btn(
            if s.learn.instant_reveal_on_wrong {
                "Wrong: Instant Reveal".into()
            } else {
                "Wrong: Hint & Retry".into()
            },
            if s.learn.instant_reveal_on_wrong {
                &icons::EYE
            } else {
                &icons::LIGHTBULB
            },
            s.learn.instant_reveal_on_wrong,
            k,
            |s: &mut AppState| {
                s.learn.instant_reveal_on_wrong = !s.learn.instant_reveal_on_wrong;
                let _ = s.storage.set_setting(
                    "instant_reveal_on_wrong",
                    if s.learn.instant_reveal_on_wrong {
                        "true"
                    } else {
                        "false"
                    },
                );
            },
        ));

    let Some(item) = s.current_learn_item() else {
        return col()
            .w_full()
            .h_full()
            .child(filter_bar)
            .child(
                col()
                    .w_full()
                    .grow(1.0)
                    .center()
                    .gap(10.0)
                    .child(
                        text("No items match the active filters.")
                            .font(font_bold(16.0))
                            .color(k.c.text_base),
                    )
                    .child(
                        Button::new("Reset Filters")
                            .icon(&icons::ROTATE_CCW)
                            .variant(ButtonVariant::Contrast)
                            .on_press(|s: &mut AppState| {
                                s.learn.bank_filter = "all".into();
                                s.learn.rule_filter = "all".into();
                                s.learn.diff_filter = None;
                                s.learn.queue_mode = LearnQueueMode::Smart;
                                s.rebuild_learn_queue();
                            })
                            .build(k),
                    ),
            );
    };

    let diff_col = match item.difficulty_tier() {
        DifficultyTier::Easy => Color::srgb(0x22c55e),
        DifficultyTier::Medium => Color::srgb(0xf59e0b),
        DifficultyTier::Hard => Color::srgb(0xef4444),
    };

    let item_header = row()
        .gap(10.0)
        .center_y()
        .flex_wrap()
        .child(
            text(format!("{}  |  {}", item.bank_name, item.display_code))
                .font(font_semibold(14.5))
                .color(k.c.text_base),
        )
        .child(
            el().px(8.0)
                .py(2.0)
                .radius(6.0)
                .fill(k.c.layer_02)
                .child(
                    text(format!("{} / {}", s.learn.pos + 1, s.learn.queue.len()))
                        .font(font_medium(12.0))
                        .color(k.c.text_muted),
                ),
        )
        .child(
            el().px(8.0)
                .py(2.0)
                .radius(6.0)
                .fill(diff_col.alpha(0.18))
                .child(
                    text(item.difficulty_tier().label())
                        .font(font_semibold(12.0))
                        .color(diff_col),
                ),
        )
        .child(
            text("Untimed")
                .font(font_regular(12.0))
                .color(k.c.text_faint),
        );

    let mut overlay_bar = row().gap(4.0).flex_wrap().center_y();
    for &ov in OverlayMode::all() {
        overlay_bar = overlay_bar.child(
            Button::new(ov.label())
                .icon(ov.icon())
                .control_size(ControlSize::Small)
                .variant(if s.learn.overlay == ov {
                    ButtonVariant::Contrast
                } else {
                    ButtonVariant::Ghost
                })
                .pressed(s.learn.overlay == ov)
                .on_press(move |s: &mut AppState| s.learn.overlay = ov)
                .build(k),
        );
    }
    if s.learn.revealed || s.learn.hints_shown >= 2 {
        let suggested = OverlayMode::suggested_for(item);
        overlay_bar = overlay_bar.child(
            Button::new("Auto-Axis")
                .icon(&icons::SPARKLES)
                .control_size(ControlSize::Small)
                .variant(ButtonVariant::Neutral)
                .on_press(move |s: &mut AppState| s.learn.overlay = suggested)
                .build(k),
        );
    }

    let can_prev = s.learn.pos > 0;
    let can_next = s.learn.pos + 1 < s.learn.queue.len();
    let can_hint = !s.learn.revealed && s.learn.hints_shown < item.hints.len();

    let mut nav_actions = row().gap(8.0).flex_wrap().center_y().child(
        Button::new("Prev")
            .icon(&icons::CHEVRON_LEFT)
            .control_size(ControlSize::Large)
            .disabled(!can_prev)
            .on_press(|s: &mut AppState| s.learn_prev())
            .build(k),
    );

    if !s.learn.revealed {
        nav_actions = nav_actions
            .child(
                Button::new(format!(
                    "Hint (H) [{}/{}]",
                    s.learn.hints_shown,
                    item.hints.len()
                ))
                .icon(&icons::LIGHTBULB)
                .control_size(ControlSize::Large)
                .disabled(!can_hint)
                .on_press(|s: &mut AppState| s.learn_hint())
                .build(k),
            )
            .child(
                Button::new("Reveal (R)")
                    .icon(&icons::EYE)
                    .control_size(ControlSize::Large)
                    .on_press(|s: &mut AppState| s.reveal_learn_solution())
                    .build(k),
            );
    }

    nav_actions = nav_actions.child(
        Button::new("Next")
            .trailing_with(|c| icon(&icons::CHEVRON_RIGHT, 15.0).color(c))
            .variant(ButtonVariant::Contrast)
            .control_size(ControlSize::Large)
            .disabled(!can_next)
            .on_press(|s: &mut AppState| s.learn_next())
            .build(k),
    );

    let left_pane = col()
        .key("learn-left")
        .w(548.0)
        .h_full()
        .min_h(0.0)
        .padding(16.0)
        .gap(10.0)
        .scroll(ScrollSpec::default())
        .child(item_header)
        .child(overlay_bar)
        .child(matrix_view(&s.textures, item, 318.0, s.learn.overlay, k))
        .child(
            text("Choose the missing bottom-right tile (keys 1-8):")
                .font(font_medium(13.0))
                .color(k.c.text_muted),
        )
        .child(choice_grid_view(
            &s.textures,
            item,
            s.learn.selected_choice,
            s.learn.revealed,
            s.learn.revealed,
            92.0,
            AppState::handle_learn_choice,
        ))
        .child(nav_actions)
        .child(
            text("Keys: 1-8 pick  |  H hint  |  R reveal  |  F fullscreen  |  Left/Right navigate")
                .font(font_regular(11.5))
                .color(k.c.text_faint),
        );

    let mut right_inner = col().w_full().gap(10.0);
    if s.learn.revealed {
        let diff_ref = s
            .learn
            .cached_diff
            .as_ref()
            .filter(|(id, _, _)| id == &item.id)
            .map(|(_, _, d)| d);
        right_inner = right_inner.child(explanation_panel_view(
            &s.textures,
            item,
            s.learn.selected_choice,
            s.learn.solved_rt_ms,
            diff_ref,
            k,
        ));
    } else {
        if let Some(wrong_idx) = s.learn.retry_wrong_choice {
            right_inner = right_inner.child(
                col()
                    .w_full()
                    .padding(12.0)
                    .gap(6.0)
                    .radius(10.0)
                    .fill(k.c.warning.bg)
                    .border(1.2, k.c.warning.border)
                    .child(
                        row()
                            .gap(8.0)
                            .center_y()
                            .child(icon(&icons::LIGHTBULB, 16.0).color(k.c.warning.fg))
                            .child(
                                text(format!(
                                    "Choice #{} isn't right — try again with the hint below!",
                                    wrong_idx + 1
                                ))
                                .font(font_semibold(14.0))
                                .color(k.c.warning.fg)
                                .wrap()
                                .shrink(),
                            ),
                    )
                    .child(
                        text("Pick another tile to keep practicing, or press Reveal (R) to inspect the full rule breakdown and side-by-side visual diff.")
                            .font(font_regular(12.5))
                            .color(k.c.text_muted)
                            .wrap(),
                    ),
            );
        }

        let mut hints_card = card_frame(k).w_full().child(
            row()
                .gap(8.0)
                .center_y()
                .child(icon(&icons::LIGHTBULB, 16.0).color(k.c.icon_accent))
                .child(
                    text("Progressive Hints")
                        .font(font_semibold(14.5))
                        .color(k.c.text_base),
                ),
        );

        if s.learn.hints_shown == 0 {
            hints_card = hints_card.child(
                text("Take your time — Learn Mode is untimed. Toggle the Row/Col/Diagonal guide overlays on the left, or press Hint (H) for a progressive clue.")
                    .font(font_regular(13.0))
                    .color(k.c.text_muted)
                    .wrap(),
            );
        } else {
            for (i, h) in item.hints.iter().take(s.learn.hints_shown).enumerate() {
                hints_card = hints_card.child(
                    text(format!("Hint {}: {}", i + 1, h))
                        .font(font_regular(13.0))
                        .color(k.c.text_base)
                        .wrap(),
                );
            }
        }
        right_inner = right_inner.child(hints_card);

        let mut hist_card = card_frame(k).w_full().child(
            row()
                .gap(8.0)
                .center_y()
                .child(icon(&icons::CHART, 15.0).color(k.c.icon_accent))
                .child(
                    text("Item Norm & History")
                        .font(font_semibold(14.0))
                        .color(k.c.text_base),
                ),
        );
        if let Some(&(tot, cor)) = s.item_history.get(&item.id) {
            hist_card = hist_card.child(
                text(format!(
                    "Your past record: {} / {} correct ({:.0}%)",
                    cor,
                    tot,
                    if tot > 0 {
                        cor as f32 / tot as f32 * 100.0
                    } else {
                        0.0
                    }
                ))
                .font(font_regular(13.0))
                .color(k.c.text_base),
            );
        } else {
            hist_card = hist_card.child(
                text("First time seeing this matrix.")
                    .font(font_regular(13.0))
                    .color(k.c.text_muted),
            );
        }
        if let Some(acc) = item.norm_accuracy {
            hist_card = hist_card.child(
                text(format!(
                    "Published human norming accuracy: {:.0}%",
                    acc * 100.0
                ))
                .font(font_regular(13.0))
                .color(k.c.text_muted),
            );
        }
        right_inner = right_inner.child(hist_card);
    }

    let right_pane = col()
        .key("learn-right")
        .grow(1.0)
        .min_w(0.0)
        .h_full()
        .min_h(0.0)
        .padding(16.0)
        .scroll(ScrollSpec::default())
        .border_sides([1.0, 0.0, 0.0, 0.0], k.c.border_base)
        .child(right_inner);

    col()
        .w_full()
        .h_full()
        .min_h(0.0)
        .child(filter_bar)
        .child(
            row()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .child(left_pane)
                .child(right_pane),
        )
}

fn view_test(s: &AppState, k: &Kit) -> El {
    if s.items.is_empty() {
        return col()
            .w_full()
            .h_full()
            .center()
            .gap(12.0)
            .child(
                text("No Question Banks Installed")
                    .font(font_bold(18.0))
                    .color(k.c.text_base),
            )
            .child(
                Button::new("Open Question Banks")
                    .icon(&icons::DATABASE)
                    .variant(ButtonVariant::Contrast)
                    .on_press(|s: &mut AppState| s.tab = ActiveTab::Banks)
                    .build(k),
            );
    }

    match &s.test.phase {
        TestPhase::Setup => view_test_setup(s, k),
        TestPhase::Running(active) => view_test_running(s, active, k),
        TestPhase::Finished(fin) => view_test_finished(s, fin, k),
    }
}

fn view_test_setup(s: &AppState, k: &Kit) -> El {
    let has_sandia = s.items.iter().any(|i| i.bank_id == "sandia");
    let has_mars = s.items.iter().any(|i| i.bank_id == "mars_ib");

    let preset_card = |preset: TestPreset, title: &str, desc: &str, extra: Option<El>| -> El {
        let active = s.test.selected_preset == preset;
        let mut c = col()
            .grow(1.0)
            .min_w(260.0)
            .padding(16.0)
            .gap(8.0)
            .radius(10.0)
            .fill(if active { k.c.layer_02 } else { k.c.layer_01 })
            .border(
                if active { 2.0 } else { 1.0 },
                if active {
                    k.c.border_focus
                } else {
                    k.c.border_base
                },
            )
            .cursor(Cursor::Pointer)
            .on_press(move |s: &mut AppState| s.test.selected_preset = preset)
            .child(
                row()
                    .gap(8.0)
                    .center_y()
                    .child(icon(
                        if active { &icons::CHECK } else { &icons::TIMER },
                        16.0,
                    ).color(if active {
                        k.c.icon_accent
                    } else {
                        k.c.icon_muted
                    }))
                    .child(
                        text(title)
                            .font(font_semibold(15.0))
                            .color(k.c.text_base),
                    ),
            )
            .child(
                text(desc)
                    .font(font_regular(13.0))
                    .color(k.c.text_muted)
                    .wrap(),
            );
        if let Some(ex) = extra {
            c = c.child(ex);
        }
        c
    };

    let mut form_row = row().gap(6.0).center_y().child(
        text("Form:")
            .font(font_medium(12.5))
            .color(k.c.text_muted),
    );
    for f in ["TF1", "TF2", "TF3"] {
        let active = s.test.mars_form == f;
        form_row = form_row.child(
            Button::new(f)
                .icon(&icons::LAYERS)
                .control_size(ControlSize::Small)
                .variant(if active {
                    ButtonVariant::Contrast
                } else {
                    ButtonVariant::Neutral
                })
                .on_press(move |s: &mut AppState| {
                    s.test.selected_preset = TestPreset::MarsSprint;
                    s.test.mars_form = f.into();
                })
                .build(k),
        );
    }

    let custom_controls = col()
        .gap(8.0)
        .child(
            row()
                .gap(8.0)
                .flex_wrap()
                .center_y()
                .child(chip_btn(
                    format!("Bank: {}", s.test.custom_bank),
                    &icons::DATABASE,
                    false,
                    k,
                    |s: &mut AppState| {
                        let ids = s.installed_bank_ids();
                        let cur = ids
                            .iter()
                            .position(|(id, _)| *id == s.test.custom_bank)
                            .unwrap_or(0);
                        s.test.custom_bank = ids[(cur + 1) % ids.len().max(1)].0.clone();
                        s.test.selected_preset = TestPreset::Custom;
                    },
                ))
                .child(chip_btn(
                    format!("Questions: {}", s.test.custom_count),
                    &icons::LAYERS,
                    false,
                    k,
                    |s: &mut AppState| {
                        s.test.custom_count = match s.test.custom_count {
                            10 => 20,
                            20 => 30,
                            30 => 36,
                            36 => 50,
                            _ => 10,
                        };
                        s.test.selected_preset = TestPreset::Custom;
                    },
                ))
                .child(chip_btn(
                    format!("Timer: {} min", s.test.custom_minutes),
                    &icons::TIMER,
                    false,
                    k,
                    |s: &mut AppState| {
                        s.test.custom_minutes = match s.test.custom_minutes {
                            10 => 15,
                            15 => 20,
                            20 => 30,
                            30 => 40,
                            _ => 10,
                        };
                        s.test.selected_preset = TestPreset::Custom;
                    },
                ))
                .child(chip_btn(
                    if s.test.custom_ordered {
                        "Order: Easy to Hard".into()
                    } else {
                        "Order: Shuffled".into()
                    },
                    &icons::SPARKLES,
                    s.test.custom_ordered,
                    k,
                    |s: &mut AppState| {
                        s.test.custom_ordered = !s.test.custom_ordered;
                        s.test.selected_preset = TestPreset::Custom;
                    },
                )),
        );

    let can_start = match s.test.selected_preset {
        TestPreset::ApmStyle => has_sandia,
        TestPreset::MarsSprint => has_mars,
        _ => !s.items.is_empty(),
    };

    col()
        .key("test-setup")
        .w_full()
        .h_full()
        .min_h(0.0)
        .padding(22.0)
        .gap(14.0)
        .scroll(ScrollSpec::default())
        .child(
            text("Exam Simulation — Test Mode")
                .font(font_bold(20.0))
                .color(k.c.text_base),
        )
        .child(
            text("Timed exam conditions with zero hints until submission. Navigate freely, mark items with M, toggle fullscreen with F, and receive a human-normed report afterward.")
                .font(font_regular(13.5))
                .color(k.c.text_muted)
                .wrap(),
        )
        .child(
            row()
                .w_full()
                .gap(12.0)
                .child(preset_card(
                    TestPreset::ApmStyle,
                    "APM-Style Exam (36 items · 40:00)",
                    "Mirrors Raven's APM Set II using 36 8-choice Sandia matrices ordered easy to hard across 1-Relation, 2-Relation, 3-Relation, and Logic (OR/AND/XOR).",
                    None,
                ))
                .child(preset_card(
                    TestPreset::MarsSprint,
                    "MaRs-IB Standard Sprint (80 items · 08:00)",
                    "Follows the published Chierchia et al. (2019) 8-minute MaRs-IB protocol across a parallel 80-item test form.",
                    Some(form_row),
                )),
        )
        .child(
            row()
                .w_full()
                .gap(12.0)
                .child(preset_card(
                    TestPreset::QuickDiag,
                    "Quick Diagnostic (12 items · 15:00)",
                    "Short 12-item progressive test for quick benchmarking across your selected bank.",
                    None,
                ))
                .child(preset_card(
                    TestPreset::Custom,
                    "Custom Exam",
                    "Configure bank, question count, timer duration, and difficulty progression.",
                    Some(custom_controls),
                )),
        )
        .child(
            row().child(
                Button::new("Start Timed Exam")
                    .icon(&icons::PLAY)
                    .variant(ButtonVariant::Contrast)
                    .control_size(ControlSize::ExtraLarge)
                    .disabled(!can_start)
                    .on_press(|s: &mut AppState| s.start_test_preset())
                    .build(k),
            ),
        )
}

fn view_test_running(s: &AppState, active: &ActiveTest, k: &Kit) -> El {
    let elapsed_secs = active.started_at.elapsed().as_secs();
    let remaining_secs = active.time_limit_secs.saturating_sub(elapsed_secs);
    let mins = remaining_secs / 60;
    let secs = remaining_secs % 60;
    let timer_col = if remaining_secs < 60 {
        Color::srgb(0xef4444)
    } else if remaining_secs < 300 {
        Color::srgb(0xf59e0b)
    } else {
        k.c.text_base
    };

    let answered = active.answers.iter().filter(|a| a.is_some()).count();
    let total = active.item_indices.len();
    let cur = active.current_idx;
    let item = &s.items[active.item_indices[cur]];
    let item_rt_secs = (active.item_elapsed_ms[cur]
        + active.item_entered_at.elapsed().as_millis() as u64)
        / 1000;

    let mut submit_controls = row().gap(8.0).center_y();
    if active.confirm_submit {
        submit_controls = submit_controls
            .child(
                text(format!("{} unanswered!", total - answered))
                    .font(font_semibold(12.5))
                    .color(Color::srgb(0xf59e0b)),
            )
            .child(
                Button::new("Cancel")
                    .icon(&icons::X_MARK)
                    .control_size(ControlSize::Regular)
                    .on_press(|s: &mut AppState| {
                        if let TestPhase::Running(a) = &mut s.test.phase {
                            a.confirm_submit = false;
                        }
                    })
                    .build(k),
            )
            .child(
                Button::new("Confirm Submit")
                    .icon(&icons::CHECK)
                    .variant(ButtonVariant::Contrast)
                    .control_size(ControlSize::Regular)
                    .on_press(|s: &mut AppState| s.finish_active_test())
                    .build(k),
            );
    } else {
        submit_controls = submit_controls.child(
            Button::new("Submit Exam")
                .icon(&icons::CHECK)
                .variant(ButtonVariant::Contrast)
                .control_size(ControlSize::Regular)
                .on_press(|s: &mut AppState| {
                    let unanswered = if let TestPhase::Running(a) = &s.test.phase {
                        a.answers.iter().any(|x| x.is_none())
                    } else {
                        false
                    };
                    if unanswered {
                        if let TestPhase::Running(a) = &mut s.test.phase {
                            a.confirm_submit = true;
                        }
                    } else {
                        s.finish_active_test();
                    }
                })
                .build(k),
        );
    }

    let status_bar = row()
        .w_full()
        .px(16.0)
        .py(10.0)
        .justify_between()
        .center_y()
        .fill(k.c.layer_01)
        .border_sides([0.0, 0.0, 1.0, 0.0], k.c.border_base)
        .child(
            row()
                .gap(14.0)
                .center_y()
                .child(
                    text(active.preset_name.clone())
                        .font(font_semibold(14.5))
                        .color(k.c.text_base),
                )
                .child(
                    text(format!("Question {} / {}", cur + 1, total))
                        .font(font_medium(13.0))
                        .color(k.c.text_muted),
                )
                .child(
                    text(format!("Answered: {} / {}", answered, total))
                        .font(font_medium(13.0))
                        .color(k.c.text_muted),
                ),
        )
        .child(
            row()
                .gap(12.0)
                .center_y()
                .child(
                    el().px(9.0)
                        .py(4.0)
                        .radius(6.0)
                        .fill(k.c.layer_02)
                        .border(1.0, k.c.border_muted)
                        .child(
                            text(format!(
                                "Item RT: {:02}:{:02}",
                                item_rt_secs / 60,
                                item_rt_secs % 60
                            ))
                            .font(font_medium(12.5))
                            .color(k.c.text_muted),
                        ),
                )
                .child(
                    row()
                        .gap(6.0)
                        .center_y()
                        .child(icon(&icons::TIMER, 16.0).color(timer_col))
                        .child(
                            text(format!("{:02}:{:02}", mins, secs))
                                .font(font_bold(16.0))
                                .color(timer_col),
                        ),
                )
                .child(submit_controls),
        );

    let main_col = col()
        .key("test-running-main")
        .grow(1.0)
        .min_w(0.0)
        .h_full()
        .min_h(0.0)
        .padding(18.0)
        .gap(12.0)
        .center_y()
        .scroll(ScrollSpec::default())
        .child(matrix_view(
            &s.textures,
            item,
            340.0,
            OverlayMode::None,
            k,
        ))
        .child(choice_grid_view(
            &s.textures,
            item,
            active.answers[cur],
            false,
            false,
            96.0,
            AppState::test_pick,
        ))
        .child(
            row()
                .gap(10.0)
                .center_y()
                .child(
                    Button::new("Previous")
                        .icon(&icons::CHEVRON_LEFT)
                        .control_size(ControlSize::Large)
                        .disabled(cur == 0)
                        .on_press(move |s: &mut AppState| {
                            if cur > 0 {
                                s.test_jump(cur - 1);
                            }
                        })
                        .build(k),
                )
                .child(
                    Button::new(if active.flagged[cur] {
                        "Unflag (M)"
                    } else {
                        "Flag (M)"
                    })
                    .icon(&icons::FLAG)
                    .control_size(ControlSize::Large)
                    .variant(if active.flagged[cur] {
                        ButtonVariant::Contrast
                    } else {
                        ButtonVariant::Neutral
                    })
                    .on_press(move |s: &mut AppState| {
                        if let TestPhase::Running(a) = &mut s.test.phase {
                            a.flagged[cur] = !a.flagged[cur];
                        }
                    })
                    .build(k),
                )
                .child(
                    Button::new("Next")
                        .trailing_with(|c| icon(&icons::CHEVRON_RIGHT, 15.0).color(c))
                        .variant(ButtonVariant::Contrast)
                        .control_size(ControlSize::Large)
                        .disabled(cur + 1 >= total)
                        .on_press(move |s: &mut AppState| {
                            s.test_jump(cur + 1);
                        })
                        .build(k),
                ),
        );

    let mut nav_grid = col().gap(6.0);
    let cols = 5usize;
    let rows_needed = total.div_ceil(cols);
    for r in 0..rows_needed {
        let mut r_el = row().gap(6.0);
        for c in 0..cols {
            let idx = r * cols + c;
            if idx >= total {
                break;
            }
            let is_cur = idx == cur;
            let is_ans = active.answers[idx].is_some();
            let is_flg = active.flagged[idx];
            let bg = if is_cur {
                Color::srgb(0x3b82f6)
            } else if is_flg {
                Color::srgb(0xd97706)
            } else if is_ans {
                Color::srgb(0x16a34a)
            } else {
                k.c.layer_02
            };
            let fg = if is_cur || is_flg || is_ans {
                Color::WHITE
            } else {
                k.c.text_base
            };
            let label = if is_flg {
                format!("{}*", idx + 1)
            } else {
                format!("{}", idx + 1)
            };
            r_el = r_el.child(
                el().key(format!("tnav-{}", idx))
                    .size(40.0, 30.0)
                    .radius(6.0)
                    .fill(bg)
                    .center()
                    .cursor(Cursor::Pointer)
                    .on_press(move |s: &mut AppState| s.test_jump(idx))
                    .child(text(label).font(font_semibold(12.0)).color(fg)),
            );
        }
        nav_grid = nav_grid.child(r_el);
    }

    let sidebar = col()
        .key("test-nav-sidebar")
        .w(260.0)
        .h_full()
        .min_h(0.0)
        .padding(14.0)
        .gap(8.0)
        .scroll(ScrollSpec::default())
        .border_sides([1.0, 0.0, 0.0, 0.0], k.c.border_base)
        .child(
            text("Question Navigator")
                .font(font_semibold(14.0))
                .color(k.c.text_base),
        )
        .child(
            text("Blue = Current | Green = Answered | Orange = Flagged")
                .font(font_regular(11.0))
                .color(k.c.text_faint)
                .wrap(),
        )
        .child(nav_grid);

    col()
        .w_full()
        .h_full()
        .min_h(0.0)
        .child(status_bar)
        .child(
            row()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .child(main_col)
                .child(sidebar),
        )
}

fn view_test_finished(s: &AppState, fin: &FinishedTest, k: &Kit) -> El {
    let total = fin.item_indices.len().max(1);
    let pct = fin.correct_count as f32 / total as f32 * 100.0;
    let elapsed_s = fin.total_elapsed_ms as f64 / 1000.0;
    let avg_s = elapsed_s / total as f64;
    let mut solved_rts: Vec<u64> = fin
        .item_elapsed_ms
        .iter()
        .enumerate()
        .filter(|(i, _)| fin.answers[*i].is_some())
        .map(|(_, &ms)| ms)
        .collect();
    if solved_rts.is_empty() {
        solved_rts = fin.item_elapsed_ms.clone();
    }
    solved_rts.sort_unstable();
    let median_s = if solved_rts.is_empty() {
        0.0
    } else {
        let mid = solved_rts.len() / 2;
        if solved_rts.len() % 2 == 1 {
            solved_rts[mid] as f64 / 1000.0
        } else {
            (solved_rts[mid - 1] + solved_rts[mid]) as f64 / 2000.0
        }
    };

    let mut by_rule: HashMap<String, (usize, usize, u64)> = HashMap::new();
    for (i, &item_idx) in fin.item_indices.iter().enumerate() {
        let it = &s.items[item_idx];
        let entry = by_rule.entry(it.rule_category.clone()).or_insert((0, 0, 0));
        entry.0 += 1;
        if fin.answers[i] == Some(it.correct_index) {
            entry.1 += 1;
        }
        entry.2 += fin.item_elapsed_ms[i];
    }
    let mut rule_rows: Vec<(String, usize, usize, u64)> = by_rule
        .into_iter()
        .map(|(cat, (tot, cor, ms))| (cat, tot, cor, ms))
        .collect();
    rule_rows.sort_by(|a, b| {
        let pa = a.2 as f32 / a.1.max(1) as f32;
        let pb = b.2 as f32 / b.1.max(1) as f32;
        pa.partial_cmp(&pb).unwrap_or(std::cmp::Ordering::Equal)
    });

    let norm_card = {
        let mut c = card_frame(k).grow(1.0).child(
            text("HUMAN NORM BENCHMARK")
                .font(font_semibold(11.0))
                .color(k.c.text_faint),
        );
        if let Some(exp) = fin.norm_expected_correct {
            let exp_pct = exp / total as f32 * 100.0;
            let delta = fin.correct_count as f32 - exp;
            let d_col = if delta >= 0.0 {
                Color::srgb(0x22c55e)
            } else {
                Color::srgb(0xef4444)
            };
            c = c
                .child(
                    text(format!("{:+.1} vs. Norm", delta))
                        .font(font_bold(22.0))
                        .color(d_col),
                )
                .child(
                    text(format!("Expected: {:.1}/{} ({:.0}%)", exp, total, exp_pct))
                        .font(font_regular(12.0))
                        .color(k.c.text_muted),
                );
        } else {
            c = c.child(
                text("No norm data")
                    .font(font_medium(14.0))
                    .color(k.c.text_muted),
            );
        }
        c
    };

    let mut rule_card = card_frame(k).w_full();
    let mut r_hdr = row().w_full().justify_between().center_y().child(
        text("Rule-Type Breakdown")
            .font(font_semibold(14.5))
            .color(k.c.text_base),
    );
    if let Some((weak_rule, tot, cor, _)) = rule_rows.first() {
        if *cor < *tot {
            let wr = weak_rule.clone();
            r_hdr = r_hdr.child(
                Button::new(format!("Drill Weakest: {}", wr))
                    .icon(&icons::TARGET)
                    .variant(ButtonVariant::Contrast)
                    .control_size(ControlSize::Regular)
                    .on_press(move |s: &mut AppState| s.jump_to_drill_rule(wr.clone()))
                    .build(k),
            );
        }
    }
    rule_card = rule_card.child(r_hdr);

    for (cat, tot, cor, ms) in &rule_rows {
        let acc = *cor as f32 / (*tot).max(1) as f32 * 100.0;
        let avg = (*ms as f64 / (*tot).max(1) as f64) / 1000.0;
        rule_card = rule_card.child(
            row()
                .w_full()
                .justify_between()
                .py(4.0)
                .border_sides([0.0, 0.0, 1.0, 0.0], k.c.border_muted)
                .child(
                    text(cat.clone())
                        .font(font_medium(13.0))
                        .color(k.c.text_base),
                )
                .child(
                    text(format!("{} / {}  ({:.0}%)  |  {:.1}s avg", cor, tot, acc, avg))
                        .font(font_regular(12.5))
                        .color(k.c.text_muted),
                ),
        );
    }

    let mut strip = row().gap(6.0).flex_wrap();
    for i in 0..fin.item_indices.len() {
        let it = &s.items[fin.item_indices[i]];
        let ans = fin.answers[i];
        let is_cur = i == fin.review_idx;
        let bg = if is_cur {
            Color::srgb(0x3b82f6)
        } else if ans == Some(it.correct_index) {
            Color::srgb(0x16a34a)
        } else if ans.is_some() {
            Color::srgb(0xdc2626)
        } else {
            Color::srgb(0x64748b)
        };
        strip = strip.child(
            el().key(format!("rev-{}", i))
                .size(34.0, 28.0)
                .radius(6.0)
                .fill(bg)
                .center()
                .cursor(Cursor::Pointer)
                .on_press(move |s: &mut AppState| s.set_review_index(i))
                .child(
                    text(format!("{}", i + 1))
                        .font(font_semibold(12.0))
                        .color(Color::WHITE),
                ),
        );
    }

    let mut root = col()
        .key("test-finished")
        .w_full()
        .h_full()
        .min_h(0.0)
        .padding(18.0)
        .gap(12.0)
        .scroll(ScrollSpec::default())
        .child(
            row()
                .w_full()
                .justify_between()
                .center_y()
                .child(
                    text(format!("Exam Report — {}", fin.preset_name))
                        .font(font_bold(19.0))
                        .color(k.c.text_base),
                )
                .child(
                    Button::new("Start Another Exam")
                        .icon(&icons::ROTATE_CCW)
                        .variant(ButtonVariant::Contrast)
                        .control_size(ControlSize::Large)
                        .on_press(|s: &mut AppState| s.test.phase = TestPhase::Setup)
                        .build(k),
                ),
        )
        .child(
            row()
                .w_full()
                .gap(12.0)
                .child(
                    card_frame(k)
                        .grow(1.0)
                        .child(
                            text("RAW SCORE")
                                .font(font_semibold(11.0))
                                .color(k.c.text_faint),
                        )
                        .child(
                            text(format!("{} / {} ({:.1}%)", fin.correct_count, total, pct))
                                .font(font_bold(22.0))
                                .color(k.c.text_base),
                        ),
                )
                .child(norm_card)
                .child(
                    card_frame(k)
                        .grow(1.0)
                        .child(
                            text("PACING & RT")
                                .font(font_semibold(11.0))
                                .color(k.c.text_faint),
                        )
                        .child(
                            text(format!(
                                "{:02}:{:02} / {:02}:00",
                                (elapsed_s as u64) / 60,
                                (elapsed_s as u64) % 60,
                                fin.time_limit_secs / 60
                            ))
                            .font(font_bold(20.0))
                            .color(k.c.text_base),
                        )
                        .child(
                            text(format!("Avg RT: {:.1}s  |  Median RT: {:.1}s", avg_s, median_s))
                                .font(font_regular(12.0))
                                .color(k.c.text_muted),
                        ),
                ),
        )
        .child(rule_card)
        .child(
            text("Item-by-Item Review")
                .font(font_semibold(15.0))
                .color(k.c.text_base),
        )
        .child(strip);

    if let Some(&item_idx) = fin.item_indices.get(fin.review_idx) {
        let item = &s.items[item_idx];
        let sel = fin.answers[fin.review_idx];
        let mut ov_bar = row().gap(6.0).flex_wrap().center_y();
        for &ov in OverlayMode::all() {
            ov_bar = ov_bar.child(
                Button::new(ov.label())
                    .icon(ov.icon())
                    .control_size(ControlSize::Small)
                    .variant(if fin.review_overlay == ov {
                        ButtonVariant::Contrast
                    } else {
                        ButtonVariant::Ghost
                    })
                    .on_press(move |s: &mut AppState| {
                        if let TestPhase::Finished(f) = &mut s.test.phase {
                            f.review_overlay = ov;
                        }
                    })
                    .build(k),
            );
        }
        let suggested = OverlayMode::suggested_for(item);
        ov_bar = ov_bar.child(
            Button::new("Auto-Axis")
                .icon(&icons::SPARKLES)
                .control_size(ControlSize::Small)
                .on_press(move |s: &mut AppState| {
                    if let TestPhase::Finished(f) = &mut s.test.phase {
                        f.review_overlay = suggested;
                    }
                })
                .build(k),
        );

        let diff_ref = fin
            .cached_diff
            .as_ref()
            .filter(|(id, _, _)| id == &item.id)
            .map(|(_, _, d)| d);

        let review_split = row()
            .w_full()
            .gap(16.0)
            .child(
                col()
                    .w(470.0)
                    .gap(10.0)
                    .child(
                        text(format!(
                            "Q{} · {} · Your RT: {:.1}s",
                            fin.review_idx + 1,
                            item.display_code,
                            fin.item_elapsed_ms[fin.review_idx] as f64 / 1000.0
                        ))
                        .font(font_semibold(14.0))
                        .color(k.c.text_base),
                    )
                    .child(ov_bar)
                    .child(matrix_view(&s.textures, item, 300.0, fin.review_overlay, k))
                    .child(choice_grid_view::<AppState>(
                        &s.textures,
                        item,
                        sel,
                        true,
                        true,
                        84.0,
                        |_, _| {},
                    )),
            )
            .child(
                col()
                    .grow(1.0)
                    .min_w(0.0)
                    .child(explanation_panel_view(
                        &s.textures,
                        item,
                        sel,
                        Some(fin.item_elapsed_ms[fin.review_idx]),
                        diff_ref,
                        k,
                    )),
            );
        root = root.child(review_split);
    }

    root
}

fn view_analytics(s: &AppState, k: &Kit) -> El {
    let sum = &s.overall_summary;
    let acc_pct = if sum.total_attempts > 0 {
        sum.total_correct as f32 / sum.total_attempts as f32 * 100.0
    } else {
        0.0
    };

    let mut header_actions = row().gap(8.0).center_y();
    if !s.missed_ids.is_empty() {
        header_actions = header_actions.child(
            Button::new(format!("Practice Missed ({})", s.missed_ids.len()))
                .icon(&icons::ROTATE_CCW)
                .control_size(ControlSize::Regular)
                .on_press(|s: &mut AppState| s.jump_to_missed_queue())
                .build(k),
        );
    }
    if let Some(weak) = s.rule_stats.first() {
        let cat = weak.rule_category.clone();
        header_actions = header_actions.child(
            Button::new(format!(
                "Drill Weakest: {} ({:.0}%)",
                weak.rule_category,
                weak.accuracy() * 100.0
            ))
            .icon(&icons::TARGET)
            .variant(ButtonVariant::Contrast)
            .control_size(ControlSize::Regular)
            .on_press(move |s: &mut AppState| s.jump_to_drill_rule(cat.clone()))
            .build(k),
        );
    }

    let kpi_card = |label: &str, val: String, sub: String| -> El {
        card_frame(k)
            .grow(1.0)
            .child(text(label).font(font_semibold(11.0)).color(k.c.text_faint))
            .child(text(val).font(font_bold(22.0)).color(k.c.text_base))
            .child(text(sub).font(font_regular(12.0)).color(k.c.text_muted))
    };

    let mut rule_bars = card_frame(k).w_full().child(
        row()
            .gap(8.0)
            .center_y()
            .child(icon(&icons::CHART, 16.0).color(k.c.icon_accent))
            .child(
                text("Accuracy & Speed by Rule Category (Weakest First)")
                    .font(font_semibold(14.5))
                    .color(k.c.text_base),
            ),
    );

    if s.rule_stats.is_empty() {
        rule_bars = rule_bars.child(
            text("Complete items in Learn or Test Mode to populate per-rule mastery analytics.")
                .font(font_regular(13.0))
                .color(k.c.text_muted),
        );
    } else {
        for rs in &s.rule_stats {
            let pct = (rs.accuracy() * 100.0).clamp(0.0, 100.0);
            let bar_col = if pct < 50.0 {
                Color::srgb(0xef4444)
            } else if pct < 75.0 {
                Color::srgb(0xf59e0b)
            } else {
                Color::srgb(0x22c55e)
            };
            let cat = rs.rule_category.clone();
            let bar_w = (pct * 2.4).max(4.0);
            rule_bars = rule_bars.child(
                row()
                    .w_full()
                    .justify_between()
                    .center_y()
                    .py(4.0)
                    .gap(12.0)
                    .child(
                        text(rs.rule_category.clone())
                            .font(font_medium(13.0))
                            .color(k.c.text_base)
                            .w(210.0),
                    )
                    .child(
                        el().w(240.0)
                            .h(12.0)
                            .radius(6.0)
                            .fill(k.c.layer_02)
                            .child(el().w(bar_w).h(12.0).radius(6.0).fill(bar_col)),
                    )
                    .child(
                        text(format!(
                            "{:.0}% ({}/{})  |  {:.1}s",
                            pct,
                            rs.correct,
                            rs.attempts,
                            rs.avg_ms / 1000.0
                        ))
                        .font(font_regular(12.5))
                        .color(k.c.text_muted)
                        .grow(1.0),
                    )
                    .child(
                        Button::new("Drill")
                            .icon(&icons::TARGET)
                            .control_size(ControlSize::Small)
                            .on_press(move |s: &mut AppState| s.jump_to_drill_rule(cat.clone()))
                            .build(k),
                    ),
            );
        }
    }

    let mut sessions_card = card_frame(k).w_full().child(
        row()
            .gap(8.0)
            .center_y()
            .child(icon(&icons::TIMER, 16.0).color(k.c.icon_accent))
            .child(
                text("Test Mode History vs. Human Norm Baseline")
                    .font(font_semibold(14.5))
                    .color(k.c.text_base),
            ),
    );

    if s.test_sessions.is_empty() {
        sessions_card = sessions_card.child(
            text("No completed exams yet. Take a timed test in Test Mode to track your trend.")
                .font(font_regular(13.0))
                .color(k.c.text_muted),
        );
    } else {
        for ts in s.test_sessions.iter().rev().take(15) {
            let date_short = ts.created_at.get(..16).unwrap_or(&ts.created_at);
            let pct = ts.correct_items as f32 / ts.total_items.max(1) as f32 * 100.0;
            let norm_str = ts
                .norm_expected_correct
                .map(|e| format!("Norm {:.0}%", e / ts.total_items.max(1) as f32 * 100.0))
                .unwrap_or_else(|| "Norm --".into());
            let secs = ts.elapsed_ms / 1000;
            sessions_card = sessions_card.child(
                row()
                    .w_full()
                    .justify_between()
                    .center_y()
                    .py(5.0)
                    .border_sides([0.0, 0.0, 1.0, 0.0], k.c.border_muted)
                    .child(
                        text(format!("{}  |  {}", date_short, ts.preset_name))
                            .font(font_medium(13.0))
                            .color(k.c.text_base),
                    )
                    .child(
                        text(format!(
                            "{}/{} ({:.1}%)  |  {}  |  {:02}:{:02}",
                            ts.correct_items,
                            ts.total_items,
                            pct,
                            norm_str,
                            secs / 60,
                            secs % 60
                        ))
                        .font(font_regular(12.5))
                        .color(k.c.text_muted),
                    ),
            );
        }
    }

    col()
        .key("analytics-view")
        .w_full()
        .h_full()
        .min_h(0.0)
        .padding(18.0)
        .gap(14.0)
        .scroll(ScrollSpec::default())
        .child(
            row()
                .w_full()
                .justify_between()
                .center_y()
                .child(
                    text("Progress & Rule Mastery Analytics")
                        .font(font_bold(20.0))
                        .color(k.c.text_base),
                )
                .child(header_actions),
        )
        .child(
            row()
                .w_full()
                .gap(12.0)
                .child(kpi_card(
                    "TOTAL ATTEMPTS",
                    format!("{}", sum.total_attempts),
                    format!("{} unique items", sum.unique_items_attempted),
                ))
                .child(kpi_card(
                    "OVERALL ACCURACY",
                    format!("{:.1}%", acc_pct),
                    format!("{} correct", sum.total_correct),
                ))
                .child(kpi_card(
                    "AVG RESPONSE TIME",
                    format!("{:.1}s", sum.avg_ms / 1000.0),
                    "Learn & Test combined".into(),
                ))
                .child(kpi_card(
                    "ITEMS MASTERED",
                    format!("{}", sum.unique_items_mastered),
                    format!("{} in missed queue", s.missed_ids.len()),
                )),
        )
        .child(rule_bars)
        .child(sessions_card)
}

fn view_banks(s: &AppState, k: &Kit) -> El {
    let downloading = s.download_rx.is_some();

    let mut root = col()
        .key("banks-view")
        .w_full()
        .h_full()
        .min_h(0.0)
        .padding(18.0)
        .gap(12.0)
        .scroll(ScrollSpec::default())
        .child(
            row()
                .w_full()
                .justify_between()
                .center_y()
                .child(
                    text("Open-Science Question Banks & Appearance")
                        .font(font_bold(20.0))
                        .color(k.c.text_base),
                )
                .child(
                    Button::new("Reload From Disk")
                        .icon(&icons::REFRESH)
                        .control_size(ControlSize::Regular)
                        .on_press(|s: &mut AppState| s.reload_banks())
                        .build(k),
                ),
        )
        .child(
            text(format!("Local data directory: {}", banks::banks_dir().display()))
                .font(font_regular(12.0))
                .color(k.c.text_muted),
        );

    if let Some((is_err, msg)) = &s.bank_status_msg {
        let st = if *is_err { k.c.danger } else { k.c.success };
        root = root.child(
            row()
                .w_full()
                .padding(10.0)
                .gap(8.0)
                .center_y()
                .radius(8.0)
                .fill(st.bg)
                .border(1.2, st.border)
                .child(icon(if *is_err { &icons::X_MARK } else { &icons::CHECK }, 15.0).color(st.fg))
                .child(text(msg.clone()).font(font_medium(13.0)).color(st.fg).wrap()),
        );
    }

    let mut icon_picker = row().gap(10.0).flex_wrap();
    for &(id, label, png_bytes) in APP_ICON_CHOICES {
        let selected = s.app_icon_id == id;
        let mut tile = col()
            .key(format!("appicon-{}", id))
            .w(118.0)
            .padding(10.0)
            .gap(6.0)
            .center_y()
            .radius(10.0)
            .fill(if selected { k.c.layer_02 } else { k.c.bg_base })
            .border(
                if selected { 2.0 } else { 1.0 },
                if selected {
                    k.c.border_focus
                } else {
                    k.c.border_muted
                },
            )
            .cursor(Cursor::Pointer)
            .on_press(move |s: &mut AppState| s.select_app_icon(id));
        if let Some(px) = s.textures.get_icon_preview_pixels(id, png_bytes) {
            tile = tile.child(el().size(54.0, 54.0).pixels_fit(&px, SurfaceFit::Fit));
        }
        tile = tile.child(
            text(label)
                .font(font_medium(11.5))
                .color(if selected {
                    k.c.text_base
                } else {
                    k.c.text_muted
                }),
        );
        icon_picker = icon_picker.child(tile);
    }

    root = root.child(
        card_frame(k)
            .w_full()
            .child(
                row()
                    .gap(8.0)
                    .center_y()
                    .child(icon(&icons::BRAIN, 16.0).color(k.c.icon_accent))
                    .child(
                        text("App Icon (Simple Brain)")
                            .font(font_semibold(14.5))
                            .color(k.c.text_base),
                    ),
            )
            .child(icon_picker),
    );

    for bank in &s.banks {
        let mut header = row()
            .w_full()
            .justify_between()
            .center_y()
            .gap(10.0)
            .child(
                text(bank.name.clone())
                    .font(font_semibold(15.0))
                    .color(k.c.text_base),
            );

        let mut right = row().gap(8.0).center_y().child(
            el().px(8.0)
                .py(3.0)
                .radius(6.0)
                .fill(if bank.installed {
                    k.c.success.bg
                } else {
                    k.c.warning.bg
                })
                .child(
                    text(if bank.installed {
                        format!("Installed · {} items", bank.item_count)
                    } else {
                        "Not Installed".into()
                    })
                    .font(font_semibold(12.0))
                    .color(if bank.installed {
                        k.c.success.fg
                    } else {
                        k.c.warning.fg
                    }),
                ),
        );

        if bank.id == "sandia" {
            let lbl = if bank.installed {
                "Re-download Sandia"
            } else {
                "Download Sandia (11.5 MB)"
            };
            right = right.child(
                Button::new(lbl)
                    .icon(&icons::DOWNLOAD)
                    .disabled(downloading)
                    .on_press(|s: &mut AppState| {
                        let (tx, rx) = mpsc::channel();
                        s.download_rx = Some(rx);
                        s.bank_status_msg =
                            Some((false, "Starting Sandia Matrices download...".into()));
                        std::thread::spawn(move || banks::download_sandia_bank(tx));
                    })
                    .build(k),
            );
        } else if bank.id == "mars_ib" {
            let lbl = if bank.installed {
                "Re-download MaRs-IB"
            } else {
                "Download MaRs-IB (3 Forms)"
            };
            right = right.child(
                Button::new(lbl)
                    .icon(&icons::DOWNLOAD)
                    .disabled(downloading)
                    .on_press(|s: &mut AppState| {
                        let (tx, rx) = mpsc::channel();
                        s.download_rx = Some(rx);
                        s.bank_status_msg = Some((false, "Starting MaRs-IB download...".into()));
                        std::thread::spawn(move || banks::download_mars_ib_bank(tx));
                    })
                    .build(k),
            );
        }

        header = header.child(right);
        let mut card = card_frame(k)
            .w_full()
            .child(header)
            .child(
                text(bank.description.clone())
                    .font(font_regular(13.0))
                    .color(k.c.text_base)
                    .wrap(),
            )
            .child(
                text(format!("License: {}", bank.license))
                    .font(font_regular(12.0))
                    .color(k.c.text_muted),
            );
        if !bank.source_url.is_empty() {
            card = card.child(
                text(format!("Source: {}", bank.source_url))
                    .font(font_regular(12.0))
                    .color(k.c.text_muted),
            );
        }
        if !bank.citation.is_empty() {
            card = card.child(
                text(format!("Citation: {}", bank.citation))
                    .font(font_regular(11.5))
                    .color(k.c.text_faint)
                    .wrap(),
            );
        }
        root = root.child(card);
    }

    let mut import_card = card_frame(k)
        .w_full()
        .child(
            row()
                .gap(8.0)
                .center_y()
                .child(icon(&icons::UPLOAD, 16.0).color(k.c.icon_accent))
                .child(
                    text("Import Local Pack — ICAR (Academic Access) / Custom / Offline Archives")
                        .font(font_semibold(14.5))
                        .color(k.c.text_base),
                ),
        )
        .child(
            text("ICAR Matrix Reasoning (PsychArchives) requires academic affiliation under a Scientific Use License. If you hold local ICAR files or a custom JSON+image pack, import it below:")
                .font(font_regular(12.5))
                .color(k.c.text_muted)
                .wrap(),
        )
        .child(
            row()
                .gap(8.0)
                .flex_wrap()
                .child(
                    Button::new("Pick .zip Archive")
                        .icon(&icons::ARCHIVE)
                        .on_press(|s: &mut AppState| {
                            if let Some(p) = rfd::FileDialog::new()
                                .add_filter("ZIP archive", &["zip"])
                                .pick_file()
                            {
                                s.import_path(p);
                            }
                        })
                        .build(k),
                )
                .child(
                    Button::new("Pick Folder")
                        .icon(&icons::FOLDER)
                        .on_press(|s: &mut AppState| {
                            if let Some(p) = rfd::FileDialog::new().pick_folder() {
                                s.import_path(p);
                            }
                        })
                        .build(k),
                )
                .child(
                    Button::new("Write Sample manifest.json")
                        .icon(&icons::FILE_CODE)
                        .on_press(|s: &mut AppState| {
                            let dest = banks::app_data_dir().join("manifest_template.json");
                            let _ = std::fs::create_dir_all(banks::app_data_dir());
                            match std::fs::write(&dest, CUSTOM_MANIFEST_EXAMPLE) {
                                Ok(_) => {
                                    s.bank_status_msg = Some((
                                        false,
                                        format!("Wrote sample manifest template to {}", dest.display()),
                                    ));
                                }
                                Err(e) => {
                                    s.bank_status_msg =
                                        Some((true, format!("Failed to write template: {}", e)));
                                }
                            }
                        })
                        .build(k),
                )
                .child(
                    Button::new(if s.show_manifest_schema {
                        "Hide Schema"
                    } else {
                        "Show Schema"
                    })
                    .icon(&icons::EYE)
                    .on_press(|s: &mut AppState| s.show_manifest_schema = !s.show_manifest_schema)
                    .build(k),
                ),
        )
        .child(
            row()
                .w_full()
                .gap(8.0)
                .center_y()
                .child(
                    TextInput::new(&s.import_path_edit)
                        .placeholder("/path/to/pack.zip or /path/to/pack_folder")
                        .on_edit(|s: &mut AppState| &mut s.import_path_edit)
                        .build(k)
                        .grow(1.0),
                )
                .child(
                    Button::new("Import Path")
                        .icon(&icons::UPLOAD)
                        .variant(ButtonVariant::Contrast)
                        .on_press(|s: &mut AppState| {
                            let raw = s.import_path_edit.text.trim().to_string();
                            if !raw.is_empty() {
                                s.import_path(PathBuf::from(raw));
                            }
                        })
                        .build(k),
                ),
        );

    if s.show_manifest_schema {
        import_card = import_card.child(
            el().w_full()
                .padding(10.0)
                .radius(8.0)
                .fill(k.c.bg_deep)
                .border(1.0, k.c.border_muted)
                .child(
                    text(CUSTOM_MANIFEST_EXAMPLE)
                        .font(font_regular(11.5))
                        .color(k.c.text_muted)
                        .wrap(),
                ),
        );
    }

    root = root.child(import_card);
    root
}
