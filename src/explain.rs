use fancy_regex::{Assertion, Expr, LookAround};

#[derive(Clone)]
pub struct ExplainLine {
    pub depth: usize,
    pub description: String,
    pub regex_fragment: String,
}

pub fn explain_regex(pattern: &str) -> Result<Vec<ExplainLine>, String> {
    if pattern.is_empty() {
        return Ok(vec![]);
    }

    let tree = Expr::parse_tree(pattern).map_err(|e| e.to_string())?;
    let mut lines = Vec::new();
    explain_expr(&tree.expr, 0, &mut lines);

    if lines.len() > 1 {
        lines.push(ExplainLine {
            depth: 0,
            description: String::new(),
            regex_fragment: String::new(),
        });
        lines.push(ExplainLine {
            depth: 0,
            description: format!(
                "Pattern summary: {} top-level component(s)",
                count_top_level(&tree.expr)
            ),
            regex_fragment: String::new(),
        });
    }

    Ok(lines)
}

fn count_top_level(expr: &Expr) -> usize {
    match expr {
        Expr::Concat(exprs) => exprs.len(),
        Expr::Empty => 0,
        _ => 1,
    }
}

fn explain_expr(expr: &Expr, depth: usize, lines: &mut Vec<ExplainLine>) {
    match expr {
        Expr::Empty => {
            lines.push(ExplainLine {
                depth,
                description: "empty expression (matches empty string)".into(),
                regex_fragment: String::new(),
            });
        }
        Expr::Any { newline } => {
            let desc = if *newline {
                "any character (including newline) -- use (?s) flag to enable"
            } else {
                "any single character (except newline)"
            };
            lines.push(ExplainLine {
                depth,
                description: desc.into(),
                regex_fragment: ".".into(),
            });
        }
        Expr::Assertion(assertion) => {
            let (desc, frag) = explain_assertion(assertion);
            lines.push(ExplainLine {
                depth,
                description: desc,
                regex_fragment: frag,
            });
        }
        Expr::Literal { val, casei } => {
            let desc = if *casei {
                format!(
                    "literal text \"{}\" (case-insensitive, matches \"{}\" too)",
                    val,
                    toggle_case(val)
                )
            } else {
                format!("literal text \"{}\" (exact match)", val)
            };
            lines.push(ExplainLine {
                depth,
                description: desc,
                regex_fragment: val.clone(),
            });
        }
        Expr::Concat(exprs) => {
            for e in exprs {
                explain_expr(e, depth, lines);
            }
        }
        Expr::Alt(exprs) => {
            lines.push(ExplainLine {
                depth,
                description: format!(
                    "alternation (|): try each of the following {} options in order",
                    exprs.len()
                ),
                regex_fragment: "|".into(),
            });
            for (i, e) in exprs.iter().enumerate() {
                lines.push(ExplainLine {
                    depth: depth + 1,
                    description: format!("option {} of {}:", i + 1, exprs.len()),
                    regex_fragment: String::new(),
                });
                explain_expr(e, depth + 2, lines);
            }
        }
        Expr::Group(inner) => {
            let group_num = count_groups_before(lines) + 1;
            lines.push(ExplainLine {
                depth,
                description: format!(
                    "capturing group #{} -- captured text available as ${}",
                    group_num, group_num
                ),
                regex_fragment: "(".into(),
            });
            explain_expr(inner, depth + 1, lines);
            lines.push(ExplainLine {
                depth,
                description: format!("end of group #{}", group_num),
                regex_fragment: ")".into(),
            });
        }
        Expr::LookAround(inner, kind) => {
            let (desc, frag, tip) = match kind {
                LookAround::LookAhead => (
                    "positive lookahead: asserts that what immediately follows matches",
                    "(?=",
                    "Zero-width: does not consume characters, only checks ahead.",
                ),
                LookAround::LookAheadNeg => (
                    "negative lookahead: asserts that what immediately follows does NOT match",
                    "(?!",
                    "Zero-width: fails if the inner pattern matches ahead.",
                ),
                LookAround::LookBehind => (
                    "positive lookbehind: asserts that what immediately precedes matches",
                    "(?<=",
                    "Zero-width: does not consume characters, only checks behind.",
                ),
                LookAround::LookBehindNeg => (
                    "negative lookbehind: asserts that what immediately precedes does NOT match",
                    "(?<!",
                    "Zero-width: fails if the inner pattern matches behind.",
                ),
            };
            lines.push(ExplainLine {
                depth,
                description: desc.into(),
                regex_fragment: frag.into(),
            });
            explain_expr(inner, depth + 1, lines);
            lines.push(ExplainLine {
                depth: depth + 1,
                description: format!("  {}", tip),
                regex_fragment: String::new(),
            });
        }
        Expr::Repeat {
            child,
            lo,
            hi,
            greedy,
        } => {
            let (quantifier_desc, tip) = format_quantifier(*lo, *hi, *greedy);
            lines.push(ExplainLine {
                depth,
                description: quantifier_desc,
                regex_fragment: String::new(),
            });
            explain_expr(child, depth + 1, lines);
            if !tip.is_empty() {
                lines.push(ExplainLine {
                    depth: depth + 1,
                    description: tip,
                    regex_fragment: String::new(),
                });
            }
        }
        Expr::Delegate { inner, casei, .. } => {
            let desc = explain_delegate(inner, *casei);
            lines.push(ExplainLine {
                depth,
                description: desc,
                regex_fragment: inner.clone(),
            });
        }
        Expr::Backref { group, casei } => {
            let desc = if *casei {
                format!(
                    "backreference \\{0}: re-match the exact text captured by group #{0} (case-insensitive)",
                    group
                )
            } else {
                format!(
                    "backreference \\{0}: re-match the exact text captured by group #{0}",
                    group
                )
            };
            lines.push(ExplainLine {
                depth,
                description: desc,
                regex_fragment: format!("\\{}", group),
            });
        }
        Expr::BackrefWithRelativeRecursionLevel {
            group,
            relative_level,
            casei,
        } => {
            let case_note = if *casei { " (case-insensitive)" } else { "" };
            let desc = format!(
                "backreference \\{0} at recursion level {1}: re-match group #{0} from {1} level(s) of recursion{2}",
                group, relative_level, case_note
            );
            lines.push(ExplainLine {
                depth,
                description: desc,
                regex_fragment: format!("\\{}", group),
            });
        }
        Expr::AtomicGroup(inner) => {
            lines.push(ExplainLine {
                depth,
                description:
                    "atomic group: once matched, the engine will not backtrack into this group"
                        .into(),
                regex_fragment: "(?>".into(),
            });
            explain_expr(inner, depth + 1, lines);
            lines.push(ExplainLine {
                depth: depth + 1,
                description: "  Useful for performance: prevents catastrophic backtracking.".into(),
                regex_fragment: String::new(),
            });
        }
        Expr::KeepOut => {
            lines.push(ExplainLine {
                depth,
                description: "\\K: reset match start position (everything before \\K is excluded from the final match, but still required to match)".into(),
                regex_fragment: "\\K".into(),
            });
        }
        Expr::ContinueFromPreviousMatchEnd => {
            lines.push(ExplainLine {
                depth,
                description: "\\G: anchor to where the previous match ended (useful in iterative/global matching)".into(),
                regex_fragment: "\\G".into(),
            });
        }
        Expr::BackrefExistsCondition(group) => {
            lines.push(ExplainLine {
                depth,
                description: format!(
                    "conditional: test whether group #{} participated in the match",
                    group
                ),
                regex_fragment: format!("(?({})", group),
            });
        }
        Expr::Conditional {
            condition,
            true_branch,
            false_branch,
        } => {
            lines.push(ExplainLine {
                depth,
                description: "conditional expression: if/then/else based on a condition".into(),
                regex_fragment: String::new(),
            });
            lines.push(ExplainLine {
                depth: depth + 1,
                description: "condition:".into(),
                regex_fragment: String::new(),
            });
            explain_expr(condition, depth + 2, lines);
            lines.push(ExplainLine {
                depth: depth + 1,
                description: "then (if condition is true):".into(),
                regex_fragment: String::new(),
            });
            explain_expr(true_branch, depth + 2, lines);
            lines.push(ExplainLine {
                depth: depth + 1,
                description: "else (if condition is false):".into(),
                regex_fragment: String::new(),
            });
            explain_expr(false_branch, depth + 2, lines);
        }
        Expr::SubroutineCall(group) => {
            lines.push(ExplainLine {
                depth,
                description: format!(
                    "subroutine call to group #{}: re-executes the pattern of group #{} (not a backreference -- re-matches, does not replay captured text)",
                    group, group
                ),
                regex_fragment: format!("(?{})", group),
            });
        }
        Expr::UnresolvedNamedSubroutineCall { name, .. } => {
            lines.push(ExplainLine {
                depth,
                description: format!(
                    "subroutine call to group '{}': re-executes the pattern of the named group (not a backreference -- re-matches, does not replay captured text)",
                    name
                ),
                regex_fragment: format!("(?&{})", name),
            });
        }
    }
}

