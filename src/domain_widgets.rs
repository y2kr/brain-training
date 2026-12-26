use crate::icons;
use crate::model::{ArcExample, BayesTree, EulerCircle, EulerDiagram, TolSpec, WasonRuleSpec};
use crate::textures::TextureCache;
use crate::ui_widgets::{font_bold, font_medium, font_regular, font_semibold};
use rune::{col, el, icon, row, text, Color, Cursor, El, SurfaceFit, TextEdit};
use rune_kit::{Button, ButtonVariant, ControlSize, Kit, TextInput};
use std::path::Path;

pub fn arc_color(code: u8) -> Color {
    match code {
        0 => Color::srgb(0x0f172a),
        1 => Color::srgb(0x0074d9),
        2 => Color::srgb(0xff4136),
        3 => Color::srgb(0x2ecc40),
        4 => Color::srgb(0xffdc00),
        5 => Color::srgb(0xaaaaaa),
        6 => Color::srgb(0xf012be),
        7 => Color::srgb(0xff851b),
        8 => Color::srgb(0x7fdbff),
        9 => Color::srgb(0x870c25),
        _ => Color::srgb(0x334155),
    }
}

pub fn tol_ball_color(ball: u8) -> (Color, &'static str) {
    match ball {
        0 => (Color::srgb(0xef4444), "R"),
        1 => (Color::srgb(0x22c55e), "G"),
        2 => (Color::srgb(0x3b82f6), "B"),
        _ => (Color::srgb(0xf59e0b), "Y"),
    }
}

pub fn arc_grid_readonly(
    grid: &[Vec<u8>],
    compare_expected: Option<&[Vec<u8>]>,
    max_side: f32,
    k: &Kit,
) -> El {
    let rows = grid.len().max(1);
    let cols = grid.first().map(|r| r.len()).unwrap_or(1).max(1);
    let max_dim = rows.max(cols) as f32;
    let cell = ((max_side - 8.0) / max_dim).clamp(6.0, 26.0);

    let mut box_el = col()
        .padding(4.0)
        .gap(1.5)
        .radius(8.0)
        .fill(Color::srgb(0x1e293b))
        .border(1.0, k.c.border_strong);

    for (r, row_vals) in grid.iter().enumerate() {
        let mut r_el = row().gap(1.5);
        for (c, &val) in row_vals.iter().enumerate() {
            let mismatch = compare_expected.is_some_and(|exp| {
                exp.get(r)
                    .and_then(|er| er.get(c))
                    .map(|&ev| ev != val)
                    .unwrap_or(true)
            });
            let mut sq = el().size(cell, cell).radius(2.0).fill(arc_color(val));
            if mismatch {
                sq = sq.border(2.0, Color::srgb(0xef4444));
            }
            r_el = r_el.child(sq);
        }
        box_el = box_el.child(r_el);
    }
    box_el
}

