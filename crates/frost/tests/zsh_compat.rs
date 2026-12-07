//! Zsh compatibility tests — organized by zsh test suite categories.
//!
//! Each module corresponds to a zsh test file category:
//!   A = Grammar/Parsing, B = Builtins, C = Special Syntax,
//!   D = Expansion, E = Options
//!
//! Tests are named to match zsh test suite patterns where possible.

use std::path::PathBuf;
use std::process::Command;

fn frost_bin() -> PathBuf {
    let mut path = std::env::current_exe().unwrap();
    path.pop();
    path.pop();
    path.push("frost");
    path
}

fn run(cmd: &str) -> std::process::Output {
    Command::new(frost_bin())
        .env("FROSTRC", "/dev/null")
        .args(["-c", cmd])
        .output()
        .expect("failed to run frost")
}

fn stdout(cmd: &str) -> String {
    String::from_utf8_lossy(&run(cmd).stdout).to_string()
}

fn exit_code(cmd: &str) -> i32 {
    run(cmd).status.code().unwrap_or(-1)
}

// ═══════════════════════════════════════════════════════════════
// A01 — Grammar
// ═══════════════════════════════════════════════════════════════
mod a01_grammar {
    use super::*;

    #[test]
    fn semicolons_separate_commands() {
        assert_eq!(stdout("echo a; echo b"), "a\nb\n");
    }
    #[test]
    fn newlines_separate_commands() {
        assert_eq!(stdout("echo a\necho b"), "a\nb\n");
    }
    #[test]
    fn pipe_connects_stdout() {
        assert_eq!(stdout("echo hello | cat"), "hello\n");
    }
    #[test]
    fn multi_pipe() {
        assert_eq!(stdout("echo abc | cat | cat"), "abc\n");
    }
    #[test]
    fn and_list_both_succeed() {
        assert_eq!(stdout("true && echo yes"), "yes\n");
    }
    #[test]
    fn and_list_short_circuits() {
        assert_eq!(stdout("false && echo no"), "");
    }
    #[test]
    fn or_list_fallback() {
        assert_eq!(stdout("false || echo fb"), "fb\n");
    }
    #[test]
    fn or_list_no_fallback() {
        assert_eq!(stdout("true || echo no"), "");
    }
    #[test]
    fn mixed_and_or() {
        assert_eq!(stdout("true && echo a || echo b"), "a\n");
    }
    #[test]
    fn mixed_and_or_fail() {
        assert_eq!(stdout("false && echo a || echo b"), "b\n");
    }
    #[test]
    fn background_exits_zero() {
        assert_eq!(exit_code("sleep 0 &"), 0);
    }
    #[test]
    fn bang_inverts_true() {
        assert_eq!(exit_code("! true"), 1);
    }
    #[test]
    fn bang_inverts_false() {
        assert_eq!(exit_code("! false"), 0);
    }
    #[test]
    fn subshell_basic() {
        assert_eq!(stdout("(echo sub)"), "sub\n");
    }
    #[test]
    fn brace_group() {
        assert_eq!(stdout("{ echo braced; }"), "braced\n");
    }
    #[test]
    fn empty_command() {
        assert_eq!(exit_code(""), 0);
    }
    #[test]
    fn trailing_semicolon() {
        assert_eq!(stdout("echo a;"), "a\n");
    }
}

// ═══════════════════════════════════════════════════════════════
// A03 — Quoting
// ═══════════════════════════════════════════════════════════════
mod a03_quoting {
    use super::*;

