use crate::banks::{self, DownloadProgress, CUSTOM_MANIFEST_EXAMPLE};
use crate::domain_widgets::{
    arc_painter_view, mental_rotation_view, text_choice_view, tol_view, wason_lab_view,
    word_insight_view,
};
use crate::icons::{self, APP_ICON_CHOICES};
use crate::model::{
    BankInfo, CognitiveDomain, DifficultyTier, DomainStats, QuestionItem, QuestionPayload,
    RuleStats, TestSessionRecord,
};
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
    FlowZone,
    DailyMix,
    Smart,
    EasyToHard,
    MissedOnly,
    Shuffled,
}

impl LearnQueueMode {
    fn label(self) -> &'static str {
        match self {
            LearnQueueMode::FlowZone => "Flow Zone",
            LearnQueueMode::DailyMix => "Daily Mix",
            LearnQueueMode::Smart => "Smart Queue",
            LearnQueueMode::EasyToHard => "Easy to Hard",
            LearnQueueMode::MissedOnly => "Missed Only",
            LearnQueueMode::Shuffled => "Shuffled",
        }
    }

    fn next(self) -> Self {
        match self {
            LearnQueueMode::FlowZone => LearnQueueMode::DailyMix,
            LearnQueueMode::DailyMix => LearnQueueMode::Smart,
            LearnQueueMode::Smart => LearnQueueMode::EasyToHard,
            LearnQueueMode::EasyToHard => LearnQueueMode::MissedOnly,
            LearnQueueMode::MissedOnly => LearnQueueMode::Shuffled,
            LearnQueueMode::Shuffled => LearnQueueMode::FlowZone,
        }
    }
}

pub struct LearnState {
    domain_filter: Option<CognitiveDomain>,
    bank_filter: String,
    rule_filter: String,
    diff_filter: Option<DifficultyTier>,
    queue_mode: LearnQueueMode,
    instant_reveal_on_wrong: bool,
    queue: Vec<usize>,
    pos: usize,
    selected_choice: Option<usize>,
    solved_correct: Option<bool>,
    revealed: bool,
    retry_wrong_msg: Option<String>,
    hints_shown: usize,
    overlay: OverlayMode,
    item_started_at: Instant,
    solved_rt_ms: Option<u64>,
    cached_diff: Option<(String, usize, VisualComparison)>,
    recorded_for_current: bool,
    word_edit: TextEdit,
    arc_grid: Vec<Vec<u8>>,
    arc_undo: Vec<Vec<Vec<u8>>>,
    arc_color: u8,
    wason_a: TextEdit,
    wason_b: TextEdit,
    wason_c: TextEdit,
    wason_tested: Vec<([i32; 3], bool)>,
    wason_err: Option<String>,
    wason_commit_mode: bool,
    wason_diag_preds: Vec<Option<bool>>,
    wason_selected_rule: Option<usize>,
    tol_pegs: [Vec<u8>; 3],
    tol_undo: Vec<[Vec<u8>; 3]>,
    tol_selected_peg: Option<usize>,
    tol_moves: usize,
}