#[allow(clippy::too_many_arguments)]
pub fn arc_painter_view<S: 'static>(
    item_id: &str,
    train_examples: &[ArcExample],
    test_input: &[Vec<u8>],
    user_grid: &[Vec<u8>],
    active_color: u8,
    revealed: bool,
    k: &Kit,
    on_paint_cell: fn(&mut S, usize, usize),
    on_pick_color: fn(&mut S, u8),
    on_resize: fn(&mut S, i32, i32),
    on_copy_input: fn(&mut S),
    on_undo: fn(&mut S),
    on_clear: fn(&mut S),
    on_submit: fn(&mut S),
) -> El {
    let mut ex_row = row().gap(12.0).flex_wrap().center_y();
    for (idx, ex) in train_examples.iter().take(4).enumerate() {
        let pair_card = col()
            .padding(8.0)
            .gap(6.0)
            .radius(8.0)
            .fill(k.c.layer_01)
            .border(1.0, k.c.border_base)
            .child(
                text(format!("Example {}", idx + 1))
                    .font(font_semibold(11.5))
                    .color(k.c.text_muted),
            )
            .child(
                row()
                    .gap(8.0)
                    .center_y()
                    .child(arc_grid_readonly(&ex.input, None, 108.0, k))
                    .child(icon(&icons::ARROW_RIGHT, 14.0).color(k.c.icon_muted))
                    .child(arc_grid_readonly(&ex.output, None, 108.0, k)),
            );
        ex_row = ex_row.child(pair_card);
    }

    let rows = user_grid.len().max(1);
    let cols = user_grid.first().map(|r| r.len()).unwrap_or(1).max(1);
    let max_dim = rows.max(cols) as f32;
    let cell = (230.0 / max_dim).clamp(12.0, 32.0);

    let mut painter = col()
        .padding(6.0)
        .gap(2.0)
        .radius(8.0)
        .fill(Color::srgb(0x1e293b))
        .border(1.5, k.c.border_focus);

    for (r, row_vals) in user_grid.iter().enumerate() {
        let mut r_el = row().gap(2.0);
        for (c, &val) in row_vals.iter().enumerate() {
            let mut sq = el()
                .key(format!("arc-{}-{}-{}", item_id, r, c))
                .size(cell, cell)
                .radius(2.5)
                .fill(arc_color(val))
                .border(0.7, Color::srgba_u8(255, 255, 255, 45));
            if !revealed {
                sq = sq
                    .cursor(Cursor::Pointer)
                    .on_press(move |s: &mut S| on_paint_cell(s, r, c));
            }
            r_el = r_el.child(sq);
        }
        painter = painter.child(r_el);
    }

    let mut palette = row().gap(5.0).flex_wrap().center_y();
    for c_idx in 0..10u8 {
        let selected = active_color == c_idx;
        palette = palette.child(
            el().key(format!("pal-{}", c_idx))
                .size(28.0, 28.0)
                .radius(6.0)
                .fill(arc_color(c_idx))
                .border(
                    if selected { 3.0 } else { 1.0 },
                    if selected {
                        Color::WHITE
                    } else {
                        k.c.border_strong
                    },
                )
                .center()
                .cursor(Cursor::Pointer)
                .on_press(move |s: &mut S| on_pick_color(s, c_idx))
                .child(
                    text(format!("{}", c_idx))
                        .font(font_bold(11.0))
                        .color(if matches!(c_idx, 4 | 5 | 8) {
                            Color::srgb(0x0f172a)
                        } else {
                            Color::WHITE
                        }),
                ),
        );
    }

    let tools = row()
        .gap(6.0)
        .flex_wrap()
        .center_y()
        .child(
            text(format!("Output {}×{}", rows, cols))
                .font(font_semibold(12.0))
                .color(k.c.text_muted),
        )
        .child(
            Button::new("R-")
                .control_size(ControlSize::Small)
                .disabled(revealed || rows <= 1)
                .on_press(move |s: &mut S| on_resize(s, -1, 0))
                .build(k),
        )
        .child(
            Button::new("R+")
                .control_size(ControlSize::Small)
                .disabled(revealed || rows >= 20)
                .on_press(move |s: &mut S| on_resize(s, 1, 0))
                .build(k),
        )
        .child(
            Button::new("C-")
                .control_size(ControlSize::Small)
                .disabled(revealed || cols <= 1)
                .on_press(move |s: &mut S| on_resize(s, 0, -1))
                .build(k),
        )
        .child(
            Button::new("C+")
                .control_size(ControlSize::Small)
                .disabled(revealed || cols >= 20)
                .on_press(move |s: &mut S| on_resize(s, 0, 1))
                .build(k),
        )
        .child(
            Button::new("Copy Input")
                .control_size(ControlSize::Small)
                .disabled(revealed)
                .on_press(move |s: &mut S| on_copy_input(s))
                .build(k),
        )
        .child(
            Button::new("Undo")
                .icon(&icons::ROTATE_CCW)
                .control_size(ControlSize::Small)
                .disabled(revealed)
                .on_press(move |s: &mut S| on_undo(s))
                .build(k),
        )
        .child(
            Button::new("Clear")
                .control_size(ControlSize::Small)
                .disabled(revealed)
                .on_press(move |s: &mut S| on_clear(s))
                .build(k),
        );

    let test_pair = row()
        .gap(14.0)
        .flex_wrap()
        .center_y()
        .child(
            col()
                .gap(6.0)
                .child(
                    text("Test Input")
                        .font(font_semibold(12.5))
                        .color(k.c.text_muted),
                )
                .child(arc_grid_readonly(test_input, None, 175.0, k)),
        )
        .child(icon(&icons::ARROW_RIGHT, 18.0).color(k.c.icon_accent))
        .child(
            col()
                .gap(6.0)
                .child(
                    text("Your Output (click cells to paint)")
                        .font(font_semibold(12.5))
                        .color(k.c.text_base),
                )
                .child(painter),
        );

    let mut root = col()
        .w_full()
        .gap(10.0)
        .child(
            text("Training Examples (discover the rule):")
                .font(font_semibold(13.0))
                .color(k.c.text_base),
        )
        .child(ex_row)
        .child(test_pair)
        .child(
            row()
                .gap(8.0)
                .center_y()
                .child(
                    text("Brush (keys 0-9):")
                        .font(font_medium(12.0))
                        .color(k.c.text_muted),
                )
                .child(palette),
        )
        .child(tools);

    if !revealed {
        root = root.child(
            row().child(
                Button::new("Check Painted Output")
                    .icon(&icons::CHECK)
                    .variant(ButtonVariant::Contrast)
                    .control_size(ControlSize::Large)
                    .on_press(move |s: &mut S| on_submit(s))
                    .build(k),
            ),
        );
    }

    root
}