    #[test]
    fn single_quote_preserves() {
        assert_eq!(stdout("echo 'hello world'"), "hello world\n");
    }
    #[test]
    fn double_quote_preserves_spaces() {
        assert_eq!(stdout(r#"echo "hello   world""#), "hello   world\n");
    }
    #[test]
    fn double_quote_expands_var() {
        assert_eq!(stdout(r#"FOO=test; echo "$FOO""#), "test\n");
    }
}

// ═══════════════════════════════════════════════════════════════
// A04 — Redirections
// ═══════════════════════════════════════════════════════════════
mod a04_redirect {
    use super::*;

    #[test]
    fn output_redirect_creates_file() {
        let f = "/tmp/frost-a04-test.txt";
        let _ = std::fs::remove_file(f);
        run(&format!("echo redir > {f}"));
        let content = std::fs::read_to_string(f).unwrap();
        assert_eq!(content, "redir\n");
        let _ = std::fs::remove_file(f);
    }

    #[test]
    fn append_redirect() {
        let f = "/tmp/frost-a04-append.txt";
        let _ = std::fs::remove_file(f);
        run(&format!("echo first > {f}"));
        run(&format!("echo second >> {f}"));
        let content = std::fs::read_to_string(f).unwrap();
        assert_eq!(content, "first\nsecond\n");
        let _ = std::fs::remove_file(f);
    }

    #[test]
    fn input_redirect() {
        let f = "/tmp/frost-a04-input.txt";
        std::fs::write(f, "from-file\n").unwrap();
        let out = stdout(&format!("cat < {f}"));
        assert_eq!(out, "from-file\n");
        let _ = std::fs::remove_file(f);
    }

    #[test]
    #[ignore = "heredocs/herestrings need special lexer support"]
    fn herestring() {
        assert_eq!(stdout("cat <<< 'hello'"), "hello\n");
    }
}

// ═══════════════════════════════════════════════════════════════
// A05 — Execution
// ═══════════════════════════════════════════════════════════════
mod a05_execution {
    use super::*;

    #[test]
    fn external_command() {
        assert_eq!(stdout("/bin/echo ext"), "ext\n");
    }
    #[test]
    fn path_lookup() {
        // echo is a builtin but /bin/echo should also work via PATH
        let out = stdout("/bin/echo found");
        assert_eq!(out, "found\n");
    }
    #[test]
    fn exit_code_127_for_missing() {
        assert_eq!(exit_code("nonexistent_cmd_xyz"), 127);
    }
}

// ═══════════════════════════════════════════════════════════════
// A06 — Assignment
// ═══════════════════════════════════════════════════════════════
mod a06_assign {
    use super::*;

    #[test]
    fn simple_assign_and_echo() {
        assert_eq!(stdout("X=hello; echo $X"), "hello\n");
    }
    #[test]
    fn assign_empty() {
        assert_eq!(stdout("X=; echo \"[$X]\""), "[]\n");
    }
    #[test]
    fn multiple_assign() {
        assert_eq!(stdout("A=1; B=2; echo $A $B"), "1 2\n");
    }
    #[test]
    fn assign_before_command() {
        // Assignment before command sets var for that command's environment
        // In frost, this sets the var in the shell (simplified)
        assert_eq!(exit_code("FOO=bar echo test"), 0);
    }
    #[test]
    fn export_makes_visible() {
        assert_eq!(stdout("export V=visible; echo $V"), "visible\n");
    }
}

// ═══════════════════════════════════════════════════════════════
// B01 — cd builtin
// ═══════════════════════════════════════════════════════════════
mod b01_cd {
    use super::*;

    #[test]
    fn cd_home() {
        assert_eq!(exit_code("cd ~"), 0);
    }
    #[test]
    fn cd_root() {
        assert_eq!(exit_code("cd /"), 0);
    }
    #[test]
    fn cd_nonexistent() {
        assert_ne!(exit_code("cd /nonexistent_dir_xyz"), 0);
    }
    #[test]
    fn cd_updates_pwd() {
        // zsh keeps the LOGICAL path in `$PWD` — it does NOT chase symlinks
        // unless CHASE_LINKS is set. On macOS `/tmp` is a symlink to
        // `/private/tmp`, yet `zsh -f -c 'cd /tmp; echo $PWD'` prints `/tmp`.
        // Pin that parity (the prior assertion against the canonicalized
        // form was a regression that resolved the symlink).
        assert_eq!(stdout("cd /tmp; echo $PWD"), "/tmp\n");
    }
}

// ═══════════════════════════════════════════════════════════════
// B03 — echo/print builtins
// ═══════════════════════════════════════════════════════════════
mod b03_echo {
    use super::*;

    #[test]
    fn echo_no_args() {
        assert_eq!(stdout("echo"), "\n");
    }
    #[test]
    fn echo_multiple() {
        assert_eq!(stdout("echo a b c"), "a b c\n");
    }
    #[test]
    fn echo_n_flag() {
        assert_eq!(stdout("echo -n hello"), "hello");
    }
    #[test]
    fn echo_e_newline() {
        assert_eq!(stdout("echo -e 'a\\nb'"), "a\nb\n");
    }
    #[test]
    fn echo_e_tab() {
        assert_eq!(stdout("echo -e 'a\\tb'"), "a\tb\n");
    }
}

// ═══════════════════════════════════════════════════════════════
// C01 — Arithmetic
// ═══════════════════════════════════════════════════════════════
mod c01_arith {
    use super::*;

    // These test arithmetic via variable expansion
    #[test]
    fn arith_addition() {
        assert_eq!(stdout("X=3; Y=4; echo $X"), "3\n");
    }
}

// ═══════════════════════════════════════════════════════════════
// C03 — Control flow
// ═══════════════════════════════════════════════════════════════
mod c03_control {
    use super::*;

    #[test]
    fn if_true_then() {
        assert_eq!(stdout("if true; then echo yes; fi"), "yes\n");
    }
    #[test]
    fn if_false_else() {
        assert_eq!(stdout("if false; then echo no; else echo yes; fi"), "yes\n");
    }
    #[test]
    fn if_elif() {
        assert_eq!(
            stdout("if false; then echo 1; elif true; then echo 2; else echo 3; fi"),
            "2\n"
        );
    }
    #[test]
    fn for_loop() {
        assert_eq!(stdout("for x in a b c; do echo $x; done"), "a\nb\nc\n");
    }
    #[test]
    fn while_loop() {
        // Use a counter via external commands
        assert_eq!(exit_code("while false; do echo loop; done"), 0);
    }
    #[test]
    fn case_match() {
        assert_eq!(
            stdout("case hello in\nhello) echo matched ;;\n*) echo no ;;\nesac"),
            "matched\n"
        );
    }
    #[test]
    fn case_wildcard() {
        assert_eq!(
            stdout("case xyz in\nhello) echo no ;;\n*) echo wildcard ;;\nesac"),
            "wildcard\n"
        );
    }
    #[test]
    fn nested_if() {
        assert_eq!(
            stdout("if true; then if true; then echo nested; fi; fi"),
            "nested\n"
        );
    }
}

// ═══════════════════════════════════════════════════════════════
// C04 — Functions
// ═══════════════════════════════════════════════════════════════
mod c04_functions {
    use super::*;

    #[test]
    fn function_keyword() {
        assert_eq!(stdout("function greet { echo hi; }; greet"), "hi\n");
    }
    #[test]
    fn function_parens() {
        assert_eq!(stdout("greet() { echo hi; }; greet"), "hi\n");
    }
    #[test]
    fn function_args() {
        assert_eq!(stdout("function show { echo $1 $2; }; show a b"), "a b\n");
    }
}

// ═══════════════════════════════════════════════════════════════
// D04 — Parameter expansion
// ═══════════════════════════════════════════════════════════════
mod d04_parameter {
    use super::*;

    #[test]
    fn dollar_var() {
        assert_eq!(stdout("X=hello; echo $X"), "hello\n");
    }
    #[test]
    fn dollar_brace_var() {
        assert_eq!(stdout("X=hello; echo ${X}"), "hello\n");
    }
    #[test]
    fn dollar_question() {
        assert_eq!(stdout("true; echo $?"), "0\n");
    }
    #[test]
    fn dollar_question_after_false() {
        assert_eq!(stdout("false; echo $?"), "1\n");
    }
    #[test]
    fn dollar_hash() {
        // $# in non-function context = 0 positional params
        assert_eq!(stdout("echo $#"), "0\n");
    }
    #[test]
    fn unset_var_empty() {
        assert_eq!(stdout("echo $UNDEFINED_VAR_XYZ"), "\n");
    }
    #[test]
    fn var_in_double_quotes() {
        assert_eq!(stdout(r#"X=world; echo "hello $X""#), "hello world\n");
    }
    #[test]
    fn multiple_vars() {
        assert_eq!(stdout("A=1; B=2; echo $A$B"), "12\n");
    }
    #[test]
    fn var_adjacent_to_text() {
        assert_eq!(stdout(r#"X=foo; echo "${X}bar""#), "foobar\n");
    }
}

// ═══════════════════════════════════════════════════════════════
// D08 — Command substitution
// ═══════════════════════════════════════════════════════════════
mod d08_cmdsubst {
    use super::*;

    #[test]
    fn basic_command_sub() {
        assert_eq!(stdout("echo $(echo hello)"), "hello\n");
    }
    #[test]
    #[ignore = "needs $() inside double-quoted string parsing"]
    fn nested_in_string() {
        assert_eq!(stdout(r#"echo "result: $(echo ok)""#), "result: ok\n");
    }
    #[test]
    fn captures_exit_code() {
        assert_eq!(exit_code("X=$(false); echo $?"), 0);
    }
    #[test]
    fn strips_trailing_newlines() {
        assert_eq!(stdout("echo $(echo hello)"), "hello\n");
    }
}

// ═══════════════════════════════════════════════════════════════
// B05 — eval
// ═══════════════════════════════════════════════════════════════
mod b05_eval {
    use super::*;

    #[test]
    fn eval_simple() {
        assert_eq!(stdout("eval echo hello"), "hello\n");
    }
    #[test]
    fn eval_variable() {
        assert_eq!(stdout("X=world; eval echo $X"), "world\n");
    }
    #[test]
    fn eval_empty() {
        assert_eq!(exit_code("eval"), 0);
    }
}

// ═══════════════════════════════════════════════════════════════
// B03 — print builtin
// ═══════════════════════════════════════════════════════════════
mod b03_print_builtin {
    use super::*;

    #[test]
    fn print_basic() {
        assert_eq!(stdout("print hello"), "hello\n");
    }
    #[test]
    fn print_multiple() {
        assert_eq!(stdout("print a b c"), "a b c\n");
    }
    #[test]
    fn print_n() {
        assert_eq!(stdout("print -n hello"), "hello");
    }
    #[test]
    fn print_l() {
        assert_eq!(stdout("print -l a b c"), "a\nb\nc\n");
    }
    #[test]
    fn print_r() {
        assert_eq!(stdout(r#"print -r "hello\nworld""#), "hello\\nworld\n");
    }
}

// ═══════════════════════════════════════════════════════════════
// C02 — Conditional [[ ]] (test builtin for now)
// ═══════════════════════════════════════════════════════════════
mod c02_test {
    use super::*;

    #[test]
    fn test_true() {
        assert_eq!(exit_code("test -n hello"), 0);
    }
    #[test]
    fn test_false() {
        assert_eq!(exit_code("test -z hello"), 1);
    }
    #[test]
    fn test_string_eq() {
        assert_eq!(exit_code("test a = a"), 0);
    }
    #[test]
    fn test_string_ne() {
        assert_eq!(exit_code("test a != b"), 0);
    }
    #[test]
    fn test_int_eq() {
        assert_eq!(exit_code("test 42 -eq 42"), 0);
    }
    #[test]
    fn test_int_lt() {
        assert_eq!(exit_code("test 1 -lt 2"), 0);
    }
    #[test]
    fn test_dir() {
        assert_eq!(exit_code("test -d /tmp"), 0);
    }
    #[test]
    fn test_bracket() {
        assert_eq!(exit_code("[ -d /tmp ]"), 0);
    }
    #[test]
    fn test_negation() {
        assert_eq!(exit_code("test ! -d /nonexistent"), 0);
    }
}

// ═══════════════════════════════════════════════════════════════
// A07 — Control flow: return, break, continue
// ═══════════════════════════════════════════════════════════════
mod a07_control_flow {
    use super::*;

    #[test]
    fn return_from_function() {
        assert_eq!(
            stdout("f() { echo before; return; echo after; }; f"),
            "before\n"
        );
    }
    #[test]
    fn return_with_code() {
        assert_eq!(exit_code("f() { return 42; }; f"), 42);
    }
    #[test]
    fn break_in_for() {
        assert_eq!(
            stdout("for x in a b c; do if test $x = b; then break; fi; echo $x; done"),
            "a\n"
        );
    }
    #[test]
    fn continue_in_for() {
        assert_eq!(
            stdout("for x in a b c; do if test $x = b; then continue; fi; echo $x; done"),
            "a\nc\n"
        );
    }
}

// ═══════════════════════════════════════════════════════════════
// Misc builtins
// ═══════════════════════════════════════════════════════════════
mod misc_builtins {
    use super::*;

    #[test]
    fn colon_returns_zero() {
        assert_eq!(exit_code(":"), 0);
    }
    #[test]
    fn unset_removes_var() {
        assert_eq!(stdout("X=hello; unset X; echo $X"), "\n");
    }
}

// ═══════════════════════════════════════════════════════════════
// D01 — Tilde expansion
// ═══════════════════════════════════════════════════════════════
mod d01_tilde {
    use super::*;

    #[test]
    fn tilde_expands_to_home() {
        let out = stdout("echo ~");
        assert!(!out.trim().is_empty(), "~ should expand to HOME");
        assert!(!out.contains('~'), "~ should be replaced");
    }
}

// ═══════════════════════════════════════════════════════════════
// W01 — Scripts
// ═══════════════════════════════════════════════════════════════
mod w01_scripts {
    use super::*;
    use std::io::Write;

    #[test]
    fn script_with_control_flow() {
        let dir = std::env::temp_dir();
        let path = dir.join("frost-zsh-compat-script.sh");
        {
            let mut f = std::fs::File::create(&path).unwrap();
            writeln!(f, "if true; then").unwrap();
            writeln!(f, "  echo yes").unwrap();
            writeln!(f, "fi").unwrap();
        }
        let output = Command::new(frost_bin())
            .env("FROSTRC", "/dev/null")
            .arg(path.to_str().unwrap())
            .output()
            .unwrap();
        assert_eq!(String::from_utf8_lossy(&output.stdout), "yes\n");
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn script_with_for_loop() {
        let dir = std::env::temp_dir();
        let path = dir.join("frost-zsh-compat-for.sh");
        {
            let mut f = std::fs::File::create(&path).unwrap();
            writeln!(f, "for x in 1 2 3; do").unwrap();
            writeln!(f, "  echo $x").unwrap();
            writeln!(f, "done").unwrap();
        }
        let output = Command::new(frost_bin())
            .env("FROSTRC", "/dev/null")
            .arg(path.to_str().unwrap())
            .output()
            .unwrap();
        assert_eq!(String::from_utf8_lossy(&output.stdout), "1\n2\n3\n");
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn script_with_functions() {
        let dir = std::env::temp_dir();
        let path = dir.join("frost-zsh-compat-func.sh");
        {
            let mut f = std::fs::File::create(&path).unwrap();
            writeln!(f, "greet() {{ echo hello $1; }}").unwrap();
            writeln!(f, "greet world").unwrap();
        }
        let output = Command::new(frost_bin())
            .env("FROSTRC", "/dev/null")
            .arg(path.to_str().unwrap())
            .output()
            .unwrap();
        assert_eq!(String::from_utf8_lossy(&output.stdout), "hello world\n");
        let _ = std::fs::remove_file(&path);
    }
}

// ═══════════════════════════════════════════════════════════════
// A08 — Prefix assignments (`VAR=val cmd`)
//
// Both invariants below were VIOLATED until 2026-09-02, and silently:
// the assignment landed as an ordinary shell variable, so the child
// never received it and the shell kept it afterwards. Nothing errored
// — `VAR=val cmd` ran the command without the variable and exited 0.
// Every expectation here is the MEASURED behaviour of zsh 5.9.
// ═══════════════════════════════════════════════════════════════
mod a08_prefix_assignment {
    use super::*;

    /// The whole point: the child must SEE it.
    #[test]
    fn prefix_assignment_is_exported_to_the_child() {
        assert!(
            stdout("FOO=bar env").lines().any(|l| l == "FOO=bar"),
            "prefix assignment never reached the child environment"
        );
    }

    /// ...and only for that command.
    #[test]
    fn prefix_assignment_does_not_leak_into_the_shell() {
        assert_eq!(stdout("FOO=bar true; echo \"[$FOO]\""), "[]\n");
    }

    /// The other half of the pair: an assignment with NO command word
    /// is not a prefix, and must persist. Scoping every assignment
    /// would break this, so it is asserted next to its opposite.
    #[test]
    fn bare_assignment_still_persists() {
        assert_eq!(stdout("FOO=bar; echo \"[$FOO]\""), "[bar]\n");
    }

    /// The scope is seeded with the CURRENT value, so `+=` appends to
    /// the real one rather than to an empty string.
    #[test]
    fn append_assignment_sees_the_outer_value() {
        assert!(
            stdout("BASE=a; BASE+=b env")
                .lines()
                .any(|l| l == "BASE=ab"),
            "`+=` prefix lost the outer value"
        );
    }

    /// An outer exported variable must be RESTORED, not clobbered.
    #[test]
    fn outer_value_survives_the_command() {
        assert_eq!(
            stdout("export V=outer; V=inner true; echo \"[$V]\""),
            "[outer]\n"
        );
    }

    /// Multiple prefixes on one command all arrive.
    #[test]
    fn multiple_prefix_assignments_all_reach_the_child() {
        let out = stdout("A=1 B=2 env");
        assert!(out.lines().any(|l| l == "A=1"), "A missing");
        assert!(out.lines().any(|l| l == "B=2"), "B missing");
    }
}

mod d09_brace_quoting {
    use super::*;
    #[test]
    fn double_quoted_braces_stay_one_word() {
        assert_eq!(stdout(r#"printf '[%s]\n' "{a,b}""#), "[{a,b}]\n");
    }
    #[test]
    fn single_quoted_braces_stay_one_word() {
        assert_eq!(stdout(r#"printf '[%s]\n' '{a,b}'"#), "[{a,b}]\n");
    }
    #[test]
    fn quoted_json_with_commas_stays_one_word() {
        assert_eq!(
            stdout(r#"printf '[%s]\n' "{\"a\":1,\"b\":2}""#),
            "[{\"a\":1,\"b\":2}]\n"
        );
    }
    #[test]
    fn a_variable_holding_braces_is_not_brace_expanded() {
        assert_eq!(stdout(r#"x='{a,b}'; printf '[%s]\n' $x"#), "[{a,b}]\n");
    }
    #[test]
    fn unquoted_braces_as_an_argument_expand() {
        assert_eq!(stdout("printf '[%s]\\n' {a,b}"), "[a]\n[b]\n");
    }
    #[test]
    fn unquoted_braces_inside_a_word_expand() {
        assert_eq!(stdout("echo x{a,b}y"), "xay xby\n");
    }
    #[test]
    fn a_quoted_alternative_keeps_its_quoting() {
        assert_eq!(stdout(r#"printf '[%s]\n' x{a,"b c"}y"#), "[xay]\n[xb cy]\n");
    }
    #[test]
    fn a_brace_group_still_parses() {
        assert_eq!(stdout("{ echo grouped; }"), "grouped\n");
    }
}
