use crate::builtin_data::{RAT_144, SYLLOGISMS_64};
use crate::model::{
    BankInfo, BayesTree, CognitiveDomain, EulerCircle, EulerDiagram, ItemExplanation,
    QuestionItem, QuestionPayload, TolSpec, WasonRuleKind, WasonRuleSpec,
};
use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;

pub const RAT_CITATION: &str = "Bowden, E. M., & Jung-Beeman, M. (2003). Normative data for 144 compound remote associate problems. Behavior Research Methods, Instruments, & Computers, 35(4), 634-639.";
pub const SYLLOGISM_CITATION: &str = "Khemlani, S., & Johnson-Laird, P. N. (2012). Theories of the syllogism: A meta-analysis. Psychological Bulletin, 138(3), 427-457; Ragni et al. (2016) CCOBRA Syllogistic Dataset.";
pub const CRT_BAYES_CITATION: &str = "Frederick, S. (2005). Cognitive Reflection and Decision Making. JEP; Thomson & Oppenheimer (2016) CRT-2; Cokely et al. (2012) Berlin Numeracy Test; Gigerenzer & Hoffrage (1995) Natural Frequencies.";
pub const WASON_CITATION: &str = "Wason, P. C. (1960). On the failure to eliminate hypotheses in a conceptual task. Quarterly Journal of Experimental Psychology, 12(3), 129-140.";
pub const TOL_CITATION: &str = "Shallice, T. (1982). Specific impairments of planning. Philosophical Transactions of the Royal Society B; Krikorian, R., Bartok, J., & Gay, N. (1994). Tower of London procedure.";

const TERM_TRIPLES: &[(&str, &str, &str)] = &[
    ("architects", "painters", "sculptors"),
    ("chemists", "biologists", "geologists"),
    ("pilots", "sailors", "drivers"),
    ("bakers", "chefs", "florists"),
    ("poets", "novelists", "editors"),
    ("climbers", "swimmers", "runners"),
    ("pianists", "violinists", "drummers"),
    ("bankers", "auditors", "brokers"),
    ("historians", "linguists", "archivers"),
    ("carpenters", "masons", "welders"),
    ("gardeners", "botanists", "foresters"),
    ("astronomers", "physicists", "mathematicians"),
    ("teachers", "mentors", "coaches"),
    ("photographers", "directors", "animators"),
    ("tailors", "weavers", "jewelers"),
    ("surgeons", "therapists", "pharmacists"),
];

pub fn load_rat_items() -> Vec<QuestionItem> {
    let total = RAT_144.len().max(1) as f32;
    RAT_144
        .iter()
        .enumerate()
        .map(|(i, &(w1, w2, w3, ans))| {
            let rank = i as f32 / total;
            let difficulty = (0.10 + 0.84 * rank).clamp(0.08, 0.96);
            let est_acc = (0.94 - 0.80 * rank).clamp(0.10, 0.95);
            let est_rt = 2800.0 + 14500.0 * rank;
            let chars: Vec<char> = ans.chars().collect();
            let first = chars.first().copied().unwrap_or('?');
            let prefix_len = (chars.len() / 2).max(2).min(chars.len());
            let prefix: String = chars.iter().take(prefix_len).collect();
            let hint1 = format!(
                "The linking word has {} letters and starts with '{}'.",
                chars.len(),
                first.to_uppercase()
            );
            let hint2 = format!(
                "Try pairing the target either before or after each cue: \"{}\" / \"{}\" / \"{}\".",
                w1, w2, w3
            );
            let hint3 = format!("It begins with \"{}...\".", prefix.to_uppercase());
            let c1 = format!("{} + {}", w1, ans);
            let c2 = format!("{} + {}", w2, ans);
            let c3 = format!("{} + {}", w3, ans);
            let rule_cat = if difficulty < 0.35 {
                "CRA Insight (Easy)".to_string()
            } else if difficulty < 0.65 {
                "CRA Insight (Medium)".to_string()
            } else {
                "CRA Insight (Hard)".to_string()
            };
            QuestionItem {
                id: format!("rat_144:{:03}", i + 1),
                domain: CognitiveDomain::WordInsight,
                bank_id: "rat_144".into(),
                bank_name: "Compound Remote Associates (RAT-144)".into(),
                display_code: format!("CRA #{:03}", i + 1),
                payload: QuestionPayload::WordInsight {
                    cues: [w1.into(), w2.into(), w3.into()],
                    accepted_answers: vec![ans.to_lowercase()],
                    compounds: [c1, c2, c3],
                },
                difficulty,
                norm_accuracy: Some(est_acc),
                norm_rt_ms: Some(est_rt),
                norm_n: Some(289),
                dimensionality: Some(3),
                rule_category: rule_cat,
                rule_tags: vec![
                    "Remote Associates".into(),
                    "Insight / Aha!".into(),
                    format!("{} letters", chars.len()),
                ],
                hints: vec![hint1, hint2, hint3],
                explanation: ItemExplanation {
                    summary: format!(
                        "The connecting word is \"{}\", forming familiar English compounds or two-word phrases with \"{}\", \"{}\", and \"{}\".",
                        ans.to_uppercase(),
                        w1,
                        w2,
                        w3
                    ),
                    rule_bullets: vec![
                        format!("Cue 1: {}  <->  {}", w1, ans),
                        format!("Cue 2: {}  <->  {}", w2, ans),
                        format!("Cue 3: {}  <->  {}", w3, ans),
                    ],
                    distractor_notes: Vec::new(),
                    study_tip: "When stuck on a Remote Associates triad, relax tight focus on the first cue and test the most unusual cue word first — weaker semantic links constrain the answer fastest.".into(),
                    citation: RAT_CITATION.into(),
                },
            }
        })
        .collect()
}

fn format_premise(q: char, s: &str, p: &str) -> String {
    match q {
        'A' => format!("All {} are {}.", s, p),
        'I' => format!("Some {} are {}.", s, p),
        'E' => format!("No {} are {}.", s, p),
        'O' => format!("Some {} are not {}.", s, p),
        _ => format!("{} / {}", s, p),
    }
}

fn format_conclusion(code: &str, a: &str, c: &str) -> String {
    if code == "NVC" {
        return "No valid conclusion follows necessarily.".into();
    }
    let q = code.chars().next().unwrap_or('A');
    let dir = &code[1..];
    let (s, p) = if dir == "ac" { (a, c) } else { (c, a) };
    format_premise(q, s, p)
}

fn build_euler_diagram(q1: char, q2: char, fig: u8, best: &str, a: &str, b: &str, c: &str) -> EulerDiagram {
    let valid_circles = match best {
        "Aac" => vec![
            EulerCircle { label: a.into(), cx: 95.0, cy: 78.0, r: 24.0, color_hex: 0x3b82f6 },
            EulerCircle { label: b.into(), cx: 95.0, cy: 78.0, r: 44.0, color_hex: 0x10b981 },
            EulerCircle { label: c.into(), cx: 95.0, cy: 78.0, r: 64.0, color_hex: 0xf59e0b },
        ],
        "Aca" => vec![
            EulerCircle { label: c.into(), cx: 95.0, cy: 78.0, r: 24.0, color_hex: 0xf59e0b },
            EulerCircle { label: b.into(), cx: 95.0, cy: 78.0, r: 44.0, color_hex: 0x10b981 },
            EulerCircle { label: a.into(), cx: 95.0, cy: 78.0, r: 64.0, color_hex: 0x3b82f6 },
        ],
        "Eac" | "Eca" => vec![
            EulerCircle { label: a.into(), cx: 58.0, cy: 78.0, r: 34.0, color_hex: 0x3b82f6 },
            EulerCircle { label: b.into(), cx: 95.0, cy: 78.0, r: 26.0, color_hex: 0x10b981 },
            EulerCircle { label: c.into(), cx: 146.0, cy: 78.0, r: 34.0, color_hex: 0xf59e0b },
        ],
        "Iac" | "Ica" => vec![
            EulerCircle { label: a.into(), cx: 74.0, cy: 78.0, r: 42.0, color_hex: 0x3b82f6 },
            EulerCircle { label: b.into(), cx: 100.0, cy: 64.0, r: 30.0, color_hex: 0x10b981 },
            EulerCircle { label: c.into(), cx: 122.0, cy: 84.0, r: 42.0, color_hex: 0xf59e0b },
        ],
        "Oac" | "Oca" => vec![
            EulerCircle { label: a.into(), cx: 66.0, cy: 78.0, r: 44.0, color_hex: 0x3b82f6 },
            EulerCircle { label: b.into(), cx: 102.0, cy: 78.0, r: 32.0, color_hex: 0x10b981 },
            EulerCircle { label: c.into(), cx: 138.0, cy: 78.0, r: 38.0, color_hex: 0xf59e0b },
        ],
        _ => vec![
            EulerCircle { label: a.into(), cx: 66.0, cy: 76.0, r: 38.0, color_hex: 0x3b82f6 },
            EulerCircle { label: b.into(), cx: 100.0, cy: 62.0, r: 32.0, color_hex: 0x10b981 },
            EulerCircle { label: c.into(), cx: 132.0, cy: 84.0, r: 38.0, color_hex: 0xf59e0b },
        ],
    };

    let (valid_caption, counter_caption, counter_circles) = if best == "NVC" {
        (
            format!(
                "Model 1 (Mood {}{} Fig {}): {} and {} can overlap under the premises.",
                q1, q2, fig, a, c
            ),
            Some(format!(
                "Counterexample Model 2: {} and {} can also be completely disjoint while still obeying both premises -> No Valid Conclusion.",
                a, c
            )),
            vec![
                EulerCircle { label: a.into(), cx: 54.0, cy: 78.0, r: 32.0, color_hex: 0x3b82f6 },
                EulerCircle { label: b.into(), cx: 100.0, cy: 78.0, r: 36.0, color_hex: 0x10b981 },
                EulerCircle { label: c.into(), cx: 148.0, cy: 78.0, r: 32.0, color_hex: 0xf59e0b },
            ],
        )
    } else {
        (
            format!(
                "Forced Euler relationship (Mood {}{} Fig {}): every valid model satisfies \"{}\".",
                q1,
                q2,
                fig,
                format_conclusion(best, a, c)
            ),
            None,
            Vec::new(),
        )
    };

    EulerDiagram {
        valid_caption,
        valid_circles,
        counter_caption,
        counter_circles,
    }
}