#[allow(clippy::too_many_arguments)]
pub fn mental_rotation_view<S: 'static>(
    textures: &TextureCache,
    image_path: &Path,
    angle_deg: u16,
    is_mirrored: bool,
    selected: Option<usize>,
    reveal: bool,
    disabled: bool,
    k: &Kit,
    on_pick: fn(&mut S, usize),
) -> El {
    let mut img_box = el()
        .size(460.0, 260.0)
        .padding(10.0)
        .radius(12.0)
        .fill(Color::WHITE)
        .border(1.5, k.c.border_strong)
        .center();
    if let Some(px) = textures.get_matrix_pixels(image_path) {
        img_box = img_box.child(el().size(440.0, 240.0).pixels_fit(&px, SurfaceFit::Fit));
    } else {
        img_box = img_box.child(
            text("3D stimulus image unavailable")
                .font(font_medium(13.0))
                .color(Color::srgb(0x475569)),
        );
    }

    let correct_idx = if is_mirrored { 1 } else { 0 };
    let labels = [
        (0usize, "1 · Same (Rotated)", "Identical 3D object rotated in space"),
        (1usize, "2 · Mirrored (Different)", "Mirror-image chiral foil"),
    ];
    let mut btn_row = row().gap(12.0).w(460.0);
    for (idx, title, sub) in labels {
        let is_sel = selected == Some(idx);
        let is_cor = idx == correct_idx;
        let (bg, border) = if reveal {
            if is_cor {
                (k.c.success.bg, Color::srgb(0x16a34a))
            } else if is_sel {
                (k.c.danger.bg, Color::srgb(0xdc2626))
            } else {
                (k.c.layer_01, k.c.border_base)
            }
        } else if is_sel {
            (k.c.layer_02, Color::srgb(0x3b82f6))
        } else {
            (k.c.layer_01, k.c.border_base)
        };
        let mut card = col()
            .key(format!("mrot-opt-{}", idx))
            .grow(1.0)
            .padding(14.0)
            .gap(4.0)
            .radius(10.0)
            .fill(bg)
            .border(if is_sel || (reveal && is_cor) { 2.5 } else { 1.2 }, border)
            .child(text(title).font(font_bold(14.5)).color(k.c.text_base))
            .child(text(sub).font(font_regular(12.0)).color(k.c.text_muted));
        if !disabled {
            card = card
                .cursor(Cursor::Pointer)
                .on_press(move |s: &mut S| on_pick(s, idx));
        }
        btn_row = btn_row.child(card);
    }

    col()
        .gap(12.0)
        .child(
            text(format!(
                "Are these two 3D figures the SAME object rotated ({}° disparity), or MIRRORED?",
                angle_deg
            ))
            .font(font_semibold(13.5))
            .color(k.c.text_base)
            .wrap(),
        )
        .child(img_box)
        .child(btn_row)
}

pub fn word_insight_view<S: 'static>(
    cues: &[String; 3],
    input_edit: &TextEdit,
    revealed: bool,
    k: &Kit,
    on_edit: fn(&mut S) -> &mut TextEdit,
    on_submit: fn(&mut S),
) -> El {
    let mut cue_row = row().gap(12.0).flex_wrap();
    for cue in cues {
        cue_row = cue_row.child(
            el().px(22.0)
                .py(18.0)
                .radius(12.0)
                .fill(k.c.layer_02)
                .border(1.5, k.c.border_strong)
                .center()
                .child(
                    text(cue.to_uppercase())
                        .font(font_bold(20.0))
                        .color(k.c.text_base),
                ),
        );
    }

    let mut root = col()
        .w_full()
        .gap(14.0)
        .child(
            text("Find the single English word that forms a common compound or two-word phrase with ALL THREE words:")
                .font(font_medium(13.5))
                .color(k.c.text_muted)
                .wrap(),
        )
        .child(cue_row);

    if !revealed {
        root = root.child(
            row()
                .w_full()
                .gap(10.0)
                .center_y()
                .child(
                    TextInput::new(input_edit)
                        .placeholder("Type the connecting word...")
                        .on_edit(on_edit)
                        .build(k)
                        .grow(1.0),
                )
                .child(
                    Button::new("Submit")
                        .icon(&icons::CHECK)
                        .variant(ButtonVariant::Contrast)
                        .control_size(ControlSize::Large)
                        .on_press(move |s: &mut S| on_submit(s))
                        .build(k),
                ),
        );
    }

    root
}

