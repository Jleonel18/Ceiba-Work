//! Markdown to HTML for the comments of an issue (E4-4, D49).
//!
//! The renderer never emits the raw HTML that the Markdown carries: those
//! events become text, so the browser shows the tags instead of running
//! them. Links may only point at `http`, `https` or `mailto`; any other
//! scheme is left as text. Images are dropped, so a comment never loads a
//! resource from outside.

use pulldown_cmark::{Event, LinkType, Options, Parser, Tag, TagEnd, html};

/// Renders the Markdown of a comment into safe HTML.
pub fn to_html(markdown: &str) -> String {
    let options = Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TABLES;
    let mut events = Vec::new();
    let mut in_image = false;
    let mut in_link = false;
    for event in Parser::new_ext(markdown, options) {
        if in_image {
            if matches!(event, Event::End(TagEnd::Image)) {
                in_image = false;
            }
            continue;
        }
        if in_link {
            if matches!(event, Event::End(TagEnd::Link)) {
                in_link = false;
            }
            // Its words stay, as text: also the code inside it.
            if let Event::Text(text) | Event::Code(text) = event {
                events.push(Event::Text(text));
            }
            continue;
        }
        match event {
            Event::Html(text) | Event::InlineHtml(text) => events.push(Event::Text(text)),
            Event::Start(Tag::Image { .. }) => in_image = true,
            // An email autolink (`<ana@ejemplo.com>`) carries the address
            // without `mailto:`; the renderer adds it.
            Event::Start(Tag::Link {
                link_type: LinkType::Email,
                ..
            }) => events.push(event),
            Event::Start(Tag::Link { ref dest_url, .. }) if !allowed(dest_url) => {
                in_link = true;
            }
            other => events.push(other),
        }
    }
    let mut rendered = String::new();
    html::push_html(&mut rendered, events.into_iter());
    rendered
}

/// Whether a link may be rendered: only the schemes that are not scripts.
fn allowed(url: &str) -> bool {
    url.starts_with("http://") || url.starts_with("https://") || url.starts_with("mailto:")
}

#[cfg(test)]
mod tests {
    use super::to_html;

    #[test]
    fn raw_html_is_shown_as_text() {
        let rendered = to_html("<script>alert(1)</script>");
        assert!(!rendered.contains("<script>"));
        assert!(rendered.contains("&lt;script&gt;"));
    }

    #[test]
    fn links_without_a_safe_scheme_are_left_as_text() {
        let rendered = to_html("[x](javascript:alert(1))");
        assert!(!rendered.contains("javascript:"));
        let safe = to_html("[x](https://ceiba.example)");
        assert!(safe.contains("href=\"https://ceiba.example\""));
    }

    #[test]
    fn an_email_autolink_is_a_mailto_link() {
        let rendered = to_html("Escríbeme a <ana@ejemplo.com>");
        assert!(rendered.contains("href=\"mailto:ana@ejemplo.com\""));
    }

    #[test]
    fn the_code_of_a_refused_link_stays_as_text() {
        let rendered = to_html("[`npm i`](javascript:alert(1))");
        assert!(rendered.contains("npm i"));
        assert!(!rendered.contains("javascript:"));
    }

    #[test]
    fn images_are_dropped() {
        let rendered = to_html("![x](https://ceiba.example/a.png)");
        assert!(!rendered.contains("<img"));
        assert!(!rendered.contains("a.png"));
    }
}
