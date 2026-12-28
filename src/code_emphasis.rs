//! Fix misplaced emphasis around inline code spans.
//!
//! The pass normalizes emphasis markers that directly adjoin
//! backtick-wrapped inline code. Only `*` and `_` markers are considered; other
//! flavours such as tildes are ignored. Inline code is re-serialised using a
//! backtick fence long enough to contain any inner backticks without escaping.
//! Spans without adjacent emphasis markers are returned verbatim.
//!
//! Mixed surrounding markers (for example `*code**`) are left untouched. This
//! transformation should run before wrapping and footnote conversion so marker
//! adjacency is evaluated on the raw input.

use std::{iter::Peekable, vec::IntoIter};

use crate::{
    textproc::process_text,
    wrap::{Token, tokenize_markdown},
};

/// Split emphasis markers at both ends of `s`.
///
/// Returns a triple of leading markers, core text and trailing markers.
///
/// # Examples
///
/// ```ignore
/// // Internal helper; see unit tests for coverage.
/// // assert_eq!(split_marks("**bold**"), ("**", "bold", "**"));
/// // assert_eq!(split_marks("text"), ("", "text", ""));
/// ```
fn split_marks(s: &str) -> (&str, &str, &str) {
    // Trim the opener first so a token consisting entirely of markers
    // remains an opener with no body or closing run.
    let rest = s.trim_start_matches(['*', '_']);
    let body = rest.trim_end_matches(['*', '_']);
    let lead = s.strip_suffix(rest).unwrap_or_default();
    let trail = rest.strip_prefix(body).unwrap_or_default();
    (lead, body, trail)
}

/// Writes inline code with a delimiter longer than every backtick run in its payload.
///
/// Choosing the delimiter from the payload keeps the emitted span unambiguous without escaping
/// or changing the code text itself.
fn push_code(code: &str, out: &mut String) {
    let mut max_run = 0;
    let mut run = 0;
    for c in code.chars() {
        if c == '`' {
            run += 1;
            max_run = max_run.max(run);
        } else {
            run = 0;
        }
    }
    let fence = "`".repeat(max_run + 1);
    out.push_str(&fence);
    out.push_str(code);
    out.push_str(&fence);
}

/// Returns any inflectional suffix absorbed into a closed inline-code token.
///
/// The tokenizer can leave text that follows the closing fence in the raw token; recovering that
/// suffix prevents emphasis repair from changing adjacent prose.
fn inline_code_suffix<'a>(raw: &'a str, code: &'a str) -> &'a str {
    let fence_len = raw.chars().take_while(|&ch| ch == '`').count();
    if fence_len == 0 {
        return "";
    }
    let Some((opening, rest)) = raw.split_at_checked(fence_len) else {
        return "";
    };
    rest.strip_prefix(code)
        .and_then(|after| after.strip_prefix(opening))
        .unwrap_or_default()
}

/// Re-emits code using a safe fence and restores text following its closing delimiter.
fn push_code_with_suffix(raw: &str, code: &str, out: &mut String) {
    push_code(code, out);
    out.push_str(inline_code_suffix(raw, code));
}

/// Tests whether a source line contains marker adjacency that can cross an inline-code token.
fn has_code_emphasis_adjacent(source: &str) -> bool {
    source.contains("`*") || source.contains("`_") || source.contains("*`") || source.contains("_`")
}

/// Handles text before code, holding marker-only text until a matching close marker is seen.
///
/// Ordinary text is emitted immediately so unrelated prose remains byte-for-byte unchanged.
fn handle_text_token<'a>(
    raw: &'a str,
    next: Option<&Token<'a>>,
    out: &mut String,
    pending: &mut &'a str,
) {
    if !next.is_some_and(|token| matches!(token, Token::Code { .. })) {
        out.push_str(raw);
        return;
    }

    let (lead, body, trail) = split_marks(raw);
    if body.is_empty() && trail.is_empty() {
        *pending = lead;
        return;
    }

    out.push_str(lead);
    out.push_str(body);
    *pending = trail;
}

