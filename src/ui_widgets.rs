use crate::domain_widgets::{arc_grid_readonly, bayes_tree_view, euler_diagram_view};
use crate::icons;
use crate::model::{ChoiceSource, QuestionItem, QuestionPayload};
use crate::textures::TextureCache;
use crate::visual_diff::VisualComparison;
use rune::{col, el, icon, row, text, Color, Cursor, El, Icon, SurfaceFit, TextStyle};
use rune_kit::Kit;
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverlayMode {
    None,
    Rows,
    Columns,
    MainDiagonal,
    AntiDiagonal,
    Outward,
}

impl OverlayMode {
    pub fn all() -> &'static [OverlayMode] {
        &[
            OverlayMode::None,
            OverlayMode::Rows,
            OverlayMode::Columns,
            OverlayMode::MainDiagonal,
            OverlayMode::AntiDiagonal,
            OverlayMode::Outward,
        ]
    }

    pub fn label(self) -> &'static str {
        match self {
            OverlayMode::None => "Off",
            OverlayMode::Rows => "Rows",
            OverlayMode::Columns => "Cols",
            OverlayMode::MainDiagonal => "Main Diag",
            OverlayMode::AntiDiagonal => "Anti-Diag",
            OverlayMode::Outward => "Outward",
        }
    }

    pub fn icon(self) -> &'static Icon {
        match self {
            OverlayMode::None => &icons::SLASH,
            OverlayMode::Rows => &icons::ARROW_RIGHT,
            OverlayMode::Columns => &icons::ARROW_DOWN,
            OverlayMode::MainDiagonal => &icons::ARROW_DOWN_RIGHT,
            OverlayMode::AntiDiagonal => &icons::ARROW_UP_RIGHT,
            OverlayMode::Outward => &icons::COMPASS,
        }
    }

    pub fn suggested_for(item: &QuestionItem) -> OverlayMode {
        for tag in &item.rule_tags {
            if tag.contains("Main Diagonal") {
                return OverlayMode::MainDiagonal;
            }
            if tag.contains("Anti-Diagonal") {
                return OverlayMode::AntiDiagonal;
            }
            if tag.contains("Outward") {
                return OverlayMode::Outward;
            }
            if tag.contains("Vertical") {
                return OverlayMode::Columns;
            }
            if tag.contains("Horizontal") {
                return OverlayMode::Rows;
            }
        }
        OverlayMode::Rows
    }
}

pub fn font_regular(size: f32) -> TextStyle {
    TextStyle::new(size, 400.0)
}

pub fn font_medium(size: f32) -> TextStyle {
    TextStyle::new(size, 500.0)
}

pub fn font_semibold(size: f32) -> TextStyle {
    TextStyle::new(size, 600.0)
}

pub fn font_bold(size: f32) -> TextStyle {
    TextStyle::new(size, 700.0)
}

