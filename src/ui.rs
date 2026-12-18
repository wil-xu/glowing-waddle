use std::ops::Range;

use ratatui::Frame;
use ratatui::layout::Constraint;
use ratatui::layout::Layout;
use ratatui::layout::Rect;
use ratatui::style::Color;
use ratatui::style::Modifier;
use ratatui::style::Style;
use ratatui::style::Stylize;
use ratatui::text::Line;
use ratatui::text::Span;
use ratatui::widgets::Block;
use ratatui::widgets::BorderType;
use ratatui::widgets::Clear;
use ratatui::widgets::Padding;
use ratatui::widgets::Paragraph;
use ratatui::widgets::Wrap;

use crate::app;
use crate::app::App;
use crate::app::CommentPath;
use crate::app::Density;
use crate::app::Feed;
use crate::app::Field;
use crate::app::Help;
use crate::app::Hits;
use crate::app::Mode;
use crate::app::ProfileTab;
use crate::app::Query;
use crate::app::Sort;
use crate::app::Spot;
use crate::app::Target;
use crate::data::Comment;
use crate::data::MAX_BODY_CHARS;
use crate::data::MAX_COMMENT_CHARS;
use crate::data::MAX_TITLE_CHARS;
use crate::data::Poll;
use crate::data::Post;
use crate::data::Vote;
use crate::data::YOU;

const ORANGE: Color = Color::Rgb(255, 69, 0);
const PERIWINKLE: Color = Color::Rgb(113, 147, 255);
const DIM: Color = Color::Rgb(129, 131, 132);
const BORDER: Color = Color::Rgb(52, 53, 54);
const HIGHLIGHT_BG: Color = Color::Rgb(39, 39, 41);
/// The title of a post you've opened: the dim grey of the meta, not bold,
/// against the bold white of an unread title, like a visited link on Reddit.
const READ_TITLE: Style = Style::new().fg(DIM);

const NAV_WIDTH: u16 = 22;
const SIDEBAR_WIDTH: u16 = 32;
const VOTE_WIDTH: u16 = 6;
const PREVIEW_LINES: usize = 2;
/// A compact row's score column: wide enough for every seed score, so the
/// arrows line up from row to row.
const SCORE_WIDTH: usize = 5;
/// The room a compact row keeps for its title by shortening its meta.
const MIN_TITLE: usize = 20;
/// The composer's text rows, inside its border.
const COMPOSER_ROWS: u16 = 3;
/// The find bar's text rows, inside its border.
const FIND_ROWS: u16 = 1;
/// The Create a post form's Title field's text rows, inside its border.
const FORM_TITLE_ROWS: u16 = 2;
/// The widest a poll result's bar gets, so it stays a bar on a wide
/// terminal.
const POLL_BAR_MAX: usize = 20;
/// The narrowest bar a poll result draws. With less room it goes.
const POLL_BAR_MIN: usize = 4;
/// The room a poll result keeps for its label before the bar has to go.
const POLL_LABEL_MIN: usize = 12;

fn compact(n: i64) -> String {
    if n.abs() < 1_000 {
        return n.to_string();
    }
    let k = format!("{:.1}", n as f64 / 1_000.0);
    format!("{}k", k.trim_end_matches(".0"))
}

fn age(hours: u32) -> String {
    match hours {
        0 => "just now".to_owned(),
        1..24 => format!("{hours}h ago"),
        _ => format!("{}d ago", hours / 24),
    }
}

/// Greedy word wrap. Words longer than `width` are hard-split.
fn wrap(text: &str, width: usize) -> Vec<String> {
    let width = width.max(1);
    text.split('\n')
        .flat_map(|para| {
            let mut lines = Vec::new();
            let mut cur = String::new();
            for word in para.split_whitespace() {
                let mut word: Vec<char> = word.chars().collect();
                while word.len() > width {
                    if !cur.is_empty() {
                        lines.push(std::mem::take(&mut cur));
                    }
                    lines.push(word.drain(..width).collect());
                }
                let word_len = word.len();
                let word: String = word.into_iter().collect();
                let needed = cur.chars().count() + usize::from(!cur.is_empty()) + word_len;
                if needed > width && !cur.is_empty() {
                    lines.push(std::mem::take(&mut cur));
                }
                if !cur.is_empty() {
                    cur.push(' ');
                }
                cur.push_str(&word);
            }
            lines.push(cur);
            lines
        })
        .collect()
}

fn truncate(text: &str, width: usize) -> String {
    if text.chars().count() <= width {
        return text.to_owned();
    }
    let mut s: String = text.chars().take(width.saturating_sub(1)).collect();
    s.push('…');
    s
}

fn vote_color(vote: Vote) -> Color {
    match vote {
        Vote::Up => ORANGE,
        Vote::None => Color::White,
        Vote::Down => PERIWINKLE,
    }
}

/// Draws the whole screen and records in `app.hits` where each clickable
/// thing ended up.
pub(crate) fn render(frame: &mut Frame, app: &mut App) {
    let mut hits = Hits::default();
    let [header, body, footer] = Layout::vertical([
        Constraint::Length(3),
        Constraint::Min(0),
        Constraint::Length(1),
    ])
    .areas(frame.area());

    render_header(frame, app, header, &mut hits);
    render_footer(frame, app, footer);

    let show_nav = body.width >= 70;
    let show_sidebar = body.width >= 100;
    let [nav, main, sidebar] = Layout::horizontal([
        Constraint::Length(if show_nav { NAV_WIDTH } else { 0 }),
        Constraint::Min(0),
        Constraint::Length(if show_sidebar { SIDEBAR_WIDTH } else { 0 }),
    ])
    .areas(body);

    if show_nav {
        render_nav(frame, app, nav, &mut hits);
    }
    if show_sidebar {
        render_sidebar(frame, app, sidebar, &mut hits);
    }
    match app.mode {
        Mode::Post { scroll } | Mode::Compose { scroll, .. } | Mode::Find { scroll, .. } => {
            render_post(frame, app, main, scroll, &mut hits)
        }
        Mode::Feed | Mode::Search => render_feed(frame, app, main, &mut hits),
        Mode::Create => render_create(frame, app, main),
        Mode::Profile => render_profile(frame, app, main, &mut hits),
    }
    // Last, so it covers the body as drawn. Header and footer stay.
    render_help(frame, app, body, &mut hits);
    app.hits = Some(hits);
}

fn render_header(frame: &mut Frame, app: &App, area: Rect, hits: &mut Hits) {
    let block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(BORDER);
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let [logo, search, user] = Layout::horizontal([
        Constraint::Length(12),
        Constraint::Min(10),
        Constraint::Length(28),
    ])
    .spacing(2)
    .areas(inner);

    frame.render_widget(
        Line::from(vec![
            Span::styled(" ◉ ", Style::new().fg(Color::White).bg(ORANGE).bold()),
            Span::styled(" workit", Style::new().fg(Color::White).bold()),
        ]),
        logo,
    );

    let searching = app.mode == Mode::Search;
    let search_line = if searching {
        Line::from(vec![
            Span::styled(" ⌕ ", Style::new().fg(ORANGE)),
            Span::raw(app.query.clone()),
            Span::styled(
                "▏",
                Style::new().fg(ORANGE).add_modifier(Modifier::SLOW_BLINK),
            ),
        ])
    } else if app.query.is_empty() {
        Line::from(vec![
            Span::styled(" ⌕ ", Style::new().fg(DIM)),
            Span::styled(format!("Search {}", app.feed_name()), Style::new().fg(DIM)),
        ])
    } else {
        Line::from(vec![
            Span::styled(" ⌕ ", Style::new().fg(DIM)),
            Span::raw(app.query.clone()),
            Span::styled("  (esc to clear)", Style::new().fg(DIM)),
        ])
    };
    let bg = if searching {
        HIGHLIGHT_BG
    } else {
        Color::Reset
    };
    frame.render_widget(Paragraph::new(search_line).bg(bg), search);
    hits.regions.push((search, Target::Search));

    frame.render_widget(
        Line::from(vec![
            Span::styled("● ", Style::new().fg(Color::Green)),
            Span::styled(format!("u/{YOU}"), Style::new().bold()),
            Span::styled(
                format!("  ✦ {} karma", compact(i64::from(app.karma))),
                Style::new().fg(DIM),
            ),
        ])
        .right_aligned(),
        user,
    );
}

/// A footer hint: a key, then what it does.
type Hint = (&'static str, &'static str);

// Every hint set must fit on one line at 80 columns, counting the blank after
// the last hint, on every feed, in both views.
//
// The feed sets leave out `j/k` (which the post view set shows), `c` and
// `Tab` (only `1-4`). With `J join` the group set would be 84 with
// `enter open`, and with `v view` the plain set would be too, so both leave
// it out: Enter is the most guessable key, and clicking a card or a compact
// row opens it too. Adding `? help` made the group set 88, so both sets now
// give up `v view` for it: the view switch (`▦ Card` / `≡ Compact`) on the tab
// row already names the view and toggles it on a click, and `?` lists `v`
// along with every other key the footer can't fit. That leaves 72 and 80, and
// the group set is still the plain set plus `J join`.
const FEED_HINTS: &[Hint] = &[
    ("a/z", "vote"),
    ("1-4", "sort"),
    ("[/]", "feed"),
    ("/", "search"),
    ("s", "save"),
    ("h", "hide"),
    ("?", "help"),
    ("q", "quit"),
];
const GROUP_HINTS: &[Hint] = &[
    ("a/z", "vote"),
    ("1-4", "sort"),
    ("[/]", "feed"),
    ("/", "search"),
    ("s", "save"),
    ("h", "hide"),
    ("J", "join"),
    ("?", "help"),
    ("q", "quit"),
];
const KEPT_SEARCH_HINTS: &[Hint] = &[
    ("j/k", "move"),
    ("enter", "open"),
    ("/", "edit search"),
    ("esc", "clear search"),
    ("q", "quit"),
];
const SEARCH_HINTS: &[Hint] = &[
    ("type", "filter"),
    ("w/ u/ flair:", "narrow"),
    ("enter", "keep"),
    ("esc", "clear"),
];
// With `r reply` this set was 80 columns, counting the blank after the last
// hint: exactly the limit. `/ find` (8 more) made it give up `c share`, the
// hint that does least: `c` only shows a toast, the feed sets leave it out
// too, and `?` lists it. That makes 79.
//
// No set hints at voting in a poll, not even while the open post's poll
// takes your vote. A votable poll draws `[1]`, `[2]`, ... before its
// options, naming the digit that votes for each, and each row votes on a
// click too, just as the `Reply` label stands in for `r reply`. `1-4 vote`
// (10 columns) would make this set 89, so it would cost a hint you can't
// guess, and a set of its own for votable polls would change under you the
// moment you vote, and from one post to the next. Once you have voted, or
// on a closed poll, the digits only toast, so there is nothing to hint. `?`
// lists `1-9`.
const POST_HINTS: &[Hint] = &[
    ("j/k", "scroll"),
    ("n/p", "comments"),
    ("/", "find"),
    ("a/z", "vote"),
    ("r", "reply"),
    ("s", "save"),
    ("?", "help"),
    ("esc", "back"),
];
// With `? help` and `r reply` this set would be 90, so it leaves out
// `j/k scroll`: the set above always shows it first, since a comment is only
// focused from the unfocused post view, and the wheel scrolls too. `vote
// comment` stays, as it says what `a`/`z` act on. That made 78, and `/ find`
// would make it 86, so it gives up `r reply` too, for the same reason as
// `j/k`: the set above shows it first, and every expanded comment draws a
// `Reply` label right under its body that does the same on a click. That
// makes 77.
//
// It leaves out `e edit` and `D delete` too, and no set shows them: with
// both (18 more) it would be 95. A set of its own for your comments would
// only fit by giving up `/ find` and shortening `vote comment` (78), and the
// footer would change under you as `n`/`p` moved between your comments and
// others', which have no edit or delete. Each of your comments draws `Edit`
// and `Delete` labels on its action row instead, which do the same on a
// click, as `Reply` does for `r`, and `?` lists both keys.
const FOCUSED_HINTS: &[Hint] = &[
    ("n/p", "comments"),
    ("/", "find"),
    ("a/z", "vote comment"),
    ("enter", "collapse"),
    ("?", "help"),
    ("esc", "unfocus"),
];
// The find bar types every plain key, `?` included, so it has no `? help`.
const FIND_BAR_HINTS: &[Hint] = &[("type", "find"), ("enter", "keep"), ("esc", "cancel")];
// A find is only active on a match, so a comment is focused: the focused set,
// with `n/p` now going to the matches, `/` editing the find, and `esc`
// clearing it first. It leaves out `r reply` as that set does. 77 columns.
const ACTIVE_FIND_HINTS: &[Hint] = &[
    ("n/p", "match"),
    ("a/z", "vote comment"),
    ("enter", "collapse"),
    ("/", "edit find"),
    ("?", "help"),
    ("esc", "clear"),
];
// Short enough (42 columns) that `close` still shows at 50 columns. The
// help itself lists `PgDn`/`PgUp`/`Space`, on screen while this is.
const HELP_HINTS: &[Hint] = &[("j/k", "scroll"), ("g/G", "top/bottom"), ("?/esc", "close")];
// The composer types every plain key, `?` included, so it has no `? help`.
const REPLY_HINTS: &[Hint] = &[("type", "reply"), ("enter", "post"), ("esc", "cancel")];
const COMMENT_HINTS: &[Hint] = &[("type", "comment"), ("enter", "post"), ("esc", "cancel")];
// The composer editing one of your comments: what typing does, and that
// Enter saves rather than posts. 35 columns, no `? help` for the same reason.
const EDIT_HINTS: &[Hint] = &[("type", "edit"), ("enter", "save"), ("esc", "cancel")];
// The Create a post form types every plain key, `?` included, so like the
// composer's set it has no `? help`. Its keys can't be guessed, and the form
// has room for all of them: 51 columns. `↓/↑` are the keys themselves, one
// cell wide like everywhere in the help.
const CREATE_HINTS: &[Hint] = &[
    ("↓/↑", "group"),
    ("tab", "title/body"),
    ("enter", "post"),
    ("esc", "cancel"),
];
// A profile's own sets, one per tab, so `t` names the tab it goes to. The
// Posts set is 78 columns: there was room for one of `v view` and `m mark`
// (8 each), and `v` won, since a profile has no view switch on screen to
// find it by, while opening a post marks it read anyway. It leaves out
// `c` (only a toast), as the feed sets do. The Comments set has no `s save`,
// which does nothing there, and no `v view`: comment entries look the same
// in both views, so on that tab `v` changes nothing you can see (only the
// Posts tab and the feed). That makes 59 columns. `?` lists every key.
const PROFILE_POSTS_HINTS: &[Hint] = &[
    ("j/k", "move"),
    ("t", "comments"),
    ("enter", "open"),
    ("a/z", "vote"),
    ("s", "save"),
    ("v", "view"),
    ("?", "help"),
    ("esc", "back"),
];
const PROFILE_COMMENTS_HINTS: &[Hint] = &[
    ("j/k", "move"),
    ("t", "posts"),
    ("enter", "open"),
    ("a/z", "vote"),
    ("?", "help"),
    ("esc", "back"),
];
// Saved's own sets, one per tab, so `t` names the tab it goes to, as on a
// profile. The Posts set is the plain feed set with `t comments` (12): that
// would make 84, so it leaves out `h hide` (8), for 76. On Saved every post
// is one you chose to keep, and hiding it takes it out of Saved altogether,
// so it is the hint least wanted there; `?` lists `h`. `/ search`, `1-4 sort`
// and `[/] feed` stay, as they do something you can't guess and `t` alone
// shows nothing of them. With a kept search the kept-search set is shown
// instead, as on every feed: `esc clear search` matters more than `t` then.
//
// The Comments set has `s save`, the reason the tab exists, and `j/k move`
// and `enter open`, since moving to a comment and opening it in its post is
// what the tab is for. It leaves out `1-4 sort` and `/ search`, which only
// go to the Posts tab first; `c` (only a toast), as every set does; `v view`,
// since entries look the same in both views, as on a profile's Comments
// tab; and `C create`, which no feed set has room for. That makes 75.
const SAVED_POSTS_HINTS: &[Hint] = &[
    ("a/z", "vote"),
    ("1-4", "sort"),
    ("[/]", "feed"),
    ("/", "search"),
    ("s", "save"),
    ("t", "comments"),
    ("?", "help"),
    ("q", "quit"),
];
const SAVED_COMMENTS_HINTS: &[Hint] = &[
    ("j/k", "move"),
    ("t", "posts"),
    ("enter", "open"),
    ("a/z", "vote"),
    ("s", "save"),
    ("[/]", "feed"),
    ("?", "help"),
    ("q", "quit"),
];

/// The footer's hint set for the current mode.
fn hints(app: &App) -> &'static [Hint] {
    if app.help.is_some() {
        return HELP_HINTS;
    }
    match app.mode {
        Mode::Feed if app.on_saved_comments() => SAVED_COMMENTS_HINTS,
        Mode::Feed if !app.query.is_empty() => KEPT_SEARCH_HINTS,
        Mode::Feed if matches!(app.feed, Feed::Group(_)) => GROUP_HINTS,
        Mode::Feed if app.feed == Feed::Saved => SAVED_POSTS_HINTS,
        Mode::Feed => FEED_HINTS,
        Mode::Search => SEARCH_HINTS,
        Mode::Post { .. } if app.find.is_some() => ACTIVE_FIND_HINTS,
        Mode::Post { .. } if app.thread.focus.is_some() => FOCUSED_HINTS,
        Mode::Post { .. } => POST_HINTS,
        Mode::Compose { .. } if app.editing => EDIT_HINTS,
        Mode::Compose { .. } if app.thread.focus.is_some() => REPLY_HINTS,
        Mode::Compose { .. } => COMMENT_HINTS,
        Mode::Find { .. } => FIND_BAR_HINTS,
        Mode::Create => CREATE_HINTS,
        Mode::Profile => match app.profile.as_ref().map(|profile| profile.tab) {
            Some(ProfileTab::Comments) => PROFILE_COMMENTS_HINTS,
            _ => PROFILE_POSTS_HINTS,
        },
    }
}

/// Draws the toast if there is one, else the mode's hint set. Every set fits
/// 80 columns, and the comments on the sets above say what each one leaves
/// out for that: when `/ find` came, the post view set gave up `c share`
/// (only a toast, and left out of the feed sets too) and the focused set
/// `r reply` (shown by the unfocused set first, and by the `Reply` label
/// under every expanded comment), and `e`/`D` are in no set (the `Edit` and
/// `Delete` labels under each of your comments name them), and neither are
/// the poll digits (a votable poll's `[k]` rows name them). `?` lists every
/// key. While `D` asks, the row shows `Delete this comment? (y/n)` instead.
fn render_footer(frame: &mut Frame, app: &App, area: Rect) {
    // `D` asks before it deletes, in place of the hints. Any key answers,
    // so no toast can be showing.
    if app.deleting.is_some() {
        frame.render_widget(
            Line::from(vec![
                Span::styled(
                    " Delete this comment? ",
                    Style::new().fg(Color::White).bold(),
                ),
                Span::styled("(y/n)", Style::new().fg(ORANGE).bold()),
            ]),
            area,
        );
        return;
    }
    let toast = match (app.status, app.match_toast) {
        (Some(status), _) => Some(status.to_owned()),
        (None, Some((k, n))) => Some(format!("Match {k} of {n}")),
        (None, None) => None,
    };
    if let Some(status) = toast {
        frame.render_widget(
            Line::from(Span::styled(
                format!(" ✔ {status} "),
                Style::new().fg(Color::Black).bg(Color::Green),
            )),
            area,
        );
        return;
    }

    let spans: Vec<Span> = hints(app)
        .iter()
        .flat_map(|(key, what)| {
            [
                Span::styled(format!(" {key} "), Style::new().fg(ORANGE).bold()),
                Span::styled(format!("{what} "), Style::new().fg(DIM)),
            ]
        })
        .collect();
    frame.render_widget(Line::from(spans), area);
}

/// A part of the help overlay, one per mode plus the mouse and the keys that
/// work anywhere.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Section {
    Feed,
    Post,
    Profile,
    Saved,
    Search,
    Compose,
    Find,
    Create,
    Mouse,
    Help,
    Anywhere,
}

/// One line of the help: the keys (shown joined by `, `), then what they do.
type HelpRow = (&'static [&'static str], &'static str);

/// Every key binding, the only place the help's text comes from. The footer
/// shows a few of these; a test checks that each footer key is listed here,
/// in the section for its mode. Keep it in step with PLAN.md's "Key
/// bindings" and "Mouse".
const HELP: [(Section, &str, &[HelpRow]); 11] = [
    (
        Section::Feed,
        "Feed",
        &[
            (&["j/k", "↓/↑"], "select the next / previous post"),
            (&["PgDn/PgUp"], "move 5 posts down / up"),
            (&["g/G", "Home/End"], "first / last post"),
            (&["a/z"], "upvote / downvote, again to undo"),
            (&["s"], "save / unsave"),
            (&["h"], "hide / unhide (hidden posts are in Hidden)"),
            (&["m"], "mark read / unread (opening marks it read)"),
            (&["J"], "join / leave the group, on a group feed"),
            (&["v"], "switch between the Card and Compact views"),
            (&["c"], "copy the post's link"),
            (&["C"], "create a post"),
            (&["enter"], "open the post"),
            (&["u"], "open the author's profile"),
            (&["t"], "switch between Posts and Comments, on Saved"),
            (&["1-4"], "sort by Hot, New, Top, Rising"),
            (&["Tab"], "next sort"),
            (&["[/]"], "previous / next feed"),
            (&["/"], "search, editing a kept search"),
            (&["esc"], "clear a kept search"),
            (&["?"], "this help"),
            (&["q"], "quit"),
        ],
    ),
    (
        Section::Post,
        "Post view",
        &[
            (&["j/k", "↓/↑"], "scroll 1 line"),
            (&["PgDn/PgUp"], "scroll 10 lines down / up"),
            (&["Space"], "scroll 10 lines down"),
            (&["g/G", "Home/End"], "top / bottom"),
            (&["n/p"], "focus the next / previous comment or match"),
            (&["a/z"], "vote on the focused comment, or the post"),
            (&["r"], "reply to the focused comment, or the post"),
            (&["e"], "edit your focused comment"),
            (&["D"], "delete your focused comment, y to confirm"),
            (&["1-9"], "vote for that option of an open poll, once"),
            (&["enter"], "collapse / expand the focused comment"),
            (&["s"], "save / unsave the focused comment, or the post"),
            (&["m"], "mark the post read / unread"),
            (&["c"], "copy the post's link"),
            (&["/"], "find in comments, editing an active find"),
            (&["u"], "the author's profile: focused comment, or post"),
            (&["esc"], "clear the find, unfocus, or go back"),
            (
                &["q", "Backspace"],
                "back to the feed, or the profile it came from",
            ),
            (&["?"], "this help"),
        ],
    ),
    (
        Section::Profile,
        "Profile",
        &[
            (
                &["j/k", "↓/↑"],
                "select the next / previous post or comment",
            ),
            (&["PgDn/PgUp"], "move 5 down / up"),
            (&["g/G", "Home/End"], "first / last"),
            (&["t"], "switch between Posts and Comments"),
            (&["enter"], "open the post, or the comment in its post"),
            (&["a/z"], "upvote / downvote, again to undo"),
            (&["s"], "save / unsave the post (Posts tab)"),
            (&["m"], "mark the post read / unread (Posts tab)"),
            (&["c"], "copy the link"),
            (&["v"], "switch between the Card and Compact views"),
            (
                &["esc", "q", "Backspace"],
                "back to where the profile was opened",
            ),
            (&["?"], "this help"),
        ],
    ),
    (
        Section::Saved,
        "Saved comments",
        &[
            (&["j/k", "↓/↑"], "select the next / previous comment"),
            (&["PgDn/PgUp"], "move 5 comments down / up"),
            (&["g/G", "Home/End"], "first / last comment"),
            (&["t"], "back to the Posts tab"),
            (&["enter"], "open the comment in its post"),
            (&["a/z"], "upvote / downvote the comment, again to undo"),
            (&["s"], "save / unsave the comment"),
            (&["c"], "copy the comment's link"),
            (&["1-4", "Tab"], "sort the Posts tab, going to it"),
            (&["/"], "search the Posts tab, going to it"),
            (&["esc"], "clear a kept search (it filters Posts only)"),
            (&["v"], "switch between the Card and Compact views"),
            (&["C"], "create a post"),
            (&["[/]"], "previous / next feed"),
            (&["?"], "this help"),
            (&["q"], "quit"),
        ],
    ),
    (
        Section::Search,
        "Search mode",
        &[
            (&["type"], "filter as you type: q, j, ? and digits too"),
            (&["w/ u/ flair:"], "narrow to a group, author or flair"),
            (
                &["is:read/unread"],
                "only posts you've opened / haven't opened",
            ),
            (&["Backspace"], "delete a character"),
            (&["enter"], "keep the search, back to the feed"),
            (&["esc"], "clear the search, back to the feed"),
        ],
    ),
    (
        Section::Compose,
        "Composer",
        &[
            (&["type"], "write the reply: q, j, ? and digits too"),
            (&["Backspace"], "delete a character"),
            (&["enter"], "post it"),
            (&["esc"], "discard it, back to the post"),
        ],
    ),
    (
        Section::Find,
        "Find in comments",
        &[
            (&["type"], "find as you type: q, j, ? and digits too"),
            (&["Backspace"], "delete a character"),
            (&["enter"], "keep the find, so n/p go to the matches"),
            (&["esc"], "cancel, back to where you were"),
        ],
    ),
    (
        Section::Create,
        "Create a post",
        &[
            (&["type"], "write the title or body: q, j, ? too"),
            (&["↓/↑"], "next / previous group, wrapping"),
            (&["Tab", "Shift-Tab"], "switch between Title and Body"),
            (&["Backspace"], "delete a character"),
            (&["enter"], "post it and open it, once it has a title"),
            (&["esc"], "discard it, back to the feed"),
        ],
    ),
    (
        Section::Mouse,
        "Mouse",
        &[
            (&["click post"], "open it, like enter"),
            (&["click ▲/▼"], "vote on it, like a/z"),
            (&["click Save/☆"], "save / unsave it, like s"),
            (
                &["click tab"],
                "sort like 1-4, or switch tabs (Saved, profile)",
            ),
            (&["click switch"], "switch the view, like v"),
            (&["click nav"], "go to that feed"),
            (&["click search"], "search, like /"),
            (&["click comment"], "focus it, again to collapse / expand"),
            (&["click Reply"], "reply to that comment, like r"),
            (&["click ☆ Save"], "save / unsave that comment, like s"),
            (&["click Edit"], "edit your comment, like e"),
            (&["click Delete"], "delete your comment, like D"),
            (
                &["click option"],
                "vote for it in an open poll, like its digit",
            ),
            (
                &["click Create"],
                "the sidebar's button: write a post, like C",
            ),
            (&["click u/name"], "open that author's profile, on a card"),
            (
                &["click entry"],
                "open a saved or profile's comment in its post",
            ),
            (&["wheel"], "next / previous post, or scroll a post 3 lines"),
        ],
    ),
    (
        Section::Help,
        "This help",
        &[
            (&["j/k", "↓/↑"], "scroll 1 line"),
            (&["PgDn/PgUp"], "scroll 10 lines down / up"),
            (&["Space"], "scroll 10 lines down"),
            (&["g/G", "Home/End"], "top / bottom"),
            (&["?/esc", "q"], "close"),
            (&["wheel"], "scroll 3 lines"),
            (&["click outside"], "close"),
        ],
    ),
    (
        Section::Anywhere,
        "Anywhere",
        &[(
            &["Ctrl-C"],
            "quit, saving votes, saves, hides, reads and groups",
        )],
    ),
];

/// Rows are indented this much under their section's heading.
const HELP_INDENT: usize = 2;
/// Blank columns between the key column and the description.
const HELP_GAP: usize = 2;

/// The width of a section's key column: its longest keys.
fn help_key_width(rows: &[HelpRow]) -> usize {
    rows.iter()
        .map(|(keys, _)| keys.join(", ").chars().count())
        .max()
        .unwrap_or(0)
}

/// The width of the widest help line, unwrapped. Every glyph in `HELP` is one
/// cell wide (a test checks it), so chars are columns.
fn help_width() -> usize {
    HELP.iter()
        .flat_map(|(_, title, rows)| {
            let keys = help_key_width(rows);
            let descriptions = rows
                .iter()
                .map(move |(_, what)| HELP_INDENT + keys + HELP_GAP + what.chars().count());
            std::iter::once(title.chars().count()).chain(descriptions)
        })
        .max()
        .unwrap_or(0)
}

/// The help's lines at `width` columns: the section for the current mode
/// first, then the others in table order, a blank line between sections.
/// Descriptions too long for the line wrap under themselves.
fn help_lines(app: &App, width: usize) -> Vec<Line<'static>> {
    let first = match app.mode {
        Mode::Feed if app.on_saved_comments() => Section::Saved,
        Mode::Feed => Section::Feed,
        Mode::Search => Section::Search,
        Mode::Post { .. } => Section::Post,
        Mode::Compose { .. } => Section::Compose,
        Mode::Find { .. } => Section::Find,
        Mode::Create => Section::Create,
        Mode::Profile => Section::Profile,
    };
    let sections = HELP
        .iter()
        .filter(|(section, ..)| *section == first)
        .chain(HELP.iter().filter(|(section, ..)| *section != first));
    let mut lines = Vec::new();
    for (n, (_, title, rows)) in sections.enumerate() {
        if n > 0 {
            lines.push(Line::raw(""));
        }
        lines.push(Line::styled(*title, Style::new().fg(Color::White).bold()));
        let column = HELP_INDENT + help_key_width(rows) + HELP_GAP;
        for (keys, what) in rows.iter() {
            let keys = format!("{}{}", " ".repeat(HELP_INDENT), keys.join(", "));
            for (i, row) in wrap(what, width.saturating_sub(column))
                .into_iter()
                .enumerate()
            {
                let key = if i == 0 { keys.as_str() } else { "" };
                lines.push(Line::from(vec![
                    Span::styled(format!("{key:column$}"), Style::new().fg(ORANGE).bold()),
                    Span::raw(row),
                ]));
            }
        }
    }
    lines
}

/// Draws the `?` overlay, when open, centered over `body`: a bordered box
/// titled `Keys`, as wide as its widest line where there is room, and as tall
/// as its content or the body. The cells under the box are cleared first, so
/// nothing shows through. The click regions underneath are dropped and the
/// box is the only one left, so a click can't reach what the help covers,
/// and `hits.max_scroll` becomes the help's. The scroll is clamped to the
/// content and written back.
fn render_help(frame: &mut Frame, app: &mut App, body: Rect, hits: &mut Hits) {
    let Some(help) = app.help else {
        return;
    };
    hits.regions.clear();
    let width = body
        .width
        .min(u16::try_from(help_width() + 4).unwrap_or(u16::MAX));
    let lines = help_lines(app, usize::from(width.saturating_sub(4)));
    let total = u16::try_from(lines.len()).unwrap_or(u16::MAX);
    let height = body.height.min(total.saturating_add(2));
    let area = Rect {
        x: body.x + (body.width - width) / 2,
        y: body.y + (body.height - height) / 2,
        width,
        height,
    };
    let mut block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(ORANGE)
        .title(Span::styled(" Keys ", Style::new().fg(Color::White).bold()))
        .padding(Padding::horizontal(1));
    let inner = block.inner(area);
    let max_scroll = total.saturating_sub(inner.height);
    let scroll = help.scroll.min(max_scroll);
    app.help = Some(Help { scroll });
    hits.max_scroll = max_scroll;
    if max_scroll > 0 && inner.height > 0 {
        let last = scroll + inner.height;
        block = block.title_bottom(
            Line::styled(
                format!(" {}-{last} of {total} ", scroll + 1),
                Style::new().fg(DIM),
            )
            .right_aligned(),
        );
    }
    frame.render_widget(Clear, area);
    frame.render_widget(Paragraph::new(lines).scroll((scroll, 0)).block(block), area);
    if !area.is_empty() {
        hits.regions.push((area, Target::Help));
    }
}

fn render_nav(frame: &mut Frame, app: &App, area: Rect, hits: &mut Hits) {
    let item = |label: String, feed: Feed| {
        let style = if app.feed == feed {
            Style::new().fg(ORANGE).bg(HIGHLIGHT_BG).bold()
        } else {
            Style::new()
        };
        Line::from(Span::styled(
            format!(" {:<w$}", label, w = usize::from(NAV_WIDTH) - 3),
            style,
        ))
    };

    // Each row, with the feed a click on it switches to.
    let rows: Vec<(Line, Option<Feed>)> = [
        (item("⌂ Home".to_owned(), Feed::Home), Some(Feed::Home)),
        (
            item("↗ Popular".to_owned(), Feed::Popular),
            Some(Feed::Popular),
        ),
        (item("◎ All".to_owned(), Feed::All), Some(Feed::All)),
        (item("☆ Saved".to_owned(), Feed::Saved), Some(Feed::Saved)),
        (
            item("⊘ Hidden".to_owned(), Feed::Hidden),
            Some(Feed::Hidden),
        ),
        (Line::raw(""), None),
        (Line::styled(" GROUPS", Style::new().fg(DIM)), None),
    ]
    .into_iter()
    .chain(app.groups.iter().enumerate().map(|(i, g)| {
        let mark = if g.joined { "●" } else { "○" };
        let label = truncate(&format!("{mark} w/{}", g.name), usize::from(NAV_WIDTH) - 3);
        (item(label, Feed::Group(i)), Some(Feed::Group(i)))
    }))
    .collect();

    let block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(BORDER);
    let inner = block.inner(area);
    let (lines, feeds): (Vec<Line>, Vec<Option<Feed>>) = rows.into_iter().unzip();
    frame.render_widget(Paragraph::new(lines).block(block), area);

    for (y, feed) in (inner.y..inner.bottom()).zip(feeds) {
        if let Some(feed) = feed {
            let row = Rect {
                y,
                height: 1,
                ..inner
            };
            hits.regions.push((row, Target::Feed(feed)));
        }
    }
}

/// The right sidebar. On Home, Popular, All, Saved and Hidden the top box's
/// "Create Post" button is recorded as a click target, on exactly the cells
/// drawn; the group feeds' Join button isn't clickable.
fn render_sidebar(frame: &mut Frame, app: &App, area: Rect, hits: &mut Hits) {
    let width = usize::from(area.width.saturating_sub(4));
    let section = |title: &str| {
        Block::bordered()
            .border_type(BorderType::Rounded)
            .border_style(BORDER)
            .title(Span::styled(format!(" {title} "), Style::new().bold()))
            .padding(Padding::horizontal(1))
    };

    let mut about: Vec<Line> = match app.feed {
        Feed::Group(g) => {
            let group = &app.groups[g];
            let mut lines: Vec<Line> = wrap(group.description, width)
                .into_iter()
                .map(Line::raw)
                .collect();
            lines.extend([
                Line::raw(""),
                Line::from(vec![
                    Span::styled(compact(i64::from(group.members)), Style::new().bold()),
                    Span::styled(" members  ", Style::new().fg(DIM)),
                    Span::styled("● ", Style::new().fg(Color::Green)),
                    Span::styled(compact(i64::from(group.online)), Style::new().bold()),
                    Span::styled(" online", Style::new().fg(DIM)),
                ]),
            ]);
            lines
        }
        Feed::Home | Feed::Popular | Feed::All | Feed::Saved | Feed::Hidden => wrap(
            "Your personal workit frontpage. Come here to check in with your favorite groups.",
            width,
        )
        .into_iter()
        .map(Line::raw)
        .collect(),
    };
    let button = match app.feed {
        Feed::Group(g) if app.groups[g].joined => " Joined ",
        Feed::Group(_) => " Join ",
        Feed::Home | Feed::Popular | Feed::All | Feed::Saved | Feed::Hidden => " Create Post ",
    };
    about.push(Line::raw(""));
    // The button's row is left blank here and the button drawn on its own,
    // where a centered line goes, so the cells recorded are the cells drawn.
    let button_row = about.len() as u16;
    about.push(Line::raw(""));
    let mut about_title = match app.feed {
        Feed::Group(g) => format!("About w/{}", app.groups[g].name),
        Feed::Home | Feed::Popular | Feed::All | Feed::Saved | Feed::Hidden => app.feed_name(),
    };
    // A profile has its own About box in place of the feed's, with no button.
    let mut show_button = true;
    if app.mode == Mode::Profile
        && let Some(profile) = &app.profile
    {
        about_title = format!("u/{}", profile.author);
        about = profile_about(app, profile.author, width);
        show_button = false;
    }

    // Hidden posts are left out here too, so the next one takes the place.
    let mut trending: Vec<&Post> = app.posts.iter().filter(|p| !p.hidden).collect();
    trending.sort_by_key(|p| std::cmp::Reverse(p.comment_count));
    let trending: Vec<Line> = trending
        .iter()
        .take(4)
        .flat_map(|p| {
            [
                Line::styled(truncate(&p.title, width), Style::new().bold()),
                Line::styled(
                    truncate(
                        &format!(
                            "w/{} · {} comments",
                            app.groups[p.group].name,
                            compact(i64::from(p.comment_count))
                        ),
                        width,
                    ),
                    Style::new().fg(DIM),
                ),
            ]
        })
        .collect();

    let mut popular: Vec<_> = app.groups.iter().collect();
    popular.sort_by_key(|g| std::cmp::Reverse(g.members));
    let popular: Vec<Line> = popular
        .iter()
        .take(5)
        .enumerate()
        .map(|(rank, g)| {
            Line::from(vec![
                Span::styled(format!("{}  ", rank + 1), Style::new().fg(DIM)),
                Span::raw(format!("w/{}", g.name)),
                Span::styled(
                    format!("  {}", compact(i64::from(g.members))),
                    Style::new().fg(DIM),
                ),
            ])
        })
        .collect();

    // Boxes are stacked in priority order. A box that doesn't fit whole is
    // skipped rather than squeezed, except About, which is always drawn.
    let boxes = [
        (about_title, about),
        ("Trending today".to_owned(), trending),
        ("Popular groups".to_owned(), popular),
    ];
    let mut y = area.y;
    for (i, (title, lines)) in boxes.into_iter().enumerate() {
        let height = lines.len() as u16 + 2;
        let remaining = area.bottom().saturating_sub(y);
        if i > 0 && height > remaining {
            continue;
        }
        let rect = Rect {
            y,
            height: height.min(remaining),
            ..area
        };
        let block = section(&title);
        let inner = block.inner(rect);
        frame.render_widget(Paragraph::new(lines).block(block), rect);
        if i == 0 && show_button {
            let width = button.chars().count() as u16;
            let x = inner.x + (inner.width / 2).saturating_sub(width / 2);
            let cells =
                Rect::new(x, inner.y.saturating_add(button_row), width, 1).intersection(inner);
            if !cells.is_empty() {
                frame.render_widget(
                    Span::styled(button, Style::new().fg(Color::White).bg(ORANGE).bold()),
                    cells,
                );
                if !matches!(app.feed, Feed::Group(_)) {
                    hits.regions.push((cells, Target::CreatePost));
                }
            }
        }
        y += rect.height;
    }
}

/// A profile's About box: the post and comment karma (the current scores,
/// your votes and hidden posts included) and how many of each they wrote.
fn profile_about(app: &App, author: &str, width: usize) -> Vec<Line<'static>> {
    let karma = app.karma_of(author);
    let count =
        |n: usize, one: &str, many: &str| format!("{n} {}", if n == 1 { one } else { many });
    let score = |value: i64, what: &'static str| {
        Line::from(vec![
            Span::styled(compact(value), Style::new().bold()),
            Span::styled(what, Style::new().fg(DIM)),
        ])
    };
    vec![
        score(karma.post, " post karma"),
        score(karma.comment, " comment karma"),
        Line::raw(""),
        Line::styled(
            truncate(
                &format!(
                    "{} · {}",
                    count(karma.posts, "post", "posts"),
                    count(karma.comments, "comment", "comments")
                ),
                width,
            ),
            Style::new().fg(DIM),
        ),
    ]
}

/// The feed: a box titled with the feed's name holding the sort tabs and
/// the view switch, then the cards or compact rows. On Saved the box is one
/// row taller: its first row holds the `Posts N   Comments M` tabs, drawn
/// and clicked like a profile's, and on the Comments tab the saved comments
/// take the cards' place (see `render_saved_comments`).
fn render_feed(frame: &mut Frame, app: &mut App, area: Rect, hits: &mut Hits) {
    let saved = app.feed == Feed::Saved;
    let comments = app.on_saved_comments();
    let box_height = if saved { 4 } else { 3 };
    let [tabs, cards] =
        Layout::vertical([Constraint::Length(box_height), Constraint::Min(0)]).areas(area);

    let tab_spans: Vec<Span> = Sort::ALL
        .iter()
        .enumerate()
        .flat_map(|(i, &sort)| {
            let style = if sort == app.sort {
                Style::new()
                    .fg(ORANGE)
                    .bold()
                    .add_modifier(Modifier::UNDERLINED)
            } else {
                Style::new().fg(DIM)
            };
            [
                Span::styled(format!(" {} ", i + 1), Style::new().fg(BORDER)),
                Span::styled(sort.label(), style),
                Span::raw("  "),
            ]
        })
        .collect();
    // The bottom edge counts what the active tab lists.
    let count = if comments {
        format!(" {} comments ", app.saved.list.len())
    } else {
        format!(" {} posts ", app.view.len())
    };
    let tab_block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(BORDER)
        .title(Span::styled(
            format!(" {} ", app.feed_name()),
            Style::new().fg(Color::White).bold(),
        ))
        .title_bottom(Line::styled(count, Style::new().fg(DIM)).right_aligned());
    let inner = tab_block.inner(tabs);
    // On Saved, the box's first row holds its own tabs and the sort tabs
    // move to the second; anywhere else the sort tabs are its only row.
    let (saved_tabs, tab_row) = if saved {
        let first = Rect {
            height: inner.height.min(1),
            ..inner
        };
        let second = Rect {
            y: inner.y.saturating_add(1),
            height: inner.height.saturating_sub(1),
            ..inner
        };
        let labels = [
            (ProfileTab::Posts, format!("Posts {}", app.view.len())),
            (
                ProfileTab::Comments,
                format!("Comments {}", app.saved.list.len()),
            ),
        ];
        (Some(tab_labels(first, labels, app.saved.tab, hits)), second)
    } else {
        (None, inner)
    };
    // Each tab is 3 spans: " N ", the label and a gap. The number and the
    // label are clickable, as far as they are drawn.
    let mut x = tab_row.x;
    let mut tabs_end = x;
    for (&sort, spans) in Sort::ALL.iter().zip(tab_spans.chunks(3)) {
        let [number, label, gap] = [0, 1, 2].map(|i| spans[i].width() as u16);
        let rect = Rect::new(x + 1, tab_row.y, number - 1 + label, 1).intersection(tab_row);
        if !rect.is_empty() {
            hits.regions.push((rect, Target::Sort(sort)));
        }
        tabs_end = x + number + label;
        x += number + label + gap;
    }
    let lines: Vec<Line> = saved_tabs
        .into_iter()
        .chain([Line::from(tab_spans)])
        .collect();
    frame.render_widget(Paragraph::new(lines).block(tab_block), tabs);

    // The view switch, right-aligned with a blank column before the border.
    // Drawn, and clickable, only with at least one blank column between it
    // and the last tab (and, on Saved, when the sort row is inside the box).
    let switch = density_label(app.density);
    let width = switch.width() as u16;
    let at = tab_row.right().saturating_sub(width + 1);
    if tab_row.width > width && at > tabs_end && (!saved || tab_row.height > 0) {
        let rect = Rect::new(at, tab_row.y, width, 1);
        frame.render_widget(switch, rect);
        hits.regions.push((rect, Target::Density));
    }

    if comments {
        render_saved_comments(frame, app, cards, hits);
        return;
    }

    if app.view.is_empty() {
        // A query that filters nothing (`w/`, `" "`) didn't empty the feed.
        // This reads `query`, which the header shows, rather than trusting
        // that `search` was refreshed; it only runs for an empty feed.
        let (headline, hint) = if !Query::parse(&app.query).is_empty() {
            (
                "Hm... we couldn't find any results",
                "Double-check your spelling, or press esc to clear the search",
            )
        } else if app.feed == Feed::Saved && !app.posts.iter().any(|p| p.saved) {
            ("No saved posts yet", "Press s on any post to save it")
        } else if app.feed == Feed::Hidden && !app.posts.iter().any(|p| p.hidden) {
            ("No hidden posts", "Press h on any post to hide it")
        } else {
            (
                "Nothing here yet",
                "Try another sort with 1-4, or another feed with [ and ]",
            )
        };
        render_message(frame, headline, hint, cards);
        return;
    }

    let heights: Vec<u16> = match app.density {
        Density::Card => {
            let content_width = usize::from(cards.width.saturating_sub(VOTE_WIDTH + 4));
            app.view
                .iter()
                .map(|&i| card_height(&app.posts[i], content_width))
                .collect()
        }
        Density::Compact => vec![1; app.view.len()],
    };

    // Scroll just far enough that the selected card (or row) is fully visible.
    app.offset = app.offset.min(app.selected);
    while app.offset < app.selected
        && heights[app.offset..=app.selected].iter().sum::<u16>() > cards.height
    {
        app.offset += 1;
    }

    let mut y = cards.y;
    for (vi, &pi) in app.view.iter().enumerate().skip(app.offset) {
        let bottom = cards.y + cards.height;
        if y >= bottom {
            break;
        }
        let rect = Rect::new(cards.x, y, cards.width, heights[vi].min(bottom - y));
        hits.regions.push((rect, Target::Card(vi)));
        let selected = vi == app.selected;
        match app.density {
            Density::Card => render_card(frame, app, vi, selected, &app.posts[pi], rect, hits),
            Density::Compact => {
                render_compact_row(frame, app, vi, selected, &app.posts[pi], rect, hits)
            }
        }
        y += heights[vi];
    }
}

/// A centered, wrapped message in place of an empty list: a bold headline
/// and a dim hint, below one blank row.
fn render_message(frame: &mut Frame, headline: &str, hint: &str, area: Rect) {
    frame.render_widget(
        Paragraph::new(vec![
            Line::raw(""),
            Line::styled(headline.to_owned(), Style::new().bold()),
            Line::styled(hint.to_owned(), Style::new().fg(DIM)),
        ])
        .centered()
        .wrap(Wrap { trim: true }),
        area,
    );
}

/// The ` Posts N   Comments M` row of a profile's box and of Saved's: the
/// active tab drawn the way the active sort tab is (orange, bold,
/// underlined), the other dim, and each label a `Tab` region as far as
/// `row` shows it.
fn tab_labels(
    row: Rect,
    labels: [(ProfileTab, String); 2],
    active: ProfileTab,
    hits: &mut Hits,
) -> Line<'static> {
    let mut spans = vec![Span::raw(" ")];
    let mut x = row.x.saturating_add(1);
    for (n, (tab, label)) in labels.into_iter().enumerate() {
        if n > 0 {
            spans.push(Span::raw("   "));
            x = x.saturating_add(3);
        }
        let style = if tab == active {
            Style::new()
                .fg(ORANGE)
                .bold()
                .add_modifier(Modifier::UNDERLINED)
        } else {
            Style::new().fg(DIM)
        };
        let width = label.chars().count() as u16;
        let rect = Rect::new(x, row.y, width, 1).intersection(row);
        if !rect.is_empty() {
            hits.regions.push((rect, Target::Tab(tab)));
        }
        x = x.saturating_add(width);
        spans.push(Span::styled(label, style));
    }
    Line::from(spans)
}

/// Saved's Comments tab, below its box: the kept list of saved comments,
/// each a bordered entry like a profile's (with its author and save label
/// added, see `render_entry`), scrolling like the feed. Each entry is an
/// `Entry` region. With none, a centered message.
fn render_saved_comments(frame: &mut Frame, app: &mut App, area: Rect, hits: &mut Hits) {
    let list = app.saved.list.clone();
    let len = list.len();
    if len == 0 {
        render_message(
            frame,
            "No saved comments yet",
            "Press s on a focused comment to save it",
            area,
        );
        return;
    }
    let width = usize::from(area.width.saturating_sub(4));
    let heights: Vec<u16> = list
        .iter()
        .map(|(i, path)| {
            let body = app::comment(&app.posts[*i].comments, path).map_or("", |c| &c.body);
            entry_height(body, width)
        })
        .collect();
    // Scroll as the feed does: just far enough that the selected entry is
    // fully visible, never past it.
    let selected = app.saved.spot.selected.min(len - 1);
    let mut offset = app.saved.spot.offset.min(selected);
    while offset < selected && heights[offset..=selected].iter().sum::<u16>() > area.height {
        offset += 1;
    }
    app.saved.spot = Spot { selected, offset };

    let mut y = area.y;
    for n in offset..len {
        let bottom = area.bottom();
        if y >= bottom {
            break;
        }
        let rect = Rect::new(area.x, y, area.width, heights[n].min(bottom - y));
        hits.regions.push((rect, Target::Entry(n)));
        let (i, path) = &list[n];
        let post = &app.posts[*i];
        if let Some(comment) = app::comment(&post.comments, path) {
            render_entry(frame, app, post, comment, n == selected, true, rect);
        }
        y += heights[n];
    }
}

/// A profile, in place of the feed column: a box titled `u/<name>` holding
/// the `Posts N   Comments M` tabs, then the active tab's list, which
/// scrolls like the feed. Posts are cards or compact rows exactly as in the
/// feed; comments are bordered entries (see `render_entry`). An empty tab
/// shows a centered message instead.
fn render_profile(frame: &mut Frame, app: &mut App, area: Rect, hits: &mut Hits) {
    let (Some(profile), Some(spot)) = (app.profile.clone(), app.profile_spot()) else {
        return;
    };
    let [tabs, list] = Layout::vertical([Constraint::Length(3), Constraint::Min(0)]).areas(area);
    let posts = app.profile_posts(profile.author);
    let comments = app.profile_comments(profile.author);

    let block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(BORDER)
        .title(Span::styled(
            format!(" u/{} ", profile.author),
            Style::new().fg(Color::White).bold(),
        ));
    let labels = [
        (ProfileTab::Posts, format!("Posts {}", posts.len())),
        (ProfileTab::Comments, format!("Comments {}", comments.len())),
    ];
    let line = tab_labels(block.inner(tabs), labels, profile.tab, hits);
    frame.render_widget(Paragraph::new(line).block(block), tabs);

    let len = match profile.tab {
        ProfileTab::Posts => posts.len(),
        ProfileTab::Comments => comments.len(),
    };
    if len == 0 {
        let (headline, hint) = match profile.tab {
            ProfileTab::Posts => (
                format!("u/{} hasn't posted yet", profile.author),
                "Press t to see their comments",
            ),
            ProfileTab::Comments => (
                format!("u/{} hasn't commented yet", profile.author),
                "Press t to see their posts",
            ),
        };
        render_message(frame, &headline, hint, list);
        return;
    }

    let heights: Vec<u16> = match (profile.tab, app.density) {
        (ProfileTab::Posts, Density::Card) => {
            let content_width = usize::from(list.width.saturating_sub(VOTE_WIDTH + 4));
            posts
                .iter()
                .map(|&i| card_height(&app.posts[i], content_width))
                .collect()
        }
        (ProfileTab::Posts, Density::Compact) => vec![1; len],
        (ProfileTab::Comments, _) => {
            let width = usize::from(list.width.saturating_sub(4));
            comments
                .iter()
                .map(|(i, path)| {
                    let body = app::comment(&app.posts[*i].comments, path)
                        .map_or("", |comment| &comment.body);
                    entry_height(body, width)
                })
                .collect()
        }
    };

    // Scroll as the feed does: just far enough that the selected entry is
    // fully visible, never past it.
    let selected = spot.selected.min(len - 1);
    let mut offset = spot.offset.min(selected);
    while offset < selected && heights[offset..=selected].iter().sum::<u16>() > list.height {
        offset += 1;
    }
    if let Some(spot) = app.profile_spot_mut() {
        spot.selected = selected;
        spot.offset = offset;
    }

    let mut y = list.y;
    for n in offset..len {
        let bottom = list.bottom();
        if y >= bottom {
            break;
        }
        let rect = Rect::new(list.x, y, list.width, heights[n].min(bottom - y));
        let chosen = n == selected;
        match profile.tab {
            ProfileTab::Posts => {
                hits.regions.push((rect, Target::Card(n)));
                let post = &app.posts[posts[n]];
                match app.density {
                    Density::Card => render_card(frame, app, n, chosen, post, rect, hits),
                    Density::Compact => render_compact_row(frame, app, n, chosen, post, rect, hits),
                }
            }
            ProfileTab::Comments => {
                hits.regions.push((rect, Target::Entry(n)));
                let (i, path) = &comments[n];
                let post = &app.posts[*i];
                if let Some(comment) = app::comment(&post.comments, path) {
                    render_entry(frame, app, post, comment, chosen, false, rect);
                }
            }
        }
        y += heights[n];
    }
}

/// A comment entry's height: its border, the post row, the score row and
/// the body cut to 2 rows like a card preview.
fn entry_height(body: &str, width: usize) -> u16 {
    preview_text(body, width).len() as u16 + 4
}

/// A comment on a profile's Comments tab, in a bordered box (orange when
/// selected, like a card): the post it is on, `w/<group> · <title>` cut
/// with `…`, then `▲ <score> ▼ · <age>`, then the body cut to 2 rows. On
/// Saved's Comments tab (`saved_tab`) the score row also names the author,
/// `▲ <score> ▼ · u/<author> · <age>`, and ends with the comment's save
/// label, styled as on a card.
fn render_entry(
    frame: &mut Frame,
    app: &App,
    post: &Post,
    comment: &Comment,
    selected: bool,
    saved_tab: bool,
    area: Rect,
) {
    let block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(if selected { ORANGE } else { BORDER })
        .padding(Padding::horizontal(1));
    let width = usize::from(block.inner(area).width);

    let group = format!("w/{}", app.groups[post.group].name);
    let on = truncate(&format!("{group} · {}", post.title), width);
    let split = on
        .char_indices()
        .nth(group.chars().count())
        .map_or(on.len(), |(at, _)| at);
    let (head, tail) = on.split_at(split);
    let on = Line::from(vec![
        Span::styled(head.to_owned(), Style::new().fg(Color::White).bold()),
        Span::styled(tail.to_owned(), Style::new().fg(DIM)),
    ]);

    let arrow = |vote: Vote, glyph: &'static str, color: Color| {
        let color = if comment.vote == vote { color } else { DIM };
        Span::styled(glyph, Style::new().fg(color).bold())
    };
    let score = match comment.vote {
        Vote::None => DIM,
        vote => vote_color(vote),
    };
    let mut votes = Line::from(vec![
        arrow(Vote::Up, "▲", ORANGE),
        Span::styled(
            format!(" {} ", compact(i64::from(comment.score))),
            Style::new().fg(score).bold(),
        ),
        arrow(Vote::Down, "▼", PERIWINKLE),
    ]);
    if saved_tab {
        votes.spans.push(Span::styled(
            format!(" · u/{}", comment.author),
            Style::new().fg(DIM),
        ));
    }
    votes.spans.push(Span::styled(
        format!(" · {}", age(comment.hours_ago)),
        Style::new().fg(DIM),
    ));
    if saved_tab {
        votes
            .spans
            .extend([Span::raw("   "), save_label(comment.saved)]);
    }

    let lines: Vec<Line> = [on, votes]
        .into_iter()
        .chain(
            preview_text(&comment.body, width)
                .into_iter()
                .map(|(row, _)| Line::styled(row, Style::new().fg(Color::Gray))),
        )
        .collect();
    frame.render_widget(Paragraph::new(lines).block(block), area);
}

/// Which chars of a card's or compact row's `text` the kept feed search
/// highlights. None in a profile: the search doesn't filter its lists, so
/// lighting its terms there would suggest a filter that isn't applied.
fn card_highlights(app: &App, text: &str) -> Vec<bool> {
    if app.mode == Mode::Profile {
        vec![false; text.chars().count()]
    } else {
        app.search.highlights(text)
    }
}

/// `wrap`'s rows, each made entirely of text.
fn whole(rows: Vec<String>) -> Vec<(String, usize)> {
    rows.into_iter()
        .map(|row| {
            let len = row.chars().count();
            (row, len)
        })
        .collect()
}

/// The body with newlines flattened, wrapped, and cut to two rows with `…`.
/// Each row comes with how many of its leading chars are body text: all of
/// them, except in a cut row, which ends with the `…`.
fn preview(post: &Post, width: usize) -> Vec<(String, usize)> {
    preview_text(&post.body, width)
}

/// `preview` for any text: a profile's comment entries cut their bodies
/// the same way.
fn preview_text(text: &str, width: usize) -> Vec<(String, usize)> {
    if text.trim().is_empty() {
        return Vec::new();
    }
    let flat = text.replace('\n', " ");
    let mut lines = whole(wrap(&flat, width));
    if lines.len() > PREVIEW_LINES {
        lines.truncate(PREVIEW_LINES);
        let (last, len) = lines.last_mut().expect("should have PREVIEW_LINES lines");
        *last = truncate(&format!("{last} …"), width);
        *len = (*len).min(width.saturating_sub(1));
    }
    lines
}

/// Styles `rows`, which `wrap` made from `text`, drawing the chars that
/// `marked` (indexed by char of `text`) flags black on orange. Each row says
/// how many of its leading chars come from `text`; the rest is never marked.
/// A row with nothing marked comes out exactly as `Line::styled` would make it.
fn highlight_rows(
    text: &str,
    marked: &[bool],
    rows: Vec<(String, usize)>,
    style: Style,
) -> Vec<Line<'static>> {
    let chars: Vec<char> = text.chars().collect();
    let is_marked = |i: usize| marked.get(i).copied().unwrap_or(false);
    // Walks `text` alongside the rows. `wrap` drops whitespace and joins the
    // words of a row with one space, which stands for the run it replaced.
    let mut cursor = 0;
    rows.into_iter()
        .map(|(row, from_text)| {
            let flags: Vec<bool> = row
                .chars()
                .enumerate()
                .map(|(n, ch)| {
                    if n >= from_text {
                        false
                    } else if ch.is_whitespace() {
                        is_marked(cursor)
                    } else {
                        while chars.get(cursor).is_some_and(|c| c.is_whitespace()) {
                            cursor += 1;
                        }
                        cursor += 1;
                        is_marked(cursor - 1)
                    }
                })
                .collect();
            if !flags.contains(&true) {
                return Line::styled(row, style);
            }
            let hit = Style::new().fg(Color::Black).bg(ORANGE);
            let mut spans: Vec<Span> = Vec::new();
            let mut run = String::new();
            for (n, ch) in row.chars().enumerate() {
                run.push(ch);
                if flags.get(n + 1) != Some(&flags[n]) {
                    let run = std::mem::take(&mut run);
                    spans.push(if flags[n] {
                        Span::styled(run, hit)
                    } else {
                        Span::raw(run)
                    });
                }
            }
            Line::from(spans).style(style)
        })
        .collect()
}

/// A card's rows: its borders, the meta row, the wrapped title, the
/// preview, the poll row (only with a poll) and the action row.
fn card_height(post: &Post, width: usize) -> u16 {
    let poll = usize::from(post.poll.is_some());
    let lines = 1 + wrap(&post.title, width).len() + preview(post, width).len() + poll + 1;
    lines as u16 + 2
}

/// A poll's vote count: `1 vote`, else `N votes` with `N` as short as a
/// comment count (`732`, `1.8k`).
fn poll_votes(total: u32) -> String {
    if total == 1 {
        "1 vote".to_owned()
    } else {
        format!("{} votes", compact(i64::from(total)))
    }
}

/// A poll's header: `Poll · N votes`, `Poll closed · N votes` once it is
/// closed, and ` · Voted` after either once you have voted. The post view's
/// first poll row, and a card's poll row.
fn poll_header(poll: &Poll) -> Vec<Span<'static>> {
    let mut spans = vec![
        Span::styled(
            if poll.closed { "Poll closed" } else { "Poll" },
            Style::new().fg(Color::White).bold(),
        ),
        Span::styled(
            format!(" · {}", poll_votes(poll.total())),
            Style::new().fg(DIM),
        ),
    ];
    if poll.choice.is_some() {
        spans.push(Span::styled(" · Voted", Style::new().fg(DIM)));
    }
    spans
}

/// `spans` in at most `width` cells: as they are when they fit, else cut
/// to end in `…`. Every glyph here is one cell wide.
fn fit(spans: Vec<Span<'static>>, width: usize) -> Vec<Span<'static>> {
    let len: usize = spans.iter().map(|span| span.content.chars().count()).sum();
    if len <= width {
        return spans;
    }
    let mut out = clip(spans, width.saturating_sub(1));
    if width > 0 {
        out.push(Span::styled("…", Style::new().fg(DIM)));
    }
    out
}

/// The post view's poll block, at most `width` cells wide: the header, then
/// one row per option. While the poll takes your vote, each row is
/// `[k] <label>` and the results stay hidden. Once you have voted, or it is
/// closed, each row is `✓` on your choice (blank on the others), the label,
/// a bar for its share of the votes and its percentage. A long label is cut
/// with `…`; at narrow widths the bar shrinks, then goes. Also returns how
/// many cells each option row draws while the poll is votable (what a
/// click on it hits), and nothing once it shows results.
fn poll_lines(poll: &Poll, width: usize) -> (Vec<Line<'static>>, Vec<usize>) {
    let mut lines = vec![Line::from(fit(poll_header(poll), width))];
    let mut cells = Vec::new();
    if poll.votable() {
        for (n, option) in poll.options.iter().enumerate() {
            let spans = fit(
                vec![
                    Span::styled(format!("[{}] ", n + 1), Style::new().fg(ORANGE).bold()),
                    Span::styled(option.label, Style::new().fg(Color::White)),
                ],
                width,
            );
            cells.push(spans.iter().map(|s| s.content.chars().count()).sum());
            lines.push(Line::from(spans));
        }
        return (lines, cells);
    }
    let total = poll.total();
    let longest = poll
        .options
        .iter()
        .map(|option| option.label.chars().count())
        .max()
        .unwrap_or(0);
    // `✓ ` takes 2 cells and ` 100%` 5. The label and the bar share the
    // rest, with a blank between them.
    let room = width.saturating_sub(2 + 5);
    let (label_width, bar) = if room >= longest + 1 + POLL_BAR_MIN {
        (longest, (room - longest - 1).min(POLL_BAR_MAX))
    } else if room >= POLL_LABEL_MIN + 1 + POLL_BAR_MIN {
        (room - 1 - POLL_BAR_MIN, POLL_BAR_MIN)
    } else {
        (room, 0)
    };
    for (n, option) in poll.options.iter().enumerate() {
        let chosen = poll.choice == Some(n);
        let (mark, label, filled, percent) = if chosen {
            (
                Style::new().fg(ORANGE).bold(),
                Style::new().fg(Color::White).bold(),
                Style::new().fg(ORANGE),
                Style::new().fg(Color::White).bold(),
            )
        } else {
            (
                Style::new(),
                Style::new().fg(Color::Gray),
                Style::new().fg(DIM),
                Style::new().fg(DIM),
            )
        };
        let text = if label_width == 0 {
            String::new()
        } else {
            truncate(option.label, label_width)
        };
        let mut spans = vec![
            Span::styled(if chosen { "✓ " } else { "  " }, mark),
            Span::styled(format!("{text:<label_width$}"), label),
        ];
        if bar > 0 {
            let full = if total == 0 {
                0
            } else {
                let (votes, total) = (u64::from(option.votes), u64::from(total));
                ((bar as u64 * votes + total / 2) / total) as usize
            };
            spans.extend([
                Span::raw(" "),
                Span::styled("█".repeat(full), filled),
                Span::styled("░".repeat(bar - full), Style::new().fg(BORDER)),
            ]);
        }
        spans.push(Span::styled(
            format!(" {:>3}%", Poll::percent(option.votes, total)),
            percent,
        ));
        lines.push(Line::from(clip(spans, width)));
    }
    (lines, cells)
}

/// The group/author/age/flair row, shortened to fit `width`: first "Posted
/// by" goes, then the author, then the flair, and only then is it truncated.
fn meta_line(app: &App, post: &Post, width: usize) -> Line<'static> {
    meta_line_and_author(app, post, width).0
}

/// `meta_line`, and the columns of `u/<author>` on it (`u/` included), when
/// it still shows the author. That is what a click on a card's author
/// hits; `Posted by` isn't part of it.
fn meta_line_and_author(
    app: &App,
    post: &Post,
    width: usize,
) -> (Line<'static>, Option<Range<u16>>) {
    let group = format!("w/{}", app.groups[post.group].name);
    let age = age(post.hours_ago);
    let full = format!(" · Posted by u/{} · {age}", post.author);
    let short = format!(" · u/{} · {age}", post.author);
    let minimal = format!(" · {age}");
    let flair = post.flair.map(|f| {
        [
            Span::raw("  "),
            Span::styled(
                format!(" {f} "),
                Style::new().fg(Color::Black).bg(flair_color(f)),
            ),
        ]
    });

    let group_style = Style::new().fg(Color::White).bold();
    let build = |byline: &str, flair: Option<&[Span<'static>; 2]>| {
        let mut spans = vec![
            Span::styled(group.clone(), group_style),
            Span::styled(byline.to_owned(), Style::new().fg(DIM)),
        ];
        spans.extend(flair.into_iter().flatten().cloned());
        Line::from(spans)
    };

    let cells = |text: &str| Line::raw(text.to_owned()).width() as u16;
    let author = |before: &str| {
        let start = cells(&group) + cells(before);
        Some(start..start + cells(&format!("u/{}", post.author)))
    };
    [
        (build(&full, flair.as_ref()), author(" · Posted by ")),
        (build(&short, flair.as_ref()), author(" · ")),
        (build(&minimal, flair.as_ref()), None),
        (build(&minimal, None), None),
    ]
    .into_iter()
    .find(|(line, _)| line.width() <= width)
    .unwrap_or_else(|| {
        let line = Line::styled(truncate(&format!("{group}{minimal}"), width), group_style);
        (line, None)
    })
}

fn flair_color(flair: &str) -> Color {
    match flair {
        "Official" | "PSA" => Color::Rgb(255, 214, 53),
        "Win" | "Demo" => Color::Rgb(70, 209, 96),
        "Rant" | "Help" => Color::Rgb(255, 88, 91),
        "Pics" | "Meme" | "Story" => Color::Rgb(255, 153, 204),
        _ => Color::Rgb(160, 180, 255),
    }
}

/// The action row, and the columns of its Save label within it.
fn actions_line(post: &Post) -> (Line<'static>, Range<u16>) {
    let dim = Style::new().fg(DIM).bold();
    let save = save_label(post.saved);
    let mut spans = vec![
        Span::styled(
            format!("▤ {} Comments", compact(i64::from(post.comment_count))),
            dim,
        ),
        Span::raw("   "),
        Span::styled("↗ Share", dim),
        Span::raw("   "),
    ];
    let start = Line::from(spans.clone()).width() as u16;
    let save_columns = start..start + save.width() as u16;
    spans.extend([save, Span::raw("   "), Span::styled("···", dim)]);
    (Line::from(spans), save_columns)
}

/// Draws the card at `index` of its list (`view`, or a profile's Posts),
/// recording its arrows, its author and its Save label.
fn render_card(
    frame: &mut Frame,
    app: &App,
    index: usize,
    selected: bool,
    post: &Post,
    area: Rect,
    hits: &mut Hits,
) {
    let block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(if selected { ORANGE } else { BORDER });
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let [votes, content] =
        Layout::horizontal([Constraint::Length(VOTE_WIDTH), Constraint::Min(0)]).areas(inner);

    let color = vote_color(post.vote);
    frame.render_widget(
        Paragraph::new(vec![
            Line::raw(""),
            Line::styled(
                compact(i64::from(post.score)),
                Style::new().fg(color).bold(),
            ),
        ])
        .centered()
        .bg(if selected { HIGHLIGHT_BG } else { Color::Reset }),
        votes,
    );
    // The arrows go in the cells a centered one-cell line would, drawn one by
    // one so that the cell drawn is the cell recorded.
    for (row, glyph, vote, c) in [(0, "▲", Vote::Up, ORANGE), (2, "▼", Vote::Down, PERIWINKLE)]
    {
        let cell = Rect::new(votes.x + votes.width / 2, votes.y + row, 1, 1);
        if votes.width == 0 || cell.y >= votes.bottom() {
            continue;
        }
        let active = post.vote == vote;
        frame.render_widget(
            Span::styled(glyph, Style::new().fg(if active { c } else { DIM }).bold()),
            cell,
        );
        hits.regions.push((cell, Target::Vote(index, vote)));
    }

    let width = usize::from(content.width.saturating_sub(2));
    let title_style = if post.read {
        READ_TITLE
    } else {
        Style::new().fg(Color::White).bold()
    };
    let (meta, author) = meta_line_and_author(app, post, width);
    let lines: Vec<Line> = std::iter::once(meta)
        .chain(highlight_rows(
            &post.title,
            &card_highlights(app, &post.title),
            whole(wrap(&post.title, width)),
            title_style,
        ))
        .chain(highlight_rows(
            &post.body,
            &card_highlights(app, &post.body),
            preview(post, width),
            Style::new().fg(Color::Gray),
        ))
        // A poll's row, right above the action row: the post view's header.
        .chain(
            post.poll
                .iter()
                .map(|poll| Line::from(fit(poll_header(poll), width))),
        )
        .collect();
    let (actions, save) = actions_line(post);
    let text = Rect {
        x: content.x + 1,
        width: content.width.saturating_sub(1),
        ..content
    };
    // Only the cells of `u/<author>` the meta row draws, when it does.
    if let Some(columns) = author {
        let x = text.x.saturating_add(columns.start);
        let rect = Rect::new(x, text.y, columns.end - columns.start, 1).intersection(text);
        if !rect.is_empty() {
            hits.regions.push((rect, Target::Author(index)));
        }
    }
    // The action row is the last line, unless the card is clipped above it.
    let y = text.y + lines.len() as u16;
    let save = Rect::new(text.x + save.start, y, save.end - save.start, 1).intersection(text);
    if !save.is_empty() {
        hits.regions.push((save, Target::Save(index)));
    }
    let lines: Vec<Line> = lines.into_iter().chain([actions]).collect();
    frame.render_widget(Paragraph::new(lines), text);
}

/// The tab box's view switch: a glyph and the current view's name.
fn density_label(density: Density) -> Line<'static> {
    let (glyph, name) = match density {
        Density::Card => ("▦", "Card"),
        Density::Compact => ("≡", "Compact"),
    };
    Line::from(vec![
        Span::styled(format!("{glyph} "), Style::new().fg(ORANGE)),
        Span::styled(name, Style::new().fg(Color::White).bold()),
    ])
}

/// The first `width` cells of `spans`. Every glyph here is one cell wide.
fn clip(spans: Vec<Span<'static>>, width: usize) -> Vec<Span<'static>> {
    let mut left = width;
    let mut out = Vec::new();
    for mut span in spans {
        if left == 0 {
            break;
        }
        let len = span.content.chars().count();
        if len > left {
            span.content = span.content.chars().take(left).collect::<String>().into();
        }
        left -= len.min(left);
        out.push(span);
    }
    out
}

/// The cells of a compact row a click acts on, as columns within the row.
struct RowCells {
    up: u16,
    down: u16,
    star: u16,
}

/// A compact row, at most `width` cells: ` ▲ <score> ▼ ☆ <title>`, then the
/// dim `w/<group> · <age> · ▤ <comments>` right-aligned with a blank column
/// after it. The meta shortens so the title keeps `MIN_TITLE` columns of
/// room when it can: first the group goes, then the comment count, then the
/// whole meta. Only then is the title's room below `MIN_TITLE`. Also returns
/// the columns of the arrows and the star, which may be past `width`.
fn compact_row(app: &App, post: &Post, selected: bool, width: usize) -> (Line<'static>, RowCells) {
    let arrow = |glyph: &'static str, vote: Vote, color: Color| {
        let color = if post.vote == vote { color } else { DIM };
        Span::styled(glyph, Style::new().fg(color).bold())
    };
    let star = if post.saved {
        Span::styled("★", Style::new().fg(ORANGE).bold())
    } else {
        Span::styled("☆", Style::new().fg(DIM).bold())
    };
    let mut spans = vec![
        Span::raw(" "),
        arrow("▲", Vote::Up, ORANGE),
        Span::styled(
            format!(" {:>SCORE_WIDTH$} ", compact(i64::from(post.score))),
            Style::new().fg(vote_color(post.vote)).bold(),
        ),
        arrow("▼", Vote::Down, PERIWINKLE),
        Span::raw(" "),
    ];
    let column = |spans: &[Span]| spans.iter().map(Span::width).sum::<usize>() as u16;
    let up = 1;
    let down = column(&spans) - 2;
    let star_at = column(&spans);
    spans.extend([star, Span::raw(" ")]);
    let title_at = usize::from(column(&spans));

    let group = format!("w/{}", app.groups[post.group].name);
    let age = age(post.hours_ago);
    let comments = format!("▤ {}", compact(i64::from(post.comment_count)));
    // The title's room with each meta: 2 blank columns before the meta and 1
    // after it, or just the 1 when there is none.
    let room = |meta: &str| {
        let meta = meta.chars().count();
        width.saturating_sub(title_at + 1 + if meta > 0 { meta + 2 } else { 0 })
    };
    let meta = [
        format!("{group} · {age} · {comments}"),
        format!("{age} · {comments}"),
        age.clone(),
    ]
    .into_iter()
    .find(|meta| room(meta) >= MIN_TITLE)
    .unwrap_or_default();
    let room = room(&meta);

    // Whitespace runs become one space, as on cards, which is what lets
    // `highlight_rows` walk the title alongside the row.
    let title = post.title.split_whitespace().collect::<Vec<_>>().join(" ");
    let len = title.chars().count();
    let (shown, from_text) = if len <= room {
        (title, len)
    } else if room == 0 {
        (String::new(), 0)
    } else {
        (truncate(&title, room), room.saturating_sub(1))
    };
    let shown_len = shown.chars().count();
    // The selected row's title stays orange, read or not, as the row's mark
    // along with its background; a read one only loses its bold.
    let title_style = match (selected, post.read) {
        (true, false) => Style::new().fg(ORANGE).bold(),
        (true, true) => Style::new().fg(ORANGE),
        (false, false) => Style::new().fg(Color::White).bold(),
        (false, true) => READ_TITLE,
    };
    let line = highlight_rows(
        &post.title,
        &card_highlights(app, &post.title),
        vec![(shown, from_text)],
        title_style,
    )
    .remove(0);
    spans.extend(line.spans.into_iter().map(|mut span| {
        span.style = line.style.patch(span.style);
        span
    }));
    if !meta.is_empty() {
        spans.push(Span::raw(" ".repeat(room - shown_len + 2)));
        spans.push(Span::styled(meta, Style::new().fg(DIM)));
    }

    let cells = RowCells {
        up,
        down,
        star: star_at,
    };
    (Line::from(clip(spans, width)), cells)
}

/// Draws the compact row at `index` of its list (`view`, or a profile's
/// Posts), recording its arrows and star.
fn render_compact_row(
    frame: &mut Frame,
    app: &App,
    index: usize,
    selected: bool,
    post: &Post,
    area: Rect,
    hits: &mut Hits,
) {
    let (line, cells) = compact_row(app, post, selected, usize::from(area.width));
    let bg = if selected { HIGHLIGHT_BG } else { Color::Reset };
    frame.render_widget(Paragraph::new(line).bg(bg), area);
    for (column, target) in [
        (cells.up, Target::Vote(index, Vote::Up)),
        (cells.down, Target::Vote(index, Vote::Down)),
        (cells.star, Target::Save(index)),
    ] {
        if column < area.width {
            hits.regions
                .push((Rect::new(area.x + column, area.y, 1, 1), target));
        }
    }
}

/// Where a comment's action row draws its labels: the index in `out` of
/// the row, and each label's columns from the start of the row. `edit` and
/// `delete` only on your own comments.
struct Actions {
    row: usize,
    reply: Range<u16>,
    save: Range<u16>,
    edit: Option<Range<u16>>,
    delete: Option<Range<u16>>,
}

/// A save label styled exactly as a card's: an orange `★ Saved`, or a dim
/// `☆ Save`.
fn save_label(saved: bool) -> Span<'static> {
    if saved {
        Span::styled("★ Saved", Style::new().fg(ORANGE).bold())
    } else {
        Span::styled("☆ Save", Style::new().fg(DIM).bold())
    }
}

/// What a `[deleted]` stub shows in place of its author and of its body.
const DELETED_TEXT: &str = "[deleted]";

/// One comment, without its replies. A collapsed one is only its header,
/// marked `[+]` and counting the replies it hides, and its guide row. An
/// edited one's header ends in ` · edited`. A `[deleted]` stub says so in
/// place of its author and as its one dim body row, and has no action row.
/// Occurrences of `find` in the body are highlighted. Returns where the
/// action row's labels are drawn, if it is drawn.
fn comment_lines(
    comment: &Comment,
    depth: usize,
    collapsed: bool,
    focused: bool,
    find: &Query,
    width: usize,
    out: &mut Vec<Line<'static>>,
) -> Option<Actions> {
    let guide = Style::new().fg(BORDER);
    let prefix = "│ ".repeat(depth);
    let text_width = width.saturating_sub(prefix.chars().count());

    let mut header = vec![Span::styled(prefix.clone(), guide)];
    if collapsed {
        header.push(Span::styled("[+] ", Style::new().fg(DIM)));
    }
    let who = if comment.deleted {
        DELETED_TEXT.to_owned()
    } else {
        format!("u/{}", comment.author)
    };
    header.extend([
        Span::styled(who, Style::new().bold()),
        Span::styled(
            format!(" · {}", age(comment.hours_ago)),
            Style::new().fg(DIM),
        ),
    ]);
    if comment.edited && !comment.deleted {
        header.push(Span::styled(" · edited", Style::new().fg(DIM)));
    }
    let replies = comment.total() - 1;
    if collapsed && replies > 0 {
        let noun = if replies == 1 { "reply" } else { "replies" };
        header.push(Span::styled(
            format!(" ({replies} {noun})"),
            Style::new().fg(DIM),
        ));
    }
    if focused {
        for span in &mut header[1..] {
            span.style = Style::new().fg(ORANGE).bg(HIGHLIGHT_BG).bold();
        }
    }
    out.push(Line::from(header));

    let mut actions = None;
    if !collapsed && comment.deleted {
        out.push(Line::from(vec![
            Span::styled(prefix.clone(), guide),
            Span::styled(DELETED_TEXT, Style::new().fg(DIM)),
        ]));
    } else if !collapsed {
        out.extend(
            highlight_rows(
                &comment.body,
                &find.highlights(&comment.body),
                whole(wrap(&comment.body, text_width)),
                Style::default(),
            )
            .into_iter()
            .map(|mut line| {
                line.spans.insert(0, Span::styled(prefix.clone(), guide));
                line
            }),
        );
        let arrow = |active: bool, glyph: &'static str, c: Color| {
            Span::styled(glyph, Style::new().fg(if active { c } else { DIM }).bold())
        };
        let score = match comment.vote {
            Vote::None => DIM,
            vote => vote_color(vote),
        };
        let label = Style::new().fg(DIM).bold();
        let mut action = Line::from(vec![
            Span::styled(prefix.clone(), guide),
            arrow(comment.vote == Vote::Up, "▲", ORANGE),
            Span::styled(
                format!(" {} ", compact(i64::from(comment.score))),
                Style::new().fg(score).bold(),
            ),
            arrow(comment.vote == Vote::Down, "▼", PERIWINKLE),
            Span::styled("   ", label),
            Span::styled("Reply", label),
            Span::styled("   Share", label),
            Span::styled("   ", label),
            save_label(comment.saved),
        ]);
        let mine = comment.editable();
        if mine {
            action.spans.extend([
                Span::styled("   ", label),
                Span::styled("Edit", label),
                Span::styled("   ", label),
                Span::styled("Delete", label),
            ]);
        }
        // Every glyph on the row is one cell wide. The columns of the
        // label in span `n`.
        let columns = |n: usize| -> Range<u16> {
            let cells = |spans: &[Span]| -> u16 {
                spans
                    .iter()
                    .map(|span| span.content.chars().count() as u16)
                    .sum()
            };
            let start = cells(&action.spans[..n]);
            start..start + cells(&action.spans[n..=n])
        };
        actions = Some(Actions {
            row: out.len(),
            reply: columns(5),
            save: columns(8),
            edit: mine.then(|| columns(10)),
            delete: mine.then(|| columns(12)),
        });
        out.push(action);
    }
    out.push(Line::styled(format!("{prefix}│"), guide));
    actions
}

/// The post view, as a scrolled viewport. In `Mode::Compose` the composer
/// is docked below it, across the column, and in `Mode::Find` the find bar
/// is, and the viewport (its scroll clamp and click regions included) is the
/// height left above it.
fn render_post(frame: &mut Frame, app: &mut App, area: Rect, scroll: u16, hits: &mut Hits) {
    let docked = match app.mode {
        Mode::Compose { .. } => COMPOSER_ROWS + 2,
        Mode::Find { .. } => FIND_ROWS + 2,
        _ => 0,
    };
    let dock_height = docked.min(area.height);
    let area = Rect {
        height: area.height - dock_height,
        ..area
    };
    let dock = Rect {
        y: area.bottom(),
        height: dock_height,
        ..area
    };
    let find = app.find_query();
    let Some(post) = app.shown_post() else {
        return;
    };
    let block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(ORANGE);
    let inner = block.inner(area);
    let text = block.clone().padding(Padding::horizontal(1)).inner(area);
    let width = usize::from(inner.width.saturating_sub(2));

    let color = vote_color(post.vote);
    let mut lines: Vec<Line> = vec![meta_line(app, post, width), Line::raw("")];
    lines.extend(highlight_rows(
        &post.title,
        &app.search.highlights(&post.title),
        whole(wrap(&post.title, width)),
        Style::new().fg(Color::White).bold(),
    ));
    lines.push(Line::raw(""));
    // A post with no body (one of yours can have none) goes straight from
    // the title to the action row, with no blank rows for the body.
    if !post.body.trim().is_empty() {
        lines.extend(highlight_rows(
            &post.body,
            &app.search.highlights(&post.body),
            whole(wrap(&post.body, width)),
            Style::default(),
        ));
        lines.push(Line::raw(""));
    }
    // The poll, between the body (or the title) and the action row, then a
    // blank row. Its option rows are clickable while it takes your vote,
    // only in the post view itself: never under the composer or the bar.
    let mut options: Vec<(u16, u16, Target)> = Vec::new();
    if let Some(poll) = &post.poll {
        let (rows, cells) = poll_lines(poll, width);
        let first = lines.len() as u16 + 1;
        if matches!(app.mode, Mode::Post { .. })
            && let Some(i) = app.shown_index()
        {
            for (n, cells) in cells.into_iter().enumerate() {
                let cells = u16::try_from(cells).unwrap_or(u16::MAX);
                options.push((first + n as u16, cells, Target::PollOption(i, n)));
            }
        }
        lines.extend(rows);
        lines.push(Line::raw(""));
    }
    let (mut action, _) = actions_line(post);
    action.spans.splice(
        0..0,
        [
            Span::styled(
                "▲ ",
                Style::new().fg(if post.vote == Vote::Up { ORANGE } else { DIM }),
            ),
            Span::styled(
                compact(i64::from(post.score)),
                Style::new().fg(color).bold(),
            ),
            Span::styled(
                " ▼",
                Style::new().fg(if post.vote == Vote::Down {
                    PERIWINKLE
                } else {
                    DIM
                }),
            ),
            Span::raw("   "),
        ],
    );
    lines.push(action);
    lines.push(Line::styled("─".repeat(width), Style::new().fg(BORDER)));
    lines.push(Line::from(vec![
        Span::styled("Sort by: ", Style::new().fg(DIM)),
        Span::styled("Best ▾", Style::new().bold()),
    ]));
    lines.push(Line::raw(""));

    let mut focus_row = None;
    let mut headers: Vec<(u16, CommentPath)> = Vec::new();
    // The action labels drawn: `Reply`, `☆ Save`, and on your comments
    // `Edit` and `Delete`, each with its row and columns.
    let mut labels: Vec<(u16, Range<u16>, Target)> = Vec::new();
    for shown in app.thread.visible(&post.comments) {
        let focused = app.thread.focus.as_ref() == Some(&shown.path);
        if focused {
            focus_row = Some(lines.len() as u16);
        }
        headers.push((lines.len() as u16, shown.path.clone()));
        if let Some(actions) = comment_lines(
            shown.comment,
            shown.depth(),
            shown.collapsed,
            focused,
            &find,
            width,
            &mut lines,
        ) {
            let row = actions.row as u16;
            labels.push((row, actions.reply, Target::Reply(shown.path.clone())));
            labels.push((row, actions.save, Target::SaveComment(shown.path.clone())));
            if let Some(edit) = actions.edit {
                labels.push((row, edit, Target::Edit(shown.path.clone())));
            }
            if let Some(delete) = actions.delete {
                labels.push((row, delete, Target::Delete(shown.path.clone())));
            }
        }
    }
    // Counts the whole tree, so collapsing doesn't change it. A comment you
    // write adds 1 here and 1 to `comment_count`, so it doesn't either.
    let shown: u32 = post.comments.iter().map(Comment::total).sum();
    let hidden = post.comment_count.saturating_sub(shown);
    if hidden > 0 {
        lines.push(Line::styled(
            format!("··· {hidden} more comments"),
            Style::new().fg(PERIWINKLE).bold(),
        ));
    }

    let max_scroll = (lines.len() as u16).saturating_sub(inner.height);
    let mut scroll = scroll.min(max_scroll);
    // Right after the focus moves, or the composer opens and shrinks the
    // viewport, scroll the least that shows the focused header.
    if app.thread.reveal
        && let Some(row) = focus_row
    {
        scroll = scroll.clamp(row.saturating_sub(inner.height.saturating_sub(1)), row);
    }
    app.thread.reveal = false;
    app.mode = match app.mode {
        Mode::Compose { restore, .. } => Mode::Compose { scroll, restore },
        Mode::Find { restore, .. } => Mode::Find { scroll, restore },
        _ => Mode::Post { scroll },
    };

    hits.max_scroll = max_scroll;
    let on_screen = |row: u16| {
        row.checked_sub(scroll)
            .filter(|&dy| dy < text.height)
            .map(|dy| text.y + dy)
    };
    for (row, path) in headers {
        if let Some(y) = on_screen(row) {
            let rect = Rect {
                y,
                height: 1,
                ..text
            };
            hits.regions.push((rect, Target::Comment(path)));
        }
    }
    // Only the cells a votable poll's option row draws, from its left edge.
    for (row, cells, target) in options {
        let width = cells.min(text.width);
        if let Some(y) = on_screen(row)
            && width > 0
        {
            hits.regions.push((Rect::new(text.x, y, width, 1), target));
        }
    }
    // Only the cells of each label that the clipped row actually shows.
    for (row, columns, target) in labels {
        let x = text.x.saturating_add(columns.start);
        let right = text.x.saturating_add(columns.end).min(text.right());
        if let Some(y) = on_screen(row)
            && x < right
        {
            let rect = Rect::new(x, y, right - x, 1);
            hits.regions.push((rect, target));
        }
    }

    frame.render_widget(
        Paragraph::new(lines)
            .scroll((scroll, 0))
            .block(block.padding(Padding::horizontal(1))),
        area,
    );
    match app.mode {
        Mode::Compose { .. } => render_composer(frame, app, dock),
        Mode::Find { .. } => render_find_bar(frame, app, dock),
        _ => {}
    }
}

/// The draft word-wrapped to `width` like a comment body, with the cursor
/// after its last char: the rows, and the cursor's column on the last one.
/// A trailing whitespace run shows as one space before the cursor, as
/// `wrap` shows a run between words. When the cursor doesn't fit after the
/// last row, it starts a new one.
fn draft_rows(draft: &str, width: usize) -> (Vec<String>, usize) {
    let width = width.max(1);
    let mut rows = wrap(draft, width);
    let last = rows.last_mut().expect("wrap returns at least one row");
    if draft.ends_with(char::is_whitespace) && !last.is_empty() {
        last.push(' ');
    }
    let mut cursor = last.chars().count();
    if cursor >= width {
        if last.ends_with(' ') {
            last.pop();
        }
        rows.push(String::new());
        cursor = 0;
    }
    (rows, cursor)
}

/// The composer: a bordered box saying what it answers, the wrapped draft
/// (its last rows, so the cursor is always visible) and the char count.
fn render_composer(frame: &mut Frame, app: &App, area: Rect) {
    let author = app
        .shown_post()
        .zip(app.thread.focus.as_ref())
        .and_then(|(post, path)| app::comment(&post.comments, path))
        .map(|comment| comment.author);
    let title = match author {
        _ if app.editing => " Editing your comment ".to_owned(),
        Some(author) => format!(" Replying to u/{author} "),
        None => " Commenting on the post ".to_owned(),
    };
    let count = app.draft.chars().count();
    let block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(ORANGE)
        .title(Line::styled(title, Style::new().fg(Color::White).bold()))
        .title_bottom(
            Line::styled(
                format!(" {count}/{MAX_COMMENT_CHARS} "),
                Style::new().fg(DIM),
            )
            .right_aligned(),
        )
        .padding(Padding::horizontal(1));
    let text = block.inner(area);
    let lines = typed_lines(&app.draft, text, true);
    frame.render_widget(Paragraph::new(lines).block(block), area);
}

/// `text` word-wrapped to `area`'s width like a comment body: its last
/// `area.height` rows (at least one), so the end is always visible, with the
/// search box's cursor after the last char when `cursor` is set (see
/// `draft_rows`).
fn typed_lines(text: &str, area: Rect, cursor: bool) -> Vec<Line<'static>> {
    let width = usize::from(area.width);
    let (rows, at) = if cursor {
        draft_rows(text, width)
    } else {
        (wrap(text, width), 0)
    };
    let skip = rows.len().saturating_sub(usize::from(area.height.max(1)));
    let last = rows.len() - 1;
    rows.into_iter()
        .enumerate()
        .skip(skip)
        .map(|(n, row)| {
            if n < last || !cursor {
                return Line::raw(row);
            }
            let pad = at.saturating_sub(row.chars().count());
            Line::from(vec![
                Span::raw(row),
                Span::raw(" ".repeat(pad)),
                Span::styled(
                    "▏",
                    Style::new().fg(ORANGE).add_modifier(Modifier::SLOW_BLINK),
                ),
            ])
        })
        .collect()
}

/// The Create a post form, in place of the feed column: a box titled
/// ` Create a post ` with the group it posts to (and how to change it, where
/// it fits), then the Title field, `FORM_TITLE_ROWS` rows, and the Body
/// field, in the rest of the column. Each field is a bordered box with its
/// char count on the bottom border, orange with a cursor when focused. Rows
/// that don't fit are clipped, down to a 1x1 terminal.
fn render_create(frame: &mut Frame, app: &App, area: Rect) {
    let form = &app.form;
    let mut rest = area;
    let mut take = |rows: u16| {
        let height = rows.min(rest.height);
        let taken = Rect { height, ..rest };
        rest.y += height;
        rest.height -= height;
        taken
    };
    let head = take(3);
    let title = take(FORM_TITLE_ROWS + 2);
    let body = rest;

    let block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(BORDER)
        .title(Span::styled(
            " Create a post ",
            Style::new().fg(Color::White).bold(),
        ))
        .padding(Padding::horizontal(1));
    let inner = block.inner(head);
    let name = app
        .groups
        .get(form.group)
        .map_or_else(String::new, |g| format!("w/{}", g.name));
    let mut spans = vec![
        Span::styled("Post to ", Style::new().fg(DIM)),
        Span::styled(name, Style::new().fg(Color::White).bold()),
    ];
    let used = Line::from(spans.clone()).width();
    let hint = "↓/↑ change";
    let room = usize::from(inner.width);
    if used + 2 + hint.chars().count() <= room {
        spans.push(Span::raw(" ".repeat(room - used - hint.chars().count())));
        spans.push(Span::styled(hint, Style::new().fg(DIM)));
    }
    frame.render_widget(Paragraph::new(Line::from(spans)).block(block), head);

    let mut field = |label: &str, text: &str, max: usize, focused: bool, area: Rect| {
        let block = Block::bordered()
            .border_type(BorderType::Rounded)
            .border_style(if focused { ORANGE } else { BORDER })
            .title(Line::styled(
                format!(" {label} "),
                Style::new().fg(Color::White).bold(),
            ))
            .title_bottom(
                Line::styled(
                    format!(" {}/{max} ", text.chars().count()),
                    Style::new().fg(DIM),
                )
                .right_aligned(),
            )
            .padding(Padding::horizontal(1));
        let lines = typed_lines(text, block.inner(area), focused);
        frame.render_widget(Paragraph::new(lines).block(block), area);
    };
    field(
        "Title",
        &form.title,
        MAX_TITLE_CHARS,
        form.field == Field::Title,
        title,
    );
    field(
        "Body (optional)",
        &form.body,
        MAX_BODY_CHARS,
        form.field == Field::Body,
        body,
    );
}

/// The find bar: a bordered box with the text as typed and the search
/// box's cursor after it (the end of the text, when it is too long for the
/// row), and the current match and the number of matches on its bottom
/// border, nothing while the text is empty.
fn render_find_bar(frame: &mut Frame, app: &App, area: Rect) {
    let text = app.find.as_ref().map_or("", |find| find.text.as_str());
    let mut block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(ORANGE)
        .title(Line::styled(
            " Find in comments ",
            Style::new().fg(Color::White).bold(),
        ))
        .padding(Padding::horizontal(1));
    if !text.is_empty() {
        let (k, n) = app.match_number();
        block = block
            .title_bottom(Line::styled(format!(" {k}/{n} "), Style::new().fg(DIM)).right_aligned());
    }
    let inner = block.inner(area);
    // The cursor takes a cell, so the row shows the last chars that fit
    // before it.
    let room = usize::from(inner.width).saturating_sub(1);
    let chars = text.chars().count();
    let shown: String = text.chars().skip(chars.saturating_sub(room)).collect();
    let line = Line::from(vec![
        Span::raw(shown),
        Span::styled(
            "▏",
            Style::new().fg(ORANGE).add_modifier(Modifier::SLOW_BLINK),
        ),
    ]);
    frame.render_widget(Paragraph::new(line).block(block), area);
}

#[cfg(test)]
mod tests {
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;
    use ratatui::buffer::Buffer;
    use ratatui::crossterm::event::KeyCode;
    use ratatui::crossterm::event::KeyEvent;
    use ratatui::crossterm::event::KeyModifiers;
    use ratatui::crossterm::event::MouseButton;
    use ratatui::crossterm::event::MouseEvent;
    use ratatui::crossterm::event::MouseEventKind;

    use ratatui::layout::Position;

    use super::*;
    use crate::app::MAX_FIND_CHARS;
    use crate::data;

    fn buffer(app: &mut App, width: u16, height: u16) -> Buffer {
        let mut terminal =
            Terminal::new(TestBackend::new(width, height)).expect("test backend is infallible");
        terminal
            .draw(|f| render(f, app))
            .expect("test backend is infallible");
        terminal.backend().buffer().clone()
    }

    fn rows(buf: &Buffer) -> Vec<String> {
        (0..buf.area.height)
            .map(|y| {
                (0..buf.area.width)
                    .map(|x| buf[(x, y)].symbol())
                    .collect::<String>()
            })
            .collect()
    }

    fn screen(app: &mut App, width: u16, height: u16) -> String {
        rows(&buffer(app, width, height)).join("\n")
    }

    #[test]
    fn helpers() {
        assert_eq!(compact(999), "999");
        assert_eq!(compact(1_000), "1k", "trailing .0 is trimmed");
        assert_eq!(compact(1_243), "1.2k");
        assert_eq!(compact(-1_500), "-1.5k");
        assert_eq!(age(0), "just now");
        assert_eq!(age(23), "23h ago");
        assert_eq!(age(50), "2d ago");
        assert_eq!(wrap("aa bb cc", 5), ["aa bb", "cc"]);
        assert_eq!(wrap("abcdefg", 3), ["abc", "def", "g"]);
        assert_eq!(
            wrap("aa ño", 5),
            ["aa ño"],
            "5 chars fit in 5 columns even though \"ño\" is 3 bytes"
        );
        assert_eq!(truncate("hello", 4), "hel…");
        assert_eq!(truncate("hi", 4), "hi");
    }

    #[test]
    fn feed_renders_like_a_frontpage() {
        let mut app = App::new();
        let first: String = app
            .selected_post()
            .expect("seed data is not empty")
            .title
            .chars()
            .take(20)
            .collect();
        let s = screen(&mut app, 140, 40);
        for needle in [
            "workit",
            "Hot",
            "Rising",
            "w/Engineering",
            "Trending today",
            &first,
        ] {
            assert!(s.contains(needle), "missing {needle:?} in:\n{s}");
        }
    }

    #[test]
    fn narrow_terminal_hides_sidebars() {
        let mut app = App::new();
        let s = screen(&mut app, 60, 30);
        assert!(!s.contains("Trending today"));
        assert!(!s.contains("GROUPS"));
        assert!(s.contains("Hot"));
    }

    #[test]
    fn selected_card_stays_visible() {
        let mut app = App::new();
        app.on_key(KeyEvent::new(KeyCode::Char('G'), KeyModifiers::NONE));
        let last: String = app
            .selected_post()
            .expect("seed data is not empty")
            .title
            .chars()
            .take(20)
            .collect();
        let s = screen(&mut app, 140, 30);
        assert!(app.offset > 0, "should have scrolled down");
        assert!(s.contains(&last), "last post missing:\n{s}");
    }

    fn meta_text(app: &App, post: &Post, width: usize) -> String {
        meta_line(app, post, width)
            .spans
            .iter()
            .map(|s| s.content.as_ref())
            .collect()
    }

    #[test]
    fn meta_line_shortens_in_order_and_never_overflows() {
        let app = App::new();
        let post = app
            .posts
            .iter()
            .find(|p| p.flair.is_some())
            .expect("seed data has flaired posts");
        let flair = post.flair.expect("just checked");
        let full = meta_line(&app, post, usize::MAX).width();

        let wide = meta_text(&app, post, full);
        assert!(wide.contains("Posted by") && wide.contains(flair), "{wide}");

        let medium = meta_text(&app, post, full - 1);
        assert!(
            !medium.contains("Posted by"),
            "Posted by goes first: {medium}"
        );
        assert!(medium.contains(post.author) && medium.contains(flair));

        let author_dropped = (0..full)
            .rev()
            .map(|w| meta_text(&app, post, w))
            .find(|t| !t.contains(post.author))
            .expect("author is dropped at some width");
        assert!(
            author_dropped.contains(flair),
            "author goes before flair: {author_dropped}"
        );

        for w in 1..=full {
            assert!(
                meta_line(&app, post, w).width() <= w,
                "overflow at width {w}"
            );
        }
    }

    #[test]
    fn short_terminal_skips_sidebar_boxes_instead_of_squeezing() {
        let mut app = App::new();
        let s = screen(&mut app, 140, 24);
        assert!(s.contains("Create Post"), "About box must stay whole:\n{s}");
        assert!(s.contains("Trending today"));
        assert!(!s.contains("Popular groups"), "no room left for it:\n{s}");

        let s = screen(&mut app, 140, 40);
        for needle in ["Create Post", "Trending today", "Popular groups"] {
            assert!(s.contains(needle), "missing {needle:?} at 40 rows:\n{s}");
        }
    }

    #[test]
    fn empty_feed_message_depends_on_search() {
        let mut app = App::new();
        app.view.clear();
        let s = screen(&mut app, 140, 30);
        assert!(
            s.contains("Nothing here yet"),
            "empty feed without a search:\n{s}"
        );
        assert!(!s.contains("spelling"));

        app.query.push_str("zzz");
        let s = screen(&mut app, 140, 30);
        assert!(
            s.contains("couldn't find any results"),
            "empty search:\n{s}"
        );
    }

    #[test]
    fn post_view_shows_comments_and_clamps_scroll() {
        let mut app = App::new();
        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        let author = app
            .selected_post()
            .expect("seed data is not empty")
            .comments[0]
            .author;
        let s = screen(&mut app, 140, 60);
        assert!(
            s.contains(&format!("u/{author}")),
            "first comment missing:\n{s}"
        );
        assert!(s.contains("more comments"));

        app.on_key(KeyEvent::new(KeyCode::Char('G'), KeyModifiers::NONE));
        screen(&mut app, 140, 20);
        let Mode::Post { scroll } = app.mode else {
            panic!("should still be in post view");
        };
        assert!(
            scroll < u16::MAX,
            "scroll should be clamped by the renderer"
        );
    }

    fn press(app: &mut App, code: KeyCode) {
        app.on_key(KeyEvent::new(code, KeyModifiers::NONE));
    }

    #[test]
    fn nav_shows_saved_after_all() {
        let mut app = App::new();
        let s = screen(&mut app, 110, 24);
        let row = |needle: &str| {
            s.lines()
                .position(|l| l.contains(needle))
                .unwrap_or_else(|| panic!("missing {needle:?} in:\n{s}"))
        };
        assert_eq!(row("☆ Saved"), row("◎ All") + 1);

        press(&mut app, KeyCode::Char(']'));
        press(&mut app, KeyCode::Char(']'));
        press(&mut app, KeyCode::Char(']'));
        assert_eq!(app.feed, Feed::Saved);
        let s = screen(&mut app, 110, 24);
        for needle in ["╭ Saved ", "Your personal workit", "Create Post"] {
            assert!(s.contains(needle), "missing {needle:?} in:\n{s}");
        }
    }

    #[test]
    fn join_button_and_nav_mark_follow_membership() {
        let mut app = App::new();
        press(&mut app, KeyCode::Char('['));
        let Feed::Group(g) = app.feed else {
            panic!("[ from Home goes to the last group");
        };
        assert!(app.groups[g].joined, "the last seed group starts joined");
        let name = app.groups[g].name;

        let s = screen(&mut app, 110, 24);
        assert!(s.contains(" Joined "), "{s}");
        assert!(s.contains(&format!("● w/{name}")), "{s}");

        press(&mut app, KeyCode::Char('J'));
        let s = screen(&mut app, 110, 24);
        assert!(s.contains(" Join ") && !s.contains("Joined"), "{s}");
        assert!(s.contains(&format!("○ w/{name}")), "{s}");
        assert!(s.contains("Left group"), "toast:\n{s}");

        press(&mut app, KeyCode::Char('J'));
        let s = screen(&mut app, 110, 24);
        assert!(s.contains(" Joined "), "{s}");
        assert!(s.contains(&format!("● w/{name}")), "{s}");
    }

    #[test]
    fn empty_saved_feed_message() {
        let mut app = App::new();
        app.feed = Feed::Saved;
        press(&mut app, KeyCode::Char('1'));
        assert!(app.view.is_empty(), "nothing is saved at startup");
        let s = screen(&mut app, 110, 24);
        assert!(s.contains("No saved posts yet"), "{s}");
        assert!(s.contains("Press s on any post to save it"), "{s}");
        assert!(!s.contains("Nothing here yet"));

        press(&mut app, KeyCode::Char('/'));
        press(&mut app, KeyCode::Char('z'));
        let s = screen(&mut app, 110, 24);
        assert!(s.contains("couldn't find any results"), "{s}");
        assert!(!s.contains("No saved posts yet"));
        press(&mut app, KeyCode::Esc);

        // Saved posts that Rising filters out are not "no saved posts".
        let old = app
            .posts
            .iter()
            .position(|p| p.hours_ago >= 24)
            .expect("seed data has posts a day old");
        app.posts[old].saved = true;
        press(&mut app, KeyCode::Char('4'));
        assert!(app.view.is_empty());
        let s = screen(&mut app, 110, 24);
        assert!(s.contains("Nothing here yet"), "{s}");
        assert!(!s.contains("No saved posts yet"));
    }

    /// The footer while the help is open, trimmed.
    const HELP_FOOTER: &str = " j/k scroll  g/G top/bottom  ?/esc close";

    #[test]
    fn every_hint_set_fits_80_columns_on_every_feed() {
        let mut app = App::new();
        app.posts[0].saved = true;
        // Hidden needs a post to open too, from a group with another one left.
        let hidden = (1..app.posts.len())
            .find(|&i| {
                let group = app.posts[i].group;
                (0..app.posts.len()).any(|j| j != i && app.posts[j].group == group)
            })
            .expect("some seed group has two posts");
        app.posts[hidden].hidden = true;
        // So that `n` has a comment to focus on every post.
        for post in app.posts.iter_mut().filter(|p| p.comments.is_empty()) {
            post.comments.push(data::c("someone", 1, 1, "First!"));
        }
        let footer = |app: &mut App| {
            let s = screen(app, 80, 24);
            s.lines()
                .last()
                .expect("screen has rows")
                .trim_end()
                .to_owned()
        };

        press(&mut app, KeyCode::Char('1'));
        let feeds = 5 + app.groups.len();
        let mut visited = Vec::new();
        for _ in 0..feeds {
            for density in [Density::Card, Density::Compact] {
                if app.density != density {
                    press(&mut app, KeyCode::Char('v'));
                    let toast = match density {
                        Density::Card => " ✔ Card view",
                        Density::Compact => " ✔ Compact view",
                    };
                    assert_eq!(footer(&mut app), toast, "{:?}", app.feed);
                    // Esc with no kept search does nothing but clear the toast.
                    press(&mut app, KeyCode::Esc);
                }
                let feed = app.feed;
                visited.push(feed);
                let on_group = matches!(feed, Feed::Group(_));
                let feed = (feed, density);

                let plain = footer(&mut app);
                let on_saved = feed.0 == Feed::Saved;
                assert!(plain.ends_with("q quit"), "{feed:?}: {plain:?}");
                // Saved's Posts tab has a set of its own, which names `t`
                // and leaves out `h hide` for it.
                assert_eq!(plain.contains(" h hide "), !on_saved, "{feed:?}: {plain:?}");
                assert!(plain.contains(" ? help "), "{feed:?}: {plain:?}");
                // Counting the blank after the last hint, as PLAN.md does.
                assert!(plain.chars().count() < 80, "{feed:?}: {plain:?}");
                assert_eq!(plain.contains("J join"), on_group, "{feed:?}: {plain:?}");
                let expected = if on_group {
                    " a/z vote  1-4 sort  [/] feed  / search  s save  h hide  J join  ? help  q quit"
                } else if on_saved {
                    " a/z vote  1-4 sort  [/] feed  / search  s save  t comments  ? help  q quit"
                } else {
                    " a/z vote  1-4 sort  [/] feed  / search  s save  h hide  ? help  q quit"
                };
                assert_eq!(plain, expected, "{feed:?}");

                press(&mut app, KeyCode::Char('?'));
                let help = footer(&mut app);
                assert_eq!(help, HELP_FOOTER, "{feed:?}");
                press(&mut app, KeyCode::Char('?'));
                assert_eq!(footer(&mut app), plain, "{feed:?}: help closed");

                press(&mut app, KeyCode::Char('/'));
                press(&mut app, KeyCode::Char('e'));
                let search = footer(&mut app);
                assert!(search.ends_with("esc clear"), "{feed:?}: {search:?}");
                assert_eq!(
                    search, " type filter  w/ u/ flair: narrow  enter keep  esc clear",
                    "{feed:?}"
                );

                press(&mut app, KeyCode::Enter);
                let kept = footer(&mut app);
                assert!(
                    kept.contains("esc clear search") && kept.ends_with("q quit"),
                    "{feed:?}: {kept:?}"
                );
                press(&mut app, KeyCode::Esc);

                assert!(!app.view.is_empty(), "{feed:?} needs a post to open");
                press(&mut app, KeyCode::Enter);
                let post = footer(&mut app);
                assert!(post.ends_with("esc back"), "{feed:?}: {post:?}");
                assert_eq!(
                    post,
                    " j/k scroll  n/p comments  / find  a/z vote  r reply  s save  ? help  esc back",
                    "{feed:?}"
                );
                assert!(post.chars().count() <= 80, "{feed:?}: {post:?}");
                press(&mut app, KeyCode::Char('?'));
                assert_eq!(footer(&mut app), HELP_FOOTER, "{feed:?}: post view");
                press(&mut app, KeyCode::Esc);
                assert_eq!(footer(&mut app), post, "{feed:?}: help closed");

                // The composer for a top-level comment, typed into and cancelled.
                press(&mut app, KeyCode::Char('r'));
                let comment = footer(&mut app);
                assert_eq!(comment, " type comment  enter post  esc cancel", "{feed:?}");
                type_str(&mut app, "hi?");
                assert_eq!(footer(&mut app), comment, "{feed:?}: typing keeps it");
                press(&mut app, KeyCode::Esc);
                assert_eq!(footer(&mut app), post, "{feed:?}: cancelled");

                press(&mut app, KeyCode::Char('n'));
                assert!(app.thread.focus.is_some(), "{feed:?}");
                let focused = footer(&mut app);
                assert_eq!(
                    focused,
                    " n/p comments  / find  a/z vote comment  enter collapse  ? help  esc unfocus",
                    "{feed:?}"
                );
                assert!(focused.chars().count() <= 80, "{feed:?}: {focused:?}");
                press(&mut app, KeyCode::Char('?'));
                assert_eq!(footer(&mut app), HELP_FOOTER, "{feed:?}: focused");
                press(&mut app, KeyCode::Char('q'));
                assert_eq!(footer(&mut app), focused, "{feed:?}: help closed");

                press(&mut app, KeyCode::Char('r'));
                let reply = footer(&mut app);
                assert_eq!(reply, " type reply  enter post  esc cancel", "{feed:?}");
                press(&mut app, KeyCode::Esc);
                assert_eq!(footer(&mut app), focused, "{feed:?}: cancelled");
                press(&mut app, KeyCode::Char('c'));
                assert_eq!(footer(&mut app), " ✔ Link copied to clipboard!", "{feed:?}");
                // The find bar, typed into (`?` included), then kept.
                press(&mut app, KeyCode::Char('/'));
                let bar = footer(&mut app);
                assert_eq!(bar, " type find  enter keep  esc cancel", "{feed:?}");
                type_str(&mut app, "?");
                assert_eq!(footer(&mut app), bar, "{feed:?}: typing keeps it");
                press(&mut app, KeyCode::Backspace);
                type_str(&mut app, "t");
                press(&mut app, KeyCode::Enter);
                assert!(app.find.is_some(), "{feed:?}: every post has a t");
                let found = footer(&mut app);
                assert_eq!(
                    found,
                    " n/p match  a/z vote comment  enter collapse  / edit find  ? help  esc clear",
                    "{feed:?}"
                );
                assert!(found.chars().count() <= 80, "{feed:?}: {found:?}");
                press(&mut app, KeyCode::Char('n'));
                assert!(
                    footer(&mut app).starts_with(" ✔ Match "),
                    "{feed:?}: the toast"
                );
                press(&mut app, KeyCode::Char('?'));
                assert_eq!(footer(&mut app), HELP_FOOTER, "{feed:?}: find");
                press(&mut app, KeyCode::Esc);
                assert_eq!(footer(&mut app), found, "{feed:?}: help closed");
                press(&mut app, KeyCode::Esc);
                assert_eq!(footer(&mut app), focused, "{feed:?}: find cleared");

                press(&mut app, KeyCode::Esc);
                assert_eq!(footer(&mut app), post, "{feed:?}: unfocused again");
                press(&mut app, KeyCode::Char('/'));
                assert_eq!(footer(&mut app), bar, "{feed:?}: unfocused");
                press(&mut app, KeyCode::Esc);
                assert_eq!(footer(&mut app), post, "{feed:?}: find cancelled");
                press(&mut app, KeyCode::Esc);
                assert_eq!(app.mode, Mode::Feed, "{feed:?}");
                assert_eq!(app.density, density, "{feed:?}: back in the same view");
            }

            press(&mut app, KeyCode::Char(']'));
        }
        assert_eq!(app.feed, Feed::Home, "visited every feed");
        assert!(visited.contains(&Feed::Hidden), "{visited:?}");
    }

    fn type_str(app: &mut App, text: &str) {
        text.chars().for_each(|ch| press(app, KeyCode::Char(ch)));
    }

    /// The seed app with its posts swapped for one Engineering post, on Home.
    fn one_post(title: &'static str, body: &'static str) -> App {
        let mut app = App::new();
        app.posts = vec![Post {
            group: 0,
            author: "dana_k",
            title: title.into(),
            body: body.into(),
            score: 10,
            hours_ago: 1,
            ..Default::default()
        }];
        press(&mut app, KeyCode::Char('1'));
        assert_eq!(app.view, [0]);
        app
    }

    /// Every (x, y) where `needle` starts, in reading order. All glyphs here
    /// are one cell wide, so a char index is a column.
    fn find_all(buf: &Buffer, needle: &str) -> Vec<(u16, u16)> {
        rows(buf)
            .iter()
            .enumerate()
            .flat_map(|(y, row)| {
                row.match_indices(needle)
                    .map(|(at, _)| (row[..at].chars().count() as u16, y as u16))
                    .collect::<Vec<_>>()
            })
            .collect()
    }

    fn find(buf: &Buffer, needle: &str) -> (u16, u16) {
        *find_all(buf, needle)
            .first()
            .unwrap_or_else(|| panic!("missing {needle:?} in:\n{}", rows(buf).join("\n")))
    }

    fn is_hit(buf: &Buffer, x: u16, y: u16) -> bool {
        let cell = &buf[(x, y)];
        cell.fg == Color::Black && cell.bg == ORANGE
    }

    /// One char per cell from `x` for `n` cells: `^` highlighted, `.` not.
    fn hits(buf: &Buffer, x: u16, y: u16, n: u16) -> String {
        (x..x + n)
            .map(|x| if is_hit(buf, x, y) { '^' } else { '.' })
            .collect()
    }

    #[test]
    fn title_match_is_black_on_orange_bold_in_original_case() {
        let mut app = one_post("Old huge post", "Nothing to see.");
        press(&mut app, KeyCode::Char('/'));
        type_str(&mut app, "HUGE");
        let buf = buffer(&mut app, 60, 20);
        let (x, y) = find(&buf, "Old huge post");
        assert_eq!(hits(&buf, x, y, 13), "....^^^^.....", "case is preserved");
        for dx in 0..13 {
            let cell = &buf[(x + dx, y)];
            assert!(cell.modifier.contains(Modifier::BOLD), "title stays bold");
            if !is_hit(&buf, x + dx, y) {
                assert_eq!((cell.fg, cell.bg), (Color::White, Color::Reset));
            }
        }
        assert!(
            find_all(&buf, "HUGE").len() == 1,
            "the header shows the raw query"
        );

        press(&mut app, KeyCode::Enter);
        let kept = buffer(&mut app, 60, 20);
        assert_eq!(hits(&kept, x, y, 13), "....^^^^.....", "kept search");
    }

    #[test]
    fn phrase_wrapping_across_title_lines_is_highlighted_on_both() {
        // 30 columns leave 20 for the card text: "aaaa bbbb cccc dddd" / "eeee".
        let mut app = one_post("aaaa bbbb cccc dddd eeee", "");
        press(&mut app, KeyCode::Char('/'));
        type_str(&mut app, r#""dddd   eeee""#);
        assert_eq!(app.view, [0]);
        let buf = buffer(&mut app, 30, 20);
        let (x, y) = find(&buf, "aaaa bbbb cccc dddd");
        assert_eq!(
            hits(&buf, x, y, 20),
            "...............^^^^.",
            "no hit past the break"
        );
        assert_eq!(find(&buf, "eeee"), (x, y + 1));
        assert_eq!(hits(&buf, x, y + 1, 5), "^^^^.");
    }

    #[test]
    fn overlapping_terms_make_one_run() {
        let mut app = one_post("dead code here", "");
        press(&mut app, KeyCode::Char('/'));
        type_str(&mut app, r#"dead "ad co" code"#);
        let buf = buffer(&mut app, 60, 20);
        let (x, y) = find(&buf, "dead code here");
        assert_eq!(hits(&buf, x, y, 15), "^^^^^^^^^......");

        let lines = highlight_rows(
            "dead code here",
            &app.search.highlights("dead code here"),
            whole(vec!["dead code here".to_owned()]),
            Style::new(),
        );
        let spans: Vec<&str> = lines[0].spans.iter().map(|s| s.content.as_ref()).collect();
        assert_eq!(spans, ["dead code", " here"], "drawn once, as one run");
    }

    #[test]
    fn non_ascii_matches_highlight_exact_cells() {
        let mut app = App::new();
        press(&mut app, KeyCode::Char('/'));
        type_str(&mut app, "°f");
        let buf = buffer(&mut app, 110, 24);
        let (x, y) = find(&buf, "64°F");
        assert_eq!(hits(&buf, x, y, 5), "..^^.");

        // In the post view the body match lights up; the comment's doesn't.
        press(&mut app, KeyCode::Esc);
        press(&mut app, KeyCode::Char('/'));
        type_str(&mut app, "JALAPEÑO");
        press(&mut app, KeyCode::Enter);
        press(&mut app, KeyCode::Enter);
        let buf = buffer(&mut app, 110, 60);
        let found = find_all(&buf, "jalapeño");
        assert!(found.len() >= 2, "body and a comment: {found:?}");
        let (x, y) = found[0];
        assert_eq!(hits(&buf, x - 1, y, 10), ".^^^^^^^^.");
        let (x, y) = found[found.len() - 1];
        assert_eq!(
            hits(&buf, x, y, 8),
            "........",
            "comments aren't highlighted"
        );
    }

    #[test]
    fn lowercase_expanding_chars_dont_panic() {
        let mut app = one_post("İstanbul İİ office", "İ\nİİ İstanbul İ");
        press(&mut app, KeyCode::Char('/'));
        type_str(&mut app, "İ i̇s");
        let buf = buffer(&mut app, 60, 20);
        let (x, y) = find(&buf, "İstanbul İİ office");
        assert_eq!(hits(&buf, x, y, 18), "^^.......^^.......");
        press(&mut app, KeyCode::Enter);
        press(&mut app, KeyCode::Enter);
        buffer(&mut app, 60, 20);
        buffer(&mut app, 12, 20);
    }

    #[test]
    fn match_cut_by_preview_ellipsis_highlights_only_visible_part() {
        // 20 columns: "one two three four" / "five six seven eigh…", "nine ten" cut.
        let mut app = one_post("Title", "one two three four five six seven eight nine ten");
        press(&mut app, KeyCode::Char('/'));
        type_str(&mut app, "eight ten");
        assert_eq!(app.view, [0], "ten is past the cut but still matches");
        let buf = buffer(&mut app, 30, 20);
        let (x, y) = find(&buf, "five six seven eigh…");
        assert_eq!(hits(&buf, x, y, 21), "...............^^^^..");
        assert_eq!(
            buf[(x + 19, y)].fg,
            Color::Gray,
            "the … keeps the preview style"
        );

        // " …" appended to a shorter row: neither the space nor `…` is marked.
        let mut app = one_post("Title", "one two three four five six seven xxxxxxxxxx");
        press(&mut app, KeyCode::Char('/'));
        type_str(&mut app, r#""seven xxx""#);
        let buf = buffer(&mut app, 30, 20);
        let (x, y) = find(&buf, "five six seven …");
        assert_eq!(hits(&buf, x, y, 17), ".........^^^^^...");
    }

    #[test]
    fn filters_alone_render_exactly_like_no_query() {
        let mut app = App::new();
        type_str(&mut app, "]]]]]");
        assert_eq!(app.feed, Feed::Group(0));
        let view = app.view.clone();
        let plain_feed = buffer(&mut app, 110, 24);
        press(&mut app, KeyCode::Enter);
        let plain_post = buffer(&mut app, 110, 24);
        press(&mut app, KeyCode::Esc);
        // Opening marked it read, which mutes its title; back to unread.
        press(&mut app, KeyCode::Char('m'));

        press(&mut app, KeyCode::Char('/'));
        type_str(&mut app, "W/eng u/ flair:");
        press(&mut app, KeyCode::Enter);
        assert_eq!(app.view, view, "every Engineering post still matches");
        let filtered_feed = buffer(&mut app, 110, 24);
        press(&mut app, KeyCode::Enter);
        let filtered_post = buffer(&mut app, 110, 24);

        // Everything between the header (search box) and the footer (hints).
        for (plain, filtered) in [(plain_feed, filtered_feed), (plain_post, filtered_post)] {
            for y in 3..23 {
                for x in 0..110 {
                    assert_eq!(plain[(x, y)], filtered[(x, y)], "cell ({x}, {y})");
                }
            }
        }
    }

    #[test]
    fn highlighting_never_changes_layout() {
        let mut app = App::new();
        press(&mut app, KeyCode::Char('/'));
        type_str(&mut app, "the");
        press(&mut app, KeyCode::Enter);
        press(&mut app, KeyCode::Char('G'));
        let lit = buffer(&mut app, 110, 24);
        let offset = app.offset;
        assert!(offset > 0, "should have scrolled");
        let search = std::mem::take(&mut app.search);
        let unlit = buffer(&mut app, 110, 24);
        assert_eq!(rows(&lit), rows(&unlit));
        assert_eq!(app.offset, offset);
        assert_ne!(lit, unlit, "only the styles differ");

        app.search = search;
        press(&mut app, KeyCode::Enter);
        press(&mut app, KeyCode::Char('G'));
        let lit = buffer(&mut app, 110, 24);
        let mode = app.mode;
        app.search = Default::default();
        let unlit = buffer(&mut app, 110, 24);
        assert_eq!(rows(&lit), rows(&unlit));
        assert_eq!(app.mode, mode, "same scroll clamp");
    }

    #[test]
    fn whitespace_only_phrase_draws_no_highlights() {
        let mut plain = one_post("dead code here", "some body text");
        let expected = buffer(&mut plain, 60, 20);
        let mut app = one_post("dead code here", "some body text");
        press(&mut app, KeyCode::Char('/'));
        type_str(&mut app, r#"" " "   "#);
        assert_eq!(app.view, [0], "the post still matches");
        assert!(app.search.is_empty());
        let buf = buffer(&mut app, 60, 20);
        let (x, y) = find(&buf, "dead code here");
        assert_eq!(hits(&buf, x, y, 14), "..............");
        for y in 3..19 {
            for x in 0..60 {
                assert_eq!(buf[(x, y)], expected[(x, y)], "cell ({x}, {y})");
            }
        }
    }

    #[test]
    fn empty_feed_message_ignores_query_without_terms() {
        let mut app = App::new();
        type_str(&mut app, "]]]");
        assert_eq!(app.feed, Feed::Saved);
        for query in ["w/", "   ", r#"" ""#, "u/ flair:"] {
            press(&mut app, KeyCode::Char('/'));
            type_str(&mut app, query);
            assert!(app.view.is_empty(), "nothing is saved");
            let s = screen(&mut app, 110, 24);
            assert!(s.contains("No saved posts yet"), "{query:?}:\n{s}");
            assert!(!s.contains("couldn't find any results"), "{query:?}");
            press(&mut app, KeyCode::Enter);
            let s = screen(&mut app, 110, 24);
            assert!(s.contains("No saved posts yet"), "kept {query:?}:\n{s}");
            press(&mut app, KeyCode::Esc);
        }

        press(&mut app, KeyCode::Char('/'));
        type_str(&mut app, "w/eng");
        let s = screen(&mut app, 110, 24);
        assert!(
            s.contains("couldn't find any results"),
            "a real filter:\n{s}"
        );
        assert!(!s.contains("No saved posts yet"));
        press(&mut app, KeyCode::Esc);

        // Rising hides the only saved post; `w/` doesn't change the reason.
        let old = app
            .posts
            .iter()
            .position(|p| p.hours_ago >= 24)
            .expect("seed data has posts a day old");
        app.posts[old].saved = true;
        press(&mut app, KeyCode::Char('4'));
        press(&mut app, KeyCode::Char('/'));
        type_str(&mut app, "w/");
        assert!(app.view.is_empty());
        let s = screen(&mut app, 110, 24);
        assert!(s.contains("Nothing here yet"), "{s}");
        assert!(!s.contains("couldn't find any results"));
    }

    /// `one_post` with the comments ann (bob (cat)), dan (eve) and fay, all
    /// scored 5 and 1h old, and 4 more comments than the 6 seeded.
    fn thread_post() -> App {
        let mut app = one_post("Thread title", "Thread body.");
        let c = |author, body| data::c(author, 5, 1, body);
        app.posts[0].comments = vec![
            c("ann", "ann says hi").with(vec![
                c("bob", "bob replies").with(vec![c("cat", "cat replies")]),
            ]),
            c("dan", "dan says hi").with(vec![c("eve", "eve replies")]),
            c("fay", "fay says hi"),
        ];
        app.posts[0].comment_count = 10;
        app
    }

    fn scroll(app: &App) -> u16 {
        let Mode::Post { scroll } = app.mode else {
            panic!("should be in the post view");
        };
        scroll
    }

    fn is_focus_style(buf: &Buffer, x: u16, y: u16) -> bool {
        let cell = &buf[(x, y)];
        cell.fg == ORANGE && cell.bg == HIGHLIGHT_BG && cell.modifier.contains(Modifier::BOLD)
    }

    #[test]
    fn collapsed_comments_show_header_and_reply_count_only() {
        let mut app = thread_post();
        press(&mut app, KeyCode::Enter);
        let s = screen(&mut app, 110, 40);
        for text in ["ann says hi", "cat replies", "eve replies", "fay says hi"] {
            assert!(s.contains(text), "missing {text:?}:\n{s}");
        }
        assert!(!s.contains("[+]") && !s.contains("[–]") && !s.contains("[-]"));

        // Collapse ann, then dan (n skips bob and cat), then fay.
        type_str(&mut app, "n");
        press(&mut app, KeyCode::Enter);
        type_str(&mut app, "n");
        press(&mut app, KeyCode::Enter);
        type_str(&mut app, "n");
        press(&mut app, KeyCode::Enter);
        let buf = buffer(&mut app, 110, 40);
        let s = rows(&buf).join("\n");
        let (x, y) = find(&buf, "[+] u/ann · 1h ago (2 replies)");
        assert_eq!(find(&buf, "[+] u/dan · 1h ago (1 reply)"), (x, y + 2));
        let fay = "[+] u/fay · 1h ago";
        assert_eq!(find(&buf, fay), (x, y + 4));
        let after: String = rows(&buf)[usize::from(y + 4)]
            .chars()
            .skip(usize::from(x) + fay.chars().count())
            .take(3)
            .collect();
        assert_eq!(after, "   ", "no suffix with no replies");
        for row in [y + 1, y + 3, y + 5] {
            assert_eq!(buf[(x, row)].symbol(), "│", "trailing guide row");
        }
        for text in ["says hi", "bob", "cat", "eve", "Reply"] {
            assert!(!s.contains(text), "{text:?} should be hidden:\n{s}");
        }

        // Focus is on fay: its whole header is highlighted, ann's isn't.
        for dx in 0..fay.chars().count() as u16 {
            assert!(is_focus_style(&buf, x + dx, y + 4), "fay header col {dx}");
        }
        assert!(!is_focus_style(&buf, x + 4, y));
        assert_eq!(buf[(x + 4, y)].bg, Color::Reset);
    }

    #[test]
    fn focused_header_and_comment_votes_are_colored() {
        let mut app = thread_post();
        app.posts[0].comments[2].score = 1_243;
        press(&mut app, KeyCode::Enter);
        type_str(&mut app, "na"); // ann up
        type_str(&mut app, "nz"); // bob down
        type_str(&mut app, "nnnna"); // fay up
        assert_eq!(app.posts[0].score, 10, "the post's score is untouched");
        assert_eq!(app.posts[0].vote, Vote::None);
        let buf = buffer(&mut app, 110, 60);

        let votes = find_all(&buf, " ▼   Reply   Share");
        assert_eq!(votes.len(), 6, "one action row per comment");
        // (score text, ▲ color, score color, ▼ color), in display order.
        let expected = [
            ("6", ORANGE, ORANGE, DIM),
            ("4", DIM, PERIWINKLE, PERIWINKLE),
            ("5", DIM, DIM, DIM),
            ("5", DIM, DIM, DIM),
            ("5", DIM, DIM, DIM),
            ("1.2k", ORANGE, ORANGE, DIM),
        ];
        for (&(score_end, y), (score, up, color, down)) in votes.iter().zip(expected) {
            let len = score.chars().count() as u16;
            let x = score_end - len - 2;
            let row: Vec<char> = rows(&buf)[usize::from(y)].chars().collect();
            let text: String = row[usize::from(x)..usize::from(x + 4 + len)]
                .iter()
                .collect();
            assert_eq!(text, format!("▲ {score} ▼"));
            assert_eq!(buf[(x, y)].fg, up, "▲ of {score}");
            assert_eq!(buf[(x + 2, y)].fg, color, "score {score}");
            assert_eq!(buf[(x + 3 + len, y)].fg, down, "▼ of {score}");
        }

        let (x, y) = find(&buf, "u/fay · 1h ago");
        assert!(is_focus_style(&buf, x, y) && is_focus_style(&buf, x + 13, y));
        let (x, y) = find(&buf, "u/bob · 1h ago");
        assert!(!is_focus_style(&buf, x, y));
    }

    #[test]
    fn more_comments_count_ignores_collapse() {
        let mut app = thread_post();
        press(&mut app, KeyCode::Enter);
        let s = screen(&mut app, 110, 50);
        assert!(s.contains("··· 4 more comments"), "{s}");
        type_str(&mut app, "n");
        press(&mut app, KeyCode::Enter);
        let s = screen(&mut app, 110, 50);
        assert!(s.contains("[+] u/ann"), "{s}");
        assert!(s.contains("··· 4 more comments"), "{s}");
    }

    #[test]
    fn collapsing_reclamps_scroll() {
        let mut app = thread_post();
        press(&mut app, KeyCode::Enter);
        // Rendering after every key, like the event loop.
        type_str(&mut app, "n");
        buffer(&mut app, 110, 16);
        type_str(&mut app, "G");
        buffer(&mut app, 110, 16);
        let bottom = scroll(&app);
        press(&mut app, KeyCode::Enter);
        buffer(&mut app, 110, 16);
        assert_eq!(scroll(&app), bottom - 10, "ann lost 10 rows");
        press(&mut app, KeyCode::Char('k'));
        buffer(&mut app, 110, 16);
        assert_eq!(scroll(&app), bottom - 11, "k moves right away");
    }

    #[test]
    fn focus_scrolls_into_view_once() {
        // 16 rows leave 10 for the post, rows 4 to 13; ann starts on row 10
        // of the content, just below.
        let mut app = thread_post();
        press(&mut app, KeyCode::Enter);
        let buf = buffer(&mut app, 110, 16);
        assert!(find_all(&buf, "u/ann").is_empty());

        type_str(&mut app, "n");
        let buf = buffer(&mut app, 110, 16);
        assert_eq!(find(&buf, "u/ann").1, 13, "scrolled just enough");
        assert_eq!(scroll(&app), 1);

        for _ in 0..3 {
            type_str(&mut app, "n");
            buffer(&mut app, 110, 16);
        }
        let buf = buffer(&mut app, 110, 16);
        assert_eq!(find(&buf, "u/dan").1, 13);
        let revealed = scroll(&app);

        type_str(&mut app, "k");
        buffer(&mut app, 110, 16);
        assert_eq!(scroll(&app), revealed - 1, "k moves exactly one line");
        buffer(&mut app, 110, 16);
        assert_eq!(scroll(&app), revealed - 1, "and isn't pulled back");

        // Up: from the bottom, p brings cat's header to the top row.
        type_str(&mut app, "G");
        buffer(&mut app, 110, 16);
        type_str(&mut app, "p");
        let buf = buffer(&mut app, 110, 16);
        assert_eq!(find(&buf, "u/cat").1, 4);
        let at_cat = scroll(&app);

        // dan is already on screen, so focusing it doesn't scroll.
        type_str(&mut app, "n");
        let buf = buffer(&mut app, 110, 16);
        assert_eq!(scroll(&app), at_cat);
        let (x, y) = find(&buf, "u/dan");
        assert!(is_focus_style(&buf, x, y), "dan is focused");
    }

    #[test]
    fn kept_search_highlights_title_but_not_focused_comments() {
        let mut app = one_post("Dead code party", "Body.");
        app.posts[0].comments = vec![
            data::c("dead_eye", 5, 1, "dead code again").with(vec![data::c(
                "x",
                1,
                1,
                "dead reply",
            )]),
        ];
        press(&mut app, KeyCode::Char('/'));
        type_str(&mut app, "dead");
        press(&mut app, KeyCode::Enter);
        press(&mut app, KeyCode::Enter);

        let check = |app: &mut App, header: &str| {
            let buf = buffer(app, 110, 30);
            let (x, y) = find(&buf, "Dead code party");
            assert_eq!(hits(&buf, x, y, 15), "^^^^...........", "{header}");
            let (x, y) = find(&buf, header);
            let n = header.chars().count() as u16;
            assert_eq!(hits(&buf, x, y, n), ".".repeat(usize::from(n)));
            buf
        };
        let buf = check(&mut app, "u/dead_eye");
        let (x, y) = find(&buf, "dead code again");
        assert_eq!(hits(&buf, x, y, 15), "...............");

        type_str(&mut app, "n");
        let buf = check(&mut app, "u/dead_eye");
        let (x, y) = find(&buf, "dead code again");
        assert_eq!(hits(&buf, x, y, 15), "...............", "comment body");
        assert!(is_focus_style(&buf, find(&buf, "u/dead_eye").0, y - 1));

        press(&mut app, KeyCode::Enter);
        check(&mut app, "[+] u/dead_eye · 1h ago (1 reply)");
    }

    #[test]
    fn seed_post_collapses_with_keys_only() {
        let mut app = App::new();
        assert_eq!(
            app.selected_post().expect("seed data is not empty").title,
            "We deleted 40k lines of dead code and the build got 30% faster"
        );
        press(&mut app, KeyCode::Enter);
        let s = screen(&mut app, 110, 60);
        assert!(s.contains("··· 188 more comments"), "{s}");
        assert!(!s.contains("[+]"));

        // n skips the replies of each comment just collapsed.
        for _ in 0..3 {
            press(&mut app, KeyCode::Char('n'));
            press(&mut app, KeyCode::Enter);
        }
        let buf = buffer(&mut app, 110, 60);
        let s = rows(&buf).join("\n");
        let (x, y) = find(&buf, "[+] u/marco_p · 3h ago (1 reply)");
        assert_eq!(
            find(&buf, "[+] u/lin_tran · 2h ago (2 replies)"),
            (x, y + 2)
        );
        let sam = "[+] u/sam_builds · 1h ago";
        assert_eq!(find(&buf, sam), (x, y + 4));
        let after: String = rows(&buf)[usize::from(y + 4)]
            .chars()
            .skip(usize::from(x) + sam.chars().count())
            .take(3)
            .collect();
        assert_eq!(after, "   ", "no suffix without replies");
        assert!(!s.contains("Reply"), "every body is hidden:\n{s}");
        assert!(s.contains("··· 188 more comments"), "{s}");
    }

    /// `one_post` with a thread five levels deep, in display order ann, bob,
    /// cat, dan, eve, fay, gus:
    ///
    /// ```text
    /// ann
    /// │ bob
    /// │ │ cat
    /// │ │ │ dan
    /// │ │ │ │ eve
    /// │ fay
    /// gus
    /// ```
    fn deep_thread() -> App {
        let mut app = one_post(
            "Deep thread",
            "A body long enough to wrap in a narrow post view.",
        );
        let c = |author, body| data::c(author, 5, 1, body);
        app.posts[0].comments = vec![
            c("ann", "Top level, with a body that wraps at small widths.").with(vec![
                c("bob", "Second level.").with(vec![c("cat", "Third level.").with(vec![
                    c("dan", "Fourth level, also long enough to wrap a few times.")
                        .with(vec![c("eve", "Fifth.")]),
                ])]),
                c("fay", "Second level again."),
            ]),
            c("gus", "Last top-level comment."),
        ];
        app.posts[0].comment_count = 100;
        app
    }

    #[test]
    fn tiny_post_view_keeps_focus_on_screen_without_panicking() {
        const ORDER: [&str; 7] = ["ann", "bob", "cat", "dan", "eve", "fay", "gus"];
        for (width, height) in [(40, 12), (30, 8)] {
            let mut app = deep_thread();
            // Presses `code`, then renders, as the event loop does, and checks
            // that `scroll` is within the clamp. After `n` and `p` it also
            // checks that the focused header is on screen; other keys may
            // scroll it away.
            let key = |app: &mut App, code: KeyCode| {
                press(app, code);
                let buf = buffer(app, width, height);
                let size = format!("{width}x{height}");
                assert!(!rows(&buf).join("").contains("GROUPS"), "{size}: no nav");

                let at = scroll(app);
                app.mode = Mode::Post { scroll: u16::MAX };
                buffer(app, width, height);
                let max = scroll(app);
                app.mode = Mode::Post { scroll: at };
                assert!(at <= max, "{size} {code:?}: scroll {at} > {max}");

                let focus = app.thread.focus.clone()?;
                let shown = app.thread.visible(&app.posts[0].comments);
                let author = shown
                    .iter()
                    .find(|s| s.path == focus)
                    .expect("the focus is visible")
                    .comment
                    .author;
                // The post's viewport: below its top border, above its bottom
                // border and the footer.
                let on_screen = find_all(&buf, &format!("u/{author}"))
                    .into_iter()
                    .any(|(x, y)| (4..height - 2).contains(&y) && is_focus_style(&buf, x, y));
                let moved = matches!(code, KeyCode::Char('n' | 'p'));
                assert!(
                    on_screen || !moved,
                    "{size} {code:?}: u/{author} off screen:\n{}",
                    rows(&buf).join("\n")
                );
                Some(author)
            };

            press(&mut app, KeyCode::Enter);
            buffer(&mut app, width, height);
            let walk: Vec<_> = (0..8).map(|_| key(&mut app, KeyCode::Char('n'))).collect();
            assert_eq!(walk[..7], ORDER.map(Some), "{width}x{height}");
            assert_eq!(walk[7], Some("gus"), "n stops at the last comment");
            let back: Vec<_> = (0..7).map(|_| key(&mut app, KeyCode::Char('p'))).collect();
            let mut expected = ORDER.map(Some)[..6].to_vec();
            expected.reverse();
            expected.push(Some("ann"));
            assert_eq!(back, expected, "p walks back and stops at the first");

            // Collapse bob: n skips cat, dan and eve. Then expand it again.
            assert_eq!(key(&mut app, KeyCode::Char('n')), Some("bob"));
            key(&mut app, KeyCode::Enter);
            assert_eq!(key(&mut app, KeyCode::Char('n')), Some("fay"));
            assert_eq!(key(&mut app, KeyCode::Char('p')), Some("bob"));
            key(&mut app, KeyCode::Enter);
            assert_eq!(key(&mut app, KeyCode::Char('n')), Some("cat"));

            // Vote on eve, five levels deep, then scroll around.
            key(&mut app, KeyCode::Char('n'));
            assert_eq!(key(&mut app, KeyCode::Char('n')), Some("eve"));
            key(&mut app, KeyCode::Char('a'));
            let eve = &app.posts[0].comments[0].replies[0].replies[0].replies[0].replies[0];
            assert_eq!((eve.author, eve.score, eve.vote), ("eve", 6, Vote::Up));
            assert_eq!(app.posts[0].score, 10, "the post's score is untouched");
            key(&mut app, KeyCode::Char('g'));
            assert_eq!(key(&mut app, KeyCode::Char('p')), Some("dan"));
            key(&mut app, KeyCode::Char('G'));
            assert_eq!(key(&mut app, KeyCode::Char('p')), Some("cat"));
            key(&mut app, KeyCode::Enter);
            key(&mut app, KeyCode::Char('k'));
            key(&mut app, KeyCode::Esc);
            assert_eq!(
                app.mode,
                Mode::Post {
                    scroll: scroll(&app)
                }
            );
            assert_eq!(app.thread.focus, None);
        }
    }

    fn mouse(app: &mut App, kind: MouseEventKind, (column, row): (u16, u16)) {
        app.on_mouse(MouseEvent {
            kind,
            column,
            row,
            modifiers: KeyModifiers::NONE,
        });
    }

    fn click(app: &mut App, at: (u16, u16)) {
        mouse(app, MouseEventKind::Down(MouseButton::Left), at);
    }

    fn title_of(app: &App, view_index: usize) -> String {
        app.posts[app.view[view_index]]
            .title
            .chars()
            .take(20)
            .collect()
    }

    #[test]
    fn clicking_a_card_after_scrolling_opens_that_post() {
        let mut app = App::new();
        press(&mut app, KeyCode::Char('G'));
        buffer(&mut app, 110, 24);
        let offset = app.offset;
        assert!(offset > 0 && offset < app.selected, "scrolled: {offset}");
        press(&mut app, KeyCode::Char('k'));
        let buf = buffer(&mut app, 110, 24);
        assert_eq!(app.offset, offset);

        // The first card drawn is view[offset], not view[0].
        let title = title_of(&app, offset);
        let (x, y) = find(&buf, &title);
        click(&mut app, (x + 3, y));
        assert_eq!(app.mode, Mode::Post { scroll: 0 });
        assert_eq!(app.selected, offset);
        assert_eq!(app.thread, Default::default());

        // A border cell counts too: the card's left edge, beside its title.
        press(&mut app, KeyCode::Esc);
        let buf = buffer(&mut app, 110, 24);
        let title = title_of(&app, offset + 1);
        let (x, y) = find(&buf, &title);
        let border = (x - 8, y);
        assert_eq!(buf[border].symbol(), "│");
        click(&mut app, border);
        assert_eq!(app.mode, Mode::Post { scroll: 0 });
        assert_eq!(app.selected, offset + 1);
    }

    #[test]
    fn clicking_the_visible_part_of_a_clipped_card_opens_it() {
        let mut app = App::new();
        // At 27 rows the third card shows its top border, meta row and two
        // title rows, then is cut off by the bottom of the screen.
        let buf = buffer(&mut app, 110, 27);
        let s = rows(&buf).join("\n");
        let title = title_of(&app, 2);
        let (x, y) = find(&buf, &title);
        assert_eq!(y, 23, "{s}");
        assert_eq!(find_all(&buf, "Comments").len(), 2, "no action row:\n{s}");
        assert_eq!(buf[(x, 25)].symbol(), "─", "the clipped bottom edge");

        click(&mut app, (x, 25));
        assert_eq!(app.mode, Mode::Post { scroll: 0 });
        assert_eq!(app.selected, 2);

        press(&mut app, KeyCode::Esc);
        app.selected = 0;
        buffer(&mut app, 110, 27);
        click(&mut app, (x + 5, y));
        assert_eq!((app.mode, app.selected), (Mode::Post { scroll: 0 }, 2));

        // At 24 rows only its two border rows are left; they still count.
        press(&mut app, KeyCode::Esc);
        app.selected = 0;
        let buf = buffer(&mut app, 110, 24);
        assert_eq!(buf[(x, 21)].symbol(), "─");
        assert_eq!(buf[(x, 22)].symbol(), "─");
        click(&mut app, (x, 22));
        assert_eq!((app.mode, app.selected), (Mode::Post { scroll: 0 }, 2));
    }

    #[test]
    fn clicking_arrows_votes_and_flips_without_opening_or_resorting() {
        let mut app = App::new();
        let view = app.view.clone();
        let i = app.view[1];
        let base = app.posts[i].score;
        let arrow = |app: &mut App, glyph: &str| {
            let buf = buffer(app, 110, 24);
            let found = find_all(&buf, glyph);
            assert_eq!(found.len(), 2, "two cards with arrows");
            found[1]
        };

        let up = arrow(&mut app, "▲");
        click(&mut app, up);
        assert_eq!(app.selected, 1, "the clicked card is selected");
        assert_eq!(
            (app.posts[i].vote, app.posts[i].score),
            (Vote::Up, base + 1)
        );
        assert_eq!(app.mode, Mode::Feed, "the post isn't opened");

        let down = arrow(&mut app, "▼");
        assert_eq!(down, (up.0, up.1 + 2));
        click(&mut app, down);
        assert_eq!(
            (app.posts[i].vote, app.posts[i].score),
            (Vote::Down, base - 1),
            "flipping is -2"
        );
        let buf = buffer(&mut app, 110, 24);
        assert_eq!(buf[down].fg, PERIWINKLE);
        click(&mut app, down);
        assert_eq!(
            (app.posts[i].vote, app.posts[i].score),
            (Vote::None, base),
            "repeating clears it"
        );
        assert_eq!(app.view, view, "voting never re-sorts");
        assert_eq!(app.mode, Mode::Feed);

        // The blank cells beside an arrow belong to the card.
        buffer(&mut app, 110, 24);
        click(&mut app, (up.0 - 1, up.1));
        assert_eq!(app.mode, Mode::Post { scroll: 0 });
        assert_eq!(app.posts[i].vote, Vote::None);
    }

    #[test]
    fn clicking_save_toggles_it_with_a_toast() {
        let mut app = App::new();
        let i = app.view[1];
        let buf = buffer(&mut app, 110, 24);
        // The last match: the nav's "☆ Saved" and card 0 come first.
        let save = *find_all(&buf, "☆ Save").last().expect("card 1 is drawn");
        assert_eq!(find_all(&buf, "☆ Save").len(), 3);
        click(&mut app, (save.0 + 5, save.1));
        assert!(app.posts[i].saved);
        assert_eq!(app.selected, 1);
        assert_eq!(app.mode, Mode::Feed, "the post isn't opened");
        assert_eq!(app.status, Some("Post saved"));
        let buf = buffer(&mut app, 110, 24);
        assert!(rows(&buf)[23].starts_with(" ✔ Post saved "));

        assert_eq!(find(&buf, "★ Saved"), save);
        click(&mut app, (save.0 + 6, save.1));
        assert!(!app.posts[i].saved);
        assert_eq!(app.status, Some("Post unsaved"));
        assert_eq!(app.mode, Mode::Feed);
    }

    #[test]
    fn clicking_a_sort_tab_is_like_its_digit() {
        let mut app = App::new();
        let buf = buffer(&mut app, 110, 24);
        let (x, y) = find(&buf, "3 Top");
        click(&mut app, (x + 4, y));
        assert_eq!(app.sort, Sort::Top);
        let mut by_key = App::new();
        press(&mut by_key, KeyCode::Char('3'));
        assert_eq!(app.view, by_key.view);

        // On the digit, and on the current tab, which resets the selection.
        press(&mut app, KeyCode::Char('j'));
        buffer(&mut app, 110, 24);
        click(&mut app, (x, y));
        assert_eq!((app.sort, app.selected), (Sort::Top, 0));
        let (x, y) = find(&buf, "4 Rising");
        click(&mut app, (x, y));
        assert_eq!(app.sort, Sort::Rising);

        // The gaps between tabs do nothing.
        buffer(&mut app, 110, 24);
        click(&mut app, (x - 2, y));
        assert_eq!(app.sort, Sort::Rising);
    }

    #[test]
    fn clicking_the_nav_switches_feeds() {
        let mut app = App::new();
        let buf = buffer(&mut app, 110, 24);
        // Anywhere on the entry's row inside the nav.
        let (x, y) = find(&buf, "↗ Popular");
        click(&mut app, (x + 15, y));
        assert_eq!(app.feed, Feed::Popular);

        // A kept search stays.
        press(&mut app, KeyCode::Char('/'));
        type_str(&mut app, "the");
        press(&mut app, KeyCode::Enter);
        buffer(&mut app, 110, 24);
        click(&mut app, find(&buf, "◎ All"));
        assert_eq!(app.feed, Feed::All);
        assert_eq!(app.query, "the");
        let mut by_key = App::new();
        type_str(&mut by_key, "]]/the");
        assert_eq!(app.view, by_key.view);

        // The current feed keeps its view and selection.
        press(&mut app, KeyCode::Char('j'));
        let view = app.view.clone();
        buffer(&mut app, 110, 24);
        click(&mut app, find(&buf, "◎ All"));
        assert_eq!((app.feed, app.selected), (Feed::All, 1));
        assert_eq!(app.view, view);

        // The heading, the blank row and the border do nothing.
        let (gx, gy) = find(&buf, "GROUPS");
        for at in [(gx, gy), (gx + 10, gy), (gx, gy - 1), (0, gy), (gx, 3)] {
            buffer(&mut app, 110, 24);
            click(&mut app, at);
            assert_eq!((app.feed, app.selected), (Feed::All, 1), "{at:?}");
            assert_eq!(app.mode, Mode::Feed);
        }

        buffer(&mut app, 110, 24);
        click(&mut app, find(&buf, "w/Foodies"));
        assert_eq!(app.feed, Feed::Group(5));
        assert_eq!(app.groups[5].name, "Foodies");
        buffer(&mut app, 110, 24);
        click(&mut app, find(&buf, "⌂ Home"));
        assert_eq!(app.feed, Feed::Home);
    }

    #[test]
    fn nav_is_not_clickable_when_not_drawn() {
        let mut app = App::new();
        let wide = buffer(&mut app, 110, 30);
        let popular = find(&wide, "↗ Popular");
        let narrow = buffer(&mut app, 60, 30);
        assert!(find_all(&narrow, "Popular").is_empty());
        let hits = app.hits.as_ref().expect("rendered");
        assert!(
            !hits
                .regions
                .iter()
                .any(|(_, t)| matches!(t, Target::Feed(_))),
            "{hits:?}"
        );
        // Where Popular would be is the tab box's bottom border.
        click(&mut app, popular);
        assert_eq!((app.feed, app.mode), (Feed::Home, Mode::Feed));
    }

    #[test]
    fn clicking_the_search_box_enters_search_mode() {
        let mut app = App::new();
        let buf = buffer(&mut app, 110, 24);
        click(&mut app, find(&buf, "Search Home"));
        assert_eq!(app.mode, Mode::Search);
        type_str(&mut app, "dead");
        press(&mut app, KeyCode::Enter);

        // Anywhere in the box, with a kept search: editing it, like `/`.
        let buf = buffer(&mut app, 110, 24);
        let (x, y) = find(&buf, "(esc to clear)");
        click(&mut app, (x + 30, y));
        assert_eq!(app.mode, Mode::Search);
        assert_eq!(app.query, "dead");
        press(&mut app, KeyCode::Backspace);
        assert_eq!(app.query, "dea");
    }

    #[test]
    fn mouse_does_nothing_in_search_mode() {
        let mut app = App::new();
        let feed = buffer(&mut app, 110, 24);
        press(&mut app, KeyCode::Char('/'));
        type_str(&mut app, "e");
        let buf = buffer(&mut app, 110, 24);
        let view = app.view.clone();
        let title = title_of(&app, 1);
        let targets = [
            find(&buf, &title),
            find_all(&buf, "▲")[0],
            *find_all(&buf, "☆ Save").last().expect("a card is drawn"),
            find(&buf, "3 Top"),
            find(&feed, "↗ Popular"),
            find(&buf, "⌕"),
        ];
        for at in targets {
            for kind in [
                MouseEventKind::Down(MouseButton::Left),
                MouseEventKind::ScrollDown,
                MouseEventKind::ScrollUp,
            ] {
                mouse(&mut app, kind, at);
                assert_eq!(app.mode, Mode::Search, "{kind:?} at {at:?}");
                assert_eq!(app.query, "e");
                assert_eq!((app.view.clone(), app.selected), (view.clone(), 0));
                assert_eq!((app.feed, app.sort), (Feed::Home, Sort::Hot));
                buffer(&mut app, 110, 24);
            }
        }
        assert!(app.posts.iter().all(|p| p.vote == Vote::None && !p.saved));
    }

    #[test]
    fn only_left_presses_and_the_wheel_clear_the_toast() {
        let mut app = App::new();
        press(&mut app, KeyCode::Char('c'));
        let buf = buffer(&mut app, 110, 24);
        let title = title_of(&app, 1);
        let card = find(&buf, &title);
        let save = *find_all(&buf, "☆ Save").last().expect("card 1 is drawn");
        for (kind, at) in [
            (MouseEventKind::Moved, card),
            (MouseEventKind::Up(MouseButton::Left), card),
            (MouseEventKind::Drag(MouseButton::Left), card),
            (MouseEventKind::Down(MouseButton::Right), card),
            (MouseEventKind::Down(MouseButton::Middle), card),
            (MouseEventKind::Down(MouseButton::Right), save),
            (MouseEventKind::Up(MouseButton::Right), save),
        ] {
            mouse(&mut app, kind, at);
            assert_eq!(app.status, Some("Link copied to clipboard!"), "{kind:?}");
            assert_eq!((app.mode, app.selected), (Mode::Feed, 0), "{kind:?}");
            assert!(!app.posts[app.view[1]].saved);
        }

        // A left click on nothing (the logo) clears it and does nothing else.
        click(&mut app, find(&buf, "workit"));
        assert_eq!(app.status, None);
        assert_eq!((app.mode, app.selected), (Mode::Feed, 0));

        press(&mut app, KeyCode::Char('c'));
        buffer(&mut app, 110, 24);
        mouse(&mut app, MouseEventKind::ScrollDown, (100, 1));
        assert_eq!(app.status, None, "the wheel clears it too");
        assert_eq!(app.selected, 1);
    }

    #[test]
    fn wheel_moves_the_feed_selection_and_is_clamped() {
        let mut app = App::new();
        let last = app.view.len() - 1;
        let wheel = |app: &mut App, kind, at| {
            buffer(app, 110, 24);
            mouse(app, kind, at);
            app.selected
        };
        // Wherever the pointer is: a card, the nav, the sidebar, the footer.
        assert_eq!(wheel(&mut app, MouseEventKind::ScrollDown, (30, 8)), 1);
        assert_eq!(wheel(&mut app, MouseEventKind::ScrollDown, (5, 15)), 2);
        assert_eq!(wheel(&mut app, MouseEventKind::ScrollUp, (90, 12)), 1);
        assert_eq!(wheel(&mut app, MouseEventKind::ScrollUp, (40, 23)), 0);
        assert_eq!(wheel(&mut app, MouseEventKind::ScrollUp, (30, 8)), 0);
        for _ in 0..last + 5 {
            wheel(&mut app, MouseEventKind::ScrollDown, (30, 8));
        }
        assert_eq!(app.selected, last);
        assert_eq!(app.mode, Mode::Feed);
        buffer(&mut app, 110, 24);
        assert!(app.offset > 0, "the renderer follows the selection");
    }

    #[test]
    fn wheel_scrolls_the_post_view_three_lines_and_is_clamped() {
        let mut app = thread_post();
        press(&mut app, KeyCode::Enter);
        press(&mut app, KeyCode::Char('G'));
        buffer(&mut app, 110, 16);
        let max = scroll(&app);
        assert!(max > 9, "{max}");
        press(&mut app, KeyCode::Char('g'));
        buffer(&mut app, 110, 16);

        let wheel = |app: &mut App, kind| {
            mouse(app, kind, (40, 8));
            buffer(app, 110, 16);
            scroll(app)
        };
        assert_eq!(wheel(&mut app, MouseEventKind::ScrollDown), 3);
        assert_eq!(wheel(&mut app, MouseEventKind::ScrollDown), 6);
        assert_eq!(wheel(&mut app, MouseEventKind::ScrollUp), 3);
        assert_eq!(wheel(&mut app, MouseEventKind::ScrollUp), 0);
        assert_eq!(wheel(&mut app, MouseEventKind::ScrollUp), 0, "top");
        for _ in 0..20 {
            wheel(&mut app, MouseEventKind::ScrollDown);
        }
        assert_eq!(scroll(&app), max, "bottom");
        assert_eq!(wheel(&mut app, MouseEventKind::ScrollUp), max - 3);
        assert_eq!(app.thread, Default::default(), "no focus, no collapse");
    }

    #[test]
    fn clicking_a_comment_header_focuses_it_without_scrolling() {
        let mut app = thread_post();
        let feed = buffer(&mut app, 110, 16);
        press(&mut app, KeyCode::Enter);
        buffer(&mut app, 110, 16);
        for _ in 0..3 {
            mouse(&mut app, MouseEventKind::ScrollDown, (40, 8));
            buffer(&mut app, 110, 16);
        }
        assert_eq!(scroll(&app), 9);
        let buf = buffer(&mut app, 110, 16);
        let s = rows(&buf).join("\n");

        // Bodies, action rows, guides below the header, the post, the nav,
        // the search box and where the tabs were do nothing.
        let (bx, by) = find(&buf, "bob replies");
        let (_, ry) = find_all(&buf, "Reply")[0];
        for at in [
            (bx, by),
            (bx, ry),
            (bx - 2, by),
            find(&feed, "⌕"),
            find(&feed, "↗ Popular"),
            find(&feed, "3 Top"),
            find(&feed, "Thread title"),
        ] {
            click(&mut app, at);
            assert_eq!(app.thread, Default::default(), "{at:?}:\n{s}");
            assert_eq!(app.mode, Mode::Post { scroll: 9 });
            buffer(&mut app, 110, 16);
        }

        // bob's header: on the name, or anywhere else on its row.
        let (x, y) = find(&buf, "u/bob · 1h ago");
        click(&mut app, (x + 30, y));
        assert_eq!(app.thread.focus, Some(vec![0, 0]));
        assert!(!app.thread.reveal, "a click never asks for a scroll");
        assert_eq!(app.mode, Mode::Post { scroll: 9 });
        let buf = buffer(&mut app, 110, 16);
        assert_eq!(scroll(&app), 9);
        assert!(is_focus_style(&buf, x, y));

        // A header on the last row of the post view, with its body below
        // the edge.
        let (x, y) = find(&buf, "u/cat · 1h ago");
        assert_eq!(y, 13, "the last row of the post view:\n{s}");
        click(&mut app, (x, y));
        assert_eq!(app.thread.focus, Some(vec![0, 0, 0]));
        buffer(&mut app, 110, 16);
        assert_eq!(scroll(&app), 9, "not scrolled to show cat's body");
    }

    #[test]
    fn clicking_the_focused_header_collapses_and_expands_it() {
        let mut app = thread_post();
        press(&mut app, KeyCode::Enter);
        let buf = buffer(&mut app, 110, 40);
        let (x, y) = find(&buf, "u/ann · 1h ago");
        click(&mut app, (x, y));
        assert_eq!(app.thread.focus, Some(vec![0]));
        assert!(
            app.thread.collapsed.is_empty(),
            "the first click only focuses"
        );

        buffer(&mut app, 110, 40);
        click(&mut app, (x + 5, y));
        let buf = buffer(&mut app, 110, 40);
        let header = find(&buf, "[+] u/ann · 1h ago (2 replies)");
        assert_eq!(header, (x, y));
        assert_eq!(app.thread.focus, Some(vec![0]));

        // The `[+]` itself is part of the header.
        click(&mut app, header);
        let buf = buffer(&mut app, 110, 40);
        assert!(app.thread.collapsed.is_empty());
        assert!(find_all(&buf, "[+]").is_empty());
        assert_eq!(find(&buf, "ann says hi").1, y + 1);

        // A collapsed header that isn't focused is focused, not expanded.
        let (dx, dy) = find(&buf, "u/dan · 1h ago");
        click(&mut app, (dx, dy));
        buffer(&mut app, 110, 40);
        click(&mut app, (dx, dy));
        let buf = buffer(&mut app, 110, 40);
        let dan = find(&buf, "[+] u/dan · 1h ago (1 reply)");
        click(&mut app, (x, y));
        assert_eq!(app.thread.focus, Some(vec![0]));
        buffer(&mut app, 110, 40);
        click(&mut app, dan);
        assert_eq!(app.thread.focus, Some(vec![1]));
        assert!(app.thread.collapsed.contains(&vec![1]), "still collapsed");
        buffer(&mut app, 110, 40);
        click(&mut app, dan);
        assert!(app.thread.collapsed.is_empty());
        assert_eq!(app.mode, Mode::Post { scroll: 0 });
    }

    #[test]
    fn mouse_works_in_an_empty_feed() {
        let mut app = App::new();
        type_str(&mut app, "]]]");
        assert_eq!(app.feed, Feed::Saved);
        assert!(app.view.is_empty());
        let buf = buffer(&mut app, 110, 24);
        let (x, y) = find(&buf, "No saved posts yet");
        click(&mut app, (x, y));
        mouse(&mut app, MouseEventKind::ScrollDown, (x, y));
        assert_eq!((app.mode, app.selected), (Mode::Feed, 0));

        click(&mut app, find(&buf, "3 Top"));
        assert_eq!(app.sort, Sort::Top);
        buffer(&mut app, 110, 24);
        click(&mut app, find(&buf, "Search Saved"));
        assert_eq!(app.mode, Mode::Search);
        press(&mut app, KeyCode::Esc);
        buffer(&mut app, 110, 24);
        click(&mut app, find(&buf, "◎ All"));
        assert_eq!(app.feed, Feed::All);
        assert!(!app.view.is_empty());
    }

    /// Every field of `app`, so that "changes nothing" means nothing.
    fn state(app: &App) -> String {
        format!(
            "{:?}",
            (
                (&app.groups, &app.posts, &app.view, app.selected, app.offset),
                (app.density, app.sort, app.feed, app.mode, &app.query),
                (&app.search, app.help),
                (
                    &app.thread,
                    &app.hits,
                    app.status,
                    app.karma,
                    app.should_quit
                ),
                (&app.draft, &app.find, app.match_toast, &app.profile),
            )
        )
    }

    #[test]
    fn mouse_events_the_app_ignores_change_nothing() {
        let kinds = [
            MouseEventKind::Moved,
            MouseEventKind::Down(MouseButton::Left),
            MouseEventKind::Up(MouseButton::Left),
            MouseEventKind::Drag(MouseButton::Left),
            MouseEventKind::Down(MouseButton::Right),
            MouseEventKind::Up(MouseButton::Right),
            MouseEventKind::Drag(MouseButton::Right),
            MouseEventKind::Down(MouseButton::Middle),
            MouseEventKind::ScrollDown,
            MouseEventKind::ScrollUp,
            MouseEventKind::ScrollLeft,
            MouseEventKind::ScrollRight,
        ];
        let counts = |kind: MouseEventKind| {
            matches!(
                kind,
                MouseEventKind::Down(MouseButton::Left)
                    | MouseEventKind::ScrollDown
                    | MouseEventKind::ScrollUp
            )
        };
        // (setup keys, whether the app should handle anything).
        let setups: [(&str, bool); 4] = [("", true), ("/e", false), ("\nn", true), ("", false)];
        for (n, (keys, handles)) in setups.into_iter().enumerate() {
            let mut app = thread_post();
            press(&mut app, KeyCode::Char('c'));
            for ch in keys.chars() {
                press(
                    &mut app,
                    if ch == '\n' {
                        KeyCode::Enter
                    } else {
                        KeyCode::Char(ch)
                    },
                );
            }
            // The last setup is before the first frame.
            let buf = (n < 3).then(|| buffer(&mut app, 110, 24));
            assert_eq!(app.hits.is_some(), n < 3);
            let title = buf.map_or((40, 8), |buf| find(&buf, "Thread"));
            for at in [title, (5, 5), (40, 8), (60, 1), (0, 23)] {
                for kind in kinds {
                    let event = MouseEvent {
                        kind,
                        column: at.0,
                        row: at.1,
                        modifiers: KeyModifiers::NONE,
                    };
                    let expected = handles && counts(kind);
                    assert_eq!(app.handles_mouse(&event), expected, "{n}: {kind:?}");
                    if !expected {
                        let before = state(&app);
                        app.on_mouse(event);
                        assert_eq!(state(&app), before, "{n}: {kind:?} at {at:?}");
                    }
                }
            }
        }
    }

    /// Presses `]` until `feed` is on screen.
    fn go_to(app: &mut App, feed: Feed) {
        for _ in 0..6 + app.groups.len() {
            if app.feed == feed {
                return;
            }
            press(app, KeyCode::Char(']'));
        }
        assert_eq!(app.feed, feed);
    }

    /// The selection and offset are in bounds, and the selected card is on
    /// screen after a render.
    fn assert_scroll_in_bounds(app: &mut App, why: &str) {
        let check = |app: &App, when: &str| {
            assert!(app.offset <= app.selected, "{why} {when}");
            assert!(
                app.view.is_empty() || app.selected < app.view.len(),
                "{why} {when}"
            );
            assert!(app.offset <= app.view.len(), "{why} {when}");
        };
        check(app, "before the render");
        let s = screen(app, 110, 24);
        check(app, "after the render");
        assert!(
            s.contains(&format!(" {} posts ", app.view.len())),
            "{why}:\n{s}"
        );
        if !app.view.is_empty() {
            let title = title_of(app, app.selected);
            assert!(s.contains(&title), "{why}: {title:?} not drawn:\n{s}");
        }
    }

    #[test]
    fn hiding_near_the_bottom_keeps_the_offset_in_bounds() {
        let mut app = App::new();
        go_to(&mut app, Feed::All);
        let total = app.view.len();
        press(&mut app, KeyCode::Char('G'));
        assert_scroll_in_bounds(&mut app, "after G");
        assert!(app.offset > 0, "scrolled");

        // One above the last card, then the last card, render after each key.
        press(&mut app, KeyCode::Char('k'));
        assert_scroll_in_bounds(&mut app, "after k");
        let next = app.view[app.selected + 1];
        press(&mut app, KeyCode::Char('h'));
        assert_eq!(app.view[app.selected], next, "the next card moved up");
        assert_scroll_in_bounds(&mut app, "after hiding the second to last");
        assert_eq!(app.view.len(), total - 1);

        let mut left = total - 1;
        while left > 0 {
            assert_eq!(app.selected, left - 1, "the last card is selected");
            press(&mut app, KeyCode::Char('h'));
            left -= 1;
            assert_eq!(app.view.len(), left);
            assert_scroll_in_bounds(&mut app, &format!("{left} left"));
        }
        let s = screen(&mut app, 110, 24);
        assert!(
            s.contains(" 0 posts ") && s.contains("Nothing here yet"),
            "{s}"
        );
    }

    #[test]
    fn hiding_every_card_of_a_group_feed_counts_down_to_nothing_here_yet() {
        let mut app = App::new();
        go_to(&mut app, Feed::Group(0));
        let mut left = app.view.len();
        assert!(left >= 2, "{left}");
        while left > 0 {
            let s = screen(&mut app, 110, 24);
            assert!(s.contains(&format!(" {left} posts ")), "{s}");
            press(&mut app, KeyCode::Char('h'));
            left -= 1;
            assert_eq!(app.view.len(), left);
        }
        let s = screen(&mut app, 110, 24);
        assert!(s.contains(" 0 posts "), "{s}");
        assert!(s.contains("Nothing here yet"), "{s}");
        assert!(s.contains("Post hidden"), "{s}");
    }

    /// The right sidebar's text, at 140 columns.
    fn sidebar(app: &mut App) -> String {
        rows(&buffer(app, 140, 40))
            .iter()
            .map(|row| row.chars().skip(140 - 32).collect::<String>())
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn hidden_posts_leave_trending_today() {
        let mut app = App::new();
        go_to(&mut app, Feed::All);
        let mut by_comments: Vec<usize> = (0..app.posts.len()).collect();
        by_comments.sort_by_key(|&i| std::cmp::Reverse(app.posts[i].comment_count));
        let titles: Vec<String> = app.posts.iter().map(|p| truncate(&p.title, 28)).collect();
        let shown = |i: usize| titles[i].clone();
        let [top, .., fifth] = by_comments[..5] else {
            panic!("seed has 5 posts");
        };
        let (top_title, fifth_title) = (shown(top), shown(fifth));

        let s = sidebar(&mut app);
        assert!(s.contains("Trending today"), "{s}");
        assert!(s.contains(&top_title), "{s}");
        assert!(!s.contains(&fifth_title), "{s}");

        app.selected = app.view.iter().position(|&i| i == top).expect("in All");
        press(&mut app, KeyCode::Char('h'));
        assert!(app.posts[top].hidden);
        let s = sidebar(&mut app);
        assert!(!s.contains(&top_title), "the hidden post is gone:\n{s}");
        assert!(
            s.contains(&fifth_title),
            "the next one takes its place:\n{s}"
        );
        for &i in &by_comments[1..4] {
            assert!(s.contains(&shown(i)), "{s}");
        }
    }

    #[test]
    fn saved_says_no_saved_posts_only_when_nothing_is_saved() {
        let mut app = App::new();
        go_to(&mut app, Feed::Saved);
        let s = screen(&mut app, 110, 24);
        assert!(s.contains("No saved posts yet"), "{s}");

        // Save the first Home post, then hide it: Saved is empty, not unused.
        go_to(&mut app, Feed::Home);
        type_str(&mut app, "sh");
        go_to(&mut app, Feed::Saved);
        assert!(app.view.is_empty());
        let s = screen(&mut app, 110, 24);
        assert!(s.contains("Nothing here yet"), "{s}");
        assert!(!s.contains("No saved posts yet"), "{s}");
        assert!(s.contains(" 0 posts "), "{s}");
    }

    #[test]
    fn hidden_empty_messages() {
        let mut app = App::new();
        go_to(&mut app, Feed::Hidden);
        let s = screen(&mut app, 110, 24);
        assert!(s.contains("No hidden posts"), "{s}");
        assert!(s.contains("Press h on any post to hide it"), "{s}");
        assert!(!s.contains("Nothing here yet"), "{s}");

        // Hide a post a day old, then let Rising or a search filter it out.
        go_to(&mut app, Feed::All);
        app.selected = app
            .view
            .iter()
            .position(|&i| app.posts[i].hours_ago >= 24)
            .expect("seed data has posts a day old");
        press(&mut app, KeyCode::Char('h'));
        go_to(&mut app, Feed::Hidden);
        assert_eq!(app.view.len(), 1);
        press(&mut app, KeyCode::Char('4'));
        assert!(app.view.is_empty());
        let s = screen(&mut app, 110, 24);
        assert!(s.contains("Nothing here yet"), "Rising:\n{s}");
        assert!(!s.contains("No hidden posts"), "{s}");

        press(&mut app, KeyCode::Char('1'));
        press(&mut app, KeyCode::Char('/'));
        type_str(&mut app, "zzzz");
        let s = screen(&mut app, 110, 24);
        assert!(s.contains("couldn't find any results"), "search:\n{s}");
        assert!(!s.contains("No hidden posts"), "{s}");
        press(&mut app, KeyCode::Enter);
        let s = screen(&mut app, 110, 24);
        assert!(s.contains("couldn't find any results"), "kept:\n{s}");
    }

    #[test]
    fn nav_shows_hidden_after_saved_and_a_click_opens_it() {
        let mut app = App::new();
        press(&mut app, KeyCode::Char('/'));
        type_str(&mut app, "w/");
        press(&mut app, KeyCode::Enter);
        let buf = buffer(&mut app, 110, 24);
        let (sx, sy) = find(&buf, "☆ Saved");
        let (hx, hy) = find(&buf, "⊘ Hidden");
        assert_eq!((hx, hy), (sx, sy + 1), "right below Saved");

        click(&mut app, (hx + 12, hy));
        assert_eq!(app.feed, Feed::Hidden);
        assert_eq!(app.query, "w/", "a kept search stays");
        let buf = buffer(&mut app, 110, 24);
        let s = rows(&buf).join("\n");
        for needle in [
            "╭ Hidden ",
            "Your personal workit",
            "Create Post",
            "No hidden posts",
        ] {
            assert!(s.contains(needle), "missing {needle:?} in:\n{s}");
        }
        assert_eq!(buf[(hx, hy)].fg, ORANGE, "the active entry");

        click(&mut app, (sx, sy));
        assert_eq!(app.feed, Feed::Saved);
    }

    #[test]
    fn a_click_after_hiding_hits_the_card_drawn_there() {
        let mut app = App::new();
        buffer(&mut app, 110, 24);
        let gone = app.view[0];
        let next = app.view[1];
        let score = app.posts[next].score;
        press(&mut app, KeyCode::Char('h'));
        let buf = buffer(&mut app, 110, 24);
        let (x, y) = find(&buf, &title_of(&app, 0));
        assert_eq!(app.view[0], next);

        // The ▲ of the first card drawn: two rows above the score, left of it.
        let (_, arrow_y) = find(&buf, "▲");
        let arrow_x = (0..110)
            .find(|&x| buf[(x, arrow_y)].symbol() == "▲")
            .expect("drawn");
        click(&mut app, (arrow_x, arrow_y));
        assert_eq!(app.posts[next].score, score + 1, "voted on the new card");
        assert_eq!(app.posts[gone].vote, Vote::None, "not the hidden one");

        buffer(&mut app, 110, 24);
        click(&mut app, (x, y));
        assert_eq!(app.mode, Mode::Post { scroll: 0 });
        assert_eq!(app.view[app.selected], next, "opened the card drawn there");
    }

    /// The seed app in the Compact view, toast cleared.
    fn compact_app() -> App {
        let mut app = App::new();
        press(&mut app, KeyCode::Char('v'));
        assert_eq!(app.density, Density::Compact);
        app.status = None;
        app
    }

    /// The text of a compact row's line for `post` at `width`.
    fn row_text(app: &App, post: &Post, width: usize) -> String {
        compact_row(app, post, false, width)
            .0
            .spans
            .iter()
            .map(|s| s.content.as_ref())
            .collect()
    }

    /// The x of the first `glyph` at or right of `from` on row `y`.
    fn glyph_x(buf: &Buffer, glyph: &str, from: u16, y: u16) -> u16 {
        (from..buf.area.width)
            .find(|&x| buf[(x, y)].symbol() == glyph)
            .unwrap_or_else(|| panic!("no {glyph} on row {y}:\n{}", rows(buf).join("\n")))
    }

    #[test]
    fn compact_row_exact_text_with_save_and_vote_colors() {
        let mut app = compact_app();
        // The first Home post upvoted and saved, the second downvoted.
        type_str(&mut app, "sajzk");
        app.status = None;
        let buf = buffer(&mut app, 140, 30);
        let main: Vec<String> = rows(&buf)
            .iter()
            .map(|r| r.chars().skip(22).take(86).collect())
            .collect();
        assert_eq!(
            main[6],
            " ▲  1.2k ▼ ★ We deleted 40k lines of dead code and t…  w/Engineering · 3h ago · ▤ 194 "
        );
        assert_eq!(
            main[7],
            " ▲   855 ▼ ☆ PSA: the espresso machine on floor 3 is …  w/OfficeLife · 1h ago · ▤ 100 "
        );

        // Upvoted and saved: ▲, score and ★ orange. Downvoted: ▼ and score
        // periwinkle. The other arrow dim, the meta dim.
        let (up, score, down, star) = (23, 26, 31, 33);
        assert_eq!(buf[(up, 6)].fg, ORANGE);
        assert_eq!(buf[(score, 6)].fg, ORANGE);
        assert_eq!(buf[(down, 6)].fg, DIM);
        assert_eq!((buf[(star, 6)].symbol(), buf[(star, 6)].fg), ("★", ORANGE));
        assert_eq!(buf[(up, 7)].fg, DIM);
        assert_eq!(buf[(score, 7)].fg, PERIWINKLE);
        assert_eq!(buf[(down, 7)].fg, PERIWINKLE);
        assert_eq!((buf[(star, 7)].symbol(), buf[(star, 7)].fg), ("☆", DIM));
        assert_eq!(buf[(23, 8)].fg, DIM, "no vote: dim arrows");
        assert_eq!(
            buf[(26, 8)].fg,
            Color::White,
            "and a white score, as on cards"
        );
        let meta = find(&buf, "w/OfficeLife · 1h ago");
        assert_eq!(
            (buf[meta].fg, buf[meta].modifier.contains(Modifier::BOLD)),
            (DIM, false)
        );

        // The selected row: orange bold title on HIGHLIGHT_BG, the whole row
        // wide. The others: white bold title, no background.
        assert_eq!(app.selected, 0);
        for x in 22..108 {
            assert_eq!(buf[(x, 6)].bg, HIGHLIGHT_BG, "selected row, x {x}");
            assert_eq!(buf[(x, 7)].bg, Color::Reset, "unselected row, x {x}");
        }
        let title = (35, 6);
        assert_eq!(buf[title].fg, ORANGE);
        assert!(buf[title].modifier.contains(Modifier::BOLD));
        assert_eq!(buf[(35, 7)].fg, Color::White);
        assert!(buf[(35, 7)].modifier.contains(Modifier::BOLD));
    }

    #[test]
    fn compact_meta_shortens_in_order_and_rows_never_overflow() {
        let app = App::new();
        let post = &app.posts[app.view[0]];
        assert_eq!(post.title.chars().count(), 62);
        let stage = |w: usize| {
            let text = row_text(&app, post, w);
            if text.contains("w/Engineering · 3h ago · ▤ 194") {
                0
            } else if text.contains("3h ago · ▤ 194") {
                1
            } else if text.contains("3h ago") {
                2
            } else {
                3
            }
        };
        // 13 columns before the title, 2 between it and the meta, 1 after.
        // The full meta is 30 wide, without the group 14, the age alone 6.
        assert_eq!((stage(66), stage(65)), (0, 1), "the group goes first");
        assert_eq!((stage(50), stage(49)), (1, 2), "then the comment count");
        assert_eq!((stage(42), stage(41)), (2, 3), "then the whole meta");
        let mut last = 0;
        for w in (1..=120).rev() {
            assert!(stage(w) >= last, "the meta came back at {w}");
            last = stage(w);
        }
        assert_eq!(
            row_text(&app, post, 65),
            " ▲  1.2k ▼ ☆ We deleted 40k lines of dead code …  3h ago · ▤ 194"
        );
        // The title keeps 20 columns as long as it can, then is cut.
        let title_room = |w: usize| row_text(&app, post, w).chars().count() - 13;
        assert_eq!(title_room(41), 27, "all but the blank column at the end");
        assert_eq!(title_room(34), 20);
        assert_eq!(row_text(&app, post, 33), " ▲  1.2k ▼ ☆ We deleted 40k lin…");
        assert_eq!(row_text(&app, post, 15), " ▲  1.2k ▼ ☆ …");
        assert_eq!(row_text(&app, post, 14), " ▲  1.2k ▼ ☆ ", "no room, no …");
        assert_eq!(row_text(&app, post, 5), " ▲  1");
        assert_eq!(row_text(&app, post, 1), " ");

        for w in 1..=120 {
            for (i, post) in app.posts.iter().enumerate() {
                for selected in [false, true] {
                    let width = compact_row(&app, post, selected, w).0.width();
                    assert!(width <= w, "post {i} is {width} wide at {w}");
                }
            }
        }
    }

    #[test]
    fn compact_rows_draw_inside_their_area_at_every_width() {
        let mut app = compact_app();
        type_str(&mut app, "sa");
        for width in 1..=120u16 {
            let buf = buffer(&mut app, width, 24);
            let hits = app.hits.clone().expect("rendered");
            let rows = hits
                .regions
                .iter()
                .filter(|(_, t)| matches!(t, Target::Card(_)))
                .collect::<Vec<_>>();
            for (rect, target) in &hits.regions {
                if let Target::Vote(i, _) | Target::Save(i) = target {
                    let (row, _) = rows
                        .iter()
                        .find(|(_, t)| *t == Target::Card(*i))
                        .expect("a row for every arrow and star");
                    assert_eq!(rect.intersection(*row), *rect, "{width}: {target:?}");
                    assert_eq!((rect.width, rect.height), (1, 1));
                    let glyph = buf[(rect.x, rect.y)].symbol();
                    assert!(["▲", "▼", "☆", "★"].contains(&glyph), "{width}: {glyph:?}");
                }
            }
            // Past the right edge of the main column is the sidebar or nothing.
            for (row, _) in rows {
                assert!(row.right() <= width, "{width}: {row:?}");
                assert_eq!(row.height, 1);
            }
        }
    }

    #[test]
    fn compact_arrows_line_up_for_any_score_width() {
        let mut app = compact_app();
        let post = |score, title: &'static str| Post {
            group: 0,
            author: "dana_k",
            title: title.into(),
            score,
            hours_ago: 1,
            ..Default::default()
        };
        app.posts = vec![
            post(7, "seven"),
            post(845, "eight four five"),
            post(1_243, "one point two k"),
            post(-12, "negative"),
        ];
        press(&mut app, KeyCode::Char('3'));
        app.status = None;
        let buf = buffer(&mut app, 110, 24);
        let ys: Vec<u16> = ["seven", "eight four five", "one point two k", "negative"]
            .iter()
            .map(|t| find(&buf, t).1)
            .collect();
        let columns = |glyph| {
            ys.iter()
                .map(|&y| glyph_x(&buf, glyph, 22, y))
                .collect::<Vec<_>>()
        };
        let up = columns("▲");
        let down = columns("▼");
        let star = columns("☆");
        assert!(up.iter().all(|&x| x == up[0]), "{up:?}");
        assert!(down.iter().all(|&x| x == down[0]), "{down:?}");
        assert!(star.iter().all(|&x| x == star[0]), "{star:?}");
        let titles: Vec<u16> = ["seven", "eight four five", "one point two k", "negative"]
            .iter()
            .map(|t| find(&buf, t).0)
            .collect();
        assert!(titles.iter().all(|&x| x == titles[0]), "{titles:?}");
        let clusters = ["▲     7 ▼ ☆", "▲   845 ▼ ☆", "▲  1.2k ▼ ☆", "▲   -12 ▼ ☆"];
        for (&y, cluster) in ys.iter().zip(clusters) {
            let row: String = rows(&buf)[usize::from(y)]
                .chars()
                .skip(23)
                .take(11)
                .collect();
            assert_eq!(row, cluster);
        }

        // Every seed score, voted up or down, fits the column.
        for p in data::posts() {
            for score in [p.score - 1, p.score, p.score + 1] {
                assert!(compact(i64::from(score)).chars().count() <= SCORE_WIDTH);
            }
        }
    }

    #[test]
    fn compact_title_highlights_including_a_match_cut_by_the_ellipsis() {
        // 60 columns, no nav: "1h ago · ▤ 0" leaves the title 32 columns,
        // "aaaa bbbb cccc dddd eeee ffff g…", so gggg is cut after its g.
        let mut app = one_post("aaaa bbbb cccc dddd eeee ffff gggg hhhh", "");
        press(&mut app, KeyCode::Char('v'));
        let plain = buffer(&mut app, 60, 20);
        press(&mut app, KeyCode::Char('/'));
        type_str(&mut app, "BBBB gggg");
        assert_eq!(app.view, [0]);
        let buf = buffer(&mut app, 60, 20);
        let (x, y) = find(&buf, "aaaa bbbb cccc dddd eeee ffff g…");
        assert_eq!(x, 13);
        let expected = format!("{}^^^^{}^.", ".".repeat(5), ".".repeat(21));
        assert_eq!(hits(&buf, x, y, 32), expected, "the … is never marked");
        assert_eq!(
            (buf[(x + 31, y)].fg, buf[(x + 31, y)].bg),
            (ORANGE, HIGHLIGHT_BG),
            "the … keeps the selected title style"
        );
        for dx in 0..32 {
            assert!(buf[(x + dx, y)].modifier.contains(Modifier::BOLD), "{dx}");
        }
        let (mx, my) = find(&buf, "1h ago · ▤ 0");
        assert_eq!(hits(&buf, mx, my, 12), "............", "the meta isn't");
        assert_eq!(rows(&buf)[usize::from(y)], rows(&plain)[usize::from(y)]);

        // Every occurrence, in the original case, overlapping terms merged
        // into one run, in a kept search too.
        let mut app = one_post("Old HUGE post about huge things", "");
        type_str(&mut app, "v/huge \"ge p\"");
        let buf = buffer(&mut app, 60, 20);
        let (x, y) = find(&buf, "Old HUGE post about huge things");
        assert_eq!(hits(&buf, x, y, 31), "....^^^^^^..........^^^^.......");
        press(&mut app, KeyCode::Enter);
        let kept = buffer(&mut app, 60, 20);
        assert_eq!(hits(&kept, x, y, 31), "....^^^^^^..........^^^^.......");
    }

    #[test]
    fn compact_rows_with_filters_alone_render_like_no_query() {
        let mut app = compact_app();
        type_str(&mut app, "]]]]]");
        assert_eq!(app.feed, Feed::Group(0));
        app.status = None;
        let plain = buffer(&mut app, 110, 24);
        press(&mut app, KeyCode::Char('/'));
        type_str(&mut app, "W/eng u/ \" \"");
        press(&mut app, KeyCode::Enter);
        let filtered = buffer(&mut app, 110, 24);
        for y in 3..23 {
            for x in 0..110 {
                assert_eq!(plain[(x, y)], filtered[(x, y)], "cell ({x}, {y})");
            }
        }
    }

    /// The posts drawn in the main column: one `▲` each, in cards or rows.
    fn posts_drawn(buf: &Buffer) -> usize {
        find_all(buf, "▲").len()
    }

    /// The selected post's row in the Compact view is on screen and drawn in
    /// the selected style.
    fn assert_selected_row_on_screen(app: &mut App, why: &str) {
        let buf = buffer(app, 110, 24);
        assert!(app.offset <= app.selected, "{why}");
        assert!(app.selected - app.offset < 17, "{why}: 17 rows fit");
        let (x, y) = find(&buf, &title_of(app, app.selected));
        assert_eq!(y, 6 + (app.selected - app.offset) as u16, "{why}");
        assert_eq!(
            (buf[(x, y)].fg, buf[(x, y)].bg),
            (ORANGE, HIGHLIGHT_BG),
            "{why}"
        );
    }

    #[test]
    fn compact_view_shows_many_more_posts_and_keeps_the_selection_on_screen() {
        let mut app = App::new();
        let cards = posts_drawn(&buffer(&mut app, 110, 24));
        press(&mut app, KeyCode::Char('v'));
        let buf = buffer(&mut app, 110, 24);
        let compact = posts_drawn(&buf);
        assert_eq!((cards, compact), (2, 17), "{}", rows(&buf).join("\n"));
        assert_eq!(app.view.len(), 19);

        press(&mut app, KeyCode::Char('G'));
        assert_selected_row_on_screen(&mut app, "after G");
        assert_eq!(app.offset, 2, "advanced just far enough");
        press(&mut app, KeyCode::Char('k'));
        assert_selected_row_on_screen(&mut app, "after k");
        assert_eq!(app.offset, 2, "no scroll needed");
        press(&mut app, KeyCode::Char('g'));
        assert_selected_row_on_screen(&mut app, "after g");
        assert_eq!(app.offset, 0);
        for (n, selected) in [5, 10, 15, 18].into_iter().enumerate() {
            press(&mut app, KeyCode::PageDown);
            assert_eq!(app.selected, selected, "PgDn moves 5 posts");
            assert_selected_row_on_screen(&mut app, &format!("PgDn {n}"));
        }
        press(&mut app, KeyCode::PageUp);
        assert_eq!(app.selected, 13);
        assert_selected_row_on_screen(&mut app, "PgUp");
        for _ in 0..13 {
            press(&mut app, KeyCode::Char('k'));
            assert_selected_row_on_screen(&mut app, "walking up with k");
        }
        assert_eq!(app.offset, 0);
    }

    #[test]
    fn switching_to_cards_with_the_last_post_selected_shows_that_card_whole() {
        let mut app = compact_app();
        press(&mut app, KeyCode::Char('G'));
        buffer(&mut app, 110, 24);
        let compact_offset = app.offset;
        let last = app.selected;
        press(&mut app, KeyCode::Char('v'));
        assert_eq!(app.status, Some("Card view"));
        assert_eq!(
            (app.selected, app.offset),
            (last, compact_offset),
            "left to the renderer"
        );

        // The first frame in the Card view scrolls the card fully on screen.
        let buf = buffer(&mut app, 110, 24);
        let s = rows(&buf).join("\n");
        // 56 columns for the feed, 17 rows below the tab box.
        let heights: u16 = app.view[app.offset..=last]
            .iter()
            .map(|&i| card_height(&app.posts[i], 56 - usize::from(VOTE_WIDTH) - 4))
            .sum();
        assert!(heights <= 17, "{heights}:\n{s}");
        assert!(app.offset > compact_offset, "scrolled further:\n{s}");
        let post = &app.posts[app.view[last]];
        assert!(s.contains(&title_of(&app, last)), "{s}");
        let comments = format!("▤ {} Comments", compact(i64::from(post.comment_count)));
        let (_, y) = find(&buf, &comments);
        assert_eq!(buf[(23, y + 1)].symbol(), "─", "its bottom border:\n{s}");
        assert!(y < 22, "inside the feed, which ends at row 22:\n{s}");
    }

    #[test]
    fn clicking_compact_rows_opens_votes_and_saves() {
        let mut app = compact_app();
        type_str(&mut app, "]]");
        assert_eq!(app.feed, Feed::All);
        press(&mut app, KeyCode::Char('G'));
        buffer(&mut app, 110, 24);
        let offset = app.offset;
        assert!(offset > 0, "scrolled: {offset}");
        press(&mut app, KeyCode::Char('k'));
        let buf = buffer(&mut app, 110, 24);
        assert_eq!(app.offset, offset);

        // The first row drawn is view[offset], not view[0].
        let (x, y) = find(&buf, &title_of(&app, offset));
        click(&mut app, (x + 3, y));
        assert_eq!(app.mode, Mode::Post { scroll: 0 });
        assert_eq!(app.selected, offset);
        assert_eq!(app.thread, Default::default());
        press(&mut app, KeyCode::Esc);
        assert_eq!((app.density, app.selected), (Density::Compact, offset));

        // The meta and the blank cells count as the row.
        let buf = buffer(&mut app, 110, 24);
        let (_, y) = find(&buf, &title_of(&app, offset + 2));
        click(&mut app, (75, y));
        assert_eq!(
            (app.mode, app.selected),
            (Mode::Post { scroll: 0 }, offset + 2)
        );
        press(&mut app, KeyCode::Esc);

        // ▲ and ▼ select the row and vote, without opening or re-sorting.
        let view = app.view.clone();
        let buf = buffer(&mut app, 110, 24);
        let (_, y) = find(&buf, &title_of(&app, offset + 1));
        let i = app.view[offset + 1];
        let base = app.posts[i].score;
        let up = (glyph_x(&buf, "▲", 22, y), y);
        click(&mut app, up);
        assert_eq!(app.selected, offset + 1);
        assert_eq!(
            (app.posts[i].vote, app.posts[i].score),
            (Vote::Up, base + 1)
        );
        assert_eq!(app.mode, Mode::Feed, "not opened");
        let buf = buffer(&mut app, 110, 24);
        assert_eq!(buf[up].fg, ORANGE);
        let down = (glyph_x(&buf, "▼", 22, y), y);
        assert_eq!(down.0, up.0 + 8);
        click(&mut app, down);
        assert_eq!(
            (app.posts[i].vote, app.posts[i].score),
            (Vote::Down, base - 1)
        );
        assert_eq!(app.view, view, "voting never re-sorts");

        // ☆ selects the row and saves it, ★ unsaves.
        let buf = buffer(&mut app, 110, 24);
        let (_, y) = find(&buf, &title_of(&app, offset));
        let j = app.view[offset];
        let star = (glyph_x(&buf, "☆", 22, y), y);
        click(&mut app, star);
        assert!(app.posts[j].saved);
        assert_eq!((app.selected, app.mode), (offset, Mode::Feed));
        assert_eq!(app.status, Some("Post saved"));
        let buf = buffer(&mut app, 110, 24);
        assert_eq!(buf[star].symbol(), "★");
        click(&mut app, star);
        assert!(!app.posts[j].saved);
        assert_eq!(app.status, Some("Post unsaved"));

        // The blank cell between ▲ and the score opens the row.
        buffer(&mut app, 110, 24);
        click(&mut app, (up.0 + 1, up.1));
        assert_eq!(
            (app.mode, app.selected),
            (Mode::Post { scroll: 0 }, offset + 1)
        );
    }

    #[test]
    fn after_a_toggle_a_click_hits_what_the_new_view_draws() {
        let mut app = App::new();
        let cards = buffer(&mut app, 110, 24);
        // The second card's ▲ is on a row that a compact row covers.
        let up = find_all(&cards, "▲")[1];
        press(&mut app, KeyCode::Char('v'));
        let buf = buffer(&mut app, 110, 24);
        assert_ne!(buf[up].symbol(), "▲");
        let row = (usize::from(up.1) - 6) + app.offset;
        click(&mut app, up);
        assert_eq!((app.mode, app.selected), (Mode::Post { scroll: 0 }, row));
        assert!(
            app.posts.iter().all(|p| p.vote == Vote::None),
            "no card vote"
        );

        // And back: a compact row's ☆ cell is inside a card again.
        press(&mut app, KeyCode::Esc);
        let buf = buffer(&mut app, 110, 24);
        let star = (glyph_x(&buf, "☆", 22, 9), 9);
        press(&mut app, KeyCode::Char('v'));
        buffer(&mut app, 110, 24);
        click(&mut app, star);
        assert!(app.posts.iter().all(|p| !p.saved), "no compact save");
        assert_eq!(app.mode, Mode::Post { scroll: 0 }, "opened the card there");
    }

    #[test]
    fn wheel_moves_the_selection_in_compact_view() {
        let mut app = compact_app();
        buffer(&mut app, 110, 24);
        mouse(&mut app, MouseEventKind::ScrollDown, (40, 10));
        mouse(&mut app, MouseEventKind::ScrollDown, (40, 10));
        mouse(&mut app, MouseEventKind::ScrollUp, (5, 10));
        assert_eq!((app.selected, app.mode), (1, Mode::Feed));
        for _ in 0..30 {
            mouse(&mut app, MouseEventKind::ScrollDown, (40, 10));
        }
        assert_eq!(app.selected, app.view.len() - 1);
        assert_selected_row_on_screen(&mut app, "after the wheel");
    }

    fn density_regions(app: &App) -> usize {
        let hits = app.hits.as_ref().expect("rendered");
        hits.regions
            .iter()
            .filter(|(_, t)| *t == Target::Density)
            .count()
    }

    #[test]
    fn view_switch_label_is_drawn_and_clickable_where_it_fits() {
        let mut app = App::new();
        let buf = buffer(&mut app, 110, 24);
        let (x, y) = find(&buf, "▦ Card");
        assert_eq!((x, y), (70, 4), "right-aligned, a blank before the border");
        assert_eq!(buf[(76, 4)].symbol(), " ");
        assert_eq!(buf[(77, 4)].symbol(), "│");
        assert_eq!(density_regions(&app), 1);
        click(&mut app, (x + 3, y));
        assert_eq!(
            (app.density, app.status),
            (Density::Compact, Some("Compact view"))
        );
        let buf = buffer(&mut app, 110, 24);
        let (x, y) = find(&buf, "≡ Compact");
        assert_eq!((x, y), (67, 4));
        assert!(find_all(&buf, "▦").is_empty());
        click(&mut app, (x, y));
        assert_eq!(
            (app.density, app.status),
            (Density::Card, Some("Card view"))
        );
        assert_eq!(app.mode, Mode::Feed);

        // At 46 columns (no nav) "≡ Compact" just fits, one blank after
        // "Rising"; at 45 it would touch it, so it isn't drawn or clickable.
        press(&mut app, KeyCode::Char('v'));
        let buf = buffer(&mut app, 46, 24);
        assert_eq!(
            rows(&buf)[4],
            "│ 1 Hot   2 New   3 Top   4 Rising ≡ Compact │"
        );
        assert_eq!(density_regions(&app), 1);
        let buf = buffer(&mut app, 45, 24);
        assert_eq!(
            rows(&buf)[4],
            "│ 1 Hot   2 New   3 Top   4 Rising          │"
        );
        assert_eq!(density_regions(&app), 0);
        click(&mut app, (36, 4));
        click(&mut app, (43, 4));
        assert_eq!((app.density, app.mode), (Density::Compact, Mode::Feed));
        // "▦ Card" is shorter: it still fits at 43 but not at 42.
        press(&mut app, KeyCode::Char('v'));
        let buf = buffer(&mut app, 43, 24);
        assert_eq!(rows(&buf)[4], "│ 1 Hot   2 New   3 Top   4 Rising ▦ Card │");
        let buf = buffer(&mut app, 42, 24);
        assert!(find_all(&buf, "▦").is_empty(), "{}", rows(&buf)[4]);
        assert_eq!(density_regions(&app), 0);
        click(&mut app, (36, 4));
        assert_eq!(app.density, Density::Card);
        for width in 1..=120 {
            buffer(&mut app, width, 24);
            assert!(density_regions(&app) <= 1);
        }
    }

    #[test]
    fn view_switch_does_nothing_in_the_post_view() {
        let mut app = App::new();
        let buf = buffer(&mut app, 110, 24);
        let (x, y) = find(&buf, "▦ Card");
        press(&mut app, KeyCode::Enter);
        let post = buffer(&mut app, 110, 24);
        assert!(find_all(&post, "▦").is_empty());
        assert_eq!(density_regions(&app), 0);
        click(&mut app, (x, y));
        click(&mut app, (x + 4, y));
        assert_eq!((app.density, app.status), (Density::Card, None));
        assert_eq!(app.mode, Mode::Post { scroll: 0 });
    }

    #[test]
    fn view_switch_glyphs_are_one_cell_and_used_nowhere_else() {
        for density in [Density::Card, Density::Compact] {
            let label = density_label(density);
            assert_eq!(
                label.width(),
                label.to_string().chars().count(),
                "{density:?}"
            );
            let glyph = label.to_string().chars().next().expect("a glyph");
            assert_eq!(Span::raw(glyph.to_string()).width(), 1, "{glyph}");
        }
        // Every screen: Card and Compact feeds, the post view, a sidebar.
        let mut app = App::new();
        app.posts[0].saved = true;
        let card = rows(&buffer(&mut app, 140, 40)).join("\n");
        assert_eq!(
            (card.matches('▦').count(), card.matches('≡').count()),
            (1, 0)
        );
        press(&mut app, KeyCode::Char('v'));
        let compact = rows(&buffer(&mut app, 140, 40)).join("\n");
        assert_eq!(
            (compact.matches('▦').count(), compact.matches('≡').count()),
            (0, 1)
        );
        press(&mut app, KeyCode::Enter);
        let post = rows(&buffer(&mut app, 140, 60)).join("\n");
        assert!(!post.contains('▦') && !post.contains('≡'));
    }

    #[test]
    fn hiding_in_compact_view_removes_exactly_that_row() {
        let mut app = compact_app();
        go_to(&mut app, Feed::All);
        press(&mut app, KeyCode::Char('j'));
        let before: Vec<String> = (0..app.view.len()).map(|i| title_of(&app, i)).collect();
        let buf = buffer(&mut app, 110, 24);
        let (_, y) = find(&buf, &before[1]);
        assert_eq!(y, 7);
        press(&mut app, KeyCode::Char('h'));
        let buf = buffer(&mut app, 110, 24);
        let s = rows(&buf).join("\n");
        assert!(!s.contains(&before[1]), "{s}");
        assert!(s.contains(&format!(" {} posts ", before.len() - 1)), "{s}");
        assert_eq!(app.selected, 1, "the next row takes its place");
        assert_eq!(find(&buf, &before[2]).1, 7, "and its row");
        assert_eq!(find(&buf, &before[0]).1, 6);
        let after: Vec<String> = (0..app.view.len()).map(|i| title_of(&app, i)).collect();
        let mut expected = before.clone();
        expected.remove(1);
        assert_eq!(after, expected, "the others keep their order");
        assert_eq!(app.density, Density::Compact);
    }

    /// The help's box, as recorded by the last frame.
    fn help_box(app: &App) -> Option<Rect> {
        let hits = app.hits.as_ref()?;
        hits.regions
            .iter()
            .find(|(_, target)| *target == Target::Help)
            .map(|(rect, _)| *rect)
    }

    fn help_scroll(app: &App) -> u16 {
        app.help.expect("the help is open").scroll
    }

    fn help_text(app: &App, width: usize) -> Vec<String> {
        help_lines(app, width)
            .iter()
            .map(|line| line.to_string())
            .collect()
    }

    /// The text inside the box's borders and padding, one string per row.
    fn help_rows(buf: &Buffer, area: Rect) -> Vec<String> {
        (area.y + 1..area.bottom().saturating_sub(1))
            .map(|y| {
                (area.x + 2..area.right().saturating_sub(2))
                    .map(|x| buf[(x, y)].symbol())
                    .collect()
            })
            .collect()
    }

    /// The section headings of the help, in the order shown.
    fn headings(app: &App) -> Vec<String> {
        let titles: Vec<&str> = HELP.iter().map(|(_, title, _)| *title).collect();
        help_text(app, usize::MAX)
            .into_iter()
            .filter(|line| titles.contains(&line.as_str()))
            .collect()
    }

    #[test]
    fn help_box_is_centered_over_the_body_and_hides_what_is_under_it() {
        let mut app = App::new();
        let closed = buffer(&mut app, 80, 24);
        press(&mut app, KeyCode::Char('?'));
        let buf = buffer(&mut app, 80, 24);
        let area = help_box(&app).expect("the box is drawn");
        let width = help_width() as u16 + 4;
        assert!(width <= 80, "{width}");
        assert_eq!(area, Rect::new((80 - width) / 2, 3, width, 20));
        assert_eq!(find(&buf, " Keys "), (area.x + 1, 3), "the title");
        assert_eq!(buf[(area.x, 3)].symbol(), "╭");
        assert_eq!(buf[(area.right() - 1, 22)].symbol(), "╯");

        let (before, after) = (rows(&closed), rows(&buf));
        assert_eq!(after[..3], before[..3], "the header stays");
        assert_eq!(after[23].trim_end(), HELP_FOOTER, "the footer stays");
        for y in 3..23 {
            for x in 0..80 {
                if !area.contains(Position::new(x, y)) {
                    assert_eq!(buf[(x, y)], closed[(x, y)], "underneath at {x},{y}");
                }
            }
        }
        // Inside, exactly the help's lines, padded with blanks: nothing from
        // the cards shows through, and no line is cut off.
        let inner = usize::from(width - 4);
        let text = help_text(&app, inner);
        assert_eq!(text, help_text(&app, usize::MAX), "nothing wraps at 80");
        let shown = help_rows(&buf, area);
        assert_eq!(shown.len(), 18);
        for (row, line) in shown.iter().zip(&text) {
            assert_eq!(*row, format!("{line:inner$}"));
        }
        for y in 4..22 {
            assert_eq!(buf[(area.x + 1, y)].symbol(), " ", "left padding");
            assert_eq!(buf[(area.right() - 2, y)].symbol(), " ", "right padding");
        }
        assert_eq!(text[0], "Feed", "the feed's section first");
        assert!(
            after[22].contains(&format!(" 1-18 of {} ", text.len())),
            "{}",
            after[22]
        );
    }

    #[test]
    fn the_section_for_the_current_mode_comes_first() {
        let others = [
            "Profile",
            "Saved comments",
            "Search mode",
            "Composer",
            "Find in comments",
            "Create a post",
            "Mouse",
            "This help",
            "Anywhere",
        ];
        let mut app = thread_post();
        press(&mut app, KeyCode::Char('?'));
        assert_eq!(headings(&app)[..2], ["Feed", "Post view"]);
        assert_eq!(headings(&app)[2..], others);
        press(&mut app, KeyCode::Esc);

        type_str(&mut app, "/thread");
        press(&mut app, KeyCode::Enter);
        press(&mut app, KeyCode::Char('?'));
        assert_eq!(headings(&app)[0], "Feed", "with a kept search");
        press(&mut app, KeyCode::Esc);

        press(&mut app, KeyCode::Enter);
        press(&mut app, KeyCode::Char('n'));
        press(&mut app, KeyCode::Char('?'));
        assert_eq!(headings(&app)[..2], ["Post view", "Feed"]);
        assert_eq!(headings(&app)[2..], others);
        let buf = buffer(&mut app, 80, 24);
        let area = help_box(&app).expect("drawn");
        assert_eq!(help_rows(&buf, area)[0].trim_end(), "Post view");
        assert!(
            help_rows(&buf, area)[1].starts_with("  j/k, ↓/↑       scroll 1 line"),
            "{:?}",
            help_rows(&buf, area)[1]
        );
    }

    #[test]
    fn no_help_line_is_cut_off_at_80_columns_or_wider() {
        let descriptions: Vec<&str> = HELP
            .iter()
            .flat_map(|(_, _, rows)| rows.iter().map(|(_, what)| *what))
            .collect();
        for (width, height) in [(80, 24), (100, 30), (110, 24), (200, 80)] {
            for post in [false, true] {
                let mut app = App::new();
                if post {
                    press(&mut app, KeyCode::Enter);
                }
                press(&mut app, KeyCode::Char('?'));
                let mut seen: Vec<String> = Vec::new();
                loop {
                    let buf = buffer(&mut app, width, height);
                    let area = help_box(&app).expect("drawn");
                    assert_eq!(area.width, help_width() as u16 + 4, "{width}x{height}");
                    seen.extend(
                        help_rows(&buf, area)
                            .into_iter()
                            .map(|row| row.trim_end().into()),
                    );
                    if help_scroll(&app) == app.hits.as_ref().unwrap().max_scroll {
                        break;
                    }
                    press(&mut app, KeyCode::PageDown);
                }
                for line in help_text(&app, usize::MAX) {
                    assert!(seen.contains(&line), "{width}x{height} {post}: {line:?}");
                }
                for what in &descriptions {
                    assert!(
                        seen.iter().any(|row| row.ends_with(what)),
                        "{width}x{height}: {what:?}"
                    );
                }
            }
        }
        // Tall enough for all of it: no scrolling and no position.
        let mut app = App::new();
        press(&mut app, KeyCode::Char('?'));
        let buf = buffer(&mut app, 200, 140);
        assert_eq!(app.hits.as_ref().unwrap().max_scroll, 0);
        let area = help_box(&app).unwrap();
        assert_eq!(area.height, help_text(&app, usize::MAX).len() as u16 + 2);
        let bottom = &rows(&buf)[usize::from(area.bottom() - 1)];
        assert!(!bottom.contains(" of "), "{bottom}");
    }

    #[test]
    fn help_keys_scroll_it_clamped_to_the_content() {
        let mut app = App::new();
        press(&mut app, KeyCode::Char('?'));
        let draw = |app: &mut App| {
            buffer(app, 80, 24);
            help_scroll(app)
        };
        assert_eq!(draw(&mut app), 0);
        let total = help_text(&app, usize::MAX).len() as u16;
        let max = app.hits.as_ref().unwrap().max_scroll;
        assert_eq!(max, total - 18, "18 rows inside the box");

        let mut step = |code: KeyCode| {
            press(&mut app, code);
            draw(&mut app)
        };
        assert_eq!(step(KeyCode::Char('k')), 0, "clamped at the top");
        assert_eq!(step(KeyCode::Up), 0);
        assert_eq!(step(KeyCode::PageUp), 0);
        assert_eq!(step(KeyCode::Char('j')), 1);
        assert_eq!(step(KeyCode::Down), 2);
        assert_eq!(step(KeyCode::Up), 1);
        assert_eq!(step(KeyCode::PageDown), 11);
        assert_eq!(step(KeyCode::Char(' ')), 21);
        assert_eq!(step(KeyCode::PageUp), 11);
        assert_eq!(step(KeyCode::Char('g')), 0);
        assert_eq!(step(KeyCode::End), max);
        assert_eq!(step(KeyCode::Home), 0);
        assert_eq!(step(KeyCode::Char('G')), max);
        assert_eq!(step(KeyCode::Char('j')), max, "clamped at the bottom");
        assert_eq!(step(KeyCode::PageDown), max);
        assert_eq!(step(KeyCode::Char('k')), max - 1, "G then k moves at once");

        press(&mut app, KeyCode::Char('G'));
        assert_eq!(help_scroll(&app), u16::MAX, "before the renderer clamps it");
        let buf = buffer(&mut app, 80, 24);
        assert_eq!(help_scroll(&app), max);
        let area = help_box(&app).unwrap();
        let shown = help_rows(&buf, area);
        assert!(shown[17].starts_with("  Ctrl-C  quit"), "{shown:?}");
        assert!(rows(&buf)[22].contains(&format!(" {}-{total} of {total} ", max + 1)));
        assert_eq!(app.mode, Mode::Feed);
        assert_eq!((app.selected, app.offset), (0, 0), "the feed never moved");
    }

    #[test]
    fn wheel_scrolls_the_help_three_lines_and_is_clamped() {
        let mut app = App::new();
        press(&mut app, KeyCode::Char('?'));
        buffer(&mut app, 80, 24);
        let max = app.hits.as_ref().unwrap().max_scroll;
        let area = help_box(&app).unwrap();
        let inside = (area.x + area.width / 2, area.y + area.height / 2);
        let mut wheel = |kind: MouseEventKind, at: (u16, u16)| {
            mouse(&mut app, kind, at);
            buffer(&mut app, 80, 24);
            help_scroll(&app)
        };
        assert_eq!(wheel(MouseEventKind::ScrollDown, inside), 3);
        assert_eq!(wheel(MouseEventKind::ScrollDown, (0, 0)), 6, "anywhere");
        assert_eq!(wheel(MouseEventKind::ScrollUp, (5, 10)), 3);
        assert_eq!(wheel(MouseEventKind::ScrollUp, inside), 0);
        assert_eq!(
            wheel(MouseEventKind::ScrollUp, inside),
            0,
            "clamped at the top"
        );
        for _ in 0..max {
            wheel(MouseEventKind::ScrollDown, inside);
        }
        assert_eq!(help_scroll(&app), max, "clamped at the bottom");
        assert_eq!(app.hits.as_ref().unwrap().max_scroll, max);
        mouse(&mut app, MouseEventKind::ScrollDown, inside);
        assert_eq!(help_scroll(&app), max, "clamped straight away");
        assert_eq!(
            (app.selected, app.mode),
            (0, Mode::Feed),
            "the feed never moved"
        );

        // In the post view too, and the post doesn't scroll.
        let mut app = App::new();
        press(&mut app, KeyCode::Enter);
        press(&mut app, KeyCode::Char('?'));
        buffer(&mut app, 80, 24);
        mouse(&mut app, MouseEventKind::ScrollDown, (40, 12));
        assert_eq!(help_scroll(&app), 3);
        assert_eq!(app.mode, Mode::Post { scroll: 0 });
    }

    #[test]
    fn a_click_outside_the_help_closes_it_and_does_nothing_else() {
        let feed = || {
            let mut app = App::new();
            app.posts[0].saved = true;
            app
        };
        let post = || {
            let mut app = thread_post();
            press(&mut app, KeyCode::Enter);
            app
        };
        // Where the help-free frame drew a card, its arrow and Save, a tab,
        // the view switch, a nav entry, the search box and a comment header.
        let cases: [(&dyn Fn() -> App, &str); 9] = [
            (&feed, "We deleted 40k"),
            (&feed, "▲"),
            (&feed, "▼"),
            (&feed, "★ Saved"),
            (&feed, "New"),
            (&feed, "▦ Card"),
            (&feed, "◎ All"),
            (&feed, "Search Home"),
            (&post, "u/dan"),
        ];
        for (setup, needle) in cases {
            let mut app = setup();
            let closed = buffer(&mut app, 200, 40);
            let at = find(&closed, needle);
            let before = state(&app);
            press(&mut app, KeyCode::Char('?'));
            buffer(&mut app, 200, 40);
            let area = help_box(&app).unwrap();
            assert!(!area.contains(Position::new(at.0, at.1)), "{needle}");
            click(&mut app, at);
            assert_eq!(app.help, None, "{needle}");
            assert_eq!(app.status, None, "{needle}");
            buffer(&mut app, 200, 40);
            assert_eq!(state(&app), before, "{needle}: nothing else changed");
        }

        // Even when no frame has been drawn since `?`, so the last one still
        // has the card's regions.
        let mut app = feed();
        let closed = buffer(&mut app, 200, 40);
        let before = state(&app);
        press(&mut app, KeyCode::Char('?'));
        click(&mut app, find(&closed, "We deleted 40k"));
        assert_eq!(app.help, None);
        buffer(&mut app, 200, 40);
        assert_eq!(state(&app), before);
    }

    /// The target the last frame recorded at `at`, as `on_mouse` sees it.
    fn region_at(app: &App, at: (u16, u16)) -> Option<Target> {
        let regions = &app.hits.as_ref()?.regions;
        regions
            .iter()
            .rev()
            .find(|(rect, _)| rect.contains(Position::new(at.0, at.1)))
            .map(|(_, target)| target.clone())
    }

    #[test]
    fn before_the_next_frame_a_click_on_a_stale_region_only_closes_the_help() {
        // `?` changes no region: until the next frame, `hits` still holds the
        // feed's or the post view's, and no `Help` box. Every click is then
        // outside the help, so it closes it and does nothing more, even on a
        // cell the stale regions say is an arrow, a tab, a nav entry or a
        // comment header (and where the box will be drawn).
        let feed = || App::new();
        let thread = || {
            let mut app = thread_post();
            press(&mut app, KeyCode::Enter);
            app
        };
        let focused = || {
            let mut app = thread();
            press(&mut app, KeyCode::Char('n'));
            app
        };
        let cases: [(&dyn Fn() -> App, &str, Target); 7] = [
            (&feed, "▲", Target::Vote(0, Vote::Up)),
            (&feed, "▼", Target::Vote(0, Vote::Down)),
            (&feed, "New", Target::Sort(Sort::New)),
            (&feed, "◎ All", Target::Feed(Feed::All)),
            (&feed, "We deleted 40k", Target::Card(0)),
            (&thread, "u/bob", Target::Comment(vec![0, 0])),
            // The focused header: a click would collapse it.
            (&focused, "u/ann", Target::Comment(vec![0])),
        ];
        for (setup, needle, expected) in cases {
            let mut app = setup();
            let buf = buffer(&mut app, 80, 24);
            let at = find(&buf, needle);
            let target = region_at(&app, at)
                .unwrap_or_else(|| panic!("{needle} at {at:?}:\n{}", rows(&buf).join("\n")));
            assert_eq!(target, expected, "{needle}");
            let before = state(&app);
            press(&mut app, KeyCode::Char('?'));
            assert_eq!(region_at(&app, at), Some(target), "{needle}: still there");
            click(&mut app, at);
            assert_eq!(app.help, None, "{needle}: closed");
            assert_eq!(state(&app), before, "{needle}: nothing else");
            buffer(&mut app, 80, 24);
            assert_eq!(state(&app), before, "{needle}: after a frame");
        }
        // The wheel doesn't fall through to the feed or the post either.
        for setup in [&feed as &dyn Fn() -> App, &thread] {
            let mut app = setup();
            buffer(&mut app, 80, 24);
            press(&mut app, KeyCode::Char('?'));
            let (selected, mode) = (app.selected, app.mode);
            mouse(&mut app, MouseEventKind::ScrollDown, (40, 12));
            assert_eq!((app.selected, app.mode), (selected, mode));
            assert!(app.help.is_some());
        }
    }

    #[test]
    fn resizing_with_the_help_open_reclamps_its_scroll() {
        let mut app = App::new();
        press(&mut app, KeyCode::Char('?'));
        buffer(&mut app, 80, 24);
        press(&mut app, KeyCode::Char('G'));
        for (width, height) in [(80, 24), (80, 50), (30, 8), (80, 80), (80, 24)] {
            press(&mut app, KeyCode::Char('G'));
            let buf = buffer(&mut app, width, height);
            let area = help_box(&app).expect("drawn");
            let inner = usize::from(area.height - 2);
            let text = help_text(&app, usize::from(area.width - 4));
            let max = text.len().saturating_sub(inner);
            let why = format!("{width}x{height}");
            assert_eq!(usize::from(help_scroll(&app)), max, "{why}");
            assert_eq!(
                usize::from(app.hits.as_ref().unwrap().max_scroll),
                max,
                "{why}"
            );
            let shown = help_rows(&buf, area);
            assert_eq!(shown.len(), inner, "{why}");
            // The last line is on the box's last row: no blank after it.
            assert_eq!(
                shown.last().unwrap().trim_end(),
                text.last().unwrap().trim_end(),
                "{why}"
            );
            if text.len() + 2 <= usize::from(height - 4) {
                assert_eq!((max, inner), (0, text.len()), "{why}: fits whole");
            }
            // `k` moves on the very next frame.
            press(&mut app, KeyCode::Char('k'));
            buffer(&mut app, width, height);
            assert_eq!(
                usize::from(help_scroll(&app)),
                max.saturating_sub(1),
                "{why}"
            );
        }

        // Growing without pressing anything clamps a scroll left at the
        // old bottom, and shrinking keeps it.
        let mut app = App::new();
        press(&mut app, KeyCode::Char('?'));
        press(&mut app, KeyCode::Char('G'));
        buffer(&mut app, 80, 24);
        let small = help_scroll(&app);
        buffer(&mut app, 80, 50);
        let big = help_scroll(&app);
        assert!(big < small, "{big} < {small}");
        let inner = usize::from(help_box(&app).unwrap().width - 4);
        assert_eq!(usize::from(big), help_text(&app, inner).len() - 44);
        buffer(&mut app, 80, 140);
        assert_eq!(help_scroll(&app), 0);
        buffer(&mut app, 30, 8);
        assert_eq!(
            help_scroll(&app),
            0,
            "a smaller box doesn't scroll by itself"
        );
        for (width, height) in [(1, 1), (2, 5), (30, 4), (80, 24)] {
            press(&mut app, KeyCode::Char('G'));
            buffer(&mut app, width, height);
            assert!(help_scroll(&app) <= app.hits.as_ref().unwrap().max_scroll);
        }
    }

    #[test]
    fn a_click_inside_the_help_does_nothing() {
        for post in [false, true] {
            let mut app = thread_post();
            if post {
                press(&mut app, KeyCode::Enter);
            }
            press(&mut app, KeyCode::Char('?'));
            buffer(&mut app, 80, 24);
            let area = help_box(&app).unwrap();
            let before = state(&app);
            // Corners, the title, the padding, text, and over the card or
            // comment headers drawn underneath.
            let (right, bottom) = (area.right() - 1, area.bottom() - 1);
            for at in [
                (area.x, area.y),
                (right, bottom),
                (area.x + 2, area.y),
                (area.x + 1, area.y + 1),
                (area.x + 4, area.y + 2),
                (area.x + area.width / 2, area.y + area.height / 2),
                (right, area.y + 5),
            ] {
                click(&mut app, at);
                assert_eq!(state(&app), before, "{post} {at:?}");
                buffer(&mut app, 80, 24);
                assert_eq!(state(&app), before, "{post} {at:?}");
            }
        }
    }

    #[test]
    fn help_opens_anywhere_but_search_and_closing_restores_everything() {
        let render = |app: &mut App| {
            buffer(app, 80, 24);
        };
        let scrolled_cards = || {
            let mut app = App::new();
            press(&mut app, KeyCode::Char('3'));
            press(&mut app, KeyCode::Char('G'));
            press(&mut app, KeyCode::Char('k'));
            app
        };
        let scrolled_rows = || {
            let mut app = compact_app();
            for _ in 0..20 {
                press(&mut app, KeyCode::Char('j'));
            }
            app
        };
        let group_with_search = || {
            let mut app = App::new();
            go_to(&mut app, Feed::Group(0));
            type_str(&mut app, "/e");
            press(&mut app, KeyCode::Enter);
            press(&mut app, KeyCode::Char('j'));
            app
        };
        let empty = || {
            let mut app = App::new();
            go_to(&mut app, Feed::Hidden);
            app
        };
        let thread = || {
            let mut app = App::new();
            press(&mut app, KeyCode::Enter);
            press(&mut app, KeyCode::Char('n'));
            press(&mut app, KeyCode::Enter);
            press(&mut app, KeyCode::Char('n'));
            press(&mut app, KeyCode::Char('j'));
            press(&mut app, KeyCode::Char('j'));
            app
        };
        let cases: [(&dyn Fn() -> App, &str); 5] = [
            (&scrolled_cards, "cards"),
            (&scrolled_rows, "compact rows"),
            (&group_with_search, "group feed, kept search"),
            (&empty, "empty feed"),
            (&thread, "post view"),
        ];
        for (setup, name) in cases {
            for close in [KeyCode::Char('?'), KeyCode::Esc, KeyCode::Char('q')] {
                let mut app = setup();
                app.status = None;
                render(&mut app);
                match name {
                    "cards" | "compact rows" => assert!(app.offset > 0, "{name}"),
                    "group feed, kept search" => {
                        assert!(!app.query.is_empty() && app.selected == 1, "{name}")
                    }
                    "empty feed" => assert!(app.view.is_empty(), "{name}"),
                    _ => {
                        assert!(matches!(app.mode, Mode::Post { scroll } if scroll > 0));
                        assert!(app.thread.focus.is_some() && !app.thread.collapsed.is_empty());
                    }
                }
                let before = state(&app);
                press(&mut app, KeyCode::Char('?'));
                assert_eq!(app.help, Some(Help { scroll: 0 }), "{name}");
                render(&mut app);
                assert!(help_box(&app).is_some(), "{name}");
                press(&mut app, KeyCode::Char('j'));
                render(&mut app);
                assert_eq!(help_scroll(&app), 1, "{name}");
                press(&mut app, close);
                assert_eq!(app.help, None, "{name} {close:?}");
                assert!(!app.should_quit, "{name} {close:?}");
                render(&mut app);
                assert_eq!(state(&app), before, "{name} {close:?}");
            }
        }
    }

    #[test]
    fn the_help_swallows_every_other_key() {
        let keys = [
            "a", "z", "s", "h", "J", "v", "c", "n", "p", "1", "2", "3", "4", "[", "]", "/", "x",
            "Q", "K",
        ]
        .map(|key| KeyCode::Char(key.chars().next().unwrap()))
        .into_iter()
        .chain([
            KeyCode::Enter,
            KeyCode::Tab,
            KeyCode::BackTab,
            KeyCode::Backspace,
            KeyCode::Left,
            KeyCode::Right,
            KeyCode::Delete,
            KeyCode::Insert,
            KeyCode::F(1),
        ]);
        let group = || {
            let mut app = App::new();
            go_to(&mut app, Feed::Group(1));
            app
        };
        let compact_search = || {
            let mut app = compact_app();
            type_str(&mut app, "/the");
            press(&mut app, KeyCode::Enter);
            app
        };
        let post = || {
            let mut app = thread_post();
            press(&mut app, KeyCode::Enter);
            press(&mut app, KeyCode::Char('n'));
            app
        };
        let cases: [&dyn Fn() -> App; 3] = [&group, &compact_search, &post];
        for setup in cases {
            let mut app = setup();
            assert!(!app.view.is_empty());
            press(&mut app, KeyCode::Char('?'));
            buffer(&mut app, 80, 24);
            let before = state(&app);
            for key in keys.clone() {
                press(&mut app, key);
                buffer(&mut app, 80, 24);
                assert_eq!(state(&app), before, "{key:?}");
            }
        }
    }

    #[test]
    fn mouse_events_the_app_ignores_change_nothing_with_the_help_open() {
        let rejected = [
            MouseEventKind::Moved,
            MouseEventKind::Up(MouseButton::Left),
            MouseEventKind::Drag(MouseButton::Left),
            MouseEventKind::Down(MouseButton::Right),
            MouseEventKind::Up(MouseButton::Right),
            MouseEventKind::Down(MouseButton::Middle),
            MouseEventKind::ScrollLeft,
            MouseEventKind::ScrollRight,
        ];
        for post in [false, true] {
            let mut app = thread_post();
            if post {
                press(&mut app, KeyCode::Enter);
            }
            press(&mut app, KeyCode::Char('c'));
            press(&mut app, KeyCode::Char('?'));
            app.status = Some("Link copied to clipboard!");
            buffer(&mut app, 110, 24);
            let area = help_box(&app).unwrap();
            let center = (area.x + area.width / 2, area.y + area.height / 2);
            for at in [center, (5, 5), (60, 1), (0, 23), (area.x, area.y)] {
                for kind in rejected {
                    let event = MouseEvent {
                        kind,
                        column: at.0,
                        row: at.1,
                        modifiers: KeyModifiers::NONE,
                    };
                    assert!(!app.handles_mouse(&event), "{kind:?}");
                    let before = state(&app);
                    app.on_mouse(event);
                    assert_eq!(state(&app), before, "{post}: {kind:?} at {at:?}");
                }
                for kind in [
                    MouseEventKind::Down(MouseButton::Left),
                    MouseEventKind::ScrollDown,
                    MouseEventKind::ScrollUp,
                ] {
                    let event = MouseEvent {
                        kind,
                        column: at.0,
                        row: at.1,
                        modifiers: KeyModifiers::NONE,
                    };
                    assert!(app.handles_mouse(&event), "{kind:?}");
                }
            }
        }
    }

    #[test]
    fn help_fits_the_body_at_every_size_and_never_panics() {
        let footer = |width: u16| -> String {
            let line = format!("{HELP_FOOTER} ");
            let cut: String = line.chars().take(usize::from(width)).collect();
            format!("{cut:w$}", w = usize::from(width))
        };
        let sizes = (1..=32).flat_map(|w| (1..=12).map(move |h| (w, h))).chain([
            (80, 4),
            (80, 5),
            (200, 4),
            (30, 24),
            (79, 24),
            (63, 22),
        ]);
        for post in [false, true] {
            let mut app = App::new();
            if post {
                press(&mut app, KeyCode::Enter);
            }
            for (width, height) in sizes.clone() {
                let why = format!("{width}x{height} post={post}");
                let [_, body, footer_area] = Layout::vertical([
                    Constraint::Length(3),
                    Constraint::Min(0),
                    Constraint::Length(1),
                ])
                .areas(Rect::new(0, 0, width, height));
                let closed = buffer(&mut app, width, height);
                press(&mut app, KeyCode::Char('?'));
                let buf = buffer(&mut app, width, height);
                match help_box(&app) {
                    Some(area) => {
                        assert_eq!(area.intersection(body), area, "{why}: {area:?}")
                    }
                    None => assert!(body.is_empty(), "{why}: no box"),
                }
                for y in 0..height {
                    let row: String = (0..width).map(|x| buf[(x, y)].symbol()).collect();
                    // With under 2 body rows the feed's view switch lands on
                    // the footer row, help or not, so only the help's absence
                    // from it is checked there (it isn't drawn at all).
                    if footer_area.height > 0 && y == footer_area.y {
                        if body.height < 2 {
                            continue;
                        }
                        assert_eq!(row, footer(width), "{why}: the footer");
                    } else if !(body.y..body.bottom()).contains(&y) {
                        let was: String = (0..width).map(|x| closed[(x, y)].symbol()).collect();
                        assert_eq!(row, was, "{why}: row {y} isn't the body's");
                    }
                }
                press(&mut app, KeyCode::Char('G'));
                buffer(&mut app, width, height);
                assert!(help_scroll(&app) <= app.hits.as_ref().unwrap().max_scroll);
                press(&mut app, KeyCode::Char('?'));
                assert_eq!(app.help, None);
            }
        }
    }

    #[test]
    fn every_footer_key_is_in_the_help_table() {
        // A key matches exactly, or ignoring case when it is a name rather
        // than a letter (`enter` and `Enter`, but `J` isn't `j`).
        let listed = |section: Section, key: &str| {
            HELP.iter()
                .filter(|(s, ..)| *s == section)
                .flat_map(|(_, _, rows)| rows.iter())
                .flat_map(|(keys, _)| keys.iter())
                .any(|k| *k == key || (key.chars().count() > 1 && k.eq_ignore_ascii_case(key)))
        };
        let sets: [(&[Hint], Section); 14] = [
            (FEED_HINTS, Section::Feed),
            (GROUP_HINTS, Section::Feed),
            (KEPT_SEARCH_HINTS, Section::Feed),
            (POST_HINTS, Section::Post),
            (FOCUSED_HINTS, Section::Post),
            (ACTIVE_FIND_HINTS, Section::Post),
            (SEARCH_HINTS, Section::Search),
            (REPLY_HINTS, Section::Compose),
            (COMMENT_HINTS, Section::Compose),
            (FIND_BAR_HINTS, Section::Find),
            (CREATE_HINTS, Section::Create),
            (HELP_HINTS, Section::Help),
            (PROFILE_POSTS_HINTS, Section::Profile),
            (PROFILE_COMMENTS_HINTS, Section::Profile),
        ];
        for (set, section) in sets {
            for (key, _) in set {
                assert!(listed(section, key), "{section:?} is missing {key:?}");
            }
        }
        // What the feed's footer leaves out is in the help.
        for key in ["enter", "j/k", "g/G", "PgDn/PgUp", "Tab", "c", "v", "esc"] {
            assert!(listed(Section::Feed, key), "{key}");
        }
        assert!(listed(Section::Anywhere, "Ctrl-C"));
        assert!(listed(Section::Search, "Backspace"));
        assert!(listed(Section::Post, "Backspace") && listed(Section::Post, "Space"));
        // What the post view's sets leave out is in the help.
        for key in ["c", "r", "j/k", "s"] {
            assert!(listed(Section::Post, key), "{key}");
        }
        assert!(listed(Section::Find, "Backspace"));
        // The form's keys the footer leaves out, and how to open it.
        assert!(listed(Section::Create, "Backspace") && listed(Section::Create, "Shift-Tab"));
        assert!(listed(Section::Feed, "C"));
        // `u` and what the profile's sets leave out are in the help.
        assert!(listed(Section::Feed, "u") && listed(Section::Post, "u"));
        for key in ["c", "m", "s", "v", "PgDn/PgUp", "g/G", "q", "Backspace"] {
            assert!(listed(Section::Profile, key), "{key}");
        }
        // Each section once.
        for section in [
            Section::Feed,
            Section::Post,
            Section::Profile,
            Section::Search,
            Section::Compose,
            Section::Find,
            Section::Create,
            Section::Mouse,
            Section::Help,
            Section::Anywhere,
        ] {
            assert_eq!(HELP.iter().filter(|(s, ..)| *s == section).count(), 1);
        }
        // And the footer only ever shows one of those sets.
        let mut app = App::new();
        let check = |app: &App| {
            let shown = hints(app);
            assert!(sets.iter().any(|(set, _)| *set == shown), "{shown:?}");
        };
        for keys in [
            "",
            "?",
            "?q/e",
            "\n",
            "\n",
            "\nn",
            "\nn?",
            "q",
            "rhi?\x1b",
            "\n\x1b",
            "r?\x1b",
            "/e?\n",
            "n?\x1b/zz\x1b\x1b",
            "C?q\x1bCx\n",
            "[[[[[[[",
            "u",
            "t?\x1b\nnu",
            "\x1b\x1b\x1b",
        ] {
            for ch in keys.chars() {
                press(
                    &mut app,
                    match ch {
                        '\n' => KeyCode::Enter,
                        '\x1b' => KeyCode::Esc,
                        ch => KeyCode::Char(ch),
                    },
                );
                check(&app);
            }
        }
    }

    #[test]
    fn help_glyphs_are_one_cell_wide() {
        let mut texts: Vec<&str> = vec![" Keys ", " Find in comments "];
        for (_, title, rows) in HELP {
            texts.push(title);
            for (keys, what) in rows {
                texts.extend(keys.iter());
                texts.push(what);
            }
        }
        for set in [
            FEED_HINTS,
            GROUP_HINTS,
            KEPT_SEARCH_HINTS,
            POST_HINTS,
            FOCUSED_HINTS,
            SEARCH_HINTS,
            REPLY_HINTS,
            COMMENT_HINTS,
            FIND_BAR_HINTS,
            ACTIVE_FIND_HINTS,
            CREATE_HINTS,
            HELP_HINTS,
            PROFILE_POSTS_HINTS,
            PROFILE_COMMENTS_HINTS,
        ] {
            for (key, what) in set {
                texts.extend([*key, *what]);
            }
        }
        let all = texts.concat();
        for glyph in ['↓', '↑', '▲', '▼', '☆'] {
            assert!(all.contains(glyph), "{glyph}");
        }
        for text in texts {
            assert_eq!(Line::raw(text).width(), text.chars().count(), "{text:?}");
            for ch in text.chars() {
                assert_eq!(Span::raw(ch.to_string()).width(), 1, "{ch:?} in {text:?}");
            }
        }
        // The view switch's glyphs stay the switch's alone.
        assert!(!all.contains('▦') && !all.contains('≡'));
    }

    // ---- The composer and the `Reply` target ----

    /// The post column's x and width at `width` columns: the nav shows from
    /// 70 columns, the sidebar from 100.
    fn main_column(width: u16) -> (u16, u16) {
        let nav = if width >= 70 { NAV_WIDTH } else { 0 };
        let sidebar = if width >= 100 { SIDEBAR_WIDTH } else { 0 };
        (nav, width - nav - sidebar)
    }

    /// Row `y` of `buf`, from column `x` for `w` cells.
    fn cut(buf: &Buffer, x: u16, w: u16, y: u16) -> String {
        (x..x + w).map(|x| buf[(x, y)].symbol()).collect()
    }

    fn compose_scroll(app: &App) -> u16 {
        let Mode::Compose { scroll, .. } = app.mode else {
            panic!("the composer should be open");
        };
        scroll
    }

    #[test]
    fn draft_rows_wrap_like_comments_with_the_cursor_after_the_last_char() {
        assert_eq!(draft_rows("", 10), (vec![String::new()], 0));
        assert_eq!(draft_rows("hello", 10), (vec!["hello".to_owned()], 5));
        assert_eq!(
            draft_rows("hello   ", 10),
            (vec!["hello ".to_owned()], 6),
            "a trailing run shows as one space"
        );
        assert_eq!(draft_rows("   ", 10), (vec![String::new()], 0));
        assert_eq!(
            draft_rows("ab cd ef", 5),
            (vec!["ab cd".to_owned(), "ef".to_owned()], 2)
        );
        assert_eq!(
            draft_rows("abcde", 5),
            (vec!["abcde".to_owned(), String::new()], 0),
            "a full row pushes the cursor to the next"
        );
        assert_eq!(
            draft_rows("abcd ", 5),
            (vec!["abcd".to_owned(), String::new()], 0)
        );
        assert_eq!(draft_rows("ñ°ñ", 2).0, ["ñ°", "ñ"], "chars, not bytes");
        assert_eq!(draft_rows("x", 0), (vec!["x".to_owned(), String::new()], 0));
    }

    #[test]
    fn composer_shows_its_title_counter_and_the_last_three_rows_of_the_draft() {
        for width in [110, 80] {
            let (x, w) = main_column(width);
            let inner = usize::from(w) - 4;
            let line = |n: usize| "─".repeat(n);
            let text_row = |text: &str| format!("│ {text:<inner$} │");

            let mut app = thread_post();
            press(&mut app, KeyCode::Enter);
            press(&mut app, KeyCode::Char('r'));
            let buf = buffer(&mut app, width, 24);
            let title = " Commenting on the post ";
            let top = format!("╭{title}{}╮", line(usize::from(w) - 2 - title.len()));
            assert_eq!(cut(&buf, x, w, 18), top, "{width}");
            assert_eq!(cut(&buf, x, w, 19), text_row("▏"), "{width}: the cursor");
            assert_eq!(cut(&buf, x, w, 20), text_row(""), "{width}");
            assert_eq!(cut(&buf, x, w, 21), text_row(""), "{width}");
            let bottom = format!("╰{} 0/500 ╯", line(usize::from(w) - 9));
            assert_eq!(cut(&buf, x, w, 22), bottom, "{width}");
            let (cx, cy) = find(&buf, "▏");
            assert_eq!((cx, cy, buf[(cx, cy)].fg), (x + 2, 19, ORANGE));
            assert!(
                rows(&buf)[17].contains("╰──"),
                "{width}: the post box ends right above"
            );
            assert_eq!(
                rows(&buf)[23].trim_end(),
                " type comment  enter post  esc cancel"
            );

            press(&mut app, KeyCode::Esc);
            type_str(&mut app, "nn");
            press(&mut app, KeyCode::Char('r'));
            let draft = "Same thing happened to us last quarter. ".repeat(4) + "Deleting code wins";
            type_str(&mut app, &draft);
            let buf = buffer(&mut app, width, 24);
            let title = " Replying to u/bob ";
            let top = format!("╭{title}{}╮", line(usize::from(w) - 2 - title.len()));
            assert_eq!(cut(&buf, x, w, 18), top, "{width}");

            let wrapped = wrap(&draft, inner);
            assert!(wrapped.len() > 3, "{width}: {wrapped:?}");
            let last3 = &wrapped[wrapped.len() - 3..];
            assert!(last3[2].chars().count() < inner, "the cursor fits after it");
            assert_eq!(cut(&buf, x, w, 19), text_row(&last3[0]), "{width}");
            assert_eq!(cut(&buf, x, w, 20), text_row(&last3[1]), "{width}");
            assert_eq!(
                cut(&buf, x, w, 21),
                text_row(&format!("{}▏", last3[2])),
                "{width}: the cursor right after the last char"
            );
            assert!(
                !rows(&buf).join("\n").contains(&wrapped[0]),
                "first rows scrolled off"
            );
            let counter = format!(" {}/500 ", draft.chars().count());
            let bottom = format!("╰{}{counter}╯", line(usize::from(w) - 2 - counter.len()));
            assert_eq!(cut(&buf, x, w, 22), bottom, "{width}");
            assert_eq!(
                rows(&buf)[23].trim_end(),
                " type reply  enter post  esc cancel"
            );
        }
    }

    #[test]
    fn the_post_view_above_the_composer_is_a_shorter_viewport_at_every_width() {
        // The same post, scrolled 5 lines: composing at 24 rows, without the
        // composer at 19 rows (the same viewport height), and at 24 rows.
        let open = |compose: bool| {
            let mut app = thread_post();
            press(&mut app, KeyCode::Enter);
            type_str(&mut app, "jjjjj");
            if compose {
                press(&mut app, KeyCode::Char('r'));
                type_str(&mut app, "A draft long enough to wrap in narrow columns");
            }
            app
        };
        let comment_regions = |app: &App| -> Vec<(Rect, Target)> {
            app.hits
                .as_ref()
                .expect("drawn")
                .regions
                .iter()
                .filter(|(_, t)| matches!(t, Target::Comment(_) | Target::Reply(_)))
                .cloned()
                .collect()
        };
        for width in 1..=120 {
            let (x, w) = main_column(width);
            let mut composing = open(true);
            let with = buffer(&mut composing, width, 24);
            let mut short = open(false);
            let shorter = buffer(&mut short, width, 19);
            let mut plain = open(false);
            let without = buffer(&mut plain, width, 24);

            for y in 0..23 {
                for cx in 0..width {
                    let in_column = (x..x + w).contains(&cx);
                    if in_column && (18..23).contains(&y) {
                        continue;
                    }
                    let expected = if in_column && y >= 3 {
                        &shorter[(cx, y)]
                    } else {
                        &without[(cx, y)]
                    };
                    assert_eq!(&with[(cx, y)], expected, "{width} wide: ({cx}, {y})");
                }
            }
            if w >= 2 {
                let right = x + w - 1;
                let corners =
                    [(x, 18), (right, 18), (x, 22), (right, 22)].map(|at| with[at].symbol());
                assert_eq!(corners, ["╭", "╮", "╰", "╯"], "{width}");
                for y in 19..22 {
                    assert_eq!(
                        (with[(x, y)].symbol(), with[(right, y)].symbol()),
                        ("│", "│")
                    );
                }
            }
            assert_eq!(compose_scroll(&composing), scroll(&short), "{width}");
            assert_eq!(
                composing.hits.as_ref().unwrap().max_scroll,
                short.hits.as_ref().unwrap().max_scroll,
                "{width}: the clamp of the shorter viewport"
            );
            assert_eq!(
                comment_regions(&composing),
                comment_regions(&short),
                "{width}"
            );
            assert!(
                comment_regions(&composing)
                    .iter()
                    .all(|(r, _)| r.y >= 4 && r.bottom() <= 17),
                "{width}: regions only in the viewport above the composer"
            );
        }
    }

    #[test]
    fn the_composer_draws_inside_tiny_terminals() {
        for (width, height) in [(40, 12), (30, 8), (20, 6), (10, 5), (5, 4), (1, 1)] {
            let mut app = deep_thread();
            press(&mut app, KeyCode::Enter);
            press(&mut app, KeyCode::Char('n'));
            press(&mut app, KeyCode::Char('r'));
            type_str(&mut app, &"wrap me ".repeat(30));
            let buf = buffer(&mut app, width, height);
            assert_eq!(buf.area, Rect::new(0, 0, width, height));
            assert!(matches!(app.mode, Mode::Compose { .. }));
        }
    }

    #[test]
    fn a_posted_comment_is_drawn_and_counted_without_changing_more_comments() {
        let mut app = thread_post();
        press(&mut app, KeyCode::Enter);
        let before = screen(&mut app, 110, 60);
        assert!(before.contains("··· 4 more comments"));
        press(&mut app, KeyCode::Char('r'));
        type_str(&mut app, "  Hello there  ");
        press(&mut app, KeyCode::Enter);
        let buf = buffer(&mut app, 110, 60);
        let text = rows(&buf).join("\n");
        assert!(text.contains("··· 4 more comments"), "{text}");
        assert!(!text.contains("Commenting on"), "the composer closed");
        let (hx, hy) = find(&buf, "u/you · just now");
        assert!(is_focus_style(&buf, hx, hy), "the new comment is focused");
        assert!(
            hy < find(&buf, "u/ann").1,
            "first among the top-level comments"
        );
        let (bx, by) = find(&buf, "Hello there");
        assert_eq!((bx, by), (hx, hy + 1), "its body, trimmed, right below");
        assert_eq!(
            cut(&buf, hx, 21, hy + 2),
            "▲ 1 ▼   Reply   Share",
            "upvoted by you"
        );
        assert_eq!(buf[(hx, hy + 2)].fg, ORANGE);
        assert!(find(&buf, " ✔ Comment posted").1 == 59);

        press(&mut app, KeyCode::Char('a'));
        let buf = buffer(&mut app, 110, 60);
        assert_eq!(cut(&buf, hx, 21, hy + 2), "▲ 0 ▼   Reply   Share");
        press(&mut app, KeyCode::Esc);
        press(&mut app, KeyCode::Esc);
        assert_eq!(app.mode, Mode::Feed);
        assert!(screen(&mut app, 110, 24).contains("▤ 11 Comments"));
    }

    #[test]
    fn a_reply_to_the_last_comment_is_scrolled_into_view_once() {
        let mut app = thread_post();
        press(&mut app, KeyCode::Enter);
        buffer(&mut app, 110, 24);
        for _ in 0..6 {
            press(&mut app, KeyCode::Char('n'));
            buffer(&mut app, 110, 24);
        }
        let before = scroll(&app);
        press(&mut app, KeyCode::Char('r'));
        type_str(&mut app, "replying to fay");
        let buf = buffer(&mut app, 110, 24);
        let (x, y) = find(&buf, "u/fay");
        assert!(
            (4..17).contains(&y) && is_focus_style(&buf, x, y),
            "fay's header kept above the composer"
        );
        let composing = compose_scroll(&app);
        assert!(composing > before, "opening scrolled");
        press(&mut app, KeyCode::Enter);
        assert_eq!(app.mode, Mode::Post { scroll: composing }, "carried on");
        let buf = buffer(&mut app, 110, 24);
        let (x, y) = find(&buf, "u/you · just now");
        assert!(
            (4..22).contains(&y) && is_focus_style(&buf, x, y),
            "revealed"
        );
        assert!(scroll(&app) > before);
        assert!(!app.thread.reveal, "only once");
        let at = scroll(&app);
        press(&mut app, KeyCode::Char('k'));
        buffer(&mut app, 110, 24);
        assert_eq!(scroll(&app), at - 1, "k scrolls freely afterwards");
    }

    #[test]
    fn collapsed_comments_stay_drawn_collapsed_after_a_submit() {
        // Every `u/` on screen up to the next border: the header bar's
        // `u/you`, the post's meta row, then the comment headers.
        let headers = |buf: &Buffer| -> Vec<String> {
            rows(buf)
                .iter()
                .filter_map(|row| {
                    let at = row.find("[+] u/").or_else(|| row.find("u/"))?;
                    Some(row[at..].split('│').next()?.trim_end().to_owned())
                })
                .collect()
        };
        let mut app = thread_post();
        press(&mut app, KeyCode::Enter);
        // Collapse bob ([0, 0]) and dan ([1]).
        type_str(&mut app, "nn");
        press(&mut app, KeyCode::Enter);
        press(&mut app, KeyCode::Char('n'));
        press(&mut app, KeyCode::Enter);
        press(&mut app, KeyCode::Esc);
        let buf = buffer(&mut app, 110, 60);
        assert_eq!(
            headers(&buf)[2..],
            [
                "u/ann · 1h ago",
                "[+] u/bob · 1h ago (1 reply)",
                "[+] u/dan · 1h ago (1 reply)",
                "u/fay · 1h ago"
            ]
        );

        // A top-level comment shifts ann, dan and fay, and bob under ann.
        press(&mut app, KeyCode::Char('r'));
        type_str(&mut app, "top");
        press(&mut app, KeyCode::Enter);
        let buf = buffer(&mut app, 110, 60);
        let expected = [
            "u/you · just now",
            "u/ann · 1h ago",
            "[+] u/bob · 1h ago (1 reply)",
            "[+] u/dan · 1h ago (1 reply)",
            "u/fay · 1h ago",
        ];
        assert_eq!(headers(&buf)[2..], expected);
        let text = rows(&buf).join("\n");
        assert!(!text.contains("cat replies") && !text.contains("eve replies"));

        // A reply to ann goes before bob, who is still collapsed.
        press(&mut app, KeyCode::Char('n'));
        press(&mut app, KeyCode::Char('r'));
        type_str(&mut app, "deep");
        press(&mut app, KeyCode::Enter);
        let buf = buffer(&mut app, 110, 60);
        assert_eq!(
            headers(&buf)[2..],
            [
                "u/you · just now",
                "u/ann · 1h ago",
                "u/you · just now",
                "[+] u/bob · 1h ago (1 reply)",
                "[+] u/dan · 1h ago (1 reply)",
                "u/fay · 1h ago",
            ]
        );
        let text = rows(&buf).join("\n");
        assert!(!text.contains("cat replies") && !text.contains("eve replies"));
        assert!(text.contains("│ deep"), "the reply's body, one level in");
    }

    fn reply_regions(app: &App) -> Vec<(Rect, CommentPath)> {
        app.hits
            .as_ref()
            .expect("drawn")
            .regions
            .iter()
            .filter_map(|(rect, target)| match target {
                Target::Reply(path) => Some((*rect, path.clone())),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn clicking_reply_focuses_that_comment_and_opens_its_composer() {
        let mut app = thread_post();
        press(&mut app, KeyCode::Enter);
        let buf = buffer(&mut app, 110, 40);
        let regions = reply_regions(&app);
        let drawn = find_all(&buf, "Reply");
        assert_eq!(regions.len(), 6, "one per expanded comment");
        assert_eq!(
            regions.iter().map(|(r, _)| (r.x, r.y)).collect::<Vec<_>>(),
            drawn,
            "exactly where Reply is drawn"
        );
        for (rect, _) in &regions {
            assert_eq!((rect.width, rect.height), (5, 1));
            assert_eq!(cut(&buf, rect.x, 5, rect.y), "Reply");
        }
        let dan = regions.iter().find(|(_, p)| *p == vec![1]).unwrap().0;
        assert!(find(&buf, "u/dan").1 < dan.y);

        // The blanks on both sides of the label do nothing.
        for x in [dan.x - 1, dan.right()] {
            click(&mut app, (x, dan.y));
            buffer(&mut app, 110, 40);
            assert_eq!(
                (app.mode, &app.thread.focus),
                (Mode::Post { scroll: 0 }, &None)
            );
        }
        // Its last cell focuses dan and opens the composer, in one click.
        click(&mut app, (dan.right() - 1, dan.y));
        assert_eq!(
            app.mode,
            Mode::Compose {
                scroll: 0,
                restore: 0
            }
        );
        assert_eq!(app.thread.focus, Some(vec![1]));
        let buf = buffer(&mut app, 110, 40);
        assert_eq!(
            compose_scroll(&app),
            0,
            "dan's header is above the composer, so nothing scrolls"
        );
        assert!(rows(&buf).join("\n").contains("╭ Replying to u/dan ─"));
        type_str(&mut app, "via the mouse");
        press(&mut app, KeyCode::Enter);
        let dan = &app.posts[0].comments[1];
        assert_eq!((dan.replies[0].author, dan.replies.len()), ("you", 2));

        // Reply on the focused comment opens the composer too, without
        // collapsing it.
        buffer(&mut app, 110, 40);
        press(&mut app, KeyCode::Esc);
        press(&mut app, KeyCode::Char('n'));
        let buf = buffer(&mut app, 110, 40);
        let ann = reply_regions(&app)
            .into_iter()
            .find(|(_, p)| *p == vec![0])
            .unwrap()
            .0;
        assert_eq!(cut(&buf, ann.x, 5, ann.y), "Reply");
        click(&mut app, (ann.x, ann.y));
        assert_eq!(
            (app.mode, app.thread.focus.clone()),
            (
                Mode::Compose {
                    scroll: 0,
                    restore: 0
                },
                Some(vec![0])
            )
        );
        assert!(app.thread.collapsed.is_empty());

        // No Reply regions in the feed.
        press(&mut app, KeyCode::Esc);
        press(&mut app, KeyCode::Esc);
        press(&mut app, KeyCode::Esc);
        assert_eq!(app.mode, Mode::Feed);
        buffer(&mut app, 110, 40);
        assert!(reply_regions(&app).is_empty());
    }

    #[test]
    fn reply_regions_are_only_the_drawn_cells_inside_the_viewport() {
        for width in 8..=60 {
            let (x, w) = main_column(width);
            let height = 16;
            let text = (x + 2)..(x + w).saturating_sub(2);
            let mut app = deep_thread();
            press(&mut app, KeyCode::Enter);
            let mut seen = 0;
            for _ in 0..60 {
                let buf = buffer(&mut app, width, height);
                for (rect, _) in reply_regions(&app) {
                    let why = format!("{width}: {rect:?}");
                    assert!(rect.y >= 4 && rect.y < height - 2, "{why}: in the viewport");
                    assert!(text.contains(&rect.x) && rect.right() <= text.end, "{why}");
                    assert!((1..=5).contains(&rect.width) && rect.height == 1, "{why}");
                    let cells = cut(&buf, rect.x, rect.width, rect.y);
                    assert_eq!(cells, "Reply"[..usize::from(rect.width)], "{why}");
                    seen += 1;
                }
                // Every whole label in the viewport is a region.
                let starts: Vec<_> = reply_regions(&app)
                    .iter()
                    .map(|(r, _)| (r.x, r.y))
                    .collect();
                for at in find_all(&buf, "Reply") {
                    assert!(starts.contains(&at), "{width}: {at:?} has no region");
                }
                press(&mut app, KeyCode::Char('j'));
            }
            assert!(seen > 0 || w < 14, "{width}: some Reply was clickable");
        }
    }

    #[test]
    fn the_mouse_does_nothing_while_the_composer_is_open() {
        let mut app = thread_post();
        press(&mut app, KeyCode::Enter);
        let buf = buffer(&mut app, 110, 24);
        let header = find(&buf, "u/ann");
        let reply = reply_regions(&app)[0].0;
        press(&mut app, KeyCode::Char('r'));
        type_str(&mut app, "draft");
        press(&mut app, KeyCode::Backspace);
        let buf = buffer(&mut app, 110, 24);
        let composer = find(&buf, "Commenting");
        assert!(
            app.hits.as_ref().unwrap().regions.len() > 1,
            "regions are recorded"
        );
        let kinds = [
            MouseEventKind::Down(MouseButton::Left),
            MouseEventKind::Down(MouseButton::Right),
            MouseEventKind::Up(MouseButton::Left),
            MouseEventKind::Drag(MouseButton::Left),
            MouseEventKind::Moved,
            MouseEventKind::ScrollDown,
            MouseEventKind::ScrollUp,
            MouseEventKind::ScrollLeft,
        ];
        let spots = [
            header,
            (reply.x, reply.y),
            composer,
            find(&buf, "⌕"),
            find(&buf, "◎ All"),
            (60, 10),
            (0, 23),
        ];
        let before = (state(&app), app.draft.clone());
        assert_eq!(app.draft, "draf");
        for at in spots {
            for kind in kinds {
                let event = MouseEvent {
                    kind,
                    column: at.0,
                    row: at.1,
                    modifiers: KeyModifiers::NONE,
                };
                assert!(!app.handles_mouse(&event), "{kind:?} at {at:?}");
                app.on_mouse(event);
                assert_eq!(
                    (state(&app), app.draft.clone()),
                    before,
                    "{kind:?} at {at:?}"
                );
            }
        }
        assert_eq!(compose_scroll(&app), 0);
    }

    /// The row of `author`'s header if it is drawn focused inside the post
    /// box's text rows at 110×24 (rows 4 to 21, or 4 to 16 above the
    /// composer).
    fn focused_header_row(buf: &Buffer, author: &str) -> Option<u16> {
        find_all(buf, &format!("u/{author} ·"))
            .into_iter()
            .find(|&(x, y)| (4..22).contains(&y) && is_focus_style(buf, x, y))
            .map(|(_, y)| y)
    }

    #[test]
    fn opening_the_composer_keeps_the_focused_header_visible_and_esc_restores_the_scroll() {
        // At 110×24 the post box shows rows 4 to 21; above the composer, 4 to
        // 16. dan's and fay's headers, at every scroll position: already
        // above the composer, in the last 5 rows, or off screen (fay can't
        // reach the upper rows, the post isn't long enough).
        let mut cases = [0; 3];
        for (steps, author) in [(4, "dan"), (6, "fay")] {
            let focus = |scroll: u16| {
                let mut app = thread_post();
                press(&mut app, KeyCode::Enter);
                (0..steps).for_each(|_| press(&mut app, KeyCode::Char('n')));
                buffer(&mut app, 110, 24);
                assert!(app.thread.focus.is_some());
                app.mode = Mode::Post { scroll };
                let buf = buffer(&mut app, 110, 24);
                (app, buf)
            };
            let max = focus(0).0.hits.unwrap().max_scroll;
            for before in 0..=max {
                let (mut app, buf) = focus(before);
                assert_eq!(scroll(&app), before);
                let was = focused_header_row(&buf, author);
                press(&mut app, KeyCode::Char('r'));
                let buf = buffer(&mut app, 110, 24);
                let now = focused_header_row(&buf, author);
                let why = format!("{author} at scroll {before}, header {was:?} -> {now:?}");
                let now = now.unwrap_or_else(|| panic!("{why}: hidden"));
                assert!(now <= 16, "{why}: under the composer");
                match was {
                    Some(y) if y <= 16 => {
                        assert_eq!((compose_scroll(&app), now), (before, y), "{why}");
                        cases[0] += 1;
                    }
                    Some(y) => {
                        // The least scroll: the header lands on the last row.
                        assert_eq!(now, 16, "{why}");
                        assert_eq!(compose_scroll(&app), before + (y - 16), "{why}");
                        cases[1] += 1;
                    }
                    None => cases[2] += 1,
                }
                type_str(&mut app, "never mind");
                press(&mut app, KeyCode::Esc);
                let buf = buffer(&mut app, 110, 24);
                assert_eq!(scroll(&app), before, "{why}: Esc restores the scroll");
                assert_eq!(focused_header_row(&buf, author), was, "{why}");
            }
        }
        assert!(cases.iter().all(|&n| n > 0) && cases[1] >= 10, "{cases:?}");
    }

    #[test]
    fn opening_the_composer_with_nothing_focused_never_scrolls() {
        let mut app = thread_post();
        press(&mut app, KeyCode::Enter);
        buffer(&mut app, 110, 24);
        let max = app.hits.as_ref().unwrap().max_scroll;
        for before in 0..=max {
            app.mode = Mode::Post { scroll: before };
            buffer(&mut app, 110, 24);
            press(&mut app, KeyCode::Char('r'));
            buffer(&mut app, 110, 24);
            assert_eq!(compose_scroll(&app), before);
            press(&mut app, KeyCode::Esc);
            buffer(&mut app, 110, 24);
            assert_eq!(scroll(&app), before);
        }
    }

    #[test]
    fn clicking_reply_in_the_bottom_rows_keeps_that_header_above_the_composer() {
        let mut app = thread_post();
        press(&mut app, KeyCode::Enter);
        // Scroll until dan's Reply is on the last row of the post box.
        let mut found = None;
        for before in 0..30 {
            app.mode = Mode::Post { scroll: before };
            buffer(&mut app, 110, 24);
            if let Some((rect, _)) = reply_regions(&app)
                .into_iter()
                .find(|(r, p)| *p == vec![1] && r.y == 21)
            {
                found = Some((before, rect));
                break;
            }
        }
        let (before, reply) = found.expect("dan's Reply reaches the last row");
        click(&mut app, (reply.x, reply.y));
        assert_eq!(app.thread.focus, Some(vec![1]));
        let buf = buffer(&mut app, 110, 24);
        assert_eq!(
            focused_header_row(&buf, "dan"),
            Some(16),
            "the least scroll"
        );
        assert_eq!(
            compose_scroll(&app),
            before + 3,
            "header was 2 rows above Reply"
        );
        press(&mut app, KeyCode::Esc);
        buffer(&mut app, 110, 24);
        assert_eq!(scroll(&app), before);
        assert_eq!(app.thread.focus, Some(vec![1]), "still focused");
    }

    // ---- Find in comments ----

    /// One post whose title and body mention "rollback", with comments:
    /// alice (twice in her body), bob (no match) and carol (jalapeño twice)
    /// under her, dan, eight fillers, then zed's at the bottom.
    fn find_post() -> App {
        let mut app = one_post("Rollback postmortem", "We rolled back the rollback.");
        let c = |author, body| data::c(author, 3, 2, body);
        let mut comments = vec![
            c("alice", "Rollback plan? Rollback early.").with(vec![
                c("bob", "no idea").with(vec![c("carol", "Spicy jalapeño dip, JALAPEÑO!")]),
            ]),
            c("dan", "nothing to see"),
        ];
        comments.extend((0..8).map(|_| c("filler", "more words here")));
        comments.push(c("zed", "the last rollback is done"));
        app.posts[0].comments = comments;
        press(&mut app, KeyCode::Enter);
        app
    }

    /// Opens the find bar and types `text`.
    fn find_text(app: &mut App, text: &str) {
        press(app, KeyCode::Char('/'));
        type_str(app, text);
    }

    #[test]
    fn the_find_bar_shows_its_title_the_text_and_the_match_count() {
        for width in [110, 80] {
            let (x, w) = main_column(width);
            let inner = usize::from(w) - 4;
            let line = |n: usize| "─".repeat(n);
            let text_row = |text: &str| format!("│ {text:<inner$} │");
            let title = " Find in comments ";
            let top = format!("╭{title}{}╮", line(usize::from(w) - 2 - title.len()));

            let mut app = find_post();
            press(&mut app, KeyCode::Char('/'));
            let buf = buffer(&mut app, width, 24);
            assert!(rows(&buf)[19].contains("╰──"), "{width}: the post box ends");
            assert_eq!(cut(&buf, x, w, 20), top, "{width}");
            assert_eq!(cut(&buf, x, w, 21), text_row("▏"), "{width}: the cursor");
            let plain = format!("╰{}╯", line(usize::from(w) - 2));
            assert_eq!(cut(&buf, x, w, 22), plain, "{width}: no count yet");
            assert_eq!(
                rows(&buf)[23].trim_end(),
                " type find  enter keep  esc cancel"
            );

            type_str(&mut app, "Rollback");
            let buf = buffer(&mut app, width, 24);
            assert_eq!(cut(&buf, x, w, 21), text_row("Rollback▏"), "{width}");
            let (cx, cy) = find(&buf, "▏");
            assert_eq!((cx, cy, buf[(cx, cy)].fg), (x + 10, 21, ORANGE));
            let count = |k_n: &str| {
                let k_n = format!(" {k_n} ");
                format!("╰{}{k_n}╯", line(usize::from(w) - 2 - k_n.len()))
            };
            assert_eq!(cut(&buf, x, w, 22), count("1/2"), "{width}: alice, zed");
            assert_eq!(cut(&buf, x, w, 20), top, "{width}");

            type_str(&mut app, "zz");
            let buf = buffer(&mut app, width, 24);
            assert_eq!(cut(&buf, x, w, 22), count("0/0"), "{width}: no match");
            press(&mut app, KeyCode::Backspace);
            press(&mut app, KeyCode::Backspace);
            press(&mut app, KeyCode::Char(' '));
            let buf = buffer(&mut app, width, 24);
            assert_eq!(cut(&buf, x, w, 21), text_row("Rollback ▏"), "{width}");
            assert_eq!(cut(&buf, x, w, 22), count("1/2"), "{width}: trimmed");

            // Kept: the bar goes, the active find's hints and toast show.
            press(&mut app, KeyCode::Enter);
            let buf = buffer(&mut app, width, 24);
            assert!(!rows(&buf).join("").contains(title.trim()), "{width}");
            assert_eq!(
                rows(&buf)[23].trim_end(),
                " n/p match  a/z vote comment  enter collapse  / edit find  ? help  esc clear"
            );
            press(&mut app, KeyCode::Char('n'));
            let buf = buffer(&mut app, width, 24);
            assert_eq!(rows(&buf)[23].trim_end(), " ✔ Match 2 of 2");
            let (zx, zy) = find(&buf, "u/zed");
            assert!(
                is_focus_style(&buf, zx, zy),
                "{width}: zed focused, on screen"
            );

            // Reopened with the same text and the cursor at its end, on zed.
            press(&mut app, KeyCode::Char('/'));
            let buf = buffer(&mut app, width, 24);
            assert_eq!(cut(&buf, x, w, 21), text_row("Rollback ▏"), "{width}");
            assert_eq!(cut(&buf, x, w, 22), count("2/2"), "{width}");

            // Too long for the row: its end, so the cursor shows.
            press(&mut app, KeyCode::Esc);
            let long: String = ('a'..='z').cycle().take(MAX_FIND_CHARS).collect();
            find_text(&mut app, &long);
            let buf = buffer(&mut app, width, 24);
            let tail: String = long.chars().skip(MAX_FIND_CHARS - (inner - 1)).collect();
            assert_eq!(
                cut(&buf, x, w, 21),
                text_row(&format!("{tail}▏")),
                "{width}"
            );
            assert_eq!(cut(&buf, x, w, 22), count("0/0"), "{width}");
        }
    }

    #[test]
    fn the_find_highlights_every_occurrence_in_comment_bodies_only() {
        let mut app = find_post();
        find_text(&mut app, "rollback");
        for kept in [false, true] {
            if kept {
                press(&mut app, KeyCode::Enter);
                assert!(app.find.is_some());
            }
            let buf = buffer(&mut app, 110, 40);
            let (x, y) = find(&buf, "Rollback plan? Rollback early.");
            assert_eq!(hits(&buf, x, y, 30), "^^^^^^^^.......^^^^^^^^.......");
            assert_eq!(buf[(x, y)].modifier, Modifier::empty(), "only the colors");
            let (x, y) = find(&buf, "no idea");
            assert_eq!(hits(&buf, x, y, 7), ".......", "a body with no match");
            for plain in [
                "Rollback postmortem",
                "We rolled back the rollback.",
                "u/alice",
            ] {
                let (x, y) = find(&buf, plain);
                let n = plain.chars().count() as u16;
                assert_eq!(hits(&buf, x, y, n), ".".repeat(usize::from(n)), "{plain}");
            }
        }
        // Scrolled down to zed's.
        press(&mut app, KeyCode::Char('p'));
        press(&mut app, KeyCode::Char('G'));
        let buf = buffer(&mut app, 110, 24);
        let (x, y) = find(&buf, "the last rollback is done");
        assert_eq!(hits(&buf, x, y, 25), ".........^^^^^^^^........");

        // Non-ASCII, every occurrence, in the original case.
        let mut app = find_post();
        find_text(&mut app, "JALAPEÑO");
        let buf = buffer(&mut app, 110, 40);
        let (x, y) = find(&buf, "Spicy jalapeño dip, JALAPEÑO!");
        assert_eq!(hits(&buf, x, y, 29), "......^^^^^^^^......^^^^^^^^.");

        // No find: nothing, even with a kept feed search for the same word,
        // which lights up the title and body only.
        let mut app = find_post();
        press(&mut app, KeyCode::Char('q'));
        type_str(&mut app, "/rollback");
        press(&mut app, KeyCode::Enter);
        press(&mut app, KeyCode::Enter);
        let buf = buffer(&mut app, 110, 40);
        let (x, y) = find(&buf, "Rollback postmortem");
        assert_eq!(hits(&buf, x, y, 19), "^^^^^^^^...........");
        let (x, y) = find(&buf, "Rollback plan? Rollback early.");
        assert_eq!(hits(&buf, x, y, 30), ".".repeat(30));
        // And a find next to it: only its own phrase in the bodies.
        find_text(&mut app, "early");
        let buf = buffer(&mut app, 110, 40);
        let (x, y) = find(&buf, "Rollback postmortem");
        assert_eq!(hits(&buf, x, y, 19), "^^^^^^^^...........");
        let (x, y) = find(&buf, "Rollback plan? Rollback early.");
        assert_eq!(hits(&buf, x, y, 30), "........................^^^^^.");

        // Esc clears the find, and its highlights.
        press(&mut app, KeyCode::Esc);
        let buf = buffer(&mut app, 110, 40);
        let (x, y) = find(&buf, "Rollback plan? Rollback early.");
        assert_eq!(hits(&buf, x, y, 30), ".".repeat(30));
    }

    #[test]
    fn find_highlighting_never_changes_the_layout() {
        for width in [110, 60, 40, 30] {
            let mut app = find_post();
            find_text(&mut app, "rollback early");
            press(&mut app, KeyCode::Enter);
            press(&mut app, KeyCode::Char('G'));
            let lit = buffer(&mut app, width, 24);
            let at = (app.mode, app.hits.clone());
            let active = app.find.take();
            let unlit = buffer(&mut app, width, 24);
            // The footer's hints say whether a find is active; the rest is
            // the same text.
            assert_eq!(rows(&lit)[..23], rows(&unlit)[..23], "{width}");
            assert_eq!((app.mode, app.hits.clone()), at, "{width}: the same clamp");
            assert_ne!(lit, unlit, "{width}: only the styles differ");
            app.find = active;
            press(&mut app, KeyCode::Char('g'));
            let lit = buffer(&mut app, width, 24);
            let (x, y) = find(&lit, "early.");
            assert_eq!(
                hits(&lit, x, y, 6),
                "^^^^^.",
                "{width}: alice's body is lit"
            );
        }
        // A match wrapped across two rows is lit on both.
        let mut app = find_post();
        find_text(&mut app, "rollback early");
        let buf = buffer(&mut app, 30, 24);
        let (x, y) = find(&buf, "Rollback plan? Rollback");
        assert_eq!(hits(&buf, x, y, 24), "...............^^^^^^^^.");
        assert_eq!(find(&buf, "early."), (x, y + 1), "wrapped");
        assert_eq!(hits(&buf, x, y + 1, 6), "^^^^^.");
    }

    #[test]
    fn the_post_view_above_the_find_bar_is_a_shorter_viewport() {
        for width in [120, 110, 80, 60, 30, 12] {
            let (x, w) = main_column(width);
            let mut app = find_post();
            type_str(&mut app, "jjjjj");
            find_text(&mut app, "zz");
            let barred = buffer(&mut app, width, 24);
            let Mode::Find { scroll, restore } = app.mode else {
                panic!("the bar is open");
            };
            assert_eq!((scroll, restore), (5, 5), "{width}: nothing focused");
            let max = app.hits.as_ref().unwrap().max_scroll;
            // The same post with the find active and no bar, 3 rows shorter.
            app.mode = Mode::Post { scroll };
            let short = buffer(&mut app, width, 21);
            assert_eq!(app.hits.as_ref().unwrap().max_scroll, max, "{width}");
            for y in 3..20 {
                assert_eq!(
                    cut(&barred, x, w, y),
                    cut(&short, x, w, y),
                    "{width}: row {y}"
                );
            }
            assert_eq!(rows(&barred)[..3], rows(&short)[..3], "{width}: the header");
            if w >= 4 {
                assert_eq!(barred[(x, 20)].symbol(), "╭", "{width}");
                assert_eq!(barred[(x + w - 1, 22)].symbol(), "╯", "{width}");
            }
        }
    }

    #[test]
    fn typing_reveals_the_match_above_the_bar_and_esc_restores_the_scroll() {
        let mut app = find_post();
        type_str(&mut app, "jj");
        buffer(&mut app, 110, 24);
        find_text(&mut app, "last");
        let buf = buffer(&mut app, 110, 24);
        let (x, y) = find(&buf, "u/zed");
        assert!(is_focus_style(&buf, x, y));
        assert!(y < 20, "above the bar, at row {y}");
        assert!(!buf_has(&buf, "u/alice"), "scrolled down to it");
        // The mouse is ignored while the bar is open, on a header too.
        let before = state(&app);
        click(&mut app, (x, y));
        mouse(&mut app, MouseEventKind::ScrollUp, (x, y));
        assert_eq!(state(&app), before);

        press(&mut app, KeyCode::Esc);
        let buf = buffer(&mut app, 110, 24);
        assert_eq!(scroll(&app), 2, "the scroll from before /");
        assert!(buf_has(&buf, "u/alice"));
        assert_eq!(app.thread.focus, None);
    }

    fn buf_has(buf: &Buffer, needle: &str) -> bool {
        !find_all(buf, needle).is_empty()
    }

    #[test]
    fn the_find_bar_draws_inside_tiny_terminals() {
        let mut sizes: Vec<(u16, u16)> = (1..=32)
            .flat_map(|w| (1..=12).map(move |h| (w, h)))
            .collect();
        sizes.extend([(80, 4), (80, 5), (80, 6), (80, 7), (200, 5), (30, 24)]);
        for (width, height) in sizes {
            let mut app = find_post();
            press(&mut app, KeyCode::Char('n'));
            let closed = buffer(&mut app, width, height);
            find_text(&mut app, "rollback");
            let buf = buffer(&mut app, width, height);
            let size = format!("{width}x{height}");
            assert_eq!(buf.area, Rect::new(0, 0, width, height), "{size}");
            assert!(matches!(app.mode, Mode::Find { .. }), "{size}");
            // Never over the header.
            if height >= 4 {
                assert_eq!(rows(&buf)[..3], rows(&closed)[..3], "{size}");
            }
            // The bar keeps the bottom of the column, or all of it.
            let (x, w) = main_column(width);
            let body = height.saturating_sub(4);
            if body > 0 && w > 0 {
                let top = 3 + body - body.min(3);
                assert_eq!(buf[(x, top)].symbol(), "╭", "{size}");
                if height > 4 {
                    assert_eq!(
                        rows(&buf)[usize::from(height - 1)].trim_end(),
                        " type find  enter keep  esc cancel"
                            .chars()
                            .take(usize::from(width))
                            .collect::<String>()
                            .trim_end(),
                        "{size}: the footer"
                    );
                }
            }
            press(&mut app, KeyCode::Enter);
            press(&mut app, KeyCode::Char('n'));
            buffer(&mut app, width, height);
        }
    }

    // ---- Read posts ----

    /// Every cell where `read` and `unread` differ has the same symbol, and
    /// is a title cell: `READ_TITLE` (or the selected row's non-bold orange)
    /// in `read`, bold in `unread`. Returns how many there are.
    fn only_titles_differ(read: &Buffer, unread: &Buffer) -> usize {
        let mut differ = 0;
        for y in 0..read.area.height {
            for x in 0..read.area.width {
                let (r, u) = (&read[(x, y)], &unread[(x, y)]);
                if r == u {
                    continue;
                }
                differ += 1;
                assert_eq!(r.symbol(), u.symbol(), "({x}, {y})");
                assert_eq!(r.bg, u.bg, "({x}, {y}): the background stays");
                assert!(!r.modifier.contains(Modifier::BOLD), "({x}, {y})");
                assert!(u.modifier.contains(Modifier::BOLD), "({x}, {y})");
                assert!(
                    (r.fg, u.fg) == (DIM, Color::White) || (r.fg, u.fg) == (ORANGE, ORANGE),
                    "({x}, {y}): {:?} vs {:?}",
                    r.fg,
                    u.fg
                );
            }
        }
        differ
    }

    fn unread_all(app: &App) -> App {
        let mut unread = App::new();
        unread.posts = app.posts.clone();
        unread.posts.iter_mut().for_each(|p| p.read = false);
        unread.view = app.view.clone();
        unread.selected = app.selected;
        unread.density = app.density;
        unread.query = app.query.clone();
        unread.search = app.search.clone();
        unread
    }

    #[test]
    fn a_read_title_is_muted_on_cards_and_the_selected_card_still_stands_out() {
        let mut app = App::new();
        // The first Home post read with `m`, the second by opening it, and
        // the second selected. The third stays unread.
        press(&mut app, KeyCode::Char('m'));
        press(&mut app, KeyCode::Char('j'));
        press(&mut app, KeyCode::Enter);
        press(&mut app, KeyCode::Esc);
        assert_eq!(app.selected, 1);
        let buf = buffer(&mut app, 110, 40);
        let read_style = |x: u16, y: u16| {
            let cell = &buf[(x, y)];
            (cell.fg, cell.modifier.contains(Modifier::BOLD))
        };
        for (i, read) in [(0, true), (1, true), (2, false)] {
            let title = title_of(&app, i);
            let (x, y) = find(&buf, &title);
            for dx in 0..20 {
                let want = if read {
                    (DIM, false)
                } else {
                    (Color::White, true)
                };
                assert_eq!(read_style(x + dx, y), want, "card {i}, x {}", x + dx);
            }
            // The selected card keeps its orange border and highlighted vote
            // column, read or not.
            let border = (x - 8, y);
            assert_eq!(buf[border].symbol(), "│");
            let (border_fg, votes_bg) = if i == 1 {
                (ORANGE, HIGHLIGHT_BG)
            } else {
                (BORDER, Color::Reset)
            };
            assert_eq!(buf[border].fg, border_fg, "card {i}");
            assert_eq!(buf[(x - 4, y)].bg, votes_bg, "card {i}");
        }
        // Meta, vote column, preview and action row are as unread.
        let unread = buffer(&mut unread_all(&app), 110, 40);
        assert!(only_titles_differ(&buf, &unread) > 40);
        assert_eq!(app.posts.iter().filter(|p| p.read).count(), 2);

        // The post view doesn't change.
        press(&mut app, KeyCode::Enter);
        let post = buffer(&mut app, 110, 24);
        let mut unread = unread_all(&app);
        unread.mode = app.mode;
        assert_eq!(post, buffer(&mut unread, 110, 24));
    }

    #[test]
    fn a_read_title_is_muted_on_compact_rows_and_the_selected_row_still_stands_out() {
        let mut app = compact_app();
        press(&mut app, KeyCode::Char('m'));
        press(&mut app, KeyCode::Char('j'));
        press(&mut app, KeyCode::Enter);
        press(&mut app, KeyCode::Esc);
        app.status = None;
        let buf = buffer(&mut app, 140, 30);
        let style = |x: u16, y: u16| {
            let cell = &buf[(x, y)];
            (cell.fg, cell.bg, cell.modifier.contains(Modifier::BOLD))
        };
        // Rows 6, 7 and 8 hold the first three posts, titles from column 35.
        for x in 35..60 {
            assert_eq!(style(x, 6), (DIM, Color::Reset, false), "read, x {x}");
            assert_eq!(
                style(x, 7),
                (ORANGE, HIGHLIGHT_BG, false),
                "selected and read: orange on the highlight, not bold, x {x}"
            );
            assert_eq!(
                style(x, 8),
                (Color::White, Color::Reset, true),
                "unread, x {x}"
            );
        }
        for x in 22..108 {
            assert_eq!(
                buf[(x, 7)].bg,
                HIGHLIGHT_BG,
                "the whole selected row, x {x}"
            );
        }
        let unread = buffer(&mut unread_all(&app), 140, 30);
        assert!(only_titles_differ(&buf, &unread) > 40);

        // Selecting the unread row: orange and bold, as before.
        press(&mut app, KeyCode::Char('j'));
        let buf = buffer(&mut app, 140, 30);
        assert_eq!(buf[(35, 8)].fg, ORANGE);
        assert!(buf[(35, 8)].modifier.contains(Modifier::BOLD));
        assert_eq!((buf[(35, 7)].fg, buf[(35, 7)].bg), (DIM, Color::Reset));
    }

    #[test]
    fn search_highlights_show_in_a_read_title() {
        let mut app = one_post("Old huge post", "Nothing to see.");
        press(&mut app, KeyCode::Char('m'));
        press(&mut app, KeyCode::Char('/'));
        type_str(&mut app, "HUGE is:read");
        press(&mut app, KeyCode::Enter);
        assert_eq!(app.view, [0]);
        for density in [Density::Card, Density::Compact] {
            app.density = density;
            let buf = buffer(&mut app, 60, 20);
            let (x, y) = find(&buf, "Old huge post");
            assert_eq!(hits(&buf, x, y, 13), "....^^^^.....", "{density:?}");
            // The selected row's title is orange; a card's read title is dim.
            let plain = if density == Density::Card {
                DIM
            } else {
                ORANGE
            };
            for dx in [0, 3, 8, 12] {
                assert_eq!(buf[(x + dx, y)].fg, plain, "{density:?}");
            }
        }
    }

    #[test]
    fn clicking_a_card_or_a_compact_row_marks_it_read_and_mutes_its_title() {
        let mut app = App::new();
        let buf = buffer(&mut app, 110, 24);
        let title = title_of(&app, 1);
        let (x, y) = find(&buf, &title);
        click(&mut app, (x + 3, y));
        assert_eq!((app.mode, app.selected), (Mode::Post { scroll: 0 }, 1));
        assert!(app.posts[app.view[1]].read);
        press(&mut app, KeyCode::Esc);
        let buf = buffer(&mut app, 110, 24);
        assert_eq!(buf[(x + 3, y)].fg, DIM);

        // A card's ▲ and Save don't mark it.
        let first = app.view[0];
        let (x, y) = find(&buf, &title_of(&app, 0));
        click(&mut app, (glyph_x(&buf, "▲", x - 8, y - 1), y - 1));
        assert_eq!(app.posts[first].vote, Vote::Up);
        let buf = buffer(&mut app, 110, 24);
        click(&mut app, find(&buf, "☆ Save   ···"));
        assert!(app.posts[first].saved);
        assert!(!app.posts[first].read && app.mode == Mode::Feed);

        let mut app = compact_app();
        let buf = buffer(&mut app, 110, 24);
        let (_, y) = find(&buf, &title_of(&app, 2));
        // ▲ and ☆ select and act without marking it.
        click(&mut app, (glyph_x(&buf, "▲", 22, y), y));
        let buf = buffer(&mut app, 110, 24);
        click(&mut app, (glyph_x(&buf, "☆", 22, y), y));
        let i = app.view[2];
        assert_eq!((app.posts[i].vote, app.posts[i].saved), (Vote::Up, true));
        assert!(!app.posts[i].read);
        let buf = buffer(&mut app, 110, 24);
        click(&mut app, (75, y));
        assert_eq!((app.mode, app.selected), (Mode::Post { scroll: 0 }, 2));
        assert!(app.posts[i].read);
        press(&mut app, KeyCode::Esc);
        press(&mut app, KeyCode::Char('k'));
        let buf2 = buffer(&mut app, 110, 24);
        let (x, _) = find(&buf, &title_of(&app, 2));
        assert_eq!(buf2[(x, y)].fg, DIM, "muted once it isn't selected");
    }

    #[test]
    fn clicking_a_cards_arrows_or_save_never_marks_it_read() {
        // Cards: the second Home card's ▲, ▼ (flipping, then clearing),
        // ☆ Save and ★ Saved, rendering between clicks as the event loop does.
        let mut app = App::new();
        let i = app.view[1];
        let base = app.posts[i].score;
        let card = |app: &mut App| {
            let buf = buffer(app, 110, 30);
            let (x, y) = find(&buf, &title_of(app, 1));
            let up = (glyph_x(&buf, "▲", x - 8, y - 1), y - 1);
            let down = (glyph_x(&buf, "▼", x - 8, y + 1), y + 1);
            // The second card's action row: the second Save label on screen.
            let save = find_all(&buf, "Save")
                .into_iter()
                .filter(|&(sx, _)| sx > x)
                .nth(1)
                .expect("the second card's Save label");
            (buf, up, down, (save.0 - 2, save.1))
        };
        for (what, at, vote, score, saved) in [
            ("▲", 0, Vote::Up, base + 1, false),
            ("▼", 1, Vote::Down, base - 1, false),
            ("▼ again", 1, Vote::None, base, false),
            ("☆ Save", 2, Vote::None, base, true),
            ("★ Saved", 2, Vote::None, base, false),
        ] {
            let (_, up, down, save) = card(&mut app);
            click(&mut app, [up, down, save][at]);
            let post = &app.posts[i];
            assert_eq!(
                (app.mode, app.selected, post.vote, post.score, post.saved),
                (Mode::Feed, 1, vote, score, saved),
                "card {what}"
            );
            assert!(!post.read, "card {what} doesn't mark it read");
        }
        // The control: a click on the card itself opens it and marks it.
        let (buf, ..) = card(&mut app);
        let title = find(&buf, &title_of(&app, 1));
        click(&mut app, title);
        assert_eq!(app.mode, Mode::Post { scroll: 0 });
        assert!(app.posts[i].read);

        // Compact rows: the third row's ▲, ▼, ☆ and ★.
        let mut app = compact_app();
        let i = app.view[2];
        let base = app.posts[i].score;
        for (what, glyph, vote, score, saved) in [
            ("▲", "▲", Vote::Up, base + 1, false),
            ("▼", "▼", Vote::Down, base - 1, false),
            ("☆", "☆", Vote::Down, base - 1, true),
            ("★", "★", Vote::Down, base - 1, false),
        ] {
            let buf = buffer(&mut app, 110, 24);
            let (_, y) = find(&buf, &title_of(&app, 2));
            click(&mut app, (glyph_x(&buf, glyph, 22, y), y));
            let post = &app.posts[i];
            assert_eq!(
                (app.mode, app.selected, post.vote, post.score, post.saved),
                (Mode::Feed, 2, vote, score, saved),
                "row {what}"
            );
            assert!(!post.read, "row {what} doesn't mark it read");
        }
        let buf = buffer(&mut app, 110, 24);
        let (_, y) = find(&buf, &title_of(&app, 2));
        click(&mut app, (75, y));
        assert_eq!(app.mode, Mode::Post { scroll: 0 });
        assert!(app.posts[i].read);
    }

    // ---- Create a post ----

    /// The form's footer, trimmed.
    const CREATE_FOOTER: &str = " ↓/↑ group  tab title/body  enter post  esc cancel";

    /// Opens the form with `C`, types `title`, and `body` after a Tab.
    fn fill_form(app: &mut App, title: &str, body: &str) {
        press(app, KeyCode::Char('C'));
        type_str(app, title);
        press(app, KeyCode::Tab);
        type_str(app, body);
    }

    /// Posts `title` and `body` from the feed, and goes back to the feed.
    fn post_and_back(app: &mut App, title: &str, body: &str) {
        fill_form(app, title, body);
        press(app, KeyCode::Enter);
        press(app, KeyCode::Esc);
        assert_eq!(app.mode, Mode::Feed);
    }

    fn is_cursor(buf: &Buffer, x: u16, y: u16) -> bool {
        buf[(x, y)].symbol() == "▏" && buf[(x, y)].fg == ORANGE
    }

    #[test]
    fn the_form_replaces_the_feed_column_at_110_and_80_columns() {
        for width in [110, 80] {
            let mut app = App::new();
            let feed = buffer(&mut app, width, 24);
            press(&mut app, KeyCode::Char('C'));
            type_str(&mut app, "Hello ñ");
            let buf = buffer(&mut app, width, 24);
            let (x, w) = main_column(width);
            let why = format!("{width}x24");

            // The header, nav and sidebar are as in the feed, cell for cell.
            for y in 0..23 {
                for cx in (0..width).filter(|&cx| cx < x || cx >= x + w) {
                    assert_eq!(buf[(cx, y)], feed[(cx, y)], "{why}: ({cx}, {y})");
                }
            }
            assert_eq!(rows(&buf)[23].trim_end(), CREATE_FOOTER, "{why}");
            assert!(CREATE_FOOTER.chars().count() < 80);

            // The group box, the Title field (focused) and the Body field.
            let row = |y: u16| cut(&buf, x, w, y);
            assert!(row(3).starts_with("╭ Create a post ─"), "{why}: {}", row(3));
            let group = row(4);
            assert!(
                group.starts_with("│ Post to w/Engineering "),
                "{why}: {group}"
            );
            assert!(group.ends_with(" ↓/↑ change │"), "{why}: {group}");
            assert!(row(5).starts_with('╰'));
            assert!(row(6).starts_with("╭ Title ─"), "{why}: {}", row(6));
            assert_eq!(
                row(7).trim_end(),
                format!("│ Hello ñ▏{}│", " ".repeat(usize::from(w) - 11))
            );
            assert!(
                is_cursor(&buf, x + 9, 7),
                "{why}: the cursor after the text"
            );
            assert!(row(8).trim_matches(['│', ' ']).is_empty());
            assert!(row(9).ends_with("─ 7/300 ╯"), "{why}: chars: {}", row(9));
            assert!(row(10).starts_with("╭ Body (optional) ─"), "{why}");
            assert!(row(11).starts_with("│  "), "{why}: empty, no cursor");
            assert!(row(22).ends_with("─ 0/2000 ╯"), "{why}: {}", row(22));
            assert_eq!(buf[(x, 6)].fg, ORANGE, "{why}: focused");
            assert_eq!(buf[(x, 10)].fg, BORDER, "{why}: not focused");
            let cursors = (0..width)
                .flat_map(|cx| (0..24).map(move |y| (cx, y)))
                .filter(|&(cx, y)| is_cursor(&buf, cx, y))
                .count();
            assert_eq!(cursors, 1, "{why}: only the focused field has one");

            // Tab: the body takes the focus and the cursor; its text wraps,
            // and a long one shows its last rows, the cursor on the last.
            press(&mut app, KeyCode::Tab);
            let body: String = (0..300).map(|n| format!("w{n} ")).collect::<String>();
            let body = body.trim_end();
            type_str(&mut app, body);
            press(&mut app, KeyCode::Down);
            let buf = buffer(&mut app, width, 24);
            let row = |y: u16| cut(&buf, x, w, y);
            assert!(row(4).starts_with("│ Post to w/RemoteWork "), "{why}: ↓");
            assert_eq!(
                row(7).trim_end(),
                format!("│ Hello ñ {}│", " ".repeat(usize::from(w) - 11))
            );
            assert_eq!(buf[(x, 6)].fg, BORDER, "{why}");
            assert_eq!(buf[(x, 10)].fg, ORANGE, "{why}");
            let count = body.chars().count();
            assert!(count > 1000);
            assert!(
                row(22).ends_with(&format!("─ {count}/2000 ╯")),
                "{why}: {}",
                row(22)
            );
            let (wrapped, cursor) = draft_rows(body, usize::from(w) - 4);
            assert!(wrapped.len() > 11, "{why}: taller than its 11 rows");
            let shown: Vec<String> = (11..22)
                .map(|y| {
                    row(y)
                        .chars()
                        .skip(2)
                        .take(usize::from(w) - 4)
                        .collect::<String>()
                })
                .map(|text| text.trim_end().to_owned())
                .collect();
            let last: Vec<String> = wrapped[wrapped.len() - 11..]
                .iter()
                .map(|r| r.trim_end().to_owned())
                .collect();
            assert_eq!(shown[..10], last[..10], "{why}: the last rows");
            assert!(shown[10].starts_with(&last[10]), "{why}");
            assert!(shown[10].ends_with("▏"), "{why}: {}", shown[10]);
            assert!(is_cursor(&buf, x + 2 + cursor as u16, 21), "{why}");
            assert!(shown.concat().contains("w299"), "{why}: the end is visible");
        }
    }

    #[test]
    fn the_form_draws_on_tiny_terminals() {
        let mut app = App::new();
        fill_form(
            &mut app,
            &"title words ".repeat(20),
            &"body words ".repeat(150),
        );
        let sizes = (1..=32).flat_map(|w| (1..=12).map(move |h| (w, h))).chain([
            (30, 8),
            (80, 4),
            (80, 5),
            (80, 7),
            (200, 4),
            (30, 24),
        ]);
        for (width, height) in sizes {
            for _ in 0..2 {
                press(&mut app, KeyCode::Tab);
                let buf = buffer(&mut app, width, height);
                assert_eq!(app.mode, Mode::Create, "{width}x{height}");
                if height >= 6 && width >= 20 {
                    assert!(rows(&buf).concat().contains("Create"), "{width}x{height}");
                }
            }
        }
        // 30x8: no nav or sidebar, the group box and part of the Title field.
        let buf = buffer(&mut app, 30, 8);
        let shown = rows(&buf);
        assert!(shown[3].starts_with("╭ Create a post ─"), "{}", shown[3]);
        assert!(
            shown[4].starts_with("│ Post to w/Engineering"),
            "{}",
            shown[4]
        );
        assert!(shown[6].starts_with("╭ Title ─"), "{}", shown[6]);
    }

    #[test]
    fn your_post_card_and_compact_row_look_like_any_other() {
        let mut app = App::new();
        post_and_back(&mut app, "Hello there", "Some body words");
        assert_eq!(app.feed, Feed::Group(0));
        let i = app.view[0];
        let post = app.posts[i].clone();
        assert_eq!(
            meta_text(&app, &post, 60),
            "w/Engineering · Posted by u/you · just now",
            "no flair tag"
        );
        let buf = buffer(&mut app, 110, 24);
        let (x, y) = find(&buf, "w/Engineering · Posted by u/you · just now");
        let after = cut(&buf, x + 42, 78 - x - 42, y);
        let after = after.split('│').next().unwrap();
        assert!(after.trim().is_empty(), "nothing after the age: {after:?}");
        let (tx, ty) = find(&buf, "Hello there");
        assert_eq!(ty, y + 1);
        assert_eq!(buf[(tx, ty)].style().fg, Some(DIM), "read: you wrote it");
        let (_, by) = find(&buf, "Some body words");
        assert_eq!(by, y + 2);
        assert!(rows(&buf)[usize::from(y + 3)].contains("▤ 0 Comments   ↗ Share   ☆ Save"));
        let (sx, sy) = find(&buf, "▲");
        assert_eq!(buf[(sx, sy)].fg, ORANGE, "upvoted by you");
        assert_eq!(cut(&buf, sx, 1, sy + 1), "1");
        assert_eq!(buf[(sx, sy + 1)].fg, ORANGE);

        press(&mut app, KeyCode::Char('v'));
        let text = row_text(&app, &post, 140);
        assert!(text.starts_with(" ▲     1 ▼ ☆ Hello there   "), "{text}");
        assert!(
            text.ends_with("   w/Engineering · just now · ▤ 0"),
            "{text}"
        );
        assert_eq!(text.chars().count(), 139, "a blank column before the edge");
        let buf = buffer(&mut app, 110, 24);
        let row = &rows(&buf)[6];
        assert!(row.contains("▲     1 ▼ ☆ Hello there"), "{row}");
        assert!(row.contains("just now · ▤ 0"), "{row}");
    }

    #[test]
    fn your_post_view_shows_its_body_or_no_body_at_all() {
        let mut app = App::new();
        fill_form(&mut app, "With a body", "The body text");
        press(&mut app, KeyCode::Enter);
        let shown = rows(&buffer(&mut app, 110, 24));
        let at = |needle: &str| shown.iter().position(|r| r.contains(needle)).unwrap();
        assert_eq!(at("The body text"), at("With a body") + 2);
        assert_eq!(at("▲ 1 ▼"), at("The body text") + 2);
        assert!(shown[at("▲ 1 ▼")].contains("▤ 0 Comments"));
        assert!(shown[3].contains("Post created") || shown[23].contains("Post created"));

        press(&mut app, KeyCode::Esc);
        fill_form(&mut app, "No body", "   ");
        press(&mut app, KeyCode::Enter);
        assert_eq!(&*app.selected_post().unwrap().body, "");
        let shown = rows(&buffer(&mut app, 110, 24));
        let at = |needle: &str| shown.iter().position(|r| r.contains(needle)).unwrap();
        assert_eq!(at("▲ 1 ▼"), at("No body") + 2, "one blank row between");
        let blank: String = shown[at("No body") + 1].chars().skip(22).take(56).collect();
        assert!(blank.trim_matches(['│', ' ']).is_empty(), "{blank:?}");
        assert!(shown[at("▲ 1 ▼") + 1].contains('─'), "then the rule");
        assert_eq!(shown[23].trim_end(), " ✔ Post created");
    }

    #[test]
    fn create_post_is_clickable_on_exactly_its_drawn_cells() {
        for feed in [
            Feed::Home,
            Feed::Popular,
            Feed::All,
            Feed::Saved,
            Feed::Hidden,
        ] {
            let mut app = App::new();
            go_to(&mut app, feed);
            let buf = buffer(&mut app, 110, 24);
            let (x, y) = find(&buf, "Create Post");
            let (left, right) = (x - 1, x + 11);
            for cx in left - 3..=right + 3 {
                let drawn = buf[(cx, y)].bg == ORANGE;
                assert_eq!(drawn, (left..=right).contains(&cx), "{feed:?} {cx}");
                let region = region_at(&app, (cx, y)) == Some(Target::CreatePost);
                assert_eq!(region, drawn, "{feed:?}: ({cx}, {y})");
            }
            for cy in [y - 1, y + 1] {
                assert_eq!(region_at(&app, (x, cy)), None, "{feed:?}");
            }
            let regions = app.hits.as_ref().unwrap().regions.iter();
            let buttons: Vec<Rect> = regions
                .filter(|(_, t)| *t == Target::CreatePost)
                .map(|(r, _)| *r)
                .collect();
            assert_eq!(buttons, [Rect::new(left, y, 13, 1)], "{feed:?}");

            for cx in [left, right] {
                let before = format!("{:?}", (app.feed, &app.view, app.selected, app.sort));
                click(&mut app, (cx, y));
                assert_eq!(app.mode, Mode::Create, "{feed:?} {cx}");
                assert_eq!(app.form.group, 0, "Engineering, the first joined");
                buffer(&mut app, 110, 24);
                press(&mut app, KeyCode::Esc);
                let after = format!("{:?}", (app.feed, &app.view, app.selected, app.sort));
                assert_eq!(after, before, "{feed:?}");
                buffer(&mut app, 110, 24);
            }
            click(&mut app, (left - 1, y));
            assert_eq!(app.mode, Mode::Feed, "{feed:?}: just beside it");
        }
    }

    #[test]
    fn the_join_button_and_stale_create_post_regions_open_nothing() {
        // A group feed: its About box's Join button is no click target.
        let mut app = App::new();
        press(&mut app, KeyCode::Char('['));
        let buf = buffer(&mut app, 110, 24);
        let (x, y) = find(&buf, " Joined ");
        assert!(!rows(&buf).concat().contains("Create Post"));
        let regions = &app.hits.as_ref().unwrap().regions;
        assert!(regions.iter().all(|(_, t)| *t != Target::CreatePost));
        for cx in x..x + 8 {
            click(&mut app, (cx, y));
            assert_eq!((app.mode, app.status), (Mode::Feed, None), "{cx}");
        }

        // Before the first frame.
        let mut app = App::new();
        let buf = buffer(&mut App::new(), 110, 24);
        let at = find(&buf, "Create Post");
        click(&mut app, at);
        assert_eq!(app.mode, Mode::Feed);

        // After it stopped being drawn: a feed change with no frame since,
        // and a frame too narrow for the sidebar.
        buffer(&mut app, 110, 24);
        assert_eq!(region_at(&app, at), Some(Target::CreatePost));
        press(&mut app, KeyCode::Char('['));
        click(&mut app, at);
        assert_eq!(app.mode, Mode::Feed, "the region is from Home");
        press(&mut app, KeyCode::Char(']'));
        buffer(&mut app, 80, 24);
        assert_eq!(region_at(&app, at), None);
        click(&mut app, at);
        assert_eq!(app.mode, Mode::Feed, "no sidebar at 80 columns");

        // In the post view the button is drawn, and a click does nothing.
        press(&mut app, KeyCode::Enter);
        buffer(&mut app, 110, 24);
        assert_eq!(region_at(&app, at), Some(Target::CreatePost));
        click(&mut app, at);
        assert_eq!(app.mode, Mode::Post { scroll: 0 });

        // With the form open the button is still drawn, and ignored.
        press(&mut app, KeyCode::Esc);
        press(&mut app, KeyCode::Char('C'));
        type_str(&mut app, "x");
        buffer(&mut app, 110, 24);
        let event = MouseEvent {
            kind: MouseEventKind::Down(MouseButton::Left),
            column: at.0,
            row: at.1,
            modifiers: KeyModifiers::NONE,
        };
        assert!(!app.handles_mouse(&event));
        click(&mut app, at);
        assert_eq!((app.mode, app.form.title.as_str()), (Mode::Create, "x"));
    }

    #[test]
    fn the_button_is_a_region_only_where_short_terminals_draw_it() {
        let mut app = App::new();
        for height in 4..=40 {
            let buf = buffer(&mut app, 110, height);
            let drawn = find_all(&buf, "Create Post");
            let regions: Vec<Rect> = app
                .hits
                .as_ref()
                .unwrap()
                .regions
                .iter()
                .filter(|(_, t)| *t == Target::CreatePost)
                .map(|(r, _)| *r)
                .collect();
            match drawn[..] {
                [] => assert_eq!(regions, [], "{height}"),
                [(x, y)] => {
                    assert_eq!(regions, [Rect::new(x - 1, y, 13, 1)], "{height}");
                    assert_eq!(cut(&buf, x - 1, 13, y), " Create Post ");
                }
                _ => panic!("{height}: {drawn:?}"),
            }
            assert_eq!(drawn.is_empty(), height < 12, "{height}");
        }
    }

    #[test]
    fn the_form_has_its_own_footer_on_every_feed_in_both_views() {
        let mut app = App::new();
        app.posts[0].saved = true;
        let footer = |app: &mut App| rows(&buffer(app, 80, 24))[23].trim_end().to_owned();
        for _ in 0..5 + app.groups.len() {
            for _ in 0..2 {
                press(&mut app, KeyCode::Char('v'));
                press(&mut app, KeyCode::Esc);
                let plain = footer(&mut app);
                press(&mut app, KeyCode::Char('C'));
                let form = footer(&mut app);
                assert_eq!(form, CREATE_FOOTER, "{:?}", app.feed);
                assert!(form.chars().count() < 80);
                type_str(&mut app, "?q");
                assert_eq!(footer(&mut app), form, "typing keeps it");
                press(&mut app, KeyCode::Tab);
                assert_eq!(footer(&mut app), form);
                press(&mut app, KeyCode::Esc);
                assert_eq!(footer(&mut app), plain, "{:?}: Esc", app.feed);
            }
            press(&mut app, KeyCode::Char(']'));
        }
        // With a kept search, Esc brings its set back.
        type_str(&mut app, "/dead");
        press(&mut app, KeyCode::Enter);
        let kept = footer(&mut app);
        press(&mut app, KeyCode::Char('C'));
        assert_eq!(footer(&mut app), CREATE_FOOTER);
        press(&mut app, KeyCode::Esc);
        assert_eq!(footer(&mut app), kept);
        assert!(
            !CREATE_HINTS.iter().any(|(key, _)| *key == "?"),
            "? is typed"
        );
    }

    #[test]
    fn the_help_lists_c_the_button_and_the_form() {
        let mut app = App::new();
        press(&mut app, KeyCode::Char('?'));
        let lines = help_text(&app, usize::MAX);
        let line = |start: &str| {
            lines
                .iter()
                .find(|l| l.starts_with(start))
                .unwrap_or_else(|| panic!("{start:?} in {lines:#?}"))
                .clone()
        };
        assert!(line("  C ").ends_with("create a post"));
        assert!(line("  click Create ").ends_with("write a post, like C"));
        let form = lines.iter().position(|l| l == "Create a post").unwrap();
        let section: Vec<&String> = lines[form..].iter().take_while(|l| !l.is_empty()).collect();
        for key in ["type", "↓/↑", "Tab, Shift-Tab", "Backspace", "enter", "esc"] {
            assert!(
                section.iter().any(|l| l.starts_with(&format!("  {key} "))),
                "{key}: {section:#?}"
            );
        }
        // The new rows fit the box's 67 columns, so nothing wraps at 80.
        assert_eq!(help_width() + 4, 67);
    }

    #[test]
    fn the_forms_glyphs_are_one_cell_wide() {
        let mut app = App::new();
        fill_form(&mut app, "t", "b");
        let text = rows(&buffer(&mut app, 110, 24)).concat();
        for needle in [
            " Create a post ",
            "Post to ",
            "↓/↑ change",
            " Title ",
            " Body (optional) ",
        ] {
            assert!(text.contains(needle), "{needle}");
            assert_eq!(
                Line::raw(needle).width(),
                needle.chars().count(),
                "{needle}"
            );
        }
        for ch in ['↓', '↑', '▏'] {
            assert_eq!(Span::raw(ch.to_string()).width(), 1, "{ch}");
        }
    }

    #[test]
    fn a_card_with_no_body_has_no_blank_preview_row() {
        let mut app = App::new();
        post_and_back(&mut app, "Title only", "  ");
        let post = app.posts[app.view[0]].clone();
        assert!(post.body.is_empty());
        assert_eq!(preview(&post, 40), Vec::<(String, usize)>::new());
        // Border, meta, title, action row, border: the vote column's 3 rows.
        assert_eq!(card_height(&post, 40), 5);
        for width in [80, 110] {
            let buf = buffer(&mut app, width, 24);
            let (_, y) = find(&buf, "Title only");
            let shown = rows(&buf);
            let card = &shown[usize::from(y - 2)..=usize::from(y + 2)];
            assert!(card[0].contains('╭'), "{width}: {card:#?}");
            assert!(card[1].contains("u/you · just now"), "{width}: {card:#?}");
            assert!(card[3].contains("▼   ▤ 0 Comments"), "{width}: {card:#?}");
            assert!(card[4].contains('╰'), "{width}: {card:#?}");
            // The arrows stay on the vote column and still vote.
            let (x, _) = find(&buf, "▼   ▤ 0 Comments");
            assert_eq!(
                region_at(&app, (x, y + 1)),
                Some(Target::Vote(0, Vote::Down))
            );
        }
        // A seed post's card is unchanged: two preview rows.
        let seed = App::new();
        assert_eq!(preview(&seed.posts[0], 40).len(), 2);
    }

    #[test]
    fn a_post_at_both_limits_draws_whole_at_80_and_110_columns() {
        let title: String =
            (0..40).map(|n| format!("title{n:02} ")).collect::<String>()[..299].to_owned() + "Z";
        let body: String =
            (0..250).map(|n| format!("body{n:03} ")).collect::<String>()[..1999].to_owned() + "Q";
        assert_eq!((title.chars().count(), body.chars().count()), (300, 2000));
        let mut app = App::new();
        fill_form(&mut app, &title, &body);
        type_str(&mut app, "more");
        press(&mut app, KeyCode::BackTab);
        type_str(&mut app, "more");
        assert_eq!((app.form.title.len(), app.form.body.len()), (300, 2000));
        for width in [80, 110] {
            let (x, w) = main_column(width);
            let buf = buffer(&mut app, width, 24);
            let row = |y: u16| cut(&buf, x, w, y);
            assert!(row(9).ends_with("─ 300/300 ╯"), "{width}: {}", row(9));
            assert!(row(22).ends_with("─ 2000/2000 ╯"), "{width}: {}", row(22));
            assert!(
                row(8).contains("titZ▏"),
                "{width}: the title's end, the cursor"
            );
            assert!(row(21).contains("body249Q"), "{width}: the body's end");
        }
        press(&mut app, KeyCode::Tab);
        let buf = buffer(&mut app, 80, 24);
        assert!(
            cut(&buf, 22, 58, 21).contains("body249Q▏"),
            "the body's cursor"
        );

        press(&mut app, KeyCode::Enter);
        for width in [80, 110] {
            // The post view: the whole title, then the body down to its end.
            let buf = buffer(&mut app, width, 24);
            assert!(rows(&buf)[6].contains("title00"), "{width}");
            press(&mut app, KeyCode::Char('G'));
            let shown = rows(&buffer(&mut app, width, 24));
            let end = shown.iter().position(|r| r.contains("body249Q")).unwrap();
            assert!(shown[end + 2].contains("▲ 1 ▼"), "{width}");
            press(&mut app, KeyCode::Char('g'));
        }
        press(&mut app, KeyCode::Esc);
        for width in [80, 110] {
            // The card: every title row, two preview rows, the action row and
            // the bottom border, all on screen, nothing past the column.
            let (x, w) = main_column(width);
            let buf = buffer(&mut app, width, 24);
            let shown: Vec<String> = (0..24).map(|y| cut(&buf, x, w, y)).collect();
            let top = shown
                .iter()
                .position(|r| r.contains("u/you · just now"))
                .unwrap();
            let height = usize::from(card_height(
                &app.posts[app.view[0]],
                usize::from(w) - usize::from(VOTE_WIDTH) - 4,
            ));
            assert!(top - 1 + height <= 23, "{width}: the card fits");
            let card = &shown[top - 1..top - 1 + height];
            assert!(card[0].starts_with('╭') && card[height - 1].starts_with('╰'));
            assert!(
                card.iter().any(|r| r.contains("titZ")),
                "{width}: {card:#?}"
            );
            assert!(card[height - 3].contains("… "), "{width}: {card:#?}");
            assert!(card[height - 2].contains("▤ 0 Comments"), "{width}");
            for r in card {
                assert!(
                    r.starts_with(['╭', '│', '╰']) && r.ends_with(['╮', '│', '╯']),
                    "{r}"
                );
            }
        }
        press(&mut app, KeyCode::Char('v'));
        for width in [80, 110] {
            let (x, w) = main_column(width);
            let buf = buffer(&mut app, width, 24);
            let row = cut(&buf, x, w, 6);
            assert!(row.starts_with(" ▲     1 ▼ ☆ title00 "), "{width}: {row}");
            assert!(row.contains("…  just now · ▤ 0"), "{width}: {row}");
        }
    }

    #[test]
    fn the_form_fills_the_feed_column_as_the_nav_and_sidebar_come_and_go() {
        let mut app = App::new();
        fill_form(
            &mut app,
            "A title long enough to wrap onto a second row here, maybe",
            "b",
        );
        for width in [60, 69, 70, 99, 100, 109, 110] {
            let (x, w) = main_column(width);
            let buf = buffer(&mut app, width, 24);
            let why = format!("{width}x24");
            for (y, left, right) in [
                (3, '╭', '╮'),
                (5, '╰', '╯'),
                (6, '╭', '╮'),
                (9, '╰', '╯'),
                (10, '╭', '╮'),
                (22, '╰', '╯'),
            ] {
                assert_eq!(buf[(x, y)].symbol(), left.to_string(), "{why} ({x}, {y})");
                assert_eq!(
                    buf[(x + w - 1, y)].symbol(),
                    right.to_string(),
                    "{why} ({y})"
                );
            }
            let group = cut(&buf, x, w, 4);
            assert!(
                group.starts_with("│ Post to w/Engineering ") && group.ends_with(" ↓/↑ change │"),
                "{why}: {group}"
            );
            assert!(rows(&buf)[0].starts_with("╭"), "{why}: the header");
            assert_eq!(
                rows(&buf)[3].contains("╭ Home "),
                width >= 100,
                "{why}: the sidebar"
            );
            assert_eq!(
                rows(&buf)[4].contains("⌂ Home"),
                width >= 70,
                "{why}: the nav"
            );
        }
    }

    // ---- Profiles ----

    const PROFILE_POSTS_FOOTER: &str =
        " j/k move  t comments  enter open  a/z vote  s save  v view  ? help  esc back";
    const PROFILE_COMMENTS_FOOTER: &str =
        " j/k move  t posts  enter open  a/z vote  ? help  esc back";

    fn footer_of(buf: &Buffer) -> String {
        rows(buf).last().expect("rows").trim_end().to_owned()
    }

    fn profile_spot(app: &App) -> app::Spot {
        app.profile_spot().expect("a profile is open")
    }

    /// The profile of the author of the post whose title starts with `title`,
    /// opened from the feed with a search for it.
    fn profile_of(title: &str) -> App {
        let mut app = App::new();
        press(&mut app, KeyCode::Char(']'));
        press(&mut app, KeyCode::Char(']'));
        press(&mut app, KeyCode::Char('/'));
        type_str(&mut app, &format!("\"{title}\""));
        press(&mut app, KeyCode::Enter);
        assert_eq!(app.view.len(), 1, "{title}");
        press(&mut app, KeyCode::Char('u'));
        assert_eq!(app.mode, Mode::Profile);
        app
    }

    #[test]
    fn the_profile_draws_both_tabs_in_both_views_at_80_and_110() {
        for width in [80, 110] {
            for density in [Density::Card, Density::Compact] {
                let mut app = App::new();
                if density == Density::Compact {
                    press(&mut app, KeyCode::Char('v'));
                }
                let feed = buffer(&mut app, width, 24);
                press(&mut app, KeyCode::Char('u'));
                let buf = buffer(&mut app, width, 24);
                let why = format!("{width} {density:?}");
                let (shown, before) = (rows(&buf), rows(&feed));
                assert_eq!(shown[..3], before[..3], "{why}: the header stays");
                let from = |row: &str, x: usize| row.chars().skip(x).collect::<String>();
                let upto = |row: &str, x: usize| row.chars().take(x).collect::<String>();
                assert_eq!(
                    upto(&shown[3], 22),
                    upto(&before[3], 22),
                    "{why}: the nav stays"
                );
                assert_eq!(find(&buf, "╭ u/dana_k ─"), (22, 3), "{why}");
                assert_eq!(find(&buf, " Posts 1   Comments 4 "), (23, 4), "{why}");
                // The active tab looks like the active sort tab.
                let active = &buf[(24, 4)];
                assert_eq!(active.fg, ORANGE, "{why}");
                assert!(
                    active
                        .modifier
                        .contains(Modifier::BOLD | Modifier::UNDERLINED)
                );
                assert_eq!(buf[(34, 4)].fg, DIM, "{why}: Comments");
                assert_eq!(footer_of(&buf), PROFILE_POSTS_FOOTER, "{why}");
                assert!(PROFILE_POSTS_FOOTER.chars().count() < 80);
                match density {
                    Density::Card => {
                        find(&buf, "w/Engineering · u/dana_k · 3h ago");
                        find(&buf, "▤ 194 Comments");
                        // The selected card's border is orange.
                        assert_eq!(buf[(22, 6)].fg, ORANGE, "{why}");
                    }
                    Density::Compact => {
                        let (x, y) = find(&buf, "We deleted 40k");
                        assert_eq!((x, y), (35, 6), "{why}: as in the feed");
                        assert_eq!(buf[(x, y)].bg, HIGHLIGHT_BG, "{why}: selected");
                        let (_, w) = main_column(width);
                        let row =
                            |r: &str| from(r, 22).chars().take(usize::from(w)).collect::<String>();
                        assert_eq!(row(&shown[6]), row(&before[6]), "{why}: the same row");
                    }
                }
                if width == 110 {
                    assert_eq!(find(&buf, "╭ u/dana_k ──"), (22, 3));
                    assert_eq!(find_all(&buf, "╭ u/dana_k ─")[1], (78, 3), "the About box");
                    find(&buf, "1.2k post karma");
                    find(&buf, "708 comment karma");
                    find(&buf, "1 post · 4 comments");
                    find(&buf, "╭ Trending today");
                    assert!(!rows(&buf).join("\n").contains("Create Post"));
                } else {
                    assert!(!rows(&buf).join("\n").contains("post karma"));
                }

                // The Comments tab, its last entry selected and whole.
                press(&mut app, KeyCode::Char('t'));
                press(&mut app, KeyCode::Char('G'));
                let buf = buffer(&mut app, width, 24);
                assert_eq!(footer_of(&buf), PROFILE_COMMENTS_FOOTER, "{why}");
                assert_eq!(buf[(34, 4)].fg, ORANGE, "{why}: Comments active");
                assert_eq!(buf[(24, 4)].fg, DIM, "{why}");
                let spot = profile_spot(&app);
                assert_eq!(spot.selected, 3);
                assert!(spot.offset > 0 && spot.offset <= 3, "{why}: {spot:?}");
                let (x, y) = find(&buf, "Nondeterminism: the gift that keeps on giving.");
                assert_eq!(buf[(22, y - 2)].symbol(), "│");
                assert_eq!(buf[(22, y - 3)].symbol(), "╭");
                assert_eq!(buf[(22, y - 3)].fg, ORANGE, "{why}: selected");
                assert_eq!(buf[(22, y + 1)].symbol(), "╰", "{why}: whole");
                assert!(y + 1 < 23, "{why}");
                assert_eq!(x, 24);
                let (_, top) = find(&buf, "▲ 230 ▼ · 21h ago");
                assert_eq!(top, y - 1);
                find(&buf, "w/Engineering · This test has failed 1 in 300 runs");
                assert!(rows(&buf)[usize::from(y - 2)].contains('…'), "{why}: cut");

                press(&mut app, KeyCode::Char('g'));
                let buf = buffer(&mut app, width, 24);
                let (_, y) = find(&buf, "Next goal: delete the code that deletes the code.");
                assert_eq!(y, 9, "{why}: back at the top");
                assert_eq!(find(&buf, "▲ 120 ▼ · 2h ago").1, 8);
                assert_eq!(buf[(22, 6)].fg, ORANGE, "{why}");
            }
        }
    }

    #[test]
    fn a_comment_entry_cuts_its_body_to_two_rows_and_shows_the_vote() {
        let mut app = profile_of("Postmortem of the week");
        let author = app.profile.as_ref().unwrap().author;
        assert_eq!(author, "postmortem_pat");
        // Give them a long comment, voted down.
        let long = "word ".repeat(60);
        app.posts[0].comments[0].replies.push(data::Comment {
            author,
            body: long.into(),
            score: 5,
            hours_ago: 1,
            replies: Vec::new(),
            vote: Vote::Down,
            mine: false,
            edited: false,
            deleted: false,
            saved: false,
        });
        press(&mut app, KeyCode::Char('t'));
        let buf = buffer(&mut app, 80, 24);
        let (x, y) = find(&buf, "▲ 5 ▼ · 1h ago");
        assert_eq!(buf[(x + 4, y)].fg, PERIWINKLE, "the down arrow");
        assert_eq!(buf[(x + 2, y)].fg, PERIWINKLE, "the score");
        assert_eq!(buf[(x, y)].fg, DIM, "the up arrow");
        let rows = rows(&buf);
        assert!(rows[usize::from(y + 1)].contains("word word"));
        assert!(
            rows[usize::from(y + 2)].trim_end().ends_with("… │"),
            "{}",
            rows[usize::from(y + 2)]
        );
        assert!(rows[usize::from(y + 3)].contains('╰'), "two rows only");
    }

    #[test]
    fn empty_profile_tabs_show_a_message() {
        let mut app = App::new();
        press(&mut app, KeyCode::Char('/'));
        type_str(&mut app, "first oncall");
        press(&mut app, KeyCode::Enter);
        press(&mut app, KeyCode::Enter);
        press(&mut app, KeyCode::Char('n'));
        press(&mut app, KeyCode::Char('u'));
        let buf = buffer(&mut app, 110, 24);
        find(&buf, " Posts 0   Comments 3 ");
        let (_, y) = find(&buf, "u/oncall_vet hasn't posted yet");
        let (_, below) = find(&buf, "Press t to see their comments");
        assert_eq!((y, below), (7, 8));
        find(&buf, "0 post karma");
        find(&buf, "1.2k comment karma");
        find(&buf, "0 posts · 3 comments");
        assert_eq!(
            app.hits
                .as_ref()
                .unwrap()
                .regions
                .iter()
                .filter(|(_, t)| matches!(t, Target::Card(_)))
                .count(),
            0
        );

        let app = App::new();
        let author = app
            .posts
            .iter()
            .map(|p| p.author)
            .find(|a| app.profile_comments(a).is_empty())
            .expect("someone posted without commenting");
        let title = app
            .posts
            .iter()
            .find(|p| p.author == author)
            .unwrap()
            .title
            .to_string();
        let mut app = profile_of(&title);
        press(&mut app, KeyCode::Char('t'));
        let buf = buffer(&mut app, 80, 24);
        find(&buf, &format!("u/{author} hasn't commented yet"));
        find(&buf, "Press t to see their posts");
        assert_eq!(footer_of(&buf), PROFILE_COMMENTS_FOOTER);
    }

    #[test]
    fn the_about_box_follows_votes_and_the_sidebar_still_stacks() {
        let mut app = profile_of("New building opens");
        let buf = buffer(&mut app, 110, 24);
        find(&buf, "3.5k post karma");
        find(&buf, "300 comment karma");
        find(&buf, "2 posts · 1 comment");
        // Stacked as on the feed: Trending fits at 24 rows, Popular groups
        // doesn't.
        find(&buf, "╭ Trending today");
        assert!(find_all(&buf, "Popular groups").is_empty());
        press(&mut app, KeyCode::Char('t'));
        press(&mut app, KeyCode::Char('a'));
        let buf = buffer(&mut app, 110, 24);
        find(&buf, "301 comment karma");
        find(&buf, "▲ 301 ▼ · 1d ago");
        assert_eq!(
            buf[(find(&buf, "▲ 301 ▼").0, find(&buf, "▲ 301 ▼").1)].fg,
            ORANGE
        );
        // Short: only the About box, clipped at the bottom.
        let buf = buffer(&mut app, 110, 9);
        find(&buf, "╭ u/comms_team ──");
        assert!(find_all(&buf, "Trending").is_empty());
        // Tall: every box.
        let buf = buffer(&mut app, 110, 40);
        find(&buf, "Popular groups");
    }

    #[test]
    fn the_profile_draws_inside_tiny_terminals() {
        for (tab, density) in [
            ("", Density::Card),
            ("", Density::Compact),
            ("t", Density::Card),
            ("t", Density::Compact),
        ] {
            let mut app = App::new();
            if density == Density::Compact {
                press(&mut app, KeyCode::Char('v'));
            }
            press(&mut app, KeyCode::Char('u'));
            type_str(&mut app, tab);
            press(&mut app, KeyCode::Char('G'));
            for (width, height) in (1..=40).flat_map(|w| (1..=12).map(move |h| (w, h))).chain([
                (30, 8),
                (1, 1),
                (80, 5),
                (200, 4),
            ]) {
                let buf = buffer(&mut app, width, height);
                let spot = profile_spot(&app);
                assert!(spot.offset <= spot.selected, "{width}x{height}");
                for (rect, _) in &app.hits.as_ref().unwrap().regions {
                    assert!(
                        buf.area.contains(rect.as_position()) || rect.is_empty(),
                        "{width}x{height} {rect:?}"
                    );
                    assert!(
                        rect.right() <= width && rect.bottom() <= height,
                        "{width}x{height} {rect:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn the_meta_row_renders_exactly_as_before_and_records_the_authors_cells() {
        let app = App::new();
        let post = &app.posts[0];
        let dim = Style::new().fg(DIM);
        let group = Style::new().fg(Color::White).bold();
        let flair = [
            Span::raw("  "),
            Span::styled(
                " Win ",
                Style::new().fg(Color::Black).bg(flair_color("Win")),
            ),
        ];
        let expected = |byline: &str, flair: &[Span<'static>]| {
            let mut spans = vec![
                Span::styled("w/Engineering", group),
                Span::styled(byline.to_owned(), dim),
            ];
            spans.extend(flair.iter().cloned());
            Line::from(spans)
        };
        assert_eq!(
            meta_line_and_author(&app, post, 80),
            (
                expected(" · Posted by u/dana_k · 3h ago", &flair),
                Some(26..34)
            )
        );
        assert_eq!(
            meta_line_and_author(&app, post, 40),
            (expected(" · u/dana_k · 3h ago", &flair), Some(16..24))
        );
        assert_eq!(
            meta_line_and_author(&app, post, 30),
            (expected(" · 3h ago", &flair), None)
        );
        assert_eq!(
            meta_line_and_author(&app, post, 22),
            (expected(" · 3h ago", &[]), None)
        );
        // At every width the author's columns are exactly `u/dana_k` on the
        // line, and the line is `meta_line`'s.
        for width in 0..100 {
            let (line, author) = meta_line_and_author(&app, post, width);
            assert_eq!(line, meta_line(&app, post, width));
            let text: Vec<char> = line.to_string().chars().collect();
            match author {
                Some(columns) => {
                    let cells: String = text[usize::from(columns.start)..usize::from(columns.end)]
                        .iter()
                        .collect();
                    assert_eq!(cells, "u/dana_k", "{width}");
                }
                None => assert!(!line.to_string().contains("u/dana_k"), "{width}"),
            }
        }
    }

    fn author_regions(app: &App) -> Vec<(Rect, usize)> {
        app.hits
            .as_ref()
            .unwrap()
            .regions
            .iter()
            .filter_map(|(rect, target)| match target {
                Target::Author(i) => Some((*rect, *i)),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn clicking_a_cards_author_opens_the_profile_and_not_the_post() {
        let mut app = App::new();
        let closed = screen(&mut app, 110, 24);
        let buf = buffer(&mut app, 110, 24);
        assert_eq!(rows(&buf).join("\n"), closed, "nothing new is drawn");
        let (x, y) = find(&buf, "u/dana_k");
        assert_eq!(author_regions(&app)[0], (Rect::new(x, y, 8, 1), 0));
        // Every card on screen has one, on its own meta row.
        for (rect, i) in author_regions(&app) {
            let author = app.posts[app.view[i]].author;
            assert_eq!(cut(&buf, rect.x, rect.width, rect.y), format!("u/{author}"));
        }
        // The `·` before the name and the blank after open the post.
        click(&mut app, (x - 2, y));
        assert_eq!(app.mode, Mode::Post { scroll: 0 });
        press(&mut app, KeyCode::Esc);
        app.posts[0].read = false;
        buffer(&mut app, 110, 24);
        click(&mut app, (x + 8, y));
        assert_eq!(app.mode, Mode::Post { scroll: 0 });
        press(&mut app, KeyCode::Esc);
        app.posts[0].read = false;
        for at in [x, x + 1, x + 7] {
            buffer(&mut app, 110, 24);
            click(&mut app, (at, y));
            assert_eq!(app.mode, Mode::Profile, "{at}");
            assert_eq!(app.profile.as_ref().unwrap().author, "dana_k");
            assert!(!app.posts[0].read, "not opened");
            // On the profile's own card, it does nothing.
            let buf = buffer(&mut app, 110, 24);
            let (px, py) = find(&buf, "u/dana_k · 3h");
            let before = state(&app);
            click(&mut app, (px, py));
            assert_eq!(state(&app), before);
            press(&mut app, KeyCode::Esc);
        }

        // `Posted by` doesn't count: wide enough to show it.
        let mut app = App::new();
        let buf = buffer(&mut app, 200, 30);
        let (x, y) = find(&buf, "Posted by u/dana_k");
        assert_eq!(author_regions(&app)[0].0, Rect::new(x + 10, y, 8, 1));
        click(&mut app, (x, y));
        assert_eq!(app.mode, Mode::Post { scroll: 0 }, "opens the post");

        // No region where the row drops the author.
        let mut dropped = 0;
        for width in 20..=120 {
            let mut app = App::new();
            let buf = buffer(&mut app, width, 30);
            let rows_shown = rows(&buf);
            // Below the header, which shows `u/you`, only meta rows name a user.
            let with_author = rows_shown
                .iter()
                .skip(3)
                .filter(|r| r.contains("u/"))
                .count();
            assert_eq!(author_regions(&app).len(), with_author, "{width}");
            if with_author == 0
                && rows_shown
                    .iter()
                    .any(|r| r.contains("w/Engineering · 3h ago"))
            {
                dropped += 1;
            }
        }
        assert!(dropped > 0, "some width drops the author");

        // A stale region does nothing: hide the only card of a search and
        // click where its author was before the next frame.
        let mut app = App::new();
        press(&mut app, KeyCode::Char('/'));
        type_str(&mut app, "u/dana");
        press(&mut app, KeyCode::Enter);
        buffer(&mut app, 110, 24);
        let (rect, i) = *author_regions(&app).last().unwrap();
        assert_eq!(i, 0);
        press(&mut app, KeyCode::Char('h'));
        assert!(app.view.is_empty());
        let before = state(&app);
        click(&mut app, (rect.x, rect.y));
        assert_eq!(
            state(&app).replace("Some(\"Post hidden\")", "None"),
            before.replace("Some(\"Post hidden\")", "None")
        );
        assert_eq!(app.mode, Mode::Feed);
        assert_eq!(app.profile, None);
    }

    #[test]
    fn the_mouse_in_a_profile_hits_what_it_draws() {
        let mut app = profile_of("New building opens");
        let buf = buffer(&mut app, 110, 24);
        let (x, y) = find(&buf, "Comments 1");
        // The gap between the labels does nothing; the label switches.
        let before = state(&app);
        click(&mut app, (x - 2, y));
        assert_eq!(state(&app), before);
        click(&mut app, (x + 9, y));
        assert_eq!(app.profile.as_ref().unwrap().tab, ProfileTab::Comments);
        let buf = buffer(&mut app, 110, 24);
        assert_eq!(footer_of(&buf), PROFILE_COMMENTS_FOOTER);
        // Nav, search box and sidebar do nothing.
        for at in [(5, 4), (30, 1), (90, 5), (5, 23)] {
            let before = state(&app);
            click(&mut app, at);
            assert_eq!(state(&app), before, "{at:?}");
        }
        // Anywhere on an entry opens it, the border included.
        let (_, body) = find(&buf, "No.");
        click(&mut app, (22, body + 1));
        assert_eq!(app.mode, Mode::Post { scroll: 0 });
        assert_eq!(
            app.shown_post().unwrap().title,
            "New building opens Monday: here's everything you need to know"
        );
        let buf = buffer(&mut app, 110, 24);
        let (hx, header) = find(&buf, "u/comms_team · 1d ago");
        assert_eq!(buf[(hx, header)].bg, HIGHLIGHT_BG, "focused and on screen");
        press(&mut app, KeyCode::Char('q'));
        let buf = buffer(&mut app, 110, 24);
        let (x, y) = find(&buf, "Posts 2");
        click(&mut app, (x, y));
        assert_eq!(app.profile.as_ref().unwrap().tab, ProfileTab::Posts);

        // Posts: arrows, Save and the card, as in the feed.
        let buf = buffer(&mut app, 110, 24);
        let up = find_all(&buf, "▲")
            .into_iter()
            .find(|&(x, _)| x < 78)
            .expect("an arrow");
        click(&mut app, up);
        let hackathon = app.profile_posts("comms_team")[0];
        assert_eq!(app.posts[hackathon].vote, Vote::Up);
        buffer(&mut app, 110, 24);
        let save = find_all(&buffer(&mut app, 110, 24), "☆ Save")
            .into_iter()
            .find(|&(x, _)| x > 22)
            .expect("the card's Save");
        click(&mut app, save);
        assert!(app.posts[hackathon].saved);
        assert_eq!(app.mode, Mode::Profile);
        buffer(&mut app, 110, 24);
        click(&mut app, (40, 8));
        assert_eq!(app.shown_index(), Some(hackathon));
        assert!(app.posts[hackathon].read);
        press(&mut app, KeyCode::Esc);

        // The wheel moves the selection, kept on screen.
        buffer(&mut app, 110, 24);
        mouse(&mut app, MouseEventKind::ScrollDown, (5, 20));
        assert_eq!(profile_spot(&app).selected, 1);
        let buf = buffer(&mut app, 110, 24);
        let (_, y) = find(&buf, "New building opens Monday");
        assert_eq!(buf[(22, y - 2)].fg, ORANGE, "the second card, selected");
        mouse(&mut app, MouseEventKind::ScrollDown, (5, 20));
        assert_eq!(profile_spot(&app).selected, 1, "clamped");
        mouse(&mut app, MouseEventKind::ScrollUp, (5, 20));
        assert_eq!(profile_spot(&app).selected, 0);

        // The help's rules while it is open.
        press(&mut app, KeyCode::Char('?'));
        buffer(&mut app, 110, 24);
        let before = state(&app);
        click(&mut app, (1, 23));
        assert_eq!(app.help, None, "a click outside closes it");
        press(&mut app, KeyCode::Char('?'));
        assert_eq!(state(&app).replace("hits", ""), before.replace("hits", ""));
    }

    #[test]
    fn the_profile_footer_sets_and_its_help_section() {
        let mut app = App::new();
        press(&mut app, KeyCode::Char('u'));
        for set in [PROFILE_POSTS_HINTS, PROFILE_COMMENTS_HINTS] {
            let width: usize = set
                .iter()
                .map(|(key, what)| key.chars().count() + what.chars().count() + 3)
                .sum();
            assert!(width <= 80, "{width}");
        }
        assert_eq!(footer_of(&buffer(&mut app, 80, 24)), PROFILE_POSTS_FOOTER);
        press(&mut app, KeyCode::Char('c'));
        assert_eq!(
            footer_of(&buffer(&mut app, 80, 24)),
            " ✔ Link copied to clipboard!"
        );
        press(&mut app, KeyCode::Char('t'));
        assert_eq!(
            footer_of(&buffer(&mut app, 80, 24)),
            PROFILE_COMMENTS_FOOTER
        );
        press(&mut app, KeyCode::Char('?'));
        assert_eq!(footer_of(&buffer(&mut app, 80, 24)), HELP_FOOTER);
        assert_eq!(headings(&app)[..3], ["Profile", "Feed", "Post view"]);
        let text = help_text(&app, usize::MAX);
        assert!(
            text.iter()
                .any(|l| l.starts_with("  t ") && l.ends_with("switch between Posts and Comments"))
        );
        let buf = buffer(&mut app, 80, 24);
        let area = help_box(&app).unwrap();
        assert_eq!(area.width, 67, "no wider than before");
        assert_eq!(help_rows(&buf, area)[0].trim_end(), "Profile");
        press(&mut app, KeyCode::Esc);
        assert_eq!(
            footer_of(&buffer(&mut app, 80, 24)),
            PROFILE_COMMENTS_FOOTER
        );

        // `u` in the Feed and Post view sections, and the new clicks.
        let row = |section: &str, key: &str| {
            text.iter()
                .skip_while(|l| l.as_str() != section)
                .take_while(|l| !l.is_empty())
                .any(|l| l.starts_with(&format!("  {key} ")))
        };
        assert!(row("Feed", "u") && row("Post view", "u"));
        assert!(row("Mouse", "click u/name") && row("Mouse", "click entry"));
        // A post opened from the profile shows the post view's sets.
        press(&mut app, KeyCode::Enter);
        let buf = buffer(&mut app, 80, 24);
        assert_eq!(
            footer_of(&buf),
            " n/p comments  / find  a/z vote comment  enter collapse  ? help  esc unfocus"
        );
    }

    #[test]
    fn going_back_from_an_author_click_restores_the_feed_as_before_the_click() {
        // Compact rows show no author, so this is the Card view's. At 200
        // columns every meta row keeps its author.
        let (width, height) = (200, 24);
        let mut app = App::new();
        // Scroll the feed so `offset` isn't 0, with the selected card not
        // the first one drawn.
        while app.offset == 0 || app.offset == app.selected {
            press(&mut app, KeyCode::Char('j'));
            buffer(&mut app, width, height);
            assert!(app.selected < 10, "scrolls within 10 posts");
        }
        let before = buffer(&mut app, width, height);
        let (selected, offset) = (app.selected, app.offset);
        // Another card's author: the first card drawn.
        let (rect, i) = author_regions(&app)
            .into_iter()
            .find(|&(_, i)| i != selected)
            .expect("another card's author is drawn");
        assert_eq!(i, offset);
        let author = app.posts[app.view[i]].author;
        assert_ne!(author, app.selected_post().unwrap().author);
        click(&mut app, (rect.x, rect.y));
        assert_eq!(app.mode, Mode::Profile);
        assert_eq!(app.profile.as_ref().unwrap().author, author);
        assert_eq!((app.selected, app.offset), (selected, offset), "untouched");
        buffer(&mut app, width, height);
        for back in [KeyCode::Esc, KeyCode::Char('q'), KeyCode::Backspace] {
            press(&mut app, back);
            let after = buffer(&mut app, width, height);
            assert_eq!((app.selected, app.offset), (selected, offset), "{back:?}");
            assert_eq!(after, before, "{back:?}: the same screen");
            click(&mut app, (rect.x, rect.y));
            assert_eq!(app.mode, Mode::Profile, "{back:?}");
            buffer(&mut app, width, height);
        }
    }

    fn highlighted_cells(buf: &Buffer, from_row: u16) -> usize {
        (from_row..buf.area.height)
            .flat_map(|y| (0..buf.area.width).map(move |x| (x, y)))
            .filter(|&(x, y)| is_hit(buf, x, y))
            .count()
    }

    #[test]
    fn a_profile_draws_no_search_highlights() {
        // `code` is in dana's title and in two of her comments.
        let mut searched = App::new();
        press(&mut searched, KeyCode::Char('/'));
        type_str(&mut searched, "code");
        press(&mut searched, KeyCode::Enter);
        assert_eq!(
            searched.selected_post().unwrap().author,
            "dana_k",
            "her post is first"
        );
        let feed = buffer(&mut searched, 110, 24);
        assert!(highlighted_cells(&feed, 3) > 0, "the feed highlights");

        let mut plain = App::new();
        press(&mut searched, KeyCode::Char('u'));
        press(&mut plain, KeyCode::Char('u'));
        for (keys, why) in [
            ("", "Posts, Card"),
            ("v", "Posts, Compact"),
            ("t", "Comments"),
        ] {
            type_str(&mut searched, keys);
            type_str(&mut plain, keys);
            for width in [80, 110] {
                let with = buffer(&mut searched, width, 24);
                let without = buffer(&mut plain, width, 24);
                assert_eq!(highlighted_cells(&with, 0), 0, "{why} {width}");
                // Below the header, which shows the kept query, the screen
                // is exactly the one with no search, styles included.
                let below = |buf: &Buffer| {
                    (3..24)
                        .flat_map(|y| (0..width).map(move |x| (x, y)))
                        .map(|(x, y)| buf[(x, y)].clone())
                        .collect::<Vec<_>>()
                };
                assert_eq!(below(&with), below(&without), "{why} {width}");
            }
        }
        // `code` really is on screen in the Comments tab.
        let buf = buffer(&mut searched, 110, 24);
        find(&buf, "delete the code that deletes the code.");

        // The feed highlights again when you go back, the search kept.
        press(&mut searched, KeyCode::Char('t'));
        press(&mut searched, KeyCode::Char('v'));
        press(&mut searched, KeyCode::Esc);
        assert_eq!(searched.mode, Mode::Feed);
        assert_eq!(searched.query, "code");
        let back = buffer(&mut searched, 110, 24);
        assert!(highlighted_cells(&back, 3) > 0);
        assert_eq!(back, feed, "the same feed screen");
    }

    // ---- Editing and deleting your comments ----

    /// ann's comment, then yours ("my first take", with your reply "my
    /// follow-up"), your "short", and fay's. Nothing in a body says Edit or
    /// Delete.
    fn mine_post() -> App {
        let mut app = one_post("Mine title", "Mine body.");
        let mine = |body: &str| Comment::yours(body.to_owned());
        app.posts[0].comments = vec![
            data::c("ann", 5, 1, "ann says hi"),
            mine("my first take").with(vec![mine("my follow-up")]),
            mine("short"),
            data::c("fay", 5, 1, "fay says hi"),
        ];
        app.posts[0].comment_count = 10;
        app
    }

    /// Opens the post (from the feed) and focuses the `n`th comment.
    fn focus_comment(app: &mut App, n: usize) {
        if app.mode == Mode::Feed {
            press(app, KeyCode::Enter);
        }
        if app.thread.focus.is_some() {
            press(app, KeyCode::Esc);
        }
        for _ in 0..n {
            press(app, KeyCode::Char('n'));
        }
    }

    fn label_regions(app: &App, edit: bool) -> Vec<(Rect, CommentPath)> {
        app.hits
            .as_ref()
            .expect("drawn")
            .regions
            .iter()
            .filter_map(|(rect, target)| match target {
                Target::Edit(path) if edit => Some((*rect, path.clone())),
                Target::Delete(path) if !edit => Some((*rect, path.clone())),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn an_edited_comment_a_stub_and_the_prompt_render_at_80_and_110() {
        for width in [80, 110] {
            let mut app = mine_post();
            // Edit "short".
            focus_comment(&mut app, 4);
            press(&mut app, KeyCode::Char('e'));
            type_str(&mut app, ", edited");
            press(&mut app, KeyCode::Enter);
            let buf = buffer(&mut app, width, 40);
            assert_eq!(footer_of(&buf), " ✔ Comment edited", "{width}");
            let (x, y) = find(&buf, "u/you · just now · edited");
            assert!(is_focus_style(&buf, x, y), "{width}: still focused");
            assert_eq!(cut(&buf, x, 13, y + 1), "short, edited", "{width}");
            let action = &rows(&buf)[usize::from(y + 2)];
            assert!(
                action.contains("▲ 1 ▼   Reply   Share   ☆ Save   Edit   Delete"),
                "{width}: {action}"
            );
            assert_eq!(
                find_all(&buf, "edited").len(),
                3,
                "{width}: the header's marker, the body, the toast"
            );
            // Unedited comments carry no marker.
            assert!(rows(&buf).iter().any(|r| r.contains("│ u/you · just now ")));

            // Delete "my first take", which has a reply: a stub.
            press(&mut app, KeyCode::Char('p'));
            press(&mut app, KeyCode::Char('p'));
            press(&mut app, KeyCode::Char('D'));
            let buf = buffer(&mut app, width, 24);
            assert_eq!(footer_of(&buf), " Delete this comment? (y/n)", "{width}");
            let (fx, fy) = find(&buf, "Delete this");
            assert_eq!(buf[(fx, fy)].fg, Color::White);
            assert_eq!(buf[(fx + 22, fy)].fg, ORANGE, "(y/n)");
            press(&mut app, KeyCode::Char('y'));
            let buf = buffer(&mut app, width, 40);
            assert_eq!(footer_of(&buf), " ✔ Comment deleted", "{width}");
            let (x, y) = find(&buf, "[deleted] · just now");
            assert!(
                is_focus_style(&buf, x, y),
                "{width}: the stub keeps the focus"
            );
            let all = rows(&buf);
            assert_eq!(cut(&buf, x, 10, y + 1), "[deleted] ", "{width}: its body");
            assert_eq!(buf[(x, y + 1)].fg, DIM, "{width}: dim");
            for row in &all[usize::from(y + 1)..usize::from(y + 3)] {
                for word in ["▲", "▼", "Reply", "Share", "Edit", "Delete"] {
                    assert!(!row.contains(word), "{width}: no action row: {row}");
                }
            }
            assert!(
                all[usize::from(y + 3)].contains("│ u/you · just now"),
                "its reply"
            );
            assert!(all[usize::from(y + 4)].contains("│ my follow-up"));
            assert_eq!(find_all(&buf, "Reply").len(), 4, "{width}: not on the stub");
            assert!(!rows(&buf).join("\n").contains("my first take"));
            assert!(rows(&buf).join("\n").contains("··· 5 more comments"));

            // At 24 rows the frame fits and the regions are inside it.
            buffer(&mut app, width, 24);
            for (rect, _) in &app.hits.as_ref().unwrap().regions {
                assert!(rect.right() <= width && rect.bottom() <= 24);
            }
        }
        // Tiny terminals don't panic, in any of the new states.
        for (w, h) in [(1, 1), (2, 2), (10, 4), (20, 6), (30, 8), (80, 5)] {
            let mut app = mine_post();
            focus_comment(&mut app, 4);
            press(&mut app, KeyCode::Char('e'));
            buffer(&mut app, w, h);
            press(&mut app, KeyCode::Enter);
            press(&mut app, KeyCode::Char('D'));
            buffer(&mut app, w, h);
            press(&mut app, KeyCode::Char('y'));
            focus_comment(&mut app, 2);
            press(&mut app, KeyCode::Char('D'));
            press(&mut app, KeyCode::Char('y'));
            buffer(&mut app, w, h);
            press(&mut app, KeyCode::Enter);
            buffer(&mut app, w, h);
        }
    }

    #[test]
    fn the_edit_composer_is_titled_prefilled_and_counts_the_text() {
        for width in [80, 110] {
            let mut app = mine_post();
            focus_comment(&mut app, 4);
            press(&mut app, KeyCode::Char('e'));
            let buf = buffer(&mut app, width, 24);
            let (x, w) = main_column(width);
            let all = rows(&buf);
            let top = all
                .iter()
                .position(|r| r.contains("╭ Editing your comment ─"))
                .expect("titled");
            assert_eq!(top, 18, "{width}: docked at the bottom, 5 rows high");
            assert_eq!(cut(&buf, x + 2, 6, 19), "short▏", "{width}: cursor after");
            assert_eq!(buf[(x + 7, 19)].fg, ORANGE);
            assert!(
                cut(&buf, x, w, 22).ends_with(" 5/500 ╯"),
                "{width}: {}",
                cut(&buf, x, w, 22)
            );
            assert_eq!(footer_of(&buf), " type edit  enter save  esc cancel");
            // The focused header stays above the composer.
            let (_, header) = find(&buf, "u/you · just now");
            assert!(header < 18);
            type_str(&mut app, "er");
            let buf = buffer(&mut app, width, 24);
            assert!(cut(&buf, x, w, 22).ends_with(" 7/500 ╯"));
            // Esc brings back the focused set.
            press(&mut app, KeyCode::Esc);
            let buf = buffer(&mut app, width, 24);
            assert_eq!(
                footer_of(&buf),
                " n/p comments  / find  a/z vote comment  enter collapse  ? help  esc unfocus",
                "{width}: no set adds e or D"
            );
        }
    }

    #[test]
    fn collapsed_headers_keep_the_edited_marker_and_count_a_stubs_replies() {
        let mut app = mine_post();
        focus_comment(&mut app, 2);
        press(&mut app, KeyCode::Char('e'));
        type_str(&mut app, "!");
        press(&mut app, KeyCode::Enter);
        press(&mut app, KeyCode::Enter);
        let buf = buffer(&mut app, 110, 30);
        find(&buf, "[+] u/you · just now · edited (1 reply)");
        // Expanded, deleted (a stub), collapsed again.
        press(&mut app, KeyCode::Enter);
        press(&mut app, KeyCode::Char('D'));
        press(&mut app, KeyCode::Char('y'));
        press(&mut app, KeyCode::Enter);
        let buf = buffer(&mut app, 110, 30);
        let (x, y) = find(&buf, "[+] [deleted] · just now (1 reply)");
        assert!(is_focus_style(&buf, x + 4, y));
        assert!(!rows(&buf).join("\n").contains("my follow-up"));
    }

    #[test]
    fn your_action_rows_add_edit_and_delete_that_click_like_e_and_d() {
        let mut app = mine_post();
        press(&mut app, KeyCode::Enter);
        let buf = buffer(&mut app, 110, 40);
        let ann = find(&buf, "u/ann");
        let ann_row = &rows(&buf)[usize::from(ann.1 + 2)];
        let ann_row = ann_row.split('│').nth(3).unwrap().trim_end();
        assert_eq!(
            ann_row, " ▲ 5 ▼   Reply   Share   ☆ Save",
            "not yours: no Edit or Delete"
        );
        let edits = label_regions(&app, true);
        let deletes = label_regions(&app, false);
        let paths = vec![vec![1], vec![1, 0], vec![2]];
        assert_eq!(
            edits.iter().map(|(_, p)| p.clone()).collect::<Vec<_>>(),
            paths
        );
        assert_eq!(
            deletes.iter().map(|(_, p)| p.clone()).collect::<Vec<_>>(),
            paths
        );
        let starts = |regions: &[(Rect, CommentPath)]| -> Vec<(u16, u16)> {
            regions.iter().map(|(r, _)| (r.x, r.y)).collect()
        };
        assert_eq!(starts(&edits), find_all(&buf, "Edit"));
        assert_eq!(starts(&deletes), find_all(&buf, "Delete"));
        for (rect, _) in &edits {
            assert_eq!((rect.width, rect.height), (4, 1));
            assert_eq!(cut(&buf, rect.x, 4, rect.y), "Edit");
        }
        for (rect, _) in &deletes {
            assert_eq!((rect.width, rect.height), (6, 1));
            assert_eq!(cut(&buf, rect.x, 6, rect.y), "Delete");
        }
        // The blanks around the labels do nothing.
        let short = edits[2].0;
        let delete = deletes[2].0;
        for x in [short.x - 1, short.right(), delete.x - 1, delete.right()] {
            click(&mut app, (x, short.y));
            buffer(&mut app, 110, 40);
            assert_eq!(
                (app.mode, &app.thread.focus),
                (Mode::Post { scroll: 0 }, &None)
            );
        }
        // Edit's last cell focuses "short" and opens the edit composer.
        click(&mut app, (short.right() - 1, short.y));
        assert!(app.editing);
        assert_eq!(app.thread.focus, Some(vec![2]));
        let buf = buffer(&mut app, 110, 40);
        assert!(rows(&buf).join("\n").contains("╭ Editing your comment ─"));
        assert_eq!(app.draft, "short");
        press(&mut app, KeyCode::Esc);
        // Delete's first cell on another comment focuses it and asks.
        let buf = buffer(&mut app, 110, 40);
        let take = label_regions(&app, false)[0].0;
        click(&mut app, (take.x, take.y));
        assert_eq!(app.thread.focus, Some(vec![1]));
        let buf2 = buffer(&mut app, 110, 40);
        assert_eq!(footer_of(&buf2), " Delete this comment? (y/n)");
        assert_eq!(rows(&buf2)[..39], rows(&buf)[..39], "a click never scrolls");
        press(&mut app, KeyCode::Char('y'));
        assert!(app.posts[0].comments[1].deleted);
        // The stub has no labels; the regions were dropped until the next
        // frame.
        assert!(label_regions(&app, true).is_empty());
        buffer(&mut app, 110, 40);
        assert_eq!(label_regions(&app, true).len(), 2);
        assert!(
            label_regions(&app, false)
                .iter()
                .all(|(_, p)| *p != vec![1])
        );
        // None in the feed.
        press(&mut app, KeyCode::Char('q'));
        buffer(&mut app, 110, 40);
        assert!(label_regions(&app, true).is_empty() && label_regions(&app, false).is_empty());
    }

    #[test]
    fn edit_and_delete_regions_are_only_the_drawn_cells_inside_the_viewport() {
        for width in 8..=70 {
            let (x, w) = main_column(width);
            let height = 16;
            let text = (x + 2)..(x + w).saturating_sub(2);
            let mut app = one_post("Your thread", "A body to scroll past.");
            let mine = |body: &str| Comment::yours(body.to_owned());
            app.posts[0].comments = vec![
                mine("Top level, with a body that wraps at small widths.")
                    .with(vec![mine("Second level.").with(vec![mine("Third level.")])]),
                data::c("gus", 5, 1, "Not yours."),
                mine("Last one."),
            ];
            press(&mut app, KeyCode::Enter);
            let mut seen = 0;
            for _ in 0..40 {
                let buf = buffer(&mut app, width, height);
                for (edit, word) in [(true, "Edit"), (false, "Delete")] {
                    for (rect, _) in label_regions(&app, edit) {
                        let why = format!("{width}: {word} {rect:?}");
                        assert!(rect.y >= 4 && rect.y < height - 2, "{why}: in the viewport");
                        assert!(text.contains(&rect.x) && rect.right() <= text.end, "{why}");
                        assert!(rect.width >= 1 && rect.height == 1, "{why}");
                        let cells = cut(&buf, rect.x, rect.width, rect.y);
                        assert_eq!(cells, word[..usize::from(rect.width)], "{why}");
                        seen += 1;
                    }
                    let starts: Vec<_> = label_regions(&app, edit)
                        .iter()
                        .map(|(r, _)| (r.x, r.y))
                        .collect();
                    for at in find_all(&buf, word) {
                        assert!(
                            starts.contains(&at),
                            "{width}: {word} at {at:?} has no region"
                        );
                    }
                }
                press(&mut app, KeyCode::Char('j'));
            }
            // `▲ 1 ▼   Reply   Share   ☆ Save   E` needs 34 columns of text.
            assert!(seen > 0 || w < 39, "{width}: some label was clickable");
        }
    }

    #[test]
    fn the_new_rows_are_in_the_help_and_every_set_still_fits() {
        let listed = |section: Section, key: &str| {
            HELP.iter()
                .filter(|(s, ..)| *s == section)
                .flat_map(|(_, _, rows)| rows.iter())
                .any(|(keys, _)| keys.contains(&key))
        };
        assert!(listed(Section::Post, "e") && listed(Section::Post, "D"));
        assert!(listed(Section::Mouse, "click Edit") && listed(Section::Mouse, "click Delete"));
        for (key, _) in EDIT_HINTS {
            assert!(listed(Section::Compose, key), "{key}");
        }
        let width = |set: &[Hint]| -> usize {
            set.iter()
                .map(|(key, what)| key.chars().count() + what.chars().count() + 3)
                .sum()
        };
        assert_eq!(width(EDIT_HINTS), 35);
        assert_eq!(width(FOCUSED_HINTS), 77, "unchanged");
        assert!(" Delete this comment? (y/n)".chars().count() < 80);
        for text in [
            " Editing your comment ",
            "[deleted]",
            " · edited",
            "Edit",
            "Delete",
        ] {
            assert_eq!(Line::raw(text).width(), text.chars().count(), "{text:?}");
        }
        for (key, what) in EDIT_HINTS {
            assert_eq!(
                Line::raw(*key).width() + Line::raw(*what).width(),
                key.len() + what.len()
            );
        }
        assert_eq!(help_width() + 4, 67, "the box is still 67 columns");
        // On screen at 80×24, from the post view, scrolling through it.
        let mut app = mine_post();
        focus_comment(&mut app, 4);
        press(&mut app, KeyCode::Char('?'));
        let mut seen = String::new();
        for _ in 0..12 {
            seen.push_str(&rows(&buffer(&mut app, 80, 24)).join("\n"));
            press(&mut app, KeyCode::PageDown);
        }
        for line in [
            "e              edit your focused comment",
            "D              delete your focused comment, y to confirm",
            "click Edit     edit your comment, like e",
            "click Delete   delete your comment, like D",
        ] {
            assert!(seen.contains(line), "{line:?}");
        }
        // The edit composer's set and the prompt fit 80 columns.
        press(&mut app, KeyCode::Esc);
        press(&mut app, KeyCode::Char('e'));
        let buf = buffer(&mut app, 80, 24);
        assert_eq!(footer_of(&buf), " type edit  enter save  esc cancel");
        press(&mut app, KeyCode::Esc);
        press(&mut app, KeyCode::Char('D'));
        let buf = buffer(&mut app, 80, 24);
        assert_eq!(footer_of(&buf), " Delete this comment? (y/n)");
        press(&mut app, KeyCode::Char('n'));
        let buf = buffer(&mut app, 80, 24);
        assert!(footer_of(&buf).starts_with(" n/p comments"), "cancelled");
    }

    // Polls, on the seed: the microservices post (open, 412/87/233), the
    // Sydney post (open, no votes) and open enrollment (closed, 1180/655).

    const MICRO: &str = "Unpopular opinion: most of our microservices should be one service";
    const SYDNEY: &str = "To everyone scheduling 8am Pacific meetings: some of us are in Sydney";
    const ENROLL: &str = "Open enrollment starts next week — here's what's new";

    fn index_of(app: &App, title: &str) -> usize {
        app.posts.iter().position(|p| p.title == title).unwrap()
    }

    fn poll_of<'a>(app: &'a App, title: &str) -> &'a Poll {
        app.posts[index_of(app, title)].poll.as_ref().unwrap()
    }

    /// The seed on All, in the Card view, with `title` selected.
    fn on_all(title: &str) -> App {
        let mut app = App::new();
        go_to(&mut app, Feed::All);
        let i = index_of(&app, title);
        app.selected = app.view.iter().position(|&v| v == i).unwrap();
        app
    }

    /// `on_all`, with the post opened.
    fn open_poll(title: &str) -> App {
        let mut app = on_all(title);
        press(&mut app, KeyCode::Enter);
        assert_eq!(app.mode, Mode::Post { scroll: 0 });
        app
    }

    fn text_of(line: &Line) -> String {
        line.spans
            .iter()
            .map(|span| span.content.as_ref())
            .collect()
    }

    fn poll_regions(app: &App) -> Vec<(Rect, Target)> {
        app.hits
            .as_ref()
            .unwrap()
            .regions
            .iter()
            .filter(|(_, target)| matches!(target, Target::PollOption(..)))
            .cloned()
            .collect()
    }

    #[test]
    fn poll_counts_and_percentages() {
        for (total, text) in [
            (0, "0 votes"),
            (1, "1 vote"),
            (2, "2 votes"),
            (732, "732 votes"),
            (1_000, "1k votes"),
            (1_835, "1.8k votes"),
        ] {
            assert_eq!(poll_votes(total), text);
        }
        for (votes, total, percent) in [
            (412, 732, 56),
            (87, 732, 12),
            (233, 732, 32),
            (1, 3, 33),
            (2, 3, 67),
            (1, 2, 50),
            (1, 8, 13),
            (5, 5, 100),
            (1_180, 1_835, 64),
            (655, 1_835, 36),
            (0, 5, 0),
            (0, 0, 0),
            (u32::MAX, u32::MAX, 100),
        ] {
            assert_eq!(Poll::percent(votes, total), percent, "{votes} of {total}");
        }
        let thirds = Poll::new(&[("a", 1), ("b", 1), ("c", 1)]);
        let sum: u32 = thirds
            .options
            .iter()
            .map(|o| Poll::percent(o.votes, thirds.total()))
            .sum();
        assert_eq!(sum, 99, "not adjusted to add up to 100");

        let mut app = App::new();
        let header =
            |app: &App, title: &str| text_of(&Line::from(poll_header(poll_of(app, title))));
        assert_eq!(header(&app, MICRO), "Poll · 732 votes");
        assert_eq!(header(&app, SYDNEY), "Poll · 0 votes");
        assert_eq!(header(&app, ENROLL), "Poll closed · 1.8k votes");
        let i = index_of(&app, SYDNEY);
        let poll = app.posts[i].poll.as_mut().unwrap();
        poll.options[0].votes += 1;
        poll.choice = Some(0);
        assert_eq!(header(&app, SYDNEY), "Poll · 1 vote · Voted");
    }

    #[test]
    fn a_votable_poll_shows_its_options_and_hides_the_results() {
        for width in [80, 110] {
            let mut app = open_poll(MICRO);
            let buf = buffer(&mut app, width, 24);
            let screen = rows(&buf);
            let (x, y) = find(&buf, "Poll · 732 votes");
            let y = usize::from(y);
            let at = |row: usize| screen[row].chars().skip(usize::from(x)).collect::<String>();
            assert!(at(y - 2).contains("mind."), "the body ends two rows up");
            assert!(
                at(y - 1).chars().take(30).all(|c| c == ' '),
                "then a blank row"
            );
            for (n, label) in [
                "Merge them into one service",
                "Keep the 14 services",
                "Depends on the team",
            ]
            .iter()
            .enumerate()
            {
                assert!(
                    at(y + 1 + n).starts_with(&format!("[{}] {label} ", n + 1)),
                    "{width}"
                );
                let cell = &buf[(x, (y + 1 + n) as u16)];
                assert_eq!((cell.symbol(), cell.fg), ("[", ORANGE));
                assert!(cell.modifier.contains(Modifier::BOLD));
            }
            assert!(at(y + 4).chars().take(30).all(|c| c == ' '), "a blank row");
            assert!(
                at(y + 5).starts_with("▲ 921 ▼   ▤ 393 Comments"),
                "the action row"
            );
            let all = screen.join("\n");
            for hidden in ["%", "█", "░", "✓", "Voted"] {
                assert!(!all.contains(hidden), "{hidden} at {width}");
            }
            assert_eq!(poll_regions(&app).len(), 3);
        }
    }

    #[test]
    fn voting_shows_the_results_with_a_check() {
        for (width, bars) in [
            (
                110,
                [
                    "██████████░░░░░░░",
                    "██░░░░░░░░░░░░░░░",
                    "█████░░░░░░░░░░░░",
                ],
            ),
            (
                80,
                [
                    "███████████░░░░░░░░",
                    "██░░░░░░░░░░░░░░░░░",
                    "██████░░░░░░░░░░░░░",
                ],
            ),
        ] {
            let mut app = open_poll(MICRO);
            press(&mut app, KeyCode::Char('1'));
            let buf = buffer(&mut app, width, 24);
            let screen = rows(&buf);
            let (x, y) = find(&buf, "Poll · 733 votes · Voted");
            let at = |row: u16| {
                screen[usize::from(row)]
                    .chars()
                    .skip(usize::from(x))
                    .collect::<String>()
            };
            for (n, (label, percent)) in [
                ("✓ Merge them into one service", "  56%"),
                ("  Keep the 14 services       ", "  12%"),
                ("  Depends on the team        ", "  32%"),
            ]
            .iter()
            .enumerate()
            {
                let row = format!("{label} {}{percent} ", bars[n]);
                assert!(
                    at(y + 1 + n as u16).starts_with(&row),
                    "{width}: {:?}",
                    at(y + 1 + n as u16)
                );
            }
            let check = &buf[(x, y + 1)];
            assert_eq!((check.symbol(), check.fg), ("✓", ORANGE));
            assert_eq!(buf[(x + 2, y + 1)].fg, Color::White, "your choice's label");
            assert_eq!(buf[(x + 2, y + 2)].fg, Color::Gray);
            assert_eq!(rows(&buf).iter().filter(|r| r.contains('✓')).count(), 1);
            assert_eq!(footer_of(&buf), " ✔ Vote recorded");
            assert!(poll_regions(&app).is_empty(), "results aren't clickable");
        }
    }

    #[test]
    fn a_closed_poll_shows_its_results_and_marks_nothing() {
        let mut app = open_poll(ENROLL);
        let buf = buffer(&mut app, 110, 24);
        let (x, y) = find(&buf, "Poll closed · 1.8k votes");
        let screen = rows(&buf);
        let at = |row: u16| {
            screen[usize::from(row)]
                .chars()
                .skip(usize::from(x))
                .collect::<String>()
        };
        assert!(
            at(y + 1).starts_with("  Yes, I've picked my plan "),
            "{:?}",
            at(y + 1)
        );
        assert!(at(y + 1).contains("█░"), "a bar");
        assert!(at(y + 1).contains(" 64% "));
        assert!(at(y + 2).starts_with("  Not yet                  "));
        assert!(at(y + 2).contains(" 36% "));
        assert!(!screen.join("").contains('✓'));
        assert!(poll_regions(&app).is_empty());
        press(&mut app, KeyCode::Char('1'));
        assert_eq!(
            footer_of(&buffer(&mut app, 110, 24)),
            " ✔ This poll is closed"
        );

        // One vote among none: 100% and three 0%s.
        let mut app = open_poll(SYDNEY);
        press(&mut app, KeyCode::Char('2'));
        let buf = buffer(&mut app, 110, 24);
        let (x, y) = find(&buf, "Poll · 1 vote · Voted");
        let screen = rows(&buf);
        let row = |n: u16| {
            screen[usize::from(y + n)]
                .chars()
                .skip(usize::from(x))
                .collect::<String>()
        };
        assert!(row(1).starts_with("  Rotate meeting times") && row(1).contains("░   0% "));
        assert!(row(2).starts_with("✓ Record every meeting") && row(2).contains("█ 100% "));
        assert!(!row(2).contains('░'), "a full bar");
        assert!(row(3).starts_with("  Go async by default") && row(3).contains("   0% "));
        assert!(row(4).starts_with("  Keep 8am Pacific") && row(4).contains("   0% "));
    }

    #[test]
    fn poll_rows_never_overflow_and_shrink_at_narrow_widths() {
        let mut voted = poll_of(&App::new(), MICRO).clone();
        voted.options[0].votes += 1;
        voted.choice = Some(0);
        let app = App::new();
        let polls = [
            poll_of(&app, MICRO).clone(),
            voted,
            poll_of(&app, ENROLL).clone(),
            poll_of(&app, SYDNEY).clone(),
        ];
        for poll in &polls {
            let longest = poll
                .options
                .iter()
                .map(|o| o.label.chars().count())
                .max()
                .unwrap();
            for width in 0..=200 {
                let (lines, cells) = poll_lines(poll, width);
                assert_eq!(lines.len(), poll.options.len() + 1);
                for line in &lines {
                    assert!(line.width() <= width, "{width}: {:?}", text_of(line));
                }
                let header = text_of(&lines[0]);
                let full = text_of(&Line::from(poll_header(poll)));
                if full.chars().count() > width && width > 0 {
                    assert!(header.ends_with('…'), "{header:?}");
                }
                for (n, line) in lines[1..].iter().enumerate() {
                    let row = text_of(line);
                    let label = poll.options[n].label;
                    if poll.votable() {
                        let whole = format!("[{}] {label}", n + 1);
                        assert_eq!(cells[n], row.chars().count());
                        if whole.chars().count() <= width {
                            assert_eq!(row, whole);
                        } else if width > 0 {
                            assert!(row.ends_with('…'), "{row:?}");
                        }
                        continue;
                    }
                    assert!(cells.is_empty(), "no clickable rows once results show");
                    let bar = row.chars().filter(|&c| c == '█' || c == '░').count();
                    if width >= 7 {
                        assert!(row.ends_with('%'), "{width}: {row:?}");
                    }
                    if width >= 7 + longest + 1 + POLL_BAR_MIN {
                        assert_eq!(bar, (width - 7 - longest - 1).min(POLL_BAR_MAX), "{width}");
                        assert!(!row.contains('…'), "{row:?}");
                    } else if width >= 7 + POLL_LABEL_MIN + 1 + POLL_BAR_MIN {
                        assert_eq!(bar, POLL_BAR_MIN, "the bar shrinks");
                        let room = width - 7 - 1 - POLL_BAR_MIN;
                        assert_eq!(row.contains('…'), label.chars().count() > room, "{row:?}");
                    } else {
                        assert_eq!(bar, 0, "the bar goes at {width}");
                        if width > 7 && label.chars().count() > width - 7 {
                            assert!(row.contains('…'), "{row:?}");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn scrolling_reveal_and_comment_regions_line_up_below_the_poll() {
        for (width, voted) in [(110, false), (80, false), (110, true), (60, true)] {
            let mut app = open_poll(MICRO);
            if voted {
                press(&mut app, KeyCode::Char('2'));
            }
            let post = index_of(&app, MICRO);
            let check = |app: &mut App| {
                let buf = buffer(app, width, 14);
                let screen = rows(&buf);
                let regions = app.hits.as_ref().unwrap().regions.clone();
                for (rect, target) in &regions {
                    if let Target::Comment(path) = target {
                        let author = app::comment(&app.posts[post].comments, path)
                            .unwrap()
                            .author;
                        assert!(
                            screen[usize::from(rect.y)].contains(&format!("u/{author} ")),
                            "{width}: {author} at {}",
                            rect.y
                        );
                    }
                }
                if let Some(focus) = app.thread.focus.clone() {
                    assert!(
                        regions
                            .iter()
                            .any(|(_, t)| *t == Target::Comment(focus.clone())),
                        "the focused header is on screen"
                    );
                }
                buf
            };
            for _ in 0..3 {
                press(&mut app, KeyCode::Char('n'));
                check(&mut app);
            }
            for _ in 0..3 {
                press(&mut app, KeyCode::Char('p'));
                check(&mut app);
            }
            press(&mut app, KeyCode::Esc);
            press(&mut app, KeyCode::Char('G'));
            let buf = check(&mut app);
            let last = rows(&buf)[buf.area.height as usize - 3].clone();
            assert!(last.contains("··· 390 more comments"), "{width}: {last:?}");
            let Mode::Post { scroll } = app.mode else {
                panic!("{:?}", app.mode)
            };
            press(&mut app, KeyCode::Char('k'));
            check(&mut app);
            assert_eq!(
                app.mode,
                Mode::Post { scroll: scroll - 1 },
                "k moves at once"
            );
        }
    }

    #[test]
    fn option_rows_are_clickable_only_while_votable() {
        let mut app = open_poll(MICRO);
        let post = index_of(&app, MICRO);
        let buf = buffer(&mut app, 110, 30);
        let (x, _) = find(&buf, "Poll · 732 votes");
        let mut expected = Vec::new();
        for (n, label) in [
            "Merge them into one service",
            "Keep the 14 services",
            "Depends on the team",
        ]
        .iter()
        .enumerate()
        {
            let text = format!("[{}] {label}", n + 1);
            let (rx, ry) = find(&buf, &text);
            assert_eq!(rx, x);
            expected.push((
                Rect::new(rx, ry, text.chars().count() as u16, 1),
                Target::PollOption(post, n),
            ));
        }
        assert_eq!(poll_regions(&app), expected, "exactly the drawn cells");
        // The blank right after a row and the header do nothing.
        let (rect, _) = expected[1];
        click(&mut app, (rect.right(), rect.y));
        let (hx, hy) = find(&buf, "Poll · 732");
        click(&mut app, (hx, hy));
        assert_eq!((app.status, poll_of(&app, MICRO).choice), (None, None));
        // Its last cell votes, like `2`.
        click(&mut app, (rect.right() - 1, rect.y));
        assert_eq!(app.status, Some("Vote recorded"));
        assert_eq!(poll_of(&app, MICRO).options[1].votes, 88);
        assert_eq!(poll_of(&app, MICRO).choice, Some(1));
        // A click before the next frame, on the old region, does nothing more.
        click(&mut app, (expected[0].0.x, expected[0].0.y));
        assert_eq!((app.status, poll_of(&app, MICRO).choice), (None, Some(1)));
        assert_eq!(poll_of(&app, MICRO).options[0].votes, 412);
        buffer(&mut app, 110, 30);
        assert!(
            poll_regions(&app).is_empty(),
            "the results aren't clickable"
        );

        // Never while the composer or the find bar is open, nor in the feed
        // or a profile.
        let mut app = open_poll(MICRO);
        press(&mut app, KeyCode::Char('r'));
        buffer(&mut app, 110, 30);
        assert!(poll_regions(&app).is_empty(), "composer");
        press(&mut app, KeyCode::Esc);
        press(&mut app, KeyCode::Char('/'));
        buffer(&mut app, 110, 30);
        assert!(poll_regions(&app).is_empty(), "find bar");
        press(&mut app, KeyCode::Esc);
        buffer(&mut app, 110, 30);
        assert_eq!(poll_regions(&app).len(), 3, "back in the post view");
        press(&mut app, KeyCode::Char('q'));
        buffer(&mut app, 110, 30);
        assert!(poll_regions(&app).is_empty(), "feed");
        press(&mut app, KeyCode::Char('u'));
        buffer(&mut app, 110, 30);
        assert_eq!(app.mode, Mode::Profile);
        assert!(poll_regions(&app).is_empty(), "profile");
        // A post opened from the profile is a post view like any other.
        press(&mut app, KeyCode::Enter);
        buffer(&mut app, 110, 30);
        assert_eq!(poll_regions(&app).len(), 3);
        let (rect, target) = poll_regions(&app)[0].clone();
        assert_eq!(target, Target::PollOption(post, 0));
        click(&mut app, (rect.x, rect.y));
        assert_eq!(poll_of(&app, MICRO).choice, Some(0));
    }

    #[test]
    fn option_regions_cover_only_drawn_rows_at_every_width_and_scroll() {
        let labels = [
            "Merge them into one service",
            "Keep the 14 services",
            "Depends on the team",
        ];
        for width in 8..70u16 {
            let height = 16;
            let mut app = open_poll(MICRO);
            // No nav or sidebar below 70 columns: the post box spans the
            // column, and its text area sits inside the border and padding.
            let text = Rect::new(2, 4, width - 4, height - 6);
            let mut seen = [false; 3];
            for _ in 0..1000 {
                let buf = buffer(&mut app, width, height);
                let screen = rows(&buf);
                let regions = poll_regions(&app);
                for (rect, target) in &regions {
                    let Target::PollOption(_, n) = *target else {
                        unreachable!()
                    };
                    seen[n] = true;
                    assert!(text.contains(rect.as_position()) && rect.right() <= text.right());
                    assert!(rect.bottom() <= text.bottom() && rect.height == 1);
                    let drawn: String = screen[usize::from(rect.y)]
                        .chars()
                        .skip(usize::from(rect.x))
                        .take(usize::from(rect.width))
                        .collect();
                    let whole = format!("[{}] {}", n + 1, labels[n]);
                    assert!(
                        whole.starts_with(drawn.trim_end_matches('…')),
                        "{width}: {drawn:?}"
                    );
                    if rect.right() < text.right() {
                        assert_eq!(buf[(rect.right(), rect.y)].symbol(), " ", "{width}");
                    }
                }
                // Every option row on screen has its region.
                for y in text.y..text.bottom() {
                    let row: String = screen[usize::from(y)].chars().skip(2).collect();
                    let starts = (1..=3).find(|n| row.starts_with(&format!("[{n}]")));
                    if let Some(n) = starts {
                        assert!(
                            regions.iter().any(|(r, t)| r.y == y
                                && *t == Target::PollOption(index_of(&app, MICRO), n - 1)),
                            "{width}: row {y}"
                        );
                    }
                }
                if seen.iter().all(|&s| s) && regions.is_empty() {
                    break;
                }
                press(&mut app, KeyCode::Char('j'));
            }
            assert!(
                seen.iter().all(|&s| s),
                "{width}: every option was on screen"
            );
        }
    }

    #[test]
    fn cards_with_a_poll_get_a_row_above_their_actions() {
        for width in [80, 110] {
            let mut app = on_all(MICRO);
            app.offset = app.selected;
            let buf = buffer(&mut app, width, 24);
            let (x, y) = find(&buf, "Poll · 732 votes");
            let (ax, ay) = find(&buf, "▤ 393 Comments");
            assert_eq!((ax, ay), (x, y + 1), "right above the action row");
            assert!(
                rows(&buf)[usize::from(y - 1)].contains('…'),
                "the preview's end"
            );
            // The card is one row taller than without the poll.
            let post = &app.posts[index_of(&app, MICRO)];
            let plain = Post {
                poll: None,
                ..post.clone()
            };
            for w in [10, 40, 48] {
                assert_eq!(card_height(post, w), card_height(&plain, w) + 1);
            }
        }
        // Voted, and closed, cards.
        let mut app = open_poll(SYDNEY);
        press(&mut app, KeyCode::Char('1'));
        press(&mut app, KeyCode::Char('q'));
        app.offset = app.selected;
        let buf = buffer(&mut app, 110, 24);
        let (x, y) = find(&buf, "Poll · 1 vote · Voted");
        assert_eq!(find(&buf, "▤ 19 Comments"), (x, y + 1));
        let mut app = on_all(ENROLL);
        app.offset = app.selected;
        let buf = buffer(&mut app, 80, 24);
        let (x, y) = find(&buf, "Poll closed · 1.8k votes");
        assert_eq!(find(&buf, "▤ 91 Comments"), (x, y + 1));

        // A profile's Posts tab draws the same card.
        for width in [80, 110] {
            let mut app = on_all(MICRO);
            press(&mut app, KeyCode::Char('u'));
            let buf = buffer(&mut app, width, 24);
            let (x, y) = find(&buf, "Poll · 732 votes");
            assert_eq!(find(&buf, "▤ 393 Comments"), (x, y + 1), "{width}");
            // Its Save label is on the action row, below the poll row.
            let (sx, sy) = find_all(&buf, "☆ Save")
                .into_iter()
                .find(|&(_, sy)| sy == y + 1)
                .expect("its Save label");
            click(&mut app, (sx, sy));
            assert!(app.posts[index_of(&app, MICRO)].saved);
            assert_eq!(app.mode, Mode::Profile);
        }
    }

    #[test]
    fn compact_rows_are_unchanged_by_a_poll() {
        for width in [80, 110, 140] {
            let mut app = on_all(MICRO);
            press(&mut app, KeyCode::Char('v'));
            press(&mut app, KeyCode::Char('j'));
            let with = buffer(&mut app, width, 24);
            assert!(!rows(&with).join("").contains("Poll"));
            for post in &mut app.posts {
                post.poll = None;
            }
            assert_eq!(buffer(&mut app, width, 24), with, "{width}");
        }
    }

    #[test]
    fn clicks_below_a_poll_card_hit_the_card_drawn_there() {
        for width in [80, 110] {
            for first in [0, 1] {
                let mut app = on_all(MICRO);
                let micro = app.selected;
                app.selected = micro - first;
                app.offset = app.selected;
                let buf = buffer(&mut app, width, 24);
                let screen = rows(&buf);
                // Every card region lines up with a drawn card.
                for (rect, target) in &app.hits.as_ref().unwrap().regions {
                    if let Target::Card(_) = target {
                        assert_eq!(buf[(rect.x, rect.y)].symbol(), "╭", "{width}");
                        if rect.bottom() < buf.area.height - 1 {
                            assert_eq!(buf[(rect.x, rect.bottom() - 1)].symbol(), "╰");
                        }
                    }
                }
                let (_, poll_y) = find(&buf, "Poll · 732 votes");
                let next = micro + 1;
                let next_post = app.view[next];
                let below = |needle: &str| {
                    find_all(&buf, needle)
                        .into_iter()
                        .find(|&(_, y)| y > poll_y)
                };
                // The next card's top border, right below the poll card's
                // bottom border, opens it, even when that is all that shows.
                let border = poll_y + 3;
                if border >= buf.area.height - 1 {
                    assert_eq!(first, 1, "{width}: off screen only below a card");
                    continue;
                }
                let corner = find_all(&buf, "╭")
                    .into_iter()
                    .find(|&(_, y)| y == border)
                    .unwrap_or_else(|| {
                        panic!("border at {width}, {first}:\n{}", screen.join("\n"))
                    });
                let mut opened = on_all(MICRO);
                opened.selected = micro - first;
                opened.offset = opened.selected;
                buffer(&mut opened, width, 24);
                click(&mut opened, (corner.0 + 5, border));
                assert_eq!(opened.shown_index(), Some(next_post), "{width}, {first}");
                // Its ▲, when that row is drawn.
                if let Some(up) = find_all(&buf, "▲")
                    .into_iter()
                    .find(|&(_, y)| y == border + 1)
                {
                    let score = app.posts[next_post].score;
                    click(&mut app, up);
                    assert_eq!(app.selected, next, "{width}");
                    assert_eq!(app.posts[next_post].score, score + 1);
                    assert_eq!(app.mode, Mode::Feed);
                } else {
                    assert_eq!(first, 1, "only clipped with a card above the poll card");
                }
                // Its author, when its meta row shows one.
                let author = app.posts[next_post].author;
                if let Some(at) = below(&format!("u/{author}")) {
                    buffer(&mut app, width, 24);
                    click(&mut app, at);
                    assert_eq!(app.profile.as_ref().unwrap().author, author);
                    press(&mut app, KeyCode::Esc);
                }
                // Its title opens it.
                let mut app2 = on_all(MICRO);
                app2.selected = micro - first;
                app2.offset = app2.selected;
                let buf = buffer(&mut app2, width, 24);
                let title: String = app2.posts[next_post].title.chars().take(12).collect();
                if let Some(at) = find_all(&buf, &title)
                    .into_iter()
                    .find(|&(_, y)| y > poll_y)
                {
                    click(&mut app2, at);
                    let shown = (app2.mode, app2.shown_index());
                    assert_eq!(shown, (Mode::Post { scroll: 0 }, Some(next_post)));
                }
                // The poll card's own row opens it, and its Save label saves it.
                let mut app3 = on_all(MICRO);
                app3.selected = micro - first;
                app3.offset = app3.selected;
                let buf = buffer(&mut app3, width, 24);
                let (sx, sy) = find_all(&buf, "☆ Save")
                    .into_iter()
                    .find(|&(_, y)| y == poll_y + 1)
                    .expect("the poll card's Save");
                click(&mut app3, (sx, sy));
                assert!(app3.posts[index_of(&app3, MICRO)].saved);
                assert_eq!((app3.selected, app3.mode), (micro, Mode::Feed));
                buffer(&mut app3, width, 24);
                click(&mut app3, find(&buf, "Poll · 732 votes"));
                assert_eq!(app3.shown_index(), Some(index_of(&app3, MICRO)));
            }
        }
    }

    #[test]
    fn polls_never_panic_down_to_1x1() {
        let mut states: Vec<App> = vec![open_poll(MICRO), open_poll(ENROLL), on_all(MICRO)];
        let mut voted = open_poll(SYDNEY);
        press(&mut voted, KeyCode::Char('3'));
        states.push(voted);
        let mut profile = on_all(MICRO);
        press(&mut profile, KeyCode::Char('u'));
        states.push(profile);
        for mut app in states {
            let mut sizes: Vec<(u16, u16)> = (1..=40)
                .flat_map(|w| (1..=12).map(move |h| (w, h)))
                .collect();
            sizes.extend([(80, 5), (200, 4), (30, 24), (80, 24), (110, 24)]);
            for (w, h) in sizes {
                buffer(&mut app, w, h);
                for (rect, _) in &app.hits.as_ref().unwrap().regions {
                    assert!(rect.right() <= w && rect.bottom() <= h, "{w}×{h}");
                }
            }
        }
    }

    #[test]
    fn polls_are_in_the_help_and_the_footer_sets_stay() {
        let listed = |section: Section, key: &str| {
            HELP.iter()
                .filter(|(s, ..)| *s == section)
                .flat_map(|(_, _, rows)| rows.iter())
                .any(|(keys, _)| keys.contains(&key))
        };
        assert!(listed(Section::Post, "1-9"));
        assert!(listed(Section::Mouse, "click option"));
        assert_eq!(help_width() + 4, 67, "the box is still 67 columns");
        let mut app = open_poll(MICRO);
        press(&mut app, KeyCode::Char('?'));
        let mut seen = String::new();
        for _ in 0..12 {
            seen.push_str(&rows(&buffer(&mut app, 80, 24)).join("\n"));
            press(&mut app, KeyCode::PageDown);
        }
        for line in [
            "1-9            vote for that option of an open poll, once",
            "click option   vote for it in an open poll, like its digit",
        ] {
            assert!(seen.contains(line), "{line:?}");
        }
        press(&mut app, KeyCode::Esc);

        // The post view's sets are the same with a poll, votable or not,
        // and still fit 80 columns.
        let width = |set: &[Hint]| -> usize {
            set.iter()
                .map(|(key, what)| key.chars().count() + what.chars().count() + 3)
                .sum()
        };
        let footer = |set: &[Hint]| -> String {
            set.iter()
                .map(|(key, what)| format!(" {key} {what} "))
                .collect::<String>()
                .trim_end()
                .to_owned()
        };
        assert_eq!(hints(&app), POST_HINTS);
        assert_eq!(footer_of(&buffer(&mut app, 80, 24)), footer(POST_HINTS));
        press(&mut app, KeyCode::Char('n'));
        assert_eq!(hints(&app), FOCUSED_HINTS);
        press(&mut app, KeyCode::Char('1'));
        buffer(&mut app, 80, 24);
        press(&mut app, KeyCode::Esc);
        assert_eq!(hints(&app), POST_HINTS, "voted");
        assert_eq!(footer_of(&buffer(&mut app, 80, 24)), footer(POST_HINTS));
        for set in [POST_HINTS, FOCUSED_HINTS, ACTIVE_FIND_HINTS] {
            assert!(width(set) <= 80);
        }
        assert_eq!(width(POST_HINTS), 79, "unchanged");

        // The poll's glyphs and texts are one cell per char.
        for text in [
            "✓",
            "█",
            "░",
            "…",
            "Poll closed · 1.8k votes · Voted",
            "[1] ",
        ] {
            assert_eq!(Line::raw(text).width(), text.chars().count(), "{text:?}");
            for ch in text.chars() {
                assert_eq!(Span::raw(ch.to_string()).width(), 1, "{ch:?}");
            }
        }
    }

    // ---- Saved comments ----

    /// Saves every comment of the seed's posts that `pick` picks.
    fn save_comments(app: &mut App, pick: impl Fn(&Comment) -> bool + Copy) {
        fn walk(comments: &mut [Comment], pick: impl Fn(&Comment) -> bool + Copy) {
            for comment in comments {
                if pick(comment) {
                    comment.saved = true;
                }
                walk(&mut comment.replies, pick);
            }
        }
        for post in &mut app.posts {
            walk(&mut post.comments, pick);
        }
    }

    /// The seed with the first Home post saved and two of its comments
    /// (dana's 98-point one and marco's), on Saved's Posts tab.
    fn saved_app() -> App {
        let mut app = App::new();
        press(&mut app, KeyCode::Char('s'));
        save_comments(&mut app, |c| {
            (c.author == "dana_k" && c.score == 98) || c.author == "marco_p"
        });
        for _ in 0..3 {
            press(&mut app, KeyCode::Char(']'));
        }
        assert_eq!(app.feed, Feed::Saved);
        app
    }

    fn tab_regions(app: &App) -> Vec<(Rect, ProfileTab)> {
        app.hits
            .as_ref()
            .expect("drawn")
            .regions
            .iter()
            .filter_map(|(rect, target)| match target {
                Target::Tab(tab) => Some((*rect, *tab)),
                _ => None,
            })
            .collect()
    }

    fn is_active_tab(buf: &Buffer, x: u16, y: u16) -> bool {
        let cell = &buf[(x, y)];
        cell.fg == ORANGE
            && cell
                .modifier
                .contains(Modifier::UNDERLINED | Modifier::BOLD)
    }

    #[test]
    fn saveds_box_has_its_tabs_above_the_sort_tabs_and_counts_the_active_one() {
        for (width, height) in [(110, 40), (80, 24)] {
            let mut app = saved_app();
            let buf = buffer(&mut app, width, height);
            let why = format!("{width}x{height}");
            let (x, y) = find(&buf, "Posts 1   Comments 2");
            let (nav, column) = main_column(width);
            assert_eq!((x, y), (nav + 2, 4), "{why}: the box's first row");
            assert_eq!(cut(&buf, nav, 8, 3), "╭ Saved ", "{why}");
            assert!(is_active_tab(&buf, x, y), "{why}: Posts active");
            assert_eq!(buf[(x + 10, y)].fg, DIM, "{why}: Comments dim");
            assert!(!buf[(x + 10, y)].modifier.contains(Modifier::UNDERLINED));
            // The second row is the usual one: sort tabs and the switch.
            let rows = rows(&buf);
            assert_eq!(
                cut(&buf, nav + 1, 33, 5),
                " 1 Hot   2 New   3 Top   4 Rising",
                "{why}"
            );
            assert!(rows[5].contains("▦ Card │"), "{why}: {}", rows[5]);
            let bottom = cut(&buf, nav, column, 6);
            assert!(
                bottom.starts_with('╰') && bottom.ends_with(" 1 posts ╯"),
                "{why}: {bottom}"
            );
            assert_eq!(cut(&buf, nav, 1, 7), "╭", "{why}: the card below");
            // Exactly the drawn labels are tabs; the sorts and the switch are
            // on the second row.
            let tabs = tab_regions(&app);
            assert_eq!(
                tabs,
                [
                    (Rect::new(x, y, 7, 1), ProfileTab::Posts),
                    (Rect::new(x + 10, y, 10, 1), ProfileTab::Comments),
                ],
                "{why}"
            );
            let hits = &app.hits.as_ref().unwrap().regions;
            for (rect, target) in hits {
                if matches!(target, Target::Sort(_) | Target::Density) {
                    assert_eq!(rect.y, 5, "{why}: {target:?}");
                }
            }
            assert_eq!(
                footer_of(&buf),
                " a/z vote  1-4 sort  [/] feed  / search  s save  t comments  ? help  q quit",
                "{why}"
            );

            // The Comments tab: the same box, the other tab active, and the
            // bottom edge counting comments.
            press(&mut app, KeyCode::Char('t'));
            let buf = buffer(&mut app, width, height);
            assert_eq!(find(&buf, "Posts 1   Comments 2"), (x, y), "{why}");
            assert!(is_active_tab(&buf, x + 10, y), "{why}: Comments active");
            assert_eq!(buf[(x, y)].fg, DIM, "{why}");
            assert_eq!(
                cut(&buf, nav + 1, 33, 5),
                " 1 Hot   2 New   3 Top   4 Rising",
                "{why}"
            );
            let bottom = cut(&buf, nav, column, 6);
            assert!(bottom.ends_with(" 2 comments ╯"), "{why}: {bottom}");
            assert_eq!(tab_regions(&app).len(), 2, "{why}");
            assert_eq!(
                footer_of(&buf),
                " j/k move  t posts  enter open  a/z vote  s save  [/] feed  ? help  q quit",
                "{why}"
            );
            // A click on the other label switches back.
            click(&mut app, (x + 3, y));
            assert_eq!(app.saved.tab, ProfileTab::Posts, "{why}");
            buffer(&mut app, width, height);
            click(&mut app, (x + 8, y));
            assert_eq!(app.saved.tab, ProfileTab::Posts, "{why}: the gap");
            click(&mut app, (x + 19, y));
            assert_eq!(app.saved.tab, ProfileTab::Comments, "{why}");
        }
    }

    #[test]
    fn every_other_feed_draws_its_tab_box_as_before() {
        let mut app = App::new();
        for _ in 0..app.groups.len() + 5 {
            for (width, height) in [(110, 40), (80, 24)] {
                let buf = buffer(&mut app, width, height);
                let why = format!("{:?} {width}", app.feed);
                let (nav, column) = main_column(width);
                let saved = app.feed == Feed::Saved;
                let sorts = if saved { 5 } else { 4 };
                assert_eq!(
                    cut(&buf, nav + 1, 33, sorts),
                    " 1 Hot   2 New   3 Top   4 Rising",
                    "{why}"
                );
                let bottom = cut(&buf, nav, column, sorts + 1);
                assert!(
                    bottom.starts_with('╰') && bottom.ends_with(" posts ╯"),
                    "{why}"
                );
                assert_eq!(tab_regions(&app).is_empty(), !saved, "{why}");
                assert_eq!(find_all(&buf, "Comments 0").is_empty(), !saved, "{why}");
            }
            press(&mut app, KeyCode::Char(']'));
        }
    }

    #[test]
    fn a_saved_comment_entry_names_its_author_and_ends_with_its_save_label() {
        for (width, height) in [(110, 40), (80, 24)] {
            let mut app = saved_app();
            press(&mut app, KeyCode::Char('t'));
            let buf = buffer(&mut app, width, height);
            let why = format!("{width}x{height}");
            let (x, y) = find(&buf, "▲ 98 ▼ · u/dana_k · 2h ago   ★ Saved");
            let (nav, _) = main_column(width);
            assert_eq!((x, y), (nav + 2, 9), "{why}: the first entry's score row");
            assert!(
                rows(&buf)[8].contains("w/Engineering · We deleted 40k"),
                "{why}"
            );
            assert_eq!(cut(&buf, x, 21, y + 1), "They are resting now.", "{why}");
            assert_eq!(buf[(x, y)].fg, DIM, "{why}: no vote");
            assert_eq!(buf[(x + 9, y)].fg, DIM, "{why}: the author");
            let star = &buf[(x + 29, y)];
            assert_eq!(star.symbol(), "★");
            assert_eq!(star.fg, ORANGE, "{why}");
            assert!(star.modifier.contains(Modifier::BOLD), "{why}");
            find(&buf, "▲ 402 ▼ · u/marco_p · 3h ago   ★ Saved");
            // The selected entry has an orange border.
            assert_eq!(buf[(nav, y - 2)].fg, ORANGE, "{why}");

            // `s` unsaves it in place: `☆ Save`, styled as on a card, and the
            // counts stay until a rebuild.
            press(&mut app, KeyCode::Char('s'));
            let buf = buffer(&mut app, width, height);
            assert_eq!(footer_of(&buf), " ✔ Comment unsaved", "{why}");
            let (sx, sy) = find(&buf, "▲ 98 ▼ · u/dana_k · 2h ago   ☆ Save");
            let label = &buf[(sx + 29, sy)];
            assert_eq!((label.symbol(), label.fg), ("☆", DIM), "{why}");
            assert!(label.modifier.contains(Modifier::BOLD), "{why}");
            find(&buf, "Posts 1   Comments 2");
            let (_, column) = main_column(width);
            assert!(
                cut(&buf, nav, column, 6).ends_with(" 2 comments ╯"),
                "{why}"
            );
            press(&mut app, KeyCode::Char('t'));
            press(&mut app, KeyCode::Char('t'));
            let buf = buffer(&mut app, width, height);
            find(&buf, "Posts 1   Comments 1");
            assert!(
                cut(&buf, nav, column, 6).ends_with(" 1 comments ╯"),
                "{why}"
            );
            find(&buf, "▲ 402 ▼ · u/marco_p · 3h ago   ★ Saved");
        }
    }

    #[test]
    fn an_empty_comments_tab_says_so() {
        for (width, height) in [(110, 40), (80, 24)] {
            let mut app = App::new();
            for key in [']', ']', ']', 't'] {
                press(&mut app, KeyCode::Char(key));
            }
            let buf = buffer(&mut app, width, height);
            find(&buf, "Posts 0   Comments 0");
            let (x, y) = find(&buf, "No saved comments yet");
            let (hx, hy) = find(&buf, "Press s on a focused comment to save it");
            assert_eq!(hy, y + 1);
            let (nav, column) = main_column(width);
            let centered = |x: u16, len: u16| (x - nav).abs_diff(nav + column - (x + len)) <= 1;
            assert!(centered(x, 21) && centered(hx, 39), "{x} {hx}");
            assert!(cut(&buf, nav, column, 6).ends_with(" 0 comments ╯"));
            let hits = &app.hits.as_ref().unwrap().regions;
            assert!(!hits.iter().any(|(_, t)| matches!(t, Target::Entry(_))));
            // The Posts tab keeps its own message.
            press(&mut app, KeyCode::Char('t'));
            let buf = buffer(&mut app, width, height);
            find(&buf, "No saved posts yet");
        }
    }

    #[test]
    fn rendered_clicks_and_the_wheel_on_the_comments_tab() {
        let mut app = saved_app();
        press(&mut app, KeyCode::Char('t'));
        let buf = buffer(&mut app, 110, 40);
        let (x, y) = find(&buf, "▲ 402 ▼ · u/marco_p");
        // The entry's border opens it, focused and on screen.
        click(&mut app, (x - 2, y - 2));
        assert!(matches!(app.mode, Mode::Post { .. }));
        let buf = buffer(&mut app, 110, 40);
        let (_, header) = find(&buf, "u/marco_p · 3h ago");
        assert!(is_focus_style(&buf, x, header));
        press(&mut app, KeyCode::Esc);
        press(&mut app, KeyCode::Esc);
        assert!(app.on_saved_comments());
        assert_eq!(app.saved.spot.selected, 1);
        // The wheel, from anywhere.
        buffer(&mut app, 110, 40);
        mouse(&mut app, MouseEventKind::ScrollUp, (0, 0));
        assert_eq!(app.saved.spot.selected, 0);
        mouse(&mut app, MouseEventKind::ScrollUp, (0, 0));
        assert_eq!(app.saved.spot.selected, 0, "clamped");
        // A sort tab goes to the Posts tab and sorts it.
        let buf = buffer(&mut app, 110, 40);
        click(&mut app, find(&buf, "New"));
        assert_eq!((app.saved.tab, app.sort), (ProfileTab::Posts, Sort::New));
    }

    #[test]
    fn saved_draws_at_any_size_without_panicking() {
        let mut sizes: Vec<(u16, u16)> = (1..=40)
            .flat_map(|w| (1..=12).map(move |h| (w, h)))
            .collect();
        sizes.extend([(30, 8), (80, 5), (200, 4), (80, 24), (110, 24)]);
        for comments in [false, true] {
            let mut app = saved_app();
            if comments {
                press(&mut app, KeyCode::Char('t'));
            }
            press(&mut app, KeyCode::Char('G'));
            for &(width, height) in &sizes {
                let buf = buffer(&mut app, width, height);
                let area = buf.area;
                for (rect, target) in &app.hits.as_ref().unwrap().regions {
                    assert!(
                        area.contains(rect.as_position()) || rect.is_empty(),
                        "{width}x{height}: {target:?} {rect:?}"
                    );
                }
                assert!(app.saved.spot.offset <= app.saved.spot.selected);
            }
        }
    }

    fn save_regions(app: &App) -> Vec<(Rect, CommentPath)> {
        app.hits
            .as_ref()
            .expect("drawn")
            .regions
            .iter()
            .filter_map(|(rect, target)| match target {
                Target::SaveComment(path) => Some((*rect, path.clone())),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn every_comment_draws_a_save_label_that_clicks_like_s() {
        let mut app = mine_post();
        press(&mut app, KeyCode::Enter);
        let buf = buffer(&mut app, 110, 40);
        // After `Share`, before `Edit` on yours.
        let ann = find(&buf, "u/ann");
        let ann_row = &rows(&buf)[usize::from(ann.1 + 2)];
        assert!(
            ann_row.contains(" ▲ 5 ▼   Reply   Share   ☆ Save  "),
            "{ann_row}"
        );
        find(&buf, "▲ 1 ▼   Reply   Share   ☆ Save   Edit   Delete");
        let regions = save_regions(&app);
        let paths: Vec<CommentPath> = regions.iter().map(|(_, p)| p.clone()).collect();
        assert_eq!(paths, [vec![0], vec![1], vec![1, 0], vec![2], vec![3]]);
        // Exactly on the drawn labels, but not the post's own `☆ Save`.
        let labels: Vec<(u16, u16)> = find_all(&buf, "☆ Save")
            .into_iter()
            .filter(|&(x, y)| x >= NAV_WIDTH && !rows(&buf)[usize::from(y)].contains('▤'))
            .collect();
        assert_eq!(
            regions.iter().map(|(r, _)| (r.x, r.y)).collect::<Vec<_>>(),
            labels
        );
        for (rect, _) in &regions {
            assert_eq!((rect.width, rect.height), (6, 1));
            assert_eq!(buf[(rect.x, rect.y)].fg, DIM, "styled as on a card");
        }
        // Its last cell focuses ann and saves her; the blank after does
        // nothing.
        let (ann_save, _) = regions[0];
        click(&mut app, (ann_save.right(), ann_save.y));
        assert_eq!((app.thread.focus.clone(), app.status), (None, None));
        click(&mut app, (ann_save.right() - 1, ann_save.y));
        assert_eq!(app.thread.focus, Some(vec![0]));
        assert!(app.posts[0].comments[0].saved);
        assert_eq!(app.status, Some("Comment saved"));
        let buf = buffer(&mut app, 110, 40);
        let saved = cut(&buf, ann_save.x, 7, ann_save.y);
        assert_eq!(saved, "★ Saved");
        assert_eq!(buf[(ann_save.x, ann_save.y)].fg, ORANGE);
        assert_eq!(save_regions(&app)[0].0.width, 7);
        click(&mut app, (ann_save.x, ann_save.y));
        assert!(!app.posts[0].comments[0].saved);
        assert_eq!(app.status, Some("Comment unsaved"));
        assert!(!app.posts[0].saved, "never the post");

        // None on a stub or a collapsed comment.
        focus_comment(&mut app, 2);
        press(&mut app, KeyCode::Char('D'));
        press(&mut app, KeyCode::Char('y'));
        buffer(&mut app, 110, 40);
        let paths: Vec<CommentPath> = save_regions(&app).into_iter().map(|(_, p)| p).collect();
        assert_eq!(
            paths,
            [vec![0], vec![1, 0], vec![2], vec![3]],
            "the stub has none"
        );
        focus_comment(&mut app, 1);
        press(&mut app, KeyCode::Enter);
        buffer(&mut app, 110, 40);
        let paths: Vec<CommentPath> = save_regions(&app).into_iter().map(|(_, p)| p).collect();
        assert_eq!(
            paths,
            [vec![1, 0], vec![2], vec![3]],
            "collapsed ann has none"
        );
        // And none in the feed.
        press(&mut app, KeyCode::Char('q'));
        buffer(&mut app, 110, 40);
        assert!(save_regions(&app).is_empty());
    }

    #[test]
    fn save_label_regions_are_only_the_drawn_cells_inside_the_viewport() {
        for width in 8..=70 {
            let (x, w) = main_column(width);
            let height = 16;
            let text = (x + 2)..(x + w).saturating_sub(2);
            let mut app = deep_thread();
            // Some saved, so both labels are seen.
            save_comments(&mut app, |c| c.score % 2 == 0);
            press(&mut app, KeyCode::Enter);
            let mut seen = 0;
            for _ in 0..60 {
                let buf = buffer(&mut app, width, height);
                for (rect, path) in save_regions(&app) {
                    let why = format!("{width}: {rect:?}");
                    assert!(rect.y >= 4 && rect.y < height - 2, "{why}: in the viewport");
                    assert!(text.contains(&rect.x) && rect.right() <= text.end, "{why}");
                    assert!((1..=7).contains(&rect.width) && rect.height == 1, "{why}");
                    let post = app.shown_post().unwrap();
                    let label = if app::comment(&post.comments, &path).unwrap().saved {
                        "★ Saved"
                    } else {
                        "☆ Save"
                    };
                    let cells = cut(&buf, rect.x, rect.width, rect.y);
                    let drawn: String = label.chars().take(usize::from(rect.width)).collect();
                    assert_eq!(cells, drawn, "{why}");
                    seen += 1;
                }
                let starts: Vec<_> = save_regions(&app).iter().map(|(r, _)| (r.x, r.y)).collect();
                for label in ["☆ Save", "★ Saved"] {
                    for at in find_all(&buf, label) {
                        // The post's own action row, and the nav's Saved.
                        if at.0 < x || rows(&buf)[usize::from(at.1)].contains('▤') {
                            continue;
                        }
                        assert!(starts.contains(&at), "{width}: {label} at {at:?}");
                    }
                }
                press(&mut app, KeyCode::Char('j'));
            }
            // `▲ 1 ▼   Reply   Share   ☆` needs 25 columns of text.
            assert!(seen > 0 || w < 30, "{width}: some label was clickable");
        }
    }

    #[test]
    fn saveds_footer_sets_fit_and_their_keys_are_in_the_help() {
        let width = |set: &[Hint]| -> usize {
            set.iter()
                .map(|(key, what)| key.chars().count() + what.chars().count() + 3)
                .sum()
        };
        assert_eq!(width(SAVED_POSTS_HINTS), 76);
        assert_eq!(width(SAVED_COMMENTS_HINTS), 75);
        assert!(SAVED_POSTS_HINTS.contains(&("t", "comments")));
        assert!(SAVED_COMMENTS_HINTS.contains(&("t", "posts")));
        assert!(SAVED_COMMENTS_HINTS.contains(&("s", "save")));
        let listed = |section: Section, key: &str| {
            HELP.iter()
                .filter(|(s, ..)| *s == section)
                .flat_map(|(_, _, rows)| rows.iter())
                .flat_map(|(keys, _)| keys.iter())
                .any(|k| *k == key || (key.chars().count() > 1 && k.eq_ignore_ascii_case(key)))
        };
        for (key, what) in SAVED_POSTS_HINTS {
            assert!(listed(Section::Feed, key), "{key}");
            assert_eq!(
                Line::raw(*key).width() + Line::raw(*what).width(),
                key.chars().count() + what.chars().count()
            );
        }
        for (key, what) in SAVED_COMMENTS_HINTS {
            assert!(listed(Section::Saved, key), "{key}");
            assert_eq!(
                Line::raw(*key).width() + Line::raw(*what).width(),
                key.chars().count() + what.chars().count()
            );
        }
        // Everything the Comments set leaves out is in its section too.
        for key in ["PgDn/PgUp", "g/G", "c", "1-4", "Tab", "/", "esc", "v", "C"] {
            assert!(listed(Section::Saved, key), "{key}");
        }
        // On screen at 80 columns, both views; a kept search shows the
        // kept-search set on Posts, and the Comments set on Comments.
        let mut app = saved_app();
        for _ in 0..2 {
            let posts = footer_of(&buffer(&mut app, 80, 24));
            assert!(posts.ends_with("t comments  ? help  q quit") && posts.chars().count() < 80);
            press(&mut app, KeyCode::Char('t'));
            let comments = footer_of(&buffer(&mut app, 80, 24));
            assert!(comments.contains("t posts") && comments.chars().count() < 80);
            press(&mut app, KeyCode::Char('t'));
            press(&mut app, KeyCode::Char('v'));
            // Esc with no kept search only clears the toast.
            press(&mut app, KeyCode::Esc);
        }
        press(&mut app, KeyCode::Char('/'));
        type_str(&mut app, "dead");
        press(&mut app, KeyCode::Enter);
        assert_eq!(
            footer_of(&buffer(&mut app, 80, 24)),
            " j/k move  enter open  / edit search  esc clear search  q quit"
        );
        press(&mut app, KeyCode::Char('t'));
        assert!(footer_of(&buffer(&mut app, 80, 24)).contains("t posts"));
        // A post opened from the Comments tab shows the post view's sets.
        press(&mut app, KeyCode::Enter);
        assert!(footer_of(&buffer(&mut app, 80, 24)).ends_with("esc unfocus"));
    }

    #[test]
    fn the_help_lists_saving_comments_and_saveds_tabs() {
        let row = |section: Section, key: &str| -> Option<&'static str> {
            HELP.iter()
                .filter(|(s, ..)| *s == section)
                .flat_map(|(_, _, rows)| rows.iter())
                .find(|(keys, _)| keys.contains(&key))
                .map(|(_, what)| *what)
        };
        assert_eq!(
            row(Section::Post, "s"),
            Some("save / unsave the focused comment, or the post")
        );
        assert!(row(Section::Feed, "t").unwrap().contains("on Saved"));
        assert_eq!(
            row(Section::Mouse, "click ☆ Save"),
            Some("save / unsave that comment, like s")
        );
        assert!(row(Section::Mouse, "click tab").unwrap().contains("Saved"));
        assert!(
            row(Section::Mouse, "click entry")
                .unwrap()
                .contains("saved")
        );
        assert_eq!(
            row(Section::Saved, "enter"),
            Some("open the comment in its post")
        );
        assert_eq!(
            HELP.iter().filter(|(s, ..)| *s == Section::Saved).count(),
            1
        );
        assert_eq!(help_width() + 4, 67, "the box is still 67 columns");
        // Opened from the Comments tab, its section comes first; from the
        // Posts tab, the feed's.
        let mut app = saved_app();
        press(&mut app, KeyCode::Char('?'));
        assert_eq!(headings(&app)[0], "Feed");
        press(&mut app, KeyCode::Char('?'));
        press(&mut app, KeyCode::Char('t'));
        press(&mut app, KeyCode::Char('?'));
        assert_eq!(headings(&app)[..2], ["Saved comments", "Feed"]);
        // On screen at 80x24, the rows of the section whole.
        let buf = buffer(&mut app, 80, 24);
        find(&buf, "Saved comments");
        find(&buf, "open the comment in its post");
        assert_eq!(help_box(&app).unwrap().width, 67);
    }
}