fn count_groups_before(lines: &[ExplainLine]) -> usize {
    lines
        .iter()
        .filter(|l| l.description.starts_with("capturing group"))
        .count()
}

fn toggle_case(s: &str) -> String {
    s.chars()
        .map(|c| {
            if c.is_uppercase() {
                c.to_lowercase().next().unwrap_or(c)
            } else {
                c.to_uppercase().next().unwrap_or(c)
            }
        })
        .collect()
}

fn explain_assertion(assertion: &Assertion) -> (String, String) {
    match assertion {
        Assertion::StartText => (
            "\\A: start of the entire string (ignores multiline mode)".into(),
            "\\A".into(),
        ),
        Assertion::EndText => (
            "\\z: end of the entire string (ignores multiline mode)".into(),
            "\\z".into(),
        ),
        Assertion::StartLine { crlf: true } => {
            ("^: start of a line (CRLF mode)".into(), "^".into())
        }
        Assertion::StartLine { crlf: false } => (
            "^: start of a line (or string in single-line mode)".into(),
            "^".into(),
        ),
        Assertion::EndLine { crlf: true } => ("$: end of a line (CRLF mode)".into(), "$".into()),
        Assertion::EndLine { crlf: false } => (
            "$: end of a line (or string in single-line mode)".into(),
            "$".into(),
        ),
        Assertion::WordBoundary => (
            "\\b: word boundary (between a word char and a non-word char)".into(),
            "\\b".into(),
        ),
        Assertion::NotWordBoundary => (
            "\\B: NOT a word boundary (between two word chars or two non-word chars)".into(),
            "\\B".into(),
        ),
        Assertion::LeftWordBoundary => (
            "left word boundary: position before the start of a word".into(),
            "\\b{start}".into(),
        ),
        Assertion::RightWordBoundary => (
            "right word boundary: position after the end of a word".into(),
            "\\b{end}".into(),
        ),
        _ => (format!("{:?}", assertion), String::new()),
    }
}