pub fn matrix_view(
    textures: &TextureCache,
    matrix_image: &Path,
    side: f32,
    overlay: OverlayMode,
    k: &Kit,
) -> El {
    let cw = side / 3.0;
    let ch = side / 3.0;

    let mut stage = el().size(side, side).radius(6.0);
    if let Some(px) = textures.get_matrix_pixels(matrix_image) {
        stage = stage.child(
            el().size(side, side)
                .absolute(0.0, 0.0)
                .pixels_fit(&px, SurfaceFit::Fit),
        );
    } else {
        stage = stage.center().child(
            text("Matrix image unavailable")
                .font(font_medium(13.0))
                .color(Color::srgb(0x475569)),
        );
    }

    stage = stage.child(
        el().size(cw - 6.0, ch - 6.0)
            .absolute(2.0 * cw + 3.0, 2.0 * ch + 3.0)
            .radius(6.0)
            .border(2.0, Color::srgba_u8(235, 130, 20, 185))
            .center()
            .child(
                text("?")
                    .font(font_bold(24.0))
                    .color(Color::srgba_u8(210, 110, 15, 165)),
            ),
    );

    match overlay {
        OverlayMode::None => {}
        OverlayMode::Rows => {
            let fills = [
                Color::srgba_u8(52, 120, 246, 36),
                Color::srgba_u8(16, 175, 145, 36),
                Color::srgba_u8(245, 158, 11, 48),
            ];
            let borders = [
                Color::srgba_u8(52, 120, 246, 180),
                Color::srgba_u8(16, 175, 145, 180),
                Color::srgba_u8(230, 125, 10, 220),
            ];
            for r in 0..3 {
                stage = stage.child(
                    el().size(side - 4.0, ch - 4.0)
                        .absolute(2.0, r as f32 * ch + 2.0)
                        .radius(6.0)
                        .fill(fills[r])
                        .border(2.0, borders[r])
                        .padding(4.0)
                        .child(
                            text(format!("R{}", r + 1))
                                .font(font_bold(11.0))
                                .color(borders[r]),
                        ),
                );
            }
        }
        OverlayMode::Columns => {
            let fills = [
                Color::srgba_u8(52, 120, 246, 36),
                Color::srgba_u8(16, 175, 145, 36),
                Color::srgba_u8(245, 158, 11, 48),
            ];
            let borders = [
                Color::srgba_u8(52, 120, 246, 180),
                Color::srgba_u8(16, 175, 145, 180),
                Color::srgba_u8(230, 125, 10, 220),
            ];
            for c in 0..3 {
                stage = stage.child(
                    el().size(cw - 4.0, side - 4.0)
                        .absolute(c as f32 * cw + 2.0, 2.0)
                        .radius(6.0)
                        .fill(fills[c])
                        .border(2.0, borders[c])
                        .padding(4.0)
                        .child(
                            text(format!("C{}", c + 1))
                                .font(font_bold(11.0))
                                .color(borders[c]),
                        ),
                );
            }
        }
        OverlayMode::MainDiagonal => {
            let groups = [
                (
                    [(0usize, 0usize), (1, 1), (2, 2)],
                    Color::srgba_u8(245, 140, 11, 64),
                    Color::srgb(0xdc7300),
                ),
                (
                    [(0, 1), (1, 2), (2, 0)],
                    Color::srgba_u8(52, 120, 246, 40),
                    Color::srgb(0x2869e1),
                ),
                (
                    [(1, 0), (2, 1), (0, 2)],
                    Color::srgba_u8(16, 175, 145, 40),
                    Color::srgb(0x0a9178),
                ),
            ];
            for (cells, fill, border) in groups {
                for (r, c) in cells {
                    stage = stage.child(
                        el().size(cw - 6.0, ch - 6.0)
                            .absolute(c as f32 * cw + 3.0, r as f32 * ch + 3.0)
                            .radius(6.0)
                            .fill(fill)
                            .border(2.0, border),
                    );
                }
            }
        }
        OverlayMode::AntiDiagonal => {
            let groups = [
                (
                    [(0usize, 1usize), (1, 0), (2, 2)],
                    Color::srgba_u8(245, 140, 11, 64),
                    Color::srgb(0xdc7300),
                ),
                (
                    [(0, 2), (1, 1), (2, 0)],
                    Color::srgba_u8(52, 120, 246, 40),
                    Color::srgb(0x2869e1),
                ),
                (
                    [(0, 0), (1, 2), (2, 1)],
                    Color::srgba_u8(16, 175, 145, 40),
                    Color::srgb(0x0a9178),
                ),
            ];
            for (cells, fill, border) in groups {
                for (r, c) in cells {
                    stage = stage.child(
                        el().size(cw - 6.0, ch - 6.0)
                            .absolute(c as f32 * cw + 3.0, r as f32 * ch + 3.0)
                            .radius(6.0)
                            .fill(fill)
                            .border(2.0, border),
                    );
                }
            }
        }
        OverlayMode::Outward => {
            let step_colors = [
                Color::srgba_u8(59, 130, 246, 46),
                Color::srgba_u8(16, 185, 129, 46),
                Color::srgba_u8(234, 179, 8, 52),
                Color::srgba_u8(249, 115, 22, 56),
                Color::srgba_u8(239, 68, 68, 66),
            ];
            for r in 0..3 {
                for c in 0..3 {
                    let d = r + c;
                    stage = stage.child(
                        el().size(cw - 6.0, ch - 6.0)
                            .absolute(c as f32 * cw + 3.0, r as f32 * ch + 3.0)
                            .radius(6.0)
                            .fill(step_colors[d])
                            .padding(4.0)
                            .child(
                                text(format!("S{}", d + 1))
                                    .font(font_bold(10.5))
                                    .color(Color::srgb(0x1e293b)),
                            ),
                    );
                }
            }
        }
    }

    el().size(side + 20.0, side + 20.0)
        .padding(10.0)
        .radius(12.0)
        .fill(Color::WHITE)
        .border(1.5, k.c.border_strong)
        .child(stage)
}