#[allow(clippy::too_many_arguments)]
pub fn text_choice_view<S: 'static>(
    item_id: &str,
    prompt: &str,
    context_lines: &[String],
    choices: &[String],
    correct_index: usize,
    selected: Option<usize>,
    reveal: bool,
    disabled: bool,
    k: &Kit,
    on_pick: fn(&mut S, usize),
) -> El {
    let mut prompt_card = col()
        .w_full()
        .padding(14.0)
        .gap(8.0)
        .radius(10.0)
        .fill(k.c.layer_01)
        .border(1.2, k.c.border_strong);

    for (i, line) in context_lines.iter().enumerate() {
        prompt_card = prompt_card.child(
            el().w_full()
                .px(10.0)
                .py(7.0)
                .radius(6.0)
                .fill(k.c.layer_02)
                .child(
                    text(if context_lines.len() == 2 {
                        format!("Premise {}: {}", i + 1, line)
                    } else {
                        line.clone()
                    })
                    .font(font_semibold(14.0))
                    .color(k.c.text_base)
                    .wrap(),
                ),
        );
    }
    prompt_card = prompt_card.child(
        text(prompt.to_string())
            .font(font_medium(14.0))
            .color(k.c.text_base)
            .wrap(),
    );

    let mut opts = col().w_full().gap(8.0);
    for (idx, choice_text) in choices.iter().enumerate() {
        let is_sel = selected == Some(idx);
        let is_cor = idx == correct_index;
        let (bg, border, badge_bg) = if reveal {
            if is_cor {
                (k.c.success.bg, Color::srgb(0x16a34a), Color::srgb(0x16a34a))
            } else if is_sel {
                (k.c.danger.bg, Color::srgb(0xdc2626), Color::srgb(0xdc2626))
            } else {
                (k.c.layer_01, k.c.border_base, Color::srgb(0x64748b))
            }
        } else if is_sel {
            (k.c.layer_02, Color::srgb(0x3b82f6), Color::srgb(0x3b82f6))
        } else {
            (k.c.layer_01, k.c.border_base, Color::srgb(0x475569))
        };

        let mut card = row()
            .key(format!("tchoice-{}-{}", item_id, idx))
            .w_full()
            .padding(11.0)
            .gap(10.0)
            .center_y()
            .radius(9.0)
            .fill(bg)
            .border(if is_sel || (reveal && is_cor) { 2.0 } else { 1.0 }, border)
            .child(
                el().size(24.0, 24.0)
                    .radius(6.0)
                    .fill(badge_bg)
                    .center()
                    .child(
                        text(format!("{}", idx + 1))
                            .font(font_bold(12.0))
                            .color(Color::WHITE),
                    ),
            )
            .child(
                text(choice_text.clone())
                    .font(font_medium(13.5))
                    .color(k.c.text_base)
                    .wrap()
                    .shrink(),
            );

        if !disabled {
            card = card
                .cursor(Cursor::Pointer)
                .on_press(move |s: &mut S| on_pick(s, idx));
        }
        opts = opts.child(card);
    }

    col().w_full().gap(12.0).child(prompt_card).child(opts)
}

fn render_euler_panel(title: &str, circles: &[EulerCircle], k: &Kit) -> El {
    let mut stage = el()
        .size(210.0, 154.0)
        .radius(8.0)
        .fill(k.c.bg_deep)
        .border(1.0, k.c.border_muted);
    for c in circles {
        let col_base = Color::srgb(c.color_hex);
        let d = c.r * 2.0;
        stage = stage.child(
            el().size(d, d)
                .absolute(c.cx - c.r, c.cy - c.r)
                .radius(c.r)
                .fill(col_base.alpha(0.18))
                .border(2.0, col_base)
                .center()
                .child(
                    text(c.label.clone())
                        .font(font_bold(10.5))
                        .color(col_base),
                ),
        );
    }
    col()
        .gap(5.0)
        .w(215.0)
        .child(stage)
        .child(
            text(title.to_string())
                .font(font_regular(11.5))
                .color(k.c.text_muted)
                .wrap(),
        )
}