pub fn load_syllogism_items() -> Vec<QuestionItem> {
    let all_codes = ["Aac", "Aca", "Iac", "Ica", "Oac", "Oca", "Eac", "Eca", "NVC"];
    let mut items = Vec::with_capacity(SYLLOGISMS_64.len());

    for (idx, &(code, best, entailed_csv, norm_n, norm_acc, modal, modal_pct)) in
        SYLLOGISMS_64.iter().enumerate()
    {
        let chars: Vec<char> = code.chars().collect();
        let q1 = chars[0];
        let q2 = chars[1];
        let fig = chars[2].to_digit(10).unwrap_or(1) as u8;
        let (a, b, c) = TERM_TRIPLES[idx % TERM_TRIPLES.len()];

        let (p1, p2) = match fig {
            1 => (format_premise(q1, a, b), format_premise(q2, b, c)),
            2 => (format_premise(q1, b, a), format_premise(q2, c, b)),
            3 => (format_premise(q1, a, b), format_premise(q2, c, b)),
            _ => (format_premise(q1, b, a), format_premise(q2, b, c)),
        };

        let entailed: Vec<&str> = entailed_csv.split(',').collect();
        let mut selected_codes: Vec<&str> = vec![best];
        if !selected_codes.contains(&modal) && !entailed.contains(&modal) {
            selected_codes.push(modal);
        }
        if !selected_codes.contains(&"NVC") && !entailed.contains(&"NVC") {
            selected_codes.push("NVC");
        }
        for &cand in &all_codes {
            if selected_codes.len() >= 5 {
                break;
            }
            if !selected_codes.contains(&cand) && !entailed.contains(&cand) {
                selected_codes.push(cand);
            }
        }
        selected_codes.sort_by_key(|c_code| {
            let mut h: u64 = 0xcbf29ce484222325 ^ (idx as u64);
            for byte in c_code.as_bytes() {
                h ^= *byte as u64;
                h = h.wrapping_mul(0x100000001b3);
            }
            h
        });
        if let Some(nvc_pos) = selected_codes.iter().position(|&x| x == "NVC") {
            let nvc = selected_codes.remove(nvc_pos);
            selected_codes.push(nvc);
        }

        let correct_index = selected_codes.iter().position(|&x| x == best).unwrap_or(0);
        let intuitive_trap_index = if modal != best && !entailed.contains(&modal) {
            selected_codes.iter().position(|&x| x == modal)
        } else {
            None
        };
        let trap_label = intuitive_trap_index.map(|_| {
            format!(
                "Atmosphere / Conversion Bias: {:.0}% of human participants (Ragni 2016) picked \"{}\" here!",
                modal_pct * 100.0,
                format_conclusion(modal, a, c)
            )
        });

        let choices: Vec<String> = selected_codes
            .iter()
            .map(|&cc| format_conclusion(cc, a, c))
            .collect();

        let rule_category = if best == "NVC" {
            "Syllogisms (No Valid Conclusion)".to_string()
        } else if matches!(best, "Aac" | "Aca" | "Eac" | "Eca") {
            "Syllogisms (Universal Deduction)".to_string()
        } else {
            "Syllogisms (Particular Deduction)".to_string()
        };

        let difficulty = (1.0 - norm_acc).clamp(0.08, 0.96);
        let euler = build_euler_diagram(q1, q2, fig, best, a, b, c);
        let correct_text = format_conclusion(best, a, c);

        let hints = vec![
            format!(
                "Identify the middle term connecting both premises: \"{}\". Try sketching circles for {}, {}, and {}.",
                b, a, b, c
            ),
            "Test for a counterexample! A conclusion is only valid if it MUST hold in EVERY possible Euler diagram consistent with both premises.".into(),
            if best == "NVC" {
                "Watch out for atmosphere bias: check whether you can draw the circles to make the two outer terms overlap AND also draw them completely disjoint.".into()
            } else {
                format!(
                    "Notice the logical quantifier of the valid conclusion is '{}' — double-check the exact direction between {} and {}.",
                    best.chars().next().unwrap_or('?'),
                    a,
                    c
                )
            },
        ];

        let mut bullets = vec![
            format!("Premise 1: {}", p1),
            format!("Premise 2: {}", p2),
            format!("Logically necessary conclusion: {}", correct_text),
            format!(
                "Empirical human norm (Ragni 2016, N={}): {:.0}% answered validly; modal human answer was \"{}\" ({:.0}%).",
                norm_n,
                norm_acc * 100.0,
                format_conclusion(modal, a, c),
                modal_pct * 100.0
            ),
        ];
        if best == "NVC" {
            bullets.push("Because at least two contradicting Euler models satisfy both premises, no statement relating the outer terms is guaranteed.".into());
        }

        items.push(QuestionItem {
            id: format!("ccobra_syl:{}", code),
            domain: CognitiveDomain::LogicBayes,
            bank_id: "ccobra_syllogisms".into(),
            bank_name: "CCOBRA 64 Syllogisms (Human-Normed)".into(),
            display_code: format!("SYL {}", code),
            payload: QuestionPayload::TextChoice {
                prompt: "Assuming both premises are strictly true, which conclusion MUST follow?".into(),
                context_lines: vec![p1, p2],
                choices,
                correct_index,
                euler: Some(euler),
                bayes: None,
                intuitive_trap_index,
                trap_label,
            },
            difficulty,
            norm_accuracy: Some(norm_acc),
            norm_rt_ms: Some(14000.0),
            norm_n: Some(norm_n),
            dimensionality: Some(fig),
            rule_category,
            rule_tags: vec![
                format!("Mood: {}{}", q1, q2),
                format!("Figure {}", fig),
                if best == "NVC" { "NVC Trap".into() } else { "Valid Deduction".into() },
            ],
            hints,
            explanation: ItemExplanation {
                summary: format!(
                    "Canonical Syllogism {} (Figure {}): {}",
                    code, fig, correct_text
                ),
                rule_bullets: bullets,
                distractor_notes: Vec::new(),
                study_tip: "Never trust 'vibes' from quantifiers like Some/All (Atmosphere Effect). Actively try to BREAK your candidate conclusion with one counterexample diagram.".into(),
                citation: SYLLOGISM_CITATION.into(),
            },
        });
    }

    items.sort_by(|a, b| {
        a.difficulty
            .partial_cmp(&b.difficulty)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.display_code.cmp(&b.display_code))
    });
    items
}