#[allow(clippy::too_many_arguments)]
pub fn choice_grid_view<S: 'static>(
    textures: &TextureCache,
    item_id: &str,
    choices: &[ChoiceSource],
    correct_index: usize,
    selected: Option<usize>,
    reveal: bool,
    disabled: bool,
    tile_size: f32,
    on_pick: fn(&mut S, usize),
) -> El {
    let mut grid = col().gap(10.0);
    let cols = 4usize;
    let rows_needed = choices.len().div_ceil(cols);

    for r in 0..rows_needed {
        let mut r_el = row().gap(10.0);
        for c in 0..cols {
            let idx = r * cols + c;
            if idx >= choices.len() {
                break;
            }
            let is_selected = selected == Some(idx);
            let is_correct = idx == correct_index;

            let (border_color, border_w, badge_bg) = if reveal {
                if is_correct {
                    (Color::srgb(0x16a34a), 3.0, Color::srgb(0x16a34a))
                } else if is_selected {
                    (Color::srgb(0xdc2626), 3.0, Color::srgb(0xdc2626))
                } else {
                    (Color::srgb(0x94a3b8), 1.2, Color::srgb(0x64748b))
                }
            } else if is_selected {
                (Color::srgb(0x3b82f6), 3.0, Color::srgb(0x3b82f6))
            } else {
                (Color::srgb(0x94a3b8), 1.5, Color::srgb(0x475569))
            };

            let mut badge_bar = row()
                .w(tile_size)
                .h(18.0)
                .justify_between()
                .center_y()
                .child(
                    el().size(20.0, 18.0)
                        .radius(4.0)
                        .fill(badge_bg)
                        .center()
                        .child(
                            text(format!("{}", idx + 1))
                                .font(font_bold(11.0))
                                .color(Color::WHITE),
                        ),
                );

            if reveal && (is_correct || is_selected) {
                let mark_icon = if is_correct {
                    &icons::CHECK
                } else {
                    &icons::X_MARK
                };
                badge_bar = badge_bar.child(
                    el().size(20.0, 18.0)
                        .radius(4.0)
                        .fill(badge_bg)
                        .center()
                        .child(icon(mark_icon, 11.0).color(Color::WHITE)),
                );
            }

            let mut tile_img = el().size(tile_size, tile_size).radius(4.0);
            if let Some(px) = textures.get_choice_pixels(item_id, idx, &choices[idx]) {
                tile_img = tile_img.pixels_fit(&px, SurfaceFit::Fit);
            }

            let mut card = col()
                .key(format!("choice-{}-{}", item_id, idx))
                .padding(6.0)
                .gap(4.0)
                .radius(10.0)
                .fill(Color::WHITE)
                .border(border_w, border_color)
                .child(badge_bar)
                .child(tile_img);

            if !disabled {
                card = card
                    .cursor(Cursor::Pointer)
                    .hover(Color::srgb(0xf1f5f9))
                    .press(Color::srgb(0xe2e8f0))
                    .on_press(move |s: &mut S| on_pick(s, idx));
            }
            r_el = r_el.child(card);
        }
        grid = grid.child(r_el);
    }

    grid
}

