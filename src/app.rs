use std::borrow::Cow;
use std::cmp::Reverse;
use std::collections::HashSet;
use std::ops::Range;

use ratatui::crossterm::event::KeyCode;
use ratatui::crossterm::event::KeyEvent;
use ratatui::crossterm::event::KeyModifiers;
use ratatui::crossterm::event::MouseButton;
use ratatui::crossterm::event::MouseEvent;
use ratatui::crossterm::event::MouseEventKind;
use ratatui::layout::Position;
use ratatui::layout::Rect;

use crate::data;
use crate::data::Comment;
use crate::data::Group;
use crate::data::MAX_BODY_CHARS;
use crate::data::MAX_COMMENT_CHARS;
use crate::data::MAX_TITLE_CHARS;
use crate::data::Post;
use crate::data::Vote;

const POPULAR_MIN_SCORE: i32 = 500;
const RISING_MAX_HOURS: u32 = 24;
/// The most chars the find bar takes.
pub(crate) const MAX_FIND_CHARS: usize = 100;
/// The toast for a key that a `[deleted]` stub refuses.
const DELETED: &str = "This comment was deleted";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Sort {
    Hot,
    New,
    Top,
    Rising,
}

impl Sort {
    pub(crate) const ALL: [Sort; 4] = [Sort::Hot, Sort::New, Sort::Top, Sort::Rising];

    pub(crate) fn label(self) -> &'static str {
        match self {
            Sort::Hot => "Hot",
            Sort::New => "New",
            Sort::Top => "Top",
            Sort::Rising => "Rising",
        }
    }

    fn next(self) -> Sort {
        match self {
            Sort::Hot => Sort::New,
            Sort::New => Sort::Top,
            Sort::Top => Sort::Rising,
            Sort::Rising => Sort::Hot,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Feed {
    Home,
    Popular,
    All,
    Saved,
    Hidden,
    Group(usize),
}

/// How the feed draws its posts: a bordered card each, or one row each.
/// Not saved: every run starts in `Card`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Density {
    Card,
    Compact,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Mode {
    Feed,
    Search,
    Post {
        scroll: u16,
    },
    /// The post view with the composer open below it. The draft is
    /// `App.draft`, and what it answers is `Thread.focus` (the post when
    /// `None`), which can't move while the composer is open. `scroll` is the
    /// post view's above the composer, which the renderer may have moved to
    /// keep the focused header visible; a submit carries it on. `restore` is
    /// the scroll from before the composer opened, which Esc goes back to.
    Compose {
        scroll: u16,
        restore: u16,
    },
    /// The post view with the find bar open below it. The text is in
    /// `App.find`. `scroll` and `restore` work as in `Compose`: `scroll` is
    /// the shrunk viewport's, which Enter carries on, and `restore` the
    /// scroll from before `/`, which Esc goes back to.
    Find {
        scroll: u16,
        restore: u16,
    },
    /// The Create a post form, in place of the feed column. Its fields are
    /// in `App.form`. The feed underneath (feed, sort, kept search, `view`,
    /// `selected`, `offset`, view) is left alone, so Esc goes back to it as
    /// it was.
    Create,
    /// A user's profile, in place of the feed column. Its state is in
    /// `App.profile`.
    Profile,
}

/// Which field of the Create a post form has the focus.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum Field {
    #[default]
    Title,
    Body,
}

/// The Create a post form's state, while it is open (`Mode::Create`). Reset
/// whenever the form opens, and on Esc and a post. Session state only.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct PostForm {
    /// The group it posts to, an index into `App.groups`.
    pub group: usize,
    /// Raw as typed, at most `MAX_TITLE_CHARS` chars. Required.
    pub title: String,
    /// Raw as typed, at most `MAX_BODY_CHARS` chars. Optional.
    pub body: String,
    pub field: Field,
}

/// A profile's two lists, and the Saved feed's two tabs, which are drawn
/// and clicked the same way.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum ProfileTab {
    #[default]
    Posts,
    Comments,
}

/// The Saved feed's tabs: Posts (the feed itself) and Comments (the saved
/// comments). Session state only: going to Saved starts on Posts with the
/// Comments selection at the top, and leaving it forgets all of this, except
/// for a trip into a post opened from the Comments tab (and a profile opened
/// from that post), which comes back to it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Saved {
    pub tab: ProfileTab,
    /// The Comments tab's list: every saved comment, by post and path,
    /// newest first (see `App::saved_comments`). Kept, not live: rebuilt
    /// only when you go to Saved, switch to the Comments tab, or come back
    /// to it from a post opened from it, so an unsave leaves its entry in
    /// place (showing `☆ Save`) until then, as an unsaved card stays in the
    /// Posts tab until the next rebuild.
    pub list: Vec<(usize, CommentPath)>,
    /// The Comments tab's selection and scroll, indices into `list`. The
    /// renderer maintains `offset`.
    pub spot: Spot,
    /// The post opened from the Comments tab (an index into `App.posts`),
    /// while the post view (or a profile opened from it) shows it.
    pub open: Option<usize>,
    /// The comment opened, at its current path in `open`'s tree: a submit
    /// or a delete there shifts it like `Thread.focus`, so going back can
    /// select it again. `None` once it was removed.
    pub comment: Option<CommentPath>,
}

/// Where a profile's list is: the selected entry and the first one drawn,
/// both indices into the tab's list. The renderer maintains `offset`, as it
/// does `App.offset` for the feed.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Spot {
    pub selected: usize,
    pub offset: usize,
}

/// Where going back from a profile lands: the feed, which nothing in the
/// profile touches, or the post view it was opened from, kept whole.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Origin {
    Feed,
    Post {
        scroll: u16,
        thread: Thread,
        find: Option<Find>,
    },
}

/// A user's profile, while it is open or a post opened from it is. Session
/// state only: never saved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Profile {
    pub author: &'static str,
    pub tab: ProfileTab,
    pub posts: Spot,
    pub comments: Spot,
    /// The one return point. `u` in a post opened from the profile replaces
    /// the profile but keeps it.
    pub origin: Origin,
    /// The post opened from the profile (an index into `App.posts`), while
    /// the post view shows it. `None` on the profile itself.
    pub open: Option<usize>,
}

/// An entry of a profile's list: a post, by index into `App.posts`, or a
/// comment, by its post's index and its path in that post's tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Entry {
    Post(usize),
    Comment(usize, CommentPath),
}

/// A profile's karma: the current scores (your votes included) of all of
/// the author's posts, hidden ones included, and of all of their comments,
/// and how many of each there are.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Karma {
    pub post: i64,
    pub comment: i64,
    pub posts: usize,
    pub comments: usize,
}

/// The `?` help overlay, while it is open. It sits on top of whatever mode
/// it was opened from and leaves that mode alone, so closing it returns to
/// exactly that screen. Session state only: never saved.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Help {
    /// The first line shown. The renderer clamps it to the content height
    /// and writes it back, as it does for `Mode::Post { scroll }`.
    pub scroll: u16,
}

/// A comment's position in a post's tree: its index among the top-level
/// comments, then among that comment's replies, and so on. The only changes
/// to a tree's shape while running are a comment you write, inserted first
/// among its siblings, and one of yours deleted with no replies, removed
/// (with any `[deleted]` stub above it left with none). `Thread::make_room`
/// and `Thread::close_gap` then shift every path that pointed past it, so a
/// path held in `Thread` keeps naming the same comment.
pub(crate) type CommentPath = Vec<usize>;

/// The open post's comment state. Reset whenever a post is opened.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Thread {
    pub focus: Option<CommentPath>,
    pub collapsed: HashSet<CommentPath>,
    /// Set when `focus` moves. The renderer scrolls the focused comment into
    /// view once and clears it, so scrolling afterwards is free.
    pub reveal: bool,
}

/// A comment that isn't hidden under a collapsed ancestor.
pub(crate) struct Shown<'a> {
    pub path: CommentPath,
    pub comment: &'a Comment,
    pub collapsed: bool,
}

/// Find in comments: the bar's text, while the bar is open or the find is
/// active (the bar closed with Enter on a match). Matches are never stored:
/// they are worked out from the tree whenever they are needed (see
/// `find_matches`), and the current match is simply `Thread.focus`, so a
/// comment you write can't leave a stale path behind. Session state only.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Find {
    /// Raw as typed, at most `MAX_FIND_CHARS` chars. Trimmed and folded
    /// when matched (see `Query::phrase`).
    pub text: String,
    /// While the bar is open, the thread as it was when `/` opened it: where
    /// typing starts looking from and what Esc puts back. Nothing can insert
    /// a comment while the bar is open, so its paths stay valid. Emptied when
    /// the bar closes with Enter.
    pub before: Thread,
}

/// The paths of the comments whose body matches `find`, at any depth and
/// whether or not they are hidden under a collapsed ancestor, in pre-order
/// (the order of `Thread::visible` with nothing collapsed).
pub(crate) fn find_matches(comments: &[Comment], find: &Query) -> Vec<CommentPath> {
    fn walk(comments: &[Comment], find: &Query, parent: &[usize], out: &mut Vec<CommentPath>) {
        for (i, comment) in comments.iter().enumerate() {
            let path = [parent, &[i]].concat();
            // A `[deleted]` stub has no text left to match.
            if !comment.deleted && find.found_in(&comment.body) {
                out.push(path.clone());
            }
            walk(&comment.replies, find, &path, out);
        }
    }
    let mut out = Vec::new();
    if !find.text.is_empty() {
        walk(comments, find, &[], &mut out);
    }
    out
}

impl Shown<'_> {
    pub(crate) fn depth(&self) -> usize {
        self.path.len() - 1
    }
}

impl Thread {
    /// The comments of `comments` not hidden by a collapsed ancestor, in
    /// display order: a comment, then its replies, then its next sibling.
    /// This is the only walk over the tree; moving the focus and rendering
    /// both use it.
    pub(crate) fn visible<'a>(&self, comments: &'a [Comment]) -> Vec<Shown<'a>> {
        fn walk<'a>(
            thread: &Thread,
            comments: &'a [Comment],
            parent: &[usize],
            out: &mut Vec<Shown<'a>>,
        ) {
            for (i, comment) in comments.iter().enumerate() {
                let path = [parent, &[i]].concat();
                let collapsed = thread.collapsed.contains(&path);
                out.push(Shown {
                    path: path.clone(),
                    comment,
                    collapsed,
                });
                if !collapsed {
                    walk(thread, &comment.replies, &path, out);
                }
            }
        }
        let mut out = Vec::new();
        walk(self, comments, &[], &mut out);
        out
    }

    /// Moves the focus to the next (or previous) visible comment, stopping at
    /// the ends. With no focus, only forward picks the first comment.
    fn step(&mut self, comments: &[Comment], forward: bool) {
        let shown = self.visible(comments);
        let at = match &self.focus {
            None if forward => 0,
            None => return,
            Some(focus) => {
                let at = shown
                    .iter()
                    .position(|s| &s.path == focus)
                    .expect("the focused comment should always be visible");
                if forward {
                    at + 1
                } else if at == 0 {
                    return;
                } else {
                    at - 1
                }
            }
        };
        if let Some(next) = shown.into_iter().nth(at) {
            self.focus = Some(next.path);
            self.reveal = true;
        }
    }

    /// Focuses the comment at `path` and makes it visible: every collapsed
    /// ancestor is expanded, and the comment itself if it is collapsed. No
    /// other comment's collapse state changes. Asks for a reveal, like
    /// `n`/`p`.
    fn show(&mut self, path: &[usize]) {
        for end in 1..=path.len() {
            self.collapsed.remove(&path[..end]);
        }
        self.focus = Some(path.to_vec());
        self.reveal = true;
    }

    fn toggle_collapse(&mut self) {
        let Some(focus) = &self.focus else {
            return;
        };
        if !self.collapsed.remove(focus) {
            self.collapsed.insert(focus.clone());
        }
    }

    /// Makes room for a comment about to be inserted at `at`: every sibling
    /// from index `at.last()` on moves one index up, and so does every
    /// descendant of one, since its path starts with its ancestor's. Each
    /// path in `focus` and `collapsed` then still names the comment it named
    /// before the insert. Paths elsewhere in the tree (ancestors of `at`,
    /// earlier siblings and their descendants, other branches) don't change.
    fn make_room(&mut self, at: &[usize]) {
        self.collapsed = self
            .collapsed
            .drain()
            .map(|mut path| {
                shift(&mut path, at);
                path
            })
            .collect();
        if let Some(focus) = &mut self.focus {
            shift(focus, at);
        }
    }

    /// The reverse of `make_room`, after the comment at `at` and everything
    /// under it were removed: every later sibling, and every descendant of
    /// one, moves one index down, and the removed comments' own entries
    /// leave `collapsed`. A focus on a removed comment moves to `next` (see
    /// `successor`) and asks for a reveal, like `n`/`p`; any other focus
    /// just follows its comment.
    fn close_gap(&mut self, at: &[usize], next: Option<CommentPath>) {
        self.collapsed = self
            .collapsed
            .drain()
            .filter_map(|path| unshift(&path, at))
            .collect();
        if let Some(focus) = self.focus.take() {
            self.focus = unshift(&focus, at);
            if self.focus.is_none() {
                self.focus = next;
                self.reveal = self.focus.is_some();
            }
        }
    }
}

/// Shifts `path` for a comment inserted at `at`: when it names a sibling
/// from index `at.last()` on, or a descendant of one, that index goes up by
/// one. Every other path stays.
fn shift(path: &mut CommentPath, at: &[usize]) {
    let Some((&index, parent)) = at.split_last() else {
        return;
    };
    let depth = parent.len();
    if path.len() > depth && path[..depth] == *parent && path[depth] >= index {
        path[depth] += 1;
    }
}

/// Where `path` goes once the comment at `at` and everything under it are
/// removed: `None` for those, one index down for a later sibling of `at` or
/// a descendant of one, and the same path for every other. The reverse of
/// `shift`.
fn unshift(path: &[usize], at: &[usize]) -> Option<CommentPath> {
    let Some((&index, parent)) = at.split_last() else {
        return Some(path.to_vec());
    };
    if path.starts_with(at) {
        return None;
    }
    let mut path = path.to_vec();
    let depth = parent.len();
    if path.len() > depth && path[..depth] == *parent && path[depth] > index {
        path[depth] -= 1;
    }
    Some(path)
}

/// Where the focus goes when the comment that was at `at` is removed from
/// `comments` (already done): the comment that took its place among its
/// siblings, else its previous sibling, else its parent, else nothing (it
/// was the post's last comment).
fn successor(comments: &[Comment], at: &[usize]) -> Option<CommentPath> {
    let (&index, parent) = at.split_last()?;
    let siblings = if parent.is_empty() {
        comments.len()
    } else {
        comment(comments, parent)?.replies.len()
    };
    if index < siblings {
        Some(at.to_vec())
    } else if index > 0 {
        Some([parent, &[index - 1]].concat())
    } else if !parent.is_empty() {
        Some(parent.to_vec())
    } else {
        None
    }
}

/// Removes the comment at `path` from `comments`, with everything under it.
fn remove(comments: &mut Vec<Comment>, path: &[usize]) -> Option<Comment> {
    let (&index, parent) = path.split_last()?;
    let list = if parent.is_empty() {
        comments
    } else {
        &mut comment_mut(comments, parent)?.replies
    };
    (index < list.len()).then(|| list.remove(index))
}

/// The selected and first drawn entries of a profile's Comments tab, by
/// post and path, so they can be found again after a path moves.
type KeptEntries = (Option<(usize, CommentPath)>, Option<(usize, CommentPath)>);

/// Something on screen that a left click acts on. What it does depends on
/// the mode (see `App::on_mouse`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Target {
    /// A card or a compact row, by index into `view`: any cell of its drawn
    /// rectangle.
    Card(usize),
    /// A card's or compact row's `▲` (`Vote::Up`) or `▼` (`Vote::Down`).
    Vote(usize, Vote),
    /// A card's `☆ Save` or `★ Saved` label, or a compact row's `☆` / `★`.
    Save(usize),
    /// A sort tab: its number and label.
    Sort(Sort),
    /// The view switch on the sort-tab row (`▦ Card` / `≡ Compact`).
    Density,
    /// A nav entry.
    Feed(Feed),
    /// The header search box.
    Search,
    /// A comment's header row in the post view.
    Comment(CommentPath),
    /// The help overlay's box. While it is open, it is the only region.
    Help,
    /// The `Reply` label on a comment's action row in the post view.
    Reply(CommentPath),
    /// The right sidebar's "Create Post" button, exactly its drawn cells.
    /// Only drawn on Home, Popular, All, Saved and Hidden.
    CreatePost,
    /// The drawn cells of `u/<author>` on a card's meta row, by index into
    /// the list the card is in (`view`, or a profile's Posts).
    Author(usize),
    /// A tab label on a profile: `Posts N` or `Comments M`.
    Tab(ProfileTab),
    /// A comment entry on a profile's Comments tab, by index into that list.
    Entry(usize),
    /// The `Edit` label on the action row of one of your comments in the
    /// post view.
    Edit(CommentPath),
    /// The `Delete` label on the action row of one of your comments in the
    /// post view.
    Delete(CommentPath),
    /// An option's row of a votable poll in the post view: the post, by
    /// index into `posts`, and the option, by index into its options. Only
    /// recorded while the poll takes your vote.
    PollOption(usize, usize),
    /// The `☆ Save` / `★ Saved` label on a comment's action row in the post
    /// view.
    SaveComment(CommentPath),
}

/// What the most recent frame drew where, written by the renderer on every
/// frame so that a click acts on what is on screen. While the help is open,
/// it describes only the help: its box and its scroll clamp.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Hits {
    /// Clickable regions in drawing order. Where they overlap (a card's `▲`
    /// inside the card), the later one wins.
    pub regions: Vec<(Rect, Target)>,
    /// The scroll clamp of what the wheel scrolls: the help while it is open,
    /// else the post view. 0 in the feed.
    pub max_scroll: u16,
}

impl Hits {
    fn at(&self, column: u16, row: u16) -> Option<&Target> {
        let pos = Position::new(column, row);
        self.regions
            .iter()
            .rev()
            .find(|(rect, _)| rect.contains(pos))
            .map(|(_, target)| target)
    }
}

/// The comment at `path` in `comments` (see `CommentPath`).
pub(crate) fn comment<'a>(comments: &'a [Comment], path: &[usize]) -> Option<&'a Comment> {
    let (&first, rest) = path.split_first()?;
    let comment = comments.get(first)?;
    if rest.is_empty() {
        Some(comment)
    } else {
        self::comment(&comment.replies, rest)
    }
}

/// The comment at `path` in `comments` (see `CommentPath`).
pub(crate) fn comment_mut<'a>(
    comments: &'a mut [Comment],
    path: &[usize],
) -> Option<&'a mut Comment> {
    let (&first, rest) = path.split_first()?;
    let comment = comments.get_mut(first)?;
    if rest.is_empty() {
        Some(comment)
    } else {
        comment_mut(&mut comment.replies, rest)
    }
}

/// Applies `vote` to a post's or comment's `current` vote and `score`: ±1, or
/// ±2 when flipping, and repeating a vote clears it.
pub(crate) fn cast(current: &mut Vote, score: &mut i32, vote: Vote) {
    let value = |v: Vote| match v {
        Vote::Up => 1,
        Vote::None => 0,
        Vote::Down => -1,
    };
    let new = if *current == vote { Vote::None } else { vote };
    *score += value(new) - value(*current);
    *current = new;
}

pub(crate) struct App {
    pub groups: Vec<Group>,
    pub posts: Vec<Post>,
    /// Indices into `posts` for the current feed, filter and sort.
    pub view: Vec<usize>,
    pub selected: usize,
    /// Index into `view` of the first card drawn; maintained by the renderer.
    pub offset: usize,
    /// Card or Compact. Toggling it doesn't rebuild `view`.
    pub density: Density,
    pub sort: Sort,
    pub feed: Feed,
    pub mode: Mode,
    pub query: String,
    /// `query` parsed; refreshed with `view` on every rebuild.
    pub search: Query,
    /// Comment focus and collapse state of the open post.
    pub thread: Thread,
    /// The `?` overlay, when open. Keys and clicks go to it, not to `mode`.
    pub help: Option<Help>,
    /// Clickable regions of the most recent frame; `None` until the first.
    pub hits: Option<Hits>,
    /// The composer's text, raw as typed. Only used in `Mode::Compose`.
    /// Emptied when the composer opens for a comment or a reply, and set to
    /// the comment's body when it opens to edit one.
    pub draft: String,
    /// Whether the composer is editing the focused comment (`e`) rather than
    /// answering it. Only meaningful in `Mode::Compose`.
    pub editing: bool,
    /// The comment `D` asked about, while the footer asks `Delete this
    /// comment? (y/n)`: always the focused one. The next key press, click
    /// or wheel event answers, and only `y` deletes.
    pub deleting: Option<CommentPath>,
    /// Find in comments, while the bar is open (`Mode::Find`) or a find is
    /// active. Cleared when a post is opened and when you go back to the feed.
    pub find: Option<Find>,
    /// The Create a post form. Only used in `Mode::Create`.
    pub form: PostForm,
    pub status: Option<&'static str>,
    /// The `Match k of N` toast after `n`/`p` with a find active. A toast
    /// like `status` (which only holds fixed strings), cleared with it.
    pub match_toast: Option<(usize, usize)>,
    /// The open profile, also while a post opened from it is shown. `None`
    /// otherwise. Session state only.
    pub profile: Option<Profile>,
    /// The Saved feed's tabs: which one is shown, the Comments tab's kept
    /// list and selection, and the post opened from it. Session state only.
    pub saved: Saved,
    pub karma: u32,
    pub should_quit: bool,
}

/// One wheel notch: 3 lines down or up from `scroll`, clamped to `max` as
/// the last frame drew it. Never moves a scroll already past `max` further.
fn wheel_scroll(scroll: u16, delta: isize, max: u16) -> u16 {
    if delta > 0 {
        scroll.saturating_add(3).min(max.max(scroll))
    } else {
        scroll.saturating_sub(3)
    }
}

/// Reddit's "hot" ranking, with its 45000 second decay expressed in hours.
fn hot(post: &Post) -> f64 {
    let s = f64::from(post.score);
    s.signum() * s.abs().max(1.0).log10() - f64::from(post.hours_ago) / 12.5
}

fn rising(post: &Post) -> f64 {
    f64::from(post.score) / (f64::from(post.hours_ago) + 2.0)
}

/// Lowercases `text` and turns each whitespace run into one space. Each folded
/// char comes with the range of chars of `text` it stands for: one char, the
/// whole whitespace run, or the char that lowercased into several.
fn fold(text: &str) -> (Vec<char>, Vec<Range<usize>>) {
    let mut folded = Vec::new();
    let mut origin: Vec<Range<usize>> = Vec::new();
    for (i, ch) in text.chars().enumerate() {
        if ch.is_whitespace() {
            match origin.last_mut() {
                Some(run) if folded.last() == Some(&' ') && run.end == i => run.end = i + 1,
                _ => {
                    folded.push(' ');
                    origin.push(i..i + 1);
                }
            }
        } else {
            for lower in ch.to_lowercase() {
                folded.push(lower);
                origin.push(i..i + 1);
            }
        }
    }
    (folded, origin)
}

fn folded(text: &str) -> String {
    fold(text).0.into_iter().collect()
}

/// A parsed search query. Free-text terms must all match; filter values of the
/// same kind are alternatives. Every string is stored folded (see `fold`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Query {
    pub text: Vec<String>,
    pub groups: Vec<String>,
    pub authors: Vec<String>,
    pub flairs: Vec<String>,
    /// `is:` values. Only `read`, `unread` and `poll` match a post; any
    /// other value matches none.
    pub states: Vec<String>,
}

impl Query {
    /// Splits on whitespace outside double quotes; an unclosed quote runs to
    /// the end. An unquoted term starting with `w/`, `u/`, `flair:` or `is:`
    /// (in any case) is a filter on the rest of it. Terms and filter values that are
    /// empty or only whitespace (`""`, `" "`, `w/`) are dropped; others keep
    /// any leading or trailing space.
    pub(crate) fn parse(input: &str) -> Query {
        let mut terms: Vec<(String, bool)> = Vec::new();
        let mut cur: Option<(String, bool)> = None;
        let mut quoted = false;
        for ch in input.chars() {
            if ch.is_whitespace() && !quoted {
                terms.extend(cur.take());
                continue;
            }
            let (term, _) = cur.get_or_insert_with(|| (String::new(), ch == '"'));
            if ch == '"' {
                quoted = !quoted;
            } else {
                term.push(ch);
            }
        }
        terms.extend(cur);

        let mut query = Query::default();
        for (term, starts_quoted) in terms {
            let filter = [
                ("w/", &mut query.groups),
                ("u/", &mut query.authors),
                ("flair:", &mut query.flairs),
                ("is:", &mut query.states),
            ]
            .into_iter()
            .filter(|_| !starts_quoted)
            .find(|(prefix, _)| {
                term.get(..prefix.len())
                    .is_some_and(|head| head.eq_ignore_ascii_case(prefix))
            });
            let (value, list) = match filter {
                Some((prefix, list)) => (&term[prefix.len()..], list),
                None => (term.as_str(), &mut query.text),
            };
            let value = folded(value);
            if value.chars().any(|ch| ch != ' ') {
                list.push(value);
            }
        }
        query
    }

    /// True when nothing is left to filter by, as for a blank query.
    pub(crate) fn is_empty(&self) -> bool {
        self.text.is_empty()
            && self.groups.is_empty()
            && self.authors.is_empty()
            && self.flairs.is_empty()
            && self.states.is_empty()
    }

    pub(crate) fn matches(&self, post: &Post, group: &str) -> bool {
        let starts_with = |values: &[String], field: Option<&str>| {
            values.is_empty()
                || field.is_some_and(|field| {
                    let field = folded(field);
                    values.iter().any(|v| field.starts_with(v.as_str()))
                })
        };
        // `is:` values are whole words, not prefixes: `is:re` is no `is:read`.
        let state = self.states.is_empty()
            || self.states.iter().any(|v| match v.as_str() {
                "read" => post.read,
                "unread" => !post.read,
                "poll" => post.poll.is_some(),
                _ => false,
            });
        if !(state
            && starts_with(&self.groups, Some(group))
            && starts_with(&self.authors, Some(post.author))
            && starts_with(&self.flairs, post.flair))
        {
            return false;
        }
        if self.text.is_empty() {
            return true;
        }
        let fields = [&*post.title, &*post.body, post.author, group].map(folded);
        self.text
            .iter()
            .all(|term| fields.iter().any(|field| field.contains(term.as_str())))
    }

    /// The find bar's query: `text`, trimmed at both ends, as one literal
    /// phrase (no quotes, no filters), folded like a free-text term. Blank
    /// text gives a query with no terms, which matches and highlights
    /// nothing.
    pub(crate) fn phrase(text: &str) -> Query {
        let term = folded(text.trim());
        Query {
            text: if term.is_empty() { vec![] } else { vec![term] },
            ..Query::default()
        }
    }

    /// Whether `text` contains every free-text term, compared as `matches`
    /// compares them. False with no terms.
    pub(crate) fn found_in(&self, text: &str) -> bool {
        if self.text.is_empty() {
            return false;
        }
        let text = folded(text);
        self.text.iter().all(|term| text.contains(term.as_str()))
    }

    /// For each char of `text`, whether it is part of an occurrence of a
    /// free-text term. Overlapping occurrences simply mark the same chars.
    pub(crate) fn highlights(&self, text: &str) -> Vec<bool> {
        let mut marked = vec![false; text.chars().count()];
        if self.text.is_empty() {
            return marked;
        }
        let (folded, origin) = fold(text);
        for term in &self.text {
            let term: Vec<char> = term.chars().collect();
            for start in 0..(folded.len() + 1).saturating_sub(term.len()) {
                if folded[start..start + term.len()] == term[..] {
                    let chars = origin[start].start..origin[start + term.len() - 1].end;
                    marked[chars].fill(true);
                }
            }
        }
        marked
    }
}

impl App {
    pub(crate) fn new() -> Self {
        Self::with_data(data::groups(), data::posts())
    }

    pub(crate) fn with_data(groups: Vec<Group>, posts: Vec<Post>) -> Self {
        let mut app = App {
            groups,
            posts,
            view: Vec::new(),
            selected: 0,
            offset: 0,
            density: Density::Card,
            sort: Sort::Hot,
            feed: Feed::Home,
            mode: Mode::Feed,
            query: String::new(),
            search: Query::default(),
            thread: Thread::default(),
            help: None,
            hits: None,
            draft: String::new(),
            editing: false,
            deleting: None,
            find: None,
            form: PostForm::default(),
            status: None,
            match_toast: None,
            profile: None,
            saved: Saved::default(),
            karma: 1_337,
            should_quit: false,
        };
        app.refresh();
        app
    }

    pub(crate) fn selected_post(&self) -> Option<&Post> {
        self.view.get(self.selected).map(|&i| &self.posts[i])
    }

    /// The post the post view shows (the composer and the find bar
    /// included): the one opened from a profile, or else `base_post`. A post
    /// opened from a profile, or from Saved's Comments tab, needn't be in
    /// the feed, and opening it leaves `view`, `selected` and `offset` alone.
    pub(crate) fn shown_index(&self) -> Option<usize> {
        match self.profile.as_ref().and_then(|profile| profile.open) {
            Some(i) => Some(i),
            None => self.base_post(),
        }
    }

    /// The post the post view shows when no profile is involved: the one
    /// opened from Saved's Comments tab, or else the feed's selected post.
    /// It is also the post of a post view kept in `Origin::Post`, since `u`
    /// only keeps one when no profile is open.
    fn base_post(&self) -> Option<usize> {
        self.saved
            .open
            .or_else(|| self.view.get(self.selected).copied())
    }

    /// Whether the Saved feed's Comments tab is the one shown (or the one
    /// to go back to from a post opened from it).
    pub(crate) fn on_saved_comments(&self) -> bool {
        self.feed == Feed::Saved && self.saved.tab == ProfileTab::Comments
    }

    /// Every saved comment, on every post (hidden ones and under a
    /// collapsed comment included; a `[deleted]` stub is never saved),
    /// newest first, ties in seed order: by post, then in pre-order within
    /// the post, as on a profile's Comments tab. What Saved's Comments tab
    /// lists when it is rebuilt.
    pub(crate) fn saved_comments(&self) -> Vec<(usize, CommentPath)> {
        fn walk(comments: &[Comment], parent: &[usize], out: &mut Vec<(CommentPath, u32)>) {
            for (i, comment) in comments.iter().enumerate() {
                let path = [parent, &[i]].concat();
                if comment.saved && !comment.deleted {
                    out.push((path.clone(), comment.hours_ago));
                }
                walk(&comment.replies, &path, out);
            }
        }
        let mut found: Vec<(usize, CommentPath, u32)> = Vec::new();
        for (i, post) in self.posts.iter().enumerate() {
            let mut out = Vec::new();
            walk(&post.comments, &[], &mut out);
            found.extend(out.into_iter().map(|(path, hours)| (i, path, hours)));
        }
        found.sort_by_key(|(_, _, hours)| *hours);
        found.into_iter().map(|(i, path, _)| (i, path)).collect()
    }

    pub(crate) fn shown_post(&self) -> Option<&Post> {
        self.shown_index().map(|i| &self.posts[i])
    }

    /// The post that `a`/`z`, `s` and `m` act on: the selected card in the
    /// feed, the shown post in the post view, and the selected post on a
    /// profile's Posts tab (none on its Comments tab). Saved's Comments tab
    /// has keys of its own (`on_saved_key`) and never asks.
    fn current_post(&self) -> Option<usize> {
        match self.mode {
            Mode::Feed | Mode::Search => self.view.get(self.selected).copied(),
            Mode::Post { .. } | Mode::Compose { .. } | Mode::Find { .. } => self.shown_index(),
            Mode::Create => None,
            Mode::Profile => match self.profile_entry() {
                Some(Entry::Post(i)) => Some(i),
                _ => None,
            },
        }
    }

    /// `author`'s posts that aren't hidden, from every group, newest first
    /// (ties in seed order): a profile's Posts tab.
    pub(crate) fn profile_posts(&self, author: &str) -> Vec<usize> {
        let mut posts: Vec<usize> = (0..self.posts.len())
            .filter(|&i| self.posts[i].author == author && !self.posts[i].hidden)
            .collect();
        posts.sort_by_key(|&i| self.posts[i].hours_ago);
        posts
    }

    /// Every comment by `author`, on every post (hidden ones and under a
    /// collapsed comment included, `[deleted]` stubs not), newest first. Ties stay in seed order:
    /// by post, then in pre-order within the post. A profile's Comments tab.
    pub(crate) fn profile_comments(&self, author: &str) -> Vec<(usize, CommentPath)> {
        fn walk(
            comments: &[Comment],
            author: &str,
            parent: &[usize],
            out: &mut Vec<(CommentPath, u32)>,
        ) {
            for (i, comment) in comments.iter().enumerate() {
                let path = [parent, &[i]].concat();
                // A `[deleted]` stub is no one's.
                if comment.author == author && !comment.deleted {
                    out.push((path.clone(), comment.hours_ago));
                }
                walk(&comment.replies, author, &path, out);
            }
        }
        let mut found: Vec<(usize, CommentPath, u32)> = Vec::new();
        for (i, post) in self.posts.iter().enumerate() {
            let mut out = Vec::new();
            walk(&post.comments, author, &[], &mut out);
            found.extend(out.into_iter().map(|(path, hours)| (i, path, hours)));
        }
        found.sort_by_key(|(_, _, hours)| *hours);
        found.into_iter().map(|(i, path, _)| (i, path)).collect()
    }

    /// `author`'s post and comment karma, and how many of each they wrote.
    pub(crate) fn karma_of(&self, author: &str) -> Karma {
        let mut karma = Karma::default();
        for post in self.posts.iter().filter(|post| post.author == author) {
            karma.post += i64::from(post.score);
            karma.posts += 1;
        }
        for (i, path) in self.profile_comments(author) {
            if let Some(comment) = comment(&self.posts[i].comments, &path) {
                karma.comment += i64::from(comment.score);
                karma.comments += 1;
            }
        }
        karma
    }

    /// The open profile's active tab's list.
    pub(crate) fn profile_entries(&self) -> Vec<Entry> {
        let Some(profile) = &self.profile else {
            return Vec::new();
        };
        match profile.tab {
            ProfileTab::Posts => self
                .profile_posts(profile.author)
                .into_iter()
                .map(Entry::Post)
                .collect(),
            ProfileTab::Comments => self
                .profile_comments(profile.author)
                .into_iter()
                .map(|(i, path)| Entry::Comment(i, path))
                .collect(),
        }
    }

    /// The open profile's active tab's `Spot`.
    pub(crate) fn profile_spot(&self) -> Option<Spot> {
        self.profile.as_ref().map(|profile| match profile.tab {
            ProfileTab::Posts => profile.posts,
            ProfileTab::Comments => profile.comments,
        })
    }

    pub(crate) fn profile_spot_mut(&mut self) -> Option<&mut Spot> {
        self.profile.as_mut().map(|profile| match profile.tab {
            ProfileTab::Posts => &mut profile.posts,
            ProfileTab::Comments => &mut profile.comments,
        })
    }

    /// The selected entry of the open profile's active tab, if it has any.
    pub(crate) fn profile_entry(&self) -> Option<Entry> {
        let spot = self.profile_spot()?;
        self.profile_entries().into_iter().nth(spot.selected)
    }

    pub(crate) fn feed_name(&self) -> String {
        match self.feed {
            Feed::Home => "Home".to_owned(),
            Feed::Popular => "Popular".to_owned(),
            Feed::All => "All".to_owned(),
            Feed::Saved => "Saved".to_owned(),
            Feed::Hidden => "Hidden".to_owned(),
            Feed::Group(g) => format!("w/{}", self.groups[g].name),
        }
    }

    /// A hidden post belongs to the Hidden feed and to no other.
    fn in_feed(&self, post: &Post) -> bool {
        if post.hidden != (self.feed == Feed::Hidden) {
            return false;
        }
        match self.feed {
            Feed::Home => self.groups[post.group].joined,
            Feed::Popular => post.score >= POPULAR_MIN_SCORE,
            Feed::All | Feed::Hidden => true,
            Feed::Saved => post.saved,
            Feed::Group(g) => post.group == g,
        }
    }

    /// Rebuilds `view` and resets the selection to the top of the feed.
    pub(crate) fn refresh(&mut self) {
        self.search = Query::parse(&self.query);
        let mut view: Vec<usize> = (0..self.posts.len())
            .filter(|&i| {
                let post = &self.posts[i];
                self.in_feed(post)
                    && self.search.matches(post, self.groups[post.group].name)
                    && (self.sort != Sort::Rising || post.hours_ago < RISING_MAX_HOURS)
            })
            .collect();

        let posts = &self.posts;
        match self.sort {
            Sort::Hot => view.sort_by(|&a, &b| hot(&posts[b]).total_cmp(&hot(&posts[a]))),
            // Your posts are newer than any seed post of the same age, and
            // the later of two of yours is the newer.
            Sort::New => {
                view.sort_by_key(|&i| (posts[i].hours_ago, Reverse(posts[i].mine.then_some(i))));
            }
            Sort::Top => view.sort_by_key(|&i| Reverse(posts[i].score)),
            Sort::Rising => view.sort_by(|&a, &b| rising(&posts[b]).total_cmp(&rising(&posts[a]))),
        }

        self.view = view;
        self.selected = 0;
        self.offset = 0;
    }

    fn set_sort(&mut self, sort: Sort) {
        self.sort = sort;
        self.refresh();
    }

    fn feeds(&self) -> Vec<Feed> {
        [
            Feed::Home,
            Feed::Popular,
            Feed::All,
            Feed::Saved,
            Feed::Hidden,
        ]
        .into_iter()
        .chain((0..self.groups.len()).map(Feed::Group))
        .collect()
    }

    fn cycle_feed(&mut self, forward: bool) {
        let feeds = self.feeds();
        let n = feeds.len();
        let cur = feeds
            .iter()
            .position(|&f| f == self.feed)
            .expect("should always be on one of the listed feeds");
        self.set_feed(
            feeds[if forward {
                (cur + 1) % n
            } else {
                (cur + n - 1) % n
            }],
        );
        self.refresh();
    }

    /// Switches to `feed`, without rebuilding `view` (the caller does).
    /// Saved's tabs are forgotten: going to Saved always starts on its Posts
    /// tab with the Comments selection at the top, and builds the Comments
    /// list afresh (so its count shows on the Posts tab too).
    fn set_feed(&mut self, feed: Feed) {
        self.feed = feed;
        self.saved = Saved::default();
        if feed == Feed::Saved {
            self.saved.list = self.saved_comments();
        }
    }

    /// Rebuilds Saved's Comments list, the selection and scroll kept as
    /// indices and clamped to it.
    fn rebuild_saved(&mut self) {
        self.saved.list = self.saved_comments();
        let spot = &mut self.saved.spot;
        spot.selected = spot.selected.min(self.saved.list.len().saturating_sub(1));
        spot.offset = spot.offset.min(spot.selected);
    }

    /// Shows Saved's `tab`. Switching to Comments rebuilds its list. The
    /// Posts tab is the feed itself, which isn't rebuilt. Both tabs record
    /// different targets in the same place, so the last frame's regions go.
    fn switch_saved_tab(&mut self, tab: ProfileTab) {
        if self.feed != Feed::Saved || self.saved.tab == tab {
            return;
        }
        self.saved.tab = tab;
        if tab == ProfileTab::Comments {
            self.rebuild_saved();
        }
        self.drop_regions();
    }

    fn move_saved(&mut self, delta: isize) {
        let last = self.saved.list.len().saturating_sub(1);
        let spot = &mut self.saved.spot;
        spot.selected = spot.selected.saturating_add_signed(delta).min(last);
    }

    /// Saves or unsaves the comment at `path` on post `post`, with the toast
    /// `Comment saved` / `Comment unsaved`. A `[deleted]` stub is never
    /// saved: nothing happens, no toast. The post's own `saved` stays.
    fn toggle_comment_save(&mut self, post: usize, path: &[usize]) {
        let Some(comment) = comment_mut(&mut self.posts[post].comments, path) else {
            return;
        };
        if comment.deleted {
            return;
        }
        comment.saved = !comment.saved;
        self.status = Some(if comment.saved {
            "Comment saved"
        } else {
            "Comment unsaved"
        });
    }

    /// Opens the selected entry of Saved's Comments tab in the post view,
    /// as a profile's comment entry opens: its post marked read, the comment
    /// focused and revealed, nothing collapsed, no find, at the top. The
    /// feed's `view`, `selected` and `offset` stay; going back lands on the
    /// Comments tab (see `close_saved_post`).
    fn open_saved_entry(&mut self) {
        let Some((i, path)) = self.saved.list.get(self.saved.spot.selected).cloned() else {
            return;
        };
        if comment(&self.posts[i].comments, &path).is_none() {
            return;
        }
        self.posts[i].read = true;
        self.thread = Thread {
            focus: Some(path.clone()),
            collapsed: HashSet::new(),
            reveal: true,
        };
        self.find = None;
        self.saved.open = Some(i);
        self.saved.comment = Some(path);
        self.mode = Mode::Post { scroll: 0 };
        self.drop_regions();
    }

    /// Goes back from a post opened from Saved's Comments tab: the list is
    /// rebuilt and the selection put on the comment that was opened, wherever
    /// its path moved, if it is still saved; otherwise it keeps its index,
    /// clamped to the list.
    fn close_saved_post(&mut self) {
        let opened = self.saved.open.take().zip(self.saved.comment.take());
        self.saved.list = self.saved_comments();
        let found = opened.and_then(|(i, path)| {
            self.saved
                .list
                .iter()
                .position(|(j, p)| *j == i && *p == path)
        });
        let last = self.saved.list.len().saturating_sub(1);
        let spot = &mut self.saved.spot;
        spot.selected = found.unwrap_or(spot.selected).min(last);
        spot.offset = spot.offset.min(spot.selected);
        self.mode = Mode::Feed;
        self.drop_regions();
    }

    /// The keys of Saved's Comments tab. Movement, `Enter`, `a`/`z`, `s`
    /// and `c` act on its list; `t` goes to the Posts tab; `/`, `1`-`4` and
    /// `Tab` go there first and then search or sort it; `v`, `?`, `C`, `q`,
    /// `[`/`]` and `Esc` (clearing a kept search, which only filters the
    /// Posts tab) work as in the feed; `h`, `m`, `J` and `u` do nothing.
    fn on_saved_key(&mut self, code: KeyCode) {
        let entry = self.saved.list.get(self.saved.spot.selected).cloned();
        match code {
            KeyCode::Char('q') => self.should_quit = true,
            KeyCode::Esc if !self.query.is_empty() => {
                self.query.clear();
                self.refresh();
            }
            KeyCode::Char('j') | KeyCode::Down => self.move_saved(1),
            KeyCode::Char('k') | KeyCode::Up => self.move_saved(-1),
            KeyCode::PageDown => self.move_saved(5),
            KeyCode::PageUp => self.move_saved(-5),
            KeyCode::Char('g') | KeyCode::Home => self.move_saved(isize::MIN),
            KeyCode::Char('G') | KeyCode::End => self.move_saved(isize::MAX),
            KeyCode::Char('t') => self.switch_saved_tab(ProfileTab::Posts),
            KeyCode::Enter => self.open_saved_entry(),
            KeyCode::Char(key @ ('a' | 'z')) => {
                if let Some((i, path)) = entry
                    && let Some(comment) = comment_mut(&mut self.posts[i].comments, &path)
                {
                    let vote = if key == 'a' { Vote::Up } else { Vote::Down };
                    cast(&mut comment.vote, &mut comment.score, vote);
                }
            }
            KeyCode::Char('s') => {
                if let Some((i, path)) = entry {
                    self.toggle_comment_save(i, &path);
                }
            }
            KeyCode::Char('c') if entry.is_some() => {
                self.status = Some("Link copied to clipboard!");
            }
            KeyCode::Char('v') => self.toggle_density(),
            KeyCode::Char('?') => self.help = Some(Help::default()),
            KeyCode::Char('C') => self.open_form(),
            KeyCode::Char(']') => self.cycle_feed(true),
            KeyCode::Char('[') => self.cycle_feed(false),
            KeyCode::Char('/') => {
                self.switch_saved_tab(ProfileTab::Posts);
                self.mode = Mode::Search;
            }
            KeyCode::Char(ch @ '1'..='4') => {
                self.switch_saved_tab(ProfileTab::Posts);
                self.set_sort(Sort::ALL[usize::from(ch as u8 - b'1')]);
            }
            KeyCode::Tab => {
                self.switch_saved_tab(ProfileTab::Posts);
                self.set_sort(self.sort.next());
            }
            _ => {}
        }
    }

    fn move_selection(&mut self, delta: isize) {
        let last = self.view.len().saturating_sub(1);
        self.selected = self.selected.saturating_add_signed(delta).min(last);
    }

    /// Votes on the selected post. Repeating a vote clears it, and the feed is
    /// deliberately not re-sorted so the card stays under the cursor.
    fn vote(&mut self, vote: Vote) {
        let Some(i) = self.current_post() else {
            return;
        };
        let post = &mut self.posts[i];
        cast(&mut post.vote, &mut post.score, vote);
    }

    /// Votes on the open post's comment at `path`. Comments are never
    /// reordered.
    fn vote_comment(&mut self, path: &[usize], vote: Vote) {
        let Some(i) = self.shown_index() else {
            return;
        };
        if let Some(comment) = comment_mut(&mut self.posts[i].comments, path) {
            cast(&mut comment.vote, &mut comment.score, vote);
        }
    }

    /// Opens the selected post, which marks it read. Nothing is rebuilt, so
    /// with `is:unread` kept its card is still there when you go back.
    fn open_post(&mut self) {
        if let Some(&i) = self.view.get(self.selected) {
            self.posts[i].read = true;
        }
        self.thread = Thread::default();
        self.find = None;
        self.mode = Mode::Post { scroll: 0 };
    }

    /// Votes for option `option` (from 0) of the open post's poll: its count
    /// goes up by 1 and it becomes your choice, with the toast `Vote
    /// recorded`. A closed poll toasts `This poll is closed` and one you
    /// already voted on `You already voted`, changing nothing (a closed poll
    /// says so first, voted on or not). No poll, or no such option: nothing.
    /// The post's score, vote and read state and the feed stay as they are.
    fn vote_poll(&mut self, option: usize) {
        let Some(i) = self.shown_index() else {
            return;
        };
        let Some(poll) = &mut self.posts[i].poll else {
            return;
        };
        if option >= poll.options.len() {
            return;
        }
        self.status = Some(if poll.closed {
            "This poll is closed"
        } else if poll.choice.is_some() {
            "You already voted"
        } else {
            poll.options[option].votes += 1;
            poll.choice = Some(option);
            "Vote recorded"
        });
    }

    /// The open post's comments matching the find, in pre-order. None with
    /// no find, or with blank text.
    pub(crate) fn find_matches(&self) -> Vec<CommentPath> {
        match (self.shown_post(), &self.find) {
            (Some(post), Some(find)) => find_matches(&post.comments, &Query::phrase(&find.text)),
            _ => Vec::new(),
        }
    }

    /// What the find highlights in comment bodies: nothing with no find.
    pub(crate) fn find_query(&self) -> Query {
        self.find
            .as_ref()
            .map_or_else(Query::default, |find| Query::phrase(&find.text))
    }

    /// `(k, n)`: the focused comment's number among the `n` matches, or 0
    /// when it isn't one.
    pub(crate) fn match_number(&self) -> (usize, usize) {
        let matches = self.find_matches();
        let k = self
            .thread
            .focus
            .as_ref()
            .and_then(|focus| matches.iter().position(|m| m == focus))
            .map_or(0, |i| i + 1);
        (k, matches.len())
    }

    /// Opens the find bar, with the active find's text if there is one, and
    /// remembers the thread for Esc. Like the composer, it takes rows from
    /// the post viewport, so it asks for a reveal of the focused header.
    fn open_find(&mut self, scroll: u16) {
        let text = self.find.take().map(|find| find.text).unwrap_or_default();
        let mut before = self.thread.clone();
        before.reveal = false;
        self.find = Some(Find { text, before });
        self.thread.reveal = true;
        self.mode = Mode::Find {
            scroll,
            restore: scroll,
        };
    }

    /// After the find text changes: focuses the first match at or after the
    /// comment focused when the bar opened (the first match when nothing
    /// was), wrapping to the first match, and shows it. Tentative: every
    /// change starts again from the focus and the collapsed set from when the
    /// bar opened, so only the current match's ancestors (and itself) end up
    /// expanded, never those of a match an earlier keystroke passed through.
    /// With no match, both are back to what they were when the bar opened.
    fn seek(&mut self) {
        let Some(find) = &self.find else {
            return;
        };
        let (start, collapsed) = (find.before.focus.clone(), find.before.collapsed.clone());
        let matches = self.find_matches();
        // Paths compare in pre-order: a parent's is a prefix of its replies'.
        let next = matches
            .iter()
            .find(|path| start.as_ref().is_none_or(|start| *path >= start))
            .or(matches.first())
            .cloned();
        let moved = self.thread.focus != start;
        self.thread.collapsed = collapsed;
        self.thread.focus = start;
        match next {
            Some(path) => self.thread.show(&path),
            None if moved => self.thread.reveal = true,
            None => {}
        }
    }

    /// `n`/`p` with a find active: the next (or previous) match in the tree
    /// after (or before) the focus, wrapping at both ends, shown and counted
    /// in a toast. The focus needn't be a match (a click can move it).
    fn step_match(&mut self, forward: bool) {
        let matches = self.find_matches();
        let n = matches.len();
        if n == 0 {
            return;
        }
        let i = match &self.thread.focus {
            None if forward => 0,
            None => n - 1,
            Some(focus) if forward => matches.iter().position(|m| m > focus).unwrap_or(0),
            Some(focus) => matches.iter().rposition(|m| m < focus).unwrap_or(n - 1),
        };
        self.thread.show(&matches[i]);
        self.match_toast = Some((i + 1, n));
    }

    /// Marks the selected (or open) post read or unread. Like a vote or an
    /// unsave, it never rebuilds `view`, so the card stays under the cursor
    /// even when it no longer matches a kept `is:` filter.
    fn toggle_read(&mut self) {
        let Some(i) = self.current_post() else {
            return;
        };
        let post = &mut self.posts[i];
        post.read = !post.read;
        self.status = Some(if post.read {
            "Marked read"
        } else {
            "Marked unread"
        });
    }

    fn step_focus(&mut self, forward: bool) {
        let Some(i) = self.shown_index() else {
            return;
        };
        self.thread.step(&self.posts[i].comments, forward);
    }

    fn toggle_save(&mut self) {
        let Some(i) = self.current_post() else {
            return;
        };
        let post = &mut self.posts[i];
        post.saved = !post.saved;
        self.status = Some(if post.saved {
            "Post saved"
        } else {
            "Post unsaved"
        });
    }

    /// Hides or unhides the selected post. Unlike a vote or an unsave, which
    /// leave the card in place until the next rebuild, a post that stops
    /// belonging to the feed (hidden anywhere but Hidden, unhidden in Hidden)
    /// leaves `view` at once. Nothing is re-sorted: the next card takes its
    /// place under the cursor, or the new last card when it was the last.
    fn toggle_hide(&mut self) {
        let Some(&i) = self.view.get(self.selected) else {
            return;
        };
        let post = &mut self.posts[i];
        post.hidden = !post.hidden;
        self.status = Some(if post.hidden {
            "Post hidden"
        } else {
            "Post unhidden"
        });
        if post.hidden != (self.feed == Feed::Hidden) {
            self.view.remove(self.selected);
            self.selected = self.selected.min(self.view.len().saturating_sub(1));
            self.offset = self.offset.min(self.selected);
        }
    }

    /// Switches between the Card and Compact views. Not a rebuild: `view`,
    /// `selected`, the sort, the feed and a kept search stay, and the renderer
    /// keeps the selected post on screen from `offset` as usual. The last
    /// frame's click regions belong to the old view, so they are dropped
    /// until the next frame records the new ones.
    fn toggle_density(&mut self) {
        self.density = match self.density {
            Density::Card => Density::Compact,
            Density::Compact => Density::Card,
        };
        self.status = Some(match self.density {
            Density::Card => "Card view",
            Density::Compact => "Compact view",
        });
        if let Some(hits) = &mut self.hits {
            hits.regions.clear();
        }
    }

    /// Joins or leaves the open group. The group feed doesn't depend on
    /// membership, so it isn't rebuilt; Home picks up the change on its next
    /// rebuild.
    fn toggle_join(&mut self) {
        let Feed::Group(g) = self.feed else {
            return;
        };
        let group = &mut self.groups[g];
        group.joined = !group.joined;
        self.status = Some(if group.joined {
            "Joined group"
        } else {
            "Left group"
        });
    }

    pub(crate) fn on_key(&mut self, key: KeyEvent) {
        if key.code == KeyCode::Char('c') && key.modifiers.contains(KeyModifiers::CONTROL) {
            self.should_quit = true;
            return;
        }
        self.status = None;
        self.match_toast = None;
        // `Delete this comment? (y/n)`: only `y` deletes, and every other
        // key just cancels.
        if let Some(path) = self.deleting.take() {
            if key.code == KeyCode::Char('y') && key.modifiers.is_empty() {
                self.delete_comment(&path);
            }
            return;
        }
        if let Some(help) = self.help {
            self.on_help_key(key.code, help.scroll);
            return;
        }
        match self.mode {
            Mode::Feed => self.on_feed_key(key.code),
            Mode::Search => self.on_search_key(key.code),
            Mode::Post { scroll } => self.on_post_key(key.code, scroll),
            Mode::Compose { scroll, restore } => self.on_compose_key(key, scroll, restore),
            Mode::Find { scroll, restore } => self.on_find_key(key, scroll, restore),
            Mode::Create => self.on_create_key(key),
            Mode::Profile => self.on_profile_key(key.code),
        }
    }

    /// Whether `on_mouse` acts on `event` at all: a left press or the wheel,
    /// after the first frame, outside search mode, the composer, the find
    /// bar and the Create a post form. The rest change nothing, so the event
    /// loop doesn't redraw for them.
    pub(crate) fn handles_mouse(&self, event: &MouseEvent) -> bool {
        self.hits.is_some()
            && !matches!(
                self.mode,
                Mode::Search | Mode::Compose { .. } | Mode::Find { .. } | Mode::Create
            )
            && matches!(
                event.kind,
                MouseEventKind::Down(MouseButton::Left)
                    | MouseEventKind::ScrollDown
                    | MouseEventKind::ScrollUp
            )
    }

    /// Left presses act on whatever the last frame drew under the pointer, and
    /// the wheel moves like `j`/`k`. Events `handles_mouse` rejects do nothing
    /// at all, not even clear the toast. While the help is open, the wheel
    /// scrolls it and a click outside its box closes it, and nothing else.
    pub(crate) fn on_mouse(&mut self, event: MouseEvent) {
        if !self.handles_mouse(&event) {
            return;
        }
        let Some(hits) = &self.hits else {
            return;
        };
        let wheel = match event.kind {
            MouseEventKind::ScrollDown => Some(1),
            MouseEventKind::ScrollUp => Some(-1),
            _ => None,
        };
        let target = hits.at(event.column, event.row).cloned();
        let max_scroll = hits.max_scroll;
        self.status = None;
        self.match_toast = None;
        // A click or wheel event while `D` asks cancels it and does nothing
        // else.
        if self.deleting.take().is_some() {
            return;
        }
        if let Some(Help { scroll }) = self.help {
            self.help = match wheel {
                Some(delta) => Some(Help {
                    scroll: wheel_scroll(scroll, delta, max_scroll),
                }),
                // Only the box is recorded while the help is open. Any other
                // cell, even one where the last frame drew a card or a tab
                // before the help opened, is outside it.
                None if target == Some(Target::Help) => self.help,
                None => None,
            };
            return;
        }
        match (self.mode, wheel) {
            (Mode::Feed, Some(delta)) if self.on_saved_comments() => self.move_saved(delta),
            (Mode::Feed, Some(delta)) => self.move_selection(delta),
            (Mode::Feed, None) => {
                if let Some(target) = target {
                    self.on_feed_click(target);
                }
            }
            (Mode::Post { scroll }, Some(delta)) => {
                self.mode = Mode::Post {
                    scroll: wheel_scroll(scroll, delta, max_scroll),
                };
            }
            (Mode::Post { scroll }, None) => match target {
                Some(Target::Comment(path)) => self.click_comment(path),
                Some(Target::Reply(path)) => self.click_reply(path, scroll),
                Some(Target::Edit(path)) => self.click_edit(path, scroll),
                Some(Target::Delete(path)) => self.click_delete(path),
                Some(Target::PollOption(post, option)) => self.click_poll(post, option),
                Some(Target::SaveComment(path)) => self.click_save_comment(path),
                _ => {}
            },
            (Mode::Profile, Some(delta)) => self.move_profile(delta),
            (Mode::Profile, None) => {
                if let Some(target) = target {
                    self.on_profile_click(target);
                }
            }
            (Mode::Search | Mode::Compose { .. } | Mode::Find { .. } | Mode::Create, _) => {}
        }
    }

    fn on_feed_click(&mut self, target: Target) {
        // Saved's Comments tab draws entries, not cards: a card target there
        // is from a frame before a tab switch, and an entry target is only
        // ever on that tab.
        let comments = self.on_saved_comments();
        match target {
            Target::Card(_) | Target::Vote(..) | Target::Save(_) | Target::Author(_)
                if comments => {}
            Target::Entry(i) if comments && i < self.saved.list.len() => {
                self.saved.spot.selected = i;
                self.open_saved_entry();
            }
            Target::Tab(tab) => self.switch_saved_tab(tab),
            Target::Card(i) if i < self.view.len() => {
                self.selected = i;
                self.open_post();
            }
            Target::Vote(i, vote) if i < self.view.len() => {
                self.selected = i;
                self.vote(vote);
            }
            Target::Save(i) if i < self.view.len() => {
                self.selected = i;
                self.toggle_save();
            }
            // Unlike the card's other targets, this leaves the selection
            // alone, so going back lands on the card you were on.
            Target::Author(i) if i < self.view.len() => {
                let author = self.posts[self.view[i]].author;
                self.open_profile(author);
            }
            // On Saved's Comments tab, a sort tab and the search box go to
            // the Posts tab first, as `1`-`4` and `/` do.
            Target::Sort(sort) => {
                self.switch_saved_tab(ProfileTab::Posts);
                self.set_sort(sort);
            }
            Target::Density => self.toggle_density(),
            Target::Feed(feed) if feed != self.feed => {
                self.set_feed(feed);
                self.refresh();
            }
            Target::Search => {
                self.switch_saved_tab(ProfileTab::Posts);
                self.mode = Mode::Search;
            }
            // Only drawn outside the group feeds, whose About box has the
            // Join button there instead: a region left from a frame before a
            // feed change does nothing.
            Target::CreatePost if !matches!(self.feed, Feed::Group(_)) => self.open_form(),
            _ => {}
        }
    }

    /// Focuses the comment, or toggles its collapse when it already has the
    /// focus. Never scrolls: unlike `n`/`p`, it asks for no reveal, since the
    /// header is on screen where it was clicked.
    fn click_comment(&mut self, path: CommentPath) {
        let Some(i) = self.shown_index() else {
            return;
        };
        if self.thread.focus.as_ref() == Some(&path) {
            self.thread.toggle_collapse();
        } else if self
            .thread
            .visible(&self.posts[i].comments)
            .iter()
            .any(|s| s.path == path)
        {
            self.thread.focus = Some(path);
            self.thread.reveal = false;
        }
    }

    /// Focuses the comment whose `Reply` label was clicked and opens the
    /// composer for it, in one click. A comment that is no longer visible (a
    /// stale region) is ignored. The click itself doesn't scroll; opening the
    /// composer may, to keep the header above it (see `open_composer`).
    fn click_reply(&mut self, path: CommentPath, scroll: u16) {
        if self.click_focus(path, false) {
            self.open_composer(scroll);
        }
    }

    /// Focuses the comment whose `Edit` label was clicked and opens the
    /// composer to edit it, like `e`. A stale region is ignored.
    fn click_edit(&mut self, path: CommentPath, scroll: u16) {
        if self.click_focus(path, true) {
            self.open_editor(scroll);
        }
    }

    /// Focuses the comment whose `Delete` label was clicked and asks, like
    /// `D`. A stale region is ignored.
    fn click_delete(&mut self, path: CommentPath) {
        if self.click_focus(path.clone(), true) {
            self.deleting = Some(path);
        }
    }

    /// Votes for the poll option whose row was clicked, like its digit. A
    /// region left from an earlier frame does nothing: one from another
    /// post, or from a poll that no longer takes your vote (its rows are
    /// results now, and not clickable).
    fn click_poll(&mut self, post: usize, option: usize) {
        let votable = self.shown_index() == Some(post)
            && self.posts[post].poll.as_ref().is_some_and(|p| p.votable());
        if votable {
            self.vote_poll(option);
        }
    }

    /// Focuses the comment whose `☆ Save` label was clicked and saves or
    /// unsaves it, like `s` on it. A stale region (a comment no longer
    /// visible, or now a stub) does nothing.
    fn click_save_comment(&mut self, path: CommentPath) {
        let Some(i) = self.shown_index() else {
            return;
        };
        let stub = comment(&self.posts[i].comments, &path).is_none_or(|c| c.deleted);
        if !stub && self.click_focus(path.clone(), false) {
            self.toggle_comment_save(i, &path);
        }
    }

    /// For a click on a comment's action label: focuses the comment at
    /// `path`, without a reveal (it is on screen where it was clicked), and
    /// says whether it did. A comment that is no longer visible (a stale
    /// region) is ignored, and so is one that isn't yours to edit when
    /// `yours` is set.
    fn click_focus(&mut self, path: CommentPath, yours: bool) -> bool {
        let Some(i) = self.shown_index() else {
            return false;
        };
        let ok = self
            .thread
            .visible(&self.posts[i].comments)
            .iter()
            .any(|s| s.path == path && (!yours || s.comment.editable()));
        if ok && self.thread.focus.as_ref() != Some(&path) {
            self.thread.focus = Some(path);
            self.thread.reveal = false;
        }
        ok
    }

    /// The focused comment of the open post, if any.
    fn focused_comment(&self) -> Option<&Comment> {
        let post = self.shown_post()?;
        comment(&post.comments, self.thread.focus.as_ref()?)
    }

    /// Opens the composer on an empty draft. It answers the focused comment,
    /// or the post with none focused. It takes rows from the post viewport,
    /// so it asks for a reveal: the next render scrolls the shrunk viewport
    /// by the least amount that keeps the focused header visible (none when
    /// it already is, or with nothing focused). `scroll` is kept for Esc.
    fn open_composer(&mut self, scroll: u16) {
        self.draft.clear();
        self.editing = false;
        self.thread.reveal = true;
        self.mode = Mode::Compose {
            scroll,
            restore: scroll,
        };
    }

    /// Opens the composer to edit the focused comment (one of yours, not a
    /// stub): the draft is its body, the cursor at the end. It docks and
    /// reveals like the reply composer, and Esc goes back the same way.
    fn open_editor(&mut self, scroll: u16) {
        let Some(body) = self.focused_comment().map(|c| c.body.to_string()) else {
            return;
        };
        self.draft = body;
        self.editing = true;
        self.thread.reveal = true;
        self.mode = Mode::Compose {
            scroll,
            restore: scroll,
        };
    }

    /// Every printable key, unmodified or with Shift, is typed, up to
    /// `MAX_COMMENT_CHARS` chars. Any key with Ctrl, Alt or another modifier
    /// does nothing (Ctrl-C has already quit in `on_key`), so Ctrl-W or
    /// Alt-x isn't typed as `w` or `x`. There are no newlines: Enter
    /// submits. Esc discards the draft and goes back to the scroll from
    /// before the composer opened.
    fn on_compose_key(&mut self, key: KeyEvent, scroll: u16, restore: u16) {
        if !key.modifiers.difference(KeyModifiers::SHIFT).is_empty() {
            return;
        }
        match key.code {
            KeyCode::Esc => {
                self.draft.clear();
                self.editing = false;
                // A reveal asked for on opening and not drawn yet would move
                // the restored scroll.
                self.thread.reveal = false;
                self.mode = Mode::Post { scroll: restore };
            }
            KeyCode::Enter => self.submit(scroll),
            KeyCode::Backspace => {
                self.draft.pop();
            }
            KeyCode::Char(ch)
                if !ch.is_control() && self.draft.chars().count() < MAX_COMMENT_CHARS =>
            {
                self.draft.push(ch);
            }
            _ => {}
        }
    }

    /// The find bar is modal like the composer: every printable key,
    /// unmodified or with Shift, is typed, up to `MAX_FIND_CHARS` chars, and
    /// any other modifier does nothing (Ctrl-C has already quit). Each change
    /// moves the focus (see `seek`). Enter closes the bar, keeping the find
    /// only when it has a match. Esc cancels: no find, and the focus, the
    /// collapsed set and the scroll from before `/`.
    fn on_find_key(&mut self, key: KeyEvent, scroll: u16, restore: u16) {
        if !key.modifiers.difference(KeyModifiers::SHIFT).is_empty() {
            return;
        }
        let Some(find) = &mut self.find else {
            return;
        };
        match key.code {
            KeyCode::Esc => {
                // `before` has no reveal, so none is left to move `restore`.
                self.thread = std::mem::take(&mut find.before);
                self.find = None;
                self.mode = Mode::Post { scroll: restore };
            }
            KeyCode::Enter => {
                find.before = Thread::default();
                if self.find_matches().is_empty() {
                    self.find = None;
                }
                self.mode = Mode::Post { scroll };
            }
            KeyCode::Backspace => {
                if find.text.pop().is_some() {
                    self.seek();
                }
            }
            KeyCode::Char(ch) if !ch.is_control() && find.text.chars().count() < MAX_FIND_CHARS => {
                find.text.push(ch);
                self.seek();
            }
            _ => {}
        }
    }

    /// Posts the draft, trimmed, as your comment: first among the post's
    /// top-level comments, or first among the focused comment's replies
    /// (expanding it if it was collapsed). A blank draft does nothing and
    /// keeps the composer open. The new comment takes the focus and is
    /// revealed once, like `n`/`p`.
    fn submit(&mut self, scroll: u16) {
        if self.editing {
            self.save_edit(scroll);
            return;
        }
        let body = self.draft.trim();
        if body.is_empty() {
            return;
        }
        let Some(i) = self.shown_index() else {
            return;
        };
        // The profile this post was opened from, if any, keeps its Comments
        // selection by identity: the insert may shift its path, or put your
        // new comment before it in u/you's list.
        let kept = self.kept_entries();
        let comment = Comment::yours(body.to_owned());
        let parent = self.thread.focus.clone();
        let post = &mut self.posts[i];
        let at = match &parent {
            None => {
                post.comments.insert(0, comment);
                vec![0]
            }
            Some(path) => {
                let Some(parent) = comment_mut(&mut post.comments, path) else {
                    return;
                };
                parent.replies.insert(0, comment);
                [path.as_slice(), &[0]].concat()
            }
        };
        post.comment_count = post.comment_count.saturating_add(1);
        self.thread.make_room(&at);
        if let Some(kept) = kept {
            self.follow_profile_comments(kept, |post, mut path| {
                if post == i {
                    shift(&mut path, &at);
                }
                Some(path)
            });
        }
        // A post view kept to go back to, on this same post (the feed's
        // selected one, or the one opened from Saved), follows the insert
        // like the open thread does.
        let origin_post = self.base_post();
        if let Some(Profile {
            origin: Origin::Post { thread, .. },
            ..
        }) = &mut self.profile
            && origin_post == Some(i)
        {
            thread.make_room(&at);
        }
        // So does the comment opened from Saved's Comments tab.
        if self.saved.open == Some(i)
            && let Some(path) = &mut self.saved.comment
        {
            shift(path, &at);
        }
        if let Some(path) = &parent {
            self.thread.collapsed.remove(path);
        }
        self.thread.focus = Some(at);
        self.thread.reveal = true;
        self.draft.clear();
        self.mode = Mode::Post { scroll };
        self.status = Some(if parent.is_some() {
            "Reply posted"
        } else {
            "Comment posted"
        });
        // The last frame's comment regions name paths from before the
        // insert. The next frame records them afresh.
        if let Some(hits) = &mut self.hits {
            hits.regions.clear();
        }
    }

    /// Saves the edit composer's draft, trimmed, as the focused comment's
    /// body. Blank text does nothing and keeps the composer open. Text equal
    /// to the body just closes it. Otherwise the comment is marked edited;
    /// its path, score, vote, age, replies and collapse state stay, and so
    /// does the focus.
    fn save_edit(&mut self, scroll: u16) {
        let text = self.draft.trim();
        if text.is_empty() {
            return;
        }
        let Some(i) = self.shown_index() else {
            return;
        };
        let Some(path) = self.thread.focus.clone() else {
            return;
        };
        let Some(comment) = comment_mut(&mut self.posts[i].comments, &path) else {
            return;
        };
        if comment.body != text {
            comment.body = Cow::Owned(text.to_owned());
            comment.edited = true;
            self.status = Some("Comment edited");
            // The edit may have taken the find's last match away.
            self.drop_finds_without_a_match(i);
        }
        self.draft.clear();
        self.editing = false;
        self.mode = Mode::Post { scroll };
    }

    /// Deletes your comment at `path` (the focused one) on the open post,
    /// after `y`. With replies it becomes a `[deleted]` stub in place, and
    /// nothing moves. Without, it is removed, and so is every stub above it
    /// that is left with no replies; `comment_count` drops by as many, the
    /// later siblings' paths close the gap everywhere a path is held, and
    /// the focus moves on (see `successor`). Someone else's comment, or a
    /// stub, is never deleted.
    fn delete_comment(&mut self, path: &[usize]) {
        let Some(i) = self.shown_index() else {
            return;
        };
        let kept = self.kept_entries();
        let post = &mut self.posts[i];
        let Some(target) = comment_mut(&mut post.comments, path) else {
            return;
        };
        if !target.editable() {
            return;
        }
        let removed = if target.replies.is_empty() {
            // The topmost comment removed: the leaf, or the last stub above
            // it left with no replies.
            let mut top = path.to_vec();
            let mut count = 0;
            loop {
                remove(&mut post.comments, &top);
                count += 1;
                let parent = &top[..top.len() - 1];
                match comment(&post.comments, parent) {
                    Some(stub) if stub.deleted && stub.replies.is_empty() => {
                        top.truncate(top.len() - 1);
                    }
                    _ => break,
                }
            }
            post.comment_count = post.comment_count.saturating_sub(count);
            Some(top)
        } else {
            // A stub is no one's, and never saved.
            target.deleted = true;
            target.edited = false;
            target.saved = false;
            target.body = Cow::Borrowed("");
            None
        };
        if let Some(top) = &removed {
            let next = successor(&self.posts[i].comments, top);
            self.thread.close_gap(top, next.clone());
            // A post view kept to go back to, on this same post (the feed's
            // selected one, or the one opened from Saved), closes the gap
            // like the open thread does.
            let origin_post = self.base_post();
            if let Some(Profile {
                origin: Origin::Post { thread, .. },
                ..
            }) = &mut self.profile
                && origin_post == Some(i)
            {
                thread.close_gap(top, next);
            }
            // So does the comment opened from Saved's Comments tab, which is
            // forgotten if it was removed.
            if self.saved.open == Some(i)
                && let Some(path) = self.saved.comment.take()
            {
                self.saved.comment = unshift(&path, top);
            }
        }
        if let Some(kept) = kept {
            // A stub stays where it was but leaves u/you's list, like a
            // removed comment.
            self.follow_profile_comments(kept, |post, path| match &removed {
                Some(top) if post == i => unshift(&path, top),
                _ => Some(path),
            });
        }
        self.drop_finds_without_a_match(i);
        self.status = Some("Comment deleted");
        // Rows, and maybe paths, moved since the last frame.
        self.drop_regions();
    }

    /// Clears the open find, and a find kept with the post view a profile
    /// was opened from, when it is on post `post` and nothing there matches
    /// it any more (after an edit or a delete): a find is only kept while it
    /// has a match.
    fn drop_finds_without_a_match(&mut self, post: usize) {
        let comments = &self.posts[post].comments;
        let gone = |find: &Find| find_matches(comments, &Query::phrase(&find.text)).is_empty();
        if self.shown_index() == Some(post) && self.find.as_ref().is_some_and(gone) {
            self.find = None;
        }
        let origin_post = self.base_post();
        if let Some(Profile {
            origin: Origin::Post { find, .. },
            ..
        }) = &mut self.profile
            && origin_post == Some(post)
            && find.as_ref().is_some_and(gone)
        {
            *find = None;
        }
    }

    /// The open profile's Comments selection and scroll, by post and path,
    /// so `follow_profile_comments` can find them again after a change to a
    /// tree. `None` with no profile.
    fn kept_entries(&self) -> Option<KeptEntries> {
        let profile = self.profile.as_ref()?;
        let list = self.profile_comments(profile.author);
        let at = |n: usize| list.get(n).cloned();
        Some((at(profile.comments.selected), at(profile.comments.offset)))
    }

    /// After a change to a tree: the profile's Comments selection and scroll
    /// go back to the entries they were on (`kept`), each path moved by
    /// `moved` (`None` for a comment that was removed). One no longer in the
    /// list (removed, or left as a stub) keeps its index instead, so the
    /// entry that took its place is selected, or the new last one, and the
    /// scroll is clamped to the selection.
    fn follow_profile_comments(
        &mut self,
        kept: KeptEntries,
        moved: impl Fn(usize, CommentPath) -> Option<CommentPath>,
    ) {
        let Some(profile) = &self.profile else {
            return;
        };
        let list = self.profile_comments(profile.author);
        let find = |entry: Option<(usize, CommentPath)>| {
            let (i, path) = entry?;
            let path = moved(i, path)?;
            list.iter().position(|(j, p)| *j == i && *p == path)
        };
        let (selected, offset) = (find(kept.0), find(kept.1));
        let last = list.len().saturating_sub(1);
        if let Some(profile) = &mut self.profile {
            let spot = &mut profile.comments;
            spot.selected = selected.unwrap_or(spot.selected).min(last);
            spot.offset = offset.unwrap_or(spot.offset).min(spot.selected);
        }
    }

    /// Drops the last frame's click regions. Cards on a profile record the
    /// same targets as in the feed, by index into another list, so every
    /// move into, out of or within a profile drops them, as a view toggle
    /// does.
    fn drop_regions(&mut self) {
        if let Some(hits) = &mut self.hits {
            hits.regions.clear();
        }
    }

    /// Opens `author`'s profile, on Posts at the top. From the feed, going
    /// back lands on the feed, untouched. From the post view, the post view
    /// is kept whole (scroll, focus, collapsed set and find) to go back to.
    /// From a post opened from a profile, the new profile replaces that one
    /// and keeps its return point.
    fn open_profile(&mut self, author: &'static str) {
        let origin = match (self.profile.take(), self.mode) {
            (Some(profile), _) => {
                self.thread = Thread::default();
                self.find = None;
                profile.origin
            }
            (None, Mode::Post { scroll }) => Origin::Post {
                scroll,
                thread: std::mem::take(&mut self.thread),
                find: self.find.take(),
            },
            (None, _) => Origin::Feed,
        };
        self.profile = Some(Profile {
            author,
            tab: ProfileTab::Posts,
            posts: Spot::default(),
            comments: Spot::default(),
            origin,
            open: None,
        });
        self.mode = Mode::Profile;
        self.drop_regions();
    }

    /// Goes back from the profile to where it was opened from, exactly as
    /// it was. The feed isn't rebuilt.
    fn close_profile(&mut self) {
        let Some(profile) = self.profile.take() else {
            return;
        };
        match profile.origin {
            Origin::Feed => self.mode = Mode::Feed,
            Origin::Post {
                scroll,
                thread,
                find,
            } => {
                self.thread = thread;
                self.find = find;
                self.mode = Mode::Post { scroll };
            }
        }
        self.drop_regions();
    }

    /// Opens the selected entry in the post view, marking its post read. A
    /// comment is focused, with nothing collapsed, and revealed like `n`
    /// reveals one. The feed's `view`, `selected` and `offset` stay.
    fn open_entry(&mut self) {
        let (i, focus) = match self.profile_entry() {
            Some(Entry::Post(i)) => (i, None),
            Some(Entry::Comment(i, path)) => (i, Some(path)),
            None => return,
        };
        self.posts[i].read = true;
        self.thread = Thread {
            reveal: focus.is_some(),
            focus,
            collapsed: HashSet::new(),
        };
        self.find = None;
        if let Some(profile) = &mut self.profile {
            profile.open = Some(i);
        }
        self.mode = Mode::Post { scroll: 0 };
        self.drop_regions();
    }

    fn move_profile(&mut self, delta: isize) {
        let last = self.profile_entries().len().saturating_sub(1);
        if let Some(spot) = self.profile_spot_mut() {
            spot.selected = spot.selected.saturating_add_signed(delta).min(last);
        }
    }

    fn switch_tab(&mut self, tab: ProfileTab) {
        if let Some(profile) = &mut self.profile
            && profile.tab != tab
        {
            profile.tab = tab;
            self.drop_regions();
        }
    }

    /// `a`/`z` on the selected post or comment, with the usual arithmetic.
    /// Nothing is re-sorted.
    fn vote_entry(&mut self, vote: Vote) {
        match self.profile_entry() {
            Some(Entry::Post(_)) => self.vote(vote),
            Some(Entry::Comment(i, path)) => {
                if let Some(comment) = comment_mut(&mut self.posts[i].comments, &path) {
                    cast(&mut comment.vote, &mut comment.score, vote);
                }
            }
            None => {}
        }
    }

    fn on_profile_key(&mut self, code: KeyCode) {
        let tab = self.profile.as_ref().map(|profile| profile.tab);
        let empty = self.profile_entries().is_empty();
        match code {
            KeyCode::Esc | KeyCode::Char('q') | KeyCode::Backspace => self.close_profile(),
            KeyCode::Char('j') | KeyCode::Down => self.move_profile(1),
            KeyCode::Char('k') | KeyCode::Up => self.move_profile(-1),
            KeyCode::PageDown => self.move_profile(5),
            KeyCode::PageUp => self.move_profile(-5),
            KeyCode::Char('g') | KeyCode::Home => self.move_profile(isize::MIN),
            KeyCode::Char('G') | KeyCode::End => self.move_profile(isize::MAX),
            KeyCode::Char('t') => self.switch_tab(match tab {
                Some(ProfileTab::Posts) => ProfileTab::Comments,
                _ => ProfileTab::Posts,
            }),
            KeyCode::Enter => self.open_entry(),
            KeyCode::Char('a') => self.vote_entry(Vote::Up),
            KeyCode::Char('z') => self.vote_entry(Vote::Down),
            // `current_post` is none on the Comments tab and in an empty one.
            KeyCode::Char('s') if self.current_post().is_some() => self.toggle_save(),
            KeyCode::Char('m') if self.current_post().is_some() => self.toggle_read(),
            KeyCode::Char('c') if !empty => self.status = Some("Link copied to clipboard!"),
            KeyCode::Char('v') => self.toggle_density(),
            KeyCode::Char('?') => self.help = Some(Help::default()),
            _ => {}
        }
    }

    /// On the Posts tab cards and compact rows work as in the feed, but a
    /// card's `u/<author>` (the profile's own) does nothing. On the Comments
    /// tab an entry opens like Enter. A tab label switches to it. A target
    /// past the end of the list, or from the other tab, does nothing.
    fn on_profile_click(&mut self, target: Target) {
        let Some(profile) = &self.profile else {
            return;
        };
        let tab = profile.tab;
        let len = self.profile_entries().len();
        let select = |app: &mut App, i: usize| {
            if let Some(spot) = app.profile_spot_mut() {
                spot.selected = i;
            }
        };
        match (tab, target) {
            (_, Target::Tab(tab)) => self.switch_tab(tab),
            (ProfileTab::Posts, Target::Card(i)) | (ProfileTab::Comments, Target::Entry(i))
                if i < len =>
            {
                select(self, i);
                self.open_entry();
            }
            (ProfileTab::Posts, Target::Vote(i, vote)) if i < len => {
                select(self, i);
                self.vote(vote);
            }
            (ProfileTab::Posts, Target::Save(i)) if i < len => {
                select(self, i);
                self.toggle_save();
            }
            _ => {}
        }
    }

    fn on_feed_key(&mut self, code: KeyCode) {
        if self.on_saved_comments() {
            self.on_saved_key(code);
            return;
        }
        match code {
            KeyCode::Char('q') => self.should_quit = true,
            KeyCode::Esc if !self.query.is_empty() => {
                self.query.clear();
                self.refresh();
            }
            KeyCode::Char('j') | KeyCode::Down => self.move_selection(1),
            KeyCode::Char('k') | KeyCode::Up => self.move_selection(-1),
            KeyCode::PageDown => self.move_selection(5),
            KeyCode::PageUp => self.move_selection(-5),
            KeyCode::Char('g') | KeyCode::Home => self.selected = 0,
            KeyCode::Char('G') | KeyCode::End => self.move_selection(isize::MAX),
            KeyCode::Char('a') => self.vote(Vote::Up),
            KeyCode::Char('z') => self.vote(Vote::Down),
            KeyCode::Char('s') => self.toggle_save(),
            KeyCode::Char('h') => self.toggle_hide(),
            KeyCode::Char('m') => self.toggle_read(),
            KeyCode::Char('J') => self.toggle_join(),
            KeyCode::Char('v') => self.toggle_density(),
            KeyCode::Char('c') => self.status = Some("Link copied to clipboard!"),
            KeyCode::Enter if !self.view.is_empty() => self.open_post(),
            KeyCode::Char('u') => {
                if let Some(post) = self.selected_post() {
                    self.open_profile(post.author);
                }
            }
            KeyCode::Char(ch @ '1'..='4') => self.set_sort(Sort::ALL[usize::from(ch as u8 - b'1')]),
            KeyCode::Tab => self.set_sort(self.sort.next()),
            KeyCode::Char(']') => self.cycle_feed(true),
            KeyCode::Char('[') => self.cycle_feed(false),
            KeyCode::Char('/') => self.mode = Mode::Search,
            KeyCode::Char('?') => self.help = Some(Help::default()),
            KeyCode::Char('C') => self.open_form(),
            KeyCode::Char('t') => self.switch_saved_tab(ProfileTab::Comments),
            _ => {}
        }
    }

    /// Opens the Create a post form, empty, on the current group in a group
    /// feed, else on the first joined group in seed order, or the first group
    /// when none is joined. Works in every feed, an empty one included, with
    /// or without a kept search; none of them changes.
    fn open_form(&mut self) {
        if self.groups.is_empty() {
            return;
        }
        let group = match self.feed {
            Feed::Group(g) => g,
            _ => self.groups.iter().position(|g| g.joined).unwrap_or(0),
        };
        self.form = PostForm {
            group,
            ..PostForm::default()
        };
        self.mode = Mode::Create;
    }

    /// The form types like the composer, into the focused field: every
    /// printable key, unmodified or with Shift, up to the field's limit, and
    /// any other modifier does nothing (Ctrl-C has already quit). `Tab` and
    /// `BackTab` move the focus between Title and Body, `Up`/`Down` pick the
    /// previous / next group, wrapping. There are no newlines: Enter posts.
    /// Esc discards the form and goes back to the feed as it was.
    fn on_create_key(&mut self, key: KeyEvent) {
        if !key.modifiers.difference(KeyModifiers::SHIFT).is_empty() {
            return;
        }
        let form = &mut self.form;
        let (text, max) = match form.field {
            Field::Title => (&mut form.title, MAX_TITLE_CHARS),
            Field::Body => (&mut form.body, MAX_BODY_CHARS),
        };
        let groups = self.groups.len();
        match key.code {
            KeyCode::Esc => {
                self.form = PostForm::default();
                self.mode = Mode::Feed;
            }
            KeyCode::Enter => self.create_post(),
            KeyCode::Backspace => {
                text.pop();
            }
            KeyCode::Char(ch) if !ch.is_control() && text.chars().count() < max => text.push(ch),
            KeyCode::Tab | KeyCode::BackTab => {
                form.field = match form.field {
                    Field::Title => Field::Body,
                    Field::Body => Field::Title,
                };
            }
            KeyCode::Down if groups > 0 => form.group = (form.group + 1) % groups,
            KeyCode::Up if groups > 0 => form.group = (form.group + groups - 1) % groups,
            _ => {}
        }
    }

    /// Posts the form, title and body trimmed, as your post (`Post::yours`),
    /// appended to `posts` so no index changes. A title with no
    /// non-whitespace text does nothing and keeps the form open. Then goes to
    /// the post's group feed, sorted by New with no search, where your post
    /// is first, and opens it.
    fn create_post(&mut self) {
        let title = self.form.title.trim();
        if title.is_empty() {
            return;
        }
        let group = self.form.group;
        let post = Post::yours(group, title.to_owned(), self.form.body.trim().to_owned());
        self.form = PostForm::default();
        self.posts.push(post);
        let new = self.posts.len() - 1;
        self.set_feed(Feed::Group(group));
        self.sort = Sort::New;
        self.query.clear();
        self.refresh();
        self.selected = self.view.iter().position(|&i| i == new).unwrap_or(0);
        self.open_post();
        self.status = Some("Post created");
    }

    /// While the help is open every key ends here. `?`, `Esc` and `q` close
    /// it, the scrolling keys scroll it (clamped by the renderer, as in the
    /// post view), and every other key does nothing, so nothing reaches the
    /// screen underneath. Ctrl-C is handled before this, and still quits.
    fn on_help_key(&mut self, code: KeyCode, scroll: u16) {
        let scroll = match code {
            KeyCode::Char('?' | 'q') | KeyCode::Esc => {
                self.help = None;
                return;
            }
            KeyCode::Char('j') | KeyCode::Down => scroll.saturating_add(1),
            KeyCode::Char('k') | KeyCode::Up => scroll.saturating_sub(1),
            KeyCode::PageDown | KeyCode::Char(' ') => scroll.saturating_add(10),
            KeyCode::PageUp => scroll.saturating_sub(10),
            KeyCode::Char('g') | KeyCode::Home => 0,
            KeyCode::Char('G') | KeyCode::End => u16::MAX,
            _ => scroll,
        };
        self.help = Some(Help { scroll });
    }

    fn on_search_key(&mut self, code: KeyCode) {
        match code {
            KeyCode::Enter => self.mode = Mode::Feed,
            KeyCode::Esc => {
                self.mode = Mode::Feed;
                self.query.clear();
                self.refresh();
            }
            KeyCode::Backspace => {
                self.query.pop();
                self.refresh();
            }
            KeyCode::Char(ch) => {
                self.query.push(ch);
                self.refresh();
            }
            _ => {}
        }
    }

    /// The renderer clamps `scroll` to the content height, so scrolling past
    /// the end here is harmless. It also scrolls a newly focused comment into
    /// view.
    fn on_post_key(&mut self, code: KeyCode, scroll: u16) {
        let focus = self.thread.focus.clone();
        let finding = self.find.is_some();
        // A `[deleted]` stub is no one's: these keys refuse it.
        let stub = self.focused_comment().is_some_and(|c| c.deleted);
        if stub && matches!(code, KeyCode::Char('a' | 'z' | 'r' | 'e' | 'D' | 'u')) {
            self.status = Some(DELETED);
            return;
        }
        let scroll = match code {
            KeyCode::Esc if finding => {
                self.find = None;
                scroll
            }
            KeyCode::Esc if focus.is_some() => {
                self.thread.focus = None;
                scroll
            }
            KeyCode::Char('q') | KeyCode::Esc | KeyCode::Backspace => {
                self.find = None;
                // A post opened from a profile goes back to it, as it was,
                // and one opened from Saved's Comments tab to that tab.
                match &mut self.profile {
                    Some(profile) => {
                        profile.open = None;
                        self.mode = Mode::Profile;
                        self.drop_regions();
                    }
                    None if self.saved.open.is_some() => self.close_saved_post(),
                    None => self.mode = Mode::Feed,
                }
                return;
            }
            KeyCode::Char('j') | KeyCode::Down => scroll.saturating_add(1),
            KeyCode::Char('k') | KeyCode::Up => scroll.saturating_sub(1),
            KeyCode::PageDown | KeyCode::Char(' ') => scroll.saturating_add(10),
            KeyCode::PageUp => scroll.saturating_sub(10),
            KeyCode::Char('g') | KeyCode::Home => 0,
            KeyCode::Char('G') | KeyCode::End => u16::MAX,
            KeyCode::Char(key @ ('n' | 'p')) if finding => {
                self.step_match(key == 'n');
                scroll
            }
            KeyCode::Char('n') => {
                self.step_focus(true);
                scroll
            }
            KeyCode::Char('p') => {
                self.step_focus(false);
                scroll
            }
            KeyCode::Enter => {
                self.thread.toggle_collapse();
                scroll
            }
            KeyCode::Char(key @ ('a' | 'z')) => {
                let vote = if key == 'a' { Vote::Up } else { Vote::Down };
                match focus {
                    Some(path) => self.vote_comment(&path, vote),
                    None => self.vote(vote),
                }
                scroll
            }
            // The focused comment, or the post with none focused. A stub
            // is never saved: nothing, not even a toast.
            KeyCode::Char('s') => {
                match (focus, self.shown_index()) {
                    (Some(path), Some(i)) => self.toggle_comment_save(i, &path),
                    (Some(_), None) => {}
                    (None, _) => self.toggle_save(),
                }
                scroll
            }
            KeyCode::Char('m') => {
                self.toggle_read();
                scroll
            }
            KeyCode::Char('c') => {
                self.status = Some("Link copied to clipboard!");
                scroll
            }
            KeyCode::Char('?') => {
                self.help = Some(Help::default());
                scroll
            }
            KeyCode::Char('r') => {
                self.open_composer(scroll);
                return;
            }
            KeyCode::Char('e') => {
                match self.focused_comment() {
                    Some(comment) if comment.mine => {
                        self.open_editor(scroll);
                        return;
                    }
                    Some(_) => self.status = Some("You can only edit your own comments"),
                    None => {}
                }
                scroll
            }
            KeyCode::Char('D') => {
                match self.focused_comment() {
                    Some(comment) if comment.mine => self.deleting = focus,
                    Some(_) => self.status = Some("You can only delete your own comments"),
                    None => {}
                }
                scroll
            }
            KeyCode::Char('/') => {
                self.open_find(scroll);
                return;
            }
            // The digit `k` votes for option `k` of the post's poll.
            KeyCode::Char(digit @ '1'..='9') => {
                self.vote_poll(usize::from(digit as u8 - b'1'));
                scroll
            }
            KeyCode::Char('u') => {
                let Some(post) = self.shown_post() else {
                    return;
                };
                let author = focus
                    .and_then(|path| comment(&post.comments, &path))
                    .map_or(post.author, |comment| comment.author);
                // `open_profile` keeps the post view's scroll from `mode`.
                self.mode = Mode::Post { scroll };
                self.open_profile(author);
                return;
            }
            _ => scroll,
        };
        self.mode = Mode::Post { scroll };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::Poll;

    fn press(app: &mut App, code: KeyCode) {
        app.on_key(KeyEvent::new(code, KeyModifiers::NONE));
    }

    fn post(group: usize, score: i32, hours_ago: u32, title: &'static str) -> Post {
        Post {
            group,
            score,
            hours_ago,
            title: title.into(),
            ..Default::default()
        }
    }

    fn group(name: &'static str, joined: bool) -> Group {
        Group {
            name,
            description: "",
            members: 0,
            online: 0,
            joined,
        }
    }

    fn sample() -> App {
        App::with_data(
            vec![group("Joined", true), group("Other", false)],
            vec![
                post(0, 10, 1, "fresh small"),
                post(0, 5_000, 30, "old huge"),
                post(1, 900, 2, "other group"),
                post(0, 600, 5, "mid"),
            ],
        )
    }

    fn titles(app: &App) -> Vec<&str> {
        app.view.iter().map(|&i| &*app.posts[i].title).collect()
    }

    #[test]
    fn home_feed_only_shows_joined_groups() {
        let app = sample();
        assert!(
            !titles(&app).contains(&"other group"),
            "group 1 is not joined, so Home must hide it"
        );
        assert_eq!(app.view.len(), 3);
    }

    #[test]
    fn sorts() {
        let mut app = sample();
        press(&mut app, KeyCode::Char(']'));
        press(&mut app, KeyCode::Char(']'));
        assert_eq!(app.feed, Feed::All);

        press(&mut app, KeyCode::Char('2'));
        assert_eq!(
            titles(&app),
            ["fresh small", "other group", "mid", "old huge"],
            "New orders by age"
        );

        press(&mut app, KeyCode::Char('3'));
        assert_eq!(
            titles(&app),
            ["old huge", "other group", "mid", "fresh small"],
            "Top orders by score"
        );

        // Rising drops "old huge" (30h old); 900/4 = 225 beats 600/7 ≈ 86 and 10/3 ≈ 3.
        press(&mut app, KeyCode::Char('4'));
        assert_eq!(titles(&app), ["other group", "mid", "fresh small"]);

        // Hot: log10(900) - 2/12.5 ≈ 2.79 beats log10(600) - 5/12.5 ≈ 2.38 and
        // log10(5000) - 30/12.5 ≈ 1.30; age decay sinks the high scorer.
        press(&mut app, KeyCode::Char('1'));
        assert_eq!(
            titles(&app),
            ["other group", "mid", "old huge", "fresh small"]
        );
    }

    #[test]
    fn popular_feed_hides_low_scores() {
        let mut app = sample();
        press(&mut app, KeyCode::Char(']'));
        assert_eq!(app.feed, Feed::Popular);
        assert!(app.view.iter().all(|&i| app.posts[i].score >= 500));
        assert_eq!(app.view.len(), 3);
    }

    #[test]
    fn feed_cycle_wraps_both_ways() {
        let mut app = sample();
        press(&mut app, KeyCode::Char('['));
        assert_eq!(app.feed, Feed::Group(1));
        assert_eq!(titles(&app), ["other group"]);
        press(&mut app, KeyCode::Char(']'));
        assert_eq!(app.feed, Feed::Home);
    }

    #[test]
    fn voting_toggles_and_flips() {
        let mut app = sample();
        let i = app.view[0];
        let base = app.posts[i].score;

        press(&mut app, KeyCode::Char('a'));
        assert_eq!(app.posts[i].score, base + 1);
        press(&mut app, KeyCode::Char('z'));
        assert_eq!(app.posts[i].score, base - 1, "flipping up to down is -2");
        assert_eq!(app.posts[i].vote, Vote::Down);
        press(&mut app, KeyCode::Char('z'));
        assert_eq!(app.posts[i].score, base, "repeating a vote clears it");
        assert_eq!(app.posts[i].vote, Vote::None);
        assert_eq!(app.view[0], i, "voting must not reorder the feed");
    }

    #[test]
    fn selection_is_clamped() {
        let mut app = sample();
        press(&mut app, KeyCode::Char('k'));
        assert_eq!(app.selected, 0);
        press(&mut app, KeyCode::Char('G'));
        assert_eq!(app.selected, app.view.len() - 1);
        press(&mut app, KeyCode::Char('j'));
        assert_eq!(app.selected, app.view.len() - 1);
    }

    #[test]
    fn search_filters_live_and_esc_clears() {
        let mut app = sample();
        press(&mut app, KeyCode::Char('/'));
        "HUGE"
            .chars()
            .for_each(|ch| press(&mut app, KeyCode::Char(ch)));
        assert_eq!(app.mode, Mode::Search);
        assert_eq!(titles(&app), ["old huge"], "search is case-insensitive");

        press(&mut app, KeyCode::Char('q'));
        assert!(app.view.is_empty(), "q is typed, not quit, while searching");
        assert!(!app.should_quit);

        press(&mut app, KeyCode::Esc);
        assert_eq!(app.mode, Mode::Feed);
        assert!(app.query.is_empty());
        assert_eq!(app.view.len(), 3);
    }

    #[test]
    fn esc_in_feed_clears_kept_search_without_quitting() {
        let mut app = sample();
        press(&mut app, KeyCode::Char('/'));
        press(&mut app, KeyCode::Char('m'));
        press(&mut app, KeyCode::Char('i'));
        press(&mut app, KeyCode::Enter);
        assert_eq!(titles(&app), ["mid"], "Enter keeps the filter");

        press(&mut app, KeyCode::Esc);
        assert!(app.query.is_empty());
        assert_eq!(app.view.len(), 3);
        press(&mut app, KeyCode::Esc);
        assert!(!app.should_quit, "only q quits from the feed");
        press(&mut app, KeyCode::Char('q'));
        assert!(app.should_quit);
    }

    #[test]
    fn enter_opens_post_and_esc_returns() {
        let mut app = sample();
        press(&mut app, KeyCode::Enter);
        assert_eq!(app.mode, Mode::Post { scroll: 0 });
        press(&mut app, KeyCode::Char('j'));
        assert_eq!(app.mode, Mode::Post { scroll: 1 });
        press(&mut app, KeyCode::Esc);
        assert_eq!(app.mode, Mode::Feed);
        assert!(
            !app.should_quit,
            "Esc in a post goes back instead of quitting"
        );
    }

    #[test]
    fn enter_on_empty_feed_does_nothing() {
        let mut app = sample();
        press(&mut app, KeyCode::Char('/'));
        press(&mut app, KeyCode::Char('#'));
        press(&mut app, KeyCode::Enter);
        press(&mut app, KeyCode::Enter);
        assert_eq!(app.mode, Mode::Feed);
    }

    fn press_str(app: &mut App, text: &str) {
        text.chars().for_each(|ch| press(app, KeyCode::Char(ch)));
    }

    #[test]
    fn joining_and_leaving_groups_updates_home() {
        let mut app = sample();
        press(&mut app, KeyCode::Char('['));
        assert_eq!(app.feed, Feed::Group(1));
        press(&mut app, KeyCode::Char('J'));
        assert!(app.groups[1].joined);
        assert_eq!(app.status, Some("Joined group"));
        press(&mut app, KeyCode::Char(']'));
        assert_eq!(app.feed, Feed::Home);
        assert_eq!(
            titles(&app),
            ["other group", "mid", "old huge", "fresh small"],
            "Home now includes the joined group, in Hot order"
        );

        press(&mut app, KeyCode::Char('['));
        press(&mut app, KeyCode::Char('['));
        assert_eq!(app.feed, Feed::Group(0));
        press(&mut app, KeyCode::Char('J'));
        assert!(!app.groups[0].joined);
        assert_eq!(app.status, Some("Left group"));
        press(&mut app, KeyCode::Char(']'));
        press(&mut app, KeyCode::Char(']'));
        assert_eq!(app.feed, Feed::Home);
        assert_eq!(
            titles(&app),
            ["other group"],
            "Home hides the group that was left"
        );
    }

    #[test]
    fn join_on_group_feed_keeps_view_and_selection() {
        let mut app = sample();
        press_str(&mut app, "]]]]]");
        assert_eq!(app.feed, Feed::Group(0));
        press(&mut app, KeyCode::Char('j'));
        let view = app.view.clone();

        press(&mut app, KeyCode::Char('J'));
        assert!(!app.groups[0].joined);
        assert_eq!(app.view, view, "the group feed must not be rebuilt");
        assert_eq!(app.selected, 1);

        press(&mut app, KeyCode::Char('J'));
        assert!(app.groups[0].joined);
        assert_eq!(app.status, Some("Joined group"));
        assert_eq!(app.view, view);
        assert_eq!(app.selected, 1);
    }

    #[test]
    fn join_does_nothing_outside_group_feeds_and_is_typed_in_search() {
        let mut app = sample();
        for feed in [
            Feed::Home,
            Feed::Popular,
            Feed::All,
            Feed::Saved,
            Feed::Hidden,
        ] {
            assert_eq!(app.feed, feed);
            press(&mut app, KeyCode::Char('J'));
            assert!(app.groups[0].joined && !app.groups[1].joined, "{feed:?}");
            assert_eq!(app.status, None, "no toast on {feed:?}");
            press(&mut app, KeyCode::Char(']'));
        }

        assert_eq!(app.feed, Feed::Group(0));
        press(&mut app, KeyCode::Char('/'));
        press(&mut app, KeyCode::Char('J'));
        assert_eq!(app.query, "J", "J is typed while searching");
        assert!(app.groups[0].joined, "and doesn't leave the group");
        assert_eq!(app.status, None);
    }

    #[test]
    fn saved_feed_lists_saved_posts_with_search_and_sort() {
        let mut app = sample();
        [1, 2, 3].iter().for_each(|&i| app.posts[i].saved = true);
        press_str(&mut app, "]]]");
        assert_eq!(app.feed, Feed::Saved);
        assert_eq!(
            titles(&app),
            ["other group", "mid", "old huge"],
            "saved posts from any group, joined or not, in Hot order"
        );

        press(&mut app, KeyCode::Char('4'));
        assert_eq!(
            titles(&app),
            ["other group", "mid"],
            "Rising drops the 30h old post"
        );

        press(&mut app, KeyCode::Char('/'));
        press_str(&mut app, "mi");
        assert_eq!(titles(&app), ["mid"]);
        press(&mut app, KeyCode::Esc);
        press(&mut app, KeyCode::Char('/'));
        press_str(&mut app, "fresh");
        assert!(app.view.is_empty(), "\"fresh small\" isn't saved");
    }

    #[test]
    fn unsaving_in_saved_feed_keeps_card_until_rebuild() {
        let mut app = sample();
        press(&mut app, KeyCode::Char('s'));
        assert_eq!(app.status, Some("Post saved"));
        press_str(&mut app, "]]]");
        assert_eq!(titles(&app), ["mid"]);

        press(&mut app, KeyCode::Char('s'));
        assert_eq!(app.status, Some("Post unsaved"));
        assert!(!app.posts[3].saved);
        assert_eq!(titles(&app), ["mid"], "the card stays until a rebuild");
        assert_eq!(app.selected, 0);

        press(&mut app, KeyCode::Char('1'));
        assert!(app.view.is_empty(), "gone after the rebuild");
    }

    #[test]
    fn unsaving_from_post_view_in_saved_feed_keeps_card_until_rebuild() {
        let mut app = sample();
        app.posts[1].saved = true;
        app.posts[3].saved = true;
        press_str(&mut app, "]]]");
        assert_eq!(titles(&app), ["mid", "old huge"]);
        press(&mut app, KeyCode::Char('j'));
        let view = app.view.clone();

        press(&mut app, KeyCode::Enter);
        press(&mut app, KeyCode::Char('s'));
        assert_eq!(app.status, Some("Post unsaved"));
        assert!(!app.posts[1].saved);
        press(&mut app, KeyCode::Esc);
        assert_eq!(app.mode, Mode::Feed);
        assert_eq!(app.view, view, "the card stays until a rebuild");
        assert_eq!(app.selected, 1);

        press(&mut app, KeyCode::Char('2'));
        assert_eq!(titles(&app), ["mid"], "gone after the rebuild");
    }

    #[test]
    fn join_with_kept_search_keeps_query_view_and_selection() {
        let mut app = sample();
        press_str(&mut app, "]]]]]");
        assert_eq!(app.feed, Feed::Group(0));
        press(&mut app, KeyCode::Char('/'));
        press(&mut app, KeyCode::Char('m'));
        press(&mut app, KeyCode::Enter);
        assert_eq!(titles(&app), ["mid", "fresh small"]);
        press(&mut app, KeyCode::Char('j'));
        let view = app.view.clone();

        press(&mut app, KeyCode::Char('J'));
        assert!(!app.groups[0].joined);
        assert_eq!(app.status, Some("Left group"));
        assert_eq!(app.mode, Mode::Feed);
        assert_eq!(app.query, "m");
        assert_eq!(app.view, view);
        assert_eq!(app.selected, 1);
    }

    #[test]
    fn join_does_nothing_in_post_view() {
        let mut app = sample();
        press_str(&mut app, "]]]]]");
        assert_eq!(app.feed, Feed::Group(0));
        press(&mut app, KeyCode::Enter);
        press(&mut app, KeyCode::Char('J'));
        assert!(app.groups[0].joined, "J only works in the feed");
        assert_eq!(app.status, None);
        assert_eq!(app.mode, Mode::Post { scroll: 0 });
    }

    #[test]
    fn feed_cycle_includes_saved_and_hidden_after_all() {
        let mut app = sample();
        let mut cycle = |key| {
            (0..7)
                .map(|_| {
                    press(&mut app, KeyCode::Char(key));
                    app.feed
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(
            cycle(']'),
            [
                Feed::Popular,
                Feed::All,
                Feed::Saved,
                Feed::Hidden,
                Feed::Group(0),
                Feed::Group(1),
                Feed::Home
            ]
        );
        assert_eq!(
            cycle('['),
            [
                Feed::Group(1),
                Feed::Group(0),
                Feed::Hidden,
                Feed::Saved,
                Feed::All,
                Feed::Popular,
                Feed::Home
            ]
        );
    }

    #[test]
    fn query_tokenizer() {
        let q = Query::parse("  Dead \t CODE  ");
        assert_eq!(q.text, ["dead", "code"], "whitespace runs split terms");
        assert_eq!(
            q,
            Query {
                text: vec!["dead".into(), "code".into()],
                ..Query::default()
            }
        );

        let q = Query::parse(r#"a "Dead   code" b"#);
        assert_eq!(q.text, ["a", "dead code", "b"], "a phrase is one term");
        assert_eq!(
            Query::parse(r#"x "dead co"#).text,
            ["x", "dead co"],
            "an unclosed quote runs to the end"
        );
        assert_eq!(Query::parse(r#""" a """#).text, ["a"], "\"\" is ignored");

        let q = Query::parse(r#"W/Eng u/Dana FLAIR:"looking for" Flair:win"#);
        assert_eq!(q.groups, ["eng"]);
        assert_eq!(q.authors, ["dana"]);
        assert_eq!(q.flairs, ["looking for", "win"]);
        assert!(q.text.is_empty(), "filters aren't free text: {q:?}");

        let q = Query::parse(r#""w/eng" "U/x y""#);
        assert_eq!(
            q.text,
            ["w/eng", "u/x y"],
            "a quoted term is always free text"
        );
        assert!(q.groups.is_empty() && q.authors.is_empty());

        assert_eq!(
            Query::parse(r#"w/ u/ flair: flair:"" W/ FLAIR:"#),
            Query::default(),
            "filters with empty values are ignored"
        );
    }

    fn search_sample() -> App {
        let p = |group, author, flair, title: &'static str, body: &'static str| Post {
            group,
            author,
            flair,
            title: title.into(),
            body: body.into(),
            score: 100,
            hours_ago: 1,
            ..Default::default()
        };
        App::with_data(
            vec![
                group("Engineering", true),
                group("OfficeLife", true),
                group("OncallSurvivors", true),
                group("Foodies", true),
            ],
            vec![
                p(
                    0,
                    "dana_k",
                    Some("Win"),
                    "We deleted 40k lines of dead code",
                    "The build got 30% faster.\nNext: tests.",
                ),
                p(
                    1,
                    "priya_r",
                    Some("PSA"),
                    "Espresso machine is fixed",
                    "Facilities replaced the grinder.",
                ),
                p(
                    2,
                    "dana_k",
                    None,
                    "Paged at 3am",
                    "A dashboard had a typo in its alert threshold.",
                ),
                p(
                    3,
                    "sam_o",
                    Some("Looking for team"),
                    "Pizza ranking",
                    "Pineapple jalapeño was brave.",
                ),
            ],
        )
    }

    const DEAD: &str = "We deleted 40k lines of dead code";
    const ESPRESSO: &str = "Espresso machine is fixed";
    const PAGED: &str = "Paged at 3am";
    const PIZZA: &str = "Pizza ranking";

    /// Types `query` live into a fresh `search_sample` and returns the titles.
    fn searched(query: &str) -> Vec<String> {
        let mut app = search_sample();
        assert_eq!(titles(&app), [DEAD, ESPRESSO, PAGED, PIZZA]);
        press(&mut app, KeyCode::Char('/'));
        press_str(&mut app, query);
        assert_eq!(app.search, Query::parse(query), "parsed on every rebuild");
        assert_eq!(app.selected, 0);
        titles(&app).into_iter().map(str::to_owned).collect()
    }

    #[test]
    fn free_text_terms_and_together() {
        assert_eq!(searched("dead faster"), [DEAD], "title and body words");
        assert_eq!(searched("FASTER Dead"), [DEAD], "in any order and case");
        assert_eq!(
            searched("dead zebra"),
            [] as [&str; 0],
            "every term must match"
        );
        assert_eq!(searched("dana"), [DEAD, PAGED], "author is free text too");
        assert_eq!(searched("engineering"), [DEAD], "and so is the group");
        assert_eq!(
            searched(r#""dead faster""#),
            [] as [&str; 0],
            "a phrase needs its words together"
        );
    }

    #[test]
    fn phrase_matches_across_newline_in_body() {
        assert_eq!(searched(r#""faster. next""#), [DEAD]);
        assert_eq!(
            searched(r#""faster.   NEXT: tests"#),
            [DEAD],
            "unclosed, extra spaces"
        );
    }

    #[test]
    fn filters_match_prefixes_or_within_a_kind_and_across_kinds() {
        assert_eq!(
            searched("w/o"),
            [ESPRESSO, PAGED],
            "OfficeLife and OncallSurvivors"
        );
        assert_eq!(searched("W/ONCALL"), [PAGED]);
        assert_eq!(searched("w/eng w/food"), [DEAD, PIZZA], "same kind ORs");
        assert_eq!(searched("u/dana"), [DEAD, PAGED]);
        assert_eq!(searched("w/eng u/dana"), [DEAD], "different kinds AND");
        assert_eq!(searched("w/eng u/priya"), [] as [&str; 0]);
        assert_eq!(searched("w/office facilities"), [ESPRESSO]);
        assert_eq!(
            searched("w/office dead"),
            [] as [&str; 0],
            "free text ANDs too"
        );
        assert_eq!(searched("w/engineer"), [DEAD]);
        assert_eq!(
            searched("w/ngineering"),
            [] as [&str; 0],
            "prefix, not substring"
        );
    }

    #[test]
    fn flair_filter_never_matches_posts_without_flair() {
        assert_eq!(searched(r#"flair:"looking for""#), [PIZZA]);
        assert_eq!(searched("flair:ps flair:WIN"), [DEAD, ESPRESSO]);
        assert_eq!(searched("u/dana flair:w"), [DEAD], "PAGED has no flair");
        assert_eq!(
            searched("flair:team"),
            [] as [&str; 0],
            "prefix, not substring"
        );
    }

    #[test]
    fn blank_query_and_empty_filters_match_every_post() {
        let all = [DEAD, ESPRESSO, PAGED, PIZZA];
        for query in ["   ", "w/", "u/ flair:", r#"flair:"""#, r#""""#] {
            assert_eq!(searched(query), all, "{query:?}");
        }
        let mut app = search_sample();
        press_str(&mut app, "]]]]]");
        assert_eq!(app.feed, Feed::Group(0));
        press(&mut app, KeyCode::Char('/'));
        press_str(&mut app, "  ");
        assert_eq!(titles(&app), [DEAD], "every post in the feed, not more");
    }

    #[test]
    fn whitespace_only_phrases_are_ignored() {
        assert_eq!(
            Query::parse("\" \" \"   \" \"\t \" flair:\" \" w/\"  "),
            Query::default(),
            "a phrase or value of only whitespace is no term"
        );
        assert!(Query::parse("\"  \"").is_empty());
        assert_eq!(
            Query::parse("\"dead \"").text,
            ["dead "],
            "real text keeps its space"
        );
        assert_eq!(Query::parse("\" dead  \"").text, [" dead "]);

        let all = [DEAD, ESPRESSO, PAGED, PIZZA];
        assert_eq!(searched("\" \""), all);
        assert_eq!(searched("\" \"   \"   \" w/"), all);
        assert_eq!(searched("\"dead \""), [DEAD]);
        assert_eq!(
            searched("\"code \""),
            [] as [&str; 0],
            "the title ends in \"code\", with no space after it"
        );
        assert!(
            !Query::parse("\" \"").highlights("a b  c").contains(&true),
            "and nothing is highlighted"
        );
    }

    #[test]
    fn highlights_mark_chars_of_every_term() {
        let marks = |query: &str, text: &str| -> String {
            Query::parse(query)
                .highlights(text)
                .iter()
                .map(|&m| if m { '^' } else { '.' })
                .collect()
        };
        assert_eq!(marks("ANA", "Banana"), ".^^^^^", "overlapping occurrences");
        assert_eq!(marks(r#"dead "ad co""#, "dead code"), "^^^^^^^..");
        assert_eq!(marks("dead code", "dead  code"), "^^^^..^^^^");
        assert_eq!(marks(r#""dead code""#, "dead \n code"), "^^^^^^^^^^^");
        assert_eq!(
            marks("w/dead u/dead", "dead"),
            "....",
            "filters aren't marked"
        );
        assert_eq!(marks("°f", "64°F!"), "..^^.");
        assert_eq!(marks("jalapeño", "a jalapeño"), "..^^^^^^^^");
        assert_eq!(
            marks("İs", "xİstanbul"),
            ".^^......",
            "İ lowercases to 2 chars"
        );
        assert_eq!(marks("i̇ i", "İİ"), "^^");
        assert_eq!(marks("x", ""), "");
    }

    /// One post whose comments, in display order, are a, b, c, d, e, f, g:
    ///
    /// ```text
    /// a
    /// │ b
    /// │ │ c
    /// │ │ │ d
    /// │ e
    /// f
    /// │ g
    /// ```
    fn thread_sample() -> App {
        let c = |author, score| data::c(author, score, 1, "");
        let mut thread = post(0, 50, 1, "thread");
        thread.comments = vec![
            c("a", 10).with(vec![
                c("b", 20).with(vec![c("c", 30).with(vec![c("d", 40)])]),
                c("e", 50),
            ]),
            c("f", 60).with(vec![c("g", 70)]),
        ];
        App::with_data(vec![group("Joined", true)], vec![thread])
    }

    fn focused(app: &App) -> Option<&'static str> {
        let focus = app.thread.focus.as_ref()?;
        let comments = &app.posts[app.view[app.selected]].comments;
        let shown = app.thread.visible(comments);
        Some(shown.iter().find(|s| &s.path == focus)?.comment.author)
    }

    fn visible_authors(app: &App) -> Vec<&'static str> {
        let comments = &app.posts[app.view[app.selected]].comments;
        app.thread
            .visible(comments)
            .iter()
            .map(|s| s.comment.author)
            .collect()
    }

    #[test]
    fn comment_keys_on_post_without_comments_do_nothing() {
        let mut app = sample();
        press(&mut app, KeyCode::Enter);
        assert!(app.posts[app.view[0]].comments.is_empty());
        for key in [KeyCode::Char('n'), KeyCode::Char('p'), KeyCode::Enter] {
            press(&mut app, key);
            assert_eq!(app.thread, Thread::default(), "{key:?}");
            assert_eq!(app.mode, Mode::Post { scroll: 0 });
        }
        press(&mut app, KeyCode::Char('a'));
        assert_eq!(
            app.posts[app.view[0]].vote,
            Vote::Up,
            "a still votes the post"
        );
    }

    #[test]
    fn focus_walks_comments_in_pre_order_and_stops_at_both_ends() {
        let mut app = thread_sample();
        press(&mut app, KeyCode::Enter);
        assert_eq!(focused(&app), None, "nothing is focused on open");
        press(&mut app, KeyCode::Char('p'));
        assert_eq!(focused(&app), None, "p with no focus does nothing");
        assert!(!app.thread.reveal);

        let mut order = Vec::new();
        for _ in 0..7 {
            press(&mut app, KeyCode::Char('n'));
            assert!(app.thread.reveal, "moving the focus asks for a reveal");
            app.thread.reveal = false;
            order.extend(focused(&app));
        }
        assert_eq!(order, ["a", "b", "c", "d", "e", "f", "g"]);
        press(&mut app, KeyCode::Char('n'));
        assert_eq!(focused(&app), Some("g"), "n stops at the last comment");
        assert!(!app.thread.reveal, "and doesn't count as a move");

        let mut order = Vec::new();
        for _ in 0..6 {
            press(&mut app, KeyCode::Char('p'));
            order.extend(focused(&app));
        }
        assert_eq!(order, ["f", "e", "d", "c", "b", "a"]);
        app.thread.reveal = false;
        press(&mut app, KeyCode::Char('p'));
        assert_eq!(focused(&app), Some("a"), "p stops at the first comment");
        assert!(!app.thread.reveal);
        assert_eq!(app.mode, Mode::Post { scroll: 0 });
    }

    #[test]
    fn focus_skips_collapsed_replies_and_each_comment_keeps_its_state() {
        let mut app = thread_sample();
        press(&mut app, KeyCode::Enter);
        press_str(&mut app, "nn");
        assert_eq!(focused(&app), Some("b"));
        press(&mut app, KeyCode::Enter);
        assert_eq!(
            focused(&app),
            Some("b"),
            "focus stays on a collapsed comment"
        );
        assert_eq!(visible_authors(&app), ["a", "b", "e", "f", "g"]);
        press(&mut app, KeyCode::Char('n'));
        assert_eq!(focused(&app), Some("e"), "c and d are skipped");
        press(&mut app, KeyCode::Char('p'));
        assert_eq!(focused(&app), Some("b"));

        press(&mut app, KeyCode::Char('p'));
        press(&mut app, KeyCode::Enter);
        assert_eq!(visible_authors(&app), ["a", "f", "g"]);
        press(&mut app, KeyCode::Char('n'));
        assert_eq!(focused(&app), Some("f"), "everything under a is skipped");
        press(&mut app, KeyCode::Char('p'));
        press(&mut app, KeyCode::Enter);
        assert_eq!(
            visible_authors(&app),
            ["a", "b", "e", "f", "g"],
            "b is still collapsed after expanding a"
        );
        press(&mut app, KeyCode::Char('n'));
        press(&mut app, KeyCode::Enter);
        assert_eq!(focused(&app), Some("b"));
        assert_eq!(visible_authors(&app), ["a", "b", "c", "d", "e", "f", "g"]);
    }

    #[test]
    fn comment_votes_toggle_and_flip_without_touching_the_post() {
        let mut app = thread_sample();
        press(&mut app, KeyCode::Enter);
        press_str(&mut app, "nnn");
        assert_eq!(focused(&app), Some("c"));
        let comment = |app: &App| {
            let c = &app.posts[0].comments[0].replies[0].replies[0];
            (c.score, c.vote)
        };
        let order = visible_authors(&app);

        press(&mut app, KeyCode::Char('a'));
        assert_eq!(comment(&app), (31, Vote::Up));
        press(&mut app, KeyCode::Char('z'));
        assert_eq!(comment(&app), (29, Vote::Down), "flipping is -2");
        press(&mut app, KeyCode::Char('z'));
        assert_eq!(comment(&app), (30, Vote::None), "repeating clears it");
        press(&mut app, KeyCode::Char('z'));
        press(&mut app, KeyCode::Char('a'));
        assert_eq!(comment(&app), (31, Vote::Up), "flipping is +2");

        assert_eq!((app.posts[0].score, app.posts[0].vote), (50, Vote::None));
        assert_eq!(visible_authors(&app), order, "votes never reorder comments");
        assert_eq!(app.posts[0].comments[0].replies[1].vote, Vote::None);
    }

    #[test]
    fn comment_votes_survive_reopening_but_focus_and_collapse_reset() {
        let mut app = thread_sample();
        press(&mut app, KeyCode::Enter);
        press_str(&mut app, "na");
        press(&mut app, KeyCode::Enter);
        assert_eq!(visible_authors(&app), ["a", "f", "g"]);
        press(&mut app, KeyCode::Char('q'));
        assert_eq!(app.mode, Mode::Feed);

        press(&mut app, KeyCode::Enter);
        assert_eq!(app.thread, Thread::default(), "focus and collapse reset");
        assert_eq!(visible_authors(&app), ["a", "b", "c", "d", "e", "f", "g"]);
        let a = &app.posts[0].comments[0];
        assert_eq!((a.score, a.vote), (11, Vote::Up), "the vote is kept");
    }

    #[test]
    fn esc_unfocuses_before_leaving_and_q_leaves_directly() {
        let mut app = thread_sample();
        press(&mut app, KeyCode::Enter);
        press_str(&mut app, "jn");
        press(&mut app, KeyCode::Esc);
        assert_eq!(app.thread.focus, None);
        assert_eq!(app.mode, Mode::Post { scroll: 1 }, "still in the post");
        press(&mut app, KeyCode::Esc);
        assert_eq!(app.mode, Mode::Feed);

        for leave in [KeyCode::Char('q'), KeyCode::Backspace] {
            press(&mut app, KeyCode::Enter);
            press(&mut app, KeyCode::Char('n'));
            assert!(app.thread.focus.is_some());
            press(&mut app, leave);
            assert_eq!(app.mode, Mode::Feed, "{leave:?}");
            assert!(!app.should_quit);
        }
    }

    #[test]
    fn save_acts_on_the_focused_comment_share_on_the_post_and_enter_needs_focus() {
        let mut app = thread_sample();
        press(&mut app, KeyCode::Enter);
        press(&mut app, KeyCode::Enter);
        assert_eq!(app.thread, Thread::default(), "Enter with no focus");
        assert_eq!(app.mode, Mode::Post { scroll: 0 });

        press(&mut app, KeyCode::Char('n'));
        press(&mut app, KeyCode::Char('s'));
        assert!(app.posts[0].comments[0].saved, "the focused comment");
        assert!(!app.posts[0].saved, "not the post");
        assert_eq!(app.status, Some("Comment saved"));
        press(&mut app, KeyCode::Char('c'));
        assert_eq!(app.status, Some("Link copied to clipboard!"));
        assert_eq!(focused(&app), Some("a"), "still focused");
        assert!(app.thread.collapsed.is_empty());
    }

    #[test]
    fn comment_keys_mean_nothing_in_the_feed_and_are_typed_in_search() {
        let mut app = thread_sample();
        press_str(&mut app, "np");
        assert_eq!(app.mode, Mode::Feed);
        assert_eq!((app.view.clone(), app.selected), (vec![0], 0));
        assert_eq!(app.thread, Thread::default());

        press(&mut app, KeyCode::Char('/'));
        press_str(&mut app, "np");
        assert_eq!(app.query, "np");
        assert_eq!(app.mode, Mode::Search);
    }

    fn mouse(app: &mut App, kind: MouseEventKind, column: u16, row: u16) {
        app.on_mouse(MouseEvent {
            kind,
            column,
            row,
            modifiers: KeyModifiers::NONE,
        });
    }

    #[test]
    fn mouse_before_the_first_frame_does_nothing() {
        let mut app = sample();
        press(&mut app, KeyCode::Char('c'));
        assert_eq!(app.hits, None, "nothing drawn yet");
        for kind in [
            MouseEventKind::Down(MouseButton::Left),
            MouseEventKind::ScrollDown,
            MouseEventKind::ScrollUp,
        ] {
            for (x, y) in [(0, 0), (5, 5), (30, 8), (20, 1)] {
                mouse(&mut app, kind, x, y);
                assert_eq!(app.status, Some("Link copied to clipboard!"));
                assert_eq!((app.mode, app.selected), (Mode::Feed, 0));
                assert_eq!((app.feed, app.sort), (Feed::Home, Sort::Hot));
            }
        }
    }

    #[test]
    fn stale_regions_never_break_invariants() {
        let mut app = thread_sample();
        let everywhere = Rect::new(0, 0, 100, 100);
        app.hits = Some(Hits {
            regions: vec![(everywhere, Target::Card(5))],
            max_scroll: 0,
        });
        mouse(&mut app, MouseEventKind::Down(MouseButton::Left), 1, 1);
        assert_eq!((app.mode, app.selected), (Mode::Feed, 0), "no such card");

        press(&mut app, KeyCode::Enter);
        press(&mut app, KeyCode::Char('n'));
        press(&mut app, KeyCode::Enter);
        assert_eq!(visible_authors(&app), ["a", "f", "g"]);
        // b is hidden under the collapsed a, so it can't take the focus.
        app.hits = Some(Hits {
            regions: vec![(everywhere, Target::Comment(vec![0, 0]))],
            max_scroll: 0,
        });
        mouse(&mut app, MouseEventKind::Down(MouseButton::Left), 1, 1);
        assert_eq!(focused(&app), Some("a"));
        press_str(&mut app, "np");
        assert_eq!(focused(&app), Some("a"));
    }

    /// Presses `]` until `feed` is on screen.
    fn go_to(app: &mut App, feed: Feed) {
        for _ in 0..app.feeds().len() {
            if app.feed == feed {
                return;
            }
            press(app, KeyCode::Char(']'));
        }
        assert_eq!(app.feed, feed);
    }

    #[test]
    fn hiding_removes_exactly_that_card_and_keeps_the_selection_index() {
        let cases = [
            (
                Feed::Home,
                vec!["mid", "old huge", "fresh small"],
                vec!["mid", "fresh small"],
            ),
            (
                Feed::All,
                vec!["other group", "mid", "old huge", "fresh small"],
                vec!["other group", "old huge", "fresh small"],
            ),
            (
                Feed::Group(0),
                vec!["mid", "old huge", "fresh small"],
                vec!["mid", "fresh small"],
            ),
            (
                Feed::Saved,
                vec!["other group", "mid", "old huge", "fresh small"],
                vec!["other group", "old huge", "fresh small"],
            ),
        ];
        for (feed, before, after) in cases {
            let mut app = sample();
            app.posts.iter_mut().for_each(|p| p.saved = true);
            go_to(&mut app, feed);
            press(&mut app, KeyCode::Char('j'));
            assert_eq!(titles(&app), before, "{feed:?}");
            let gone = app.view[1];

            press(&mut app, KeyCode::Char('h'));
            assert!(app.posts[gone].hidden, "{feed:?}");
            assert_eq!(app.status, Some("Post hidden"));
            assert_eq!(titles(&app), after, "{feed:?}: the others keep their order");
            assert_eq!(app.selected, 1, "{feed:?}: the next card takes its place");
            assert_eq!(
                (app.feed, app.sort, app.mode),
                (feed, Sort::Hot, Mode::Feed)
            );
            assert!(app.posts[gone].saved, "hiding doesn't unsave");
        }
    }

    #[test]
    fn hiding_keeps_a_kept_search_and_the_sort() {
        let mut app = sample();
        go_to(&mut app, Feed::All);
        press(&mut app, KeyCode::Char('3'));
        press(&mut app, KeyCode::Char('/'));
        press(&mut app, KeyCode::Char('u'));
        press(&mut app, KeyCode::Enter);
        assert_eq!(titles(&app), ["old huge", "other group"]);

        press(&mut app, KeyCode::Char('h'));
        assert_eq!(titles(&app), ["other group"]);
        assert_eq!((app.selected, app.offset), (0, 0));
        assert_eq!((app.query.as_str(), app.sort), ("u", Sort::Top));
        assert_eq!((app.feed, app.mode), (Feed::All, Mode::Feed));
    }

    #[test]
    fn hiding_the_last_card_selects_the_new_last_card() {
        let mut app = sample();
        go_to(&mut app, Feed::All);
        press(&mut app, KeyCode::Char('G'));
        assert_eq!(app.selected, 3);
        press(&mut app, KeyCode::Char('h'));
        assert_eq!(titles(&app), ["other group", "mid", "old huge"]);
        assert_eq!(app.selected, 2);
        press(&mut app, KeyCode::Char('h'));
        assert_eq!(titles(&app), ["other group", "mid"]);
        assert_eq!(app.selected, 1);
        assert!(app.offset <= app.selected);
    }

    #[test]
    fn hiding_the_only_card_empties_the_feed_and_h_then_does_nothing() {
        let mut app = sample();
        go_to(&mut app, Feed::Group(1));
        assert_eq!(titles(&app), ["other group"]);
        press(&mut app, KeyCode::Char('h'));
        assert!(app.view.is_empty());
        assert_eq!((app.selected, app.offset), (0, 0));
        assert_eq!(app.status, Some("Post hidden"));

        press(&mut app, KeyCode::Char('h'));
        assert_eq!(app.status, None, "nothing to hide");
        assert!(app.posts[2].hidden, "not unhidden again");
        press(&mut app, KeyCode::Enter);
        assert_eq!(app.mode, Mode::Feed);
    }

    #[test]
    fn h_does_nothing_in_an_empty_feed_or_the_post_view_and_is_typed_in_search() {
        let mut app = sample();
        go_to(&mut app, Feed::Hidden);
        assert!(app.view.is_empty(), "nothing is hidden yet");
        press(&mut app, KeyCode::Char('h'));
        assert_eq!(app.status, None);
        assert!(app.posts.iter().all(|p| !p.hidden));

        go_to(&mut app, Feed::All);
        let view = app.view.clone();
        press(&mut app, KeyCode::Enter);
        press(&mut app, KeyCode::Char('h'));
        assert_eq!(app.mode, Mode::Post { scroll: 0 });
        assert_eq!(app.status, None);
        assert!(app.posts.iter().all(|p| !p.hidden), "h means nothing here");
        press(&mut app, KeyCode::Esc);
        assert_eq!((app.view.clone(), app.selected), (view, 0));

        press(&mut app, KeyCode::Char('/'));
        press(&mut app, KeyCode::Char('h'));
        assert_eq!(app.query, "h", "typed while searching");
        assert_eq!(app.mode, Mode::Search);
        assert!(app.posts.iter().all(|p| !p.hidden));
    }

    #[test]
    fn hidden_posts_leave_every_other_feed() {
        let mut app = sample();
        app.posts[2].saved = true;
        app.posts[2].hidden = true; // "other group", in the unjoined group
        app.posts[3].hidden = true; // "mid"
        press(&mut app, KeyCode::Char('1'));
        for feed in app.feeds() {
            go_to(&mut app, feed);
            let shown = titles(&app);
            if feed == Feed::Hidden {
                assert_eq!(shown, ["other group", "mid"], "saved or not, any group");
            } else {
                assert!(
                    !shown.contains(&"mid") && !shown.contains(&"other group"),
                    "{feed:?}: {shown:?}"
                );
            }
        }
    }

    #[test]
    fn unhiding_in_hidden_removes_the_card_and_restores_the_post_at_the_next_rebuild() {
        let mut app = sample();
        go_to(&mut app, Feed::All);
        press(&mut app, KeyCode::Char('j'));
        press_str(&mut app, "hh");
        assert_eq!(titles(&app), ["other group", "fresh small"]);

        go_to(&mut app, Feed::Hidden);
        assert_eq!(titles(&app), ["mid", "old huge"], "in Hot order");
        press(&mut app, KeyCode::Char('3'));
        assert_eq!(titles(&app), ["old huge", "mid"], "under the active sort");

        // Votes, saves and the post view still work on a hidden post.
        let mid = app.view[1];
        press_str(&mut app, "jas");
        assert_eq!((app.posts[mid].score, app.posts[mid].saved), (601, true));
        assert_eq!(titles(&app), ["old huge", "mid"], "no re-sort");
        press(&mut app, KeyCode::Enter);
        assert_eq!(app.selected_post().map(|p| &*p.title), Some("mid"));
        press(&mut app, KeyCode::Esc);

        press(&mut app, KeyCode::Char('h'));
        assert_eq!(app.status, Some("Post unhidden"));
        assert!(!app.posts[mid].hidden);
        assert_eq!(titles(&app), ["old huge"]);
        assert_eq!(app.selected, 0, "the new last card");

        go_to(&mut app, Feed::Group(0));
        assert_eq!(titles(&app), ["mid", "fresh small"], "back in its group");
        go_to(&mut app, Feed::Saved);
        assert_eq!(titles(&app), ["mid"]);
        go_to(&mut app, Feed::Hidden);
        assert_eq!(titles(&app), ["old huge"]);
    }

    #[test]
    fn v_toggles_the_density_with_a_toast_and_keeps_everything_else() {
        let mut app = sample();
        go_to(&mut app, Feed::All);
        press(&mut app, KeyCode::Char('3'));
        press_str(&mut app, "/o");
        press(&mut app, KeyCode::Enter);
        press(&mut app, KeyCode::Char('j'));
        assert_eq!(
            titles(&app),
            ["old huge", "other group", "mid", "fresh small"]
        );
        let before = (app.view.clone(), app.selected, app.sort, app.feed);
        assert_eq!(app.density, Density::Card, "every run starts in Card");

        press(&mut app, KeyCode::Char('v'));
        assert_eq!(app.density, Density::Compact);
        assert_eq!(app.status, Some("Compact view"));
        assert_eq!((app.view.clone(), app.selected, app.sort, app.feed), before);
        assert_eq!((app.query.as_str(), app.mode), ("o", Mode::Feed));

        press(&mut app, KeyCode::Char('v'));
        assert_eq!(app.density, Density::Card);
        assert_eq!(app.status, Some("Card view"));
        assert_eq!((app.view.clone(), app.selected, app.sort, app.feed), before);
        assert_eq!(app.query, "o", "the kept search stays");
    }

    #[test]
    fn v_does_nothing_in_the_post_view_and_is_typed_in_search() {
        let mut app = sample();
        press(&mut app, KeyCode::Enter);
        press(&mut app, KeyCode::Char('v'));
        assert_eq!(app.mode, Mode::Post { scroll: 0 });
        assert_eq!((app.density, app.status), (Density::Card, None));

        press(&mut app, KeyCode::Esc);
        press(&mut app, KeyCode::Char('v'));
        press(&mut app, KeyCode::Enter);
        press(&mut app, KeyCode::Esc);
        assert_eq!(
            (app.mode, app.density),
            (Mode::Feed, Density::Compact),
            "going back returns to the Compact view"
        );

        press(&mut app, KeyCode::Char('/'));
        press(&mut app, KeyCode::Char('v'));
        assert_eq!(app.query, "v", "typed while searching");
        assert_eq!((app.mode, app.density), (Mode::Search, Density::Compact));
    }

    #[test]
    fn v_works_in_an_empty_feed() {
        let mut app = sample();
        go_to(&mut app, Feed::Hidden);
        assert!(app.view.is_empty());
        press(&mut app, KeyCode::Char('v'));
        assert_eq!(app.density, Density::Compact);
        assert_eq!(app.status, Some("Compact view"));
        press(&mut app, KeyCode::Char('v'));
        assert_eq!(
            (app.density, app.status),
            (Density::Card, Some("Card view"))
        );
        assert_eq!(app.feed, Feed::Hidden);
    }

    #[test]
    fn toggling_drops_the_old_views_click_regions() {
        let mut app = sample();
        app.hits = Some(Hits {
            regions: vec![(Rect::new(0, 0, 100, 100), Target::Card(1))],
            max_scroll: 0,
        });
        press(&mut app, KeyCode::Char('v'));
        mouse(&mut app, MouseEventKind::Down(MouseButton::Left), 1, 1);
        assert_eq!((app.mode, app.selected), (Mode::Feed, 0), "no stale card");
        mouse(&mut app, MouseEventKind::ScrollDown, 1, 1);
        assert_eq!(app.selected, 1, "the wheel still works");
    }

    #[test]
    fn hiding_in_compact_view_removes_exactly_that_row() {
        let mut app = sample();
        go_to(&mut app, Feed::All);
        press_str(&mut app, "vj");
        let gone = app.view[1];
        press(&mut app, KeyCode::Char('h'));
        assert!(app.posts[gone].hidden);
        assert_eq!(titles(&app), ["other group", "old huge", "fresh small"]);
        assert_eq!((app.selected, app.density), (1, Density::Compact));
    }

    fn ctrl_c(app: &mut App) {
        app.on_key(KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL));
    }

    /// Presses `?` and checks that only `help` changed.
    fn opens_help(app: &mut App, why: &str) {
        let before = (
            app.mode,
            app.feed,
            app.sort,
            app.density,
            app.query.clone(),
            app.view.clone(),
            (app.selected, app.offset),
            app.thread.clone(),
        );
        press(app, KeyCode::Char('?'));
        assert_eq!(app.help, Some(Help { scroll: 0 }), "{why}");
        let after = (
            app.mode,
            app.feed,
            app.sort,
            app.density,
            app.query.clone(),
            app.view.clone(),
            (app.selected, app.offset),
            app.thread.clone(),
        );
        assert_eq!(after, before, "{why}");
    }

    #[test]
    fn question_mark_opens_the_help_from_the_feed_and_the_post_view() {
        assert_eq!(sample().help, None, "closed at startup");

        let mut app = sample();
        press(&mut app, KeyCode::Char('j'));
        opens_help(&mut app, "Card view");

        let mut app = sample();
        press_str(&mut app, "vj");
        assert_eq!(app.density, Density::Compact);
        opens_help(&mut app, "Compact view");

        let mut app = sample();
        go_to(&mut app, Feed::Group(1));
        opens_help(&mut app, "group feed");

        let mut app = sample();
        go_to(&mut app, Feed::Hidden);
        assert!(app.view.is_empty());
        opens_help(&mut app, "empty feed");

        let mut app = sample();
        press_str(&mut app, "/mid");
        press(&mut app, KeyCode::Enter);
        assert_eq!((app.mode, app.query.as_str()), (Mode::Feed, "mid"));
        opens_help(&mut app, "kept search");

        let mut app = thread_sample();
        press(&mut app, KeyCode::Enter);
        press_str(&mut app, "n");
        press(&mut app, KeyCode::Enter);
        press_str(&mut app, "n");
        assert_eq!(focused(&app), Some("f"));
        assert!(app.thread.collapsed.contains(&vec![0]));
        opens_help(&mut app, "post view, focused, with a collapsed comment");

        let mut app = thread_sample();
        press(&mut app, KeyCode::Enter);
        opens_help(&mut app, "post view, no focus");
    }

    #[test]
    fn question_mark_is_typed_in_search_mode() {
        let mut app = sample();
        press_str(&mut app, "/a?b");
        assert_eq!((app.mode, app.query.as_str()), (Mode::Search, "a?b"));
        assert_eq!(app.help, None);
        press(&mut app, KeyCode::Backspace);
        press(&mut app, KeyCode::Backspace);
        press(&mut app, KeyCode::Backspace);
        press_str(&mut app, "?");
        assert_eq!((app.query.as_str(), app.help), ("?", None));
        assert!(app.view.is_empty(), "no title holds a ?");
    }

    #[test]
    fn q_closes_the_help_and_never_quits_while_ctrl_c_still_quits() {
        let mut app = sample();
        press_str(&mut app, "?q");
        assert_eq!((app.help, app.should_quit), (None, false));
        press(&mut app, KeyCode::Char('q'));
        assert!(app.should_quit, "closed, so q quits again");

        for keys in ["?", "\n?", "\nn?"] {
            let mut app = thread_sample();
            for ch in keys.chars() {
                let code = if ch == '\n' {
                    KeyCode::Enter
                } else {
                    KeyCode::Char(ch)
                };
                press(&mut app, code);
            }
            assert!(app.help.is_some(), "{keys:?}");
            ctrl_c(&mut app);
            assert!(app.should_quit, "{keys:?}");
        }
    }

    #[test]
    fn any_key_clears_a_toast_while_the_help_is_open() {
        let mut app = sample();
        press_str(&mut app, "?");
        app.status = Some("Post saved");
        press_str(&mut app, "a");
        assert_eq!(app.status, None);
        assert!(app.help.is_some());
        assert_eq!(app.posts[app.view[0]].vote, Vote::None, "a didn't vote");
    }

    // ---- The composer ----

    /// The open post's comment at `path`.
    fn at<'a>(app: &'a App, path: &[usize]) -> &'a Comment {
        comment(&app.posts[app.view[app.selected]].comments, path).expect("a comment there")
    }

    /// Opens the composer with `r`, types `text` and submits it with Enter.
    fn post_comment(app: &mut App, text: &str) {
        press(app, KeyCode::Char('r'));
        press_str(app, text);
        press(app, KeyCode::Enter);
    }

    fn assert_yours(comment: &Comment, body: &str) {
        assert_eq!(
            (comment.author, comment.body.as_ref(), comment.hours_ago),
            ("you", body, 0)
        );
        assert_eq!((comment.score, comment.vote), (1, Vote::Up), "self-upvoted");
        assert!(comment.mine && comment.replies.is_empty());
    }

    #[test]
    fn r_opens_the_composer_for_the_focused_comment_or_the_post() {
        let mut app = thread_sample();
        press(&mut app, KeyCode::Enter);
        press(&mut app, KeyCode::Char('j'));
        press(&mut app, KeyCode::Char('r'));
        assert_eq!(
            app.mode,
            Mode::Compose {
                scroll: 1,
                restore: 1
            }
        );
        assert_eq!(app.thread.focus, None, "a top-level comment on the post");

        press(&mut app, KeyCode::Esc);
        press_str(&mut app, "nn");
        press(&mut app, KeyCode::Char('r'));
        assert_eq!(
            app.mode,
            Mode::Compose {
                scroll: 1,
                restore: 1
            }
        );
        assert_eq!(focused(&app), Some("b"), "a reply to b");
    }

    #[test]
    fn r_does_nothing_in_the_feed_and_is_typed_in_search() {
        let mut app = thread_sample();
        press(&mut app, KeyCode::Char('r'));
        assert_eq!((app.mode, app.status), (Mode::Feed, None));
        assert!(app.draft.is_empty());
        press(&mut app, KeyCode::Char('/'));
        press(&mut app, KeyCode::Char('r'));
        assert_eq!((app.mode, app.query.as_str()), (Mode::Search, "r"));
        assert!(app.draft.is_empty());
    }

    #[test]
    fn every_printable_key_is_typed_into_the_draft() {
        let mut app = thread_sample();
        press(&mut app, KeyCode::Enter);
        press(&mut app, KeyCode::Char('n'));
        let before = (app.posts.clone(), app.thread.clone());
        press(&mut app, KeyCode::Char('r'));
        let typed = "qjkrnpazschvJgG[]/ 0123456789!ñ°";
        press_str(&mut app, typed);
        assert_eq!(app.draft, typed);
        assert_eq!(
            app.mode,
            Mode::Compose {
                scroll: 0,
                restore: 0
            }
        );
        assert!(!app.should_quit, "q is typed, not quit");
        assert_eq!(app.status, None, "c and s are typed, not acted on");
        assert_eq!(
            format!("{:?}", (&app.posts, &app.thread)),
            format!("{before:?}")
        );
        assert_eq!((app.density, app.feed), (Density::Card, Feed::Home));
    }

    #[test]
    fn backspace_deletes_one_char_even_when_it_is_not_ascii() {
        let mut app = thread_sample();
        press(&mut app, KeyCode::Enter);
        press(&mut app, KeyCode::Char('r'));
        press_str(&mut app, "jalapeño 30°");
        press(&mut app, KeyCode::Backspace);
        assert_eq!(app.draft, "jalapeño 30");
        press_str(&mut app, "°");
        for expected in [
            "jalapeño 30",
            "jalapeño 3",
            "jalapeño ",
            "jalapeño",
            "jalapeñ",
        ] {
            press(&mut app, KeyCode::Backspace);
            assert_eq!(app.draft, expected);
        }
        press(&mut app, KeyCode::Backspace);
        assert_eq!(app.draft, "jalape", "ñ goes in one Backspace");
        for _ in 0..10 {
            press(&mut app, KeyCode::Backspace);
        }
        assert_eq!(
            (app.draft.as_str(), app.mode),
            (
                "",
                Mode::Compose {
                    scroll: 0,
                    restore: 0
                }
            )
        );
    }

    #[test]
    fn the_draft_stops_at_500_chars() {
        let mut app = thread_sample();
        press(&mut app, KeyCode::Enter);
        press(&mut app, KeyCode::Char('r'));
        press_str(&mut app, &"ñ".repeat(499));
        press_str(&mut app, "abc");
        assert_eq!(app.draft.chars().count(), 500, "chars, not bytes");
        assert!(app.draft.ends_with("ñña"));
        press(&mut app, KeyCode::Backspace);
        press_str(&mut app, "xy");
        assert!(app.draft.ends_with("ñx"), "room again after a Backspace");
        press(&mut app, KeyCode::Enter);
        assert_eq!(at(&app, &[0]).body.chars().count(), 500);
    }

    #[test]
    fn tab_arrows_and_other_keys_do_nothing_in_the_composer() {
        let mut app = thread_sample();
        press(&mut app, KeyCode::Enter);
        press_str(&mut app, "jjn");
        press(&mut app, KeyCode::Char('r'));
        press_str(&mut app, "hi");
        let before = (app.mode, app.thread.clone(), app.posts.clone());
        for code in [
            KeyCode::Tab,
            KeyCode::BackTab,
            KeyCode::Up,
            KeyCode::Down,
            KeyCode::Left,
            KeyCode::Right,
            KeyCode::PageUp,
            KeyCode::PageDown,
            KeyCode::Home,
            KeyCode::End,
            KeyCode::Delete,
            KeyCode::Char('\t'),
            KeyCode::Char('\n'),
        ] {
            press(&mut app, code);
            assert_eq!(app.draft, "hi", "{code:?}");
            assert_eq!(
                format!("{:?}", (app.mode, &app.thread, &app.posts)),
                format!("{before:?}"),
                "{code:?}"
            );
        }
    }

    #[test]
    fn esc_discards_the_draft_and_keeps_focus_and_scroll() {
        let mut app = thread_sample();
        press(&mut app, KeyCode::Enter);
        press_str(&mut app, "jjjnn");
        app.thread.reveal = false;
        let thread = app.thread.clone();
        press(&mut app, KeyCode::Char('r'));
        press_str(&mut app, "never mind");
        press(&mut app, KeyCode::Esc);
        assert_eq!(app.mode, Mode::Post { scroll: 3 });
        assert_eq!(app.thread, thread, "same focus, no reveal");
        assert!(app.draft.is_empty());
        assert_eq!(app.posts[0].comments[0].replies.len(), 2, "nothing posted");
        assert_eq!(app.status, None);
        press(&mut app, KeyCode::Char('r'));
        assert!(app.draft.is_empty(), "the next composer starts empty");
        press(&mut app, KeyCode::Esc);
        press(&mut app, KeyCode::Esc);
        assert_eq!(app.thread.focus, None, "Esc in the post view unfocuses");
    }

    #[test]
    fn ctrl_c_quits_from_the_composer() {
        let mut app = thread_sample();
        press(&mut app, KeyCode::Enter);
        press(&mut app, KeyCode::Char('r'));
        press_str(&mut app, "draft");
        app.on_key(KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL));
        assert!(app.should_quit);
        assert_eq!(app.draft, "draft", "not typed");
    }

    #[test]
    fn enter_on_a_blank_draft_does_nothing() {
        let mut app = thread_sample();
        press(&mut app, KeyCode::Enter);
        press(&mut app, KeyCode::Char('r'));
        for draft in ["", "   ", " \u{a0} "] {
            app.draft = draft.to_owned();
            press(&mut app, KeyCode::Enter);
            assert_eq!(
                app.mode,
                Mode::Compose {
                    scroll: 0,
                    restore: 0
                },
                "{draft:?}"
            );
            assert_eq!(app.draft, draft, "kept: {draft:?}");
            assert_eq!(app.posts[0].comments.len(), 2, "{draft:?}");
            assert_eq!(app.posts[0].comment_count, 0, "{draft:?}");
            assert_eq!((app.status, &app.thread.focus), (None, &None));
        }
    }

    #[test]
    fn a_top_level_comment_goes_first_and_is_yours() {
        let mut app = thread_sample();
        app.posts[0].comment_count = 40;
        press(&mut app, KeyCode::Enter);
        press_str(&mut app, "jj");
        post_comment(&mut app, "  Nice thread!  ");
        assert_eq!(app.mode, Mode::Post { scroll: 2 });
        assert_yours(at(&app, &[0]), "Nice thread!");
        assert_eq!(
            visible_authors(&app),
            ["you", "a", "b", "c", "d", "e", "f", "g"]
        );
        assert_eq!(app.posts[0].comment_count, 41);
        assert_eq!(app.thread.focus, Some(vec![0]));
        assert!(app.thread.reveal, "scrolled into view once");
        assert_eq!(app.status, Some("Comment posted"));
        assert!(app.draft.is_empty());

        press(&mut app, KeyCode::Char('a'));
        assert_eq!((at(&app, &[0]).score, at(&app, &[0]).vote), (0, Vote::None));
        press(&mut app, KeyCode::Char('z'));
        assert_eq!(
            (at(&app, &[0]).score, at(&app, &[0]).vote),
            (-1, Vote::Down)
        );
        assert_eq!(app.posts[0].score, 50, "the post's score is untouched");
    }

    #[test]
    fn a_reply_goes_first_among_the_replies_and_takes_the_focus() {
        let mut app = thread_sample();
        press(&mut app, KeyCode::Enter);
        press_str(&mut app, "nn");
        assert_eq!(focused(&app), Some("b"));
        app.thread.reveal = false;
        post_comment(&mut app, "same here");
        assert_yours(at(&app, &[0, 0, 0]), "same here");
        assert_eq!(at(&app, &[0, 0, 1]).author, "c", "c moved down one");
        assert_eq!(
            visible_authors(&app),
            ["a", "b", "you", "c", "d", "e", "f", "g"]
        );
        assert_eq!(app.thread.focus, Some(vec![0, 0, 0]));
        assert!(app.thread.reveal);
        assert_eq!(app.status, Some("Reply posted"));
        assert_eq!(app.posts[0].comment_count, 1);

        press(&mut app, KeyCode::Char('a'));
        assert_eq!(at(&app, &[0, 0, 0]).score, 0, "a clears your upvote");
        assert_eq!(at(&app, &[0, 0, 1]).score, 30, "c untouched");
    }

    #[test]
    fn replying_to_a_collapsed_comment_expands_it() {
        let mut app = thread_sample();
        press(&mut app, KeyCode::Enter);
        press(&mut app, KeyCode::Char('n'));
        press(&mut app, KeyCode::Enter);
        assert_eq!(visible_authors(&app), ["a", "f", "g"]);
        post_comment(&mut app, "reply");
        assert!(app.thread.collapsed.is_empty());
        assert_eq!(
            visible_authors(&app),
            ["a", "you", "b", "c", "d", "e", "f", "g"]
        );
        assert_eq!(focused(&app), Some("you"));
    }

    /// Collapses the comments named in `authors`, by key presses, and ends
    /// with nothing focused.
    fn collapse(app: &mut App, authors: &[&str]) {
        unfocus(app);
        let mut done = Vec::new();
        for _ in 0..20 {
            press(app, KeyCode::Char('n'));
            let author = focused(app).unwrap();
            if authors.contains(&author) && !done.contains(&author) {
                press(app, KeyCode::Enter);
                done.push(author);
            }
        }
        assert_eq!(done.len(), authors.len());
        unfocus(app);
    }

    /// `Esc` when a comment is focused, so the post stays open.
    fn unfocus(app: &mut App) {
        if app.thread.focus.is_some() {
            press(app, KeyCode::Esc);
        }
        assert_eq!(app.thread.focus, None);
        assert!(matches!(app.mode, Mode::Post { .. }));
    }

    fn collapsed_authors(app: &App) -> Vec<&'static str> {
        let comments = &app.posts[app.view[app.selected]].comments;
        app.thread
            .visible(comments)
            .iter()
            .filter(|s| s.collapsed)
            .map(|s| s.comment.author)
            .collect()
    }

    /// `n` from nothing to the end, then `p` back to the start.
    /// Each step that moves the focus is recorded once: `n` and `p` stop at
    /// the ends.
    fn walk(app: &mut App) -> (Vec<&'static str>, Vec<&'static str>) {
        unfocus(app);
        let mut steps = |key: char| {
            let mut seen: Vec<(CommentPath, &'static str)> = Vec::new();
            for _ in 0..20 {
                press(app, KeyCode::Char(key));
                let step = (app.thread.focus.clone().unwrap(), focused(app).unwrap());
                if seen.last() != Some(&step) {
                    seen.push(step);
                }
            }
            seen.into_iter()
                .map(|(_, author)| author)
                .collect::<Vec<_>>()
        };
        let forward = steps('n');
        let back = steps('p');
        (forward, back)
    }

    #[test]
    fn a_top_level_insert_keeps_later_collapsed_comments_collapsed() {
        let mut app = thread_sample();
        press(&mut app, KeyCode::Enter);
        // c (a descendant of a, a later sibling) and f (a later sibling).
        collapse(&mut app, &["c", "f"]);
        assert_eq!(visible_authors(&app), ["a", "b", "c", "e", "f"]);
        post_comment(&mut app, "first");
        let expected: HashSet<CommentPath> = [vec![1, 0, 0], vec![2]].into();
        assert_eq!(
            app.thread.collapsed, expected,
            "shifted with their comments"
        );
        assert_eq!(visible_authors(&app), ["you", "a", "b", "c", "e", "f"]);
        assert_eq!(collapsed_authors(&app), ["c", "f"]);

        let (forward, back) = walk(&mut app);
        assert_eq!(forward, ["you", "a", "b", "c", "e", "f"]);
        assert_eq!(back, ["e", "c", "b", "a", "you"]);

        // A vote lands on the comment meant: e, now at [1, 1].
        press_str(&mut app, "nnnn");
        assert_eq!(focused(&app), Some("e"));
        press(&mut app, KeyCode::Char('z'));
        assert_eq!(
            (at(&app, &[1, 1]).author, at(&app, &[1, 1]).score),
            ("e", 49)
        );
        for (path, author, score) in [
            (vec![0], "you", 1),
            (vec![1], "a", 10),
            (vec![1, 0], "b", 20),
            (vec![1, 0, 0], "c", 30),
            (vec![1, 0, 0, 0], "d", 40),
            (vec![2], "f", 60),
            (vec![2, 0], "g", 70),
        ] {
            assert_eq!(
                (at(&app, &path).author, at(&app, &path).score),
                (author, score)
            );
        }
    }

    #[test]
    fn a_deep_insert_keeps_later_collapsed_comments_collapsed() {
        let mut app = thread_sample();
        press(&mut app, KeyCode::Enter);
        // b's descendant c, b's later sibling e, and f in another branch.
        collapse(&mut app, &["c", "e", "f"]);
        // Reply to a: the new reply goes before b and e.
        press(&mut app, KeyCode::Char('n'));
        assert_eq!(focused(&app), Some("a"));
        post_comment(&mut app, "nested");
        let expected: HashSet<CommentPath> = [vec![0, 1, 0], vec![0, 2], vec![1]].into();
        assert_eq!(app.thread.collapsed, expected);
        assert_eq!(visible_authors(&app), ["a", "you", "b", "c", "e", "f"]);
        assert_eq!(collapsed_authors(&app), ["c", "e", "f"]);

        let (forward, back) = walk(&mut app);
        assert_eq!(forward, ["a", "you", "b", "c", "e", "f"]);
        assert_eq!(back, ["e", "c", "b", "you", "a"]);

        // Expanding c (now at [0, 1, 0]) shows d under it, and a vote on d
        // lands on d.
        press_str(&mut app, "nnn");
        assert_eq!(focused(&app), Some("c"));
        press(&mut app, KeyCode::Enter);
        press(&mut app, KeyCode::Char('n'));
        assert_eq!(focused(&app), Some("d"));
        press(&mut app, KeyCode::Char('a'));
        let d = at(&app, &[0, 1, 0, 0]);
        assert_eq!((d.author, d.score, d.vote), ("d", 41, Vote::Up));
        assert_eq!(at(&app, &[0, 1, 0]).score, 30, "c untouched");
        assert_eq!(collapsed_authors(&app), ["e", "f"]);
    }

    #[test]
    fn make_room_shifts_exactly_the_later_siblings_and_their_descendants() {
        let mut thread = Thread {
            focus: Some(vec![1, 2, 0]),
            collapsed: [
                vec![0],
                vec![1],
                vec![1, 1],
                vec![1, 2],
                vec![1, 2, 5],
                vec![1, 3, 0, 0],
                vec![2, 2],
            ]
            .into(),
            reveal: false,
        };
        thread.make_room(&[1, 2]);
        let expected: HashSet<CommentPath> = [
            vec![0],
            vec![1],
            vec![1, 1],
            vec![1, 3],
            vec![1, 3, 5],
            vec![1, 4, 0, 0],
            vec![2, 2],
        ]
        .into();
        assert_eq!(thread.collapsed, expected);
        assert_eq!(thread.focus, Some(vec![1, 3, 0]));
    }

    #[test]
    fn replying_works_without_seeded_comments_and_to_your_own_comments() {
        let mut app = sample();
        press(&mut app, KeyCode::Enter);
        assert!(app.posts[app.view[0]].comments.is_empty());
        post_comment(&mut app, "first!");
        assert_yours(at(&app, &[0]), "first!");
        assert_eq!(app.status, Some("Comment posted"));
        // Replies to your own comment, then to that reply, at any depth.
        for depth in 1..5 {
            post_comment(&mut app, &format!("depth {depth}"));
            let path = vec![0; depth + 1];
            assert_yours(at(&app, &path), &format!("depth {depth}"));
            assert_eq!(app.thread.focus, Some(path));
            assert_eq!(app.status, Some("Reply posted"));
        }
        assert_eq!(app.posts[app.view[0]].comment_count, 5);
        assert_eq!(
            walk(&mut app).0,
            ["you"; 5],
            "n walks all five of your comments"
        );
        // A second top-level comment goes before the first.
        unfocus(&mut app);
        post_comment(&mut app, "second");
        assert_eq!(at(&app, &[0]).body, "second");
        assert_eq!(at(&app, &[1]).body, "first!");
        assert_eq!(at(&app, &[1, 0]).body, "depth 1");
    }

    #[test]
    fn replying_works_on_a_hidden_post() {
        let mut app = thread_sample();
        press(&mut app, KeyCode::Char('h'));
        go_to(&mut app, Feed::Hidden);
        assert_eq!(titles(&app), ["thread"]);
        press(&mut app, KeyCode::Enter);
        press_str(&mut app, "nnnnn");
        assert_eq!(focused(&app), Some("e"));
        post_comment(&mut app, "hidden reply");
        assert_yours(at(&app, &[0, 1, 0]), "hidden reply");
        assert_eq!(app.status, Some("Reply posted"));
        assert!(app.posts[0].hidden);
    }

    #[test]
    fn a_submit_drops_the_last_frames_click_regions() {
        let mut app = thread_sample();
        press(&mut app, KeyCode::Enter);
        app.hits = Some(Hits {
            regions: vec![(Rect::new(0, 0, 100, 100), Target::Comment(vec![1]))],
            max_scroll: 0,
        });
        post_comment(&mut app, "x");
        assert_eq!(app.hits.as_ref().map(|h| h.regions.len()), Some(0));
        // A click before the next frame hits nothing, so the focus stays.
        mouse(&mut app, MouseEventKind::Down(MouseButton::Left), 1, 1);
        assert_eq!(app.thread.focus, Some(vec![0]));
    }

    #[test]
    fn modified_keys_are_not_typed_into_the_draft() {
        let mut app = thread_sample();
        press(&mut app, KeyCode::Enter);
        press(&mut app, KeyCode::Char('n'));
        press(&mut app, KeyCode::Char('r'));
        press_str(&mut app, "ab");
        let mode = app.mode;
        let before = format!("{:?}", (&app.posts, &app.thread));
        let ctrl = KeyModifiers::CONTROL;
        let alt = KeyModifiers::ALT;
        for (code, modifiers) in [
            (KeyCode::Char('w'), ctrl),
            (KeyCode::Char('u'), ctrl),
            (KeyCode::Char('x'), alt),
            (KeyCode::Char('q'), alt),
            (KeyCode::Char('a'), ctrl | alt),
            (KeyCode::Char('W'), ctrl | KeyModifiers::SHIFT),
            (KeyCode::Char('j'), KeyModifiers::SUPER),
            (KeyCode::Backspace, ctrl),
            (KeyCode::Backspace, alt),
            (KeyCode::Enter, ctrl),
            (KeyCode::Enter, alt),
            (KeyCode::Esc, alt),
        ] {
            app.on_key(KeyEvent::new(code, modifiers));
            let why = format!("{modifiers:?} {code:?}");
            assert_eq!((app.draft.as_str(), app.mode), ("ab", mode), "{why}");
            assert_eq!(format!("{:?}", (&app.posts, &app.thread)), before, "{why}");
            assert!(!app.should_quit, "{why}");
        }
        // Shift is how capitals and symbols arrive, so it is typed.
        for ch in ['A', '?', 'Ñ'] {
            app.on_key(KeyEvent::new(KeyCode::Char(ch), KeyModifiers::SHIFT));
        }
        assert_eq!(app.draft, "abA?Ñ");
        app.on_key(KeyEvent::new(KeyCode::Backspace, KeyModifiers::SHIFT));
        assert_eq!(app.draft, "abA?");
        app.on_key(KeyEvent::new(KeyCode::Char('c'), ctrl));
        assert!(app.should_quit, "Ctrl-C still quits");
        assert_eq!(app.draft, "abA?");

        // Search mode is unchanged: a Ctrl or Alt chord is still typed as its
        // letter there (a known limitation, see PLAN.md).
        let mut app = thread_sample();
        press(&mut app, KeyCode::Char('/'));
        app.on_key(KeyEvent::new(KeyCode::Char('w'), ctrl));
        app.on_key(KeyEvent::new(KeyCode::Char('x'), alt));
        assert_eq!((app.mode, app.query.as_str()), (Mode::Search, "wx"));
    }

    #[test]
    fn opening_asks_for_a_reveal_and_esc_restores_the_old_scroll_even_before_a_frame() {
        let mut app = thread_sample();
        press(&mut app, KeyCode::Enter);
        press_str(&mut app, "jjjn");
        app.thread.reveal = false;
        press(&mut app, KeyCode::Char('r'));
        assert_eq!(
            app.mode,
            Mode::Compose {
                scroll: 3,
                restore: 3
            }
        );
        assert!(app.thread.reveal, "the renderer keeps the header in view");
        // As if a frame had scrolled the shrunk viewport.
        app.mode = Mode::Compose {
            scroll: 7,
            restore: 3,
        };
        press(&mut app, KeyCode::Esc);
        assert_eq!(app.mode, Mode::Post { scroll: 3 });
        assert!(!app.thread.reveal, "no reveal left to move it");

        // A submit carries the composer's scroll on and reveals the reply.
        press(&mut app, KeyCode::Char('r'));
        app.mode = Mode::Compose {
            scroll: 7,
            restore: 3,
        };
        press_str(&mut app, "hi");
        press(&mut app, KeyCode::Enter);
        assert_eq!(app.mode, Mode::Post { scroll: 7 });
        assert!(app.thread.reveal);
    }

    // ---- Find in comments ----

    /// ```text
    /// alice  [0]        "Rollback plan?"
    /// │ bob  [0,0]      "no idea"
    /// │ │ carol [0,0,0]   "We did a ROLLBACK."
    /// │ │ │ dave [0,0,0,0]  "Spicy JALAPEÑO dip"
    /// │ erin [0,1]      "roll\n  back"
    /// frank [1]         "nothing to see"
    /// │ grace [1,0]     "rollback again, rollback"
    /// hank [2]          "the end"
    /// ```
    /// The post's body says "rollback secret" and no body names an author.
    fn find_sample() -> App {
        let c = |author, body| data::c(author, 1, 1, body);
        let mut post = post(0, 50, 1, "Thread");
        post.body = "The rollback secret".into();
        post.comments = vec![
            c("alice", "Rollback plan?").with(vec![
                c("bob", "no idea").with(vec![
                    c("carol", "We did a ROLLBACK.").with(vec![c("dave", "Spicy JALAPEÑO dip")]),
                ]),
                c("erin", "roll\n  back"),
            ]),
            c("frank", "nothing to see").with(vec![c("grace", "rollback again, rollback")]),
            c("hank", "the end"),
        ];
        let mut app = App::with_data(vec![group("Joined", true)], vec![post]);
        press(&mut app, KeyCode::Enter);
        app
    }

    /// The authors of the comments the find matches, in order.
    fn match_authors(app: &App) -> Vec<&'static str> {
        app.find_matches()
            .iter()
            .map(|path| at(app, path).author)
            .collect()
    }

    /// Focuses the comment by `author` with `n`, as nothing else is set.
    fn focus_on(app: &mut App, author: &str) {
        unfocus(app);
        for _ in 0..20 {
            press(app, KeyCode::Char('n'));
            if focused(app) == Some(author) {
                return;
            }
        }
        panic!("no visible comment by {author}");
    }

    fn find_bar_text(app: &App) -> &str {
        assert!(matches!(app.mode, Mode::Find { .. }), "{:?}", app.mode);
        &app.find.as_ref().expect("the bar has a find").text
    }

    #[test]
    fn slash_opens_the_find_bar_with_and_without_focus() {
        let mut app = find_sample();
        press(&mut app, KeyCode::Char('j'));
        press(&mut app, KeyCode::Char('/'));
        assert_eq!(
            app.mode,
            Mode::Find {
                scroll: 1,
                restore: 1
            }
        );
        assert_eq!(find_bar_text(&app), "");
        assert_eq!(app.thread.focus, None);
        assert!(
            app.thread.reveal,
            "it shrinks the viewport, like the composer"
        );
        assert!(app.find_matches().is_empty());
        press(&mut app, KeyCode::Esc);
        assert_eq!((app.mode, &app.find), (Mode::Post { scroll: 1 }, &None));

        focus_on(&mut app, "bob");
        press(&mut app, KeyCode::Char('/'));
        assert_eq!(find_bar_text(&app), "");
        assert_eq!(focused(&app), Some("bob"), "the focus stays");
        assert_eq!(app.find.as_ref().unwrap().before.focus, Some(vec![0, 0]));
    }

    #[test]
    fn slash_is_still_search_in_the_feed_and_typed_in_the_composer() {
        let mut app = find_sample();
        press(&mut app, KeyCode::Char('q'));
        press(&mut app, KeyCode::Char('/'));
        assert_eq!((app.mode, &app.find), (Mode::Search, &None));
        press_str(&mut app, "a/b");
        assert_eq!(app.query, "a/b");
        press(&mut app, KeyCode::Esc);

        press(&mut app, KeyCode::Enter);
        press(&mut app, KeyCode::Char('r'));
        press_str(&mut app, "/x/");
        assert_eq!(app.draft, "/x/");
        assert!(matches!(app.mode, Mode::Compose { .. }));
        assert_eq!(app.find, None);
    }

    #[test]
    fn every_printable_key_is_typed_into_the_find_bar() {
        let mut app = find_sample();
        focus_on(&mut app, "alice");
        press(&mut app, KeyCode::Char('/'));
        let typed = "npqjkr?/ 19azscvhJgG[]";
        press_str(&mut app, typed);
        assert_eq!(find_bar_text(&app), typed);
        assert!(!app.should_quit);
        assert_eq!((app.help, app.status, app.match_toast), (None, None, None));
        assert_eq!(app.posts[0].vote, Vote::None);
        assert_eq!(app.posts[0].comments[0].vote, Vote::None);
        assert!(!app.posts[0].saved);
        assert_eq!(focused(&app), Some("alice"), "no match: the start focus");

        // Backspace deletes one char, `ñ` included.
        press_str(&mut app, "ñ");
        press(&mut app, KeyCode::Backspace);
        assert_eq!(find_bar_text(&app), typed);

        // Ctrl and Alt chords do nothing, Shift is how capitals arrive.
        let before = app.find.clone();
        for (ch, modifiers) in [
            ('w', KeyModifiers::CONTROL),
            ('u', KeyModifiers::CONTROL),
            ('x', KeyModifiers::ALT),
            ('n', KeyModifiers::ALT),
        ] {
            app.on_key(KeyEvent::new(KeyCode::Char(ch), modifiers));
        }
        app.on_key(KeyEvent::new(KeyCode::Backspace, KeyModifiers::CONTROL));
        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::ALT));
        app.on_key(KeyEvent::new(KeyCode::Esc, KeyModifiers::ALT));
        assert_eq!(app.find, before);
        assert!(matches!(app.mode, Mode::Find { .. }));
        app.on_key(KeyEvent::new(KeyCode::Char('Q'), KeyModifiers::SHIFT));
        assert!(find_bar_text(&app).ends_with('Q'));

        // At most 100 chars, with room again after a Backspace.
        press(&mut app, KeyCode::Esc);
        press(&mut app, KeyCode::Char('/'));
        press_str(&mut app, &"é".repeat(120));
        assert_eq!(find_bar_text(&app).chars().count(), MAX_FIND_CHARS);
        press(&mut app, KeyCode::Backspace);
        press_str(&mut app, "xy");
        assert_eq!(find_bar_text(&app).chars().count(), MAX_FIND_CHARS);
        assert!(find_bar_text(&app).ends_with("éx"));

        // Tab and the arrows do nothing.
        let before = (app.find.clone(), app.mode, app.thread.clone());
        for code in [KeyCode::Tab, KeyCode::Up, KeyCode::Down, KeyCode::Left] {
            press(&mut app, code);
        }
        assert_eq!((app.find.clone(), app.mode, app.thread.clone()), before);

        ctrl_c(&mut app);
        assert!(app.should_quit, "Ctrl-C quits from the find bar");
    }

    #[test]
    fn the_find_matches_bodies_like_free_text_search() {
        let mut app = find_sample();
        let mut find = |text: &str| {
            press(&mut app, KeyCode::Char('/'));
            press_str(&mut app, text);
            let authors = match_authors(&app);
            press(&mut app, KeyCode::Esc);
            authors
        };
        assert_eq!(find("rollback"), ["alice", "carol", "grace"]);
        assert_eq!(find("ROLLBACK"), ["alice", "carol", "grace"], "case");
        assert_eq!(find("rOlLbAcK."), ["carol"]);
        assert_eq!(find("roll back"), ["erin"], "a newline and spaces");
        assert_eq!(find("roll   back"), ["erin"], "a run in the text too");
        assert_eq!(find("jalapeño"), ["dave"], "non-ASCII");
        assert_eq!(find("JALAPEÑO DIP"), ["dave"]);
        assert_eq!(find("  rollback  "), ["alice", "carol", "grace"], "trimmed");
        assert_eq!(find("\"rollback\""), Vec::<&str>::new(), "no quotes");
        assert_eq!(find("u/grace"), Vec::<&str>::new(), "no filters");
        assert_eq!(find("grace"), Vec::<&str>::new(), "only an author");
        assert_eq!(find("secret"), Vec::<&str>::new(), "only the post body");
        assert_eq!(find("Thread"), Vec::<&str>::new(), "only the title");
        assert_eq!(find(""), Vec::<&str>::new(), "empty");
        assert_eq!(find("   "), Vec::<&str>::new(), "blank");

        // `İ` lowercases into two chars, and still matches itself.
        let comments = vec![data::c("x", 1, 1, "GİT push"), data::c("y", 1, 1, "git")];
        assert_eq!(find_matches(&comments, &Query::phrase("gİt")), [vec![0]]);
        assert_eq!(find_matches(&comments, &Query::phrase("git")), [vec![1]]);

        // Every comment counts: under a collapsed ancestor, and yours.
        let mut app = find_sample();
        focus_on(&mut app, "alice");
        press(&mut app, KeyCode::Enter);
        press(&mut app, KeyCode::Char('r'));
        press_str(&mut app, "my rollback");
        press(&mut app, KeyCode::Enter);
        focus_on(&mut app, "alice");
        press(&mut app, KeyCode::Enter);
        assert_eq!(visible_authors(&app), ["alice", "frank", "grace", "hank"]);
        press(&mut app, KeyCode::Char('/'));
        press_str(&mut app, "rollback");
        assert_eq!(match_authors(&app), ["alice", "you", "carol", "grace"]);
    }

    #[test]
    fn typing_focuses_the_first_match_at_or_after_the_start_and_wraps() {
        let cases = [
            (None, "alice"),
            (Some("alice"), "alice"),
            (Some("bob"), "carol"),
            (Some("carol"), "carol"),
            (Some("dave"), "grace"),
            (Some("erin"), "grace"),
            (Some("grace"), "grace"),
            (Some("hank"), "alice"),
        ];
        for (start, expected) in cases {
            let mut app = find_sample();
            if let Some(start) = start {
                focus_on(&mut app, start);
            }
            press(&mut app, KeyCode::Char('/'));
            press_str(&mut app, "rollback");
            assert_eq!(focused(&app), Some(expected), "from {start:?}");
            assert!(app.thread.reveal, "from {start:?}");
        }

        // Every change looks again from the start, not from the last match.
        let mut app = find_sample();
        focus_on(&mut app, "bob");
        press(&mut app, KeyCode::Char('/'));
        press_str(&mut app, "roll");
        assert_eq!(focused(&app), Some("carol"));
        press_str(&mut app, " b");
        assert_eq!(focused(&app), Some("erin"), "only erin has \"roll b\"");
        press(&mut app, KeyCode::Backspace);
        assert_eq!(focused(&app), Some("carol"), "\"roll \" is trimmed");
        press(&mut app, KeyCode::Backspace);
        assert_eq!(focused(&app), Some("carol"));

        // No match: back to the focus from when the bar opened.
        press_str(&mut app, "zzz");
        assert_eq!(focused(&app), Some("bob"));
        press(&mut app, KeyCode::Backspace);
        press(&mut app, KeyCode::Backspace);
        press(&mut app, KeyCode::Backspace);
        assert_eq!(focused(&app), Some("carol"));
        while !find_bar_text(&app).is_empty() {
            press(&mut app, KeyCode::Backspace);
        }
        assert_eq!(focused(&app), Some("bob"), "empty text matches nothing");

        let mut app = find_sample();
        press(&mut app, KeyCode::Char('/'));
        press_str(&mut app, "dave");
        assert_eq!(app.thread.focus, None, "nothing was focused");
        press(&mut app, KeyCode::Enter);
        assert_eq!((app.thread.focus.clone(), app.find.clone()), (None, None));
    }

    #[test]
    fn a_match_under_collapsed_comments_expands_exactly_its_ancestors() {
        let mut app = find_sample();
        // alice (grandparent's parent), carol (parent), dave (the match),
        // erin (alice's other reply) and frank (another branch). bob, the
        // grandparent, stays expanded.
        let collapsed: HashSet<CommentPath> = [
            vec![0],
            vec![0, 0, 0],
            vec![0, 0, 0, 0],
            vec![0, 1],
            vec![1],
        ]
        .into();
        app.thread.collapsed = collapsed.clone();
        assert_eq!(visible_authors(&app), ["alice", "frank", "hank"]);
        press(&mut app, KeyCode::Char('/'));
        press_str(&mut app, "jalapeño");
        assert_eq!(app.thread.focus, Some(vec![0, 0, 0, 0]));
        assert!(app.thread.reveal);
        let left: HashSet<CommentPath> = [vec![0, 1], vec![1]].into();
        assert_eq!(app.thread.collapsed, left);
        assert_eq!(
            visible_authors(&app),
            ["alice", "bob", "carol", "dave", "erin", "frank", "hank"]
        );

        // Esc puts every one of them back.
        press(&mut app, KeyCode::Esc);
        assert_eq!(app.thread.collapsed, collapsed);
        assert_eq!(app.thread.focus, None);

        // Typing is tentative: `a` matches alice and expands her, but
        // `again` matches only grace, so only frank stays expanded.
        press(&mut app, KeyCode::Char('/'));
        press_str(&mut app, "a");
        assert_eq!(focused(&app), Some("alice"));
        assert!(!app.thread.collapsed.contains(&vec![0]));
        press_str(&mut app, "gain");
        assert_eq!(focused(&app), Some("grace"));
        let left: HashSet<CommentPath> =
            [vec![0], vec![0, 0, 0], vec![0, 0, 0, 0], vec![0, 1]].into();
        assert_eq!(app.thread.collapsed, left, "only frank expanded");
        press(&mut app, KeyCode::Esc);

        // `p` with a find active: grace under frank, alice left collapsed.
        find_and_keep(&mut app, "rollback");
        assert_eq!(focused(&app), Some("alice"));
        app.thread.collapsed = [vec![0], vec![1]].into();
        press(&mut app, KeyCode::Char('p'));
        assert_eq!(focused(&app), Some("grace"));
        assert_eq!(app.thread.collapsed, [vec![0]].into());
    }

    #[test]
    fn esc_restores_the_focus_the_collapsed_set_and_the_scroll_exactly() {
        let mut app = find_sample();
        press_str(&mut app, "jj");
        focus_on(&mut app, "bob");
        app.thread.collapsed = [vec![0, 0, 0], vec![1]].into();
        app.thread.reveal = false;
        let thread = app.thread.clone();
        press(&mut app, KeyCode::Char('/'));
        press_str(&mut app, "rollback");
        assert_eq!(focused(&app), Some("carol"));
        press_str(&mut app, " again");
        assert_eq!(focused(&app), Some("grace"));
        assert_eq!(
            app.thread.collapsed,
            [vec![0, 0, 0]].into(),
            "only frank expanded: carol was only on the way"
        );
        // As if a frame had scrolled the shrunk viewport to the match.
        app.mode = Mode::Find {
            scroll: 9,
            restore: 2,
        };
        press(&mut app, KeyCode::Esc);
        assert_eq!(app.mode, Mode::Post { scroll: 2 });
        assert_eq!(app.thread, thread, "focus, collapsed, and no reveal");
        assert_eq!(app.find, None);
        assert_eq!(app.status, None);

        // The same straight after opening, before any frame.
        press(&mut app, KeyCode::Char('/'));
        press(&mut app, KeyCode::Esc);
        assert_eq!((app.mode, &app.thread), (Mode::Post { scroll: 2 }, &thread));
    }

    #[test]
    fn enter_keeps_the_find_on_a_match_and_drops_it_otherwise() {
        let mut app = find_sample();
        press(&mut app, KeyCode::Char('/'));
        press_str(&mut app, "rollback");
        app.mode = Mode::Find {
            scroll: 7,
            restore: 3,
        };
        press(&mut app, KeyCode::Enter);
        assert_eq!(app.mode, Mode::Post { scroll: 7 }, "the scroll carries on");
        let find = app.find.as_ref().expect("the find is active");
        assert_eq!(find.text, "rollback");
        assert_eq!(find.before, Thread::default(), "nothing kept for Esc");
        assert_eq!(focused(&app), Some("alice"));
        assert_eq!(app.match_number(), (1, 3));

        // No match: no find, and the focus where typing left it.
        let mut app = find_sample();
        focus_on(&mut app, "erin");
        press(&mut app, KeyCode::Char('/'));
        press_str(&mut app, "rollbackzzz");
        press(&mut app, KeyCode::Enter);
        assert_eq!(app.find, None);
        assert_eq!(focused(&app), Some("erin"));
        assert!(matches!(app.mode, Mode::Post { .. }));

        // Empty text: the same.
        press(&mut app, KeyCode::Char('/'));
        press(&mut app, KeyCode::Enter);
        assert_eq!(app.find, None);
        press_str(&mut app, "n");
        assert_eq!(focused(&app), Some("frank"), "n is back to comments");
    }

    /// Opens the find bar, types `text` and keeps it.
    fn find_and_keep(app: &mut App, text: &str) {
        press(app, KeyCode::Char('/'));
        press_str(app, text);
        press(app, KeyCode::Enter);
        assert!(app.find.is_some(), "{text:?} should match");
    }

    #[test]
    fn n_and_p_go_to_the_matches_wrapping_with_a_toast() {
        let mut app = find_sample();
        find_and_keep(&mut app, "rollback");
        let mut steps = Vec::new();
        for key in "nnnpppp".chars() {
            app.thread.reveal = false;
            press(&mut app, KeyCode::Char(key));
            assert!(app.thread.reveal, "{key}");
            steps.push((focused(&app).unwrap(), app.match_toast.unwrap()));
        }
        assert_eq!(
            steps,
            [
                ("carol", (2, 3)),
                ("grace", (3, 3)),
                ("alice", (1, 3)),
                ("grace", (3, 3)),
                ("carol", (2, 3)),
                ("alice", (1, 3)),
                ("grace", (3, 3)),
            ]
        );
        press(&mut app, KeyCode::Char('j'));
        assert_eq!(app.match_toast, None, "the next key clears the toast");

        // Collapsing the focused match is allowed, and n/p expand again.
        press(&mut app, KeyCode::Char('n'));
        assert_eq!(focused(&app), Some("alice"));
        press(&mut app, KeyCode::Enter);
        assert_eq!(app.thread.collapsed, [vec![0]].into());
        press(&mut app, KeyCode::Char('n'));
        assert_eq!(focused(&app), Some("carol"));
        assert_eq!(app.thread.collapsed, HashSet::new());
        press(&mut app, KeyCode::Char('p'));
        press(&mut app, KeyCode::Enter);
        press(&mut app, KeyCode::Char('p'));
        assert_eq!(focused(&app), Some("grace"), "wrapped back");
        press(&mut app, KeyCode::Char('n'));
        assert_eq!(focused(&app), Some("alice"));
        assert_eq!(app.thread.collapsed, HashSet::new(), "a match itself");

        // From a comment that isn't a match (a click can focus one).
        app.thread.focus = Some(vec![0, 1]);
        press(&mut app, KeyCode::Char('n'));
        assert_eq!(
            (focused(&app), app.match_toast),
            (Some("grace"), Some((3, 3)))
        );
        app.thread.focus = Some(vec![0, 1]);
        press(&mut app, KeyCode::Char('p'));
        assert_eq!(
            (focused(&app), app.match_toast),
            (Some("carol"), Some((2, 3)))
        );

        // One match: n and p stay on it, and still say so.
        let mut app = find_sample();
        find_and_keep(&mut app, "dip");
        for key in ['n', 'p'] {
            press(&mut app, KeyCode::Char(key));
            assert_eq!(
                (focused(&app), app.match_toast),
                (Some("dave"), Some((1, 1)))
            );
        }
    }

    #[test]
    fn other_keys_work_as_usual_with_a_find_active() {
        let mut app = find_sample();
        find_and_keep(&mut app, "rollback");
        press(&mut app, KeyCode::Char('a'));
        assert_eq!(app.posts[0].comments[0].vote, Vote::Up, "a votes alice");
        press(&mut app, KeyCode::Char('z'));
        assert_eq!(app.posts[0].comments[0].vote, Vote::Down);
        // `s` saves the focused match, alice, not the post.
        press(&mut app, KeyCode::Char('s'));
        assert_eq!(app.status, Some("Comment saved"));
        assert!(app.posts[0].comments[0].saved && !app.posts[0].saved);
        press(&mut app, KeyCode::Char('c'));
        assert_eq!(app.status, Some("Link copied to clipboard!"));
        press_str(&mut app, "jjG");
        assert_eq!(app.mode, Mode::Post { scroll: u16::MAX });
        press(&mut app, KeyCode::Char('g'));
        press(&mut app, KeyCode::Char('?'));
        assert!(app.help.is_some());
        press(&mut app, KeyCode::Char('?'));
        press(&mut app, KeyCode::Enter);
        assert_eq!(app.thread.collapsed, [vec![0]].into(), "Enter collapses");
        press(&mut app, KeyCode::Enter);
        press(&mut app, KeyCode::Char('r'));
        press(&mut app, KeyCode::Esc);
        assert_eq!(app.mode, Mode::Post { scroll: 0 });
        assert_eq!(focused(&app), Some("alice"));
        assert_eq!(app.find.as_ref().unwrap().text, "rollback", "still active");
    }

    #[test]
    fn slash_reopens_the_bar_with_the_same_text() {
        let mut app = find_sample();
        find_and_keep(&mut app, "rollback");
        press(&mut app, KeyCode::Char('n'));
        press(&mut app, KeyCode::Char('/'));
        assert_eq!(find_bar_text(&app), "rollback");
        assert_eq!(focused(&app), Some("carol"), "reopening moves nothing");
        assert_eq!(app.match_number(), (2, 3));
        // Typing looks from where it was reopened.
        press_str(&mut app, " ");
        assert_eq!(focused(&app), Some("carol"), "trimmed: the same phrase");
        press(&mut app, KeyCode::Backspace);
        press(&mut app, KeyCode::Backspace);
        assert_eq!(focused(&app), Some("carol"));
        press_str(&mut app, "k again");
        assert_eq!(focused(&app), Some("grace"));
        // Esc cancels the reopened bar too: no find, carol focused.
        press(&mut app, KeyCode::Esc);
        assert_eq!((focused(&app), &app.find), (Some("carol"), &None));
    }

    #[test]
    fn esc_clears_the_find_then_unfocuses_then_goes_back() {
        let mut app = find_sample();
        find_and_keep(&mut app, "rollback");
        press(&mut app, KeyCode::Char('n'));
        press(&mut app, KeyCode::Esc);
        assert_eq!(app.find, None);
        assert_eq!(focused(&app), Some("carol"), "the focus stays");
        assert!(matches!(app.mode, Mode::Post { .. }));
        press(&mut app, KeyCode::Char('n'));
        assert_eq!(focused(&app), Some("dave"), "n is back to comments");
        assert_eq!(app.match_toast, None);
        press(&mut app, KeyCode::Esc);
        assert_eq!(app.thread.focus, None);
        assert!(matches!(app.mode, Mode::Post { .. }));
        press(&mut app, KeyCode::Esc);
        assert_eq!(app.mode, Mode::Feed);
    }

    #[test]
    fn a_submitted_comment_that_matches_renumbers_the_later_matches() {
        let mut app = find_sample();
        find_and_keep(&mut app, "rollback");
        assert_eq!(app.match_number(), (1, 3));
        // A reply to alice lands before carol and grace.
        post_comment(&mut app, "Rollback done");
        assert_eq!(app.thread.focus, Some(vec![0, 0]));
        assert_eq!(app.match_number(), (2, 4));
        assert_eq!(match_authors(&app), ["alice", "you", "carol", "grace"]);
        press(&mut app, KeyCode::Char('n'));
        assert_eq!(
            (focused(&app), app.match_toast),
            (Some("carol"), Some((3, 4)))
        );
        assert_eq!(app.thread.focus, Some(vec![0, 1, 0]), "carol moved down");
        press(&mut app, KeyCode::Char('n'));
        assert_eq!(app.match_toast, Some((4, 4)));

        // A reply that doesn't match changes no number.
        post_comment(&mut app, "agreed");
        assert_eq!(app.match_number(), (0, 4));
        press(&mut app, KeyCode::Char('n'));
        assert_eq!(app.match_toast, Some((1, 4)), "wrapped from the last");

        // With grace the current match, a click on alice's Reply (the mouse
        // works, and the find stays) inserts a match before it.
        let mut app = find_sample();
        find_and_keep(&mut app, "rollback");
        press(&mut app, KeyCode::Char('p'));
        assert_eq!(app.match_toast, Some((3, 3)));
        app.hits = Some(Hits {
            regions: vec![(Rect::new(0, 0, 5, 1), Target::Reply(vec![0]))],
            max_scroll: 0,
        });
        mouse(&mut app, MouseEventKind::Down(MouseButton::Left), 0, 0);
        assert!(matches!(app.mode, Mode::Compose { .. }));
        assert_eq!(focused(&app), Some("alice"));
        press_str(&mut app, "one more rollback");
        press(&mut app, KeyCode::Enter);
        assert!(app.find.is_some(), "still active");
        assert_eq!(app.match_number(), (2, 4));
        press(&mut app, KeyCode::Char('n'));
        press(&mut app, KeyCode::Char('n'));
        assert_eq!(
            (focused(&app), app.match_toast),
            (Some("grace"), Some((4, 4)))
        );
    }

    #[test]
    fn going_back_to_the_feed_clears_the_find() {
        for leave in [KeyCode::Char('q'), KeyCode::Backspace] {
            let mut app = find_sample();
            find_and_keep(&mut app, "rollback");
            press(&mut app, leave);
            assert_eq!((app.mode, &app.find), (Mode::Feed, &None), "{leave:?}");
            press(&mut app, KeyCode::Enter);
            assert_eq!(app.find, None);
            assert_eq!(app.thread, Thread::default());
            press(&mut app, KeyCode::Char('n'));
            assert_eq!(app.match_toast, None, "n is back to comments");
        }
        // Opening a post clears it too, however it was left.
        let mut app = find_sample();
        find_and_keep(&mut app, "rollback");
        app.mode = Mode::Feed;
        press(&mut app, KeyCode::Enter);
        assert_eq!(app.find, None);
    }

    #[test]
    fn the_mouse_is_ignored_in_the_find_bar_and_works_with_a_find_active() {
        let mut app = find_sample();
        app.hits = Some(Hits {
            regions: vec![(Rect::new(0, 0, 10, 1), Target::Comment(vec![2]))],
            max_scroll: 10,
        });
        let click = MouseEvent {
            kind: MouseEventKind::Down(MouseButton::Left),
            column: 0,
            row: 0,
            modifiers: KeyModifiers::NONE,
        };
        press(&mut app, KeyCode::Char('/'));
        press_str(&mut app, "rollback");
        for kind in [
            MouseEventKind::Down(MouseButton::Left),
            MouseEventKind::ScrollDown,
            MouseEventKind::ScrollUp,
        ] {
            let event = MouseEvent { kind, ..click };
            assert!(!app.handles_mouse(&event), "{kind:?}");
            let before = (app.mode, app.thread.clone(), app.find.clone());
            app.on_mouse(event);
            assert_eq!((app.mode, app.thread.clone(), app.find.clone()), before);
        }
        press(&mut app, KeyCode::Enter);
        assert!(app.handles_mouse(&click));
        app.on_mouse(click);
        assert_eq!(focused(&app), Some("hank"), "a click focuses");
        assert_eq!(app.find.as_ref().unwrap().text, "rollback", "still active");
        mouse(&mut app, MouseEventKind::ScrollDown, 0, 0);
        assert_eq!(app.mode, Mode::Post { scroll: 3 });
        press(&mut app, KeyCode::Char('n'));
        assert_eq!(
            (focused(&app), app.match_toast),
            (Some("alice"), Some((1, 3)))
        );
    }

    #[test]
    fn typing_never_leaves_a_passed_match_expanded() {
        // The case from review: `s` finds dave under alice, `see` only frank.
        let mut app = find_sample();
        app.thread.collapsed = [vec![0]].into();
        press(&mut app, KeyCode::Char('/'));
        press_str(&mut app, "s");
        assert_eq!(focused(&app), Some("dave"));
        assert_eq!(app.thread.collapsed, HashSet::new(), "alice expanded");
        press_str(&mut app, "ee");
        assert_eq!(focused(&app), Some("frank"));
        assert_eq!(app.thread.collapsed, [vec![0]].into(), "alice again");
        press(&mut app, KeyCode::Enter);
        assert!(app.find.is_some());
        assert_eq!(focused(&app), Some("frank"));
        assert_eq!(app.thread.collapsed, [vec![0]].into(), "Enter keeps it");
        assert_eq!(visible_authors(&app), ["alice", "frank", "grace", "hank"]);

        // No match: the focus and the collapsed set from before `/`.
        let mut app = find_sample();
        focus_on(&mut app, "hank");
        let collapsed: HashSet<CommentPath> = [vec![0], vec![0, 0, 0], vec![1]].into();
        app.thread.collapsed = collapsed.clone();
        press(&mut app, KeyCode::Char('/'));
        press_str(&mut app, "jalapeño");
        assert_eq!(focused(&app), Some("dave"), "wrapped from hank");
        assert_eq!(app.thread.collapsed, [vec![1]].into());
        press_str(&mut app, " sauce");
        assert_eq!(focused(&app), Some("hank"));
        assert_eq!(app.thread.collapsed, collapsed);
        assert!(app.thread.reveal, "the focus moved back");
        press(&mut app, KeyCode::Enter);
        assert_eq!(app.find, None);
        assert_eq!(
            (focused(&app), &app.thread.collapsed),
            (Some("hank"), &collapsed)
        );

        // Backspace back onto a match shows it again, from the same start.
        let mut app = find_sample();
        app.thread.collapsed = collapsed.clone();
        press(&mut app, KeyCode::Char('/'));
        press_str(&mut app, "dipx");
        assert_eq!(
            (app.thread.focus.clone(), &app.thread.collapsed),
            (None, &collapsed)
        );
        press(&mut app, KeyCode::Backspace);
        assert_eq!(focused(&app), Some("dave"));
        assert_eq!(app.thread.collapsed, [vec![1]].into());
    }

    // ---- Read posts ----

    /// The titles of the read posts, in seed order.
    fn read_titles(app: &App) -> Vec<&str> {
        app.posts
            .iter()
            .filter(|p| p.read)
            .map(|p| &*p.title)
            .collect()
    }

    fn click_target(app: &mut App, target: Target) {
        app.hits = Some(Hits {
            regions: vec![(Rect::new(0, 0, 100, 100), target)],
            max_scroll: 0,
        });
        mouse(app, MouseEventKind::Down(MouseButton::Left), 1, 1);
    }

    #[test]
    fn every_post_starts_unread() {
        assert!(App::new().posts.iter().all(|p| !p.read));
        assert!(read_titles(&sample()).is_empty());
    }

    #[test]
    fn opening_a_post_marks_it_read_and_nothing_else_does() {
        let mut app = sample();
        assert_eq!(titles(&app), ["mid", "old huge", "fresh small"]);
        // Selecting, voting, saving, sharing, scrolling past, the wheel and
        // the view toggle.
        press_str(&mut app, "jazasckjjgGv");
        press(&mut app, KeyCode::PageDown);
        press(&mut app, KeyCode::PageUp);
        mouse(&mut app, MouseEventKind::ScrollDown, 0, 0);
        click_target(&mut app, Target::Vote(1, Vote::Up));
        click_target(&mut app, Target::Save(2));
        assert_eq!(read_titles(&app), Vec::<&str>::new());
        // Hiding, and unhiding in Hidden.
        press_str(&mut app, "gh");
        assert_eq!(titles(&app), ["old huge", "fresh small"]);
        go_to(&mut app, Feed::Hidden);
        press(&mut app, KeyCode::Char('h'));
        assert_eq!(read_titles(&app), Vec::<&str>::new());

        let mut app = sample();
        press(&mut app, KeyCode::Char('j'));
        press(&mut app, KeyCode::Enter);
        assert_eq!(read_titles(&app), ["old huge"]);
        press_str(&mut app, "jnpaszc");
        press(&mut app, KeyCode::Esc);
        assert_eq!(
            read_titles(&app),
            ["old huge"],
            "going back changes nothing"
        );
        press(&mut app, KeyCode::Enter);
        press(&mut app, KeyCode::Char('q'));
        assert_eq!(
            read_titles(&app),
            ["old huge"],
            "opening again keeps it read"
        );

        // In the Compact view, with a kept search, on another feed.
        press(&mut app, KeyCode::Char('v'));
        press(&mut app, KeyCode::Char('/'));
        press_str(&mut app, "mid");
        press(&mut app, KeyCode::Enter);
        press(&mut app, KeyCode::Enter);
        assert_eq!(read_titles(&app), ["old huge", "mid"]);
        press(&mut app, KeyCode::Esc);
        press(&mut app, KeyCode::Esc);
        go_to(&mut app, Feed::Group(1));
        press(&mut app, KeyCode::Enter);
        assert_eq!(read_titles(&app), ["old huge", "other group", "mid"]);
    }

    #[test]
    fn clicking_a_card_or_row_marks_it_read() {
        for density in [Density::Card, Density::Compact] {
            let mut app = sample();
            app.density = density;
            click_target(&mut app, Target::Card(2));
            assert_eq!(app.mode, Mode::Post { scroll: 0 });
            assert_eq!(read_titles(&app), ["fresh small"], "{density:?}");
            // A stale region opens nothing and marks nothing.
            press(&mut app, KeyCode::Esc);
            click_target(&mut app, Target::Card(7));
            assert_eq!(read_titles(&app), ["fresh small"], "{density:?}");
        }
    }

    #[test]
    fn m_toggles_read_in_the_feed_and_the_post_view() {
        let mut app = sample();
        press(&mut app, KeyCode::Char('m'));
        assert_eq!(app.status, Some("Marked read"));
        assert_eq!(read_titles(&app), ["mid"]);
        assert_eq!(app.mode, Mode::Feed, "m doesn't open the post");
        press(&mut app, KeyCode::Char('m'));
        assert_eq!(app.status, Some("Marked unread"));
        assert_eq!(read_titles(&app), Vec::<&str>::new());

        // Open, mark unread, go back: it stays unread.
        press(&mut app, KeyCode::Char('j'));
        press(&mut app, KeyCode::Enter);
        press(&mut app, KeyCode::Char('j'));
        press(&mut app, KeyCode::Char('m'));
        assert_eq!(app.status, Some("Marked unread"));
        assert_eq!(app.mode, Mode::Post { scroll: 1 }, "the scroll stays");
        assert_eq!(read_titles(&app), Vec::<&str>::new());
        press(&mut app, KeyCode::Esc);
        assert_eq!(app.mode, Mode::Feed);
        assert_eq!(read_titles(&app), Vec::<&str>::new(), "Esc doesn't mark it");
        // And back again with `m`, `q` and Backspace.
        for back in [KeyCode::Char('q'), KeyCode::Backspace] {
            press(&mut app, KeyCode::Enter);
            press(&mut app, KeyCode::Char('m'));
            press(&mut app, back);
            assert_eq!(app.mode, Mode::Feed);
            assert_eq!(read_titles(&app), Vec::<&str>::new(), "{back:?}");
        }
        assert!(!app.should_quit);

        // With a comment focused, `m` still acts on the post.
        let mut app = thread_sample();
        press(&mut app, KeyCode::Enter);
        press_str(&mut app, "nn");
        assert_eq!(focused(&app), Some("b"));
        press(&mut app, KeyCode::Char('m'));
        assert_eq!(app.status, Some("Marked unread"));
        assert_eq!(focused(&app), Some("b"));
        press(&mut app, KeyCode::Char('m'));
        assert_eq!(app.status, Some("Marked read"));
        assert!(app.posts[0].read);
    }

    #[test]
    fn m_does_nothing_in_an_empty_feed() {
        let mut app = sample();
        go_to(&mut app, Feed::Saved);
        assert!(app.view.is_empty());
        press(&mut app, KeyCode::Char('m'));
        assert_eq!(app.status, None);
        assert_eq!(read_titles(&app), Vec::<&str>::new());
    }

    #[test]
    fn m_is_typed_in_search_the_composer_and_the_find_bar_and_swallowed_by_the_help() {
        let mut app = sample();
        press(&mut app, KeyCode::Char('/'));
        press_str(&mut app, "m");
        assert_eq!((app.mode, app.query.as_str()), (Mode::Search, "m"));
        assert_eq!((app.status, read_titles(&app)), (None, vec![]));
        assert_eq!(titles(&app), ["mid", "fresh small"], "a live search for m");

        let mut app = thread_sample();
        press(&mut app, KeyCode::Enter);
        press(&mut app, KeyCode::Char('m'));
        assert!(!app.posts[0].read);
        press_str(&mut app, "rmm");
        assert!(matches!(app.mode, Mode::Compose { .. }));
        assert_eq!(app.draft, "mm");
        assert_eq!((app.status, app.posts[0].read), (None, false));
        press(&mut app, KeyCode::Esc);
        press_str(&mut app, "/mm");
        assert!(matches!(app.mode, Mode::Find { .. }));
        assert_eq!(app.find.as_ref().map(|find| find.text.as_str()), Some("mm"));
        assert_eq!((app.status, app.posts[0].read), (None, false));

        let mut app = sample();
        press_str(&mut app, "?m");
        assert_eq!((app.status, read_titles(&app)), (None, vec![]));
        assert!(app.help.is_some());
        press(&mut app, KeyCode::Char('q'));
        press(&mut app, KeyCode::Enter);
        press_str(&mut app, "?m");
        assert_eq!(app.mode, Mode::Post { scroll: 0 });
        assert_eq!((app.status, read_titles(&app)), (None, vec!["mid"]));
    }

    /// Four posts, the first two read: "read one", "read two", "fresh",
    /// "eng new", the last in group 1.
    fn read_sample() -> App {
        let mut posts = vec![
            post(0, 400, 1, "read one"),
            post(0, 300, 1, "read two"),
            post(0, 200, 1, "fresh"),
            post(1, 100, 1, "eng new"),
        ];
        posts[0].read = true;
        posts[1].read = true;
        App::with_data(vec![group("Food", true), group("Engineering", true)], posts)
    }

    fn read_searched(query: &str) -> Vec<String> {
        let mut app = read_sample();
        press(&mut app, KeyCode::Char('/'));
        press_str(&mut app, query);
        titles(&app).into_iter().map(str::to_owned).collect()
    }

    #[test]
    fn is_filters_keep_read_or_unread_posts() {
        let all = ["read one", "read two", "fresh", "eng new"];
        assert_eq!(read_searched("is:read"), ["read one", "read two"]);
        assert_eq!(read_searched("is:unread"), ["fresh", "eng new"]);
        assert_eq!(read_searched("IS:Unread"), ["fresh", "eng new"]);
        assert_eq!(read_searched(r#"is:"read""#), ["read one", "read two"]);
        assert_eq!(read_searched(r#"Is:"UNREAD"#), ["fresh", "eng new"]);
        assert_eq!(read_searched("is:"), all, "an empty value is ignored");
        assert_eq!(read_searched(r#"is:"""#), all);
        assert_eq!(read_searched(r#"is:" ""#), all);
        for value in ["is:foo", "is:saved", "is:re", "is:reads", r#"is:" read""#] {
            assert!(read_searched(value).is_empty(), "{value}");
        }
        assert_eq!(read_searched("is:read is:unread"), all, "ORed");
        assert_eq!(read_searched("is:unread is:foo"), ["fresh", "eng new"]);
        assert_eq!(read_searched("is:unread w/eng"), ["eng new"], "ANDed");
        assert_eq!(read_searched("is:read w/eng"), Vec::<&str>::new());
        assert_eq!(read_searched("is:read two"), ["read two"]);
        // Quoted, it is a phrase: no post says "is:read".
        assert!(read_searched(r#""is:read""#).is_empty());

        let q = Query::parse(r#"IS:Read is:"unread" is: is:"" "is:x" two"#);
        assert_eq!(q.states, ["read", "unread"]);
        assert_eq!(q.text, ["is:x", "two"]);
        assert!(
            !Query::parse("is:foo").is_empty(),
            "a filter, if one that matches nothing"
        );
        assert!(Query::parse(r#"is: is:"""#).is_empty());
        // Filter values are never highlighted.
        let q = Query::parse("is:read is:unread");
        assert!(q.highlights("read unread is:read").iter().all(|&m| !m));
        let q = Query::parse("is:read read");
        assert_eq!(
            q.highlights("is read"),
            [false, false, false, true, true, true, true]
        );
    }

    #[test]
    fn with_is_unread_kept_opening_and_m_keep_the_card_until_the_next_rebuild() {
        let mut app = read_sample();
        press(&mut app, KeyCode::Char('/'));
        press_str(&mut app, "is:unread");
        press(&mut app, KeyCode::Enter);
        assert_eq!(titles(&app), ["fresh", "eng new"]);

        // Opening "eng new" and going back: still there, still selected.
        press(&mut app, KeyCode::Char('j'));
        press(&mut app, KeyCode::Enter);
        press(&mut app, KeyCode::Esc);
        assert!(app.posts[3].read);
        assert_eq!(titles(&app), ["fresh", "eng new"]);
        assert_eq!((app.mode, app.selected), (Mode::Feed, 1));

        // `m` on "fresh": the same.
        press(&mut app, KeyCode::Char('k'));
        press(&mut app, KeyCode::Char('m'));
        assert!(app.posts[2].read);
        assert_eq!(titles(&app), ["fresh", "eng new"]);
        assert_eq!(app.selected, 0);
        // Marking it unread again doesn't rebuild either.
        press_str(&mut app, "mm");
        assert_eq!(titles(&app), ["fresh", "eng new"]);

        // The next rebuild (a sort) drops them.
        press(&mut app, KeyCode::Char('1'));
        assert_eq!(titles(&app), Vec::<&str>::new());
        assert_eq!(app.query, "is:unread", "the search is kept");

        // With `is:read` kept, `m` marking unread keeps the card too, and
        // so does the post view's `m`.
        let mut app = read_sample();
        press(&mut app, KeyCode::Char('/'));
        press_str(&mut app, "is:read");
        press(&mut app, KeyCode::Enter);
        press(&mut app, KeyCode::Char('j'));
        press(&mut app, KeyCode::Char('m'));
        press(&mut app, KeyCode::Char('k'));
        press(&mut app, KeyCode::Enter);
        press(&mut app, KeyCode::Char('m'));
        press(&mut app, KeyCode::Esc);
        assert!(!app.posts[0].read && !app.posts[1].read);
        assert_eq!(titles(&app), ["read one", "read two"]);
        assert_eq!(app.selected, 0);
        press(&mut app, KeyCode::Char(']'));
        press(&mut app, KeyCode::Char('['));
        assert_eq!(titles(&app), Vec::<&str>::new(), "a feed change rebuilds");
    }

    // ---- Create a post ----

    /// Three groups, the first not joined, with a post in each.
    fn create_sample() -> App {
        App::with_data(
            vec![
                group("Dogs", false),
                group("Eng", true),
                group("Food", true),
            ],
            vec![
                post(1, 900, 2, "eng post"),
                post(2, 50, 5, "food post"),
                post(0, 700, 30, "dogs post"),
                post(1, 20, 7, "eng again"),
            ],
        )
    }

    // ---- Profiles ----

    fn profile(app: &App) -> &Profile {
        app.profile.as_ref().expect("a profile is open")
    }

    /// The index in `posts` of the post whose title starts with `title`.
    fn post_at(app: &App, title: &str) -> usize {
        app.posts
            .iter()
            .position(|p| p.title.starts_with(title))
            .unwrap_or_else(|| panic!("no post {title:?}"))
    }

    fn profile_titles<'a>(app: &'a App, author: &str) -> Vec<&'a str> {
        app.profile_posts(author)
            .into_iter()
            .map(|i| &*app.posts[i].title)
            .collect()
    }

    fn profile_bodies(app: &App, author: &str) -> Vec<String> {
        app.profile_comments(author)
            .into_iter()
            .map(|(i, path)| {
                comment(&app.posts[i].comments, &path)
                    .unwrap()
                    .body
                    .to_string()
            })
            .collect()
    }

    /// Everything about the feed that the form must leave alone.
    fn feed_state(app: &App) -> String {
        format!(
            "{:?}",
            (
                app.feed,
                app.sort,
                app.density,
                &app.query,
                &app.search,
                &app.view,
                (app.selected, app.offset),
                &app.posts,
            )
        )
    }

    /// Everything going back to the feed must restore.
    fn back_state(app: &App) -> String {
        format!(
            "{:?}",
            (
                app.feed,
                app.sort,
                &app.query,
                &app.search,
                &app.view,
                app.selected,
                app.offset,
                app.density,
            )
        )
    }

    fn press_with(app: &mut App, code: KeyCode, modifiers: KeyModifiers) {
        app.on_key(KeyEvent::new(code, modifiers));
    }

    /// Presses `C`, checks that it opened an empty form on `group` and
    /// changed nothing else, then cancels it with Esc and checks that the
    /// feed is exactly as it was.
    fn opens_form(app: &mut App, group: usize, why: &str) {
        let before = feed_state(app);
        press(app, KeyCode::Char('C'));
        assert_eq!(app.mode, Mode::Create, "{why}");
        assert_eq!(
            app.form,
            PostForm {
                group,
                ..PostForm::default()
            },
            "{why}"
        );
        assert_eq!(feed_state(app), before, "{why}");
        press(app, KeyCode::Esc);
        assert_eq!(app.mode, Mode::Feed, "{why}");
        assert_eq!(feed_state(app), before, "{why}: Esc");
    }

    /// Opens the form, types `title`, and `body` after a Tab, and posts.
    fn create(app: &mut App, title: &str, body: &str) {
        press(app, KeyCode::Char('C'));
        press_str(app, title);
        press(app, KeyCode::Tab);
        press_str(app, body);
        press(app, KeyCode::Enter);
    }

    #[test]
    fn capital_c_opens_the_form_in_every_feed_and_view() {
        // Home: the first joined group in seed order, not the unjoined Dogs.
        let mut app = create_sample();
        press(&mut app, KeyCode::Char('j'));
        opens_form(&mut app, 1, "Home");
        press(&mut app, KeyCode::Char('v'));
        opens_form(&mut app, 1, "Home, Compact");
        for (feed, group) in [
            (Feed::Popular, 1),
            (Feed::All, 1),
            (Feed::Group(0), 0),
            (Feed::Group(1), 1),
            (Feed::Group(2), 2),
        ] {
            go_to(&mut app, feed);
            for _ in 0..2 {
                press(&mut app, KeyCode::Char('v'));
                let why = format!("{feed:?} {:?}", app.density);
                opens_form(&mut app, group, &why);
            }
        }

        // An empty feed, in both views.
        let mut app = create_sample();
        go_to(&mut app, Feed::Saved);
        assert!(app.view.is_empty());
        opens_form(&mut app, 1, "empty Saved");
        press(&mut app, KeyCode::Char('v'));
        opens_form(&mut app, 1, "empty Saved, Compact");

        // A kept search, on Home and on a group feed, in both views.
        let mut app = create_sample();
        press(&mut app, KeyCode::Char('/'));
        press_str(&mut app, "post");
        press(&mut app, KeyCode::Enter);
        press(&mut app, KeyCode::Char('j'));
        opens_form(&mut app, 1, "kept search");
        press(&mut app, KeyCode::Char('v'));
        opens_form(&mut app, 1, "kept search, Compact");
        go_to(&mut app, Feed::Group(2));
        assert_eq!(app.query, "post", "a feed change keeps the search");
        opens_form(&mut app, 2, "kept search on a group");

        // No group joined: the first group.
        let mut app = create_sample();
        for group in &mut app.groups {
            group.joined = false;
        }
        app.refresh();
        assert!(app.view.is_empty());
        opens_form(&mut app, 0, "nothing joined");
    }

    #[test]
    fn capital_c_does_nothing_in_the_post_view_and_is_typed_elsewhere() {
        let mut app = create_sample();
        press(&mut app, KeyCode::Enter);
        press(&mut app, KeyCode::Char('C'));
        assert_eq!(app.mode, Mode::Post { scroll: 0 }, "post view");
        assert_eq!(app.form, PostForm::default());

        press(&mut app, KeyCode::Char('r'));
        press(&mut app, KeyCode::Char('C'));
        assert_eq!(app.draft, "C", "composer");
        assert!(matches!(app.mode, Mode::Compose { .. }));
        press(&mut app, KeyCode::Esc);

        press(&mut app, KeyCode::Char('/'));
        press(&mut app, KeyCode::Char('C'));
        assert_eq!(app.find.as_ref().map(|f| f.text.as_str()), Some("C"));
        assert!(matches!(app.mode, Mode::Find { .. }), "find bar");
        press(&mut app, KeyCode::Esc);
        press(&mut app, KeyCode::Esc);
        assert_eq!(app.mode, Mode::Feed);

        press(&mut app, KeyCode::Char('/'));
        press(&mut app, KeyCode::Char('C'));
        assert_eq!((app.mode, app.query.as_str()), (Mode::Search, "C"));
        press(&mut app, KeyCode::Esc);

        // Swallowed with the help open, from the feed and the post view.
        press(&mut app, KeyCode::Char('?'));
        press(&mut app, KeyCode::Char('C'));
        assert_eq!((app.mode, app.help), (Mode::Feed, Some(Help::default())));
        press(&mut app, KeyCode::Char('?'));
        press(&mut app, KeyCode::Enter);
        press(&mut app, KeyCode::Char('?'));
        press(&mut app, KeyCode::Char('C'));
        assert_eq!(app.mode, Mode::Post { scroll: 0 });
        assert!(app.help.is_some());
        assert_eq!(app.form, PostForm::default());
    }

    #[test]
    fn a_click_on_create_post_opens_the_form_where_it_is_drawn() {
        let mut app = create_sample();
        click_target(&mut app, Target::CreatePost);
        assert_eq!(app.mode, Mode::Create, "Home");
        assert_eq!(app.form.group, 1);
        press(&mut app, KeyCode::Esc);

        // On a group feed the About box has the Join button there instead: a
        // region left from an earlier frame does nothing.
        go_to(&mut app, Feed::Group(2));
        click_target(&mut app, Target::CreatePost);
        assert_eq!(app.mode, Mode::Feed, "group feed");

        // Nothing before the first frame.
        let mut app = create_sample();
        assert_eq!(app.hits, None);
        mouse(&mut app, MouseEventKind::Down(MouseButton::Left), 1, 1);
        assert_eq!(app.mode, Mode::Feed);

        // Nor in the post view, or anywhere a click on it isn't a feed click.
        press(&mut app, KeyCode::Enter);
        click_target(&mut app, Target::CreatePost);
        assert_eq!(app.mode, Mode::Post { scroll: 0 });
    }

    #[test]
    fn the_mouse_is_ignored_while_the_form_is_open() {
        let mut app = create_sample();
        press(&mut app, KeyCode::Char('C'));
        press_str(&mut app, "draft");
        app.hits = Some(Hits {
            regions: vec![(Rect::new(0, 0, 100, 100), Target::CreatePost)],
            max_scroll: 0,
        });
        let before = (feed_state(&app), app.form.clone(), app.mode);
        for kind in [
            MouseEventKind::Down(MouseButton::Left),
            MouseEventKind::Down(MouseButton::Right),
            MouseEventKind::Up(MouseButton::Left),
            MouseEventKind::Drag(MouseButton::Left),
            MouseEventKind::Moved,
            MouseEventKind::ScrollDown,
            MouseEventKind::ScrollUp,
        ] {
            let event = MouseEvent {
                kind,
                column: 1,
                row: 1,
                modifiers: KeyModifiers::NONE,
            };
            assert!(!app.handles_mouse(&event), "{kind:?}");
            app.on_mouse(event);
            assert_eq!(
                (feed_state(&app), app.form.clone(), app.mode),
                before,
                "{kind:?}"
            );
        }
    }

    #[test]
    fn every_printable_key_is_typed_into_the_focused_field() {
        let mut app = create_sample();
        press(&mut app, KeyCode::Char('C'));
        let before = feed_state(&app);
        let typed = "qjkazshmvcCJrnpgG?/[] 0123456789!ñ°";
        press_str(&mut app, typed);
        assert_eq!(
            (app.form.title.as_str(), app.form.body.as_str()),
            (typed, "")
        );
        assert_eq!(app.mode, Mode::Create);
        assert!(!app.should_quit, "q is typed, not quit");
        assert_eq!((app.status, app.help), (None, None), "nothing acted");
        assert_eq!(feed_state(&app), before);

        press(&mut app, KeyCode::Tab);
        assert_eq!(app.form.field, Field::Body);
        press_str(&mut app, "q? C j");
        assert_eq!(
            (app.form.title.as_str(), app.form.body.as_str()),
            (typed, "q? C j")
        );
        press(&mut app, KeyCode::BackTab);
        assert_eq!(app.form.field, Field::Title);
        press(&mut app, KeyCode::Backspace);
        press(&mut app, KeyCode::Backspace);
        assert_eq!(
            app.form.title,
            typed.trim_end_matches("ñ°"),
            "one char each"
        );
        app.on_key(KeyEvent::new(KeyCode::BackTab, KeyModifiers::SHIFT));
        assert_eq!(
            app.form.field,
            Field::Body,
            "Shift-Tab as terminals send it"
        );
        assert!(!app.should_quit);
        assert_eq!(feed_state(&app), before);
    }

    #[test]
    fn backspace_on_an_empty_field_does_nothing() {
        let mut app = create_sample();
        press(&mut app, KeyCode::Char('C'));
        press(&mut app, KeyCode::Backspace);
        assert_eq!(app.form.field, Field::Title);
        press(&mut app, KeyCode::Tab);
        press_str(&mut app, "b");
        press(&mut app, KeyCode::BackTab);
        press(&mut app, KeyCode::Backspace);
        assert_eq!(
            (
                app.form.title.as_str(),
                app.form.body.as_str(),
                app.form.field
            ),
            ("", "b", Field::Title),
            "doesn't reach the body"
        );
        press(&mut app, KeyCode::Tab);
        press(&mut app, KeyCode::Backspace);
        press(&mut app, KeyCode::Backspace);
        assert_eq!(
            (
                app.form.title.as_str(),
                app.form.body.as_str(),
                app.form.field
            ),
            ("", "", Field::Body)
        );
        assert_eq!(app.mode, Mode::Create);
    }

    #[test]
    fn the_fields_stop_at_300_and_2000_chars() {
        let mut app = create_sample();
        press(&mut app, KeyCode::Char('C'));
        press_str(&mut app, &"ñ".repeat(MAX_TITLE_CHARS));
        assert_eq!(MAX_TITLE_CHARS, 300);
        assert_eq!(app.form.title.len(), 600, "chars, not bytes");
        press_str(&mut app, "xy");
        assert_eq!(app.form.title.chars().count(), 300, "full");
        assert!(!app.form.title.contains('x'));
        press(&mut app, KeyCode::Backspace);
        press(&mut app, KeyCode::Char('x'));
        assert_eq!(app.form.title.chars().count(), 300);
        assert!(app.form.title.ends_with("ñx"), "room again after Backspace");

        press(&mut app, KeyCode::Tab);
        assert_eq!(MAX_BODY_CHARS, 2000);
        press_str(&mut app, &"ñ".repeat(MAX_BODY_CHARS));
        press_str(&mut app, "zz");
        assert_eq!(app.form.body.chars().count(), 2000);
        assert_eq!(app.form.body.len(), 4000);
        press(&mut app, KeyCode::Backspace);
        press(&mut app, KeyCode::Char('z'));
        assert!(app.form.body.ends_with("ñz"));
        assert_eq!(app.form.title.chars().count(), 300, "the title untouched");
    }

    #[test]
    fn up_and_down_pick_the_group_wrapping() {
        let mut app = create_sample();
        press(&mut app, KeyCode::Char('C'));
        let mut groups = Vec::new();
        for code in [KeyCode::Down; 4] {
            press(&mut app, code);
            groups.push(app.form.group);
        }
        assert_eq!(groups, [2, 0, 1, 2], "joined or not, wrapping");
        groups.clear();
        for code in [KeyCode::Up; 4] {
            press(&mut app, code);
            groups.push(app.form.group);
        }
        assert_eq!(groups, [1, 0, 2, 1]);
        assert_eq!(app.form.title, "", "nothing typed");
        assert_eq!(app.feed, Feed::Home, "the feed stays");
    }

    #[test]
    fn modified_and_other_keys_do_nothing_in_the_form() {
        let mut app = create_sample();
        press(&mut app, KeyCode::Char('C'));
        press_str(&mut app, "ab");
        let before = (feed_state(&app), app.form.clone(), app.mode);
        let ctrl = KeyModifiers::CONTROL;
        let alt = KeyModifiers::ALT;
        let none = KeyModifiers::NONE;
        for (code, modifiers) in [
            (KeyCode::Char('w'), ctrl),
            (KeyCode::Char('u'), ctrl),
            (KeyCode::Char('x'), alt),
            (KeyCode::Char('q'), alt),
            (KeyCode::Char('C'), ctrl | KeyModifiers::SHIFT),
            (KeyCode::Char('j'), KeyModifiers::SUPER),
            (KeyCode::Backspace, ctrl),
            (KeyCode::Backspace, alt),
            (KeyCode::Enter, ctrl),
            (KeyCode::Enter, alt),
            (KeyCode::Esc, alt),
            (KeyCode::Tab, ctrl),
            (KeyCode::Down, alt),
            (KeyCode::Up, ctrl),
            (KeyCode::Left, none),
            (KeyCode::Right, none),
            (KeyCode::Home, none),
            (KeyCode::End, none),
            (KeyCode::PageUp, none),
            (KeyCode::PageDown, none),
            (KeyCode::Delete, none),
            (KeyCode::Insert, none),
            (KeyCode::F(1), none),
            (KeyCode::Char('\u{7}'), none),
            (KeyCode::Char('\t'), none),
        ] {
            app.on_key(KeyEvent::new(code, modifiers));
            let why = format!("{modifiers:?} {code:?}");
            assert_eq!(
                (feed_state(&app), app.form.clone(), app.mode),
                before,
                "{why}"
            );
            assert!(!app.should_quit, "{why}");
        }
        // Shift is how capitals and symbols arrive.
        for ch in ['A', '?', 'Ñ'] {
            press_with(&mut app, KeyCode::Char(ch), KeyModifiers::SHIFT);
        }
        assert_eq!(app.form.title, "abA?Ñ");
        press_with(&mut app, KeyCode::Char('c'), ctrl);
        assert!(app.should_quit, "Ctrl-C still quits");
        assert_eq!(app.form.title, "abA?Ñ");
    }

    #[test]
    fn enter_with_a_blank_title_does_nothing() {
        for title in ["", "   ", "\u{a0}"] {
            let mut app = create_sample();
            press(&mut app, KeyCode::Char('C'));
            press_str(&mut app, title);
            press(&mut app, KeyCode::Tab);
            press_str(&mut app, "a body");
            let before = (feed_state(&app), app.form.clone());
            press(&mut app, KeyCode::Enter);
            press(&mut app, KeyCode::BackTab);
            press(&mut app, KeyCode::Enter);
            assert_eq!(app.mode, Mode::Create, "{title:?}");
            assert_eq!(app.posts.len(), 4, "{title:?}");
            assert_eq!(app.status, None, "{title:?}");
            let mut after = (feed_state(&app), app.form.clone());
            after.1.field = Field::Body;
            assert_eq!(after, before, "{title:?}");
        }
    }

    #[test]
    fn posting_appends_your_post_and_opens_it_in_its_group_sorted_by_new() {
        let mut app = create_sample();
        press(&mut app, KeyCode::Char('v'));
        press(&mut app, KeyCode::Char('3'));
        press(&mut app, KeyCode::Char('j'));
        let seed = format!("{:?}", app.posts);
        press(&mut app, KeyCode::Char('C'));
        press(&mut app, KeyCode::Down);
        press_str(&mut app, "  Lunch  thoughts ");
        press(&mut app, KeyCode::Tab);
        press_str(&mut app, " the soup was good  ");
        press(&mut app, KeyCode::Enter);

        assert_eq!(app.posts.len(), 5, "appended");
        assert_eq!(format!("{:?}", &app.posts[..4]), seed, "no index changed");
        let post = &app.posts[4];
        assert_eq!(
            (post.group, post.author, &*post.title, &*post.body),
            (2, "you", "Lunch  thoughts", "the soup was good"),
            "trimmed at both ends"
        );
        assert_eq!(
            (post.flair, post.score, post.vote, post.hours_ago),
            (None, 1, Vote::Up, 0)
        );
        assert_eq!((post.comment_count, post.comments.len()), (0, 0));
        assert!(!post.saved && !post.hidden && post.read && post.mine);
        assert!(matches!(post.title, std::borrow::Cow::Owned(_)));
        assert!(matches!(post.body, std::borrow::Cow::Owned(_)));
        // The seed stays borrowed: none of its text is allocated.
        for seed in App::new().posts {
            assert!(
                matches!(seed.title, std::borrow::Cow::Borrowed(_)),
                "{}",
                seed.title
            );
            assert!(
                matches!(seed.body, std::borrow::Cow::Borrowed(_)),
                "{}",
                seed.title
            );
            assert!(!seed.mine);
        }

        assert_eq!((app.feed, app.sort), (Feed::Group(2), Sort::New));
        assert_eq!(app.view, [4, 1], "your post first");
        assert_eq!(app.selected, 0);
        assert_eq!(app.mode, Mode::Post { scroll: 0 });
        assert_eq!(app.status, Some("Post created"));
        assert_eq!(
            (app.thread.clone(), app.find.clone()),
            (Thread::default(), None)
        );
        assert_eq!(app.density, Density::Compact, "the view is kept");
        assert_eq!(app.form, PostForm::default());

        press(&mut app, KeyCode::Esc);
        assert_eq!(app.mode, Mode::Feed);
        assert_eq!(
            (app.view[app.selected], app.selected, app.offset),
            (4, 0, 0)
        );
        assert_eq!(app.status, None);
        press(&mut app, KeyCode::Char('C'));
        assert_eq!(
            app.form.group, 2,
            "the form starts on the group feed's group"
        );
        assert_eq!((app.form.title.as_str(), app.form.body.as_str()), ("", ""));
    }

    #[test]
    fn posting_without_a_body_clears_a_kept_search_and_q_lands_on_it() {
        let mut app = create_sample();
        go_to(&mut app, Feed::All);
        press(&mut app, KeyCode::Char('/'));
        press_str(&mut app, "dogs");
        press(&mut app, KeyCode::Enter);
        press(&mut app, KeyCode::Char('4'));
        create(&mut app, "Untitled", "");
        let post = &app.posts[4];
        assert_eq!((&*post.title, &*post.body, post.group), ("Untitled", "", 1));
        assert_eq!((app.feed, app.sort), (Feed::Group(1), Sort::New));
        assert_eq!(
            (app.query.as_str(), app.search.clone()),
            ("", Query::default())
        );
        assert_eq!(app.view, [4, 0, 3]);
        press(&mut app, KeyCode::Char('q'));
        assert_eq!((app.mode, app.selected), (Mode::Feed, 0));
        assert!(!app.should_quit, "q goes back from the post");
        assert_eq!(app.selected_post().map(|p| p.mine), Some(true));
    }

    #[test]
    fn two_posts_with_the_same_title_each_open_and_the_newest_comes_first() {
        let mut app = create_sample();
        create(&mut app, "Same", "first");
        press(&mut app, KeyCode::Esc);
        create(&mut app, "Same", "second");
        assert_eq!(app.view, [5, 4, 0, 3], "newest first among yours");
        assert_eq!(app.selected_post().map(|p| &*p.body), Some("second"));
        press(&mut app, KeyCode::Char('a'));
        press(&mut app, KeyCode::Esc);
        assert_eq!(app.selected, 0);
        assert_eq!(
            (app.posts[5].vote, app.posts[4].vote),
            (Vote::None, Vote::Up)
        );
        press(&mut app, KeyCode::Char('j'));
        press(&mut app, KeyCode::Enter);
        assert_eq!(app.selected_post().map(|p| &*p.body), Some("first"));
    }

    #[test]
    fn esc_from_the_form_restores_the_feed_exactly_and_reopening_starts_empty() {
        let mut app = create_sample();
        go_to(&mut app, Feed::All);
        press(&mut app, KeyCode::Char('v'));
        press(&mut app, KeyCode::Char('/'));
        press_str(&mut app, "o");
        press(&mut app, KeyCode::Enter);
        press_str(&mut app, "jj");
        app.offset = 1;
        let before = feed_state(&app);
        press(&mut app, KeyCode::Char('C'));
        press_str(&mut app, "a title");
        press(&mut app, KeyCode::Tab);
        press_str(&mut app, "a body");
        press(&mut app, KeyCode::Down);
        press(&mut app, KeyCode::Esc);
        assert_eq!(app.mode, Mode::Feed);
        assert_eq!(feed_state(&app), before);
        assert_eq!(app.form, PostForm::default(), "discarded");
        press(&mut app, KeyCode::Char('C'));
        assert_eq!(
            app.form,
            PostForm {
                group: 1,
                ..PostForm::default()
            },
            "empty, on the starting group"
        );
    }

    #[test]
    fn your_post_follows_the_feed_rules_and_search() {
        let mut app = create_sample();
        // In Dogs, which isn't joined.
        press(&mut app, KeyCode::Char('C'));
        press(&mut app, KeyCode::Up);
        press_str(&mut app, "Puppy pictures");
        press(&mut app, KeyCode::Enter);
        press(&mut app, KeyCode::Esc);
        // In Eng, which is: the form starts on Dogs, the feed it landed on.
        press(&mut app, KeyCode::Char('C'));
        assert_eq!(app.form.group, 0);
        press(&mut app, KeyCode::Esc);
        press(&mut app, KeyCode::Char('['));
        create(&mut app, "Build is green", "for once");
        press(&mut app, KeyCode::Esc);
        let (dogs, eng) = (4, 5);
        let listed = |app: &mut App, feed: Feed| {
            go_to(app, feed);
            app.view.clone()
        };
        let home = listed(&mut app, Feed::Home);
        assert!(home.contains(&eng) && !home.contains(&dogs), "{home:?}");
        let all = listed(&mut app, Feed::All);
        assert!(all.contains(&eng) && all.contains(&dogs));
        let popular = listed(&mut app, Feed::Popular);
        assert!(
            !popular.contains(&eng) && !popular.contains(&dogs),
            "score 1"
        );
        // At 500 it is in Popular, like any other post.
        app.posts[eng].score = 500;
        app.refresh();
        assert!(
            app.view.contains(&eng) && !app.view.contains(&dogs),
            "at 500"
        );
        app.posts[eng].score = 1;
        app.refresh();
        press(&mut app, KeyCode::Char('4'));
        let rising = listed(&mut app, Feed::All);
        assert!(
            rising.contains(&eng) && rising.contains(&dogs),
            "0 hours old"
        );

        press(&mut app, KeyCode::Char('2'));
        let search = |app: &mut App, query: &str| {
            press(app, KeyCode::Char('/'));
            press_str(app, query);
            let found = app.view.clone();
            press(app, KeyCode::Esc);
            found
        };
        assert_eq!(search(&mut app, "u/you"), [eng, dogs]);
        assert_eq!(
            search(&mut app, "you"),
            [eng, dogs],
            "the author as free text"
        );
        assert_eq!(search(&mut app, "puppy"), [dogs], "the title");
        assert_eq!(search(&mut app, "once"), [eng], "the body");
        assert_eq!(search(&mut app, "w/dogs"), [dogs, 2], "the group");
        assert_eq!(search(&mut app, "is:read u/you"), [eng, dogs]);
    }

    #[test]
    fn your_post_takes_votes_saves_hides_reads_and_comments() {
        let mut app = create_sample();
        create(&mut app, "Mine", "");
        let i = app.view[app.selected];
        // Votes, from the post view.
        press(&mut app, KeyCode::Char('a'));
        assert_eq!((app.posts[i].score, app.posts[i].vote), (0, Vote::None));
        press(&mut app, KeyCode::Char('z'));
        assert_eq!((app.posts[i].score, app.posts[i].vote), (-1, Vote::Down));
        press(&mut app, KeyCode::Char('a'));
        assert_eq!((app.posts[i].score, app.posts[i].vote), (1, Vote::Up));
        // Save, mark unread, comment, reply, find.
        press(&mut app, KeyCode::Char('s'));
        press(&mut app, KeyCode::Char('m'));
        assert!(app.posts[i].saved && !app.posts[i].read);
        post_comment(&mut app, "first comment");
        post_comment(&mut app, "a reply");
        let post = &app.posts[i];
        assert_eq!((post.comment_count, post.comments.len()), (2, 1));
        assert_eq!(&*post.comments[0].replies[0].body, "a reply");
        press(&mut app, KeyCode::Char('/'));
        press_str(&mut app, "reply");
        press(&mut app, KeyCode::Enter);
        assert_eq!(app.match_number(), (1, 1));
        press_str(&mut app, "q");
        // In Saved, then hidden and unhidden.
        go_to(&mut app, Feed::Saved);
        assert_eq!(app.view, [i]);
        press(&mut app, KeyCode::Char('h'));
        assert!(app.view.is_empty() && app.posts[i].hidden);
        go_to(&mut app, Feed::Hidden);
        assert_eq!(app.view, [i]);
        press(&mut app, KeyCode::Char('h'));
        assert!(app.view.is_empty() && !app.posts[i].hidden);
        go_to(&mut app, Feed::Group(1));
        assert_eq!(app.view[0], i, "back in its group");
        press(&mut app, KeyCode::Char('m'));
        assert!(app.posts[i].read);
    }

    /// Every field of `App` but `hits`, for "this key did nothing".
    fn snapshot(app: &App) -> String {
        format!(
            "{:?}",
            (
                (&app.groups, &app.posts, &app.view, app.selected, app.offset),
                (app.density, app.sort, app.feed, app.mode, &app.query),
                (&app.search, app.help, &app.thread, &app.draft, &app.find),
                (app.status, app.match_toast, &app.profile, app.should_quit),
            )
        )
    }

    /// Runs `keys` (`\n` is Enter, `\x1b` Esc, `\x08` Backspace).
    fn keys(app: &mut App, keys: &str) {
        for ch in keys.chars() {
            press(
                app,
                match ch {
                    '\n' => KeyCode::Enter,
                    '\x1b' => KeyCode::Esc,
                    '\x08' => KeyCode::Backspace,
                    ch => KeyCode::Char(ch),
                },
            );
        }
    }

    #[test]
    fn u_opens_the_selected_authors_profile_from_the_feed() {
        let mut app = App::new();
        press(&mut app, KeyCode::Char('j'));
        let author = app.selected_post().unwrap().author;
        let before = back_state(&app);
        press(&mut app, KeyCode::Char('u'));
        assert_eq!(app.mode, Mode::Profile);
        assert_eq!(
            app.profile,
            Some(Profile {
                author,
                tab: ProfileTab::Posts,
                posts: Spot::default(),
                comments: Spot::default(),
                origin: Origin::Feed,
                open: None,
            })
        );
        assert_eq!(back_state(&app), before);
        press(&mut app, KeyCode::Esc);
        assert_eq!((app.mode, &app.profile), (Mode::Feed, &None));

        // The Compact view.
        keys(&mut app, "vjj");
        let author = app.selected_post().unwrap().author;
        press(&mut app, KeyCode::Char('u'));
        assert_eq!(profile(&app).author, author);
        assert_eq!(app.density, Density::Compact);
        keys(&mut app, "q");
        assert!(!app.should_quit, "q goes back, it doesn't quit");

        // With a kept search.
        keys(&mut app, "]]/u/comms\nj");
        assert_eq!(app.feed, Feed::All);
        let before = back_state(&app);
        press(&mut app, KeyCode::Char('u'));
        assert_eq!(profile(&app).author, "comms_team");
        press(&mut app, KeyCode::Backspace);
        assert_eq!(back_state(&app), before, "the search is kept");
        assert_eq!(app.query, "u/comms");

        // Nothing in an empty feed.
        keys(&mut app, "\x1b/zzzq\n");
        assert!(app.view.is_empty());
        let before = snapshot(&app);
        press(&mut app, KeyCode::Char('u'));
        assert_eq!(snapshot(&app), before);
    }

    #[test]
    fn u_in_the_post_view_opens_the_focused_comments_or_the_posts_author() {
        let mut app = App::new();
        press(&mut app, KeyCode::Enter);
        assert_eq!(app.shown_post().unwrap().author, "dana_k");
        press(&mut app, KeyCode::Char('u'));
        assert_eq!(profile(&app).author, "dana_k", "no focus: the post's");
        assert_eq!(
            profile(&app).origin,
            Origin::Post {
                scroll: 0,
                thread: Thread::default(),
                find: None
            }
        );
        press(&mut app, KeyCode::Char('q'));
        assert_eq!(app.mode, Mode::Post { scroll: 0 });

        press(&mut app, KeyCode::Char('n'));
        press(&mut app, KeyCode::Char('u'));
        assert_eq!(profile(&app).author, "marco_p", "the focused comment's");
        press(&mut app, KeyCode::Esc);
        assert_eq!(app.thread.focus, Some(vec![0]));

        // With a find active.
        keys(&mut app, "/resting\n");
        assert_eq!(app.thread.focus, Some(vec![1, 0]));
        assert!(app.find.is_some());
        press(&mut app, KeyCode::Char('u'));
        assert_eq!(profile(&app).author, "dana_k");
        assert_eq!(app.find, None, "kept with the post view");
        press(&mut app, KeyCode::Esc);
        assert_eq!(app.mode, Mode::Post { scroll: 0 });
        assert_eq!(app.find.as_ref().unwrap().text, "resting");
        assert_eq!(app.thread.focus, Some(vec![1, 0]));
    }

    #[test]
    fn u_is_typed_in_search_the_composer_and_the_find_bar_and_swallowed_by_the_help() {
        let mut app = App::new();
        keys(&mut app, "/u");
        assert_eq!((app.mode, app.query.as_str()), (Mode::Search, "u"));
        keys(&mut app, "\x1b\nru");
        assert_eq!(app.draft, "u");
        assert!(matches!(app.mode, Mode::Compose { .. }));
        keys(&mut app, "\x1b/u");
        assert_eq!(app.find.as_ref().unwrap().text, "u");
        assert!(matches!(app.mode, Mode::Find { .. }));
        keys(&mut app, "\x1b");
        assert_eq!(app.profile, None);

        for setup in ["", "\n", "\nn"] {
            let mut app = App::new();
            keys(&mut app, setup);
            keys(&mut app, "?");
            let before = snapshot(&app);
            press(&mut app, KeyCode::Char('u'));
            assert_eq!(snapshot(&app), before, "{setup:?}");
            assert_eq!(app.profile, None);
        }
        // And over a profile.
        let mut app = App::new();
        keys(&mut app, "u?");
        let before = snapshot(&app);
        press(&mut app, KeyCode::Char('u'));
        press(&mut app, KeyCode::Char('t'));
        assert_eq!(snapshot(&app), before);
    }

    #[test]
    fn clicking_a_cards_author_opens_the_profile_and_not_the_post() {
        let mut app = App::new();
        let second = app.view[1];
        click_target(&mut app, Target::Author(1));
        assert_eq!(app.mode, Mode::Profile);
        assert_eq!(app.selected, 0, "the feed's selection doesn't move");
        assert_eq!(profile(&app).author, app.posts[second].author);
        assert!(!app.posts[second].read, "the post isn't opened");
        assert_eq!(app.hits.as_ref().unwrap().regions, [], "dropped");

        // In the profile, its own author's name does nothing.
        let before = snapshot(&app);
        click_target(&mut app, Target::Author(0));
        assert_eq!(snapshot(&app), before);

        // A stale region does nothing.
        let mut app = App::new();
        let before = snapshot(&app);
        let past = app.view.len();
        click_target(&mut app, Target::Author(past));
        assert_eq!(snapshot(&app), before);
    }

    #[test]
    fn profiles_list_posts_and_comments_newest_first_with_karma() {
        let app = App::new();
        assert_eq!(
            profile_titles(&app, "dana_k"),
            ["We deleted 40k lines of dead code and the build got 30% faster"]
        );
        // The two 2h comments are on the same post: in pre-order.
        assert_eq!(
            profile_bodies(&app, "dana_k"),
            [
                "Next goal: delete the code that deletes the code.",
                "They are resting now.",
                "A distributed monolith is the worst of both worlds and I've lived in three.",
                "Nondeterminism: the gift that keeps on giving.",
            ]
        );
        let dead = post_at(&app, "We deleted");
        assert_eq!(
            app.profile_comments("dana_k")[..2],
            [(dead, vec![0, 0]), (dead, vec![1, 0])]
        );
        assert_eq!(
            app.karma_of("dana_k"),
            Karma {
                post: 1_243,
                comment: 120 + 98 + 260 + 230,
                posts: 1,
                comments: 4
            }
        );

        assert_eq!(
            profile_titles(&app, "comms_team"),
            [
                "Hackathon 2026 is happening October 22-24 — registration is open",
                "New building opens Monday: here's everything you need to know",
            ]
        );
        assert_eq!(profile_bodies(&app, "comms_team"), ["No."]);
        assert_eq!(
            app.karma_of("comms_team"),
            Karma {
                post: 2_410 + 1_105,
                comment: 300,
                posts: 2,
                comments: 1
            }
        );

        assert_eq!(profile_titles(&app, "oncall_vet"), Vec::<&str>::new());
        assert_eq!(
            profile_bodies(&app, "oncall_vet"),
            [
                "Write down everything you do while it's happening. Future you will thank you.",
                "Classic. The alert was always right, we just didn't listen.",
                "Every time bug is eventually a philosophy degree.",
            ]
        );
        assert_eq!(
            app.karma_of("oncall_vet"),
            Karma {
                post: 0,
                comment: 210 + 700 + 300,
                posts: 0,
                comments: 3
            }
        );
        assert_eq!(app.karma_of("you"), Karma::default());
    }

    #[test]
    fn hidden_posts_leave_the_posts_tab_but_keep_their_comments_and_karma() {
        let mut app = App::new();
        let building = post_at(&app, "New building");
        app.posts[building].hidden = true;
        assert_eq!(
            profile_titles(&app, "comms_team"),
            ["Hackathon 2026 is happening October 22-24 — registration is open"]
        );
        assert_eq!(
            app.profile_comments("comms_team"),
            [(building, vec![0, 0])],
            "the comment on the hidden post stays"
        );
        assert_eq!(
            app.karma_of("comms_team"),
            Karma {
                post: 2_410 + 1_105,
                comment: 300,
                posts: 2,
                comments: 1
            }
        );
    }

    #[test]
    fn karma_follows_votes_and_nothing_is_resorted() {
        let mut app = App::new();
        let view = app.view.clone();
        keys(&mut app, "ua");
        assert_eq!(app.karma_of("dana_k").post, 1_244);
        assert_eq!(app.posts[0].vote, Vote::Up);
        keys(&mut app, "z");
        assert_eq!(app.karma_of("dana_k").post, 1_242, "flipped");
        keys(&mut app, "tjjz");
        assert_eq!(app.karma_of("dana_k").comment, 707);
        keys(&mut app, "a");
        assert_eq!(app.karma_of("dana_k").comment, 709, "flipped");
        keys(&mut app, "a");
        assert_eq!(app.karma_of("dana_k").comment, 708, "cleared");
        assert_eq!(profile(&app).comments.selected, 2, "still selected");
        assert_eq!(
            profile_bodies(&app, "dana_k")[2],
            "A distributed monolith is the worst of both worlds and I've lived in three.",
            "not re-sorted"
        );
        keys(&mut app, "q");
        assert_eq!(app.view, view, "the feed isn't re-sorted either");
    }

    #[test]
    fn t_keeps_each_tabs_selection_and_the_movement_keys_move_it() {
        let mut app = App::new();
        keys(&mut app, "ut");
        assert_eq!(profile(&app).tab, ProfileTab::Comments);
        let at = |app: &App| profile(app).comments.selected;
        for (code, expected) in [
            (KeyCode::Char('j'), 1),
            (KeyCode::Down, 2),
            (KeyCode::Char('G'), 3),
            (KeyCode::Char('j'), 3),
            (KeyCode::Char('k'), 2),
            (KeyCode::Up, 1),
            (KeyCode::Char('g'), 0),
            (KeyCode::Char('k'), 0),
            (KeyCode::End, 3),
            (KeyCode::Home, 0),
            (KeyCode::PageDown, 3),
            (KeyCode::PageUp, 0),
            (KeyCode::Char('j'), 1),
        ] {
            press(&mut app, code);
            assert_eq!(at(&app), expected, "{code:?}");
        }
        app.profile.as_mut().unwrap().comments.offset = 1;
        keys(&mut app, "t");
        assert_eq!(profile(&app).tab, ProfileTab::Posts);
        assert_eq!(profile(&app).posts, Spot::default());
        keys(&mut app, "jG");
        assert_eq!(profile(&app).posts.selected, 0, "dana_k has one post");
        keys(&mut app, "t");
        assert_eq!(
            profile(&app).comments,
            Spot {
                selected: 1,
                offset: 1
            },
            "the Comments tab kept its selection and scroll"
        );

        // The wheel moves the selection like `j`/`k`.
        app.hits = Some(Hits::default());
        mouse(&mut app, MouseEventKind::ScrollDown, 0, 0);
        assert_eq!(at(&app), 2);
        mouse(&mut app, MouseEventKind::ScrollUp, 0, 0);
        mouse(&mut app, MouseEventKind::ScrollUp, 0, 0);
        mouse(&mut app, MouseEventKind::ScrollUp, 0, 0);
        assert_eq!(at(&app), 0);

        // PgDn and PgUp move 5 entries.
        let mut app = App::new();
        for i in 0..7 {
            app.posts[i].author = "many";
        }
        keys(&mut app, "u");
        assert_eq!(profile(&app).author, "many");
        press(&mut app, KeyCode::PageDown);
        assert_eq!(profile(&app).posts.selected, 5);
        press(&mut app, KeyCode::PageDown);
        assert_eq!(profile(&app).posts.selected, 6);
        press(&mut app, KeyCode::PageUp);
        assert_eq!(profile(&app).posts.selected, 1);

        // A profile always opens on Posts at the top.
        keys(&mut app, "tj\x1bu");
        assert_eq!(profile(&app).tab, ProfileTab::Posts);
        assert_eq!(
            (profile(&app).posts, profile(&app).comments),
            (Spot::default(), Spot::default())
        );
    }

    #[test]
    fn enter_opens_a_post_or_a_comment_without_touching_the_feed() {
        let mut app = App::new();
        // Collapse lin's comment on "dead code", then go back.
        keys(&mut app, "\nnnn\n");
        assert_eq!(app.thread.collapsed, HashSet::from([vec![1]]));
        keys(&mut app, "q");
        keys(&mut app, "/dead\n");
        app.offset = 0;
        let feed = back_state(&app);
        let dead = app.view[0];
        app.posts[dead].read = false;

        keys(&mut app, "u\n");
        assert_eq!(app.mode, Mode::Post { scroll: 0 });
        assert_eq!(app.shown_index(), Some(dead));
        assert_eq!(app.thread, Thread::default());
        assert!(app.posts[dead].read, "marked read");
        assert_eq!(back_state(&app), feed);
        keys(&mut app, "\x1b");
        assert_eq!(app.mode, Mode::Profile, "Esc with no focus goes back");

        // "They are resting now." sits under lin's collapsed comment.
        keys(&mut app, "tj\n");
        assert_eq!(app.shown_index(), Some(dead));
        assert_eq!(
            app.thread,
            Thread {
                focus: Some(vec![1, 0]),
                collapsed: HashSet::new(),
                reveal: true,
            },
            "focused and revealed, nothing collapsed"
        );
        keys(&mut app, "\x1b");
        assert_eq!(app.thread.focus, None, "Esc unfocuses first");
        assert!(matches!(app.mode, Mode::Post { .. }));
        keys(&mut app, "\x1b");
        assert_eq!(app.mode, Mode::Profile);
        assert_eq!(profile(&app).comments.selected, 1);

        // A post that isn't in the feed at all.
        let flaky = post_at(&app, "This test has failed");
        assert!(!app.view.contains(&flaky));
        keys(&mut app, "G\n");
        assert_eq!(app.shown_index(), Some(flaky));
        assert_eq!(app.shown_post().unwrap().comments[0].author, "dana_k");
        assert_eq!(app.thread.focus, Some(vec![0]));
        assert!(app.posts[flaky].read);
        assert_eq!(back_state(&app), feed, "the feed is untouched");
        assert_eq!(app.selected_post().unwrap().title, app.posts[dead].title);
        // The post view works on it as on any post.
        keys(&mut app, "\x1bajs");
        assert_eq!(app.posts[flaky].vote, Vote::Up);
        assert_eq!(app.posts[flaky].comments[0].vote, Vote::None);
        keys(&mut app, "nz");
        assert_eq!(app.posts[flaky].comments[0].vote, Vote::Down);
        assert!(app.posts[flaky].saved);
        assert!(!app.posts[dead].saved);
        keys(&mut app, "m");
        assert!(!app.posts[flaky].read);
        assert_eq!(app.status, Some("Marked unread"));
        keys(&mut app, "/gift\n");
        assert_eq!(app.match_number(), (1, 1));
        keys(&mut app, "q");
        assert_eq!(app.mode, Mode::Profile, "q goes back to the profile");
        assert_eq!(app.find, None);
        assert_eq!(profile(&app).comments.selected, 3);
        keys(&mut app, "q");
        assert_eq!(app.mode, Mode::Feed);
        assert_eq!(back_state(&app), feed);

        // Backspace goes back to the profile too.
        keys(&mut app, "u\n\x08");
        assert_eq!(app.mode, Mode::Profile);
    }

    #[test]
    fn profile_keys_act_on_the_selected_post_or_comment() {
        let mut app = App::new();
        keys(&mut app, "u");
        let dead = post_at(&app, "We deleted");
        for (key, check) in [
            ('a', "vote up"),
            ('s', "Post saved"),
            ('m', "Marked read"),
            ('c', "Link copied to clipboard!"),
        ] {
            press(&mut app, KeyCode::Char(key));
            if key != 'a' {
                assert_eq!(app.status, Some(check));
            }
        }
        let post = &app.posts[dead];
        assert_eq!((post.vote, post.saved, post.read), (Vote::Up, true, true));
        keys(&mut app, "zsm");
        let post = &app.posts[dead];
        assert_eq!(
            (post.vote, post.saved, post.read),
            (Vote::Down, false, false)
        );
        assert_eq!(app.status, Some("Marked unread"));
        keys(&mut app, "s");
        assert_eq!(app.status, Some("Post saved"));
        keys(&mut app, "s");
        assert_eq!(app.status, Some("Post unsaved"));

        // The Comments tab: votes go to the comment, `s` and `m` do nothing.
        keys(&mut app, "t");
        let posts = app.posts.clone();
        keys(&mut app, "a");
        assert_eq!(app.posts[dead].comments[0].replies[0].vote, Vote::Up);
        assert_eq!(app.posts[dead].vote, posts[dead].vote);
        for key in ['s', 'm'] {
            let before = snapshot(&app);
            press(&mut app, KeyCode::Char(key));
            assert_eq!(snapshot(&app), before, "{key}");
        }
        keys(&mut app, "c");
        assert_eq!(app.status, Some("Link copied to clipboard!"));
        keys(&mut app, "v");
        assert_eq!(
            (app.density, app.status),
            (Density::Compact, Some("Compact view"))
        );
        keys(&mut app, "tv");
        assert_eq!(
            (app.density, app.status),
            (Density::Card, Some("Card view"))
        );
        keys(&mut app, "?");
        assert_eq!(app.help, Some(Help::default()));
        keys(&mut app, "?\x1b");
        assert_eq!(app.mode, Mode::Feed);
        assert_eq!(app.density, Density::Card, "one setting with the feed");
    }

    #[test]
    fn an_empty_tab_does_nothing_and_other_keys_do_nothing_anywhere() {
        let mut app = App::new();
        keys(&mut app, "/first oncall\n\nn");
        assert_eq!(
            comment(&app.shown_post().unwrap().comments, &[0])
                .unwrap()
                .author,
            "oncall_vet"
        );
        keys(&mut app, "u");
        assert_eq!(profile(&app).author, "oncall_vet");
        assert!(app.profile_entries().is_empty(), "no posts");
        for code in [
            KeyCode::Enter,
            KeyCode::Char('a'),
            KeyCode::Char('z'),
            KeyCode::Char('s'),
            KeyCode::Char('m'),
            KeyCode::Char('c'),
            KeyCode::Char('j'),
            KeyCode::Char('G'),
        ] {
            let before = snapshot(&app);
            press(&mut app, code);
            assert_eq!(snapshot(&app), before, "{code:?}");
        }
        keys(&mut app, "v");
        assert_eq!(app.status, Some("Compact view"), "v still works");

        // Keys with no meaning in a profile, on both tabs.
        for tab in ["", "t"] {
            let mut app = App::new();
            keys(&mut app, "u");
            keys(&mut app, tab);
            keys(&mut app, "j");
            for code in [
                KeyCode::Char('u'),
                KeyCode::Char('h'),
                KeyCode::Char('J'),
                KeyCode::Char('1'),
                KeyCode::Char('2'),
                KeyCode::Char('3'),
                KeyCode::Char('4'),
                KeyCode::Tab,
                KeyCode::Char('['),
                KeyCode::Char(']'),
                KeyCode::Char('/'),
                KeyCode::Char('r'),
                KeyCode::Char('n'),
                KeyCode::Char('p'),
                KeyCode::Char(' '),
                KeyCode::Char('x'),
                KeyCode::Left,
                KeyCode::Delete,
            ] {
                let before = snapshot(&app);
                press(&mut app, code);
                assert_eq!(snapshot(&app), before, "{tab:?} {code:?}");
            }
            ctrl_c(&mut app);
            assert!(app.should_quit, "Ctrl-C quits");
        }
    }

    #[test]
    fn going_back_lands_on_the_feed_exactly() {
        for back in [KeyCode::Esc, KeyCode::Char('q'), KeyCode::Backspace] {
            let mut app = App::new();
            // A group feed, sorted by Top, with a kept search, in Compact.
            go_to(&mut app, Feed::Group(0));
            keys(&mut app, "3/e\nvjj");
            app.offset = 1;
            let before = back_state(&app);
            let selected = app.selected_post().unwrap().author;
            keys(&mut app, "u");
            assert_eq!(profile(&app).author, selected);
            // Votes, both tabs, a post opened and back.
            keys(&mut app, "atjjt\nq");
            assert_eq!(app.mode, Mode::Profile);
            press(&mut app, back);
            assert_eq!(app.mode, Mode::Feed, "{back:?}");
            assert_eq!(app.profile, None);
            assert_eq!(back_state(&app), before, "{back:?}");
            assert!(!app.should_quit);
        }
    }

    #[test]
    fn unsaving_from_a_profile_keeps_the_card_in_saved_until_the_next_rebuild() {
        let mut app = App::new();
        keys(&mut app, "sjs");
        go_to(&mut app, Feed::Saved);
        assert_eq!(app.view.len(), 2);
        let view = app.view.clone();
        keys(&mut app, "us");
        assert_eq!(app.status, Some("Post unsaved"));
        keys(&mut app, "\x1b");
        assert_eq!((app.view.clone(), app.selected), (view, 0), "not rebuilt");
        assert!(!app.selected_post().unwrap().saved);
        keys(&mut app, "][");
        assert_eq!(app.view.len(), 1, "gone at the next rebuild");
    }

    #[test]
    fn going_back_lands_on_the_post_view_exactly() {
        let mut app = App::new();
        // Collapse lin's comment, find "next" (dana's reply to marco), and
        // scroll.
        keys(&mut app, "\nnnn\n/next\njj");
        assert_eq!(app.thread.focus, Some(vec![0, 0]));
        assert_eq!(app.mode, Mode::Post { scroll: 2 });
        let (mode, thread, find) = (app.mode, app.thread.clone(), app.find.clone());
        assert!(find.is_some());
        let feed = back_state(&app);

        keys(&mut app, "u");
        assert_eq!(profile(&app).author, "dana_k");
        // Open another post from the profile, and come back.
        keys(&mut app, "tG\nnn\x1b\x1b");
        assert_eq!(app.mode, Mode::Profile);
        keys(&mut app, "q");
        assert_eq!(
            (app.mode, &app.thread, &app.find),
            (mode, &thread, &find),
            "the same post view"
        );
        assert_eq!(app.profile, None);
        assert_eq!(back_state(&app), feed);
        assert_eq!(app.shown_index(), Some(app.view[0]));

        // From there, Esc clears the find, unfocuses, then goes to the feed.
        keys(&mut app, "\x1b");
        assert_eq!(
            (app.find.clone(), app.thread.focus.clone()),
            (None, Some(vec![0, 0]))
        );
        keys(&mut app, "\x1b");
        assert_eq!(app.thread.focus, None);
        keys(&mut app, "\x1b");
        assert_eq!(app.mode, Mode::Feed);
    }

    #[test]
    fn u_in_a_post_opened_from_a_profile_replaces_it_and_keeps_the_return_point() {
        for from_post in [false, true] {
            let mut app = App::new();
            if from_post {
                keys(&mut app, "\nj");
            }
            let origin_mode = app.mode;
            keys(&mut app, "ut\n");
            // On "Next goal", dana's reply to marco: `p` focuses marco.
            keys(&mut app, "p");
            assert_eq!(app.thread.focus, Some(vec![0]));
            keys(&mut app, "u");
            assert_eq!(app.mode, Mode::Profile);
            assert_eq!(profile(&app).author, "marco_p");
            assert_eq!(profile(&app).tab, ProfileTab::Posts);
            assert_eq!(profile(&app).open, None);
            let origin = profile(&app).origin.clone();
            assert_eq!(origin == Origin::Feed, !from_post);

            // The same author again: fresh too.
            keys(&mut app, "t\nu");
            assert_eq!(profile(&app).author, "marco_p");
            assert_eq!(profile(&app).tab, ProfileTab::Posts);
            assert_eq!(profile(&app).comments, Spot::default());
            assert_eq!(profile(&app).origin, origin);

            keys(&mut app, "q");
            assert_eq!(app.mode, origin_mode, "the first return point");
            assert_eq!(app.profile, None);
            if from_post {
                assert_eq!(app.thread, Thread::default());
                assert_eq!(app.shown_index(), Some(app.view[0]));
            }
        }
    }

    #[test]
    fn a_reply_from_a_profile_keeps_the_selected_comment_after_the_path_shift() {
        // dana's "They are resting now." is lin's first reply; a reply to lin
        // goes before it and pushes it to [1, 1].
        let mut app = App::new();
        let dead = post_at(&app, "We deleted");
        keys(&mut app, "utj");
        assert_eq!(app.profile_entry(), Some(Entry::Comment(dead, vec![1, 0])));
        keys(&mut app, "\np");
        assert_eq!(app.thread.focus, Some(vec![1]));
        keys(&mut app, "rhi\n");
        assert_eq!(app.status, Some("Reply posted"));
        assert_eq!(
            app.posts[dead].comments[1].replies[1].body,
            "They are resting now."
        );
        keys(&mut app, "q");
        assert_eq!(app.mode, Mode::Profile);
        assert_eq!(profile(&app).comments.selected, 1);
        assert_eq!(
            app.profile_entry(),
            Some(Entry::Comment(dead, vec![1, 1])),
            "still dana's comment, at its shifted path"
        );
        keys(&mut app, "\n");
        assert_eq!(app.thread.focus, Some(vec![1, 1]));

        // In u/you's profile, a reply before your selected comment comes
        // first in the list too (both just now, the same post, pre-order).
        let mut app = App::new();
        keys(&mut app, "\nnnnrfirst\n");
        assert_eq!(app.thread.focus, Some(vec![1, 0]));
        keys(&mut app, "u");
        assert_eq!(profile(&app).author, "you");
        keys(&mut app, "t");
        assert_eq!(profile_bodies(&app, "you"), ["first"]);
        keys(&mut app, "\np");
        assert_eq!(app.thread.focus, Some(vec![1]));
        keys(&mut app, "rsecond\n");
        keys(&mut app, "\x1b\x1b");
        assert_eq!(app.mode, Mode::Profile);
        assert_eq!(profile_bodies(&app, "you"), ["second", "first"]);
        assert_eq!(profile(&app).comments.selected, 1, "still on \"first\"");
        assert_eq!(app.profile_entry(), Some(Entry::Comment(dead, vec![1, 1])));
        assert_eq!(app.karma_of("you").comments, 2);

        // The post view the profile was opened from follows the shift too.
        keys(&mut app, "q");
        assert_eq!(app.mode, Mode::Post { scroll: 0 });
        assert_eq!(app.thread.focus, Some(vec![1, 1]), "still on \"first\"");
        assert_eq!(
            comment(&app.posts[dead].comments, &[1, 1]).unwrap().body,
            "first"
        );
    }

    #[test]
    fn the_mouse_in_a_profile() {
        let mut app = App::new();
        keys(&mut app, "]]");
        assert_eq!(app.feed, Feed::All);
        let feed = back_state(&app);
        // comms_team's two posts.
        keys(&mut app, "/u/comms\nu");
        let feed_with_search = back_state(&app);
        let hackathon = post_at(&app, "Hackathon 2026");
        let building = post_at(&app, "New building");

        click_target(&mut app, Target::Vote(1, Vote::Up));
        assert_eq!(profile(&app).posts.selected, 1);
        assert_eq!(app.posts[building].vote, Vote::Up);
        click_target(&mut app, Target::Save(0));
        assert_eq!(profile(&app).posts.selected, 0);
        assert!(app.posts[hackathon].saved);
        assert_eq!(app.status, Some("Post saved"));
        keys(&mut app, "x");
        // Stale or out of place: nothing.
        for target in [
            Target::Card(2),
            Target::Vote(2, Vote::Up),
            Target::Save(2),
            Target::Entry(0),
            Target::Author(0),
            Target::Sort(Sort::New),
            Target::Density,
            Target::Feed(Feed::Home),
            Target::Search,
            Target::Comment(vec![0]),
            Target::Reply(vec![0]),
        ] {
            let before = snapshot(&app);
            click_target(&mut app, target.clone());
            assert_eq!(snapshot(&app), before, "{target:?}");
        }
        click_target(&mut app, Target::Card(1));
        assert_eq!(app.shown_index(), Some(building));
        assert!(app.posts[building].read);
        keys(&mut app, "q");

        click_target(&mut app, Target::Tab(ProfileTab::Comments));
        assert_eq!(profile(&app).tab, ProfileTab::Comments);
        for target in [
            Target::Card(0),
            Target::Vote(0, Vote::Up),
            Target::Save(0),
            Target::Entry(1),
        ] {
            let before = snapshot(&app);
            click_target(&mut app, target.clone());
            assert_eq!(snapshot(&app), before, "{target:?}");
        }
        click_target(&mut app, Target::Entry(0));
        assert_eq!(app.shown_index(), Some(building));
        assert_eq!(app.thread.focus, Some(vec![0, 0]));
        keys(&mut app, "\x1b\x1b");
        click_target(&mut app, Target::Tab(ProfileTab::Posts));
        assert_eq!(profile(&app).tab, ProfileTab::Posts);
        keys(&mut app, "q");
        assert_eq!(back_state(&app), feed_with_search);
        assert_ne!(feed, feed_with_search);

        // With the help open, a click outside only closes it.
        keys(&mut app, "u?");
        let before = snapshot(&app);
        click_target(&mut app, Target::Card(0));
        assert_eq!(app.help, None);
        app.help = Some(Help::default());
        assert_eq!(snapshot(&app), before);
    }

    // ---- Editing and deleting your comments ----

    fn mine(body: &str) -> Comment {
        Comment::yours(body.to_owned())
    }

    /// A post whose tree mixes seeded comments and yours, in display order:
    /// a, one (yours), one-a (yours, under one), b, two (yours), three
    /// (yours), three-a and three-b (yours, under three), f. Seeded bodies
    /// are all "seed text", so no `o` and no `three` in them.
    fn edit_sample() -> App {
        let c = |author, score| data::c(author, score, 1, "seed text");
        let mut thread = post(0, 50, 1, "thread");
        thread.comment_count = 20;
        thread.comments = vec![
            c("a", 10).with(vec![mine("one").with(vec![mine("one-a")]), c("b", 20)]),
            mine("two"),
            mine("three").with(vec![mine("three-a"), mine("three-b")]),
            c("f", 60),
        ];
        App::with_data(vec![group("Joined", true)], vec![thread])
    }

    /// Your comments by body, seeded ones by author, stubs as `[deleted]`.
    fn name(comment: &Comment) -> String {
        if comment.deleted {
            "[deleted]".to_owned()
        } else if comment.mine {
            comment.body.to_string()
        } else {
            comment.author.to_owned()
        }
    }

    /// The whole tree of the shown post in pre-order, one space per level.
    fn outline(app: &App) -> Vec<String> {
        fn walk(comments: &[Comment], depth: usize, out: &mut Vec<String>) {
            for comment in comments {
                out.push(format!("{}{}", " ".repeat(depth), name(comment)));
                walk(&comment.replies, depth + 1, out);
            }
        }
        let mut out = Vec::new();
        walk(&app.shown_post().unwrap().comments, 0, &mut out);
        out
    }

    fn focus_name(app: &App) -> Option<String> {
        app.focused_comment().map(name)
    }

    fn visible_names(app: &App) -> Vec<String> {
        app.thread
            .visible(&app.shown_post().unwrap().comments)
            .iter()
            .map(|s| name(s.comment))
            .collect()
    }

    /// `··· N more comments`: the count minus the comments in the tree.
    fn more(app: &App) -> u32 {
        let post = app.shown_post().unwrap();
        post.comment_count - post.comments.iter().map(Comment::total).sum::<u32>()
    }

    /// Opens the post if needed and focuses the `n`th visible comment.
    fn focus_nth(app: &mut App, n: usize) {
        if app.mode == Mode::Feed {
            press(app, KeyCode::Enter);
        }
        unfocus(app);
        for _ in 0..n {
            press(app, KeyCode::Char('n'));
        }
    }

    /// `D`, then `y`.
    fn delete(app: &mut App) {
        press(app, KeyCode::Char('D'));
        assert_eq!(app.deleting, app.thread.focus, "D asks about the focus");
        press(app, KeyCode::Char('y'));
        assert_eq!(app.deleting, None);
    }

    fn outline_of(names: &[&str]) -> Vec<String> {
        names.iter().map(|n| n.to_string()).collect()
    }

    #[test]
    fn e_opens_the_composer_on_your_comment_prefilled() {
        let mut app = edit_sample();
        focus_nth(&mut app, 5);
        assert_eq!(focus_name(&app).as_deref(), Some("two"));
        app.mode = Mode::Post { scroll: 4 };
        app.thread.reveal = false;
        press(&mut app, KeyCode::Char('e'));
        assert_eq!(
            app.mode,
            Mode::Compose {
                scroll: 4,
                restore: 4
            }
        );
        assert!(app.editing);
        assert_eq!(app.draft, "two", "the current body, the cursor at its end");
        assert!(app.thread.reveal, "it reveals the focused header, like r");
        assert_eq!(app.thread.focus, Some(vec![1]));
        // It types like the reply composer: every printable key, none acting.
        press_str(&mut app, "!qaz");
        assert_eq!(app.draft, "two!qaz");
        assert!(!app.should_quit);
        assert_eq!(at(&app, &[1]).score, 1);
        press(&mut app, KeyCode::Backspace);
        assert_eq!(app.draft, "two!qa");
        // The 500-char limit counts the prefilled text.
        app.draft = "x".repeat(MAX_COMMENT_CHARS - 1);
        press_str(&mut app, "yz");
        assert_eq!(app.draft.chars().count(), MAX_COMMENT_CHARS);
        assert!(app.draft.ends_with('y'));
        // `r` afterwards opens an empty reply composer, not an editor.
        press(&mut app, KeyCode::Esc);
        press(&mut app, KeyCode::Char('r'));
        assert!(!app.editing);
        assert_eq!(app.draft, "");
    }

    #[test]
    fn an_edit_replaces_the_body_and_marks_the_comment_edited() {
        let mut app = edit_sample();
        focus_nth(&mut app, 6);
        assert_eq!(focus_name(&app).as_deref(), Some("three"));
        press(&mut app, KeyCode::Enter);
        press(&mut app, KeyCode::Char('z'));
        let before = at(&app, &[2]).clone();
        assert_eq!((before.score, before.vote), (-1, Vote::Down));
        let count = app.posts[0].comment_count;
        press(&mut app, KeyCode::Char('e'));
        for _ in 0..5 {
            press(&mut app, KeyCode::Backspace);
        }
        press_str(&mut app, "  three, edited  ");
        press(&mut app, KeyCode::Enter);
        let after = at(&app, &[2]);
        assert_eq!(after.body, "three, edited", "trimmed");
        assert!(after.edited && after.mine && !after.deleted);
        assert_eq!((after.score, after.vote), (-1, Vote::Down));
        assert_eq!(after.hours_ago, before.hours_ago);
        assert_eq!(after.replies.len(), 2);
        assert_eq!(app.status, Some("Comment edited"));
        assert_eq!(app.thread.focus, Some(vec![2]), "the focus stays");
        assert!(app.thread.collapsed.contains(&vec![2]), "still collapsed");
        assert!(matches!(app.mode, Mode::Post { .. }));
        assert!(!app.editing && app.draft.is_empty());
        assert_eq!(app.posts[0].comment_count, count);
        assert_eq!(
            outline(&app),
            outline_of(&[
                "a",
                " one",
                "  one-a",
                " b",
                "two",
                "three, edited",
                " three-a",
                " three-b",
                "f"
            ]),
            "nothing inserted or moved"
        );
        // Edited again, it stays edited.
        press(&mut app, KeyCode::Char('e'));
        assert_eq!(app.draft, "three, edited");
        press_str(&mut app, "!");
        press(&mut app, KeyCode::Enter);
        assert_eq!(at(&app, &[2]).body, "three, edited!");
    }

    #[test]
    fn an_unchanged_or_blank_edit_changes_nothing() {
        let mut app = edit_sample();
        focus_nth(&mut app, 5);
        // Unchanged: the composer closes, and nothing changes.
        press(&mut app, KeyCode::Char('e'));
        press(&mut app, KeyCode::Enter);
        assert!(matches!(app.mode, Mode::Post { .. }));
        assert!(!at(&app, &[1]).edited && !app.editing);
        assert_eq!(app.status, None);
        // The same once trimmed.
        press(&mut app, KeyCode::Char('e'));
        press_str(&mut app, "   ");
        press(&mut app, KeyCode::Enter);
        assert!(matches!(app.mode, Mode::Post { .. }));
        assert!(!at(&app, &[1]).edited);
        assert_eq!(app.status, None);
        // Blank: nothing, and the composer stays open.
        press(&mut app, KeyCode::Char('e'));
        for _ in 0..3 {
            press(&mut app, KeyCode::Backspace);
        }
        press(&mut app, KeyCode::Enter);
        assert!(matches!(app.mode, Mode::Compose { .. }) && app.editing);
        press_str(&mut app, " \u{a0} ");
        press(&mut app, KeyCode::Enter);
        assert!(matches!(app.mode, Mode::Compose { .. }) && app.editing);
        assert_eq!(app.draft, " \u{a0} ");
        assert_eq!(at(&app, &[1]).body, "two");
        assert!(!at(&app, &[1]).edited);
    }

    #[test]
    fn esc_from_the_edit_composer_restores_the_scroll_and_the_comment() {
        let mut app = edit_sample();
        focus_nth(&mut app, 5);
        app.mode = Mode::Post { scroll: 7 };
        press(&mut app, KeyCode::Char('e'));
        // As if the first frame had scrolled to keep the header visible.
        app.mode = Mode::Compose {
            scroll: 2,
            restore: 7,
        };
        press_str(&mut app, " changed");
        press(&mut app, KeyCode::Esc);
        assert_eq!(app.mode, Mode::Post { scroll: 7 });
        assert_eq!(at(&app, &[1]).body, "two");
        assert!(!at(&app, &[1]).edited);
        assert!(!app.editing && app.draft.is_empty() && !app.thread.reveal);
        assert_eq!(app.thread.focus, Some(vec![1]));
        assert_eq!(app.status, None);
    }

    #[test]
    fn e_and_d_refuse_someone_elses_comment_and_do_nothing_unfocused() {
        let mut app = edit_sample();
        focus_nth(&mut app, 1);
        assert_eq!(focus_name(&app).as_deref(), Some("a"));
        let tree = outline(&app);
        press(&mut app, KeyCode::Char('e'));
        assert_eq!(app.status, Some("You can only edit your own comments"));
        assert!(matches!(app.mode, Mode::Post { .. }) && !app.editing);
        press(&mut app, KeyCode::Char('D'));
        assert_eq!(app.status, Some("You can only delete your own comments"));
        assert_eq!(app.deleting, None);
        press(&mut app, KeyCode::Char('y'));
        assert_eq!(outline(&app), tree);
        unfocus(&mut app);
        for key in ['e', 'D', 'y'] {
            press(&mut app, KeyCode::Char(key));
            assert_eq!(app.status, None, "{key}");
            assert!(matches!(app.mode, Mode::Post { .. }), "{key}");
            assert_eq!(app.deleting, None, "{key}");
        }
        assert_eq!(outline(&app), tree);
    }

    #[test]
    fn d_asks_first_and_only_y_deletes() {
        let mut app = edit_sample();
        focus_nth(&mut app, 5);
        let tree = outline(&app);
        press(&mut app, KeyCode::Char('D'));
        assert_eq!(app.deleting, Some(vec![1]));
        assert_eq!(app.status, None);
        assert_eq!(outline(&app), tree, "nothing yet");
        // Any other key cancels and does nothing else.
        for code in [
            KeyCode::Char('n'),
            KeyCode::Char('q'),
            KeyCode::Esc,
            KeyCode::Char('Y'),
            KeyCode::Char('a'),
            KeyCode::Enter,
            KeyCode::Char('?'),
        ] {
            app.mode = Mode::Post { scroll: 3 };
            if app.deleting.is_none() {
                press(&mut app, KeyCode::Char('D'));
            }
            press(&mut app, code);
            assert_eq!(app.deleting, None, "{code:?}");
            assert_eq!(app.mode, Mode::Post { scroll: 3 }, "{code:?}");
            assert_eq!(app.thread.focus, Some(vec![1]), "{code:?}");
            assert!(app.thread.collapsed.is_empty(), "{code:?}");
            assert_eq!(at(&app, &[1]).score, 1, "{code:?}");
            assert_eq!(app.help, None, "{code:?}");
            assert_eq!(outline(&app), tree, "{code:?}");
        }
        // Ctrl-Y isn't `y`.
        press(&mut app, KeyCode::Char('D'));
        app.on_key(KeyEvent::new(KeyCode::Char('y'), KeyModifiers::CONTROL));
        assert_eq!((app.deleting.clone(), outline(&app)), (None, tree.clone()));
        // So do a click and a wheel notch.
        app.hits = Some(Hits::default());
        press(&mut app, KeyCode::Char('D'));
        mouse(&mut app, MouseEventKind::ScrollDown, 1, 1);
        assert_eq!(app.deleting, None);
        assert_eq!(app.mode, Mode::Post { scroll: 3 }, "the wheel only cancels");
        press(&mut app, KeyCode::Char('D'));
        click_target(&mut app, Target::Comment(vec![3]));
        assert_eq!(app.deleting, None);
        assert_eq!(app.thread.focus, Some(vec![1]), "the click only cancels");
        assert_eq!(outline(&app), tree);
        // Ignored mouse events don't answer.
        press(&mut app, KeyCode::Char('D'));
        mouse(&mut app, MouseEventKind::Moved, 1, 1);
        assert_eq!(app.deleting, Some(vec![1]));
        // `y` deletes.
        press(&mut app, KeyCode::Char('y'));
        assert_eq!(app.status, Some("Comment deleted"));
        assert!(!outline(&app).contains(&"two".to_owned()));
        // Ctrl-C still quits while asking.
        let mut app = edit_sample();
        focus_nth(&mut app, 5);
        press(&mut app, KeyCode::Char('D'));
        ctrl_c(&mut app);
        assert!(app.should_quit);
    }

    #[test]
    fn deleting_a_leaf_removes_it_and_closes_the_gap() {
        let mut app = edit_sample();
        focus_nth(&mut app, 6);
        press(&mut app, KeyCode::Enter);
        assert_eq!(app.thread.collapsed, HashSet::from([vec![2]]));
        press(&mut app, KeyCode::Char('p'));
        assert_eq!(focus_name(&app).as_deref(), Some("two"));
        let (count, hidden) = (app.posts[0].comment_count, more(&app));
        app.thread.reveal = false;
        delete(&mut app);
        assert_eq!(
            outline(&app),
            outline_of(&[
                "a", " one", "  one-a", " b", "three", " three-a", " three-b", "f"
            ])
        );
        assert_eq!(app.posts[0].comment_count, count - 1);
        assert_eq!(more(&app), hidden, "N more comments is the same");
        assert_eq!(
            app.thread.collapsed,
            HashSet::from([vec![1]]),
            "three moved up and is still collapsed"
        );
        assert_eq!(at(&app, &[2]).author, "f");
        // The focus goes to the next sibling, which took its place.
        assert_eq!(app.thread.focus, Some(vec![1]));
        assert_eq!(focus_name(&app).as_deref(), Some("three"));
        assert!(app.thread.reveal, "revealed once, like n/p");
        assert_eq!(app.status, Some("Comment deleted"));
        assert_eq!(
            visible_names(&app),
            outline_of(&["a", "one", "one-a", "b", "three", "f"])
        );
        // `n` and votes reach the comments meant.
        press(&mut app, KeyCode::Char('n'));
        press(&mut app, KeyCode::Char('a'));
        assert_eq!((at(&app, &[2]).author, at(&app, &[2]).score), ("f", 61));
    }

    #[test]
    fn deleting_a_comment_with_replies_leaves_a_stub() {
        let mut app = edit_sample();
        focus_nth(&mut app, 6);
        let (count, hidden) = (app.posts[0].comment_count, more(&app));
        app.thread.reveal = false;
        delete(&mut app);
        let stub = at(&app, &[2]);
        assert!(stub.deleted && stub.body.is_empty() && stub.mine);
        assert_eq!(stub.replies.len(), 2);
        assert_eq!(app.posts[0].comment_count, count, "nothing removed");
        assert_eq!(more(&app), hidden);
        assert_eq!(app.thread.focus, Some(vec![2]), "the stub keeps the focus");
        assert_eq!(app.status, Some("Comment deleted"));
        assert_eq!(
            outline(&app),
            outline_of(&[
                "a",
                " one",
                "  one-a",
                " b",
                "two",
                "[deleted]",
                " three-a",
                " three-b",
                "f"
            ])
        );
    }

    #[test]
    fn a_stub_left_with_no_replies_goes_too() {
        let mut app = edit_sample();
        let (count, hidden) = (app.posts[0].comment_count, more(&app));
        // one, which has a reply, becomes a stub; then deleting the reply
        // removes both, and the focus goes to b, which took the stub's place.
        focus_nth(&mut app, 2);
        delete(&mut app);
        assert_eq!(focus_name(&app).as_deref(), Some("[deleted]"));
        press(&mut app, KeyCode::Char('n'));
        assert_eq!(focus_name(&app).as_deref(), Some("one-a"));
        delete(&mut app);
        assert_eq!(app.posts[0].comment_count, count - 2);
        assert_eq!(more(&app), hidden);
        assert_eq!(app.thread.focus, Some(vec![0, 0]));
        assert_eq!(focus_name(&app).as_deref(), Some("b"));
        assert_eq!(
            outline(&app),
            outline_of(&["a", " b", "two", "three", " three-a", " three-b", "f"])
        );

        // Up several levels: x and y are stubs, deleting z removes all
        // three, and the focus goes to the previous sibling.
        let mut thread = post(0, 50, 1, "chain");
        thread.comment_count = 10;
        thread.comments = vec![
            data::c("s", 5, 1, "seed text"),
            mine("x").with(vec![mine("y").with(vec![mine("z")])]),
        ];
        let mut app = App::with_data(vec![group("Joined", true)], vec![thread]);
        focus_nth(&mut app, 2);
        delete(&mut app);
        press(&mut app, KeyCode::Char('n'));
        delete(&mut app);
        press(&mut app, KeyCode::Char('n'));
        assert_eq!(focus_name(&app).as_deref(), Some("z"));
        assert_eq!(
            outline(&app),
            outline_of(&["s", "[deleted]", " [deleted]", "  z"])
        );
        delete(&mut app);
        assert_eq!(outline(&app), outline_of(&["s"]));
        assert_eq!(app.posts[0].comment_count, 7);
        assert_eq!(app.thread.focus, Some(vec![0]));
    }

    #[test]
    fn the_focus_after_a_delete_goes_next_then_previous_then_to_the_parent() {
        // The next sibling is checked in `deleting_a_leaf_...`.
        let mut app = edit_sample();
        focus_nth(&mut app, 8);
        assert_eq!(focus_name(&app).as_deref(), Some("three-b"));
        delete(&mut app);
        assert_eq!(app.thread.focus, Some(vec![2, 0]), "the previous sibling");
        assert_eq!(focus_name(&app).as_deref(), Some("three-a"));

        let mut app = edit_sample();
        focus_nth(&mut app, 3);
        assert_eq!(focus_name(&app).as_deref(), Some("one-a"));
        delete(&mut app);
        assert_eq!(app.thread.focus, Some(vec![0, 0]), "the parent");
        assert_eq!(focus_name(&app).as_deref(), Some("one"));

        // The post's last comment: nothing is focused.
        let mut thread = post(0, 50, 1, "solo");
        thread.comment_count = 1;
        thread.comments = vec![mine("solo")];
        let mut app = App::with_data(vec![group("Joined", true)], vec![thread]);
        focus_nth(&mut app, 1);
        delete(&mut app);
        assert_eq!(app.thread.focus, None);
        assert!(app.posts[0].comments.is_empty());
        assert_eq!(app.posts[0].comment_count, 0);
        assert_eq!(app.status, Some("Comment deleted"));
        // And the comment keys do nothing on the empty post.
        for key in ['n', 'p', 'e', 'D', 'y'] {
            press(&mut app, KeyCode::Char(key));
        }
        assert_eq!(
            (app.thread.focus.clone(), app.deleting.clone()),
            (None, None)
        );
    }

    #[test]
    fn a_stub_refuses_votes_replies_edits_deletes_and_its_profile() {
        let mut app = edit_sample();
        focus_nth(&mut app, 6);
        delete(&mut app);
        let before = format!("{:?}", app.posts);
        for key in ['a', 'z', 'r', 'e', 'D', 'u'] {
            press(&mut app, KeyCode::Char(key));
            assert_eq!(app.status, Some(DELETED), "{key}");
            assert!(matches!(app.mode, Mode::Post { .. }), "{key}");
            assert_eq!(app.profile, None, "{key}");
            assert_eq!(app.deleting, None, "{key}");
            assert!(!app.editing, "{key}");
            assert_eq!(format!("{:?}", app.posts), before, "{key}");
        }
        // It is focused by `n`/`p` and collapses like any comment.
        press(&mut app, KeyCode::Char('n'));
        assert_eq!(focus_name(&app).as_deref(), Some("three-a"));
        press(&mut app, KeyCode::Char('p'));
        assert_eq!(focus_name(&app).as_deref(), Some("[deleted]"));
        press(&mut app, KeyCode::Enter);
        assert!(app.thread.collapsed.contains(&vec![2]));
        assert_eq!(
            visible_names(&app),
            outline_of(&["a", "one", "one-a", "b", "two", "[deleted]", "f"])
        );
        press(&mut app, KeyCode::Char('n'));
        assert_eq!(focus_name(&app).as_deref(), Some("f"));
        press(&mut app, KeyCode::Char('p'));
        press(&mut app, KeyCode::Enter);
        assert_eq!(visible_names(&app).len(), 9);
        // A click on its header focuses it, and collapses it once focused.
        unfocus(&mut app);
        click_target(&mut app, Target::Comment(vec![2]));
        assert_eq!(app.thread.focus, Some(vec![2]));
        click_target(&mut app, Target::Comment(vec![2]));
        assert!(app.thread.collapsed.contains(&vec![2]));
        // A stub is never saved: `s` does nothing, not even toast.
        let before = format!("{:?}", app.posts);
        press(&mut app, KeyCode::Char('s'));
        assert_eq!(app.status, None);
        assert_eq!(format!("{:?}", app.posts), before);
        // And `m` still acts on the post.
        press(&mut app, KeyCode::Char('m'));
        assert_eq!(app.status, Some("Marked unread"));
    }

    #[test]
    fn a_delete_in_a_post_opened_from_a_profile_keeps_the_post_view_it_came_from() {
        // The kept focus is on another comment: it follows its comment.
        let mut app = edit_sample();
        focus_nth(&mut app, 6);
        press(&mut app, KeyCode::Enter);
        press(&mut app, KeyCode::Char('n'));
        assert_eq!(focus_name(&app).as_deref(), Some("f"));
        press(&mut app, KeyCode::Char('u'));
        assert_eq!(profile(&app).author, "f");
        press(&mut app, KeyCode::Char('t'));
        press(&mut app, KeyCode::Enter);
        assert_eq!(focus_name(&app).as_deref(), Some("f"));
        for _ in 0..4 {
            press(&mut app, KeyCode::Char('p'));
        }
        assert_eq!(focus_name(&app).as_deref(), Some("two"));
        delete(&mut app);
        assert_eq!(app.posts[0].comments.len(), 3);
        press(&mut app, KeyCode::Char('q'));
        assert_eq!(app.mode, Mode::Profile);
        assert_eq!(profile(&app).comments.selected, 0);
        assert_eq!(
            app.profile_comments("f"),
            vec![(0, vec![2])],
            "the same list"
        );
        press(&mut app, KeyCode::Char('q'));
        assert!(matches!(app.mode, Mode::Post { .. }));
        assert_eq!(app.thread.focus, Some(vec![2]));
        assert_eq!(focus_name(&app).as_deref(), Some("f"));
        assert_eq!(app.thread.collapsed, HashSet::from([vec![1]]));
        assert_eq!(collapsed_names(&app), ["three"]);

        // The kept focus is on the comment deleted: it moves by the rule.
        let mut app = edit_sample();
        focus_nth(&mut app, 5);
        press(&mut app, KeyCode::Char('u'));
        assert_eq!(profile(&app).author, "you");
        press(&mut app, KeyCode::Char('t'));
        press(&mut app, KeyCode::Char('j'));
        press(&mut app, KeyCode::Char('j'));
        press(&mut app, KeyCode::Enter);
        assert_eq!(focus_name(&app).as_deref(), Some("two"));
        delete(&mut app);
        assert_eq!(focus_name(&app).as_deref(), Some("three"));
        press(&mut app, KeyCode::Char('q'));
        assert_eq!(profile(&app).comments.selected, 2, "the entry after two");
        assert!(matches!(app.profile_entry(), Some(Entry::Comment(0, path)) if path == [1]));
        press(&mut app, KeyCode::Char('q'));
        assert_eq!(app.thread.focus, Some(vec![1]));
        assert_eq!(focus_name(&app).as_deref(), Some("three"));
        assert!(app.thread.reveal, "a moved kept focus is revealed");
    }

    fn collapsed_names(app: &App) -> Vec<String> {
        app.thread
            .visible(&app.shown_post().unwrap().comments)
            .iter()
            .filter(|s| s.collapsed)
            .map(|s| name(s.comment))
            .collect()
    }

    fn your_entries(app: &App) -> Vec<String> {
        app.profile_comments(YOU_FOR_TESTS)
            .iter()
            .map(|(i, path)| name(comment(&app.posts[*i].comments, path).unwrap()))
            .collect()
    }

    const YOU_FOR_TESTS: &str = data::YOU;

    #[test]
    fn your_comments_tab_keeps_its_place_across_deletes() {
        let mut app = edit_sample();
        focus_nth(&mut app, 5);
        press(&mut app, KeyCode::Char('u'));
        press(&mut app, KeyCode::Char('t'));
        assert_eq!(
            your_entries(&app),
            ["one", "one-a", "two", "three", "three-a", "three-b"]
        );
        press(&mut app, KeyCode::Char('G'));
        // As if the renderer had scrolled to three.
        app.profile.as_mut().unwrap().comments.offset = 3;
        // An edit shows the new text there.
        press(&mut app, KeyCode::Enter);
        assert_eq!(focus_name(&app).as_deref(), Some("three-b"));
        press(&mut app, KeyCode::Char('e'));
        press_str(&mut app, "!");
        press(&mut app, KeyCode::Enter);
        // A delete before the selection: it stays on three-b, and the
        // scroll on three.
        for _ in 0..3 {
            press(&mut app, KeyCode::Char('p'));
        }
        assert_eq!(focus_name(&app).as_deref(), Some("two"));
        delete(&mut app);
        press(&mut app, KeyCode::Char('q'));
        assert_eq!(
            your_entries(&app),
            ["one", "one-a", "three", "three-a", "three-b!"]
        );
        assert_eq!(
            profile(&app).comments,
            Spot {
                selected: 4,
                offset: 2
            }
        );
        // The selected entry deleted: the new last one is selected.
        press(&mut app, KeyCode::Enter);
        delete(&mut app);
        press(&mut app, KeyCode::Char('q'));
        assert_eq!(your_entries(&app), ["one", "one-a", "three", "three-a"]);
        assert_eq!(
            profile(&app).comments,
            Spot {
                selected: 3,
                offset: 2
            }
        );
        // A stub leaves the list: the entry that took its index is selected.
        press(&mut app, KeyCode::Char('k'));
        press(&mut app, KeyCode::Enter);
        assert_eq!(focus_name(&app).as_deref(), Some("three"));
        delete(&mut app);
        press(&mut app, KeyCode::Char('q'));
        assert_eq!(your_entries(&app), ["one", "one-a", "three-a"]);
        assert_eq!(
            profile(&app).comments,
            Spot {
                selected: 2,
                offset: 2
            }
        );
        let karma = app.karma_of(YOU_FOR_TESTS);
        assert_eq!((karma.comments, karma.comment), (3, 3), "no stub counted");
        // The stub's last reply takes it along; the scroll is clamped.
        press(&mut app, KeyCode::Enter);
        assert_eq!(focus_name(&app).as_deref(), Some("three-a"));
        delete(&mut app);
        assert_eq!(focus_name(&app).as_deref(), Some("f"));
        press(&mut app, KeyCode::Char('q'));
        assert_eq!(your_entries(&app), ["one", "one-a"]);
        assert_eq!(
            profile(&app).comments,
            Spot {
                selected: 1,
                offset: 1
            }
        );
        // Down to an empty tab.
        for _ in 0..2 {
            press(&mut app, KeyCode::Enter);
            delete(&mut app);
            press(&mut app, KeyCode::Char('q'));
        }
        assert!(app.profile_entries().is_empty());
        assert_eq!(profile(&app).comments, Spot::default());
        press(&mut app, KeyCode::Enter);
        assert_eq!(app.mode, Mode::Profile, "nothing to open");
        // Other people's profiles list the same comments, at their new paths.
        assert_eq!(app.profile_comments("f"), vec![(0, vec![1])]);
        assert_eq!(app.profile_comments("b"), vec![(0, vec![0, 0])]);
    }

    #[test]
    fn the_find_follows_edits_and_deletes() {
        // An edited comment matches by its new text.
        let mut app = edit_sample();
        focus_nth(&mut app, 5);
        press(&mut app, KeyCode::Char('/'));
        press_str(&mut app, "zebra");
        press(&mut app, KeyCode::Enter);
        assert_eq!(app.find, None, "no match yet");
        press(&mut app, KeyCode::Char('e'));
        press_str(&mut app, " zebra");
        press(&mut app, KeyCode::Enter);
        unfocus(&mut app);
        find_and_keep(&mut app, "zebra");
        assert_eq!(app.thread.focus, Some(vec![1]));
        assert_eq!(app.match_number(), (1, 1));
        // An edit that takes the last match away clears the find.
        press(&mut app, KeyCode::Char('e'));
        for _ in 0..6 {
            press(&mut app, KeyCode::Backspace);
        }
        press(&mut app, KeyCode::Enter);
        assert_eq!(at(&app, &[1]).body, "two");
        assert_eq!(app.find, None);

        // A delete takes a match away; the find stays with the others, and
        // the focus follows the rule even onto a comment that isn't one.
        let mut app = edit_sample();
        press(&mut app, KeyCode::Enter);
        find_and_keep(&mut app, "o");
        assert_eq!(app.match_number(), (1, 3));
        press(&mut app, KeyCode::Char('n'));
        press(&mut app, KeyCode::Char('n'));
        assert_eq!(focus_name(&app).as_deref(), Some("two"));
        delete(&mut app);
        assert!(app.find.is_some());
        assert_eq!(focus_name(&app).as_deref(), Some("three"));
        assert_eq!(app.match_number(), (0, 2));
        press(&mut app, KeyCode::Char('n'));
        assert_eq!(app.match_toast, Some((1, 2)), "wrapping to one");

        // A stub matches nothing.
        let mut app = edit_sample();
        press(&mut app, KeyCode::Enter);
        find_and_keep(&mut app, "three");
        assert_eq!(app.match_number(), (1, 3));
        delete(&mut app);
        assert_eq!(focus_name(&app).as_deref(), Some("[deleted]"));
        assert_eq!(app.match_number(), (0, 2));

        // A delete that leaves no match clears the find.
        let mut app = edit_sample();
        press(&mut app, KeyCode::Enter);
        find_and_keep(&mut app, "two");
        delete(&mut app);
        assert_eq!(app.find, None);
        assert_eq!(focus_name(&app).as_deref(), Some("three"));
    }

    #[test]
    fn edit_and_delete_clicks_focus_your_comment_and_act() {
        let mut app = edit_sample();
        press(&mut app, KeyCode::Enter);
        app.mode = Mode::Post { scroll: 5 };
        click_target(&mut app, Target::Edit(vec![1]));
        assert_eq!(app.thread.focus, Some(vec![1]));
        assert!(app.editing);
        assert_eq!(app.draft, "two");
        assert_eq!(
            app.mode,
            Mode::Compose {
                scroll: 5,
                restore: 5
            }
        );
        press(&mut app, KeyCode::Esc);
        click_target(&mut app, Target::Delete(vec![2, 0]));
        assert_eq!(app.thread.focus, Some(vec![2, 0]));
        assert_eq!(app.deleting, Some(vec![2, 0]));
        assert!(!app.thread.reveal, "a click never scrolls");
        press(&mut app, KeyCode::Char('y'));
        assert_eq!(focus_name(&app).as_deref(), Some("three-b"));
        // Stale or out-of-place targets do nothing: someone else's comment,
        // one under a collapsed comment, a stub, and the feed.
        let tree = outline(&app);
        for target in [Target::Edit(vec![0]), Target::Delete(vec![3])] {
            click_target(&mut app, target.clone());
            assert_eq!(app.thread.focus, Some(vec![2, 0]), "{target:?}");
            assert_eq!((app.deleting.clone(), app.editing), (None, false));
        }
        press(&mut app, KeyCode::Char('p'));
        press(&mut app, KeyCode::Enter);
        click_target(&mut app, Target::Delete(vec![2, 0]));
        assert_eq!(
            (app.deleting.clone(), app.thread.focus.clone()),
            (None, Some(vec![2]))
        );
        press(&mut app, KeyCode::Enter);
        delete(&mut app);
        assert_eq!(focus_name(&app).as_deref(), Some("[deleted]"));
        click_target(&mut app, Target::Edit(vec![2]));
        assert!(
            !app.editing && matches!(app.mode, Mode::Post { .. }),
            "a stub"
        );
        click_target(&mut app, Target::Delete(vec![2]));
        assert_eq!(app.deleting, None, "a stub");
        assert_ne!(outline(&app), tree);
        press(&mut app, KeyCode::Char('q'));
        click_target(&mut app, Target::Edit(vec![1]));
        click_target(&mut app, Target::Delete(vec![1]));
        assert_eq!(app.mode, Mode::Feed);
        assert_eq!((app.deleting.clone(), app.editing), (None, false));
    }

    #[test]
    fn e_d_and_y_do_nothing_or_are_typed_everywhere_else() {
        let full = |app: &App| format!("{} {} {:?}", snapshot(app), app.editing, app.deleting);
        // The feed and a profile: nothing.
        let mut app = edit_sample();
        let before = full(&app);
        press_str(&mut app, "eDy");
        assert_eq!(full(&app), before, "feed");
        focus_nth(&mut app, 5);
        press(&mut app, KeyCode::Char('u'));
        for tab in ["posts", "comments"] {
            let before = full(&app);
            press_str(&mut app, "eDy");
            assert_eq!(full(&app), before, "{tab}");
            press(&mut app, KeyCode::Char('t'));
        }
        // `y` with nothing asked does nothing in the post view.
        press(&mut app, KeyCode::Esc);
        let before = full(&app);
        press(&mut app, KeyCode::Char('y'));
        assert_eq!(full(&app), before, "post view");
        // Typed in search mode, the composer (either kind), the find bar and
        // the form.
        let mut app = edit_sample();
        press(&mut app, KeyCode::Char('/'));
        press_str(&mut app, "eDy");
        assert_eq!(app.query, "eDy");
        press(&mut app, KeyCode::Esc);
        focus_nth(&mut app, 5);
        press(&mut app, KeyCode::Char('r'));
        press_str(&mut app, "eDy");
        assert_eq!((app.draft.as_str(), app.editing), ("eDy", false));
        press(&mut app, KeyCode::Esc);
        press(&mut app, KeyCode::Char('e'));
        press_str(&mut app, "eDy");
        assert_eq!((app.draft.as_str(), app.editing), ("twoeDy", true));
        assert_eq!(app.deleting, None);
        press(&mut app, KeyCode::Esc);
        press(&mut app, KeyCode::Char('/'));
        press_str(&mut app, "eDy");
        assert_eq!(app.find.as_ref().unwrap().text, "eDy");
        assert_eq!(app.deleting, None);
        press(&mut app, KeyCode::Esc);
        press(&mut app, KeyCode::Char('q'));
        press(&mut app, KeyCode::Char('C'));
        press_str(&mut app, "eDy");
        assert_eq!(app.form.title, "eDy");
        // Swallowed while the help is open, over the post view on your
        // comment.
        let mut app = edit_sample();
        focus_nth(&mut app, 5);
        press(&mut app, KeyCode::Char('?'));
        let before = full(&app);
        press_str(&mut app, "eDy");
        assert_eq!(full(&app), before, "help");
        assert!(app.help.is_some());
    }

    // Polls, on the seed: the microservices post (open, 412/87/233), the
    // Sydney post (open, four options with no votes) and open enrollment
    // (closed, 1180/655), plus the posts with no poll.

    const MICRO: &str = "Unpopular opinion: most of our microservices should be one service";
    const SYDNEY: &str = "To everyone scheduling 8am Pacific meetings: some of us are in Sydney";
    const ENROLL: &str = "Open enrollment starts next week — here's what's new";
    const NO_POLL: &str = "We deleted 40k lines of dead code and the build got 30% faster";

    fn index_of(app: &App, title: &str) -> usize {
        app.posts.iter().position(|p| p.title == title).unwrap()
    }

    fn poll_of<'a>(app: &'a App, title: &str) -> &'a Poll {
        app.posts[index_of(app, title)].poll.as_ref().unwrap()
    }

    fn votes(app: &App, title: &str) -> Vec<u32> {
        poll_of(app, title)
            .options
            .iter()
            .map(|o| o.votes)
            .collect()
    }

    /// The seed on All, with the post titled `title` selected and opened.
    fn open_titled(title: &str) -> App {
        let mut app = App::new();
        go_to(&mut app, Feed::All);
        let i = index_of(&app, title);
        app.selected = app.view.iter().position(|&v| v == i).unwrap();
        press(&mut app, KeyCode::Enter);
        assert_eq!(app.mode, Mode::Post { scroll: 0 });
        assert_eq!(app.shown_index(), Some(i));
        app
    }

    #[test]
    fn the_seed_has_exactly_three_polls_and_no_choice() {
        let app = App::new();
        type Seeded<'a> = (&'a str, bool, Vec<(&'static str, u32)>);
        let polls: Vec<Seeded> = app
            .posts
            .iter()
            .filter_map(|post| {
                let poll = post.poll.as_ref()?;
                assert_eq!(poll.choice, None, "{}", post.title);
                let options = poll.options.iter().map(|o| (o.label, o.votes)).collect();
                Some((&*post.title, poll.closed, options))
            })
            .collect();
        assert_eq!(
            polls,
            [
                (
                    MICRO,
                    false,
                    vec![
                        ("Merge them into one service", 412),
                        ("Keep the 14 services", 87),
                        ("Depends on the team", 233),
                    ]
                ),
                (
                    SYDNEY,
                    false,
                    vec![
                        ("Rotate meeting times", 0),
                        ("Record every meeting", 0),
                        ("Go async by default", 0),
                        ("Keep 8am Pacific", 0),
                    ]
                ),
                (
                    ENROLL,
                    true,
                    vec![("Yes, I've picked my plan", 1180), ("Not yet", 655)]
                ),
            ]
        );
        assert_eq!(Post::yours(0, "t".into(), String::new()).poll, None);
    }

    #[test]
    fn a_digit_votes_once_and_changes_nothing_else() {
        let mut app = open_titled(MICRO);
        let i = index_of(&app, MICRO);
        let (view, selected, feed, sort) = (app.view.clone(), app.selected, app.feed, app.sort);
        let (score, vote) = (app.posts[i].score, app.posts[i].vote);
        assert!(app.posts[i].read, "opening marked it read");
        press(&mut app, KeyCode::Char('2'));
        assert_eq!(app.status, Some("Vote recorded"));
        assert_eq!(votes(&app, MICRO), [412, 88, 233]);
        assert_eq!(poll_of(&app, MICRO).choice, Some(1));
        assert!(!poll_of(&app, MICRO).votable(), "the results show now");
        assert_eq!((app.posts[i].score, app.posts[i].vote), (score, vote));
        assert!(app.posts[i].read);
        assert_eq!((app.view.clone(), app.selected), (view.clone(), selected));
        assert_eq!(
            (app.feed, app.sort, app.mode),
            (feed, sort, Mode::Post { scroll: 0 })
        );

        // Once voted, no digit changes anything.
        for digit in ['1', '2', '3'] {
            press(&mut app, KeyCode::Char(digit));
            assert_eq!(app.status, Some("You already voted"));
            assert_eq!(votes(&app, MICRO), [412, 88, 233]);
            assert_eq!(poll_of(&app, MICRO).choice, Some(1));
        }
        // `m` marking it unread, then a digit, leaves it unread.
        press(&mut app, KeyCode::Char('m'));
        press(&mut app, KeyCode::Char('1'));
        assert!(!app.posts[i].read);
        // Going back, the feed is as it was.
        press(&mut app, KeyCode::Char('q'));
        assert_eq!(
            (app.view.clone(), app.selected, app.mode),
            (view, selected, Mode::Feed)
        );
    }

    #[test]
    fn a_digit_votes_with_a_comment_focused_and_with_a_find_active() {
        let mut app = open_titled(MICRO);
        press(&mut app, KeyCode::Char('n'));
        let focus = app.thread.focus.clone();
        assert!(focus.is_some());
        let comment_votes = format!("{:?}", app.posts[index_of(&app, MICRO)].comments);
        press(&mut app, KeyCode::Char('1'));
        assert_eq!(app.status, Some("Vote recorded"));
        assert_eq!(votes(&app, MICRO), [413, 87, 233]);
        assert_eq!(app.thread.focus, focus, "the focus stays");
        assert_eq!(
            format!("{:?}", app.posts[index_of(&app, MICRO)].comments),
            comment_votes,
            "no comment voted on"
        );

        let mut app = open_titled(SYDNEY);
        press(&mut app, KeyCode::Char('/'));
        press_str(&mut app, "rotate");
        press(&mut app, KeyCode::Enter);
        assert!(app.find.is_some(), "a find is active");
        press(&mut app, KeyCode::Char('4'));
        assert_eq!(app.status, Some("Vote recorded"));
        assert_eq!(votes(&app, SYDNEY), [0, 0, 0, 1]);
        assert_eq!(poll_of(&app, SYDNEY).choice, Some(3));
        assert!(app.find.is_some(), "the find stays");
    }

    #[test]
    fn a_closed_poll_takes_no_vote() {
        let mut app = open_titled(ENROLL);
        let before = app.posts.clone();
        for digit in ['1', '2'] {
            press(&mut app, KeyCode::Char(digit));
            assert_eq!(app.status, Some("This poll is closed"));
        }
        assert_eq!(format!("{:?}", app.posts), format!("{before:?}"));
        assert_eq!(poll_of(&app, ENROLL).choice, None);
    }

    #[test]
    fn a_digit_with_no_such_option_or_no_poll_does_nothing() {
        let mut app = open_titled(SYDNEY);
        let before = format!("{:?}", app.posts);
        for digit in ['0', '5', '6', '9'] {
            press(&mut app, KeyCode::Char(digit));
            assert_eq!(app.status, None, "{digit}");
            assert_eq!(format!("{:?}", app.posts), before, "{digit}");
            assert_eq!(app.mode, Mode::Post { scroll: 0 });
        }
        press(&mut app, KeyCode::Char('4'));
        assert_eq!(app.status, Some("Vote recorded"), "4 is an option");

        let mut app = open_titled(NO_POLL);
        let before = format!("{:?}", app.posts);
        for digit in '0'..='9' {
            press(&mut app, KeyCode::Char(digit));
            assert_eq!(app.status, None, "{digit}");
            assert_eq!(format!("{:?}", app.posts), before, "{digit}");
            assert_eq!(app.mode, Mode::Post { scroll: 0 });
        }
    }

    #[test]
    fn digits_in_every_other_mode_do_what_they_did() {
        let polls = |app: &App| {
            app.posts
                .iter()
                .map(|post| post.poll.clone())
                .collect::<Vec<_>>()
        };
        let seed = polls(&App::new());

        // The feed: the digits sort, with a poll post selected.
        let mut app = App::new();
        go_to(&mut app, Feed::All);
        app.selected = app
            .view
            .iter()
            .position(|&v| v == index_of(&app, MICRO))
            .unwrap();
        for (digit, sort) in [
            ('2', Sort::New),
            ('3', Sort::Top),
            ('4', Sort::Rising),
            ('1', Sort::Hot),
        ] {
            press(&mut app, KeyCode::Char(digit));
            assert_eq!((app.sort, app.mode), (sort, Mode::Feed));
        }
        assert_eq!(polls(&app), seed);

        // A profile whose selected post has a poll: nothing.
        let mut app = App::new();
        go_to(&mut app, Feed::All);
        app.selected = app
            .view
            .iter()
            .position(|&v| v == index_of(&app, MICRO))
            .unwrap();
        press(&mut app, KeyCode::Char('u'));
        assert_eq!(app.profile.as_ref().unwrap().author, "grumpy_staff_eng");
        let profile = app.profile.clone();
        for digit in '0'..='9' {
            press(&mut app, KeyCode::Char(digit));
        }
        assert_eq!(
            (app.mode, &app.profile, app.status),
            (Mode::Profile, &profile, None)
        );
        assert_eq!(polls(&app), seed);

        // Search mode types them.
        let mut app = App::new();
        press(&mut app, KeyCode::Char('/'));
        press_str(&mut app, "12");
        assert_eq!((app.mode, app.query.as_str()), (Mode::Search, "12"));
        assert_eq!(polls(&app), seed);

        // The composer, the find bar and the form type them.
        let mut app = open_titled(MICRO);
        press(&mut app, KeyCode::Char('r'));
        press_str(&mut app, "123");
        assert_eq!(app.draft, "123");
        assert!(matches!(app.mode, Mode::Compose { .. }));
        assert_eq!(polls(&app), seed);

        let mut app = open_titled(MICRO);
        press(&mut app, KeyCode::Char('/'));
        press_str(&mut app, "12");
        assert_eq!(app.find.as_ref().unwrap().text, "12");
        assert!(matches!(app.mode, Mode::Find { .. }));
        assert_eq!(polls(&app), seed);

        let mut app = App::new();
        press(&mut app, KeyCode::Char('C'));
        press_str(&mut app, "12");
        assert_eq!((app.mode, app.form.title.as_str()), (Mode::Create, "12"));
        assert_eq!(polls(&app), seed);

        // The help swallows them, over the post view.
        let mut app = open_titled(MICRO);
        press(&mut app, KeyCode::Char('?'));
        press_str(&mut app, "123");
        assert!(app.help.is_some());
        assert_eq!((app.status, app.mode), (None, Mode::Post { scroll: 0 }));
        assert_eq!(polls(&app), seed);

        // While `D` asks, a digit just cancels.
        let mut app = open_titled(MICRO);
        post_comment(&mut app, "mine");
        press(&mut app, KeyCode::Char('D'));
        assert!(app.deleting.is_some());
        press(&mut app, KeyCode::Char('1'));
        assert_eq!((app.deleting.clone(), app.status), (None, None));
        assert_eq!(app.posts[index_of(&app, MICRO)].comments[0].body, "mine");
        assert_eq!(polls(&app), seed);
        press(&mut app, KeyCode::Char('1'));
        assert_eq!(app.status, Some("Vote recorded"), "the next one votes");
    }

    #[test]
    fn a_click_on_an_option_votes_like_its_digit_and_stale_ones_do_nothing() {
        let mut app = open_titled(MICRO);
        let i = index_of(&app, MICRO);
        // Another post's region does nothing.
        let sydney = index_of(&app, SYDNEY);
        click_target(&mut app, Target::PollOption(sydney, 0));
        assert_eq!((app.status, poll_of(&app, MICRO).choice), (None, None));
        assert_eq!(votes(&app, SYDNEY), [0, 0, 0, 0]);
        click_target(&mut app, Target::PollOption(i, 2));
        assert_eq!(app.status, Some("Vote recorded"));
        assert_eq!(votes(&app, MICRO), [412, 87, 234]);
        assert_eq!(poll_of(&app, MICRO).choice, Some(2));
        // A region from before the vote: the rows are results now.
        click_target(&mut app, Target::PollOption(i, 0));
        assert_eq!((app.status, poll_of(&app, MICRO).choice), (None, Some(2)));
        assert_eq!(votes(&app, MICRO), [412, 87, 234]);

        // A closed poll's rows aren't clickable either.
        let mut app = open_titled(ENROLL);
        let enroll = index_of(&app, ENROLL);
        click_target(&mut app, Target::PollOption(enroll, 0));
        assert_eq!((app.status, poll_of(&app, ENROLL).choice), (None, None));

        // Only in the post view: not in the feed or a profile.
        let mut app = App::new();
        let micro = index_of(&app, MICRO);
        click_target(&mut app, Target::PollOption(micro, 0));
        assert_eq!((app.mode, poll_of(&app, MICRO).choice), (Mode::Feed, None));
        go_to(&mut app, Feed::All);
        app.selected = app.view.iter().position(|&v| v == micro).unwrap();
        press(&mut app, KeyCode::Char('u'));
        click_target(&mut app, Target::PollOption(micro, 0));
        assert_eq!(
            (app.mode, poll_of(&app, MICRO).choice),
            (Mode::Profile, None)
        );
    }

    #[test]
    fn is_poll_matches_posts_with_a_poll_open_or_closed() {
        let titles = |query: &str| {
            let mut app = App::new();
            go_to(&mut app, Feed::All);
            press(&mut app, KeyCode::Char('/'));
            press_str(&mut app, query);
            let mut titles: Vec<String> = app
                .view
                .iter()
                .map(|&i| app.posts[i].title.to_string())
                .collect();
            titles.sort();
            titles
        };
        let mut polls = vec![MICRO.to_owned(), SYDNEY.to_owned(), ENROLL.to_owned()];
        polls.sort();
        for query in ["is:poll", "IS:Poll", "is:POLL", "is:\"poll\"", "Is:\"pOll"] {
            assert_eq!(titles(query), polls, "{query}");
        }
        for query in ["is:pol", "is:polls", "is:\" poll\"", "\"is:poll\""] {
            assert_eq!(titles(query), Vec::<String>::new(), "{query}");
        }
        assert_eq!(Query::parse("is:poll").states, ["poll"]);
        assert!(
            Query::parse("is:poll")
                .highlights("poll")
                .iter()
                .all(|&h| !h)
        );

        // ORed with `is:read`: the read post with no poll joins them.
        let mut app = App::new();
        go_to(&mut app, Feed::All);
        let read = index_of(&app, NO_POLL);
        app.posts[read].read = true;
        press(&mut app, KeyCode::Char('/'));
        press_str(&mut app, "is:read is:poll");
        let mut found: Vec<&str> = app.view.iter().map(|&i| &*app.posts[i].title).collect();
        found.sort();
        let mut want = vec![MICRO, SYDNEY, ENROLL, NO_POLL];
        want.sort();
        assert_eq!(found, want);

        // ANDed with the other kinds.
        assert_eq!(titles("is:poll w/eng"), [MICRO]);
        assert_eq!(titles("w/remote IS:POLL"), [SYDNEY]);
        assert_eq!(titles("is:poll u/benefits"), [ENROLL]);
        assert_eq!(titles("is:poll sydney"), [SYDNEY]);
        assert_eq!(titles("is:poll w/food"), Vec::<String>::new());
    }

    #[test]
    fn poll_labels_are_not_searched_or_found() {
        let mut app = App::new();
        go_to(&mut app, Feed::All);
        press(&mut app, KeyCode::Char('/'));
        press_str(&mut app, "\"merge them into one service\"");
        assert!(app.view.is_empty(), "free text skips the labels");
        press(&mut app, KeyCode::Esc);
        press(&mut app, KeyCode::Char('/'));
        press_str(&mut app, "\"keep 8am pacific\"");
        assert!(app.view.is_empty());

        let mut app = open_titled(MICRO);
        press(&mut app, KeyCode::Char('/'));
        press_str(&mut app, "merge them");
        assert_eq!(app.match_number(), (0, 0), "find skips them too");
        assert_eq!(app.thread.focus, None);
    }

    // ---- Saved comments ----

    /// Three posts, nothing saved. "first" (Eng): ann (3h) with bob (1h)
    /// under it and cat (2h) under bob, then dan (1h). "second" (Dogs,
    /// hidden): eve (1h), fay (0h). "third" (Eng): gus (2h). Home lists
    /// "first" then "third".
    fn saved_sample() -> App {
        let c = |author, hours| data::c(author, 1, hours, "text");
        let mut first = post(0, 50, 1, "first");
        first.comments = vec![
            c("ann", 3).with(vec![c("bob", 1).with(vec![c("cat", 2)])]),
            c("dan", 1),
        ];
        let mut second = post(1, 40, 1, "second");
        second.hidden = true;
        second.comments = vec![c("eve", 1), c("fay", 0)];
        let mut third = post(0, 10, 2, "third");
        third.comments = vec![c("gus", 2)];
        App::with_data(
            vec![group("Eng", true), group("Dogs", false)],
            vec![first, second, third],
        )
    }

    fn save_every_comment(app: &mut App) {
        fn walk(comments: &mut [Comment]) {
            for comment in comments {
                comment.saved = true;
                walk(&mut comment.replies);
            }
        }
        for post in &mut app.posts {
            walk(&mut post.comments);
        }
    }

    /// The Comments tab's list, by author (`you` for yours).
    fn entry_authors(app: &App) -> Vec<&'static str> {
        app.saved
            .list
            .iter()
            .map(|(i, path)| comment(&app.posts[*i].comments, path).unwrap().author)
            .collect()
    }

    fn selected_entry(app: &App) -> &'static str {
        entry_authors(app)[app.saved.spot.selected]
    }

    fn to_saved_comments(app: &mut App) {
        go_to(app, Feed::Saved);
        press(app, KeyCode::Char('t'));
        assert!(app.on_saved_comments());
        assert_eq!(app.mode, Mode::Feed);
    }

    /// `snapshot` and Saved's tabs.
    fn saved_state(app: &App) -> String {
        format!("{} {:?}", snapshot(app), app.saved)
    }

    /// Presses Esc until the post view is left.
    fn leave_post(app: &mut App) {
        for _ in 0..3 {
            if !matches!(app.mode, Mode::Post { .. }) {
                return;
            }
            press(app, KeyCode::Esc);
        }
        assert!(!matches!(app.mode, Mode::Post { .. }));
    }

    #[test]
    fn s_saves_the_focused_comment_or_with_none_the_post() {
        let mut app = saved_sample();
        press(&mut app, KeyCode::Enter);
        press(&mut app, KeyCode::Char('n'));
        press(&mut app, KeyCode::Char('s'));
        assert_eq!(app.status, Some("Comment saved"));
        assert!(app.posts[0].comments[0].saved, "ann");
        assert!(!app.posts[0].saved, "not the post");
        press(&mut app, KeyCode::Char('s'));
        assert_eq!(app.status, Some("Comment unsaved"));
        assert!(!app.posts[0].comments[0].saved);
        press(&mut app, KeyCode::Char('s'));
        // With nothing focused, the post, exactly as before.
        press(&mut app, KeyCode::Esc);
        press(&mut app, KeyCode::Char('s'));
        assert_eq!(app.status, Some("Post saved"));
        assert!(app.posts[0].saved);
        assert!(app.posts[0].comments[0].saved, "ann stays saved");
        // And the comment's save leaves the post's alone.
        press(&mut app, KeyCode::Char('n'));
        press(&mut app, KeyCode::Char('s'));
        assert!(!app.posts[0].comments[0].saved && app.posts[0].saved);
        press(&mut app, KeyCode::Esc);
        press(&mut app, KeyCode::Char('s'));
        assert_eq!(app.status, Some("Post unsaved"));
        assert!(!app.posts[0].comments[0].saved && !app.posts[0].saved);
    }

    #[test]
    fn a_click_on_a_comments_save_label_focuses_and_toggles_it() {
        let mut app = saved_sample();
        press(&mut app, KeyCode::Enter);
        click_target(&mut app, Target::SaveComment(vec![1]));
        assert_eq!(app.thread.focus, Some(vec![1]), "dan focused");
        assert!(!app.thread.reveal, "on screen already");
        assert!(app.posts[0].comments[1].saved);
        assert_eq!(app.status, Some("Comment saved"));
        click_target(&mut app, Target::SaveComment(vec![1]));
        assert!(!app.posts[0].comments[1].saved);
        assert_eq!(app.status, Some("Comment unsaved"));
        assert!(!app.posts[0].saved, "never the post");
        // A comment hidden under a collapsed one is a stale region.
        click_target(&mut app, Target::Comment(vec![0]));
        press(&mut app, KeyCode::Enter);
        assert!(app.thread.collapsed.contains(&vec![0]));
        let before = saved_state(&app);
        click_target(&mut app, Target::SaveComment(vec![0, 0]));
        assert_eq!(saved_state(&app), before);
        // Neither the feed nor a profile acts on it.
        leave_post(&mut app);
        let before = saved_state(&app);
        click_target(&mut app, Target::SaveComment(vec![1]));
        assert_eq!(saved_state(&app), before, "the feed");
        press(&mut app, KeyCode::Char('u'));
        assert_eq!(app.mode, Mode::Profile);
        let before = saved_state(&app);
        click_target(&mut app, Target::SaveComment(vec![1]));
        assert_eq!(saved_state(&app), before, "a profile");

        // A stub is never saved, by a click either.
        let mut app = edit_sample();
        focus_nth(&mut app, 6);
        delete(&mut app);
        unfocus(&mut app);
        let before = format!("{:?}", app.posts);
        click_target(&mut app, Target::SaveComment(vec![2]));
        assert_eq!(format!("{:?}", app.posts), before);
        assert_eq!((app.status, app.thread.focus.clone()), (None, None));
    }

    #[test]
    fn deleting_a_saved_comment_of_yours_unsaves_it() {
        // A leaf: removed, so gone from the list.
        let mut app = edit_sample();
        focus_nth(&mut app, 5);
        assert_eq!(focus_name(&app).as_deref(), Some("two"));
        press(&mut app, KeyCode::Char('s'));
        assert!(at(&app, &[1]).saved);
        assert_eq!(app.saved_comments(), [(0, vec![1])]);
        delete(&mut app);
        assert!(!outline(&app).contains(&"two".to_owned()));
        assert_eq!(app.saved_comments(), []);
        // With replies: a stub, its `saved` cleared, its replies kept.
        focus_nth(&mut app, 5);
        assert_eq!(focus_name(&app).as_deref(), Some("three"));
        press(&mut app, KeyCode::Char('s'));
        press(&mut app, KeyCode::Char('n'));
        press(&mut app, KeyCode::Char('s'));
        assert_eq!(app.saved_comments(), [(0, vec![1]), (0, vec![1, 0])]);
        press(&mut app, KeyCode::Char('p'));
        delete(&mut app);
        let stub = at(&app, &[1]);
        assert!(stub.deleted && !stub.saved);
        assert!(at(&app, &[1, 0]).saved, "its reply stays saved");
        assert_eq!(app.saved_comments(), [(0, vec![1, 0])]);
    }

    #[test]
    fn the_comments_tab_lists_every_saved_comment_newest_first() {
        let mut app = saved_sample();
        // Collapsing is the post view's state, not the comment's.
        press(&mut app, KeyCode::Enter);
        press(&mut app, KeyCode::Char('n'));
        press(&mut app, KeyCode::Enter);
        assert!(app.thread.collapsed.contains(&vec![0]));
        leave_post(&mut app);
        save_every_comment(&mut app);
        to_saved_comments(&mut app);
        // Ties in seed order: by post, then in pre-order. The hidden
        // post's comments are listed too.
        assert_eq!(
            entry_authors(&app),
            ["fay", "bob", "dan", "eve", "cat", "gus", "ann"]
        );
        assert_eq!(app.saved.list[0], (1, vec![1]));
        assert_eq!(app.saved.list[4], (0, vec![0, 0, 0]));
        assert_eq!(app.saved.spot, Spot::default());
        // The Posts tab is the feed: no post is saved.
        assert!(app.view.is_empty());
    }

    #[test]
    fn t_and_tab_clicks_switch_saveds_tabs_and_stale_targets_do_nothing() {
        let mut app = saved_sample();
        save_every_comment(&mut app);
        app.posts[0].saved = true;
        // `t` does nothing outside Saved.
        let before = saved_state(&app);
        press(&mut app, KeyCode::Char('t'));
        click_target(&mut app, Target::Tab(ProfileTab::Comments));
        assert_eq!(saved_state(&app), before);
        assert_eq!(app.saved, Saved::default());

        go_to(&mut app, Feed::Saved);
        assert_eq!(app.saved.tab, ProfileTab::Posts, "Saved starts on Posts");
        assert_eq!(app.saved.list.len(), 7, "the list is built going there");
        assert_eq!(app.view, [0]);
        press(&mut app, KeyCode::Char('t'));
        assert_eq!(app.saved.tab, ProfileTab::Comments);
        press(&mut app, KeyCode::Char('t'));
        assert_eq!(app.saved.tab, ProfileTab::Posts);
        click_target(&mut app, Target::Tab(ProfileTab::Comments));
        assert_eq!(app.saved.tab, ProfileTab::Comments);
        click_target(&mut app, Target::Tab(ProfileTab::Comments));
        assert_eq!(app.saved.tab, ProfileTab::Comments, "the active one");
        click_target(&mut app, Target::Tab(ProfileTab::Posts));
        assert_eq!(app.saved.tab, ProfileTab::Posts);

        // An entry is only ever on the Comments tab, a card only on Posts.
        let before = saved_state(&app);
        click_target(&mut app, Target::Entry(0));
        assert_eq!(saved_state(&app), before);
        press(&mut app, KeyCode::Char('t'));
        let before = saved_state(&app);
        for target in [
            Target::Card(0),
            Target::Vote(0, Vote::Up),
            Target::Save(0),
            Target::Author(0),
            Target::Entry(7),
        ] {
            click_target(&mut app, target.clone());
            assert_eq!(saved_state(&app), before, "{target:?}");
        }
        assert_eq!(app.status, None);
    }

    #[test]
    fn the_comments_list_is_kept_until_it_is_rebuilt() {
        let mut app = saved_sample();
        save_every_comment(&mut app);
        to_saved_comments(&mut app);
        press(&mut app, KeyCode::Char('j'));
        assert_eq!(selected_entry(&app), "bob");
        press(&mut app, KeyCode::Char('s'));
        assert_eq!(app.status, Some("Comment unsaved"));
        assert!(!at_post(&app, 0, &[0, 0]).saved);
        assert_eq!(app.saved.list.len(), 7, "still listed");
        assert_eq!(selected_entry(&app), "bob");
        press(&mut app, KeyCode::Char('s'));
        assert_eq!(app.status, Some("Comment saved"));
        assert!(at_post(&app, 0, &[0, 0]).saved);
        press(&mut app, KeyCode::Char('s'));
        // Going to Posts and back rebuilds it, the selection kept as an index.
        press(&mut app, KeyCode::Char('t'));
        assert_eq!(app.saved.list.len(), 7, "the Posts tab doesn't rebuild it");
        press(&mut app, KeyCode::Char('t'));
        assert_eq!(
            entry_authors(&app),
            ["fay", "dan", "eve", "cat", "gus", "ann"]
        );
        assert_eq!(selected_entry(&app), "dan");
        // Saving elsewhere shows only after a rebuild, too.
        press(&mut app, KeyCode::Char('t'));
        app.posts[0].comments[0].replies[0].saved = true;
        press(&mut app, KeyCode::Char('t'));
        assert_eq!(app.saved.list.len(), 7);
    }

    fn at_post<'a>(app: &'a App, post: usize, path: &[usize]) -> &'a Comment {
        comment(&app.posts[post].comments, path).unwrap()
    }

    #[test]
    fn a_and_z_vote_on_the_selected_entry() {
        let mut app = saved_sample();
        save_every_comment(&mut app);
        to_saved_comments(&mut app);
        let fay = |app: &App| {
            let c = at_post(app, 1, &[1]);
            (c.vote, c.score)
        };
        press(&mut app, KeyCode::Char('a'));
        assert_eq!(fay(&app), (Vote::Up, 2));
        press(&mut app, KeyCode::Char('a'));
        assert_eq!(fay(&app), (Vote::None, 1));
        press(&mut app, KeyCode::Char('z'));
        assert_eq!(fay(&app), (Vote::Down, 0));
        press(&mut app, KeyCode::Char('a'));
        assert_eq!(fay(&app), (Vote::Up, 2), "flipped");
        assert_eq!(app.posts[1].score, 40, "not the post");
        assert_eq!(entry_authors(&app)[0], "fay", "nothing re-sorted");
        // `c` toasts.
        press(&mut app, KeyCode::Char('c'));
        assert_eq!(app.status, Some("Link copied to clipboard!"));
    }

    #[test]
    fn slash_sorts_and_their_clicks_go_to_the_posts_tab_first() {
        let mut app = saved_sample();
        save_every_comment(&mut app);
        app.posts[0].saved = true;
        app.posts[2].saved = true;
        to_saved_comments(&mut app);
        press(&mut app, KeyCode::Char('/'));
        assert_eq!((app.saved.tab, app.mode), (ProfileTab::Posts, Mode::Search));
        press_str(&mut app, "third");
        press(&mut app, KeyCode::Enter);
        assert_eq!(app.view, [2], "a kept search filters the Posts tab");
        press(&mut app, KeyCode::Char('t'));
        assert_eq!(app.saved.list.len(), 7, "and not the Comments tab");
        // Esc clears it there too, as the header says.
        press(&mut app, KeyCode::Esc);
        assert_eq!((app.query.as_str(), app.view.len()), ("", 2));
        assert!(app.on_saved_comments());

        for (key, sort) in [('2', Sort::New), ('3', Sort::Top), ('1', Sort::Hot)] {
            press(&mut app, KeyCode::Char(key));
            assert_eq!((app.saved.tab, app.sort), (ProfileTab::Posts, sort));
            press(&mut app, KeyCode::Char('t'));
        }
        press(&mut app, KeyCode::Tab);
        assert_eq!((app.saved.tab, app.sort), (ProfileTab::Posts, Sort::New));
        press(&mut app, KeyCode::Char('t'));
        click_target(&mut app, Target::Sort(Sort::Rising));
        assert_eq!((app.saved.tab, app.sort), (ProfileTab::Posts, Sort::Rising));
        press(&mut app, KeyCode::Char('t'));
        click_target(&mut app, Target::Search);
        assert_eq!((app.saved.tab, app.mode), (ProfileTab::Posts, Mode::Search));
    }

    #[test]
    fn other_keys_do_nothing_on_the_comments_tab_and_some_work_as_in_the_feed() {
        let mut app = saved_sample();
        save_every_comment(&mut app);
        app.posts[0].saved = true;
        to_saved_comments(&mut app);
        press(&mut app, KeyCode::Char('j'));
        let before = saved_state(&app);
        for key in [
            'h', 'm', 'J', 'u', '5', '9', 'n', 'p', 'r', 'e', 'D', 'y', ' ',
        ] {
            press(&mut app, KeyCode::Char(key));
            assert_eq!(saved_state(&app), before, "{key}");
        }
        press(&mut app, KeyCode::Esc);
        press(&mut app, KeyCode::Backspace);
        assert_eq!(saved_state(&app), before, "Esc with no kept search");
        // `v`, `?`, `C` and `q` as in the feed.
        press(&mut app, KeyCode::Char('v'));
        assert_eq!(
            (app.density, app.status),
            (Density::Compact, Some("Compact view"))
        );
        press(&mut app, KeyCode::Char('?'));
        assert!(app.help.is_some());
        press(&mut app, KeyCode::Char('?'));
        press(&mut app, KeyCode::Char('C'));
        assert_eq!(app.mode, Mode::Create);
        press(&mut app, KeyCode::Esc);
        assert!(app.on_saved_comments(), "the form leaves the tab alone");
        assert_eq!(selected_entry(&app), "bob");
        press(&mut app, KeyCode::Char('q'));
        assert!(app.should_quit);
    }

    #[test]
    fn an_empty_comments_tab_does_nothing() {
        let mut app = saved_sample();
        to_saved_comments(&mut app);
        assert!(app.saved.list.is_empty());
        let before = saved_state(&app);
        for code in [
            KeyCode::Enter,
            KeyCode::Char('a'),
            KeyCode::Char('z'),
            KeyCode::Char('s'),
            KeyCode::Char('c'),
            KeyCode::Char('j'),
            KeyCode::Char('G'),
        ] {
            press(&mut app, code);
            assert_eq!(saved_state(&app), before, "{code:?}");
        }
        click_target(&mut app, Target::Entry(0));
        assert_eq!(saved_state(&app), before);
    }

    #[test]
    fn going_to_saved_always_starts_on_posts_and_leaving_forgets_the_tab() {
        let mut app = saved_sample();
        save_every_comment(&mut app);
        to_saved_comments(&mut app);
        press(&mut app, KeyCode::Char('G'));
        assert_eq!(app.saved.spot.selected, 6);
        for key in [']', '['] {
            press(&mut app, KeyCode::Char(key));
            assert_ne!(app.feed, Feed::Saved);
            assert_eq!(app.saved, Saved::default(), "{key}: forgotten");
            press(&mut app, KeyCode::Char(if key == ']' { '[' } else { ']' }));
            assert_eq!(app.feed, Feed::Saved);
            assert_eq!(app.saved.tab, ProfileTab::Posts);
            press(&mut app, KeyCode::Char('t'));
            assert_eq!(app.saved.spot.selected, 0, "{key}: at the top");
            press(&mut app, KeyCode::Char('G'));
        }
        // The nav: Saved itself does nothing, another feed forgets.
        click_target(&mut app, Target::Feed(Feed::Saved));
        assert!(app.on_saved_comments());
        assert_eq!(app.saved.spot.selected, 6);
        click_target(&mut app, Target::Feed(Feed::Home));
        assert_eq!(app.saved, Saved::default());
        click_target(&mut app, Target::Feed(Feed::Saved));
        assert_eq!(app.saved.tab, ProfileTab::Posts);
        // Posting from the tab leaves Saved too.
        press(&mut app, KeyCode::Char('t'));
        press(&mut app, KeyCode::Char('C'));
        press_str(&mut app, "hello");
        press(&mut app, KeyCode::Enter);
        assert_eq!(app.feed, Feed::Group(0));
        assert_eq!(app.saved, Saved::default());
    }

    #[test]
    fn the_wheel_and_a_click_on_an_entry_on_the_comments_tab() {
        let mut app = saved_sample();
        save_every_comment(&mut app);
        to_saved_comments(&mut app);
        app.hits = Some(Hits::default());
        for _ in 0..9 {
            mouse(&mut app, MouseEventKind::ScrollDown, 0, 0);
        }
        assert_eq!(app.saved.spot.selected, 6, "clamped");
        mouse(&mut app, MouseEventKind::ScrollUp, 0, 0);
        assert_eq!(app.saved.spot.selected, 5);
        assert_eq!(app.selected, 0, "not the feed's selection");
        click_target(&mut app, Target::Entry(2));
        assert_eq!(app.mode, Mode::Post { scroll: 0 });
        assert_eq!(app.thread.focus, Some(vec![1]), "dan");
        assert_eq!(app.saved.spot.selected, 2);
    }

    #[test]
    fn enter_opens_a_saved_comment_focused_and_revealed_without_touching_the_feed() {
        let mut app = saved_sample();
        save_every_comment(&mut app);
        app.posts[0].saved = true;
        app.posts[2].saved = true;
        // bob is under ann, collapsed in the last post view of "first".
        press(&mut app, KeyCode::Enter);
        press(&mut app, KeyCode::Char('n'));
        press(&mut app, KeyCode::Enter);
        leave_post(&mut app);
        app.posts[0].read = false;
        go_to(&mut app, Feed::Saved);
        press(&mut app, KeyCode::Char('j'));
        app.offset = 1;
        let feed = (app.view.clone(), app.selected, app.offset);
        assert_eq!(feed, (vec![0, 2], 1, 1));
        press(&mut app, KeyCode::Char('t'));
        press(&mut app, KeyCode::Char('j'));
        press(&mut app, KeyCode::Enter);
        assert_eq!(app.mode, Mode::Post { scroll: 0 });
        assert_eq!(
            app.thread,
            Thread {
                focus: Some(vec![0, 0]),
                collapsed: HashSet::new(),
                reveal: true,
            }
        );
        assert_eq!((app.find.clone(), app.shown_index()), (None, Some(0)));
        assert!(app.posts[0].read, "opened, so read");
        assert_eq!(app.saved.open, Some(0));
        // Every key acts on this post, though the feed selects "third".
        press(&mut app, KeyCode::Char('a'));
        assert_eq!(at_post(&app, 0, &[0, 0]).vote, Vote::Up, "bob");
        press(&mut app, KeyCode::Char('n'));
        assert_eq!(app.thread.focus, Some(vec![0, 0, 0]), "cat");
        press(&mut app, KeyCode::Char('/'));
        press_str(&mut app, "text");
        press(&mut app, KeyCode::Enter);
        assert!(app.find.is_some());
        press(&mut app, KeyCode::Esc);
        press(&mut app, KeyCode::Esc);
        press(&mut app, KeyCode::Char('s'));
        assert_eq!(app.status, Some("Post unsaved"));
        assert!(!app.posts[0].saved && app.posts[2].saved);
        press(&mut app, KeyCode::Char('r'));
        press_str(&mut app, "hi");
        press(&mut app, KeyCode::Enter);
        assert_eq!(app.posts[0].comments[0].body, "hi");
        assert_eq!((app.view.clone(), app.selected, app.offset), feed);
        // Back on the Comments tab, on bob, at his new path.
        leave_post(&mut app);
        assert!(app.on_saved_comments());
        assert_eq!(app.mode, Mode::Feed);
        assert_eq!(selected_entry(&app), "bob");
        assert_eq!(app.saved.list[app.saved.spot.selected], (0, vec![1, 0]));
        assert_eq!((app.saved.open, app.saved.comment.clone()), (None, None));
        assert_eq!((app.view.clone(), app.selected, app.offset), feed);
    }

    #[test]
    fn back_selects_the_opened_comment_after_a_reply_is_posted_above_it() {
        let mut app = saved_sample();
        save_every_comment(&mut app);
        to_saved_comments(&mut app);
        for _ in 0..4 {
            press(&mut app, KeyCode::Char('j'));
        }
        assert_eq!(selected_entry(&app), "cat");
        press(&mut app, KeyCode::Enter);
        assert_eq!(app.thread.focus, Some(vec![0, 0, 0]));
        // A top-level comment, saved: newest, so first in the list, and
        // cat's path moves to [1, 0, 0].
        press(&mut app, KeyCode::Esc);
        press(&mut app, KeyCode::Char('r'));
        press_str(&mut app, "mine");
        press(&mut app, KeyCode::Enter);
        press(&mut app, KeyCode::Char('s'));
        assert_eq!(app.status, Some("Comment saved"));
        assert_eq!(app.saved.comment, Some(vec![1, 0, 0]));
        leave_post(&mut app);
        assert_eq!(
            entry_authors(&app),
            ["you", "fay", "bob", "dan", "eve", "cat", "gus", "ann"]
        );
        assert_eq!(app.saved.spot.selected, 5);
        assert_eq!(app.saved.list[5], (0, vec![1, 0, 0]));
    }

    #[test]
    fn back_selects_the_opened_comment_after_one_of_yours_before_it_is_deleted() {
        let mut app = saved_sample();
        save_every_comment(&mut app);
        // Yours, saved, first in "first" and first in the list.
        press(&mut app, KeyCode::Enter);
        press(&mut app, KeyCode::Char('r'));
        press_str(&mut app, "mine");
        press(&mut app, KeyCode::Enter);
        press(&mut app, KeyCode::Char('s'));
        leave_post(&mut app);
        to_saved_comments(&mut app);
        assert_eq!(
            entry_authors(&app),
            ["you", "fay", "bob", "dan", "eve", "cat", "gus", "ann"]
        );
        for _ in 0..3 {
            press(&mut app, KeyCode::Char('j'));
        }
        assert_eq!(app.saved.list[3], (0, vec![2]), "dan");
        press(&mut app, KeyCode::Enter);
        press(&mut app, KeyCode::Esc);
        press(&mut app, KeyCode::Char('n'));
        assert_eq!(app.focused_comment().unwrap().author, "you");
        delete(&mut app);
        assert_eq!(app.saved.comment, Some(vec![1]), "dan moved back up");
        leave_post(&mut app);
        assert_eq!(selected_entry(&app), "dan");
        assert_eq!(app.saved.spot.selected, 2);
        assert_eq!(app.saved.list[2], (0, vec![1]));
    }

    #[test]
    fn back_keeps_the_index_clamped_when_the_opened_comment_was_unsaved() {
        let mut app = saved_sample();
        save_every_comment(&mut app);
        to_saved_comments(&mut app);
        press(&mut app, KeyCode::Char('G'));
        assert_eq!(selected_entry(&app), "ann");
        press(&mut app, KeyCode::Enter);
        press(&mut app, KeyCode::Char('s'));
        assert_eq!(app.status, Some("Comment unsaved"));
        leave_post(&mut app);
        assert_eq!(app.saved.list.len(), 6);
        assert_eq!(app.saved.spot.selected, 5, "the same index, clamped");
        assert_eq!(selected_entry(&app), "gus");
        // The same index when it is unsaved in the middle.
        press(&mut app, KeyCode::Char('g'));
        press(&mut app, KeyCode::Char('j'));
        press(&mut app, KeyCode::Enter);
        press(&mut app, KeyCode::Char('s'));
        leave_post(&mut app);
        assert_eq!((app.saved.spot.selected, selected_entry(&app)), (1, "dan"));
    }

    #[test]
    fn u_from_a_saved_comments_post_and_back_twice_lands_on_the_comments_tab() {
        let mut app = saved_sample();
        save_every_comment(&mut app);
        app.posts[2].saved = true;
        to_saved_comments(&mut app);
        let feed = (app.view.clone(), app.selected, app.offset);
        press(&mut app, KeyCode::Char('j'));
        press(&mut app, KeyCode::Enter);
        // bob's profile, whose way back is the post.
        press(&mut app, KeyCode::Char('u'));
        assert_eq!(app.mode, Mode::Profile);
        assert_eq!(profile(&app).author, "bob");
        assert!(matches!(profile(&app).origin, Origin::Post { .. }));
        press(&mut app, KeyCode::Esc);
        assert!(matches!(app.mode, Mode::Post { .. }));
        assert_eq!(app.thread.focus, Some(vec![0, 0]));
        assert_eq!(app.shown_index(), Some(0));
        // Again, this time replying in a post opened from the profile: the
        // same post, so bob's path moves.
        press(&mut app, KeyCode::Char('u'));
        press(&mut app, KeyCode::Char('t'));
        press(&mut app, KeyCode::Enter);
        assert_eq!(profile(&app).open, Some(0));
        press(&mut app, KeyCode::Esc);
        press(&mut app, KeyCode::Char('r'));
        press_str(&mut app, "first!");
        press(&mut app, KeyCode::Enter);
        press(&mut app, KeyCode::Char('q'));
        assert_eq!(app.mode, Mode::Profile);
        press(&mut app, KeyCode::Char('q'));
        assert!(matches!(app.mode, Mode::Post { .. }));
        assert_eq!(app.thread.focus, Some(vec![1, 0]), "bob, shifted");
        leave_post(&mut app);
        assert!(app.on_saved_comments());
        assert_eq!(selected_entry(&app), "bob");
        assert_eq!(app.saved.list[1], (0, vec![1, 0]));
        assert_eq!((app.view.clone(), app.selected, app.offset), feed);
    }

    #[test]
    fn a_digit_and_m_in_a_post_opened_from_saved_act_on_that_post_not_the_feeds() {
        let mut app = saved_sample();
        // Both posts have an open poll, so a vote landing on the wrong one
        // would show.
        for i in [0, 2] {
            app.posts[i].poll = Some(Poll::new(&[("yes", 3), ("no", 1)]));
        }
        app.posts[0].saved = true;
        app.posts[2].comments[0].saved = true;
        go_to(&mut app, Feed::Saved);
        assert_eq!(
            (app.view.clone(), app.selected),
            (vec![0], 0),
            "the feed selects \"first\""
        );
        let first = format!("{:?}", app.posts[0]);
        let feed = (app.view.clone(), app.selected, app.offset);

        press(&mut app, KeyCode::Char('t'));
        assert_eq!(app.saved.list, [(2, vec![0])], "gus, on \"third\"");
        press(&mut app, KeyCode::Enter);
        assert_eq!(app.shown_index(), Some(2));
        assert!(app.posts[2].read, "opening marked \"third\" read");
        press(&mut app, KeyCode::Char('2'));
        assert_eq!(app.status, Some("Vote recorded"));
        let poll = app.posts[2].poll.as_ref().unwrap();
        assert_eq!((poll.choice, poll.options[1].votes), (Some(1), 2));
        press(&mut app, KeyCode::Char('m'));
        assert_eq!(app.status, Some("Marked unread"));
        assert!(!app.posts[2].read);
        // With the focus cleared, `a` votes on "third" too.
        press(&mut app, KeyCode::Esc);
        press(&mut app, KeyCode::Char('a'));
        assert_eq!(app.posts[2].vote, Vote::Up);
        // "first", the feed's selected post, is untouched, and so is the feed.
        assert_eq!(format!("{:?}", app.posts[0]), first);
        assert_eq!((app.view.clone(), app.selected, app.offset), feed);
        leave_post(&mut app);
        assert!(app.on_saved_comments());
        assert_eq!(format!("{:?}", app.posts[0]), first);
        assert_eq!((app.view.clone(), app.selected, app.offset), feed);
    }
}
