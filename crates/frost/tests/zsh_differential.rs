//! Differential expansion corpus — frost vs the real `zsh --no-rcs`.
//!
//! Unlike `param_expansion.rs` (which bakes a captured zsh 5.9 oracle into
//! the source as a string literal), every row here is run through BOTH
//! shells at test time and their stdout compared byte-for-byte. A baked
//! oracle can rot silently when the reference shell changes; a live
//! differential cannot.
//!
//! Every row is fed to both shells as a **script file**, not `-c`. The
//! 2026-08-07 double-quote/ANSI-C/adjacency bugs all reproduced from a
//! file, so the file path is the one that must be proven — driving `-c`
//! would leave the harness's own quoting between us and the defect.
//!
//! CI portability: if `/bin/zsh` is absent (any Linux runner), the whole
//! corpus **skips** rather than fails — the shape the fleet's other
//! oracle-bearing suites use. A skipped run prints why, so a silent
//! zero-row green is not mistakable for a pass.

use std::path::{Path, PathBuf};
use std::process::Command;

// ── Harness ─────────────────────────────────────────────────────────

fn frost_bin() -> PathBuf {
    let mut path = std::env::current_exe().unwrap();
    path.pop(); // deps/
    path.pop(); // debug/
    path.push("frost");
    path
}

const ZSH: &str = "/bin/zsh";

/// The reference shell, or `None` when this machine has no zsh (CI on
/// Linux). Callers treat `None` as "skip", never as "fail".
fn zsh_bin() -> Option<&'static Path> {
    let p = Path::new(ZSH);
    p.exists().then_some(p)
}

/// Run one script through a shell, returning stdout. `extra_env` carries
/// the frost-side `FROSTRC=/dev/null` so a developer's own rc never
/// leaks into the comparison.
fn run_script(bin: &Path, args: &[&str], script_path: &Path, no_rc: bool) -> String {
    let mut cmd = Command::new(bin);
    cmd.args(args).arg(script_path);
    if no_rc {
        cmd.env("FROSTRC", "/dev/null");
    }
    let out = cmd
        .output()
        .unwrap_or_else(|e| panic!("failed to run {}: {e}", bin.display()));
    String::from_utf8_lossy(&out.stdout).into_owned()
}

/// One corpus row: a stable name and the script source.
#[derive(Clone)]
struct Row {
    name: &'static str,
    script: &'static str,
}

/// Run the whole corpus, returning `(passed, total, failures)`.
fn run_corpus(rows: &[Row]) -> (usize, usize, Vec<String>) {
    let zsh = zsh_bin().expect("caller checked");
    let dir = tempfile::tempdir().expect("tempdir");
    let mut passed = 0;
    let mut failures = Vec::new();

    for row in rows {
        let path = dir.path().join(format!("{}.sh", row.name));
        std::fs::write(&path, row.script).expect("write script");
        let want = run_script(zsh, &["--no-rcs"], &path, false);
        let got = run_script(&frost_bin(), &[], &path, true);
        if want == got {
            passed += 1;
        } else {
            failures.push(format!(
                "  {name:<34} script=[{script}]\n      zsh  =[{want}]\n      frost=[{got}]",
                name = row.name,
                script = row.script.replace('\n', "; ").trim_end_matches("; "),
                want = want.escape_debug(),
                got = got.escape_debug(),
            ));
        }
    }
    (passed, rows.len(), failures)
}