fn format_quantifier(lo: usize, hi: usize, greedy: bool) -> (String, String) {
    let greedy_label = if greedy { "greedy" } else { "lazy" };
    let tip = if greedy {
        "Greedy: matches as many repetitions as possible, then backtracks."
    } else {
        "Lazy: matches as few repetitions as possible, then expands."
    };

    let range = if lo == 0 && hi == usize::MAX {
        format!(
            "zero or more times ({}) -- equivalent to *{}",
            greedy_label,
            if greedy { "" } else { "?" }
        )
    } else if lo == 1 && hi == usize::MAX {
        format!(
            "one or more times ({}) -- equivalent to +{}",
            greedy_label,
            if greedy { "" } else { "?" }
        )
    } else if lo == 0 && hi == 1 {
        format!(
            "optional, zero or one time ({}) -- equivalent to ?{}",
            greedy_label,
            if greedy { "" } else { "?" }
        )
    } else if lo == hi {
        format!("exactly {} time(s) -- always matches this exact count", lo)
    } else if hi == usize::MAX {
        format!("{} or more times ({})", lo, greedy_label)
    } else {
        format!("between {} and {} times ({})", lo, hi, greedy_label)
    };

    (format!("repeat: {}", range), tip.into())
}

fn explain_delegate(inner: &str, casei: bool) -> String {
    let case_note = if casei { " (case-insensitive)" } else { "" };

    let desc = match inner {
        "\\d" => "digit: any character in [0-9]".into(),
        "\\D" => "non-digit: any character NOT in [0-9]".into(),
        "\\w" => "word character: any of [a-zA-Z0-9_]".into(),
        "\\W" => "non-word character: anything NOT in [a-zA-Z0-9_]".into(),
        "\\s" => "whitespace: space, tab, newline, carriage return, etc. [\\t\\n\\r\\f\\v ]".into(),
        "\\S" => "non-whitespace: any character that is NOT whitespace".into(),
        "\\h" => "hex digit: any character in [0-9A-Fa-f]".into(),
        "\\H" => "non-hex digit: any character NOT in [0-9A-Fa-f]".into(),
        _ => {
            if inner.starts_with('[') && inner.ends_with(']') {
                let inner_chars = &inner[1..inner.len() - 1];
                if inner_chars.starts_with('^') {
                    format!(
                        "negated character class {}: any character NOT in this set",
                        inner
                    )
                } else {
                    format!(
                        "character class {}: any single character in this set",
                        inner
                    )
                }
            } else {
                format!("delegated pattern: {}", inner)
            }
        }
    };
    format!("{}{}", desc, case_note)
}