impl Default for LearnState {
    fn default() -> Self {
        Self {
            domain_filter: None,
            bank_filter: "all".into(),
            rule_filter: "all".into(),
            diff_filter: None,
            queue_mode: LearnQueueMode::FlowZone,
            instant_reveal_on_wrong: false,
            queue: Vec::new(),
            pos: 0,
            selected_choice: None,
            solved_correct: None,
            revealed: false,
            retry_wrong_msg: None,
            hints_shown: 0,
            overlay: OverlayMode::None,
            item_started_at: Instant::now(),
            solved_rt_ms: None,
            cached_diff: None,
            recorded_for_current: false,
            word_edit: TextEdit::new(""),
            arc_grid: Vec::new(),
            arc_undo: Vec::new(),
            arc_color: 1,
            wason_a: TextEdit::new(""),
            wason_b: TextEdit::new(""),
            wason_c: TextEdit::new(""),
            wason_tested: Vec::new(),
            wason_err: None,
            wason_commit_mode: false,
            wason_diag_preds: Vec::new(),
            wason_selected_rule: None,
            tol_pegs: [Vec::new(), Vec::new(), Vec::new()],
            tol_undo: Vec::new(),
            tol_selected_peg: None,
            tol_moves: 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TestPreset {
    CognitiveDecathlon,
    ApmStyle,
    MarsSprint,
    SpatialSprint,
    RatChallenge,
    LogicBattery,
    QuickDiag,
    Custom,
}

pub struct ActiveTest {
    preset_name: String,
    domain: String,
    bank_id: String,
    item_indices: Vec<usize>,
    answers: Vec<Option<usize>>,
    text_answers: Vec<String>,
    word_edit: TextEdit,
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
    text_answers: Vec<String>,
    item_correct: Vec<bool>,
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
            selected_preset: TestPreset::CognitiveDecathlon,
            mars_form: "TF1".into(),
            custom_bank: "all".into(),
            custom_count: 15,
            custom_minutes: 15,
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
    items: Vec<QuestionItem>,
    storage: Storage,
    textures: TextureCache,
    learn: LearnState,
    test: TestState,
    analytics_domain: Option<CognitiveDomain>,
    overall_summary: OverallSummary,
    domain_stats: Vec<DomainStats>,
    rule_stats: Vec<RuleStats>,
    test_sessions: Vec<TestSessionRecord>,
    missed_ids: HashSet<String>,
    item_history: HashMap<String, (usize, usize)>,
    download_rx: Option<Receiver<DownloadProgress>>,
    bank_status_msg: Option<(bool, String)>,
    import_path_edit: TextEdit,
    show_manifest_schema: bool,
}

fn domain_icon(d: CognitiveDomain) -> &'static Icon {
    match d {
        CognitiveDomain::Matrix => &icons::LAYERS,
        CognitiveDomain::ArcAgi => &icons::GRID,
        CognitiveDomain::MentalRotation => &icons::CUBE,
        CognitiveDomain::WordInsight => &icons::TYPE_ICON,
        CognitiveDomain::LogicBayes => &icons::SCALE,
        CognitiveDomain::DiscoveryPlanning => &icons::FLASK,
    }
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
            tab: ActiveTab::Learn,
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
            analytics_domain: None,
            overall_summary: OverallSummary::default(),
            domain_stats: Vec::new(),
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
        let dom = self.analytics_domain.map(|d| d.id());
        self.overall_summary = self.storage.get_overall_summary(dom);
        self.domain_stats = self.storage.get_domain_stats();
        self.rule_stats = self.storage.get_rule_stats(dom);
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
            .filter(|it| {
                self.learn.domain_filter.is_none_or(|d| it.domain == d)
                    && (self.learn.bank_filter == "all" || it.bank_id == self.learn.bank_filter)
            })
            .map(|it| it.rule_category.clone())
            .collect();
        set.sort();
        set.dedup();
        set
    }

    fn installed_bank_ids(&self) -> Vec<(String, String)> {
        let mut out = vec![("all".to_string(), "All Banks".to_string())];
        for b in &self.banks {
            if b.installed && self.learn.domain_filter.is_none_or(|d| b.domain == d) {
                out.push((b.id.clone(), format!("{} ({})", b.short_name, b.item_count)));
            }
        }
        out
    }

    fn flow_target_difficulty(&self) -> f32 {
        let dom = self.learn.domain_filter.map(|d| d.id());
        let recent = self.storage.get_recent_accuracy(dom, 8);
        match recent {
            Some(acc) => {
                if acc >= 0.85 {
                    0.76
                } else if acc >= 0.72 {
                    0.56
                } else if acc >= 0.50 {
                    0.38
                } else {
                    0.22
                }
            }
            None => 0.36,
        }
    }

    fn start_daily_brain_mix(&mut self) {
        self.learn.domain_filter = None;
        self.learn.bank_filter = "all".into();
        self.learn.rule_filter = "all".into();
        self.learn.diff_filter = None;
        self.learn.queue_mode = LearnQueueMode::DailyMix;
        self.rebuild_learn_queue();
        self.tab = ActiveTab::Learn;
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
                if let Some(df) = self.learn.domain_filter {
                    if it.domain != df {
                        return false;
                    }
                }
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
            LearnQueueMode::DailyMix => {
                let mut rng = thread_rng();
                let target = self.flow_target_difficulty();
                let mut buckets: HashMap<CognitiveDomain, Vec<usize>> = HashMap::new();
                for idx in indices {
                    buckets.entry(self.items[idx].domain).or_default().push(idx);
                }
                for list in buckets.values_mut() {
                    list.shuffle(&mut rng);
                    list.sort_by(|&a, &b| {
                        let seen_a = self.item_history.contains_key(&self.items[a].id) as u8;
                        let seen_b = self.item_history.contains_key(&self.items[b].id) as u8;
                        let da = (self.items[a].difficulty - target).abs();
                        let db = (self.items[b].difficulty - target).abs();
                        seen_a
                            .cmp(&seen_b)
                            .then_with(|| da.partial_cmp(&db).unwrap_or(std::cmp::Ordering::Equal))
                    });
                }
                let mut mix = Vec::new();
                for round in 0..3 {
                    for &dom in CognitiveDomain::all() {
                        if let Some(list) = buckets.get(&dom) {
                            if let Some(&idx) = list.get(round) {
                                mix.push(idx);
                            }
                        }
                    }
                }
                mix.truncate(12);
                indices = mix;
            }
            LearnQueueMode::FlowZone => {
                let target = self.flow_target_difficulty();
                let mut rng = thread_rng();
                indices.shuffle(&mut rng);
                indices.sort_by(|&a, &b| {
                    let ia = &self.items[a];
                    let ib = &self.items[b];
                    let ma = self.missed_ids.contains(&ia.id);
                    let mb = self.missed_ids.contains(&ib.id);
                    let seen_a = self.item_history.contains_key(&ia.id);
                    let seen_b = self.item_history.contains_key(&ib.id);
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
                    let dist_a = (ia.difficulty - target).abs();
                    let dist_b = (ib.difficulty - target).abs();
                    prio_a
                        .cmp(&prio_b)
                        .then_with(|| dist_a.partial_cmp(&dist_b).unwrap_or(std::cmp::Ordering::Equal))
                });
            }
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
        self.learn.solved_correct = None;
        self.learn.revealed = false;
        self.learn.retry_wrong_msg = None;
        self.learn.hints_shown = 0;
        self.learn.overlay = OverlayMode::None;
        self.learn.item_started_at = Instant::now();
        self.learn.solved_rt_ms = None;
        self.learn.cached_diff = None;
        self.learn.recorded_for_current = false;
        self.learn.word_edit = TextEdit::new("");
        self.learn.arc_grid.clear();
        self.learn.arc_undo.clear();
        self.learn.arc_color = 1;
        self.learn.wason_a = TextEdit::new("");
        self.learn.wason_b = TextEdit::new("");
        self.learn.wason_c = TextEdit::new("");
        self.learn.wason_tested.clear();
        self.learn.wason_err = None;
        self.learn.wason_commit_mode = false;
        self.learn.wason_diag_preds.clear();
        self.learn.wason_selected_rule = None;
        self.learn.tol_pegs = [Vec::new(), Vec::new(), Vec::new()];
        self.learn.tol_undo.clear();
        self.learn.tol_selected_peg = None;
        self.learn.tol_moves = 0;

        if let Some(item) = self.current_learn_item().cloned() {
            match item.payload {
                QuestionPayload::ArcGrid { test_input, .. } => {
                    let h = test_input.len().clamp(1, 20);
                    let w = test_input.first().map(|r| r.len()).unwrap_or(1).clamp(1, 20);
                    self.learn.arc_grid = vec![vec![0u8; w]; h];
                }
                QuestionPayload::WasonDiscovery(spec) => {
                    self.learn.wason_diag_preds = vec![None; spec.diagnostic_triples.len()];
                }
                QuestionPayload::TowerOfLondon(spec) => {
                    self.learn.tol_pegs = spec.start;
                }
                _ => {}
            }
        }
    }

    fn current_learn_item(&self) -> Option<&QuestionItem> {
        let idx = *self.learn.queue.get(self.learn.pos)?;
        self.items.get(idx)
    }

    fn record_learn_result(
        &mut self,
        item: &QuestionItem,
        selected_index: usize,
        correct_index: usize,
        is_correct: bool,
    ) {
        if !self.learn.recorded_for_current {
            let elapsed_ms = self.learn.item_started_at.elapsed().as_millis() as u64;
            let _ = self.storage.record_attempt(
                &item.id,
                item.domain.id(),
                &item.bank_id,
                &item.rule_category,
                "learn",
                None,
                selected_index,
                correct_index,
                is_correct,
                elapsed_ms,
                self.learn.hints_shown as u32,
            );
            self.learn.recorded_for_current = true;
            self.learn.solved_rt_ms = Some(elapsed_ms);
            self.refresh_analytics();
        }
    }

    fn handle_learn_choice(&mut self, choice_idx: usize) {
        let Some(item) = self.current_learn_item().cloned() else {
            return;
        };
        let Some(correct_idx) = item.correct_choice_index() else {
            return;
        };
        if self.learn.revealed || choice_idx >= item.choice_count() {
            return;
        }
        let is_correct = choice_idx == correct_idx;
        self.record_learn_result(&item, choice_idx, correct_idx, is_correct);

        if is_correct || self.learn.instant_reveal_on_wrong {
            self.learn.selected_choice = Some(choice_idx);
            self.learn.solved_correct = Some(is_correct);
            self.learn.revealed = true;
            self.learn.retry_wrong_msg = None;
            if !is_correct {
                if let QuestionPayload::Matrix { choices, .. } = &item.payload {
                    if let Some(diff) = compare_choices(&choices[choice_idx], &choices[correct_idx]) {
                        self.learn.cached_diff = Some((item.id.clone(), choice_idx, diff));
                    }
                }
            }
        } else {
            self.learn.selected_choice = Some(choice_idx);
            self.learn.retry_wrong_msg = Some(format!(
                "Choice #{} isn't right — try again with the hint below!",
                choice_idx + 1
            ));
            if self.learn.hints_shown < item.hints.len() {
                self.learn.hints_shown += 1;
            }
        }
    }

    fn handle_word_submit(&mut self) {
        let Some(item) = self.current_learn_item().cloned() else {
            return;
        };
        if self.learn.revealed {
            return;
        }
        let QuestionPayload::WordInsight {
            accepted_answers, ..
        } = &item.payload
        else {
            return;
        };
        let typed = self.learn.word_edit.text.trim().to_lowercase();
        if typed.is_empty() {
            return;
        }
        let is_correct = accepted_answers.iter().any(|a| a == &typed);
        self.record_learn_result(&item, usize::from(is_correct), 1, is_correct);

        if is_correct || self.learn.instant_reveal_on_wrong {
            self.learn.solved_correct = Some(is_correct);
            self.learn.revealed = true;
            self.learn.retry_wrong_msg = None;
        } else {
            self.learn.retry_wrong_msg = Some(format!(
                "\"{}\" doesn't pair with all three cues — try again or use a hint!",
                typed
            ));
            if self.learn.hints_shown < item.hints.len() {
                self.learn.hints_shown += 1;
            }
        }
    }

    fn arc_paint_cell(&mut self, r: usize, c: usize) {
        if self.learn.revealed {
            return;
        }
        if let Some(row) = self.learn.arc_grid.get(r) {
            if let Some(&old) = row.get(c) {
                if old != self.learn.arc_color {
                    self.learn.arc_undo.push(self.learn.arc_grid.clone());
                    if self.learn.arc_undo.len() > 60 {
                        self.learn.arc_undo.remove(0);
                    }
                    self.learn.arc_grid[r][c] = self.learn.arc_color;
                }
            }
        }
    }

    fn arc_pick_color(&mut self, color: u8) {
        self.learn.arc_color = color.min(9);
    }

    fn arc_resize(&mut self, dr: i32, dc: i32) {
        if self.learn.revealed {
            return;
        }
        let cur_r = self.learn.arc_grid.len() as i32;
        let cur_c = self.learn.arc_grid.first().map(|r| r.len()).unwrap_or(1) as i32;
        let new_r = (cur_r + dr).clamp(1, 20) as usize;
        let new_c = (cur_c + dc).clamp(1, 20) as usize;
        self.learn.arc_undo.push(self.learn.arc_grid.clone());
        let mut next = vec![vec![0u8; new_c]; new_r];
        for r in 0..new_r.min(self.learn.arc_grid.len()) {
            for c in 0..new_c.min(self.learn.arc_grid[r].len()) {
                next[r][c] = self.learn.arc_grid[r][c];
            }
        }
        self.learn.arc_grid = next;
    }

    fn arc_copy_input(&mut self) {
        if self.learn.revealed {
            return;
        }
        if let Some(item) = self.current_learn_item().cloned() {
            if let QuestionPayload::ArcGrid { test_input, .. } = item.payload {
                self.learn.arc_undo.push(self.learn.arc_grid.clone());
                self.learn.arc_grid = test_input;
            }
        }
    }

    fn arc_undo(&mut self) {
        if !self.learn.revealed {
            if let Some(prev) = self.learn.arc_undo.pop() {
                self.learn.arc_grid = prev;
            }
        }
    }

    fn arc_clear(&mut self) {
        if self.learn.revealed {
            return;
        }
        self.learn.arc_undo.push(self.learn.arc_grid.clone());
        for row in &mut self.learn.arc_grid {
            for cell in row {
                *cell = 0;
            }
        }
    }

    fn arc_submit(&mut self) {
        let Some(item) = self.current_learn_item().cloned() else {
            return;
        };
        if self.learn.revealed {
            return;
        }
        let QuestionPayload::ArcGrid {
            expected_output, ..
        } = &item.payload
        else {
            return;
        };
        let is_correct = &self.learn.arc_grid == expected_output;
        self.record_learn_result(&item, usize::from(is_correct), 1, is_correct);

        if is_correct || self.learn.instant_reveal_on_wrong {
            self.learn.solved_correct = Some(is_correct);
            self.learn.revealed = true;
            self.learn.retry_wrong_msg = None;
        } else {
            let exp_h = expected_output.len();
            let exp_w = expected_output.first().map(|r| r.len()).unwrap_or(0);
            let cur_h = self.learn.arc_grid.len();
            let cur_w = self.learn.arc_grid.first().map(|r| r.len()).unwrap_or(0);
            let detail = if exp_h != cur_h || exp_w != cur_w {
                format!(
                    "Grid size doesn't match yet (yours is {}×{}, expected is {}×{}).",
                    cur_h, cur_w, exp_h, exp_w
                )
            } else {
                let mut diff_cells = 0usize;
                for r in 0..exp_h {
                    for c in 0..exp_w {
                        if self.learn.arc_grid[r][c] != expected_output[r][c] {
                            diff_cells += 1;
                        }
                    }
                }
                format!(
                    "{} cell(s) differ from the expected output — refine your rule or press Reveal (R) for the cell-by-cell diff!",
                    diff_cells
                )
            };
            self.learn.retry_wrong_msg = Some(detail);
            if self.learn.hints_shown < item.hints.len() {
                self.learn.hints_shown += 1;
            }
        }
    }

    fn wason_test_triple(&mut self) {
        let Some(item) = self.current_learn_item().cloned() else {
            return;
        };
        let QuestionPayload::WasonDiscovery(spec) = item.payload else {
            return;
        };
        let a = self.learn.wason_a.text.trim().parse::<i32>();
        let b = self.learn.wason_b.text.trim().parse::<i32>();
        let c = self.learn.wason_c.text.trim().parse::<i32>();
        match (a, b, c) {
            (Ok(av), Ok(bv), Ok(cv)) => {
                let triple = [av, bv, cv];
                let fits = spec.rule_kind.matches(triple);
                self.learn.wason_tested.push((triple, fits));
                self.learn.wason_err = None;
                self.learn.wason_a = TextEdit::new("");
                self.learn.wason_b = TextEdit::new("");
                self.learn.wason_c = TextEdit::new("");
            }
            _ => {
                self.learn.wason_err = Some("Enter 3 integers.".into());
            }
        }
    }

    fn wason_toggle_commit(&mut self) {
        self.learn.wason_commit_mode = !self.learn.wason_commit_mode;
    }

    fn wason_set_diag(&mut self, idx: usize, val: bool) {
        if let Some(slot) = self.learn.wason_diag_preds.get_mut(idx) {
            *slot = Some(val);
        }
    }

    fn wason_pick_rule(&mut self, idx: usize) {
        self.learn.wason_selected_rule = Some(idx);
    }

    fn wason_submit_theory(&mut self) {
        let Some(item) = self.current_learn_item().cloned() else {
            return;
        };
        let QuestionPayload::WasonDiscovery(spec) = &item.payload else {
            return;
        };
        let diag_ok = spec
            .diagnostic_triples
            .iter()
            .enumerate()
            .all(|(i, &(_, actual))| self.learn.wason_diag_preds.get(i).copied().flatten() == Some(actual));
        let rule_ok = self.learn.wason_selected_rule == Some(spec.correct_candidate);
        let is_correct = diag_ok && rule_ok;
        let sel = self.learn.wason_selected_rule.unwrap_or(0);
        self.record_learn_result(&item, sel, spec.correct_candidate, is_correct);
        self.learn.selected_choice = Some(sel);
        self.learn.solved_correct = Some(is_correct);
        self.learn.revealed = true;
    }

    fn tol_click_peg(&mut self, peg_idx: usize) {
        let Some(item) = self.current_learn_item().cloned() else {
            return;
        };
        if self.learn.revealed {
            return;
        }
        let QuestionPayload::TowerOfLondon(spec) = &item.payload else {
            return;
        };
        match self.learn.tol_selected_peg {
            None => {
                if !self.learn.tol_pegs[peg_idx].is_empty() {
                    self.learn.tol_selected_peg = Some(peg_idx);
                }
            }
            Some(from) => {
                self.learn.tol_selected_peg = None;
                if from == peg_idx {
                    return;
                }
                if self.learn.tol_pegs[peg_idx].len() >= spec.peg_capacities[peg_idx] {
                    return;
                }
                self.learn.tol_undo.push(self.learn.tol_pegs.clone());
                if let Some(ball) = self.learn.tol_pegs[from].pop() {
                    self.learn.tol_pegs[peg_idx].push(ball);
                    self.learn.tol_moves += 1;
                }
                if self.learn.tol_pegs == spec.goal {
                    let optimal = self.learn.tol_moves <= spec.optimal_moves;
                    self.record_learn_result(&item, self.learn.tol_moves, spec.optimal_moves, optimal);
                    self.learn.solved_correct = Some(optimal);
                    self.learn.revealed = true;
                    if !optimal {
                        self.learn.retry_wrong_msg = Some(format!(
                            "Goal reached in {} moves (optimal par is {} moves) — inspect the shortest path below!",
                            self.learn.tol_moves, spec.optimal_moves
                        ));
                    }
                }
            }
        }
    }

    fn tol_undo(&mut self) {
        if !self.learn.revealed {
            if let Some(prev) = self.learn.tol_undo.pop() {
                self.learn.tol_pegs = prev;
                self.learn.tol_moves = self.learn.tol_moves.saturating_sub(1);
                self.learn.tol_selected_peg = None;
            }
        }
    }

    fn tol_reset(&mut self) {
        if self.learn.revealed {
            return;
        }
        if let Some(item) = self.current_learn_item().cloned() {
            if let QuestionPayload::TowerOfLondon(spec) = item.payload {
                self.learn.tol_pegs = spec.start;
                self.learn.tol_undo.clear();
                self.learn.tol_selected_peg = None;
                self.learn.tol_moves = 0;
            }
        }
    }

    fn reveal_learn_solution(&mut self) {
        let Some(item) = self.current_learn_item().cloned() else {
            return;
        };
        self.learn.revealed = true;
        if matches!(item.payload, QuestionPayload::Matrix { .. }) {
            self.learn.overlay = OverlayMode::suggested_for(&item);
            if let Some(sel) = self.learn.selected_choice {
                if let QuestionPayload::Matrix {
                    choices,
                    correct_index,
                    ..
                } = &item.payload
                {
                    if sel != *correct_index && sel < choices.len() {
                        if let Some(diff) = compare_choices(&choices[sel], &choices[*correct_index]) {
                            self.learn.cached_diff = Some((item.id.clone(), sel, diff));
                        }
                    }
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

    fn jump_to_drill_domain(&mut self, dom: CognitiveDomain) {
        self.learn.domain_filter = Some(dom);
        self.learn.bank_filter = "all".into();
        self.learn.diff_filter = None;
        self.learn.rule_filter = "all".into();
        self.learn.queue_mode = LearnQueueMode::FlowZone;
        self.rebuild_learn_queue();
        self.tab = ActiveTab::Learn;
    }

    fn jump_to_drill_rule(&mut self, rule_category: String) {
        self.learn.domain_filter = None;
        self.learn.bank_filter = "all".into();
        self.learn.diff_filter = None;
        self.learn.rule_filter = rule_category;
        self.learn.queue_mode = LearnQueueMode::Smart;
        self.rebuild_learn_queue();
        self.tab = ActiveTab::Learn;
    }

    fn jump_to_missed_queue(&mut self) {
        self.learn.domain_filter = None;
        self.learn.bank_filter = "all".into();
        self.learn.diff_filter = None;
        self.learn.rule_filter = "all".into();
        self.learn.queue_mode = LearnQueueMode::MissedOnly;
        self.rebuild_learn_queue();
        self.tab = ActiveTab::Learn;
    }

    fn start_test_preset(&mut self) {
        let mut rng = thread_rng();
        let (preset_name, domain, bank_id, time_limit_secs, mut indices) =
            match self.test.selected_preset {
                TestPreset::CognitiveDecathlon => {
                    let pick_dom = |items: &[QuestionItem],
                                    dom: CognitiveDomain,
                                    want: usize,
                                    rng: &mut rand::rngs::ThreadRng|
                     -> Vec<usize> {
                        let mut pool: Vec<usize> = items
                            .iter()
                            .enumerate()
                            .filter(|(_, it)| it.domain == dom && it.supports_timed_test())
                            .map(|(i, _)| i)
                            .collect();
                        pool.shuffle(rng);
                        pool.truncate(want);
                        pool
                    };
                    let mut chosen = Vec::new();
                    chosen.extend(pick_dom(&self.items, CognitiveDomain::Matrix, 3, &mut rng));
                    chosen.extend(pick_dom(&self.items, CognitiveDomain::MentalRotation, 3, &mut rng));
                    chosen.extend(pick_dom(&self.items, CognitiveDomain::WordInsight, 3, &mut rng));
                    chosen.extend(pick_dom(&self.items, CognitiveDomain::LogicBayes, 3, &mut rng));
                    if chosen.len() < 12 {
                        let mut extra: Vec<usize> = self
                            .items
                            .iter()
                            .enumerate()
                            .filter(|(i, it)| it.supports_timed_test() && !chosen.contains(i))
                            .map(|(i, _)| i)
                            .collect();
                        extra.shuffle(&mut rng);
                        extra.truncate(12 - chosen.len());
                        chosen.extend(extra);
                    }
                    chosen.shuffle(&mut rng);
                    (
                        "Cognitive Decathlon (Mixed)".to_string(),
                        "mixed".to_string(),
                        "all".to_string(),
                        15 * 60,
                        chosen,
                    )
                }
                TestPreset::SpatialSprint => {
                    let mut chosen: Vec<usize> = self
                        .items
                        .iter()
                        .enumerate()
                        .filter(|(_, it)| it.domain == CognitiveDomain::MentalRotation)
                        .map(|(i, _)| i)
                        .collect();
                    chosen.shuffle(&mut rng);
                    chosen.truncate(24);
                    (
                        "3D Spatial Rotation Sprint (24 items)".to_string(),
                        "mental_rotation".to_string(),
                        "mental_rotation".to_string(),
                        5 * 60,
                        chosen,
                    )
                }
                TestPreset::RatChallenge => {
                    let mut chosen: Vec<usize> = self
                        .items
                        .iter()
                        .enumerate()
                        .filter(|(_, it)| it.domain == CognitiveDomain::WordInsight)
                        .map(|(i, _)| i)
                        .collect();
                    chosen.shuffle(&mut rng);
                    chosen.truncate(15);
                    chosen.sort_by(|&a, &b| {
                        self.items[a]
                            .difficulty
                            .partial_cmp(&self.items[b].difficulty)
                            .unwrap_or(std::cmp::Ordering::Equal)
                    });
                    (
                        "RAT 15-Item Insight Challenge".to_string(),
                        "word_insight".to_string(),
                        "rat_144".to_string(),
                        5 * 60,
                        chosen,
                    )
                }
                TestPreset::LogicBattery => {
                    let mut syl: Vec<usize> = self
                        .items
                        .iter()
                        .enumerate()
                        .filter(|(_, it)| it.bank_id == "ccobra_syllogisms")
                        .map(|(i, _)| i)
                        .collect();
                    let mut crt: Vec<usize> = self
                        .items
                        .iter()
                        .enumerate()
                        .filter(|(_, it)| it.bank_id == "crt_bayes")
                        .map(|(i, _)| i)
                        .collect();
                    syl.shuffle(&mut rng);
                    crt.shuffle(&mut rng);
                    syl.truncate(6);
                    crt.truncate(6);
                    syl.extend(crt);
                    syl.sort_by(|&a, &b| {
                        self.items[a]
                            .difficulty
                            .partial_cmp(&self.items[b].difficulty)
                            .unwrap_or(std::cmp::Ordering::Equal)
                    });
                    (
                        "Rationality & Logic Battery (12 items)".to_string(),
                        "logic_bayes".to_string(),
                        "logic_bayes".to_string(),
                        12 * 60,
                        syl,
                    )
                }
                TestPreset::ApmStyle => {
                    let pick_bucket = |items: &[QuestionItem],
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
                    chosen.extend(pick_bucket(&self.items, &self.item_history, "1-Relation", 6, &mut rng));
                    chosen.extend(pick_bucket(&self.items, &self.item_history, "2-Relation", 10, &mut rng));
                    chosen.extend(pick_bucket(&self.items, &self.item_history, "3-Relation", 14, &mut rng));
                    chosen.extend(pick_bucket(&self.items, &self.item_history, "Logic (OR/AND/XOR)", 6, &mut rng));
                    chosen.sort_by(|&a, &b| {
                        self.items[a]
                            .difficulty
                            .partial_cmp(&self.items[b].difficulty)
                            .unwrap_or(std::cmp::Ordering::Equal)
                    });
                    (
                        "APM-Style Exam (36 items)".to_string(),
                        "matrix".to_string(),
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
                        "matrix".to_string(),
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
                            it.supports_timed_test()
                                && (self.test.custom_bank == "all"
                                    || it.bank_id == self.test.custom_bank)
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
                        "mixed".to_string(),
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
                            it.supports_timed_test()
                                && (self.test.custom_bank == "all"
                                    || it.bank_id == self.test.custom_bank)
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
                        "mixed".to_string(),
                        self.test.custom_bank.clone(),
                        self.test.custom_minutes.max(1) * 60,
                        pool,
                    )
                }
            };

        if indices.is_empty() {
            indices = self
                .items
                .iter()
                .enumerate()
                .filter(|(_, it)| it.supports_timed_test())
                .take(12)
                .map(|(i, _)| i)
                .collect();
        }
        if indices.is_empty() {
            return;
        }

        let n = indices.len();
        let now = Instant::now();
        self.test.phase = TestPhase::Running(ActiveTest {
            preset_name,
            domain,
            bank_id,
            item_indices: indices,
            answers: vec![None; n],
            text_answers: vec![String::new(); n],
            word_edit: TextEdit::new(""),
            flagged: vec![false; n],
            item_elapsed_ms: vec![0; n],
            current_idx: 0,
            started_at: now,
            item_entered_at: now,
            time_limit_secs,
            confirm_submit: false,
        });
    }

    fn is_test_item_answered(item: &QuestionItem, ans: Option<usize>, txt: &str) -> bool {
        match &item.payload {
            QuestionPayload::WordInsight { .. } => !txt.trim().is_empty(),
            _ => ans.is_some(),
        }
    }

    fn is_test_item_correct(item: &QuestionItem, ans: Option<usize>, txt: &str) -> bool {
        match &item.payload {
            QuestionPayload::WordInsight {
                accepted_answers, ..
            } => {
                let norm = txt.trim().to_lowercase();
                !norm.is_empty() && accepted_answers.iter().any(|a| a == &norm)
            }
            _ => match (ans, item.correct_choice_index()) {
                (Some(a), Some(c)) => a == c,
                _ => false,
            },
        }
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
            if matches!(
                self.items[active.item_indices[cur]].payload,
                QuestionPayload::WordInsight { .. }
            ) {
                active.text_answers[cur] = active.word_edit.text.trim().to_string();
            }
        }
        let total_elapsed_ms = active.started_at.elapsed().as_millis() as u64;

        let mut correct_count = 0usize;
        let mut item_correct = Vec::with_capacity(active.item_indices.len());
        let mut norm_sum = 0.0f32;
        let mut norm_count = 0usize;

        for (i, &item_idx) in active.item_indices.iter().enumerate() {
            let item = &self.items[item_idx];
            let ok = Self::is_test_item_correct(item, active.answers[i], &active.text_answers[i]);
            item_correct.push(ok);
            if ok {
                correct_count += 1;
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
                &active.domain,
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
            if Self::is_test_item_answered(item, active.answers[i], &active.text_answers[i]) {
                let sel = active.answers[i].unwrap_or(usize::from(item_correct[i]));
                let cor = item.correct_choice_index().unwrap_or(1);
                let _ = self.storage.record_attempt(
                    &item.id,
                    item.domain.id(),
                    &item.bank_id,
                    &item.rule_category,
                    "test",
                    session_id,
                    sel,
                    cor,
                    item_correct[i],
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
            text_answers: active.text_answers,
            item_correct,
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

    fn compute_review_diff(items: &[QuestionItem], fin: &mut FinishedTest) {
        fin.cached_diff = None;
        if let Some(&item_idx) = fin.item_indices.get(fin.review_idx) {
            let item = &items[item_idx];
            if let QuestionPayload::Matrix {
                choices,
                correct_index,
                ..
            } = &item.payload
            {
                if let Some(sel) = fin.answers[fin.review_idx] {
                    if sel != *correct_index && sel < choices.len() {
                        if let Some(d) = compare_choices(&choices[sel], &choices[*correct_index]) {
                            fin.cached_diff = Some((item.id.clone(), sel, d));
                        }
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
                if matches!(
                    self.items[active.item_indices[cur]].payload,
                    QuestionPayload::WordInsight { .. }
                ) {
                    active.text_answers[cur] = active.word_edit.text.trim().to_string();
                }
                active.current_idx = idx;
                active.item_entered_at = Instant::now();
                active.word_edit = TextEdit::new(&active.text_answers[idx]);
            }
        }
    }

    fn test_pick(&mut self, choice_idx: usize) {
        if let TestPhase::Running(active) = &mut self.test.phase {
            let cur = active.current_idx;
            active.answers[cur] = Some(choice_idx);
        }
    }

    fn test_commit_word(&mut self) {
        if let TestPhase::Running(active) = &mut self.test.phase {
            let cur = active.current_idx;
            active.text_answers[cur] = active.word_edit.text.trim().to_string();
            if cur + 1 < active.item_indices.len() {
                let next = cur + 1;
                self.test_jump(next);
            }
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
    if matches!(ev.key, Key::Enter) && tx.text_focused() {
        if s.tab == ActiveTab::Learn {
            if let Some(item) = s.current_learn_item() {
                match item.payload {
                    QuestionPayload::WordInsight { .. } => {
                        s.handle_word_submit();
                        return true;
                    }
                    QuestionPayload::WasonDiscovery(_) => {
                        s.wason_test_triple();
                        return true;
                    }
                    _ => {}
                }
            }
        } else if s.tab == ActiveTab::Test {
            if let TestPhase::Running(active) = &s.test.phase {
                if matches!(
                    s.items[active.item_indices[active.current_idx]].payload,
                    QuestionPayload::WordInsight { .. }
                ) {
                    s.test_commit_word();
                    return true;
                }
            }
        }
        return false;
    }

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
            "0" | "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" => {
                let digit = (ch.as_bytes()[0] - b'0') as usize;
                match s.tab {
                    ActiveTab::Learn => {
                        if let Some(item) = s.current_learn_item() {
                            if matches!(item.payload, QuestionPayload::ArcGrid { .. }) {
                                s.arc_pick_color(digit as u8);
                                return true;
                            }
                            if digit >= 1 && digit <= item.choice_count() {
                                s.handle_learn_choice(digit - 1);
                                return true;
                            }
                        }
                        false
                    }
                    ActiveTab::Test => {
                        if let TestPhase::Running(active) = &s.test.phase {
                            let max_c = s
                                .items
                                .get(active.item_indices[active.current_idx])
                                .map(|it| it.choice_count())
                                .unwrap_or(0);
                            if digit >= 1 && digit <= max_c {
                                s.test_pick(digit - 1);
                                return true;
                            }
                        }
                        false
                    }
                    _ => false,
                }
            }
            "s" | "S" => match s.tab {
                ActiveTab::Learn => {
                    if let Some(item) = s.current_learn_item() {
                        if matches!(item.payload, QuestionPayload::MentalRotation { .. }) {
                            s.handle_learn_choice(0);
                            return true;
                        }
                    }
                    false
                }
                ActiveTab::Test => {
                    if let TestPhase::Running(active) = &s.test.phase {
                        if matches!(
                            s.items[active.item_indices[active.current_idx]].payload,
                            QuestionPayload::MentalRotation { .. }
                        ) {
                            s.test_pick(0);
                            return true;
                        }
                    }
                    false
                }
                _ => false,
            },
            "d" | "D" => match s.tab {
                ActiveTab::Learn => {
                    if let Some(item) = s.current_learn_item() {
                        if matches!(item.payload, QuestionPayload::MentalRotation { .. }) {
                            s.handle_learn_choice(1);
                            return true;
                        }
                    }
                    false
                }
                ActiveTab::Test => {
                    if let TestPhase::Running(active) = &s.test.phase {
                        if matches!(
                            s.items[active.item_indices[active.current_idx]].payload,
                            QuestionPayload::MentalRotation { .. }
                        ) {
                            s.test_pick(1);
                            return true;
                        }
                    }
                    false
                }
                _ => false,
            },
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
        text("Brain Training")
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
    let mut domain_bar = row()
        .w_full()
        .px(16.0)
        .py(8.0)
        .gap(6.0)
        .flex_wrap()
        .center_y()
        .fill(k.c.layer_01)
        .border_sides([0.0, 0.0, 1.0, 0.0], k.c.border_muted)
        .child(
            Button::new("Daily Brain Mix")
                .icon(&icons::ZAP)
                .control_size(ControlSize::Regular)
                .variant(if s.learn.queue_mode == LearnQueueMode::DailyMix {
                    ButtonVariant::Contrast
                } else {
                    ButtonVariant::Neutral
                })
                .on_press(|s: &mut AppState| s.start_daily_brain_mix())
                .build(k),
        )
        .child(chip_btn(
            "All Domains".into(),
            &icons::SPARKLES,
            s.learn.domain_filter.is_none() && s.learn.queue_mode != LearnQueueMode::DailyMix,
            k,
            |s: &mut AppState| {
                s.learn.domain_filter = None;
                s.learn.bank_filter = "all".into();
                s.learn.rule_filter = "all".into();
                if s.learn.queue_mode == LearnQueueMode::DailyMix {
                    s.learn.queue_mode = LearnQueueMode::FlowZone;
                }
                s.rebuild_learn_queue();
            },
        ));

    for &dom in CognitiveDomain::all() {
        let count = s.items.iter().filter(|i| i.domain == dom).count();
        let active = s.learn.domain_filter == Some(dom);
        domain_bar = domain_bar.child(chip_btn(
            format!("{} ({})", dom.short_label(), count),
            domain_icon(dom),
            active,
            k,
            move |s: &mut AppState| {
                s.learn.domain_filter = Some(dom);
                s.learn.bank_filter = "all".into();
                s.learn.rule_filter = "all".into();
                if s.learn.queue_mode == LearnQueueMode::DailyMix {
                    s.learn.queue_mode = LearnQueueMode::FlowZone;
                }
                s.rebuild_learn_queue();
            },
        ));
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
        "Skill: All".to_string()
    } else {
        format!("Skill: {}", s.learn.rule_filter)
    };

    let diff_label = format!(
        "Difficulty: {}",
        s.learn.diff_filter.map(|d| d.label()).unwrap_or("All")
    );

    let filter_bar = row()
        .w_full()
        .px(16.0)
        .py(6.0)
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
            s.learn.queue_mode != LearnQueueMode::FlowZone,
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
        let missing_dl = s.learn.domain_filter.is_some_and(|df| {
            s.banks
                .iter()
                .any(|b| b.domain == df && b.downloadable && !b.installed)
        });
        return col()
            .w_full()
            .h_full()
            .child(domain_bar)
            .child(filter_bar)
            .child(
                col()
                    .w_full()
                    .grow(1.0)
                    .center()
                    .gap(10.0)
                    .child(
                        text(if missing_dl {
                            "This domain's open-science dataset isn't downloaded yet."
                        } else {
                            "No items match the active filters."
                        })
                        .font(font_bold(16.0))
                        .color(k.c.text_base),
                    )
                    .child(
                        row()
                            .gap(10.0)
                            .child(
                                Button::new("Open Banks (1-Click Download)")
                                    .icon(&icons::DOWNLOAD)
                                    .variant(ButtonVariant::Contrast)
                                    .on_press(|s: &mut AppState| s.tab = ActiveTab::Banks)
                                    .build(k),
                            )
                            .child(
                                Button::new("Reset Filters")
                                    .icon(&icons::ROTATE_CCW)
                                    .on_press(|s: &mut AppState| {
                                        s.learn.domain_filter = None;
                                        s.learn.bank_filter = "all".into();
                                        s.learn.rule_filter = "all".into();
                                        s.learn.diff_filter = None;
                                        s.learn.queue_mode = LearnQueueMode::FlowZone;
                                        s.rebuild_learn_queue();
                                    })
                                    .build(k),
                            ),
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
        .child(icon(domain_icon(item.domain), 16.0).color(k.c.icon_accent))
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

    let mut left_pane = col()
        .key("learn-left")
        .w(600.0)
        .h_full()
        .min_h(0.0)
        .padding(16.0)
        .gap(10.0)
        .scroll(ScrollSpec::default())
        .child(item_header);

    match &item.payload {
        QuestionPayload::Matrix {
            matrix_image,
            choices,
            correct_index,
        } => {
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
            left_pane = left_pane
                .child(overlay_bar)
                .child(matrix_view(&s.textures, matrix_image, 318.0, s.learn.overlay, k))
                .child(
                    text("Choose the missing bottom-right tile (keys 1-8):")
                        .font(font_medium(13.0))
                        .color(k.c.text_muted),
                )
                .child(choice_grid_view(
                    &s.textures,
                    &item.id,
                    choices,
                    *correct_index,
                    s.learn.selected_choice,
                    s.learn.revealed,
                    s.learn.revealed,
                    92.0,
                    AppState::handle_learn_choice,
                ));
        }
        QuestionPayload::MentalRotation {
            image_path,
            angle_deg,
            is_mirrored,
        } => {
            left_pane = left_pane.child(mental_rotation_view(
                &s.textures,
                image_path,
                *angle_deg,
                *is_mirrored,
                s.learn.selected_choice,
                s.learn.revealed,
                s.learn.revealed,
                k,
                AppState::handle_learn_choice,
            ));
        }
        QuestionPayload::WordInsight { cues, .. } => {
            left_pane = left_pane.child(word_insight_view(
                cues,
                &s.learn.word_edit,
                s.learn.revealed,
                k,
                |s: &mut AppState| &mut s.learn.word_edit,
                AppState::handle_word_submit,
            ));
        }
        QuestionPayload::TextChoice {
            prompt,
            context_lines,
            choices,
            correct_index,
            ..
        } => {
            left_pane = left_pane.child(text_choice_view(
                &item.id,
                prompt,
                context_lines,
                choices,
                *correct_index,
                s.learn.selected_choice,
                s.learn.revealed,
                s.learn.revealed,
                k,
                AppState::handle_learn_choice,
            ));
        }
        QuestionPayload::ArcGrid {
            train_examples,
            test_input,
            ..
        } => {
            left_pane = left_pane.child(arc_painter_view(
                &item.id,
                train_examples,
                test_input,
                &s.learn.arc_grid,
                s.learn.arc_color,
                s.learn.revealed,
                k,
                AppState::arc_paint_cell,
                AppState::arc_pick_color,
                AppState::arc_resize,
                AppState::arc_copy_input,
                AppState::arc_undo,
                AppState::arc_clear,
                AppState::arc_submit,
            ));
        }
        QuestionPayload::WasonDiscovery(spec) => {
            left_pane = left_pane.child(wason_lab_view(
                spec,
                &s.learn.wason_a,
                &s.learn.wason_b,
                &s.learn.wason_c,
                &s.learn.wason_tested,
                s.learn.wason_err.as_deref(),
                s.learn.wason_commit_mode,
                &s.learn.wason_diag_preds,
                s.learn.wason_selected_rule,
                s.learn.revealed,
                k,
                |s: &mut AppState| &mut s.learn.wason_a,
                |s: &mut AppState| &mut s.learn.wason_b,
                |s: &mut AppState| &mut s.learn.wason_c,
                AppState::wason_test_triple,
                AppState::wason_toggle_commit,
                AppState::wason_set_diag,
                AppState::wason_pick_rule,
                AppState::wason_submit_theory,
            ));
        }
        QuestionPayload::TowerOfLondon(spec) => {
            left_pane = left_pane.child(tol_view(
                spec,
                &s.learn.tol_pegs,
                s.learn.tol_selected_peg,
                s.learn.tol_moves,
                s.learn.revealed,
                k,
                AppState::tol_click_peg,
                AppState::tol_undo,
                AppState::tol_reset,
            ));
        }
    }

    let key_tip = match item.domain {
        CognitiveDomain::ArcAgi => "Keys: 0-9 brush color  |  H hint  |  R reveal  |  Left/Right navigate",
        CognitiveDomain::MentalRotation => "Keys: 1/S Same  |  2/D Mirrored  |  H hint  |  R reveal  |  Left/Right",
        CognitiveDomain::WordInsight => "Type word + Enter to submit  |  H hint  |  R reveal  |  Left/Right",
        _ => "Keys: 1-8 pick  |  H hint  |  R reveal  |  F fullscreen  |  Left/Right navigate",
    };

    left_pane = left_pane
        .child(nav_actions)
        .child(text(key_tip).font(font_regular(11.5)).color(k.c.text_faint));

    let mut right_inner = col().w_full().gap(10.0);
    if s.learn.revealed {
        let diff_ref = s
            .learn
            .cached_diff
            .as_ref()
            .filter(|(id, _, _)| id == &item.id)
            .map(|(_, _, d)| d);
        let arc_ref = if matches!(item.payload, QuestionPayload::ArcGrid { .. }) {
            Some(s.learn.arc_grid.as_slice())
        } else {
            None
        };
        right_inner = right_inner.child(explanation_panel_view(
            &s.textures,
            item,
            s.learn.selected_choice,
            s.learn.solved_correct,
            s.learn.solved_rt_ms,
            diff_ref,
            arc_ref,
            k,
        ));
    } else {
        if let Some(msg) = &s.learn.retry_wrong_msg {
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
                                text(msg.clone())
                                    .font(font_semibold(14.0))
                                    .color(k.c.warning.fg)
                                    .wrap()
                                    .shrink(),
                            ),
                    )
                    .child(
                        text("Keep experimenting, or press Reveal (R) to inspect the full mental-model breakdown.")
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
                text("Take your time — Learn Mode is untimed. Press Hint (H) whenever you want a progressive nudge without giving away the solution.")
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
                    text("Item Norm & Flow Zone")
                        .font(font_semibold(14.0))
                        .color(k.c.text_base),
                ),
        );
        if s.learn.queue_mode == LearnQueueMode::FlowZone {
            hist_card = hist_card.child(
                text(format!(
                    "Adaptive Flow Target: {:.0}% difficulty (targeting ~70-80% success zone)",
                    s.flow_target_difficulty() * 100.0
                ))
                .font(font_medium(12.5))
                .color(k.c.text_accent),
            );
        }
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
                text("First time seeing this puzzle.")
                    .font(font_regular(13.0))
                    .color(k.c.text_muted),
            );
        }
        if let Some(acc) = item.norm_accuracy {
            let rt_s = item
                .norm_rt_ms
                .map(|ms| format!("  |  Median RT: {:.1}s", ms / 1000.0))
                .unwrap_or_default();
            hist_card = hist_card.child(
                text(format!(
                    "Published human norm: {:.0}%{}",
                    acc * 100.0,
                    rt_s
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
        .child(domain_bar)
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
    match &s.test.phase {
        TestPhase::Setup => view_test_setup(s, k),
        TestPhase::Running(active) => view_test_running(s, active, k),
        TestPhase::Finished(fin) => view_test_finished(s, fin, k),
    }
}

fn view_test_setup(s: &AppState, k: &Kit) -> El {
    let has_sandia = s.items.iter().any(|i| i.bank_id == "sandia");
    let has_mars = s.items.iter().any(|i| i.bank_id == "mars_ib");
    let has_rot = s
        .items
        .iter()
        .any(|i| i.domain == CognitiveDomain::MentalRotation);

    let preset_card = |preset: TestPreset, title: &str, desc: &str, extra: Option<El>| -> El {
        let active = s.test.selected_preset == preset;
        let mut c = col()
            .grow(1.0)
            .min_w(260.0)
            .padding(14.0)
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
                    .child(
                        icon(if active { &icons::CHECK } else { &icons::TIMER }, 16.0).color(
                            if active {
                                k.c.icon_accent
                            } else {
                                k.c.icon_muted
                            },
                        ),
                    )
                    .child(text(title).font(font_semibold(14.5)).color(k.c.text_base)),
            )
            .child(
                text(desc)
                    .font(font_regular(12.5))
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

    let custom_controls = row()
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
                    10 => 15,
                    15 => 24,
                    24 => 36,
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
                    5 => 10,
                    10 => 15,
                    15 => 25,
                    25 => 40,
                    _ => 5,
                };
                s.test.selected_preset = TestPreset::Custom;
            },
        ));

    let can_start = match s.test.selected_preset {
        TestPreset::ApmStyle => has_sandia,
        TestPreset::MarsSprint => has_mars,
        TestPreset::SpatialSprint => has_rot,
        _ => s.items.iter().any(|i| i.supports_timed_test()),
    };

    col()
        .key("test-setup")
        .w_full()
        .h_full()
        .min_h(0.0)
        .padding(22.0)
        .gap(12.0)
        .scroll(ScrollSpec::default())
        .child(
            text("Timed Cognitive Batteries & Exam Simulation")
                .font(font_bold(20.0))
                .color(k.c.text_base),
        )
        .child(
            text("Strict timed conditions with zero hints until submission, followed by a human-normed benchmark and item-by-item visual review.")
                .font(font_regular(13.5))
                .color(k.c.text_muted)
                .wrap(),
        )
        .child(
            row()
                .w_full()
                .gap(12.0)
                .child(preset_card(
                    TestPreset::CognitiveDecathlon,
                    "Cognitive Decathlon (12 items · 15:00)",
                    "Cross-domain battery mixing Matrices, 3D Mental Rotation, RAT Word Insight, and Logic/Bayesian traps.",
                    None,
                ))
                .child(preset_card(
                    TestPreset::LogicBattery,
                    "Rationality & Logic Battery (12 items · 12:00)",
                    "6 CCOBRA human-normed syllogisms + 6 CRT, numeracy, and Bayesian base-rate traps.",
                    None,
                )),
        )
        .child(
            row()
                .w_full()
                .gap(12.0)
                .child(preset_card(
                    TestPreset::RatChallenge,
                    "RAT Insight Challenge (15 items · 05:00)",
                    "15 Bowden & Jung-Beeman 3-word Compound Remote Associates ordered easy to hard.",
                    None,
                ))
                .child(preset_card(
                    TestPreset::SpatialSprint,
                    "3D Spatial Rotation Sprint (24 items · 05:00)",
                    "Fast Shepard-Metzler 3D rotation challenge across 0°–150° disparities (requires 3D Rotation bank).",
                    None,
                )),
        )
        .child(
            row()
                .w_full()
                .gap(12.0)
                .child(preset_card(
                    TestPreset::ApmStyle,
                    "APM-Style Matrix Exam (36 items · 40:00)",
                    "Mirrors Raven's APM Set II using 36 Sandia matrices (requires Sandia bank).",
                    None,
                ))
                .child(preset_card(
                    TestPreset::MarsSprint,
                    "MaRs-IB Standard Sprint (80 items · 08:00)",
                    "Published Chierchia et al. (2019) 8-minute matrix sprint (requires MaRs-IB bank).",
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
                    "12-item progressive benchmark across your selected bank.",
                    None,
                ))
                .child(preset_card(
                    TestPreset::Custom,
                    "Custom Exam",
                    "Configure bank, item count, and timer duration.",
                    Some(custom_controls),
                )),
        )
        .child(
            row().child(
                Button::new("Start Timed Session")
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

    let answered = active
        .item_indices
        .iter()
        .enumerate()
        .filter(|&(i, &item_idx)| {
            let txt = if i == active.current_idx
                && matches!(
                    s.items[item_idx].payload,
                    QuestionPayload::WordInsight { .. }
                ) {
                active.word_edit.text.as_str()
            } else {
                active.text_answers[i].as_str()
            };
            AppState::is_test_item_answered(&s.items[item_idx], active.answers[i], txt)
        })
        .count();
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
                text(format!("{} unanswered!", total.saturating_sub(answered)))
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
                    let has_unanswered = if let TestPhase::Running(a) = &s.test.phase {
                        a.item_indices.iter().enumerate().any(|(i, &item_idx)| {
                            let txt = if i == a.current_idx
                                && matches!(
                                    s.items[item_idx].payload,
                                    QuestionPayload::WordInsight { .. }
                                ) {
                                a.word_edit.text.as_str()
                            } else {
                                a.text_answers[i].as_str()
                            };
                            !AppState::is_test_item_answered(&s.items[item_idx], a.answers[i], txt)
                        })
                    } else {
                        false
                    };
                    if has_unanswered {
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

    let mut main_col = col()
        .key("test-running-main")
        .grow(1.0)
        .min_w(0.0)
        .h_full()
        .min_h(0.0)
        .padding(18.0)
        .gap(12.0)
        .scroll(ScrollSpec::default())
        .child(
            row()
                .gap(8.0)
                .center_y()
                .child(icon(domain_icon(item.domain), 16.0).color(k.c.icon_accent))
                .child(
                    text(format!("{} · {}", item.domain.label(), item.display_code))
                        .font(font_semibold(14.0))
                        .color(k.c.text_muted),
                ),
        );

    match &item.payload {
        QuestionPayload::Matrix {
            matrix_image,
            choices,
            correct_index,
        } => {
            main_col = main_col
                .child(matrix_view(&s.textures, matrix_image, 340.0, OverlayMode::None, k))
                .child(choice_grid_view(
                    &s.textures,
                    &item.id,
                    choices,
                    *correct_index,
                    active.answers[cur],
                    false,
                    false,
                    96.0,
                    AppState::test_pick,
                ));
        }
        QuestionPayload::MentalRotation {
            image_path,
            angle_deg,
            is_mirrored,
        } => {
            main_col = main_col.child(mental_rotation_view(
                &s.textures,
                image_path,
                *angle_deg,
                *is_mirrored,
                active.answers[cur],
                false,
                false,
                k,
                AppState::test_pick,
            ));
        }
        QuestionPayload::TextChoice {
            prompt,
            context_lines,
            choices,
            correct_index,
            ..
        } => {
            main_col = main_col.child(text_choice_view(
                &item.id,
                prompt,
                context_lines,
                choices,
                *correct_index,
                active.answers[cur],
                false,
                false,
                k,
                AppState::test_pick,
            ));
        }
        QuestionPayload::WordInsight { cues, .. } => {
            main_col = main_col.child(word_insight_view(
                cues,
                &active.word_edit,
                false,
                k,
                |s: &mut AppState| {
                    if let TestPhase::Running(a) = &mut s.test.phase {
                        &mut a.word_edit
                    } else {
                        &mut s.learn.word_edit
                    }
                },
                AppState::test_commit_word,
            ));
        }
        _ => {}
    }

    main_col = main_col.child(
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
            let it = &s.items[active.item_indices[idx]];
            let is_ans = AppState::is_test_item_answered(
                it,
                active.answers[idx],
                &active.text_answers[idx],
            );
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
    let mut rts = fin.item_elapsed_ms.clone();
    rts.sort_unstable();
    let median_s = if rts.is_empty() {
        0.0
    } else {
        rts[rts.len() / 2] as f64 / 1000.0
    };

    let mut by_rule: HashMap<String, (usize, usize, u64)> = HashMap::new();
    for (i, &item_idx) in fin.item_indices.iter().enumerate() {
        let it = &s.items[item_idx];
        let entry = by_rule.entry(it.rule_category.clone()).or_insert((0, 0, 0));
        entry.0 += 1;
        if fin.item_correct[i] {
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
        text("Skill Breakdown")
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
                .child(text(cat.clone()).font(font_medium(13.0)).color(k.c.text_base))
                .child(
                    text(format!("{} / {}  ({:.0}%)  |  {:.1}s avg", cor, tot, acc, avg))
                        .font(font_regular(12.5))
                        .color(k.c.text_muted),
                ),
        );
    }

    let mut strip = row().gap(6.0).flex_wrap();
    for i in 0..fin.item_indices.len() {
        let is_cur = i == fin.review_idx;
        let bg = if is_cur {
            Color::srgb(0x3b82f6)
        } else if fin.item_correct[i] {
            Color::srgb(0x16a34a)
        } else {
            Color::srgb(0xdc2626)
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
                    Button::new("Start Another Session")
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
        let mut left_rev = col().w(500.0).gap(10.0).child(
            text(format!(
                "Q{} · {} · Your RT: {:.1}s",
                fin.review_idx + 1,
                item.display_code,
                fin.item_elapsed_ms[fin.review_idx] as f64 / 1000.0
            ))
            .font(font_semibold(14.0))
            .color(k.c.text_base),
        );

        match &item.payload {
            QuestionPayload::Matrix {
                matrix_image,
                choices,
                correct_index,
            } => {
                left_rev = left_rev
                    .child(matrix_view(&s.textures, matrix_image, 300.0, fin.review_overlay, k))
                    .child(choice_grid_view::<AppState>(
                        &s.textures,
                        &item.id,
                        choices,
                        *correct_index,
                        sel,
                        true,
                        true,
                        84.0,
                        |_, _| {},
                    ));
            }
            QuestionPayload::MentalRotation {
                image_path,
                angle_deg,
                is_mirrored,
            } => {
                left_rev = left_rev.child(mental_rotation_view::<AppState>(
                    &s.textures,
                    image_path,
                    *angle_deg,
                    *is_mirrored,
                    sel,
                    true,
                    true,
                    k,
                    |_, _| {},
                ));
            }
            QuestionPayload::TextChoice {
                prompt,
                context_lines,
                choices,
                correct_index,
                ..
            } => {
                left_rev = left_rev.child(text_choice_view::<AppState>(
                    &item.id,
                    prompt,
                    context_lines,
                    choices,
                    *correct_index,
                    sel,
                    true,
                    true,
                    k,
                    |_, _| {},
                ));
            }
            QuestionPayload::WordInsight { cues, .. } => {
                let typed = fin
                    .text_answers
                    .get(fin.review_idx)
                    .cloned()
                    .unwrap_or_default();
                left_rev = left_rev.child(
                    card_frame(k)
                        .child(
                            text(format!(
                                "Cues: {} / {} / {}",
                                cues[0].to_uppercase(),
                                cues[1].to_uppercase(),
                                cues[2].to_uppercase()
                            ))
                            .font(font_bold(15.0))
                            .color(k.c.text_base),
                        )
                        .child(
                            text(format!(
                                "Your answer: {}",
                                if typed.is_empty() { "(blank)" } else { &typed }
                            ))
                            .font(font_medium(13.0))
                            .color(k.c.text_muted),
                        ),
                );
            }
            _ => {}
        }

        let diff_ref = fin
            .cached_diff
            .as_ref()
            .filter(|(id, _, _)| id == &item.id)
            .map(|(_, _, d)| d);

        let review_split = row().w_full().gap(16.0).child(left_rev).child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .child(explanation_panel_view(
                    &s.textures,
                    item,
                    sel,
                    Some(fin.item_correct[fin.review_idx]),
                    Some(fin.item_elapsed_ms[fin.review_idx]),
                    diff_ref,
                    None,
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

    let mut dom_chips = row().gap(6.0).flex_wrap().center_y().child(chip_btn(
        "All Domains".into(),
        &icons::SPARKLES,
        s.analytics_domain.is_none(),
        k,
        |s: &mut AppState| {
            s.analytics_domain = None;
            s.refresh_analytics();
        },
    ));
    for &dom in CognitiveDomain::all() {
        dom_chips = dom_chips.child(chip_btn(
            dom.short_label().into(),
            domain_icon(dom),
            s.analytics_domain == Some(dom),
            k,
            move |s: &mut AppState| {
                s.analytics_domain = Some(dom);
                s.refresh_analytics();
            },
        ));
    }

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

    let mut domain_cards = row().w_full().gap(10.0).flex_wrap();
    for &dom in CognitiveDomain::all() {
        let ds = s.domain_stats.iter().find(|d| d.domain == dom.id());
        let (attempts, pct, avg_s, mastered) = match ds {
            Some(d) => (d.attempts, d.accuracy() * 100.0, d.avg_ms / 1000.0, d.unique_mastered),
            None => (0, 0.0, 0.0, 0),
        };
        domain_cards = domain_cards.child(
            card_frame(k)
                .w(192.0)
                .child(
                    row()
                        .gap(6.0)
                        .center_y()
                        .child(icon(domain_icon(dom), 15.0).color(k.c.icon_accent))
                        .child(
                            text(dom.short_label())
                                .font(font_semibold(13.5))
                                .color(k.c.text_base),
                        ),
                )
                .child(
                    text(if attempts > 0 {
                        format!("{:.0}%", pct)
                    } else {
                        "--".into()
                    })
                    .font(font_bold(20.0))
                    .color(k.c.text_base),
                )
                .child(
                    text(format!("{} tries · {} mastered · {:.1}s", attempts, mastered, avg_s))
                        .font(font_regular(11.5))
                        .color(k.c.text_muted),
                )
                .child(
                    Button::new("Drill")
                        .icon(&icons::TARGET)
                        .control_size(ControlSize::Small)
                        .on_press(move |s: &mut AppState| s.jump_to_drill_domain(dom))
                        .build(k),
                ),
        );
    }

    let mut rule_bars = card_frame(k).w_full().child(
        row()
            .gap(8.0)
            .center_y()
            .child(icon(&icons::CHART, 16.0).color(k.c.icon_accent))
            .child(
                text("Accuracy & Speed by Skill Category (Weakest First)")
                    .font(font_semibold(14.5))
                    .color(k.c.text_base),
            ),
    );

    if s.rule_stats.is_empty() {
        rule_bars = rule_bars.child(
            text("Complete items in Learn or Test Mode to populate skill mastery analytics.")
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
                            .w(230.0),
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
                text("Timed Session History vs. Human Norm Baseline")
                    .font(font_semibold(14.5))
                    .color(k.c.text_base),
            ),
    );

    if s.test_sessions.is_empty() {
        sessions_card = sessions_card.child(
            text("No completed timed sessions yet.")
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
                    text("Cross-Domain Cognitive Analytics")
                        .font(font_bold(20.0))
                        .color(k.c.text_base),
                )
                .child(header_actions),
        )
        .child(dom_chips)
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
        .child(domain_cards)
        .child(rule_bars)
        .child(sessions_card)
}

fn view_banks(s: &AppState, k: &Kit) -> El {
    let downloading = s.download_rx.is_some();
    let missing_dl_count = s
        .banks
        .iter()
        .filter(|b| b.downloadable && !b.installed)
        .count();

    let mut top_actions = row().gap(8.0).center_y();
    top_actions = top_actions
        .child(
            Button::new(if missing_dl_count > 0 {
                format!("Download All Missing Banks ({})", missing_dl_count)
            } else {
                "All Open-Science Banks Installed".into()
            })
            .icon(&icons::DOWNLOAD)
            .variant(ButtonVariant::Contrast)
            .disabled(downloading || missing_dl_count == 0)
            .on_press(|s: &mut AppState| {
                let (tx, rx) = mpsc::channel();
                s.download_rx = Some(rx);
                s.bank_status_msg = Some((
                    false,
                    "Starting 1-click download of all missing open-science banks...".into(),
                ));
                std::thread::spawn(move || banks::download_all_missing_banks(tx));
            })
            .build(k),
        )
        .child(
            Button::new("Reload From Disk")
                .icon(&icons::REFRESH)
                .control_size(ControlSize::Regular)
                .on_press(|s: &mut AppState| s.reload_banks())
                .build(k),
        );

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
                .child(top_actions),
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
                .child(
                    icon(if *is_err { &icons::X_MARK } else { &icons::CHECK }, 15.0).color(st.fg),
                )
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
                        text("App Icon")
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
                row()
                    .gap(8.0)
                    .center_y()
                    .child(icon(domain_icon(bank.domain), 15.0).color(k.c.icon_accent))
                    .child(
                        text(bank.name.clone())
                            .font(font_semibold(14.5))
                            .color(k.c.text_base),
                    ),
            );

        let badge_text = if bank.built_in {
            format!("Built-in Ready · {} items", bank.item_count)
        } else if bank.installed {
            format!("Installed · {} items", bank.item_count)
        } else {
            format!("Not Installed ({})", bank.size_hint)
        };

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
                    text(badge_text)
                        .font(font_semibold(12.0))
                        .color(if bank.installed {
                            k.c.success.fg
                        } else {
                            k.c.warning.fg
                        }),
                ),
        );

        match bank.id.as_str() {
            "arc_agi" => {
                let lbl = if bank.installed {
                    "Re-download ARC-AGI"
                } else {
                    "Download ARC-AGI (~1.5 MB)"
                };
                right = right.child(
                    Button::new(lbl)
                        .icon(&icons::DOWNLOAD)
                        .disabled(downloading)
                        .on_press(|s: &mut AppState| {
                            let (tx, rx) = mpsc::channel();
                            s.download_rx = Some(rx);
                            s.bank_status_msg = Some((false, "Starting ARC-AGI download...".into()));
                            std::thread::spawn(move || banks::download_arc_agi_bank(tx));
                        })
                        .build(k),
                );
            }
            "mental_rotation" => {
                let lbl = if bank.installed {
                    "Re-download 3D Rotation"
                } else {
                    "Download 3D Rotation (~30 MB)"
                };
                right = right.child(
                    Button::new(lbl)
                        .icon(&icons::DOWNLOAD)
                        .disabled(downloading)
                        .on_press(|s: &mut AppState| {
                            let (tx, rx) = mpsc::channel();
                            s.download_rx = Some(rx);
                            s.bank_status_msg = Some((
                                false,
                                "Starting Ganis & Kievit 3D Mental Rotation download...".into(),
                            ));
                            std::thread::spawn(move || banks::download_mental_rotation_bank(tx));
                        })
                        .build(k),
                );
            }
            "sandia" => {
                let lbl = if bank.installed {
                    "Re-download Sandia"
                } else {
                    "Download Sandia (~11.5 MB)"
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
            }
            "mars_ib" => {
                let lbl = if bank.installed {
                    "Re-download MaRs-IB"
                } else {
                    "Download MaRs-IB (~15 MB)"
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
            _ => {}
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
                text(format!("Domain: {}  |  License: {}", bank.domain.label(), bank.license))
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
            text("If you hold local ICAR files, ARC-AGI zips, or custom JSON+image packs, import them below:")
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
