//! What the model can do besides answering. It decides alone, in the first line of its reply; the person is never asked.
//! One short line per action is all the model carries all the time. Longer notes are sent only once an action has been picked.
//!
//! To add one, for example directions: add a line to prompts/actions.txt and actions-large.txt ("ROUTE from | to - ..."), its word to ACTIONS, a condition to `on` if it needs
//! something on the stick, and an arm in `App::act` in main.rs. The page shows whatever event that arm sends.
//!
//! Text from documents cannot start an action: actions are read only from the first reply to the person's own message,
//! and no document text is in front of the model at that moment.

/// What this stick has right now.
#[derive(Clone, Copy)]
pub struct Has { pub library: bool, pub cards: bool, pub maps: bool, pub widget: bool }

/// Large models, here and at remote services, would rather describe a tool than ask for it, so they are told a little more plainly.
/// The same words make the small model answer facts from memory.
const SMALL: (&str, &str) = (include_str!("../prompts/system.txt"), include_str!("../prompts/actions.txt"));
const LARGE: (&str, &str) = (include_str!("../prompts/system-large.txt"), include_str!("../prompts/actions-large.txt"));
const ACTIONS: [&str; 5] = ["SEARCH", "CARD", "MAP", "WIDGET", "CHANGE"];

fn on(word: &str, h: Has) -> bool { match word { "SEARCH" => h.library, "CARD" => h.cards, "MAP" => h.maps, "CHANGE" => h.widget, _ => true } }

/// The fixed part of every request.
pub fn system(h: Has, large: bool) -> String {
    let (system, lines) = if large { LARGE } else { SMALL };
    lines.lines().filter(|l| on(l.split(' ').next().unwrap_or(""), h)).fold(system.trim_end().to_string(), |s, l| s + "\n" + l)
}

/// Only who the model is, without the list of actions: for the second step.
pub fn plain() -> &'static str { SMALL.0.lines().next().unwrap_or("") }

