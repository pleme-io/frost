//! ANSI-C quoting (`$'…'`) — the escape decoder, zsh 5.9 semantics.
//!
//! The decoder lives beside the lexer that recognizes the token
//! (`TokenKind::DollarSingleQuoted`) rather than in the expansion engine,
//! because `$'…'` is *lexical* quoting: the escapes resolve once, at parse
//! time, and the result is a plain single-quoted literal that no later
//! expansion phase may touch. `frost-parser` and `frost-expand` both read
//! this one function, so there is exactly one decoder in the shell.
//!
//! ── Where bash and zsh disagree (we follow zsh; see `crates/frost/docs/
//! architecture.md` — frost targets zsh 5.9 parity) ────────────────────
//!
//! * **Octal digit count.** zsh reads at most **three** octal digits in
//!   total, leading `0` included: `$'\0101'` is `\010` (BACKSPACE) then a
//!   literal `1`. bash treats the `0` as an introducer and reads three
//!   MORE digits, giving `\0101` = `A`. Measured against zsh 5.9
//!   2026-08-07.
//! * **`\cX` control escapes.** bash maps `$'\cA'` to `0x01`; zsh has no
//!   `\c` escape in `$'…'` at all and yields the two literal characters
//!   `c` and `A` — which falls out of the unknown-escape rule below, so
//!   we deliberately do NOT special-case it.
//! * **Unknown escapes.** zsh drops the backslash (`$'\q'` → `q`, and
//!   `$'\<newline>'` → a literal newline). bash keeps it (`\q`). We drop.
//!
//! Known unimplemented zsh extension: `\M-x` / `\M-^X` (meta-prefixed
//! characters) set bit 7 of a single BYTE, producing a value that is not
//! valid UTF-8 on its own and so cannot land in a Rust `String`. Carrying
//! it needs the byte-string word representation frost does not have yet;
//! until then `\M-a` decodes via the unknown-escape rule to `M-a`.

/// Decode the *inner* text of a `$'…'` literal (quotes already stripped).
///
/// Total function: every input yields a string, and an unterminated
/// trailing backslash is emitted verbatim rather than swallowed.
pub fn decode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('a') => out.push('\x07'),
            Some('b') => out.push('\x08'),
            Some('e' | 'E') => out.push('\x1b'),
            Some('f') => out.push('\x0c'),
            Some('n') => out.push('\n'),
            Some('r') => out.push('\r'),
            Some('t') => out.push('\t'),
            Some('v') => out.push('\x0b'),
            Some('\\') => out.push('\\'),
            Some('\'') => out.push('\''),
            Some('"') => out.push('"'),
            // `\nnn` — up to THREE octal digits total (zsh), the first of
            // which is the one just consumed. `\0` is not an introducer.
            Some(d @ '0'..='7') => {
                let mut val = d as u32 - '0' as u32;
                for _ in 0..2 {
                    match chars.peek() {
                        Some(&n @ '0'..='7') => {
                            val = val * 8 + (n as u32 - '0' as u32);
                            chars.next();
                        }
                        _ => break,
                    }
                }
                push_code(&mut out, val);
            }
            // `\xHH` — up to two hex digits.
            Some('x') => push_code(&mut out, take_hex(&mut chars, 2)),
            // `\uHHHH` / `\UHHHHHHHH` — up to four / eight hex digits.
            Some('u') => push_code(&mut out, take_hex(&mut chars, 4)),
            Some('U') => push_code(&mut out, take_hex(&mut chars, 8)),
            // Unknown escape: zsh drops the backslash and keeps the
            // character (including a newline, which is therefore NOT a
            // line continuation inside `$'…'`).
            Some(other) => out.push(other),
            // Trailing backslash with nothing after it.
            None => out.push('\\'),
        }
    }
    out
}

/// Consume up to `max` hex digits, returning the accumulated value.
fn take_hex(chars: &mut std::iter::Peekable<std::str::Chars<'_>>, max: usize) -> u32 {
    let mut val = 0u32;
    for _ in 0..max {
        match chars.peek().and_then(|c| c.to_digit(16)) {
            Some(d) => {
                val = val * 16 + d;
                chars.next();
            }
            None => break,
        }
    }
    val
}

/// Push a decoded code point. A value with no `char` (a lone surrogate or
/// past `U+10FFFF`) becomes U+FFFD rather than being dropped, so the byte
/// count of the result never silently shrinks.
fn push_code(out: &mut String, val: u32) {
    out.push(char::from_u32(val).unwrap_or('\u{FFFD}'));
}

#[cfg(test)]
mod tests {
    use super::decode;

    /// Every expectation below was captured from `zsh --no-rcs` 5.9 on
    /// 2026-08-07 via `printf '%s' $'…' | od -An -c`.
    #[test]
    fn named_escapes() {
        assert_eq!(decode(r"a\nb"), "a\nb");
        assert_eq!(decode(r"a\tb"), "a\tb");
        assert_eq!(decode(r"a\rb"), "a\rb");
        assert_eq!(decode(r"\a\b\f\v"), "\x07\x08\x0c\x0b");
        assert_eq!(decode(r"\e"), "\x1b");
        assert_eq!(decode(r"\E"), "\x1b");
    }

    #[test]
    fn quote_and_backslash_escapes() {
        assert_eq!(decode(r"a\\b"), r"a\b");
        assert_eq!(decode(r"a\'b"), "a'b");
        assert_eq!(decode(r#"a\"b"#), "a\"b");
    }

    #[test]
    fn octal_is_three_digits_total_not_a_zero_introducer() {
        // The bash/zsh split this module exists to record: zsh reads
        // `\010` + literal `1`, bash reads `\0101` = 'A'.
        assert_eq!(decode(r"\0101"), "\x081");
        assert_eq!(decode(r"\101"), "A");
        assert_eq!(decode(r"\101\102"), "AB");
        assert_eq!(decode(r"\0"), "\0");
    }

    #[test]
    fn hex_is_two_digits_max() {
        assert_eq!(decode(r"\x41\x42"), "AB");
        // A third hex digit is a literal, not part of the escape.
        assert_eq!(decode(r"\x415"), "A5");
    }

    #[test]
    fn unicode_escapes() {
        assert_eq!(decode("\\u00e9"), "\u{e9}");
        assert_eq!(decode("\\U0001F600"), "\u{1F600}");
        // A non-escape multibyte character passes through untouched.
        assert_eq!(decode("é"), "é");
    }

    #[test]
    fn unknown_escape_drops_the_backslash_zsh_not_bash() {
        assert_eq!(decode(r"a\qb"), "aqb");
        // A backslash-newline is an unknown escape, NOT a continuation.
        assert_eq!(decode("a\\\nb"), "a\nb");
        // zsh has no `\cX`; it decomposes into two literals.
        assert_eq!(decode(r"\cA"), "cA");
    }

    #[test]
    fn degenerate_inputs_are_total() {
        assert_eq!(decode(""), "");
        assert_eq!(decode("plain"), "plain");
        assert_eq!(decode(r"trailing\"), r"trailing\");
        // An escape introducer with no digits is the value zero.
        assert_eq!(decode(r"\x"), "\0");
    }
}