/// Assert every row in `rows` matches zsh; skip cleanly with no zsh.
fn assert_corpus(label: &str, rows: &[Row]) {
    if zsh_bin().is_none() {
        eprintln!("SKIP {label}: no reference shell at {ZSH}");
        return;
    }
    let (passed, total, failures) = run_corpus(rows);
    eprintln!("  {label}: {passed}/{total} rows match zsh 5.9");
    assert!(
        failures.is_empty(),
        "{label}: {}/{total} rows diverge from zsh:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

// ═══════════════════════════════════════════════════════════════════
// The corpus
// ═══════════════════════════════════════════════════════════════════

/// Command substitution inside double quotes (the silent-wrong-answer
/// class: frost used to emit the literal `$(…)` text, so
/// `[ -n "$(git status --porcelain)" ]` tested a non-empty LITERAL and
/// always reported dirty).
const CMDSUB_IN_DQUOTE: &[Row] = &[
    Row {
        name: "cmdsub_bare",
        script: "echo \"$(echo hi)\"\n",
    },
    Row {
        name: "cmdsub_prefixed",
        script: "echo \"x$(echo hi)\"\n",
    },
    Row {
        name: "cmdsub_infix",
        script: "echo \"a$(echo b)c\"\n",
    },
    Row {
        name: "cmdsub_two_adjacent",
        script: "echo \"$(echo a)$(echo b)\"\n",
    },
    Row {
        name: "cmdsub_assigned",
        script: "v=\"$(echo hi)\"\necho $v\n",
    },
    Row {
        name: "cmdsub_with_var_inside",
        script: "n=world\necho \"hello $(echo $n)\"\n",
    },
    Row {
        name: "cmdsub_empty_is_empty",
        // The frostmourne-rc shape: an EMPTY capture must test empty.
        script: "if [ -n \"$(echo -n)\" ]; then echo dirty; else echo clean; fi\n",
    },
    Row {
        name: "cmdsub_nonempty_is_nonempty",
        script: "if [ -n \"$(echo x)\" ]; then echo dirty; else echo clean; fi\n",
    },
    Row {
        name: "cmdsub_trailing_newlines_trimmed",
        script: "echo \"[$(printf 'a\\n\\n')]\"\n",
    },
    Row {
        name: "cmdsub_nested_dollar_brace",
        script: "d=/x/y\necho \"$(echo ${d##*/})\"\n",
    },
    Row {
        name: "cmdsub_backtick",
        script: "echo \"`echo hi`\"\n",
    },
    Row {
        name: "cmdsub_stderr_redirect_inside",
        script: "echo \"[$(echo hi 2>/dev/null)]\"\n",
    },
];

/// Arithmetic expansion inside double quotes.
const ARITH_IN_DQUOTE: &[Row] = &[
    Row {
        name: "arith_bare",
        script: "echo \"$((2+2))\"\n",
    },
    Row {
        name: "arith_var_spaced",
        script: "a=5\necho \"[$(( a * 2 ))]\"\n",
    },
    Row {
        name: "arith_assigned",
        script: "x=\"$((3*3))\"\necho $x\n",
    },
    Row {
        name: "arith_dollar_var",
        script: "a=7\necho \"$(($a - 1))\"\n",
    },
    Row {
        name: "arith_nested_parens",
        script: "echo \"$(( (1+2) * 3 ))\"\n",
    },
    Row {
        name: "arith_adjacent_to_cmdsub",
        script: "echo \"$((1+1))$(echo x)\"\n",
    },
];

/// `$'…'` ANSI-C quoting. Unblocks `eval "$(direnv export bash)"`, which
/// emits EVERY assignment as `export VAR=$'…'`.
const ANSI_C_QUOTING: &[Row] = &[
    Row {
        name: "ansic_plain",
        script: "x=$'hello'\necho \"$x\"\n",
    },
    Row {
        name: "ansic_export",
        script: "export V=$'val'\necho \"$V\"\n",
    },
    Row {
        name: "ansic_newline_bytes",
        script: "printf %s $'a\\nb' | wc -c\n",
    },
    Row {
        name: "ansic_tab_bytes",
        script: "printf %s $'a\\tb' | wc -c\n",
    },
    Row {
        name: "ansic_hex",
        script: "echo $'\\x41\\x42'\n",
    },
    Row {
        name: "ansic_octal",
        script: "echo $'\\101\\102'\n",
    },
    Row {
        name: "ansic_octal_leading_zero",
        script: "echo $'\\0101'\n",
    },
    Row {
        name: "ansic_unicode_u",
        script: "echo $'\\u00e9'\n",
    },
    Row {
        name: "ansic_unicode_upper_u",
        script: "echo $'\\U0001F600' | wc -c\n",
    },
    Row {
        name: "ansic_escaped_backslash",
        script: "echo $'a\\\\b'\n",
    },
    Row {
        name: "ansic_escaped_quote",
        script: "echo $'a\\'b'\n",
    },
    Row {
        name: "ansic_escaped_dquote",
        script: "echo $'a\\\"b'\n",
    },
    Row {
        name: "ansic_esc_e",
        script: "printf %s $'\\e' | wc -c\n",
    },
    Row {
        name: "ansic_cr_bytes",
        script: "printf %s $'a\\rb' | wc -c\n",
    },
    Row {
        name: "ansic_empty",
        script: "x=$''\necho \"[$x]\"\n",
    },
    Row {
        name: "ansic_no_param_expansion",
        // `$'…'` is a QUOTED literal: `$x` inside it is not expanded.
        script: "x=VAL\necho $'[$x]'\n",
    },
    Row {
        name: "ansic_unknown_escape",
        // zsh drops the backslash on an unknown escape; bash keeps it.
        script: "echo $'a\\qb'\n",
    },
    Row {
        name: "ansic_direnv_shape",
        // Exactly what `direnv export bash` emits, line for line.
        script: "eval \"$(printf %s \"export DIRENV_DIR=\\$'-/tmp/x'\")\"\necho \"[$DIRENV_DIR]\"\n",
    },
    Row {
        name: "ansic_space_preserved",
        script: "x=$'a b'\necho \"[$x]\"\n",
    },
];

/// Adjacent expansions in an UNQUOTED word — the assignment-word path was
/// the loudest instance, but `echo ${a}${b}` lost the tail too.
const ADJACENT_EXPANSIONS: &[Row] = &[
    Row {
        name: "adj_assign_two_braces",
        script: "a=AB\nb=CD\nx=${a}${b}\necho \"[$x]\"\n",
    },
    Row {
        name: "adj_assign_brace_then_literal",
        script: "a=AB\ny=${a}Z\necho \"[$y]\"\n",
    },
    Row {
        name: "adj_assign_two_pattern_ops",
        script: "t=12.34\nx=${t%.*}${t#*.}\necho \"[$x]\"\n",
    },
    Row {
        name: "adj_argv_two_braces",
        script: "a=AB\nb=CD\necho ${a}${b}\n",
    },
    Row {
        name: "adj_argv_brace_then_literal",
        script: "a=AB\necho ${a}Z\n",
    },
    Row {
        name: "adj_argv_literal_then_brace",
        script: "a=AB\necho Z${a}\n",
    },
    Row {
        name: "adj_assign_cmdsub_then_literal",
        script: "x=$(echo AB)Z\necho \"[$x]\"\n",
    },
    Row {
        name: "adj_assign_arith_then_literal",
        script: "x=$((1+1))Z\necho \"[$x]\"\n",
    },
    Row {
        name: "adj_assign_brace_then_cmdsub",
        script: "a=AB\nx=${a}$(echo CD)\necho \"[$x]\"\n",
    },
    Row {
        name: "adj_assign_dollar_then_brace",
        script: "a=AB\nb=CD\nx=$a${b}\necho \"[$x]\"\n",
    },
    Row {
        name: "adj_argv_brace_then_dquote",
        script: "a=AB\necho ${a}\"CD\"\n",
    },
    Row {
        name: "adj_assign_three_braces",
        script: "a=A\nb=B\nc=C\nx=${a}${b}${c}\necho \"[$x]\"\n",
    },
];

/// Forms that already passed before the 2026-08-07 fixes. They are in the
/// corpus so the fixes above cannot regress them silently.
const ALREADY_PASSING: &[Row] = &[
    Row {
        name: "pass_default_value",
        script: "echo ${u:-def}\n",
    },
    Row {
        name: "pass_length",
        script: "a=abc\necho ${#a}\n",
    },
    Row {
        name: "pass_replace_first",
        script: "a=a.b.c\necho ${a/./-}\n",
    },
    Row {
        name: "pass_replace_all",
        script: "a=a.b.c\necho ${a//./-}\n",
    },
    Row {
        name: "pass_strip_longest_prefix",
        script: "p=/x/y/z.txt\necho ${p##*/}\n",
    },
    Row {
        name: "pass_strip_longest_suffix",
        script: "p=a.b.c\necho ${p%%.*}\n",
    },
    Row {
        name: "pass_strip_fixed_width_suffix",
        script: "f=abcdefgh\necho ${f%??????}\n",
    },
    Row {
        name: "pass_nested_quotes",
        script: "x=1\necho \"outer ${x} 'inner'\"\n",
    },
    Row {
        name: "pass_single_quote_literal",
        script: "echo '$notavar'\n",
    },
    Row {
        name: "pass_dquote_var",
        script: "n=world\necho \"hello $n\"\n",
    },
    Row {
        name: "pass_dquote_brace_var",
        script: "n=world\necho \"hello ${n}!\"\n",
    },
    Row {
        name: "pass_unquoted_cmdsub",
        script: "echo $(echo hi)\n",
    },
    Row {
        name: "pass_unquoted_arith",
        script: "echo $((2+2))\n",
    },
    Row {
        name: "pass_bare_assign_cmdsub",
        script: "v=$(echo hi)\necho $v\n",
    },
    Row {
        name: "pass_dquote_adjacent_braces",
        script: "a=AB\nb=CD\necho \"${a}${b}\"\n",
    },
];

// ═══════════════════════════════════════════════════════════════════
// Tests
// ═══════════════════════════════════════════════════════════════════

#[test]
fn cmdsub_inside_double_quotes_matches_zsh() {
    assert_corpus("cmdsub-in-dquote", CMDSUB_IN_DQUOTE);
}

#[test]
fn arith_inside_double_quotes_matches_zsh() {
    assert_corpus("arith-in-dquote", ARITH_IN_DQUOTE);
}

#[test]
fn ansi_c_quoting_matches_zsh() {
    assert_corpus("ansi-c-quoting", ANSI_C_QUOTING);
}

#[test]
fn adjacent_expansions_match_zsh() {
    assert_corpus("adjacent-expansions", ADJACENT_EXPANSIONS);
}

#[test]
fn previously_passing_forms_still_match_zsh() {
    assert_corpus("already-passing", ALREADY_PASSING);
}

/// The whole corpus in one shot — the number this suite reports.
#[test]
fn full_corpus_matches_zsh() {
    if zsh_bin().is_none() {
        eprintln!("SKIP full-corpus: no reference shell at {ZSH}");
        return;
    }
    let all: Vec<Row> = [
        CMDSUB_IN_DQUOTE,
        ARITH_IN_DQUOTE,
        ANSI_C_QUOTING,
        ADJACENT_EXPANSIONS,
        ALREADY_PASSING,
    ]
    .concat()
    .into_iter()
    .collect();
    let (passed, total, failures) = run_corpus(&all);
    eprintln!("  full-corpus: {passed}/{total} rows match zsh 5.9");
    assert!(
        failures.is_empty(),
        "full-corpus: {}/{total} rows diverge from zsh:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

// ── Documented gaps (NOT fixed here) ────────────────────────────────

/// zsh's array-style substring subscript on a SCALAR — `${a[2,4]}` slices
/// characters 2..4. frost has no scalar-subscript slicing at all and
/// returns the whole value.
///
/// Measured 2026-08-07: zsh `bcd`, frost `abcdef`. Recorded as a row so
/// the gap is inventoried rather than forgotten, and `#[ignore]`d so it
/// does not redden the suite. Un-ignore when scalar subscripts land.
#[test]
#[ignore = "known gap: zsh scalar-subscript slicing ${a[2,4]} is unimplemented"]
fn known_gap_scalar_subscript_slice() {
    assert_corpus(
        "known-gap-scalar-subscript",
        &[Row {
            name: "gap_scalar_subscript_slice",
            script: "a=abcdef\necho ${a[2,4]}\n",
        }],
    );
}