#[derive(Debug, PartialEq)]
pub enum Step {
    /// Not clear yet.
    Wait,
    /// An ordinary answer; this text can be shown.
    Say(String),
    /// An action and what it is about.
    Do(&'static str, String),
}

/// Reads a reply as it arrives and tells an action from an answer as early as possible.
pub struct Reader { has: Has, seen: String, answer: bool }
impl Reader {
    pub fn new(has: Has) -> Reader { Reader { has, seen: String::new(), answer: false } }
    pub fn feed(&mut self, t: &str) -> Step {
        if self.answer { return Step::Say(t.into()) }
        self.seen.push_str(t);
        self.look(false)
    }
    /// The reply is over.
    pub fn end(&mut self) -> Step { if self.answer { Step::Say(String::new()) } else { self.look(true) } }
    fn look(&mut self, over: bool) -> Step {
        let s = self.seen.trim_start_matches(|c: char| c.is_whitespace() || "`*#>-".contains(c));
        for w in ACTIONS {
            let Some(rest) = s.strip_prefix(w) else {
                if !over && w.starts_with(s) { return Step::Wait }
                continue
            };
            if !on(w, self.has) { continue }
            match rest.chars().next() { None if !over => return Step::Wait, Some(c) if c.is_alphanumeric() => continue, _ => {} }
            if !over && !rest.contains('\n') && rest.len() < 200 { return Step::Wait }
            // Small models like to repeat the explanation from the list after the dash.
            let arg: String = rest.lines().next().unwrap_or("").trim_start_matches([' ', '-', ':']).split(" - ").next().unwrap_or("").chars().filter(|c| !c.is_control()).take(120).collect();
            return Step::Do(w, arg.trim_matches(|c: char| c.is_whitespace() || "`*:\"'-–<>[]".contains(c)).to_string())
        }
        self.answer = true;
        Step::Say(std::mem::take(&mut self.seen))
    }
}

const WIDGET: &str = include_str!("../prompts/widget.txt");
/// How to write a widget. The lines below "---" are sent only when the request has one of their words.
pub fn widget_notes(about: &str) -> String {
    let (notes, extra) = WIDGET.split_once("\n---\n").unwrap_or((WIDGET, ""));
    let about = about.to_lowercase();
    let asked: Vec<&str> = about.split(|c: char| !c.is_alphanumeric()).collect();
    extra.lines().filter_map(|l| l.split_once(": ")).filter(|(words, _)| words.split('|').any(|w| asked.iter().any(|a| a.starts_with(w)))).fold(notes.to_string(), |s, (_, l)| s + "\n" + l)
}

/// The widget in a reply: its code blocks, or everything from the first tag on. Small models sometimes put the script in a second block.
/// The bool says whether the reply was finished.
pub fn html(reply: &str) -> Option<(String, bool)> {
    let mut parts = reply.split("```");
    let (first, blocks): (&str, Vec<&str>) = (parts.next().unwrap_or(""), parts.collect());
    let found: Vec<(String, &str)> = blocks.iter().step_by(2).filter_map(|b| b.split_once('\n')).map(|(kind, c)| (kind.trim().to_lowercase(), c.trim())).filter(|(_, c)| !c.is_empty()).collect();
    if found.is_empty() { return first.find('<').map(|i| (first[i..].trim().to_string(), true)).filter(|(c, _)| c.contains('>')) }
    let whole = found.iter().map(|(_, c)| *c).filter(|c| c.contains("<script") && !c.starts_with("<script")).max_by_key(|c| c.len());
    let code = whole.map(str::to_string).unwrap_or_else(|| found.iter().map(|(kind, c)| match kind.as_str() { "js" | "javascript" => format!("<script>{c}</script>"), "css" => format!("<style>{c}</style>"), _ => c.to_string() }).collect::<Vec<_>>().join("\n"));
    code.contains('<').then_some((code, blocks.len() % 2 == 0))
}

/// A complete page with a script in an ordinary answer, and its title.
pub fn page(answer: &str) -> Option<(String, String)> {
    let (code, whole) = html(answer).filter(|(c, _)| answer.contains("```html") && c.contains("<script") && c.len() <= crate::widgets::MAX_CODE)?;
    let title = code.split_once("<title>").and_then(|(_, r)| r.split_once("</title>")).map_or("", |(t, _)| t).to_string();
    whole.then(|| (crate::widgets::title(&title), code))
}

#[cfg(test)]
mod tests {
    use super::*;
    const ALL: Has = Has { library: true, cards: true, maps: true, widget: true };
    fn read(h: Has, parts: &[&str]) -> (String, Option<(&'static str, String)>) {
        let (mut r, mut text) = (Reader::new(h), String::new());
        for s in parts.iter().map(|p| Some(*p)).chain([None]) {
            let step = match s { Some(p) => r.feed(p), None => r.end() };
            match step { Step::Wait => {} Step::Say(t) => text += &t, Step::Do(w, a) => return (text, Some((w, a))) }
        }
        (text, None)
    }
    #[test]
    fn first_line_decides() {
        assert_eq!(read(ALL, &["WID", "GET Tip calc", "ulator\nmore"]), (String::new(), Some(("WIDGET", "Tip calculator".into()))));
        assert_eq!(read(ALL, &["**MAP** \"Delhi\""]), (String::new(), Some(("MAP", "Delhi".into()))));
        assert_eq!(read(ALL, &["SEARCH miles-to-km - look up facts\n"]), (String::new(), Some(("SEARCH", "miles-to-km".into()))));
        assert_eq!(read(ALL, &["CARD"]), (String::new(), Some(("CARD", String::new()))));
        assert_eq!(read(ALL, &["S", "ure. ", "MAP Delhi\n"]), ("Sure. MAP Delhi\n".into(), None));
        assert_eq!(read(ALL, &["Boil it.\n", "WIDGET x\n"]), ("Boil it.\nWIDGET x\n".into(), None)); // only the first line counts
        assert_eq!(read(ALL, &["MAPLE syrup"]), ("MAPLE syrup".into(), None));
        assert_eq!(read(Has { maps: false, ..ALL }, &["MAP Delhi"]), ("MAP Delhi".into(), None));
        for large in [false, true] { assert!(!system(Has { widget: false, ..ALL }, large).contains("CHANGE") && ACTIONS.iter().all(|w| system(ALL, large).contains(&format!("\n{w} ")))); }
    }
    #[test]
    fn code_is_found() {
        assert_eq!(html("Here:\n```html\n<p>a</p>\n```\nDone").unwrap(), ("<p>a</p>".into(), true));
        assert_eq!(html("```html\n<p>a").unwrap(), ("<p>a".into(), false)); // cut off
        assert_eq!(html("<p>a</p>").unwrap(), ("<p>a</p>".into(), true));
        assert_eq!(html("```html\n<b>1</b>\n```\nand\n```js\nx()\n```").unwrap(), ("<b>1</b>\n<script>x()</script>".into(), true));
        assert_eq!(html("```html\n<b>1</b>\n```\n```html\n<script>x()</script>\n```").unwrap().0, "<b>1</b>\n<script>x()</script>");
        assert!(widget_notes("A timer").contains("beep()") && !widget_notes("A timer").contains("chart(") && !widget_notes("tips").contains("beep"));
        assert_eq!(page("Here:\n```html\n<title>List</title><ul></ul><script>x()</script>\n```\nSave it.").unwrap().0, "List");
        assert!(page("```html\n<b>only text</b>\n```").is_none() && page("```js\nx()\n```").is_none() && page("```html\n<p><script>x()").is_none());
        assert!(html("no code").is_none() && html("a < b").is_none());
    }
}