#[allow(clippy::too_many_arguments)]
pub fn explanation_panel_view(
    textures: &TextureCache,
    item: &QuestionItem,
    selected_idx: Option<usize>,
    solved_correct: Option<bool>,
    user_rt_ms: Option<u64>,
    visual_diff: Option<&VisualComparison>,
    user_arc_grid: Option<&[Vec<u8>]>,
    k: &Kit,
) -> El {
    let mut root = col().w_full().gap(10.0);

    let outcome_correct = match solved_correct {
        Some(v) => Some(v),
        None => match (selected_idx, item.correct_choice_index()) {
            (Some(sel), Some(cor)) => Some(sel == cor),
            _ => None,
        },
    };

    let (banner_bg, banner_border, banner_fg, banner_icon, banner_title) = match outcome_correct {
        Some(true) => (
            k.c.success.bg,
            k.c.success.border,
            k.c.success.fg,
            &icons::CHECK,
            "Correct! Great reasoning.".to_string(),
        ),
        Some(false) => {
            let msg = match (selected_idx, item.correct_choice_index()) {
                (Some(sel), Some(cor)) => format!(
                    "Incorrect — You picked #{}, correct answer is #{}.",
                    sel + 1,
                    cor + 1
                ),
                _ => "Not quite — inspect the exact solution and breakdown below.".to_string(),
            };
            (
                k.c.danger.bg,
                k.c.danger.border,
                k.c.danger.fg,
                &icons::X_MARK,
                msg,
            )
        }
        None => {
            let msg = match item.correct_choice_index() {
                Some(cor) => format!("Solution Revealed — Correct Answer is #{}.", cor + 1),
                None => "Solution Revealed — Inspect the full breakdown below.".to_string(),
            };
            (
                k.c.info.bg,
                k.c.info.border,
                k.c.info.fg,
                &icons::EYE,
                msg,
            )
        }
    };

    let mut meta_parts = vec![
        format!("Domain: {}", item.domain.label()),
        format!("Category: {}", item.rule_category),
    ];
    if let Some(ms) = user_rt_ms {
        let user_s = ms as f64 / 1000.0;
        let delta_s = item
            .norm_rt_ms
            .map(|n_ms| {
                let d = user_s - (n_ms as f64 / 1000.0);
                if d <= 0.0 {
                    format!(" ({:.1}s faster)", -d)
                } else {
                    format!(" (+{:.1}s slower)", d)
                }
            })
            .unwrap_or_default();
        meta_parts.push(format!("Your RT: {:.1}s{}", user_s, delta_s));
    }
    if let Some(acc) = item.norm_accuracy {
        let rt_s = item
            .norm_rt_ms
            .map(|ms| format!(" | {:.1}s median RT", ms / 1000.0))
            .unwrap_or_default();
        meta_parts.push(format!("Human Norm: {:.0}%{}", acc * 100.0, rt_s));
    }

    let banner = col()
        .w_full()
        .padding(12.0)
        .gap(6.0)
        .radius(10.0)
        .fill(banner_bg)
        .border(1.2, banner_border)
        .child(
            row()
                .gap(8.0)
                .center_y()
                .child(icon(banner_icon, 16.0).color(banner_fg))
                .child(
                    text(banner_title)
                        .font(font_semibold(14.5))
                        .color(banner_fg)
                        .wrap()
                        .shrink(),
                ),
        )
        .child(
            text(meta_parts.join("   |   "))
                .font(font_regular(12.0))
                .color(k.c.text_muted)
                .wrap(),
        );
    root = root.child(banner);

    match &item.payload {
        QuestionPayload::Matrix {
            choices,
            correct_index,
            ..
        } => {
            if let Some(sel) = selected_idx {
                if sel != *correct_index && sel < choices.len() {
                    let mut cmp = col()
                        .w_full()
                        .padding(12.0)
                        .gap(8.0)
                        .radius(10.0)
                        .fill(k.c.layer_01)
                        .border(1.0, k.c.border_base)
                        .child(
                            row()
                                .gap(6.0)
                                .center_y()
                                .child(icon(&icons::LAYERS, 15.0).color(k.c.icon_accent))
                                .child(
                                    text("Why Your Choice Differed (Side-by-Side)")
                                        .font(font_semibold(14.0))
                                        .color(k.c.text_base),
                                ),
                        );

                    let mut thumbs = row().gap(18.0).center_y();
                    let sel_box = col()
                        .gap(4.0)
                        .child(
                            text(format!("Your Pick (#{})", sel + 1))
                                .font(font_semibold(12.5))
                                .color(k.c.danger.fg),
                        )
                        .child({
                            let mut tile = el()
                                .padding(6.0)
                                .radius(8.0)
                                .fill(Color::WHITE)
                                .border(2.0, Color::srgb(0xdc2626));
                            if let Some(px) =
                                textures.get_choice_pixels(&item.id, sel, &choices[sel])
                            {
                                tile = tile
                                    .child(el().size(92.0, 92.0).pixels_fit(&px, SurfaceFit::Fit));
                            }
                            tile
                        });

                    let cor_box = col()
                        .gap(4.0)
                        .child(
                            text(format!("Correct Answer (#{})", correct_index + 1))
                                .font(font_semibold(12.5))
                                .color(k.c.success.fg),
                        )
                        .child({
                            let mut tile = el()
                                .padding(6.0)
                                .radius(8.0)
                                .fill(Color::WHITE)
                                .border(2.0, Color::srgb(0x16a34a));
                            if let Some(px) = textures.get_choice_pixels(
                                &item.id,
                                *correct_index,
                                &choices[*correct_index],
                            ) {
                                tile = tile
                                    .child(el().size(92.0, 92.0).pixels_fit(&px, SurfaceFit::Fit));
                            }
                            tile
                        });

                    thumbs = thumbs.child(sel_box).child(cor_box);
                    cmp = cmp.child(thumbs);

                    if let Some(diff) = visual_diff {
                        if !diff.matched_dimensions.is_empty() {
                            cmp = cmp.child(
                                text(format!("Matched: {}", diff.matched_dimensions.join(", ")))
                                    .font(font_medium(12.5))
                                    .color(k.c.success.fg)
                                    .wrap(),
                            );
                        }
                        if !diff.differed_dimensions.is_empty() {
                            cmp = cmp.child(
                                text(format!("Diverged: {}", diff.differed_dimensions.join(", ")))
                                    .font(font_semibold(12.5))
                                    .color(k.c.danger.fg)
                                    .wrap(),
                            );
                        }
                        for b in &diff.detail_bullets {
                            cmp = cmp.child(
                                text(format!("- {}", b))
                                    .font(font_regular(12.5))
                                    .color(k.c.text_base)
                                    .wrap(),
                            );
                        }
                    }

                    if let Some(Some(dnote)) = item.explanation.distractor_notes.get(sel) {
                        cmp = cmp.child(
                            text(format!("Dataset note: {}", dnote))
                                .font(font_regular(12.0))
                                .color(k.c.text_muted)
                                .wrap(),
                        );
                    }

                    root = root.child(cmp);
                }
            }
        }
        QuestionPayload::TextChoice {
            euler,
            bayes,
            intuitive_trap_index,
            trap_label,
            ..
        } => {
            if let (Some(sel), Some(trap_idx), Some(label)) =
                (selected_idx, intuitive_trap_index, trap_label)
            {
                if sel == *trap_idx {
                    root = root.child(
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
                                    .child(icon(&icons::ZAP, 15.0).color(k.c.warning.fg))
                                    .child(
                                        text("Cognitive Trap Triggered!")
                                            .font(font_semibold(13.5))
                                            .color(k.c.warning.fg),
                                    ),
                            )
                            .child(
                                text(label.clone())
                                    .font(font_regular(12.5))
                                    .color(k.c.text_base)
                                    .wrap(),
                            ),
                    );
                }
            }
            if let Some(diag) = euler {
                root = root.child(euler_diagram_view(diag, k));
            }
            if let Some(tree) = bayes {
                root = root.child(bayes_tree_view(tree, k));
            }
        }
        QuestionPayload::WordInsight {
            accepted_answers,
            compounds,
            ..
        } => {
            let answer_upper = accepted_answers
                .first()
                .map(|s| s.to_uppercase())
                .unwrap_or_default();
            let mut pills = row().gap(8.0).flex_wrap();
            for c in compounds {
                pills = pills.child(
                    el().px(10.0)
                        .py(6.0)
                        .radius(8.0)
                        .fill(k.c.success.bg)
                        .border(1.0, k.c.success.border)
                        .child(
                            text(c.clone())
                                .font(font_semibold(13.0))
                                .color(k.c.success.fg),
                        ),
                );
            }
            root = root.child(
                col()
                    .w_full()
                    .padding(12.0)
                    .gap(8.0)
                    .radius(10.0)
                    .fill(k.c.layer_01)
                    .border(1.0, k.c.border_base)
                    .child(
                        text(format!("Aha! Linking Word: {}", answer_upper))
                            .font(font_bold(15.0))
                            .color(k.c.text_base),
                    )
                    .child(pills),
            );
        }
        QuestionPayload::ArcGrid {
            expected_output, ..
        } => {
            let mut side_by_side = row().gap(16.0).flex_wrap().center_y();
            if let Some(ug) = user_arc_grid {
                side_by_side = side_by_side.child(
                    col()
                        .gap(6.0)
                        .child(
                            text("Your Painted Grid (red border = mismatch)")
                                .font(font_semibold(12.5))
                                .color(k.c.text_muted),
                        )
                        .child(arc_grid_readonly(ug, Some(expected_output), 165.0, k)),
                );
            }
            side_by_side = side_by_side.child(
                col()
                    .gap(6.0)
                    .child(
                        text(format!(
                            "Expected Target ({}×{})",
                            expected_output.len(),
                            expected_output.first().map(|r| r.len()).unwrap_or(0)
                        ))
                        .font(font_semibold(12.5))
                        .color(k.c.success.fg),
                    )
                    .child(arc_grid_readonly(expected_output, None, 165.0, k)),
            );
            root = root.child(
                col()
                    .w_full()
                    .padding(12.0)
                    .gap(8.0)
                    .radius(10.0)
                    .fill(k.c.layer_01)
                    .border(1.0, k.c.border_base)
                    .child(
                        text("ARC-AGI Solution Comparison")
                            .font(font_semibold(14.0))
                            .color(k.c.text_base),
                    )
                    .child(side_by_side),
            );
        }
        _ => {}
    }

    let mut breakdown = col()
        .w_full()
        .padding(12.0)
        .gap(7.0)
        .radius(10.0)
        .fill(k.c.layer_01)
        .border(1.0, k.c.border_base)
        .child(
            row()
                .gap(6.0)
                .center_y()
                .child(icon(&icons::BOOK, 15.0).color(k.c.icon_accent))
                .child(
                    text("Rule & Mental-Model Breakdown")
                        .font(font_semibold(14.0))
                        .color(k.c.text_base),
                ),
        )
        .child(
            text(item.explanation.summary.clone())
                .font(font_regular(13.0))
                .color(k.c.text_base)
                .wrap(),
        );

    for bullet in &item.explanation.rule_bullets {
        breakdown = breakdown.child(
            text(format!("- {}", bullet))
                .font(font_regular(12.5))
                .color(k.c.text_base)
                .wrap(),
        );
    }

    let mut tag_row = row().gap(6.0).flex_wrap();
    for tag in &item.rule_tags {
        tag_row = tag_row.child(
            el().px(8.0)
                .py(3.0)
                .radius(6.0)
                .fill(k.c.layer_02)
                .border(1.0, k.c.border_muted)
                .child(
                    text(tag.clone())
                        .font(font_medium(11.5))
                        .color(k.c.text_muted),
                ),
        );
    }
    breakdown = breakdown
        .child(tag_row)
        .child(
            text(format!("Strategy Tip: {}", item.explanation.study_tip))
                .font(font_medium(12.5))
                .color(k.c.text_accent)
                .wrap(),
        )
        .child(
            text(format!("Source: {}", item.explanation.citation))
                .font(font_regular(11.0))
                .color(k.c.text_faint)
                .wrap(),
        );

    root = root.child(breakdown);
    root
}