/// Reports whether `next` is a bare marker run matching the pending opener.
///
/// A closing run must equal the opener exactly and carry no body of its own:
/// `mid` and `trail` are empty, so the token is nothing but the marks that close
/// the pair already open.
fn closes_pending_marker(pending: &str, next: &str) -> bool {
    let (lead, mid, trail) = split_marks(next);
    pending == lead && mid.is_empty() && trail.is_empty()
}

/// Folds a code token into a pending marker pair when the following token closes that pair.
fn try_fold_matching_emphasis<'a>(
    tokens: &mut Peekable<IntoIter<Token<'a>>>,
    pending: &mut &'a str,
    raw: &'a str,
    code: &str,
    out: &mut String,
) -> bool {
    let Some(Token::Text(next)) = tokens.peek() else {
        return false;
    };
    if closes_pending_marker(pending, next) {
        let (lead, ..) = split_marks(next);
        out.push_str(pending);
        push_code_with_suffix(raw, code, out);
        out.push_str(lead);
        *pending = "";
        tokens.next();
        return true;
    }
    false
}

/// Separates marker affixes around a code token and records whether it needs re-serialisation.
///
/// Mixed marker and text tokens are left structurally untouched because moving only part of one
/// would change emphasis semantics.
fn consume_code_affixes<'a>(
    tokens: &mut Peekable<IntoIter<Token<'a>>>,
    pending: &mut &'a str,
) -> (&'a str, &'a str, bool) {
    let mut prefix = std::mem::take(pending);
    let mut suffix = "";
    let mut modified = !prefix.is_empty();

    let Some(Token::Text(next)) = tokens.peek_mut() else {
        return (prefix, suffix, modified);
    };

    let (lead, mid, _) = split_marks(next);
    if lead.is_empty() {
        return (prefix, suffix, modified);
    }

    modified = true;
    if prefix.is_empty() {
        prefix = lead;
    } else if mid.is_empty() {
        suffix = lead;
    } else {
        prefix = "";
    }
    *next = next.trim_start_matches(['*', '_']);
    (prefix, suffix, modified)
}

/// Emits a code token after applying marker pairing found in surrounding text tokens.
fn handle_code_token<'a>(
    tokens: &mut Peekable<IntoIter<Token<'a>>>,
    code_token: (&'a str, &'a str),
    out: &mut String,
    pending: &mut &'a str,
) {
    let (raw, code) = code_token;
    if !pending.is_empty() && try_fold_matching_emphasis(tokens, pending, raw, code, out) {
        return;
    }

    let (prefix, suffix, modified) = consume_code_affixes(tokens, pending);
    out.push_str(prefix);
    if modified {
        push_code_with_suffix(raw, code, out);
    } else {
        out.push_str(raw);
    }
    out.push_str(suffix);
}

/// Merge contiguous code and emphasis spans.
///
/// Groups of emphasis markers and inline code with no separating spaces are
/// normalized so that emphasis markers wrap the entire group or are removed
/// when they solely surround code.
///
/// # Examples
///
/// ```
/// use mdtablefix::code_emphasis::fix_code_emphasis;
/// let lines = vec!["`code`**text**".to_string()];
/// assert_eq!(
///     fix_code_emphasis(&lines),
///     vec!["**`code`text**".to_string()]
/// );
/// ```
#[must_use]
pub fn fix_code_emphasis(lines: &[String]) -> Vec<String> {
    if lines.is_empty() {
        return Vec::new();
    }
    let trailing_blanks = lines.iter().rev().take_while(|l| l.is_empty()).count();
    if trailing_blanks == lines.len() {
        return vec![String::new(); lines.len()];
    }
    let source = lines.join("\n");
    if !has_code_emphasis_adjacent(&source) {
        return lines.to_vec();
    }
    let mut tokens = tokenize_markdown(&source).into_iter().peekable();
    let mut out = String::new();
    let mut pending = "";
    while let Some(token) = tokens.next() {
        match token {
            Token::Text(raw) => handle_text_token(raw, tokens.peek(), &mut out, &mut pending),
            Token::Code { raw, code, .. } => {
                handle_code_token(&mut tokens, (raw, code), &mut out, &mut pending);
            }
            Token::Fence(f) => out.push_str(f),
            Token::Newline => out.push('\n'),
        }
    }
    process_text(&out, trailing_blanks)
}

