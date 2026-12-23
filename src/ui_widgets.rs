use crate::icons;
use crate::model::MatrixItem;
use crate::textures::TextureCache;
use crate::visual_diff::VisualComparison;
use rune::{Color, Cursor, El, Icon, SurfaceFit, TextStyle, col, el, icon, row, text};
use rune_kit::Kit;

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

    pub fn suggested_for(item: &MatrixItem) -> OverlayMode {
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
    item: &MatrixItem,
    side: f32,
    overlay: OverlayMode,
    k: &Kit,
) -> El {
    let cw = side / 3.0;
    let ch = side / 3.0;

    let mut stage = el().size(side, side).radius(6.0);
    if let Some(px) = textures.get_matrix_pixels(&item.matrix_image) {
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

pub fn choice_grid_view<S: 'static>(
    textures: &TextureCache,
    item: &MatrixItem,
    selected: Option<usize>,
    reveal: bool,
    disabled: bool,
    tile_size: f32,
    on_pick: fn(&mut S, usize),
) -> El {
    let mut grid = col().gap(10.0);
    let cols = 4usize;
    let rows_needed = item.choices.len().div_ceil(cols);

    for r in 0..rows_needed {
        let mut r_el = row().gap(10.0);
        for c in 0..cols {
            let idx = r * cols + c;
            if idx >= item.choices.len() {
                break;
            }
            let is_selected = selected == Some(idx);
            let is_correct = idx == item.correct_index;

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

            let mut tile_inner = el().size(tile_size, tile_size).radius(6.0);
            if let Some(px) = textures.get_choice_pixels(&item.id, idx, &item.choices[idx]) {
                tile_inner = tile_inner.child(
                    el().size(tile_size, tile_size)
                        .absolute(0.0, 0.0)
                        .pixels_fit(&px, SurfaceFit::Fit),
                );
            }

            tile_inner = tile_inner.child(
                el().size(22.0, 20.0)
                    .absolute(2.0, 2.0)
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
                tile_inner = tile_inner.child(
                    el().size(22.0, 20.0)
                        .absolute(tile_size - 24.0, 2.0)
                        .radius(4.0)
                        .fill(badge_bg)
                        .center()
                        .child(icon(mark_icon, 12.0).color(Color::WHITE)),
                );
            }

            let mut card = el()
                .key(format!("choice-{}-{}", item.id, idx))
                .padding(6.0)
                .radius(10.0)
                .fill(Color::WHITE)
                .border(border_w, border_color)
                .child(tile_inner);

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

pub fn explanation_panel_view(
    textures: &TextureCache,
    item: &MatrixItem,
    selected_idx: Option<usize>,
    user_rt_ms: Option<u64>,
    visual_diff: Option<&VisualComparison>,
    k: &Kit,
) -> El {
    let mut root = col().w_full().gap(10.0);

    let is_correct = selected_idx == Some(item.correct_index);
    let (banner_bg, banner_border, banner_fg, banner_icon, banner_title) = match selected_idx {
        Some(sel) if sel == item.correct_index => (
            k.c.success.bg,
            k.c.success.border,
            k.c.success.fg,
            &icons::CHECK,
            format!("Correct! Choice #{} satisfies every active rule.", sel + 1),
        ),
        Some(sel) => (
            k.c.danger.bg,
            k.c.danger.border,
            k.c.danger.fg,
            &icons::X_MARK,
            format!(
                "Incorrect — You picked #{}, correct answer is #{}.",
                sel + 1,
                item.correct_index + 1
            ),
        ),
        None => (
            k.c.info.bg,
            k.c.info.border,
            k.c.info.fg,
            &icons::EYE,
            format!("Solution Revealed — Correct Answer is #{}.", item.correct_index + 1),
        ),
    };

    let mut meta_parts = vec![format!("Category: {}", item.rule_category)];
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
    if let Some(d) = item.dimensionality {
        meta_parts.push(format!("Complexity: {}D", d));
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

    if let Some(sel) = selected_idx {
        if !is_correct && sel < item.choices.len() {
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
                    if let Some(px) = textures.get_choice_pixels(&item.id, sel, &item.choices[sel]) {
                        tile = tile.child(el().size(92.0, 92.0).pixels_fit(&px, SurfaceFit::Fit));
                    }
                    tile
                });

            let cor_box = col()
                .gap(4.0)
                .child(
                    text(format!("Correct Answer (#{})", item.correct_index + 1))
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
                        item.correct_index,
                        &item.choices[item.correct_index],
                    ) {
                        tile = tile.child(el().size(92.0, 92.0).pixels_fit(&px, SurfaceFit::Fit));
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
                    text("Rule Breakdown")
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
            text(format!("Exam Tip: {}", item.explanation.study_tip))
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