fn deterministic_shuffle_indices(len: usize, seed_str: &str) -> Vec<usize> {
    let mut order: Vec<usize> = (0..len).collect();
    let mut h: u64 = 0xcbf29ce484222325;
    for b in seed_str.as_bytes() {
        h ^= *b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    for i in (1..len).rev() {
        h ^= h >> 12;
        h ^= h << 25;
        h ^= h >> 27;
        let j = (h.wrapping_mul(0x2545F4914F6CDD1D) as usize) % (i + 1);
        order.swap(i, j);
    }
    order
}

pub fn load_rationality_bayes_items() -> Vec<QuestionItem> {
    struct Spec {
        id: &'static str,
        code: &'static str,
        category: &'static str,
        prompt: &'static str,
        context: &'static [&'static str],
        choices: &'static [&'static str],
        correct: usize,
        trap: Option<usize>,
        trap_label: Option<&'static str>,
        norm_acc: f32,
        hints: &'static [&'static str],
        summary: &'static str,
        bullets: &'static [&'static str],
        tip: &'static str,
        bayes: Option<BayesTree>,
    }

    let specs = vec![
        Spec {
            id: "crt_01",
            code: "CRT #01",
            category: "Cognitive Reflection (CRT)",
            prompt: "A bat and a ball cost $1.10 in total. The bat costs $1.00 more than the ball. How much does the ball cost?",
            context: &["Pause and check your first instinct against the exact equation."],
            choices: &["$0.05", "$0.10", "$0.15", "$0.01"],
            correct: 0,
            trap: Some(1),
            trap_label: Some("System 1 Trap: Most people blurt out $0.10 — but then the bat would be $1.10 and the total $1.20!"),
            norm_acc: 0.36,
            hints: &["Write total = ball + (ball + $1.00).", "Check your answer by adding $1.00 to it and summing both prices."],
            summary: "The ball costs $0.05 and the bat costs $1.05 ($1.05 - $0.05 = $1.00, sum = $1.10).",
            bullets: &["Let ball = x. Then bat = x + 1.00.", "2x + 1.00 = 1.10 -> 2x = 0.10 -> x = $0.05."],
            tip: "Whenever an arithmetic answer pops into your head effortlessly, plug it back into EVERY constraint in the sentence.",
            bayes: None,
        },
        Spec {
            id: "crt_02",
            code: "CRT #02",
            category: "Cognitive Reflection (CRT)",
            prompt: "If it takes 5 machines 5 minutes to make 5 widgets, how long would it take 100 machines to make 100 widgets?",
            context: &["Watch out for deceptive linear pattern-matching (5-5-5 -> 100-100-100)."],
            choices: &["5 minutes", "100 minutes", "20 minutes", "1 minute"],
            correct: 0,
            trap: Some(1),
            trap_label: Some("System 1 Pattern Trap: 5->5->5 lures you into saying 100 minutes!"),
            norm_acc: 0.44,
            hints: &["Find the rate of ONE single machine first.", "All 100 machines work in parallel at the same time."],
            summary: "Each machine makes 1 widget in 5 minutes, so 100 machines working in parallel make 100 widgets in 5 minutes.",
            bullets: &["5 machines make 5 widgets in 5 min -> 1 machine makes 1 widget in 5 min.", "100 parallel machines each make 1 widget simultaneously in 5 min."],
            tip: "Normalize to unit rate (1 worker / 1 unit) before scaling up.",
            bayes: None,
        },
        Spec {
            id: "crt_03",
            code: "CRT #03",
            category: "Cognitive Reflection (CRT)",
            prompt: "In a lake, there is a patch of lily pads. Every day, the patch doubles in size. If it takes 48 days for the patch to cover the entire lake, how long would it take to cover half of the lake?",
            context: &["Exponential growth tricks linear intuition."],
            choices: &["47 days", "24 days", "36 days", "46 days"],
            correct: 0,
            trap: Some(1),
            trap_label: Some("Linear Halving Trap: Intuitively dividing 48 by 2 gives 24, ignoring doubling!"),
            norm_acc: 0.48,
            hints: &["Work backward from Day 48 by a single day.", "If it doubles EVERY day, how full was it yesterday?"],
            summary: "Since the patch doubles each day, it was half full one day before Day 48 — on Day 47.",
            bullets: &["Day 48 = 100% full.", "Day 47 = 100% / 2 = 50% full."],
            tip: "For exponential processes, always step backward from the end state instead of dividing time linearly.",
            bayes: None,
        },
        Spec {
            id: "crt_04",
            code: "CRT-2 #01",
            category: "Cognitive Reflection (CRT)",
            prompt: "If you're running a race and you pass the person in second place, what place are you in now?",
            context: &["Thomson & Oppenheimer (2016) non-numeric Cognitive Reflection item."],
            choices: &["Second place", "First place", "Third place", "Tied for first"],
            correct: 0,
            trap: Some(1),
            trap_label: Some("Intuitive Substitution Trap: Passing 'second' feels like jumping to first, but you only take their spot!"),
            norm_acc: 0.56,
            hints: &["Picture the runners in order: #1, #2, and you (#3).", "Who is still ahead of you after you overtake #2?"],
            summary: "You took the spot of the person in 2nd place, so you are now in 2nd place (1st place is still ahead).",
            bullets: &["Before passing: [1st] -> [2nd] -> [You (3rd)].", "After passing 2nd: [1st] -> [You (2nd)] -> [Former 2nd (3rd)]."],
            tip: "Visualize concrete positions rather than reacting to the ordinal word 'pass'.",
            bayes: None,
        },
        Spec {
            id: "crt_05",
            code: "CRT-2 #02",
            category: "Cognitive Reflection (CRT)",
            prompt: "A farmer had 15 sheep and all but 8 died. How many sheep are left alive?",
            context: &["Read the phrasing carefully — ignore automatic subtraction."],
            choices: &["8", "7", "15", "0"],
            correct: 0,
            trap: Some(1),
            trap_label: Some("Automatic Subtraction Trap: Seeing '15' and '8' triggers 15 - 8 = 7!"),
            norm_acc: 0.61,
            hints: &["Re-read the exact phrase 'all but 8 died'."],
            summary: "'All but 8 died' means 8 survived (and 7 died).",
            bullets: &["'All except 8 died' directly states 8 are still alive."],
            tip: "Separate numbers from relational keywords ('but', 'except', 'more than') before doing arithmetic.",
            bayes: None,
        },
        Spec {
            id: "crt_06",
            code: "CRT-L #01",
            category: "Cognitive Reflection (CRT)",
            prompt: "Jerry received both the 15th highest and the 15th lowest mark in the class. How many students are in the class?",
            context: &["Toplak et al. (2014) Extended CRT."],
            choices: &["29", "30", "31", "28"],
            correct: 0,
            trap: Some(1),
            trap_label: Some("Double-Counting Trap: Adding 15 + 15 = 30 counts Jerry twice!"),
            norm_acc: 0.42,
            hints: &["How many students are strictly above Jerry? How many are strictly below?"],
            summary: "There are 14 students above Jerry, 14 below Jerry, plus Jerry himself = 29 students.",
            bullets: &["14 higher + 1 (Jerry) + 14 lower = 29."],
            tip: "Watch for fencepost / inclusive double-counting whenever ranks overlap on one person.",
            bayes: None,
        },
        Spec {
            id: "crt_07",
            code: "CRT-L #02",
            category: "Cognitive Reflection (CRT)",
            prompt: "A man buys a pig for $60, sells it for $70, buys it back for $80, and sells it finally for $90. How much profit has he made in total?",
            context: &["Mental accounting often misframes the middle buyback as a loss."],
            choices: &["$20", "$10", "$30", "$0"],
            correct: 0,
            trap: Some(1),
            trap_label: Some("Mental Accounting Trap: Many people think buying back at $80 loses $10, leaving only $10 profit."),
            norm_acc: 0.51,
            hints: &["Sum total cash out vs. total cash in."],
            summary: "Total spent = $60 + $80 = $140. Total received = $70 + $90 = $160. Net profit = $20.",
            bullets: &["Trade 1: -$60 + $70 = +$10.", "Trade 2: -$80 + $90 = +$10.", "Combined profit = +$20."],
            tip: "Treat sequential trades as a single cash-flow ledger (Total In - Total Out) to eliminate framing illusions.",
            bayes: None,
        },
        Spec {
            id: "crt_08",
            code: "CRT-L #03",
            category: "Cognitive Reflection (CRT)",
            prompt: "Simon decided to invest $8,000 in the stock market. Six months later, the stock was down 50%. In the next six months, the stock went up 75%. At that point, Simon has:",
            context: &["Percentage asymmetry trap."],
            choices: &["Lost money ($7,000)", "Made money ($10,000)", "Broken even ($8,000)", "Made money ($9,000)"],
            correct: 0,
            trap: Some(1),
            trap_label: Some("Additive Percent Trap: -50% + 75% feels like +25%, ignoring the smaller base!"),
            norm_acc: 0.39,
            hints: &["Calculate the dollar amount after the 50% drop first.", "Then apply +75% to that reduced amount."],
            summary: "$8,000 down 50% is $4,000. $4,000 up 75% (+$3,000) is $7,000 — a net loss of $1,000.",
            bullets: &["After -50%: $8,000 * 0.50 = $4,000.", "After +75%: $4,000 * 1.75 = $7,000 (needs +100% just to break even)."],
            tip: "Percentage changes multiply, never add: (1 - 0.50) * (1 + 0.75) = 0.875.",
            bayes: None,
        },
        Spec {
            id: "bayes_01",
            code: "BAYES #01",
            category: "Bayesian & Base-Rate",
            prompt: "A rare condition affects 1% of people (10 out of 1,000). A screening test has 90% sensitivity (catches 9 of 10 sick) and a 9% false-positive rate (flags 89 of 990 healthy). If someone tests POSITIVE, roughly what is the chance they actually have the condition?",
            context: &["Gigerenzer & Hoffrage (1995) Natural-Frequency Base-Rate Problem."],
            choices: &["About 9% (9 out of 98)", "About 90%", "About 50%", "About 81%"],
            correct: 0,
            trap: Some(1),
            trap_label: Some("Base-Rate Neglect: 80%+ of untrained respondents confuse P(Positive|Sick)=90% with P(Sick|Positive)!"),
            norm_acc: 0.24,
            hints: &["Convert probabilities to counts out of 1,000 people.", "Count ALL positive tests: true positives (9) PLUS false positives (89)."],
            summary: "Out of 1,000 people, 98 test positive (9 truly sick + 89 healthy false alarms), so P(Sick | Positive) = 9 / 98 ≈ 9.2%.",
            bullets: &["True positives: 90% of 10 = 9.", "False positives: 9% of 990 ≈ 89.", "Posterior = 9 / (9 + 89) = 9 / 98 ≈ 9.2%."],
            tip: "Always turn conditional percentages into concrete counts out of 1,000 (Natural Frequencies) — false alarms from a huge healthy pool swamp a rare disease.",
            bayes: Some(BayesTree {
                population: 1000,
                population_label: "1,000 Screened People".into(),
                pos_label: "Have Condition (1%)".into(),
                neg_label: "Healthy (99%)".into(),
                pos_count: 10,
                neg_count: 990,
                tp_label: "Test + (True Pos)".into(),
                fn_label: "Test - (Missed)".into(),
                fp_label: "Test + (False Alarm)".into(),
                tn_label: "Test - (True Neg)".into(),
                tp_count: 9,
                fn_count: 1,
                fp_count: 89,
                tn_count: 901,
                formula_line: "P(Condition | Test +) = 9 / (9 + 89) = 9 / 98 ≈ 9.2%".into(),
            }),
        },
        Spec {
            id: "bayes_02",
            code: "BAYES #02",
            category: "Bayesian & Base-Rate",
            prompt: "In a city, 85% of cabs are Green and 15% are Blue. A witness identifies a hit-and-run cab as Blue. Under night conditions, the witness is 80% accurate (correctly identifies each color 80% of the time). What is the probability the cab was actually Blue?",
            context: &["Kahneman & Tversky (1972) classic Taxicab Base-Rate Problem."],
            choices: &["About 41% (12 out of 29)", "80%", "15%", "About 68%"],
            correct: 0,
            trap: Some(1),
            trap_label: Some("Base-Rate Neglect: Most people anchor on the witness's 80% reliability and ignore the 85/15 cab fleet ratio."),
            norm_acc: 0.22,
            hints: &["Imagine 100 hit-and-runs: 15 are Blue, 85 are Green.", "How many Green cabs get mistakenly called Blue (20% of 85)?"],
            summary: "Out of 100 accidents: 12 Blue cabs are called Blue, and 17 Green cabs are mistakenly called Blue -> 12 / (12 + 17) ≈ 41.4%.",
            bullets: &["Blue cabs identified as Blue: 80% of 15 = 12.", "Green cabs misidentified as Blue: 20% of 85 = 17.", "P(Blue | 'Blue') = 12 / 29 ≈ 41.4%."],
            tip: "Eyewitness accuracy never acts alone — multiply it by the prior fleet share to see how many false identifications occur.",
            bayes: Some(BayesTree {
                population: 100,
                population_label: "100 Cab Incidents".into(),
                pos_label: "Blue Cabs (15%)".into(),
                neg_label: "Green Cabs (85%)".into(),
                pos_count: 15,
                neg_count: 85,
                tp_label: "Called Blue (80%)".into(),
                fn_label: "Called Green (20%)".into(),
                fp_label: "Called Blue (20%)".into(),
                tn_label: "Called Green (80%)".into(),
                tp_count: 12,
                fn_count: 3,
                fp_count: 17,
                tn_count: 68,
                formula_line: "P(Blue | Witness says Blue) = 12 / (12 + 17) = 12 / 29 ≈ 41.4%".into(),
            }),
        },
        Spec {
            id: "bayes_03",
            code: "BAYES #03",
            category: "Bayesian & Base-Rate",
            prompt: "An email spam filter receives 20% spam and 80% legitimate mail. It flags 95% of spam as spam, and mistakenly flags 5% of legitimate mail as spam. If an email lands in Spam, what is the chance it is actually spam?",
            context: &["Apply natural frequencies out of 1,000 incoming emails."],
            choices: &["About 83% (190 out of 230)", "95%", "20%", "About 50%"],
            correct: 0,
            trap: Some(1),
            trap_label: Some("Confusion of the Inverse: 95% is P(Flagged | Spam), not P(Spam | Flagged)."),
            norm_acc: 0.34,
            hints: &["Out of 1,000 emails: 200 are spam, 800 are legit.", "Flagged spam = 190; falsely flagged legit = 40."],
            summary: "Out of 230 flagged emails, 190 are true spam and 40 are false alarms -> 190 / 230 ≈ 82.6%.",
            bullets: &["True positives: 95% of 200 = 190.", "False positives: 5% of 800 = 40.", "Precision = 190 / (190 + 40) ≈ 82.6%."],
            tip: "Notice how a higher base rate (20% spam vs. 1% rare disease) makes the same test dramatically more trustworthy!",
            bayes: Some(BayesTree {
                population: 1000,
                population_label: "1,000 Incoming Emails".into(),
                pos_label: "Actual Spam (20%)".into(),
                neg_label: "Legit Mail (80%)".into(),
                pos_count: 200,
                neg_count: 800,
                tp_label: "Flagged (95%)".into(),
                fn_label: "Missed (5%)".into(),
                fp_label: "Flagged (5%)".into(),
                tn_label: "Inbox (95%)".into(),
                tp_count: 190,
                fn_count: 10,
                fp_count: 40,
                tn_count: 760,
                formula_line: "P(Spam | Flagged) = 190 / (190 + 40) = 190 / 230 ≈ 82.6%".into(),
            }),
        },
        Spec {
            id: "num_01",
            code: "BNT #01",
            category: "Probabilistic Reasoning",
            prompt: "Out of 1,000 people in a small town, 500 are members of a choir. Out of these 500 choir members, 100 are men. Out of the 500 inhabitants who are NOT in the choir, 300 are men. What is the probability that a randomly drawn MAN is a member of the choir?",
            context: &["Cokely et al. (2012) Berlin Numeracy Test item."],
            choices: &["25% (100 out of 400)", "10% (100 out of 1,000)", "20% (100 out of 500)", "40%"],
            correct: 0,
            trap: Some(2),
            trap_label: Some("Denominator Error: 100/500 = 20% is P(Man | Choir), not P(Choir | Man)!"),
            norm_acc: 0.45,
            hints: &["First find the TOTAL number of men in the town (in choir + not in choir).", "Divide choir-men by total men."],
            summary: "Total men = 100 (choir) + 300 (non-choir) = 400. Of those 400 men, 100 are in the choir -> 100 / 400 = 25%.",
            bullets: &["Conditioning on 'Man' shrinks the denominator to 400 men.", "100 / 400 = 25%."],
            tip: "Always identify the exact conditioning group ('given X') — that group is your denominator.",
            bayes: None,
        },
        Spec {
            id: "num_02",
            code: "BNT #02",
            category: "Probabilistic Reasoning",
            prompt: "Imagine we are throwing a 5-sided die 50 times. On average, out of these 50 throws, how many times would this 5-sided die show an ODD number (1, 3, or 5)?",
            context: &["Berlin Numeracy Test — watch out for assuming 50/50 odd-even parity!"],
            choices: &["30", "25", "15", "20"],
            correct: 0,
            trap: Some(1),
            trap_label: Some("6-Sided Die Habit: People default to 50% (25) forgetting a 5-sided die has THREE odd faces (1, 3, 5) and only TWO even faces (2, 4)!"),
            norm_acc: 0.54,
            hints: &["Count the odd faces on {1, 2, 3, 4, 5}.", "3 out of 5 = 60%."],
            summary: "3 of the 5 faces (1, 3, 5) are odd, so 3/5 * 50 = 30 throws on average.",
            bullets: &["Faces = {1, 2, 3, 4, 5} -> 3 odd, 2 even.", "Expected count = 50 * (3/5) = 30."],
            tip: "Never import properties of familiar objects (like a 6-sided die) into a modified sample space.",
            bayes: None,
        },
        Spec {
            id: "num_03",
            code: "BIAS #01",
            category: "Probabilistic Reasoning",
            prompt: "Linda is 31, outspoken, and majored in philosophy. As a student, she was deeply concerned with discrimination and social justice. Which statement is MORE probable?",
            context: &["Tversky & Kahneman (1983) Conjunction Fallacy."],
            choices: &[
                "Linda is a bank teller.",
                "Linda is a bank teller and is active in the feminist movement.",
                "Both are equally probable.",
                "Cannot be compared without census data.",
            ],
            correct: 0,
            trap: Some(1),
            trap_label: Some("Conjunction Fallacy: Over 80% of people pick 'bank teller AND feminist' because it sounds more representative, even though A & B can NEVER be more probable than A alone!"),
            norm_acc: 0.25,
            hints: &["Every feminist bank teller is ALSO a bank teller.", "Can a subset (A AND B) ever be larger than its superset (A)?"],
            summary: "By the conjunction rule of probability, P(A and B) <= P(A) ALWAYS — regardless of how stereotypical B sounds.",
            bullets: &["Set {Bank Tellers AND Feminists} is strictly inside Set {Bank Tellers}.", "Adding a second requirement can only shrink or keep probability equal."],
            tip: "When a rich personality story pulls your intuition, strip the adjectives and check set inclusion: A vs. (A AND B).",
            bayes: None,
        },
        Spec {
            id: "num_04",
            code: "BIAS #02",
            category: "Probabilistic Reasoning",
            prompt: "Four cards sit on a table showing: [E]  [K]  [4]  [7]. Every card has a letter on one side and a number on the other. Rule to test: 'If a card has a VOWEL on one side, then it has an EVEN number on the other side.' Which cards MUST you flip to test this rule?",
            context: &["Wason (1966) Selection Task — classic falsification vs. confirmation test."],
            choices: &["E and 7", "E and 4", "E only", "E, 4, and 7"],
            correct: 0,
            trap: Some(1),
            trap_label: Some("Confirmation Bias Trap: ~90% of people flip E and 4 — but a consonant behind 4 does NOT violate 'Vowel -> Even'! You need to check 7 for a hidden vowel."),
            norm_acc: 0.18,
            hints: &["Ask which cards could POSSIBLY BREAK the rule 'Vowel -> Even'.", "What would violate the rule on the back of [4]? Nothing! What about the back of [7]?"],
            summary: "Only [E] (might have an odd number behind it) and [7] (might have a vowel behind it) can falsify 'If Vowel -> Even'.",
            bullets: &["[E] (P): if odd on back -> RULE BROKEN. Must flip.", "[K] (not P): rule says nothing about consonants. Skip.", "[4] (Q): consonant behind 4 is allowed! Skip.", "[7] (not Q): if vowel on back -> RULE BROKEN. Must flip."],
            tip: "To test 'If P then Q', always check P and NOT-Q — seek potential counterexamples, not confirming instances.",
            bayes: None,
        },
        Spec {
            id: "num_05",
            code: "BIAS #03",
            category: "Probabilistic Reasoning",
            prompt: "In the Monty Hall game, there are 3 doors: 1 hides a car, 2 hide goats. You pick Door 1. The host (who KNOWS where the car is) opens Door 3 to show a goat, and offers to let you switch to Door 2. What should you do?",
            context: &["Conditional probability update from informed host action."],
            choices: &[
                "Switch to Door 2 (2/3 chance to win)",
                "Stay or switch — both are 50/50 now",
                "Stay with Door 1 (2/3 chance to win)",
                "Switch only if you feel unlucky",
            ],
            correct: 0,
            trap: Some(1),
            trap_label: Some("Uniformity Illusion: Seeing 2 closed doors makes it feel 50/50, ignoring that the host's choice wasn't random!"),
            norm_acc: 0.32,
            hints: &["Your original pick had a 1/3 chance of being right, and a 2/3 chance of being wrong.", "If your first pick was wrong (2/3 of the time), where MUST the car be after the host eliminates the other goat?"],
            summary: "Switching wins 2/3 of the time: the host funnels the entire 2/3 probability of the two unchosen doors onto the single remaining door.",
            bullets: &["If you picked Car (1/3): switching loses.", "If you picked Goat A or B (2/3): host MUST reveal the other goat, so switching wins 100% of those 2/3 cases."],
            tip: "Imagine 100 doors: you pick 1, host opens 98 goats leaving 1 other door — switching obviously wins 99/100 times!",
            bayes: None,
        },
        Spec {
            id: "num_06",
            code: "BIAS #04",
            category: "Probabilistic Reasoning",
            prompt: "Hospital A delivers ~45 babies per day. Hospital B delivers ~15 babies per day. Over a full year, which hospital records MORE days where over 60% of babies born that day were boys?",
            context: &["Tversky & Kahneman (1974) Law of Small Numbers."],
            choices: &[
                "The smaller hospital (Hospital B)",
                "The larger hospital (Hospital A)",
                "About the same at both hospitals",
                "Hospital A in winter, B in summer",
            ],
            correct: 0,
            trap: Some(2),
            trap_label: Some("Sample-Size Insensitivity: Most people think both have the same 50% rate, forgetting small samples fluctuate much more wildly!"),
            norm_acc: 0.28,
            hints: &["Think about flipping a coin 4 times vs. 400 times: which is more likely to land >60% heads?"],
            summary: "Smaller daily sample sizes (15 vs. 45) have much higher variance around 50%, so extreme days (>60% boys) happen far more often at Hospital B.",
            bullets: &["Standard deviation shrinks by 1 / sqrt(n).", "Large samples hug the 50% average tightly; small samples produce more extreme outliers."],
            tip: "Whenever you see extreme rates (top-performing tiny schools, tiny counties with extreme health stats), check sample size n first!",
            bayes: None,
        },
        Spec {
            id: "num_07",
            code: "BIAS #05",
            category: "Probabilistic Reasoning",
            prompt: "Two treatments for kidney stones are compared. Treatment A beats Treatment B for SMALL stones (93% vs 87%) AND beats Treatment B for LARGE stones (73% vs 69%). Yet overall, Treatment B has a higher combined cure rate (83% vs 78%). Is this mathematically possible?",
            context: &["Simpson's Paradox — confounding variable check."],
            choices: &[
                "Yes — if Treatment A was mostly given to harder (large-stone) cases",
                "No — there must be an arithmetic error in the totals",
                "Only if the sample sizes were identical in every group",
                "No — a weighted average cannot reverse both subgroup inequalities",
            ],
            correct: 0,
            trap: Some(1),
            trap_label: Some("Aggregation Fallacy: Intuitively, winning in EVERY subgroup feels like it must win overall — unless group weights are skewed!"),
            norm_acc: 0.41,
            hints: &["Suppose doctors gave Treatment A mostly to severe large-stone cases (73% cure) and Treatment B mostly to easy small-stone cases (87% cure)."],
            summary: "Yes! This is real clinical data (Charig et al., 1986) demonstrating Simpson's Paradox: unequal severity mix reverses the overall average.",
            bullets: &["A treated mostly large stones (harder) -> overall average pulled toward 73%.", "B treated mostly small stones (easier) -> overall average pulled toward 87%."],
            tip: "Never trust an aggregated percentage without checking whether a hidden confounder (like case severity) skewed the subgroup sizes.",
            bayes: None,
        },
        Spec {
            id: "num_08",
            code: "BAYES #04",
            category: "Bayesian & Base-Rate",
            prompt: "A factory runs 2 assembly lines. Line 1 builds 30% of phones with a 2% defect rate. Line 2 builds 70% of phones with a 1% defect rate. You pull a random DEFECTIVE phone. What is the probability it came from Line 1?",
            context: &["Use 1,000 phones to trace defects from each line."],
            choices: &["About 46% (6 out of 13)", "67% (2/3)", "30%", "About 60%"],
            correct: 0,
            trap: Some(1),
            trap_label: Some("Ratio Shortcut Trap: Comparing only defect rates (2% vs 1% -> 2/3) ignores that Line 2 produces more than twice as many phones!"),
            norm_acc: 0.35,
            hints: &["Out of 1,000 phones: Line 1 makes 300 (6 defective); Line 2 makes 700 (7 defective)."],
            summary: "Out of 1,000 phones, Line 1 produces 6 defects and Line 2 produces 7 defects -> 6 / 13 ≈ 46.2%.",
            bullets: &["Line 1 defects: 2% of 300 = 6.", "Line 2 defects: 1% of 700 = 7.", "P(Line 1 | Defect) = 6 / (6 + 7) = 6 / 13 ≈ 46.2%."],
            tip: "Even a 'cleaner' high-volume line can generate MORE total defects than a dirtier low-volume line.",
            bayes: Some(BayesTree {
                population: 1000,
                population_label: "1,000 Manufactured Phones".into(),
                pos_label: "Line 1 (30%)".into(),
                neg_label: "Line 2 (70%)".into(),
                pos_count: 300,
                neg_count: 700,
                tp_label: "Defective (2%)".into(),
                fn_label: "OK (98%)".into(),
                fp_label: "Defective (1%)".into(),
                tn_label: "OK (99%)".into(),
                tp_count: 6,
                fn_count: 294,
                fp_count: 7,
                tn_count: 693,
                formula_line: "P(Line 1 | Defective) = 6 / (6 + 7) = 6 / 13 ≈ 46.2%".into(),
            }),
        },
        Spec {
            id: "crt_09",
            code: "CRT-2 #03",
            category: "Cognitive Reflection (CRT)",
            prompt: "Emily's father has three daughters. The first two are named April and May. What is the third daughter's name?",
            context: &["Thomson & Oppenheimer (2016) CRT-2 verbal reflection trap."],
            choices: &["Emily", "June", "March", "July"],
            correct: 0,
            trap: Some(1),
            trap_label: Some("Semantic Priming Trap: 'April, May...' strongly primes 'June', overriding 'Emily's father'!"),
            norm_acc: 0.58,
            hints: &["Re-read the very first two words of the question."],
            summary: "The riddle starts with 'Emily's father' — so the third daughter is Emily!",
            bullets: &["April, May, and Emily are the three daughters."],
            tip: "Strong sequence priming (like months of the year) hijacks attention away from earlier premises.",
            bayes: None,
        },
    ];

    specs
        .into_iter()
        .map(|s| {
            let perm = deterministic_shuffle_indices(s.choices.len(), s.id);
            let choices: Vec<String> = perm.iter().map(|&idx| s.choices[idx].into()).collect();
            let correct_index = perm.iter().position(|&idx| idx == s.correct).unwrap_or(0);
            let trap_index = s
                .trap
                .and_then(|t| perm.iter().position(|&idx| idx == t));
            QuestionItem {
                id: format!("crt_bayes:{}", s.id),
                domain: CognitiveDomain::LogicBayes,
                bank_id: "crt_bayes".into(),
                bank_name: "Rationality, CRT & Bayesian Traps".into(),
                display_code: s.code.into(),
                payload: QuestionPayload::TextChoice {
                    prompt: s.prompt.into(),
                    context_lines: s.context.iter().map(|x| (*x).into()).collect(),
                    choices,
                    correct_index,
                    euler: None,
                    bayes: s.bayes,
                    intuitive_trap_index: trap_index,
                    trap_label: s.trap_label.map(|x| x.into()),
                },
                difficulty: (1.0 - s.norm_acc).clamp(0.15, 0.92),
                norm_accuracy: Some(s.norm_acc),
                norm_rt_ms: Some(18000.0),
                norm_n: Some(300),
                dimensionality: Some(2),
                rule_category: s.category.into(),
                rule_tags: vec![s.category.into(), "Dual-Process / System 2".into()],
                hints: s.hints.iter().map(|x| (*x).into()).collect(),
                explanation: ItemExplanation {
                    summary: s.summary.into(),
                    rule_bullets: s.bullets.iter().map(|x| (*x).into()).collect(),
                    distractor_notes: Vec::new(),
                    study_tip: s.tip.into(),
                    citation: CRT_BAYES_CITATION.into(),
                },
            }
        })
        .collect()
}