pub fn euler_diagram_view(diag: &EulerDiagram, k: &Kit) -> El {
    let mut diagrams = row().gap(14.0).flex_wrap().child(render_euler_panel(
        &diag.valid_caption,
        &diag.valid_circles,
        k,
    ));
    if let Some(cap) = &diag.counter_caption {
        diagrams = diagrams.child(render_euler_panel(cap, &diag.counter_circles, k));
    }

    col()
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
                .child(icon(&icons::SCALE, 15.0).color(k.c.icon_accent))
                .child(
                    text("Visual Euler / Mental-Model Diagram")
                        .font(font_semibold(14.0))
                        .color(k.c.text_base),
                ),
        )
        .child(diagrams)
}

pub fn bayes_tree_view(tree: &BayesTree, k: &Kit) -> El {
    let node_box = |title: &str, count: u32, accent: Color, bg: Color| -> El {
        col()
            .grow(1.0)
            .padding(9.0)
            .gap(3.0)
            .radius(8.0)
            .fill(bg)
            .border(1.2, accent)
            .child(text(title.to_string()).font(font_medium(11.5)).color(k.c.text_muted))
            .child(text(format!("{}", count)).font(font_bold(17.0)).color(accent))
    };

    col()
        .w_full()
        .padding(12.0)
        .gap(10.0)
        .radius(10.0)
        .fill(k.c.layer_01)
        .border(1.0, k.c.border_base)
        .child(
            row()
                .gap(6.0)
                .center_y()
                .child(icon(&icons::CHART, 15.0).color(k.c.icon_accent))
                .child(
                    text("Natural-Frequency Tree (Gigerenzer Method)")
                        .font(font_semibold(14.0))
                        .color(k.c.text_base),
                ),
        )
        .child(
            el().w_full()
                .padding(8.0)
                .radius(8.0)
                .fill(k.c.layer_02)
                .center()
                .child(
                    text(format!("{} (N = {})", tree.population_label, tree.population))
                        .font(font_bold(13.0))
                        .color(k.c.text_base),
                ),
        )
        .child(
            row()
                .w_full()
                .gap(10.0)
                .child(node_box(
                    &tree.pos_label,
                    tree.pos_count,
                    Color::srgb(0x3b82f6),
                    Color::srgb(0x3b82f6).alpha(0.12),
                ))
                .child(node_box(
                    &tree.neg_label,
                    tree.neg_count,
                    Color::srgb(0x64748b),
                    k.c.layer_02,
                )),
        )
        .child(
            row()
                .w_full()
                .gap(8.0)
                .child(node_box(
                    &tree.tp_label,
                    tree.tp_count,
                    Color::srgb(0x16a34a),
                    k.c.success.bg,
                ))
                .child(node_box(
                    &tree.fn_label,
                    tree.fn_count,
                    Color::srgb(0x64748b),
                    k.c.layer_02,
                ))
                .child(node_box(
                    &tree.fp_label,
                    tree.fp_count,
                    Color::srgb(0xf59e0b),
                    k.c.warning.bg,
                ))
                .child(node_box(
                    &tree.tn_label,
                    tree.tn_count,
                    Color::srgb(0x64748b),
                    k.c.layer_02,
                )),
        )
        .child(
            el().w_full()
                .padding(9.0)
                .radius(8.0)
                .fill(k.c.info.bg)
                .border(1.0, k.c.info.border)
                .child(
                    text(tree.formula_line.clone())
                        .font(font_bold(13.0))
                        .color(k.c.info.fg)
                        .wrap(),
                ),
        )
}