#[cfg(test)]
mod tests {
    //! Unit tests for code-emphasis normalization.

    use super::*;

    #[test]
    fn merges_emphasis_and_code() {
        let input = vec![
            "`StepContext`** Enhancement (in **`crates/rstest-bdd/src/context.rs`**)**".to_owned(),
        ];
        let expected = vec![
            "**`StepContext` Enhancement (in `crates/rstest-bdd/src/context.rs`)**".to_owned(),
        ];
        assert_eq!(fix_code_emphasis(&input), expected);
    }

    #[test]
    fn ignores_simple_text() {
        let input = vec!["nothing here".to_owned()];
        assert_eq!(fix_code_emphasis(&input), input);
    }

    #[test]
    fn preserves_emphasised_code_with_inflectional_suffix() {
        let input = vec!["*`VarGuard`s*".to_owned(), "**`fetch`ed**".to_owned()];
        assert_eq!(fix_code_emphasis(&input), input);
    }

    #[test]
    fn preserves_emphasised_code_only() {
        let input = vec!["**`code`**".to_owned()];
        assert_eq!(fix_code_emphasis(&input), input);
    }

    #[test]
    fn preserves_inner_backticks_in_code() {
        let input = vec!["``a`b``".to_owned()];
        assert_eq!(fix_code_emphasis(&input), input);
    }

    #[test]
    fn preserves_standalone_code() {
        let input = vec!["before `code` after".to_owned()];
        assert_eq!(fix_code_emphasis(&input), input);
    }

    #[rstest::rstest]
    #[case("**__", ("**__", "", ""))]
    #[case("", ("", "", ""))]
    #[case("_*é✨*_", ("_*", "é✨", "*_"))]
    fn split_marks_preserves_each_run(#[case] raw: &str, #[case] expected: (&str, &str, &str)) {
        assert_eq!(
            split_marks(raw),
            expected,
            "incorrect marker split for {raw:?}"
        );
    }

    #[rstest::rstest]
    #[case("``λ`x``s", "λ`x", "s")]
    #[case("`λ`s", "x", "")]
    #[case("``λ`s", "λ", "")]
    #[case("λ", "λ", "")]
    fn suffix_requires_matching_fences_and_payload(
        #[case] raw: &str,
        #[case] code: &str,
        #[case] expected: &str,
    ) {
        assert_eq!(
            inline_code_suffix(raw, code),
            expected,
            "wrong suffix for {raw:?}"
        );
    }

    #[test]
    fn splits_body_ending_in_a_multibyte_character() {
        // The body ends with a three-byte ellipsis, so the byte after the last
        // non-marker character is not `index + 1`.
        assert_eq!(split_marks("text…"), ("", "text…", ""));
        assert_eq!(split_marks("text…*"), ("", "text…", "*"));
        assert_eq!(split_marks("**text…**"), ("**", "text…", "**"));
        assert_eq!(split_marks("…_"), ("", "…", "_"));
    }

    #[test]
    fn keeps_multibyte_text_adjacent_to_code() {
        // Splitting the leading text on a char boundary used to panic here:
        // the ellipsis is three bytes, and `index + 1` landed inside it.
        let input = vec!["text…*`code`".to_owned()];
        assert_eq!(fix_code_emphasis(&input), input);
    }

    #[test]
    fn consume_code_affixes_clears_mixed_pending_prefix() {
        let mut tokens = vec![Token::Text("*lead*tail")].into_iter().peekable();
        let mut pending = "**";

        let (prefix, suffix, modified) = consume_code_affixes(&mut tokens, &mut pending);

        assert_eq!((prefix, suffix, modified), ("", "", true));
        assert_eq!(tokens.next(), Some(Token::Text("lead*tail")));
    }
}