pub fn load_wason_items() -> Vec<QuestionItem> {
    struct WSpec {
        id: &'static str,
        title: &'static str,
        seed: [i32; 3],
        kind: WasonRuleKind,
        candidates: [&'static str; 6],
        correct: usize,
        diagnostics: [([i32; 3], bool); 6],
        diff: f32,
        hints: [&'static str; 3],
    }

    let specs = vec![
        WSpec {
            id: "01",
            title: "Classic Wason 2-4-6",
            seed: [2, 4, 6],
            kind: WasonRuleKind::StrictlyAscending,
            candidates: [
                "Any strictly ascending numbers (a < b < c)",
                "Consecutive even numbers (+2 each time)",
                "Any three even numbers in ascending order",
                "Constant arithmetic progression (b - a == c - b)",
                "All positive integers summing to an even number",
                "Third number equals the sum of the first two",
            ],
            correct: 0,
            diagnostics: [
                ([1, 2, 3], true),
                ([1, 5, 99], true),
                ([2, 4, 4], false),
                ([-5, 0, 1], true),
                ([6, 4, 2], false),
                ([10, 20, 30], true),
            ],
            diff: 0.45,
            hints: [
                "Try breaking your initial hypothesis ('even +2') with odd numbers or uneven gaps!",
                "Test a triple you expect to FAIL (like 1, 2, 3 or -3, 0, 100) — falsification reveals the true boundary.",
                "Test equal numbers like (2, 4, 4) vs. descending like (6, 4, 2).",
            ],
        },
        WSpec {
            id: "02",
            title: "Parity Invariant",
            seed: [2, 8, 4],
            kind: WasonRuleKind::AllEven,
            candidates: [
                "All three numbers are even",
                "All three numbers are positive multiples of 2 in order",
                "Sum of the three numbers is even",
                "At least two numbers are even",
                "All three numbers are positive and less than 10",
                "Middle number is greater than both ends",
            ],
            correct: 0,
            diagnostics: [
                ([0, -2, 10], true),
                ([1, 3, 4], false),
                ([2, 2, 2], true),
                ([1, 2, 3], false),
                ([100, 4, -8], true),
                ([2, 4, 5], false),
            ],
            diff: 0.30,
            hints: [
                "Notice the seed [2, 8, 4] is NOT ascending — order might not matter at all.",
                "Test negative even numbers and zero, plus a triple with two odds and one even (sum still even!).",
                "Check if a single odd number anywhere breaks the rule.",
            ],
        },
        WSpec {
            id: "03",
            title: "Arithmetic Ladder",
            seed: [3, 6, 9],
            kind: WasonRuleKind::ConstantStep,
            candidates: [
                "Ascending arithmetic progression (equal positive steps)",
                "All three numbers are multiples of 3",
                "Any strictly ascending numbers",
                "Second number is double the first",
                "Any constant step (ascending or descending)",
                "All three numbers are odd or multiples of 3",
            ],
            correct: 0,
            diagnostics: [
                ([1, 2, 3], true),
                ([10, 20, 30], true),
                ([3, 6, 12], false),
                ([9, 6, 3], false),
                ([-4, 0, 4], true),
                ([5, 5, 5], false),
            ],
            diff: 0.50,
            hints: [
                "Test non-multiples of 3 with equal spacing like (1, 2, 3) and uneven ascending like (1, 2, 5).",
                "Test descending equal spacing like (9, 6, 3) and flat (5, 5, 5).",
                "Compare (b - a) against (c - b) and check sign.",
            ],
        },
        WSpec {
            id: "04",
            title: "Endpoints Only",
            seed: [1, 5, 9],
            kind: WasonRuleKind::FirstLessThanThird,
            candidates: [
                "First number is strictly less than the third (a < c)",
                "Strictly ascending (a < b < c)",
                "All three numbers are odd",
                "Ascending arithmetic progression",
                "Middle number is between the first and third",
                "All three numbers are positive",
            ],
            correct: 0,
            diagnostics: [
                ([1, 99, 2], true),
                ([5, 0, 6], true),
                ([4, 2, 4], false),
                ([3, 10, 2], false),
                ([-10, 50, -1], true),
                ([0, 0, 1], true),
            ],
            diff: 0.72,
            hints: [
                "What if the middle number is huge or negative — does the middle number even matter?",
                "Test (1, 100, 2) and (5, -50, 6)!",
                "Compare only the first and third numbers.",
            ],
        },
        WSpec {
            id: "05",
            title: "Hidden Ceiling",
            seed: [2, 4, 6],
            kind: WasonRuleKind::SumUnderTwenty,
            candidates: [
                "Sum of the three numbers is strictly less than 20",
                "Any strictly ascending numbers",
                "All three numbers are under 10",
                "All three numbers are even and positive",
                "Third number is less than 20",
                "Average of the three numbers is under 10",
            ],
            correct: 0,
            diagnostics: [
                ([10, 5, 4], true),
                ([10, 5, 5], false),
                ([50, -40, 0], true),
                ([7, 7, 7], false),
                ([19, 0, 0], true),
                ([8, 9, 10], false),
            ],
            diff: 0.78,
            hints: [
                "Same seed [2, 4, 6] as classic Wason, totally different rule! Test large ascending numbers like (10, 20, 30).",
                "Test descending small numbers like (6, 4, 2) and check where the cutoff sits.",
                "Test boundary sums around 19 vs. 20!",
            ],
        },
        WSpec {
            id: "06",
            title: "Sign Gate",
            seed: [4, 1, 9],
            kind: WasonRuleKind::AllPositive,
            candidates: [
                "All three numbers are strictly positive (> 0)",
                "All three numbers are non-negative (>= 0)",
                "Sum of the three numbers is positive",
                "All three numbers are single digits",
                "First and third numbers are greater than the middle",
                "All three numbers are distinct",
            ],
            correct: 0,
            diagnostics: [
                ([1, 1, 1], true),
                ([0, 5, 9], false),
                ([100, 200, 300], true),
                ([-1, 50, 50], false),
                ([3, 2, 1], true),
                ([1, 2, 0], false),
            ],
            diff: 0.25,
            hints: [
                "Test zero and negative numbers to find the exact boundary.",
                "Test duplicates like (1, 1, 1) and large numbers like (100, 200, 300).",
                "Does 0 pass or fail?",
            ],
        },
        WSpec {
            id: "07",
            title: "Accelerating Climb",
            seed: [1, 2, 5],
            kind: WasonRuleKind::AscendingDiffIncreasing,
            candidates: [
                "Strictly ascending with growing gap (c - b > b - a > 0)",
                "Any strictly ascending triple",
                "All three numbers are positive integers",
                "Second gap is at least double the first",
                "Third number exceeds the sum of the first two",
                "Geometric progression",
            ],
            correct: 0,
            diagnostics: [
                ([0, 1, 3], true),
                ([1, 2, 3], false),
                ([10, 11, 13], true),
                ([1, 5, 6], false),
                ([-10, -8, -5], true),
                ([2, 4, 6], false),
            ],
            diff: 0.74,
            hints: [
                "Test steady steps like (1, 2, 3) and (2, 4, 6) — notice they FAIL!",
                "Test (10, 11, 13) vs (10, 12, 13) to compare the two gaps.",
                "Look at the first gap (b - a) vs the second gap (c - b).",
            ],
        },
        WSpec {
            id: "08",
            title: "Balanced Midpoint",
            seed: [2, 5, 8],
            kind: WasonRuleKind::MiddleIsAverage,
            candidates: [
                "Middle number equals the average of the first and third (a + c == 2b)",
                "Strictly ascending arithmetic progression",
                "All three numbers are positive with constant step",
                "Sum of all three numbers is a multiple of 3",
                "First plus second equals third plus one",
                "First and third have the same parity",
            ],
            correct: 0,
            diagnostics: [
                ([8, 5, 2], true),
                ([4, 4, 4], true),
                ([-2, 0, 2], true),
                ([1, 2, 4], false),
                ([1, 3, 5], true),
                ([3, 6, 12], false),
            ],
            diff: 0.60,
            hints: [
                "Test reversed order (8, 5, 2) and constant (4, 4, 4) — do they still pass?",
                "Compare (a + c) with (2 * b).",
                "Order (ascending vs descending) doesn't matter as long as the middle sits halfway between the ends.",
            ],
        },
        WSpec {
            id: "09",
            title: "Alternating Rhythm",
            seed: [1, 2, 3],
            kind: WasonRuleKind::AlternatingParity,
            candidates: [
                "Parity alternates (odd-even-odd or even-odd-even)",
                "Consecutive integers (+1 each time)",
                "Any strictly ascending numbers",
                "Sum of the three numbers is even",
                "At least one even and one odd number",
                "All three numbers are distinct",
            ],
            correct: 0,
            diagnostics: [
                ([2, 1, 2], true),
                ([10, 3, -4], true),
                ([1, 3, 5], false),
                ([2, 4, 6], false),
                ([5, 0, 7], true),
                ([1, 2, 4], false),
            ],
            diff: 0.68,
            hints: [
                "Test (1, 3, 5) and (2, 4, 6) — both ascending, yet both FAIL!",
                "Test (2, 1, 2) and (10, 3, -4) to check odd/even alternation.",
                "Look at whether adjacent entries have different remainders mod 2.",
            ],
        },
        WSpec {
            id: "10",
            title: "Parity Total",
            seed: [1, 3, 4],
            kind: WasonRuleKind::SumIsEven,
            candidates: [
                "Sum of the three numbers is even",
                "Third number equals the sum of the first two",
                "Exactly two numbers are odd and one is even",
                "All three numbers are ascending",
                "Last number is even",
                "All three numbers are positive",
            ],
            correct: 0,
            diagnostics: [
                ([2, 2, 2], true),
                ([1, 1, 1], false),
                ([0, 0, 0], true),
                ([5, 3, 2], true),
                ([2, 4, 5], false),
                ([-3, -1, 0], true),
            ],
            diff: 0.56,
            hints: [
                "Does a + b = c have to hold? Test (5, 3, 2) and (2, 2, 2)!",
                "Test triples with 0, 1, 2, and 3 odd numbers.",
                "Add the three numbers together and check if the sum is divisible by 2.",
            ],
        },
        WSpec {
            id: "11",
            title: "Dominating Tail",
            seed: [2, 3, 7],
            kind: WasonRuleKind::LastExceedsSumOfFirstTwo,
            candidates: [
                "Third number is strictly greater than a + b (c > a + b)",
                "All three numbers are prime",
                "Strictly ascending numbers",
                "Third number is greater than both a and b",
                "Third number equals a + b + 2",
                "Sum of the three numbers is greater than 10",
            ],
            correct: 0,
            diagnostics: [
                ([4, 4, 9], true),
                ([4, 4, 8], false),
                ([10, 1, 12], true),
                ([3, 5, 7], false),
                ([-5, 2, 0], true),
                ([1, 2, 3], false),
            ],
            diff: 0.58,
            hints: [
                "Test (1, 2, 3) vs (1, 2, 4) — right at the boundary!",
                "Test (4, 4, 9) vs (4, 4, 8) and non-ascending first two like (10, 1, 12).",
                "Compare c directly against (a + b).",
            ],
        },
        WSpec {
            id: "12",
            title: "No Repeats Allowed",
            seed: [7, 2, 5],
            kind: WasonRuleKind::AllDistinct,
            candidates: [
                "All three numbers are distinct (no duplicates)",
                "All three numbers are positive and less than 10",
                "All three numbers are prime",
                "Sum is greater than 10",
                "No two numbers differ by 1",
                "First number is largest",
            ],
            correct: 0,
            diagnostics: [
                ([-1, 0, 1], true),
                ([3, 3, 5], false),
                ([4, 8, 4], false),
                ([100, 1, 50], true),
                ([0, 0, 0], false),
                ([9, 10, 11], true),
            ],
            diff: 0.34,
            hints: [
                "Test negative numbers, composites, and repeated digits like (3, 3, 5).",
                "Check if repeating ANY two positions fails.",
                "Only uniqueness across the three slots matters.",
            ],
        },
    ];

    specs
        .into_iter()
        .map(|s| {
            let perm = deterministic_shuffle_indices(s.candidates.len(), s.title);
            let candidate_descriptions: Vec<String> =
                perm.iter().map(|&idx| s.candidates[idx].into()).collect();
            let correct_candidate = perm.iter().position(|&idx| idx == s.correct).unwrap_or(0);
            QuestionItem {
                id: format!("wason:{}", s.id),
                domain: CognitiveDomain::DiscoveryPlanning,
                bank_id: "wason_246".into(),
                bank_name: "Wason 2-4-6 Scientific Discovery Lab".into(),
                display_code: format!("WASON #{}", s.id),
                payload: QuestionPayload::WasonDiscovery(WasonRuleSpec {
                    title: s.title.into(),
                    seed: s.seed,
                    rule_kind: s.kind,
                    candidate_descriptions,
                    correct_candidate,
                    diagnostic_triples: s.diagnostics.to_vec(),
                }),
                difficulty: s.diff,
                norm_accuracy: Some((1.0 - s.diff).clamp(0.20, 0.85)),
                norm_rt_ms: Some(45000.0),
                norm_n: Some(29),
                dimensionality: Some(3),
                rule_category: "Scientific Hypothesis Testing".into(),
                rule_tags: vec![
                    "Wason 2-4-6".into(),
                    "Falsification".into(),
                    "Rule Induction".into(),
                ],
                hints: s.hints.iter().map(|x| (*x).into()).collect(),
                explanation: ItemExplanation {
                    summary: format!(
                        "Hidden Rule ({}): {}",
                        s.title, s.candidates[s.correct]
                    ),
                    rule_bullets: vec![
                        format!(
                            "Seed triple: ({}, {}, {}) -> Fits Rule.",
                            s.seed[0], s.seed[1], s.seed[2]
                        ),
                        format!("True rule: {}", s.candidates[s.correct]),
                        "In Wason (1960), only ~20% of participants discovered the true rule on their first announcement because most tested confirming triples instead of falsifying edge cases.".into(),
                    ],
                    distractor_notes: Vec::new(),
                    study_tip: "Good scientists try to DISPROVE their favorite theory: if you think the rule is 'even +2', test (1, 2, 3) or (6, 4, 2) immediately — a surprising 'Fits' widens your hypothesis in one shot!".into(),
                    citation: WASON_CITATION.into(),
                },
            }
        })
        .collect()
}

pub fn solve_tol_bfs(
    caps: [usize; 3],
    start: &[Vec<u8>; 3],
    goal: &[Vec<u8>; 3],
) -> Option<Vec<(usize, usize)>> {
    if start == goal {
        return Some(Vec::new());
    }
    let mut visited: HashMap<[Vec<u8>; 3], ([Vec<u8>; 3], (usize, usize))> = HashMap::new();
    let mut queue: VecDeque<[Vec<u8>; 3]> = VecDeque::new();
    queue.push_back(start.clone());

    while let Some(cur) = queue.pop_front() {
        for from in 0..3 {
            if cur[from].is_empty() {
                continue;
            }
            for to in 0..3 {
                if from == to || cur[to].len() >= caps[to] {
                    continue;
                }
                let mut next = cur.clone();
                if let Some(ball) = next[from].pop() {
                    next[to].push(ball);
                }
                if &next == start || visited.contains_key(&next) {
                    continue;
                }
                visited.insert(next.clone(), (cur.clone(), (from, to)));
                if &next == goal {
                    let mut path = Vec::new();
                    let mut trace = next;
                    while &trace != start {
                        let (prev, mv) = visited.get(&trace)?;
                        path.push(*mv);
                        trace = prev.clone();
                    }
                    path.reverse();
                    return Some(path);
                }
                queue.push_back(next);
            }
        }
    }
    None
}

pub fn load_tol_items() -> Vec<QuestionItem> {
    let caps3 = [3usize, 2, 1];
    let start3: [Vec<u8>; 3] = [vec![0, 1], vec![2], vec![]];

    let normed_goals: &[(&str, [Vec<u8>; 3], f32)] = &[
        ("TOL-N01 (2-Move)", [vec![0], vec![2, 1], vec![]], 0.94),
        ("TOL-N02 (2-Move)", [vec![0], vec![2], vec![1]], 0.92),
        ("TOL-N03 (3-Move)", [vec![0, 2], vec![1], vec![]], 0.85),
        ("TOL-N04 (3-Move)", [vec![2, 0], vec![], vec![1]], 0.82),
        ("TOL-N05 (4-Move)", [vec![0, 2, 1], vec![], vec![]], 0.74),
        ("TOL-N06 (4-Move)", [vec![2, 1], vec![0], vec![]], 0.70),
        ("TOL-N07 (4-Move)", [vec![1, 2], vec![0], vec![]], 0.68),
        ("TOL-N08 (4-Move)", [vec![2, 0, 1], vec![], vec![]], 0.65),
        ("TOL-N09 (5-Move)", [vec![1, 0, 2], vec![], vec![]], 0.56),
        ("TOL-N10 (5-Move)", [vec![1, 2, 0], vec![], vec![]], 0.52),
        ("TOL-N11 (5-Move)", [vec![2, 1, 0], vec![], vec![]], 0.48),
        ("TOL-N12 (5-Move)", [vec![1, 0], vec![2], vec![]], 0.50),
    ];

    let mut items = Vec::new();
    for (idx, (label, goal, norm_acc)) in normed_goals.iter().enumerate() {
        let Some(path) = solve_tol_bfs(caps3, &start3, goal) else {
            continue;
        };
        let opt = path.len();
        let difficulty = ((opt as f32 - 1.0) / 7.0).clamp(0.12, 0.92);
        let path_desc: Vec<String> = path
            .iter()
            .enumerate()
            .map(|(step, (f, t))| format!("Move {}: Peg {} -> Peg {}", step + 1, f + 1, t + 1))
            .collect();

        items.push(QuestionItem {
            id: format!("tol:norm_{:02}", idx + 1),
            domain: CognitiveDomain::DiscoveryPlanning,
            bank_id: "tower_of_london".into(),
            bank_name: "Tower of London (Executive Planning)".into(),
            display_code: (*label).into(),
            payload: QuestionPayload::TowerOfLondon(TolSpec {
                peg_capacities: caps3,
                start: start3.clone(),
                goal: goal.clone(),
                optimal_moves: opt,
                optimal_path: path,
                is_normed: true,
            }),
            difficulty,
            norm_accuracy: Some(*norm_acc),
            norm_rt_ms: Some((opt as f32) * 3200.0),
            norm_n: Some(120),
            dimensionality: Some(opt as u8),
            rule_category: format!("Tower of London ({}-Move Plan)", opt),
            rule_tags: vec![
                "Executive Planning".into(),
                format!("Optimal: {} moves", opt),
                "Shallice / Krikorian Normed".into(),
            ],
            hints: vec![
                format!("This puzzle can be solved in exactly {} moves. Plan the BOTTOM ball on Peg 1 first!", opt),
                format!("First optimal move: Peg {} -> Peg {}.", path_desc.first().map(|s| s.as_str()).unwrap_or(""), ""),
                "Look for subgoals: temporarily park a blocking ball on the 1-slot Peg 3 so you can free the base ball.".into(),
            ]
            .into_iter()
            .enumerate()
            .map(|(hi, s)| {
                if hi == 1 {
                    format!("First optimal move: {}.", path_desc.first().cloned().unwrap_or_default())
                } else {
                    s
                }
            })
            .collect(),
            explanation: ItemExplanation {
                summary: format!(
                    "Optimal plan requires exactly {} moves (Peg capacities: 3, 2, 1).",
                    opt
                ),
                rule_bullets: path_desc,
                distractor_notes: Vec::new(),
                study_tip: "In Tower of London, always work backward from the deepest target ball on the tallest peg — never move a ball without knowing where it clears space.".into(),
                citation: TOL_CITATION.into(),
            },
        });
    }

    let caps4 = [4usize, 3, 2];
    let proc_cases: &[([Vec<u8>; 3], [Vec<u8>; 3])] = &[
        ([vec![0, 1, 2], vec![3], vec![]], [vec![3, 2], vec![1, 0], vec![]]),
        ([vec![0, 1], vec![2, 3], vec![]], [vec![3, 1, 0], vec![], vec![2]]),
        ([vec![2, 0], vec![1], vec![3]], [vec![0, 3, 2, 1], vec![], vec![]]),
        ([vec![1, 2, 3], vec![], vec![0]], [vec![0, 3], vec![2], vec![1]]),
        ([vec![0, 2], vec![3, 1], vec![]], [vec![1, 3, 0], vec![2], vec![]]),
        ([vec![3, 2, 1, 0], vec![], vec![]], [vec![0, 1, 2, 3], vec![], vec![]]),
        ([vec![0, 3], vec![1, 2], vec![]], [vec![2, 1, 3, 0], vec![], vec![]]),
        ([vec![1, 0], vec![3], vec![2]], [vec![2, 3, 1], vec![0], vec![]]),
    ];

    for (idx, (start, goal)) in proc_cases.iter().enumerate() {
        let Some(path) = solve_tol_bfs(caps4, start, goal) else {
            continue;
        };
        let opt = path.len();
        let difficulty = (0.45 + (opt as f32 / 14.0)).clamp(0.45, 0.96);
        let path_desc: Vec<String> = path
            .iter()
            .enumerate()
            .map(|(step, (f, t))| format!("Move {}: Peg {} -> Peg {}", step + 1, f + 1, t + 1))
            .collect();
        let first_move = path_desc.first().cloned().unwrap_or_default();

        items.push(QuestionItem {
            id: format!("tol:proc4_{:02}", idx + 1),
            domain: CognitiveDomain::DiscoveryPlanning,
            bank_id: "tower_of_london".into(),
            bank_name: "Tower of London (Executive Planning)".into(),
            display_code: format!("TOL-4B #{:02} ({}-Move)", idx + 1, opt),
            payload: QuestionPayload::TowerOfLondon(TolSpec {
                peg_capacities: caps4,
                start: start.clone(),
                goal: goal.clone(),
                optimal_moves: opt,
                optimal_path: path,
                is_normed: false,
            }),
            difficulty,
            norm_accuracy: None,
            norm_rt_ms: Some((opt as f32) * 3500.0),
            norm_n: None,
            dimensionality: Some(opt as u8),
            rule_category: "Tower of London (4-Ball Advanced)".into(),
            rule_tags: vec![
                "Executive Planning".into(),
                format!("Optimal: {} moves", opt),
                "Procedural 4-Ball".into(),
            ],
            hints: vec![
                format!("Exact BFS shortest path is {} moves (Peg capacities: 4, 3, 2).", opt),
                format!("Start with {}.", first_move),
                "Clear the deepest ball required on Peg 1 before stacking the upper balls.".into(),
            ],
            explanation: ItemExplanation {
                summary: format!(
                    "4-Ball Extended Tower of London — BFS-verified shortest solution takes {} moves.",
                    opt
                ),
                rule_bullets: path_desc,
                distractor_notes: Vec::new(),
                study_tip: "With 4 balls, look 2–3 moves ahead for 'counter-intuitive' moves that temporarily pull a ball OFF its target peg so the ball underneath can settle first.".into(),
                citation: TOL_CITATION.into(),
            },
        });
    }

    items
}

pub fn load_all_builtin_banks() -> (Vec<BankInfo>, Vec<QuestionItem>) {
    let rat = load_rat_items();
    let syl = load_syllogism_items();
    let crt = load_rationality_bayes_items();
    let wason = load_wason_items();
    let tol = load_tol_items();

    let infos = vec![
        BankInfo {
            id: "rat_144".into(),
            domain: CognitiveDomain::WordInsight,
            name: "Compound Remote Associates (Bowden & Jung-Beeman, 2003)".into(),
            short_name: "RAT-144".into(),
            description: "All 144 classic human-normed 3-word English insight problems. Find the single word that forms a compound or phrase with all three cues.".into(),
            citation: RAT_CITATION.into(),
            license: "Published research norms (built-in, instant-ready)".into(),
            source_url: "https://github.com/schatzju/RAT_research".into(),
            installed: true,
            built_in: true,
            downloadable: false,
            size_hint: "Built-in".into(),
            item_count: rat.len(),
            data_dir: PathBuf::new(),
        },
        BankInfo {
            id: "ccobra_syllogisms".into(),
            domain: CognitiveDomain::LogicBayes,
            name: "CCOBRA 64 Canonical Syllogisms (Khemlani & Ragni)".into(),
            short_name: "Syllogisms".into(),
            description: "All 64 Aristotelian syllogistic forms with empirical human norms (N=139/item), real belief/atmosphere traps, and visual Euler circle explanations.".into(),
            citation: SYLLOGISM_CITATION.into(),
            license: "Open research dataset (CCOBRA / built-in)".into(),
            source_url: "https://github.com/CognitiveComputationLab/ccobra".into(),
            installed: true,
            built_in: true,
            downloadable: false,
            size_hint: "Built-in".into(),
            item_count: syl.len(),
            data_dir: PathBuf::new(),
        },
        BankInfo {
            id: "crt_bayes".into(),
            domain: CognitiveDomain::LogicBayes,
            name: "Rationality, CRT & Bayesian Traps".into(),
            short_name: "CRT & Bayes".into(),
            description: "Cognitive Reflection Test (CRT / CRT-2 / Toplak), Berlin Numeracy, Wason Selection, Monty Hall, Simpson's Paradox, and Bayesian base-rate problems with visual natural-frequency trees.".into(),
            citation: CRT_BAYES_CITATION.into(),
            license: "Published cognitive science items (built-in)".into(),
            source_url: String::new(),
            installed: true,
            built_in: true,
            downloadable: false,
            size_hint: "Built-in".into(),
            item_count: crt.len(),
            data_dir: PathBuf::new(),
        },
        BankInfo {
            id: "wason_246".into(),
            domain: CognitiveDomain::DiscoveryPlanning,
            name: "Wason 2-4-6 Scientific Discovery Lab".into(),
            short_name: "Wason 2-4-6".into(),
            description: "Interactive hypothesis-testing lab: propose number triples to probe hidden rules, overcome confirmation bias, and verify your theory on 6 diagnostic edge cases.".into(),
            citation: WASON_CITATION.into(),
            license: "Classic cognitive paradigm (built-in)".into(),
            source_url: String::new(),
            installed: true,
            built_in: true,
            downloadable: false,
            size_hint: "Built-in".into(),
            item_count: wason.len(),
            data_dir: PathBuf::new(),
        },
        BankInfo {
            id: "tower_of_london".into(),
            domain: CognitiveDomain::DiscoveryPlanning,
            name: "Tower of London (Executive Planning)".into(),
            short_name: "Tower of London".into(),
            description: "12 classic Shallice/Krikorian normed 3-ball planning puzzles (2–5 moves) plus 8 advanced 4-ball BFS-optimal puzzles with step-by-step shortest-path replay.".into(),
            citation: TOL_CITATION.into(),
            license: "Classic cognitive paradigm (built-in)".into(),
            source_url: String::new(),
            installed: true,
            built_in: true,
            downloadable: false,
            size_hint: "Built-in".into(),
            item_count: tol.len(),
            data_dir: PathBuf::new(),
        },
    ];

    let mut items = Vec::with_capacity(rat.len() + syl.len() + crt.len() + wason.len() + tol.len());
    items.extend(rat);
    items.extend(syl);
    items.extend(crt);
    items.extend(wason);
    items.extend(tol);
    (infos, items)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verify_all_builtin_cognitive_banks() {
        let (infos, items) = load_all_builtin_banks();
        assert_eq!(infos.len(), 5);
        assert_eq!(load_rat_items().len(), 144);
        assert_eq!(load_syllogism_items().len(), 64);
        assert!(load_rationality_bayes_items().len() >= 18);
        assert_eq!(load_wason_items().len(), 12);
        assert_eq!(load_tol_items().len(), 20);
        assert!(items.len() >= 258);

        for item in load_wason_items() {
            if let QuestionPayload::WasonDiscovery(spec) = item.payload {
                assert!(spec.rule_kind.matches(spec.seed), "seed failed for {}", spec.title);
                for (t, expected) in spec.diagnostic_triples {
                    assert_eq!(spec.rule_kind.matches(t), expected, "diag mismatch for {}", spec.title);
                }
            }
        }

        for item in load_tol_items() {
            if let QuestionPayload::TowerOfLondon(spec) = item.payload {
                let mut pegs = spec.start.clone();
                for (from, to) in &spec.optimal_path {
                    assert!(pegs[*to].len() < spec.peg_capacities[*to]);
                    let b = pegs[*from].pop().unwrap();
                    pegs[*to].push(b);
                }
                assert_eq!(pegs, spec.goal);
                assert_eq!(spec.optimal_path.len(), spec.optimal_moves);
            }
        }
    }
}