#[allow(clippy::too_many_arguments)]
pub fn wason_lab_view<S: 'static>(
    spec: &WasonRuleSpec,
    edit_a: &TextEdit,
    edit_b: &TextEdit,
    edit_c: &TextEdit,
    tested: &[([i32; 3], bool)],
    testing_err: Option<&str>,
    commit_mode: bool,
    diag_preds: &[Option<bool>],
    selected_rule: Option<usize>,
    revealed: bool,
    k: &Kit,
    on_edit_a: fn(&mut S) -> &mut TextEdit,
    on_edit_b: fn(&mut S) -> &mut TextEdit,
    on_edit_c: fn(&mut S) -> &mut TextEdit,
    on_test_triple: fn(&mut S),
    on_toggle_commit: fn(&mut S),
    on_set_diag: fn(&mut S, usize, bool),
    on_pick_rule: fn(&mut S, usize),
    on_submit_theory: fn(&mut S),
) -> El {
    let fits_count = tested.iter().filter(|(_, ok)| *ok).count();
    let fails_count = tested.len().saturating_sub(fits_count);

    let mut root = col()
        .w_full()
        .gap(12.0)
        .child(
            col()
                .w_full()
                .padding(12.0)
                .gap(6.0)
                .radius(10.0)
                .fill(k.c.layer_01)
                .border(1.2, k.c.border_strong)
                .child(
                    row()
                        .gap(8.0)
                        .center_y()
                        .child(icon(&icons::FLASK, 16.0).color(k.c.icon_accent))
                        .child(
                            text(format!("{} — Hidden Rule Lab", spec.title))
                                .font(font_bold(15.0))
                                .color(k.c.text_base),
                        ),
                )
                .child(
                    text(format!(
                        "Seed triple that FITS the hidden rule:  ( {}, {}, {} )",
                        spec.seed[0], spec.seed[1], spec.seed[2]
                    ))
                    .font(font_semibold(14.5))
                    .color(k.c.success.fg),
                )
                .child(
                    text("Propose your own number triples to probe the boundary (try to FALSIFY your guess!), then commit your theory.")
                        .font(font_regular(12.5))
                        .color(k.c.text_muted)
                        .wrap(),
                ),
        );

    if !revealed {
        let mut probe_row = row()
            .w_full()
            .gap(8.0)
            .center_y()
            .child(
                TextInput::new(edit_a)
                    .placeholder("a")
                    .on_edit(on_edit_a)
                    .build(k)
                    .w(78.0),
            )
            .child(
                TextInput::new(edit_b)
                    .placeholder("b")
                    .on_edit(on_edit_b)
                    .build(k)
                    .w(78.0),
            )
            .child(
                TextInput::new(edit_c)
                    .placeholder("c")
                    .on_edit(on_edit_c)
                    .build(k)
                    .w(78.0),
            )
            .child(
                Button::new("Test Triple")
                    .icon(&icons::FLASK)
                    .variant(ButtonVariant::Contrast)
                    .control_size(ControlSize::Regular)
                    .on_press(move |s: &mut S| on_test_triple(s))
                    .build(k),
            )
            .child(
                Button::new(if commit_mode {
                    "Back to Probing"
                } else {
                    "Commit Hypothesis"
                })
                .icon(&icons::CHECK)
                .control_size(ControlSize::Regular)
                .on_press(move |s: &mut S| on_toggle_commit(s))
                .build(k),
            );
        if let Some(err) = testing_err {
            probe_row = probe_row.child(
                text(err.to_string())
                    .font(font_medium(12.0))
                    .color(k.c.danger.fg),
            );
        }
        root = root.child(probe_row);
    }

    let mut log_card = col()
        .w_full()
        .padding(10.0)
        .gap(6.0)
        .radius(8.0)
        .fill(k.c.layer_01)
        .border(1.0, k.c.border_base)
        .child(
            text(format!(
                "Experiment Log ({} tested: {} Fits, {} Falsified)",
                tested.len(),
                fits_count,
                fails_count
            ))
            .font(font_semibold(12.5))
            .color(k.c.text_muted),
        );
    if tested.is_empty() {
        log_card = log_card.child(
            text("No custom triples tested yet — enter any 3 integers above (negatives and zero allowed!).")
                .font(font_regular(12.0))
                .color(k.c.text_faint),
        );
    } else {
        let mut chips = row().gap(6.0).flex_wrap();
        for &(triple, ok) in tested {
            let st = if ok { k.c.success } else { k.c.danger };
            chips = chips.child(
                el().px(8.0)
                    .py(4.0)
                    .radius(6.0)
                    .fill(st.bg)
                    .border(1.0, st.border)
                    .child(
                        text(format!(
                            "({},{},{}) {}",
                            triple[0],
                            triple[1],
                            triple[2],
                            if ok { "Fits" } else { "No" }
                        ))
                        .font(font_semibold(11.5))
                        .color(st.fg),
                    ),
            );
        }
        log_card = log_card.child(chips);
    }
    root = root.child(log_card);

    if commit_mode || revealed {
        let mut diag_card = col()
            .w_full()
            .padding(12.0)
            .gap(8.0)
            .radius(10.0)
            .fill(k.c.layer_01)
            .border(1.2, k.c.border_focus)
            .child(
                text("Step 1: Predict which 6 diagnostic triples satisfy your hypothesized rule:")
                    .font(font_semibold(13.0))
                    .color(k.c.text_base),
            );

        for (i, &(triple, actual)) in spec.diagnostic_triples.iter().enumerate() {
            let pred = diag_preds.get(i).copied().flatten();
            let mut row_el = row()
                .w_full()
                .justify_between()
                .center_y()
                .py(3.0)
                .child(
                    text(format!("({}, {}, {})", triple[0], triple[1], triple[2]))
                        .font(font_bold(13.0))
                        .color(k.c.text_base),
                );
            let mut btns = row().gap(6.0).center_y();
            btns = btns
                .child(
                    Button::new("Fits")
                        .control_size(ControlSize::Small)
                        .variant(if pred == Some(true) {
                            ButtonVariant::Contrast
                        } else {
                            ButtonVariant::Neutral
                        })
                        .disabled(revealed)
                        .on_press(move |s: &mut S| on_set_diag(s, i, true))
                        .build(k),
                )
                .child(
                    Button::new("Doesn't Fit")
                        .control_size(ControlSize::Small)
                        .variant(if pred == Some(false) {
                            ButtonVariant::Contrast
                        } else {
                            ButtonVariant::Neutral
                        })
                        .disabled(revealed)
                        .on_press(move |s: &mut S| on_set_diag(s, i, false))
                        .build(k),
                );
            if revealed {
                let good = pred == Some(actual);
                btns = btns.child(
                    text(format!(
                        "Actual: {}",
                        if actual { "Fits" } else { "Doesn't Fit" }
                    ))
                    .font(font_semibold(12.0))
                    .color(if good { k.c.success.fg } else { k.c.danger.fg }),
                );
            }
            row_el = row_el.child(btns);
            diag_card = diag_card.child(row_el);
        }

        diag_card = diag_card.child(
            text("Step 2: Select the exact hidden rule:")
                .font(font_semibold(13.0))
                .color(k.c.text_base),
        );
        for (i, desc) in spec.candidate_descriptions.iter().enumerate() {
            let is_sel = selected_rule == Some(i);
            let is_cor = i == spec.correct_candidate;
            let (bg, border) = if revealed {
                if is_cor {
                    (k.c.success.bg, Color::srgb(0x16a34a))
                } else if is_sel {
                    (k.c.danger.bg, Color::srgb(0xdc2626))
                } else {
                    (k.c.bg_base, k.c.border_base)
                }
            } else if is_sel {
                (k.c.layer_02, Color::srgb(0x3b82f6))
            } else {
                (k.c.bg_base, k.c.border_base)
            };
            let mut rcard = el()
                .w_full()
                .padding(8.0)
                .radius(7.0)
                .fill(bg)
                .border(if is_sel || (revealed && is_cor) { 2.0 } else { 1.0 }, border)
                .child(
                    text(format!("{}. {}", i + 1, desc))
                        .font(font_medium(12.5))
                        .color(k.c.text_base)
                        .wrap(),
                );
            if !revealed {
                rcard = rcard
                    .cursor(Cursor::Pointer)
                    .on_press(move |s: &mut S| on_pick_rule(s, i));
            }
            diag_card = diag_card.child(rcard);
        }

        if !revealed {
            let ready = selected_rule.is_some() && diag_preds.iter().all(|p| p.is_some());
            diag_card = diag_card.child(
                Button::new("Verify Theory & Diagnostic Predictions")
                    .icon(&icons::CHECK)
                    .variant(ButtonVariant::Contrast)
                    .control_size(ControlSize::Large)
                    .disabled(!ready)
                    .on_press(move |s: &mut S| on_submit_theory(s))
                    .build(k),
            );
        }

        root = root.child(diag_card);
    }

    root
}

