//! Inline Markdown of the generated table cells as HTML, for the docs
//! components that render the generated JSON: code spans, links, bold,
//! backslash escapes and the raw HTML the cells already carry.

/// `md` (one line of inline Markdown) as HTML. Raw HTML passes through,
/// with JSX's `className` as `class`.
pub fn html(md: &str) -> String {
    let mut out = String::with_capacity(md.len() + 16);
    let mut rest = md;
    while let Some(c) = rest.chars().next() {
        if c == '\\' {
            if let Some(n) = rest[1..].chars().next().filter(char::is_ascii_punctuation) {
                out.push(n);
                rest = &rest[1 + n.len_utf8()..];
                continue;
            }
        } else if let Some(r) = rest.strip_prefix("**") {
            if let Some(end) = r.find("**") {
                out.push_str(&format!("<strong>{}</strong>", html(&r[..end])));
                rest = &r[end + 2..];
                continue;
            }
        } else if let Some(r) = rest.strip_prefix('`') {
            if let Some(end) = r.find('`') {
                out.push_str(&format!("<code>{}</code>", &r[..end]));
                rest = &r[end + 1..];
                continue;
            }
        } else if let Some(r) = rest.strip_prefix('[') {
            if let Some((text, url, tail)) = link(r) {
                out.push_str(&format!("<a href=\"{url}\">{}</a>", html(text)));
                rest = tail;
                continue;
            }
        } else if let Some(r) = rest.strip_prefix("className=") {
            out.push_str("class=");
            rest = r;
            continue;
        }
        out.push(c);
        rest = &rest[c.len_utf8()..];
    }
    out
}

/// `text](url)rest` after a `[`: the text holds no brackets, the URL no
/// spaces or parentheses.
fn link(r: &str) -> Option<(&str, &str, &str)> {
    let close = r.find("](")?;
    let text = &r[..close];
    if text.contains(['[', ']']) {
        return None;
    }
    let after = &r[close + 2..];
    let end = after.find(')')?;
    let url = &after[..end];
    if url.is_empty() || url.contains([' ', '(']) {
        return None;
    }
    Some((text, url, &after[end + 1..]))
}

#[cfg(test)]
mod tests {
    use super::html;

    #[test]
    fn inline_markdown() {
        assert_eq!(
            html("See [`A/B`](#A/B), **x** and a\\|b, n/m\\*"),
            "See <a href=\"#A/B\"><code>A/B</code></a>, <strong>x</strong> and a|b, n/m*"
        );
        assert_eq!(
            html("—<br/><span className=\"rule-note\">[sic] (a)</span>"),
            "—<br/><span class=\"rule-note\">[sic] (a)</span>"
        );
        assert_eq!(
            html("[§5&nbsp;#1](/x#req-1)"),
            "<a href=\"/x#req-1\">§5&nbsp;#1</a>"
        );
    }
}