fn render_tol_board<S: 'static>(
    title: &str,
    caps: [usize; 3],
    pegs: &[Vec<u8>; 3],
    selected_peg: Option<usize>,
    interactive: bool,
    k: &Kit,
    on_click_peg: Option<fn(&mut S, usize)>,
) -> El {
    let max_cap = caps.iter().copied().max().unwrap_or(3).max(1);
    let slot_h = 34.0;
    let board_h = max_cap as f32 * slot_h + 26.0;

    let mut peg_row = row().gap(14.0).items_end().h(board_h);
    for peg_idx in 0..3 {
        let cap = caps[peg_idx];
        let is_sel = selected_peg == Some(peg_idx);
        let peg_h = cap as f32 * slot_h + 10.0;

        let mut stack = col()
            .w(56.0)
            .h(peg_h)
            .justify_end()
            .center_y()
            .gap(4.0)
            .pb(6.0)
            .radius(8.0)
            .fill(if is_sel {
                Color::srgb(0x3b82f6).alpha(0.18)
            } else {
                k.c.bg_deep
            })
            .border(
                if is_sel { 2.5 } else { 1.2 },
                if is_sel {
                    Color::srgb(0x3b82f6)
                } else {
                    k.c.border_strong
                },
            );

        for &ball in pegs[peg_idx].iter().rev() {
            let (bcol, blbl) = tol_ball_color(ball);
            stack = stack.child(
                el().size(28.0, 28.0)
                    .radius(14.0)
                    .fill(bcol)
                    .border(1.5, Color::WHITE.alpha(0.7))
                    .center()
                    .child(text(blbl).font(font_bold(12.0)).color(Color::WHITE)),
            );
        }

        let mut peg_col = col()
            .gap(4.0)
            .center_y()
            .child(stack)
            .child(
                text(format!("P{} ({})", peg_idx + 1, cap))
                    .font(font_semibold(11.5))
                    .color(if is_sel {
                        Color::srgb(0x3b82f6)
                    } else {
                        k.c.text_muted
                    }),
            );

        if interactive {
            if let Some(cb) = on_click_peg {
                peg_col = peg_col
                    .cursor(Cursor::Pointer)
                    .on_press(move |s: &mut S| cb(s, peg_idx));
            }
        }
        peg_row = peg_row.child(peg_col);
    }

    col()
        .padding(12.0)
        .gap(8.0)
        .radius(10.0)
        .fill(k.c.layer_01)
        .border(1.0, k.c.border_base)
        .child(
            text(title.to_string())
                .font(font_semibold(13.0))
                .color(k.c.text_base),
        )
        .child(peg_row)
}

#[allow(clippy::too_many_arguments)]
pub fn tol_view<S: 'static>(
    spec: &TolSpec,
    current: &[Vec<u8>; 3],
    selected_peg: Option<usize>,
    moves_made: usize,
    revealed: bool,
    k: &Kit,
    on_click_peg: fn(&mut S, usize),
    on_undo: fn(&mut S),
    on_reset: fn(&mut S),
) -> El {
    let par_col = if moves_made <= spec.optimal_moves {
        k.c.success.fg
    } else {
        k.c.warning.fg
    };

    col()
        .w_full()
        .gap(12.0)
        .child(
            row()
                .gap(12.0)
                .center_y()
                .flex_wrap()
                .child(
                    text(format!("Moves: {}", moves_made))
                        .font(font_bold(15.0))
                        .color(par_col),
                )
                .child(
                    el().px(9.0)
                        .py(3.0)
                        .radius(6.0)
                        .fill(k.c.layer_02)
                        .child(
                            text(format!("Optimal Par: {} moves", spec.optimal_moves))
                                .font(font_semibold(12.5))
                                .color(k.c.text_muted),
                        ),
                )
                .child(
                    text("Click a peg to pick up its top ball, then click another peg to drop it.")
                        .font(font_regular(12.0))
                        .color(k.c.text_faint),
                ),
        )
        .child(
            row()
                .gap(16.0)
                .flex_wrap()
                .child(render_tol_board(
                    "Your Board (interactive)",
                    spec.peg_capacities,
                    current,
                    selected_peg,
                    !revealed,
                    k,
                    Some(on_click_peg),
                ))
                .child(render_tol_board::<S>(
                    "Target Goal",
                    spec.peg_capacities,
                    &spec.goal,
                    None,
                    false,
                    k,
                    None,
                )),
        )
        .child(
            row()
                .gap(8.0)
                .child(
                    Button::new("Undo Move")
                        .icon(&icons::ROTATE_CCW)
                        .disabled(revealed || moves_made == 0)
                        .on_press(move |s: &mut S| on_undo(s))
                        .build(k),
                )
                .child(
                    Button::new("Reset Board")
                        .disabled(revealed || moves_made == 0)
                        .on_press(move |s: &mut S| on_reset(s))
                        .build(k),
                ),
        )
}
