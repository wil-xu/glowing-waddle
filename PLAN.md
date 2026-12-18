# workit — a Reddit-style TUI for Workplace posts

A terminal app that copies the layout of the reddit.com homepage, but every
post is a (fictional) Workplace post: groups instead of subreddits, coworkers
instead of redditors, reorgs instead of memes.

**Status:** implemented. This started as the pre-implementation plan and now
serves as design notes describing the code as built. When the two disagree,
fix whichever one is wrong. Don't let them drift apart.

## Goals

- At a glance it looks like the Reddit homepage: a header bar, a left nav, the
  center feed of post cards with vote arrows, and a right sidebar with
  community info.
- It responds the way Reddit does: voting, sort tabs (Hot / New / Top /
  Rising), filtering by group, joining and leaving groups, opening a post to
  read its comment tree (voting on comments and collapsing threads),
  commenting on a post and replying to any comment (yours included), saving
  posts and listing them in a Saved feed, and hiding posts, which then show up
  only in a Hidden feed where they can be unhidden.
- Like Reddit's Edit and Delete under your own comments, `e` (or a click on
  `Edit`) rewrites a comment you wrote, which then says `edited`, and `D`
  (or `Delete`) deletes one after a `y`: it disappears, or stays as a
  `[deleted]` stub when it has replies, so they still read in order (see
  Editing and deleting your comments).
- Like the Save under every comment on Reddit, and the Posts and Comments
  tabs of its Saved page, `s` on a focused comment (or a click on its
  `☆ Save` label) saves it, and Saved's Comments tab lists every saved
  comment, newest first: `Enter` opens one in its post, focused, and going
  back lands on it again, so a useful answer buried in a long thread is a
  keypress away later (see Saving comments and Saved's Comments tab).
- Like Reddit's "Create Post" button, `C` or a click on the sidebar's
  button opens a form where you pick a group, type a title and an optional
  body, and post; you land on your new post, which is then an ordinary post
  for the rest of the session (see Create a post).
- Like a browser's find on Reddit's post page, `/` in the post view finds a
  phrase in the comments: it jumps to each comment that mentions it, even
  one hidden under a collapsed reply, and highlights every occurrence (see
  Find in comments).
- Like a Reddit poll, three seed posts carry one: a few options whose
  results stay hidden until you vote, once, with a digit or a click on an
  option; then each option shows a bar and its percentage, with a `✓` on
  your choice. A closed poll shows its results to everyone and takes no
  vote (see Polls).
- Like Reddit and every news reader, it remembers which posts you've opened:
  a read post's title is drawn muted in the feed, so going back from a post
  shows where you left off. `m` marks a post read or unread, and the
  `is:read` / `is:unread` search filters list one or the other.
- Like Reddit, the feed has a Card view (a bordered card per post, the
  default) and a Compact view (one row per post), switched at runtime with
  `v` or the switch on the sort-tab row.
- Like clicking a name on Reddit, `u` (or a click on a card's `u/<author>`)
  opens that person's profile: their posts and their comments on two tabs,
  and their post and comment karma in the sidebar (see Profiles). Going
  back lands exactly where you were.
- Like Reddit and most keyboard-driven apps, `?` opens a sheet of every key
  binding and what the mouse does, over the screen it was opened from (see
  Help overlay). The footer only has room for some of them.
- Votes, saves (of posts and of comments), hidden posts, read posts, poll
  votes and group membership survive a restart (see Persistence).
- One self-contained binary. No network and no real Workplace data: all
  content is hard-coded, fictional, and safe for work.

## Non-goals

- Fetching real Workplace content (would need auth and APIs, and raises privacy
  concerns).
- Persisting anything beyond votes, saves (of posts and seeded comments),
  hidden posts, read posts, your poll votes and group membership.
  The feed, sort, search, Card/Compact view, selection, scroll, comment focus
  and collapse state, find in comments, an open profile (its tab, selection
  and where it goes back to), Saved's tab (and its Comments list and
  selection), the help overlay and the toast start fresh on
  every run,
  on Home, Hot, in the Card view, at the top, with the help closed and no
  profile open. Votes, saves and reads made from a profile, or from Saved's
  Comments tab, are saved like any others: they are the same fields.
- Keeping the comments you write. They last for the session only: every run
  starts with the seed tree, and nothing about them (their text, your upvote
  on them, any vote you cast on them, the higher comment count) reaches the
  state file. Editing and deleting them (see Editing and deleting your
  comments) is session-only too: no edit, `edited` marker, stub or removal
  ever reaches the file. Editing or deleting someone else's comment, undoing
  a delete, an edit history, and editing or deleting a comment you wrote in
  an earlier run (there are none) aren't supported.
- Keeping the posts you write, for the same reason. Every run starts with
  the seed posts, and nothing about yours (their key, your upvote on them,
  any vote you cast on them, their save, hide or read state, the comments on
  them and the votes on those) reaches the state file. What marks them is
  `Post::mine`, as `Comment::mine` marks your comments, not the author's
  name (see Persistence). Editing or deleting a post, flair, links and
  images aren't supported either.
- More of Reddit's saved comments than a kept list. Saved's Comments tab
  isn't live: it is rebuilt only when you go to Saved, switch to it, or come
  back to it from a post opened from it (see Saved's Comments tab), so a
  comment saved elsewhere shows up, and one unsaved there leaves, only
  then. It has no search, sort or filter of its own: a kept search and the
  sort tabs belong to the Posts tab, and `/`, `1`-`4` and `Tab` go there
  first. Its entries' `☆ Save` label is drawn but isn't a button (`s` is,
  and a click opens the entry). Comments can't be saved from a profile's
  Comments tab, whose `s` still does nothing, nor from a card. Your own
  comments can be saved, but like everything of yours only for the session.
  Unlike Reddit, a saved comment you delete doesn't stay saved.
- More of Reddit's polls than voting once on the three seeded ones.
  Changing or retracting a vote, adding a poll to a post you write (the
  form has no poll fields, and `Post::yours` has none), creating, closing
  or reopening a poll, an end time or "N days left", seeing who voted, and
  polls on comments aren't supported. Poll labels aren't searched as free
  text, and find in comments doesn't look at them.

## Build & run

A standard Cargo project.

```
cargo run
cargo test
```

- **State file:** `WORKIT_STATE=/tmp/scratch cargo run` keeps votes, saves
  (of posts and comments), hidden posts, read posts, poll votes and
  membership somewhere other than the default (see Persistence).
- **Dependencies:** just `ratatui` (0.30). It re-exports `crossterm` as
  `ratatui::crossterm`, which keeps the backend and the event types on the same
  version.
- **Edition:** 2024, which the renderer needs for its let-chain.

## Layout

Captured from the real binary in a 110×24 tmux pane:

```
╭────────────────────────────────────────────────────────────────────────────────────────────────────────────╮
│ ◉  workit     ⌕ Search Home                                                           ● u/you  ✦ 1.3k karma│
╰────────────────────────────────────────────────────────────────────────────────────────────────────────────╯
╭────────────────────╮╭ Home ────────────────────────────────────────────────╮╭ Home ────────────────────────╮
│ ⌂ Home             ││ 1 Hot   2 New   3 Top   4 Rising              ▦ Card ││ Your personal workit         │
│ ↗ Popular          │╰──────────────────────────────────────────── 19 posts ╯│ frontpage. Come here to      │
│ ◎ All              │╭──────────────────────────────────────────────────────╮│ check in with your favorite  │
│ ☆ Saved            ││   ▲   w/Engineering · u/dana_k · 3h ago   Win        ││ groups.                      │
│ ⊘ Hidden           ││ 1.2k  We deleted 40k lines of dead code and the      ││                              │
│                    ││   ▼   build got 30% faster                           ││          Create Post         │
│ GROUPS             ││       After six months of slowly untangling flags    │╰──────────────────────────────╯
│ ● w/Engineering    ││       that had been fully rolled out since 2021, th… │╭ Trending today ──────────────╮
│ ● w/RemoteWork     ││       ▤ 194 Comments   ↗ Share   ☆ Save   ···        ││ Hackathon 2026 is happening… │
│ ● w/OfficeLife     │╰──────────────────────────────────────────────────────╯│ w/Announcements · 545 comme… │
│ ● w/Hackathon      │╭──────────────────────────────────────────────────────╮│ Biscuit got his own visitor… │
│ ○ w/Announcements  ││   ▲   w/OfficeLife · u/priya_r · 1h ago   PSA        ││ w/DogsOfTheOffice · 406 com… │
│ ● w/Foodies        ││  856  PSA: the espresso machine on floor 3 is FIXED  ││ Unpopular opinion: most of … │
│ ○ w/DogsOfTheOffice││   ▼   Facilities replaced the grinder this morning.  ││ w/Engineering · 393 comments │
│ ● w/OncallSurvivors││       It now makes coffee instead of angry grinding… ││ New building opens Monday: … │
│                    ││       ▤ 100 Comments   ↗ Share   ☆ Save   ···        ││ w/Announcements · 332 comme… │
│                    │╰──────────────────────────────────────────────────────╯╰──────────────────────────────╯
│                    │╭──────────────────────────────────────────────────────╮
╰────────────────────╯╰──────────────────────────────────────────────────────╯
 a/z vote  1-4 sort  [/] feed  / search  s save  h hide  ? help  q quit
```

The same screen in the Compact view (`v`, then `j` to select the second post
and clear the toast). The selected row is drawn on the highlight background
with an orange title, which a capture doesn't show:

```
╭────────────────────────────────────────────────────────────────────────────────────────────────────────────╮
│ ◉  workit     ⌕ Search Home                                                           ● u/you  ✦ 1.3k karma│
╰────────────────────────────────────────────────────────────────────────────────────────────────────────────╯
╭────────────────────╮╭ Home ────────────────────────────────────────────────╮╭ Home ────────────────────────╮
│ ⌂ Home             ││ 1 Hot   2 New   3 Top   4 Rising           ≡ Compact ││ Your personal workit         │
│ ↗ Popular          │╰──────────────────────────────────────────── 19 posts ╯│ frontpage. Come here to      │
│ ◎ All              │ ▲  1.2k ▼ ☆ We deleted 40k lines of d…  3h ago · ▤ 194 │ check in with your favorite  │
│ ☆ Saved            │ ▲   856 ▼ ☆ PSA: the espresso machine…  1h ago · ▤ 100 │ groups.                      │
│ ⊘ Hidden           │ ▲  1.9k ▼ ☆ Got paged at 3:12am becau…  9h ago · ▤ 305 │                              │
│                    │ ▲   512 ▼ ☆ Ranking every cafe pizza …  4h ago · ▤ 154 │          Create Post         │
│ GROUPS             │ ▲    1k ▼ ☆ The boba cart is back on T…  8h ago · ▤ 91 ╰──────────────────────────────╯
│ ● w/Engineering    │ ▲   634 ▼ ☆ What's your best trick fo…  7h ago · ▤ 215 ╭ Trending today ──────────────╮
│ ● w/RemoteWork     │ ▲   388 ▼ ☆ First oncall shift starts…  6h ago · ▤ 113 │ Hackathon 2026 is happening… │
│ ● w/OfficeLife     │ ▲   201 ▼ ☆ It is 4am. Our demo is in …  3h ago · ▤ 31 │ w/Announcements · 545 comme… │
│ ● w/Hackathon      │ ▲   156 ▼ ☆ Is it normal to feel lost …  2h ago · ▤ 73 │ Biscuit got his own visitor… │
│ ○ w/Announcements  │ ▲    92 ▼ ☆ To everyone scheduling 8am…  1h ago · ▤ 19 │ w/DogsOfTheOffice · 406 com… │
│ ● w/Foodies        │ ▲   921 ▼ ☆ Unpopular opinion: most …  14h ago · ▤ 393 │ Unpopular opinion: most of … │
│ ○ w/DogsOfTheOffice│ ▲   298 ▼ ☆ LF 2 people for a hackath…  11h ago · ▤ 42 │ w/Engineering · 393 comments │
│ ● w/OncallSurvivors│ ▲   267 ▼ ☆ The salad bar added a 'bu…  16h ago · ▤ 61 │ New building opens Monday: … │
│                    │ ▲   433 ▼ ☆ Who keeps setting the 4t…  20h ago · ▤ 122 │ w/Announcements · 332 comme… │
│                    │ ▲   512 ▼ ☆ This test has failed 1 i…  22h ago · ▤ 101 ╰──────────────────────────────╯
│                    │ ▲  1.4k ▼ ☆ My cat joined a 200-perso…  1d ago · ▤ 262
╰────────────────────╯ ▲   744 ▼ ☆ Our team built a bot that…  1d ago · ▤ 151
 a/z vote  1-4 sort  [/] feed  / search  s save  h hide  ? help  q quit
```

**No emoji, on purpose.** Every glyph is a single-width character:
`◉ ⌕ ✦ ⌂ ↗ ◎ ● ○ ▲ ▼ ▤ ☆ ★ ⊘ ··· ✔ ▦ ≡ ↓ ↑ ✓ █ ░` (`↓ ↑` only in the help and
the Create a post form: its footer set and its group row, see below; `✓ █ ░`
only in a poll's results, see Polls).
Emoji such as 🔥 or 💬 render two cells
wide in most terminals, and widely in tmux, which breaks the alignment of the
bordered cards. Don't add them. Check new symbols too: `☰` (the trigram,
an obvious "list" icon) was tried for the Compact switch and dropped. It is
Wide since Unicode 16, so ratatui (`unicode-width` 0.2) gives it two cells
while tmux 3.7 draws it in one, and the label came out with a gap. A test
checks that `▦` and `≡` are one cell each in ratatui and appear nowhere else
on screen. Another checks every char of the help table and the footer hint
sets the same way, `↓` and `↑` included (tmux 3.7 draws them in one cell
too). That check is why the form could use them: `↓`/`↑` are the very keys
that change its group, the help already names them so, and spelling them
`up/down` would have been longer and named the same keys differently in the
footer and in the help. The form adds no other glyph (its cursor is the
search box's `▏`, and a test checks its labels one cell per char too).
A poll's results add `✓` (your choice), `█` and `░` (its bar). `✓` is the
lighter sibling of the toast's `✔`; `█` and `░` are block elements, in the
same Unicode width class as the `─` and corners every border already
uses, rather than emoji. A test checks all three are one cell in ratatui.

The screen is a header (3 rows), a body, and a footer (1 row).

- **Header:** the `◉ workit` logo on Reddit orange and a search box. The box
  shows a dimmed `Search <feed>` placeholder. While typing it shows the live
  query, raw as typed (quotes and filters included), with a cursor on a
  highlighted background. Once a search is kept, it shows the query plus
  `(esc to clear)`. On the right are `u/you` and the karma.
- **Left nav** (`NAV_WIDTH = 22`): Home / Popular / All / Saved / Hidden
  (`⊘ Hidden`, right below `☆ Saved`), then every group. `●` marks a joined
  group and `○` an unjoined one, and the mark flips as soon as you join or
  leave. The active feed is orange on a dark background.
- **Feed:** a box titled with the feed name holds the numbered sort tabs. The
  active tab is orange and underlined, and the box's bottom edge shows the
  post count. Right-aligned on the tab row, with one blank column before the
  border, is the view switch: `▦ Card` or `≡ Compact` (an orange glyph and
  the current view's name in white). It is drawn only when there is at least
  one blank column between it and the end of `Rising`, so it never overlaps a
  tab: the feed column needs at least 46 columns for `≡ Compact` and 43 for
  `▦ Card`. Clicking it toggles the view like `v`. Post cards, or compact
  rows, follow. The selected card has an orange border and a highlighted vote
  column. On Saved the box is one row taller, its first row holding Saved's
  own `Posts N   Comments M` tabs (see Saved's Comments tab); every other
  feed's box is exactly this.
- **Right sidebar** (`SIDEBAR_WIDTH = 32`):
  - In a group feed, the top box is "About w/<group>": description, member and
    online counts, and a Joined/Join button showing the current membership.
    The button isn't clickable: `J` is what toggles it.
  - In Home, Popular, All, Saved and Hidden, it is titled with the feed name
    and shows a generic blurb with a "Create Post" button. A left click on
    it, exactly its 13 drawn cells (` Create Post ` on orange), opens the
    Create a post form like `C` (see Create a post). The button is drawn on
    its own, at the cells a centered line would take, so the cells recorded
    are the cells drawn; the box looks as it always did.
  - Below that are "Trending today" (the 4 posts with the most comments,
    across all posts regardless of feed, except hidden ones: hiding a trending
    post lets the 5th take its place) and "Popular groups" (top 5 by members).
  - **Short terminals:** boxes stack in that priority order. A lower box
    that doesn't fit whole is skipped rather than squeezed, so About always
    keeps its button. At 24 rows, Popular groups disappears first. Only
    About is drawn when there isn't room for it, and it is clipped at the
    bottom. A clipped About box whose button row is cut off records no
    Create Post region: at 110 columns the button is drawn, and clickable,
    from 12 rows.
- **Footer:** key hints, which change with the mode. There are separate sets
  for the feed, the feed with a kept search, search mode, the post view with
  and without a focused comment, the post view with a find active, the
  composer (replying, commenting or editing), the find bar, the Create a
  post form, a profile's Posts and Comments tabs, Saved's Posts and Comments
  tabs and the help overlay. They are
  constants next to `render_footer` (`FEED_HINTS`, `GROUP_HINTS`, ...),
  picked by `hints`. The plain feed set is `a/z vote`, `1-4 sort`, `[/] feed`,
  `/ search`, `s save`, `h hide`, `? help`, `q quit` (72 columns, counting
  the blank after the last hint). On a group feed it adds `J join` before
  `? help` (80 columns, exactly the limit). Every set must fit on one line at
  80 columns on every feed, Hidden and every group included, in both views,
  so the feed sets leave things out, and `?` lists all of them:
  - `enter open`. It was first dropped from the group set alone, when
    `J join` would have made that set 84 columns: Enter is the most
    guessable key, and a click on a card or a compact row opens it too.
    Adding `v view` would have made the plain set 84, so it left out
    `enter open` as well.
  - `v view`. Adding `? help` made the group set 88, so both sets gave up
    `v view` for it. Of the hints left, it is the only one whose action is
    already on screen: the view switch (`▦ Card` / `≡ Compact`) on the tab
    row names the current view and toggles it on a click, and it is drawn at
    80 columns. Every other hint is a key you can't guess, shortening labels
    (`[] feed`, `/ find`) saves only a column or two each, and dropping the
    same hint from both sets keeps them the same apart from `J join`. The
    trade-off: `v` is now found only through the switch or `?`.
  - `j/k` (which the post view set shows), `c`, and `Tab` (only `1-4` for
    sorting).
  - `m mark` (read / unread). It came after all of the above, with the group
    set already at the limit, so it is in neither set (nor in the post view
    set, also at 80); opening a post marks it read anyway, and `?` lists `m`.
  - `C create`. It came after `m mark`, with the group set at exactly 80 columns, so
    it is in neither feed set. The sidebar's "Create Post" button names the
    action and opens the form on a click, wherever the sidebar is drawn
    (100 columns and up), and `?` lists `C`. On a group feed, whose About
    box has the Join button instead, `C` and the help are the way in.
  - `u profile` (11 columns). It would make the plain set 83 and the group
    set 91, and the post view sets 90 and 88, so it is in none of them: `?`
    lists it under Feed and Post view, and a click on a card's `u/<author>`
    does the same. The kept-search set (63) could take it, but `u` showing
    only while a search is kept would suggest it needs one.

  The feed set with a kept search is unchanged and still lists `enter open`:
  `j/k move`, `enter open`, `/ edit search`, `esc clear search`, `q quit`.
  The search set is `type filter`, `w/ u/ flair: narrow`, `enter keep`,
  `esc clear` (the help lists `is:read/unread` too). The post view set is
  `j/k scroll`, `n/p comments`, `/ find`, `a/z vote`, `r reply`, `s save`,
  `? help`, `esc back` (79 columns). With a comment focused it is
  `n/p comments`, `/ find`, `a/z vote comment`, `enter collapse`, `? help`,
  `esc unfocus` (77). Both sets were close to the limit before `/ find` (8
  columns) came, so each gave something up:
  - `j/k scroll`, from the focused set (with it, that set was 90 before
    `/ find`), since a comment is only ever focused from the unfocused post
    view, whose set shows it, the arrow keys scroll too, and `j`/`k` still
    work. `vote comment` was the other candidate (shortening it to `vote`
    saves 8), but it is the one hint that says the votes now go to the
    comment rather than the post, which you can't guess.
  - `c share`, from the unfocused set, which was 80 columns, exactly the
    limit. It is the hint that does least (`c` only shows a toast), the feed
    sets leave `c` out for the same reason, and `?` lists it.
  - `r reply`, from the focused set, which `/ find` would have made 86. Like
    `j/k`, the unfocused set, which always comes first, shows it, and every
    expanded comment draws a `Reply` label right under its body that does
    the same on a click. `vote comment` stayed for the reason above, and
    shortening labels (`n/p next`, `enter fold`) saves 4 columns each and
    makes them vaguer. The trade-off: with a comment focused, `r` is found
    through the unfocused set, the `Reply` label or `?`.

  `e edit` and `D delete` are in no set. With both (18 columns) the focused
  set would be 95. A set of its own, used while one of your comments is
  focused, would only fit by giving up `/ find` and shortening `vote
  comment` to `vote` (78), and the footer would change under you as `n`/`p`
  moved between your comments and other people's, which have neither key.
  Every comment of yours draws `Edit` and `Delete` labels on its action row
  instead, right under its body, which do the same on a click, just as the
  `Reply` label stands in for `r reply`; and `?` lists both keys. The
  trade-off: `e` and `D` are found through the labels or `?`.

  The poll digits (`1`-`9`) are in no set either, not even while the open
  post's poll takes your vote. A votable poll draws `[1]`, `[2]`, ... before
  its options, naming the digit that votes for each, and a click on a row
  votes too, as the `Reply` label stands in for `r reply`. `1-4 vote` (10
  columns) would make the unfocused set 89, so it would cost a hint you
  can't guess, and a set of its own for votable polls would change under
  you the moment you vote, and from one post to the next. Once you have
  voted, or on a closed poll, the digits only toast, so there is nothing
  to hint. `?` lists `1-9`.

  With a find active (the bar closed with Enter on a match) the post view
  shows `n/p match`, `a/z vote comment`, `enter collapse`, `/ edit find`,
  `? help`, `esc clear` (77): the focused set, as a comment is always
  focused then, with `n/p` going to the matches, `/` editing the find and
  `esc` clearing it first, and leaving out `r reply` as that set does. The
  find bar's set is `type find`, `enter keep`, `esc cancel`. The composer's
  set is `type reply`, `enter post`,
  `esc cancel` when replying to a comment, `type comment`, `enter post`,
  `esc cancel` when commenting on the post, and `type edit`, `enter save`,
  `esc cancel` (35 columns) when editing one of your comments, since Enter
  saves rather than posts there. The Create a post form's set is
  `↓/↑ group`, `tab title/body`, `enter post`, `esc cancel` (51 columns):
  every key the form has but typing and Backspace, since none of them can be
  guessed and they all fit. It uses `↓/↑` because those are the keys (see
  the glyph rule). Neither the composer's, the find bar's nor the form's set
  has `? help`, since all three type `?` like any other printable
  key. While the help is open
  the footer shows `j/k scroll`, `g/G top/bottom`, `?/esc close` (42
  columns, so `close` still shows at 50; the help itself lists `PgDn`, `PgUp`
  and `Space`). The hints are the same in both views. A status toast
  (green, `✔ …`) replaces the hints until the next key press, left click or
  wheel event (see Mouse). `n`/`p` with a find active show
  `✔ Match k of N` the same way. While `D` asks, the row shows
  ` Delete this comment? ` (white, bold) and `(y/n)` (orange, bold) in
  place of the hints; the next key press, left click or wheel event answers
  it, so no toast shows with it. A profile has its own two sets, see
  Profiles, and so does Saved, see Saved's Comments tab.

  Saving comments changed what `s` does in the post view with a comment
  focused (it saves the comment, not the post), but no hint was wrong: the
  unfocused set's `s save` still saves the post, and the focused set never
  had `s`. `?` lists the new meaning.
- **Responsive:** the left nav shows only when the body is at least 70 columns
  wide, and the right sidebar only at 100 or more.

### Post cards

Card height is 2 border rows, plus 1 meta row, the wrapped title, up to 2
preview rows, 1 poll row on a post with a poll, and 1 action row. Here is
what goes on each row:

- **Vote column:** `▲` / score / `▼`. An upvoted post shows the arrow and score
  in orange, a downvoted one in periwinkle. Scores of 1,000 or more are
  compacted (`1.2k`), so a ±1 vote on a big post changes only the color, as on
  Reddit.
- **Meta row:** `w/<group> · Posted by u/<author> · <age>`, then a colored flair
  tag. Ages read `just now`, `Nh ago` (under 24h) or `Nd ago`. When the row is
  too wide, it shortens in this order:
  1. drop "Posted by" (`w/<group> · u/<author> · <age>`),
  2. drop the author,
  3. drop the flair,
  4. truncate with `…`.

  The post view's meta row follows the same rule.
- **Title:** bold white, wrapped. Once the post is read (see Read posts under
  Selection behavior) it is drawn `READ_TITLE` instead: `DIM` grey (the
  meta's `Rgb(129, 131, 132)`), not bold, like a visited link on Reddit. On a
  dark terminal that is plainly apart from bold white, yet still readable.
  Nothing else on the card changes: the meta, vote column, preview, action
  row, wrapping and `card_height` are the same, and the selected card keeps
  its orange border and highlighted vote column, read or not.
- **Preview:** the body with newlines flattened, wrapped, and cut to two rows
  with `…`. A post with no body (or only whitespace) has no preview rows,
  rather than one blank row: its card is 5 rows high (the borders, the meta
  row, a one-row title and the action row), just enough for the vote
  column's 3 rows, so `▼` sits beside the action row. Every seed post has a
  body, so this only shows on posts you write.
- **Poll row:** only on a post with a poll, right above the action row:
  the post view's poll header (see Polls), so `Poll · 732 votes`,
  `Poll · 1 vote · Voted` or `Poll closed · 1.8k votes`, with `Poll` (or
  `Poll closed`) white and bold and the rest dim, cut with `…` when it is
  too wide. Nothing on it is clickable but the card it is part of, which
  opens the post. `card_height` counts it, so the feed's offset upkeep,
  scrolling and every card's click regions (the card, `▲`/`▼`, `Save`,
  `u/<author>`) follow, in the feed and on a profile's Posts tab alike: the
  Save region is recorded on the action row below it. Cards without a poll
  are exactly as before, and compact rows don't change.
- **Action row:** `▤ N Comments   ↗ Share   ☆ Save   ···`. Save becomes an
  orange `★ Saved`.
- **Search highlighting:** every occurrence of a free-text search term (see
  Search) in the title and the two preview rows is drawn black on orange. The
  title keeps its bold, and the original-case text is shown. Overlapping
  matches merge into one run, a match that wraps highlights its part on each
  row (the line break draws nothing), and when the preview is cut only the
  visible part of a match is highlighted, never the `…`. In a read title the
  matches are black on orange just the same, between grey cells. The meta
  and action rows aren't highlighted. Highlighting only restyles cells:
  wrapping, `card_height` and scrolling are the same as without it, and with no
  free-text terms a card renders exactly as it would with no query. A
  profile's cards and rows are never highlighted (see Profiles).

### Compact rows

In the Compact view every post is exactly one row, with no border, in the
feed area below the tab box. The rows are `compact_row` in `ui.rs`, from left
to right:

```
 ▲  1.2k ▼ ★ We deleted 40k lines of dead code and t…  w/Engineering · 3h ago · ▤ 194
```

- a blank column, then the vote cluster `▲ <score> ▼`. The score is
  `compact()` right-aligned in `SCORE_WIDTH` = 5 columns (enough for
  `-1.2k` or `99.9k`, and a test checks every seed score ±1 fits), so the
  arrows, the star and the title start in the same columns on every row.
  Colors are the cards': an upvote draws `▲` and the score orange, a
  downvote `▼` and the score periwinkle, and otherwise the arrows are dim
  and the score white. All bold.
- `★` (orange) for a saved post, `☆` (dim) otherwise, then a blank. The
  title starts in column 13.
- the title, bold, whitespace runs shown as one space (as on cards), cut
  with `…` to the room left. A read post's title is `READ_TITLE` (grey, not
  bold), as on cards, and nothing else on the row changes.
- right-aligned and dim, `w/<group> · <age> · ▤ <comments>`, with `age` and
  `compact` as on cards, at least 2 blank columns after the title and 1
  blank column before the right edge.

**Shortening.** The meta shortens so that the title keeps at least
`MIN_TITLE` = 20 columns of room when it can. It drops, in order, the group
(`<age> · ▤ <comments>`), then the comment count (`<age>`), then the whole
meta. Only after that does the title's room go below 20. The room counts, not
the title's length, so at a given width every row shortens the same way
(apart from group names and counts of different lengths). With the 56-column
feed of a 110- or 80-column terminal that means `<age> · ▤ <comments>`. Below
14 columns there is no room for a title, and the row is just its first
`width` cells: it never draws past its area, down to 1 column.

**Selected row.** The whole row is on `HIGHLIGHT_BG` and its title is orange
(bold), like the active nav entry and the focused comment header. The vote
and star colors don't change. When the selected post is read its title stays
orange on the highlight and only loses its bold: the background alone is too
faint a mark on a dark terminal, so the orange is what keeps the row
plainly selected, while the missing bold still says it is read. Once the
selection moves on, the row's title turns grey.

**Search highlighting** works as on cards: every occurrence of a free-text
term in the visible part of the title is black on orange, in the original
case and still bold. A match cut by the `…` highlights only its visible part,
and the `…` keeps the title style. The meta isn't highlighted. With no
free-text terms a row renders exactly as with no query. It uses the same
`highlight_rows`, with one row whose leading text chars stop before the `…`.

**Scrolling:** `App.offset` is the index of the first card (or compact row)
drawn, and the renderer maintains it. It never exceeds `selected`, and it
advances until the selected card fits entirely. The last card on screen may
be clipped at the bottom edge. The Compact view uses the same rule with every
post 1 row high, so 17 posts fit at 24 rows against 2½ cards. Toggling the
view leaves `offset` alone and the first frame applies the rule: from Compact
to Card with a post far down selected, `offset` advances until that card is
fully on screen. From Card to Compact nothing needs to scroll (the cards from
`offset` to `selected` fit, so their rows do), and the top post stays at the
top.

### Empty feed

A feed can end up with nothing to show: a search with no hits, Rising +
Popular, Rising on a group whose posts are all 24h or older, Saved with
nothing saved, Hidden with nothing hidden, or a feed whose last card was
hidden. In that case the tab box stays, showing `0 posts`, and a centered,
wrapped message replaces the cards:

- With an active search: **"Hm... we couldn't find any results"** /
  "Double-check your spelling, or press esc to clear the search". A query
  only counts when it has a free-text term or a filter (`is:foo`, which
  matches nothing, included). One with no effective terms (`w/`, `is:`,
  `   `, `" "`) can't be what emptied the feed, so the message is chosen as if
  there were no query. The header still shows it.
- In Saved, when no post is saved: **"No saved posts yet"** / "Press s on any
  post to save it".
- In Hidden, when no post is hidden: **"No hidden posts"** / "Press h on any
  post to hide it".
- Otherwise, including Saved when Rising hides every saved post or every saved
  post is hidden, and Hidden when Rising hides every hidden post: **"Nothing
  here yet"** / "Try another sort with 1-4, or another feed with [ and ]".

Saved's Comments tab has its own: with no comment in its list, **"No saved
comments yet"** / "Press s on a focused comment to save it", centered and
wrapped the same way, with the box's bottom edge showing `0 comments`. Its
Posts tab is the feed above and keeps its messages.

In an empty feed, Enter, voting, saving, hiding and `m` do nothing.

### Profiles (`u`)

`u` on the selected card or compact row (in any feed, either view, with or
without a kept search; nothing in an empty feed), or a left click on a
card's `u/<author>`, opens that author's profile. `u` in the post view opens
the focused comment's author's, or the post's author's when nothing is
focused, a find active or not (a focused `[deleted]` stub is no one's: `u`
only toasts `This comment was deleted`). Like the post view, the profile replaces the
feed column; the header, nav, sidebar and footer stay. Rendered at 110×24,
`u` then `t` on the frontpage:

```
╭────────────────────────────────────────────────────────────────────────────────────────────────────────────╮
│ ◉  workit     ⌕ Search Home                                                           ● u/you  ✦ 1.3k karma│
╰────────────────────────────────────────────────────────────────────────────────────────────────────────────╯
╭────────────────────╮╭ u/dana_k ────────────────────────────────────────────╮╭ u/dana_k ────────────────────╮
│ ⌂ Home             ││ Posts 1   Comments 4                                 ││ 1.2k post karma              │
│ ↗ Popular          │╰──────────────────────────────────────────────────────╯│ 708 comment karma            │
│ ◎ All              │╭──────────────────────────────────────────────────────╮│                              │
│ ☆ Saved            ││ w/Engineering · We deleted 40k lines of dead code a… ││ 1 post · 4 comments          │
│ ⊘ Hidden           ││ ▲ 120 ▼ · 2h ago                                     │╰──────────────────────────────╯
│                    ││ Next goal: delete the code that deletes the code.    │╭ Trending today ──────────────╮
│ GROUPS             │╰──────────────────────────────────────────────────────╯│ Hackathon 2026 is happening… │
│ ● w/Engineering    │╭──────────────────────────────────────────────────────╮│ w/Announcements · 545 comme… │
│ ● w/RemoteWork     ││ w/Engineering · We deleted 40k lines of dead code a… ││ Biscuit got his own visitor… │
│ ● w/OfficeLife     ││ ▲ 98 ▼ · 2h ago                                      ││ w/DogsOfTheOffice · 406 com… │
│ ● w/Hackathon      ││ They are resting now.                                ││ Unpopular opinion: most of … │
│ ○ w/Announcements  │╰──────────────────────────────────────────────────────╯│ w/Engineering · 393 comments │
│ ● w/Foodies        │╭──────────────────────────────────────────────────────╮│ New building opens Monday: … │
│ ○ w/DogsOfTheOffice││ w/Engineering · Unpopular opinion: most of our micr… ││ w/Announcements · 332 comme… │
│ ● w/OncallSurvivors││ ▲ 260 ▼ · 12h ago                                    │╰──────────────────────────────╯
│                    ││ A distributed monolith is the worst of both worlds   │
│                    ││ and I've lived in three.                             │
│                    │╰──────────────────────────────────────────────────────╯
╰────────────────────╯╭──────────────────────────────────────────────────────╮
 j/k move  t posts  enter open  a/z vote  ? help  esc back
```

- **Tabs.** A box titled `u/<name>` holds one row, ` Posts N   Comments M`,
  where N and M count what each tab lists. The active tab is drawn like the
  active sort tab (orange, bold, underlined), the other dim. A profile
  always opens on Posts at the top; `t` switches tabs, and each tab keeps
  its own selection and scroll for as long as the profile is open.
- **Posts** lists the author's posts that aren't hidden, from every group,
  joined or not, newest first (`hours_ago` ascending, ties in seed order).
  They are cards or compact rows, drawn by the same `render_card` and
  `render_compact_row` as the feed, in the current view: selected, read,
  voted and saved posts look exactly as they do there. The one difference:
  nothing is highlighted. Search isn't available in a profile and a kept
  feed search doesn't filter its lists, so lighting its terms there would
  suggest a filter that isn't applied (`card_highlights` gives no
  highlights in `Mode::Profile`). Comment entries never highlight either.
  The feed and the post view (a post opened from the profile included)
  highlight as before, and so does the kept search back in the feed.
- **Comments** lists every comment by the author on every post, a hidden
  post included, newest first, ties in seed order (by post, then in
  pre-order within it). Comments under a collapsed ancestor are listed too:
  collapsing is the post view's state, not the comment's. A `[deleted]`
  stub is no one's, so it is on no Comments tab, u/you's included. Each
  entry is a
  bordered box like a card (orange when selected): `w/<group> · <post
  title>` cut with `…`, then `▲ <score> ▼ · <age>` colored like a comment's
  votes in the post view, then the body cut to 2 rows with `…` like a card
  preview (`preview_text`).
- **Lists are never stored.** `App::profile_posts` and
  `App::profile_comments` work them out from `posts` whenever they are
  needed, so coming back to a profile shows the posts and comments as they
  are now: a vote you cast, a comment you wrote (u/you's profile lists it),
  an edit (its new text) or a delete (gone from u/you's list). Only the
  selection and scroll are kept, as indices (`Spot`).
- **Empty tabs** show a centered message in place of the list:
  **"u/<name> hasn't posted yet"** / "Press t to see their comments", or
  **"u/<name> hasn't commented yet"** / "Press t to see their posts".
- **Scrolling** follows the feed's rule (see Scrolling): the renderer keeps
  the selected entry fully on screen, writing the tab's `offset` back.
- **Sidebar.** An About box titled `u/<name>` replaces the feed's About box:
  the post karma (the sum of the current scores of all of the author's
  posts, hidden ones included), the comment karma (the same for their
  comments, `[deleted]` stubs left out), and `N posts · M comments`, how
  many of each they wrote (hidden posts counted, so N can exceed the Posts
  tab's count; stubs not counted). Scores already
  include your votes, so your votes count. It has no button. The stacking
  rules on short terminals still apply, and Trending today stays.
- **Header.** Unchanged, placeholder or kept query included. Search isn't
  available in a profile: `/` and a click on the box do nothing.
- **Footer.** Two sets, one per tab, so `t` names where it goes: on Posts
  `j/k move`, `t comments`, `enter open`, `a/z vote`, `s save`, `v view`,
  `? help`, `esc back` (78 columns), and on Comments the same with
  `t posts` and neither `s save`, which does nothing there, nor `v view`
  (59). Comment entries look the same in both views, so on that tab `v`
  changes nothing you can see (only the Posts tab and the feed): a capture
  of the real binary showed the Card and Compact Comments screens
  identical under a footer offering `v view`. `v` still works there, with
  its toast, and `?` lists it. The Posts set
  had room for one of `v view` and `m mark` and took `v`: a profile has no
  view switch on screen to find it by, while opening a post marks it read
  anyway. Both leave out `c` (only a toast), as the feed sets do. `?` lists
  every key.
- It draws without panicking down to 1×1, and fits at 80×24 and 110×24.
  It uses no new glyph.

**Going back.** `Esc`, `q` and `Backspace` go back (see Selection behavior
for what is restored). A post opened from the profile (`Enter`, or a click)
is an ordinary post view, except that its last step back (`q`, `Backspace`,
or the `Esc` after the find and the focus are cleared) lands on the
profile, on the same tab with the same selection and scroll. `u` there
opens that author's profile in place of the current one, fresh (Posts, at
the top), even for the same author, and going back from it lands where the
first profile was opened from: there is one return point, not a history.

### Post view (Enter)

The post replaces the feed column. The header, nav, sidebar and footer stay,
as on Reddit's post page. Opening it marks the post read (see Read posts);
the post view itself looks the same, read or not. It shows:

- the meta row, the full title, the full body (newlines kept), and an action
  row with the votes. A post with no body (one of yours can have none) has
  no body rows: one blank row separates the title from the action row, as
  it separates the title from a body. On a post with a poll, the poll
  block (see Polls) and one blank row go between the body (or that blank
  row after the title) and the action row,
- a rule and "Sort by: Best ▾" (decorative),
- the comment tree, in pre-order (a comment, then its replies, then its next
  sibling). Each reply level adds a `│ ` guide. Each comment shows its
  author and age, its wrapped body, `▲ score ▼   Reply   Share   ☆ Save`,
  and a trailing guide line. `Reply` opens the composer (see below, and
  Mouse). `Share` is decorative. `☆ Save` (`★ Saved` once saved) saves the
  comment (see Saving comments). Your own comments' action row goes on with
  `   Edit   Delete`, an edited comment's header ends in ` · edited`, and a
  deleted one with replies is a `[deleted]` stub (see Editing and deleting
  your comments).
- "··· N more comments", where N is `comment_count` minus the comments in the
  tree. It counts the whole tree, so collapsing doesn't change it. A comment
  you write adds 1 to both, and a comment you delete takes 1 from both (a
  stub, which stays in the tree, takes nothing from either), so neither
  changes N.

**Comment focus.** When a post is opened, no comment is focused. `n` focuses
the next visible comment in display order (the first one when nothing is
focused), and `p` the previous one (nothing when nothing is focused). Both
stop at the ends, and do nothing on a post without comments. The
focused comment's header row (`u/<author> · <age>`, ` · edited` on an
edited comment, `[deleted]` in place of the author on a stub, and the `[+]`
and reply count when collapsed) is drawn like the active nav entry: orange on the
highlight background, bold. `Esc` clears the focus and stays in the post; the
next `Esc` goes back to the feed. `q` and `Backspace` always go back (unless
the help is open: then `q` closes it, see Help overlay). For a post opened
from a profile, "back" is the profile (see Profiles).

**Comment votes.** With a comment focused, `a`/`z` vote on it instead of the
post, with the same arithmetic (see Selection behavior). An upvote draws its
`▲` and score orange, a downvote its `▼` and score periwinkle; with no vote
they stay dim. Scores of 1,000 or more are compacted, as on cards. Voting
never reorders comments ("Sort by: Best" is decorative). Votes are stored on
the `Comment`, so they last for the session like post votes, and are saved
on quit like them (see Persistence). `s` saves the focused comment too (see
Saving comments), while `c` always acts on the post.

**Collapsing.** `Enter` toggles collapse on the focused comment, and does
nothing with no focus. A collapsed comment is two rows: its header with a
`[+] ` prefix before `u/<author>`, ending in ` (N replies)` (` (1 reply)`, or
nothing for none) where N is `Comment::total() - 1`, and its trailing guide
row. Its body, action row and every descendant are hidden, and `n`/`p` skip
the descendants. Expanded comments carry no marker. Each comment keeps its
own state, so a collapsed reply is still collapsed after its parent is
collapsed and expanded again. Focus and collapse state reset every time a
post is opened from the feed; votes don't.

**Keeping the focus on screen.** After `n` or `p` moves the focus, the
composer or the find bar opens (and shrinks the viewport), a submit focuses
your new comment, a delete moves the focus on, or the find moves the focus
to a match, the next render
scrolls by the least amount that brings the focused
comment's header row into view, up or down (none if it is already visible,
or if nothing is focused). It happens once: `n`/`p`, opening the composer
and the submit set `Thread.reveal` and the renderer clears it, so `j`/`k`/`PgUp`/
`PgDn`/`Space`/`g`/`G` then scroll freely. `n` or `p` stopped at an end
doesn't move the focus and doesn't scroll. (With a find active, `n`/`p`
wrap instead, so they always move to a match and reveal it.) Collapsing
doesn't scroll either:
it only removes rows below the focused header, so a header on screen stays
on screen even when the scroll is clamped to the shorter content.

**The composer (`r`).** In the post view, `r` opens the composer: with a
comment focused it replies to that comment, with none it writes a top-level
comment on the post. Clicking a comment's `Reply` label does the same for
that comment, focusing it first (see Mouse). `r` does nothing in the feed and
is typed into the query in search mode. The composer is a bordered box
(orange, like the post box) docked at the bottom of the post column, across
its full width, 3 text rows high (5 with the border). Its title says what it
answers, ` Replying to u/<author> ` or ` Commenting on the post `, and its
bottom border shows, right-aligned, `<n>/500`: the number of chars typed. The
post view keeps working above it as a scrolled viewport in the remaining
height: its scroll clamp, the reveal and its click regions are computed for
the shorter area, exactly as if the terminal were 5 rows shorter. The header,
nav, sidebar and footer stay as they are; only the footer's hints change.
When the column is shorter than 5 rows, the composer takes all of it and is
clipped, and the post view gets none.

The draft is word-wrapped like comment bodies (`wrap`), and a cursor cell
(the search box's orange `▏`) is drawn right after the last char. A trailing
whitespace run shows as one space before the cursor, as `wrap` shows a run
between words, and when the last row is full the cursor starts a new one
(`draft_rows` in `ui.rs`). When the draft needs more than 3 rows, the box
shows the last 3, so the cursor is always visible.

**Keeping what you answer on screen.** The composer takes 5 rows from the
bottom of the post viewport, so a focused comment whose header was in those
rows would end up under it, and you would type a reply to something you
can't see. Opening the composer (by `r` or a click on `Reply`) therefore
asks for the same reveal as `n`/`p`: the first frame with the composer
scrolls the shrunk viewport by the least amount that keeps the focused
header row visible. A header already above the composer doesn't scroll,
and with nothing focused (a top-level comment) nothing scrolls. A header in
the last 5 rows lands on the last row above the composer. Esc must give back
the view you had, so `Mode::Compose` keeps two scrolls: `scroll`, the shrunk
viewport's (moved by that reveal), and `restore`, the post view's scroll
from just before the composer opened. Esc returns to `Mode::Post` with
`restore`, exactly the old scroll, and drops a reveal not yet drawn so it
can't move it. A submit carries `scroll` on, since that is the view you
were looking at, and then reveals the new comment as usual.

While it is open, every printable key is typed into the draft (see Key
bindings), up to 500 chars. Enter submits, Esc cancels: the draft is
discarded and you are back in the post view with the same focus and the
scroll from before it opened. The focus can't move while the composer is
open (no key reaches the post view and the mouse is ignored), so
`Thread.focus` is what it answers.

**Submitting.** Enter on a draft that is empty or only whitespace does
nothing and keeps the composer open. Otherwise the composer closes and the
draft, trimmed at both ends, becomes a new comment (`Comment::yours`):

- by `u/you` (the user in the header), `just now` (`hours_ago` 0), already
  upvoted by you: `vote` `Up` and `score` 1, so `a` clears it to 0 and `z`
  flips it to -1 with the usual `cast` arithmetic;
- placed **first** among its siblings, as Reddit shows your new comment at
  the top: first among the post's top-level comments, or first among the
  focused comment's replies. Replying to a collapsed comment expands it, so
  the reply is visible;
- the post's `comment_count` goes up by 1, so its card shows the new total,
  while `··· N more comments` stays the same;
- the focus moves to the new comment and the next render reveals it once,
  like `n`/`p`;
- toast: `Comment posted` or `Reply posted`.

It works on any post (a hidden one, one with no seeded comments) and on any
comment, your own included, at any depth. Inserting shifts the paths of
later siblings; see Data model for how the focus and collapse state follow.
Your comments behave like any other (focus, votes, collapse, replies) but are
never saved (see Persistence).

Free-text search terms are highlighted in the title and body the same way as
on the cards, whenever a query is set (so a post opened from a searched feed
stays highlighted), whether or not a comment is focused. The meta row and
comments, `[+]` headers included, are never highlighted by the feed query,
and highlighting doesn't change the content height or the scroll clamping.
Comment bodies are highlighted by the find instead (see Find in comments),
and only by it.

### Polls

Three seed posts carry a poll, like Reddit's: the microservices post
(Engineering) and the Sydney one (RemoteWork) are open, and open enrollment
(Announcements) is closed. Rendered at 110×30, the microservices post's poll
block before `1`:

```
│ ● w/Hackathon      ││ Poll · 732 votes                                     ││ Biscuit got his own visitor… │
│ ○ w/Announcements  ││ [1] Merge them into one service                      ││ w/DogsOfTheOffice · 406 com… │
│ ● w/Foodies        ││ [2] Keep the 14 services                             ││ Unpopular opinion: most of … │
│ ○ w/DogsOfTheOffice││ [3] Depends on the team                              ││ w/Engineering · 393 comments │
│ ● w/OncallSurvivors││                                                      ││ New building opens Monday: … │
│                    ││ ▲ 921 ▼   ▤ 393 Comments   ↗ Share   ☆ Save   ···    ││ w/Announcements · 332 comme… │
```

and after it:

```
│ ● w/Hackathon      ││ Poll · 733 votes · Voted                             ││ Biscuit got his own visitor… │
│ ○ w/Announcements  ││ ✓ Merge them into one service ██████████░░░░░░░  56% ││ w/DogsOfTheOffice · 406 com… │
│ ● w/Foodies        ││   Keep the 14 services        ██░░░░░░░░░░░░░░░  12% ││ Unpopular opinion: most of … │
│ ○ w/DogsOfTheOffice││   Depends on the team         █████░░░░░░░░░░░░  32% ││ w/Engineering · 393 comments │
```

**The block** (`poll_lines` in `ui.rs`) sits between the body (or the
title, for a post with no body) and the action row, followed by one blank
row. Its first row is the header: `Poll · N votes` while the poll is open,
`Poll closed · N votes` once closed, with ` · Voted` appended once you have
voted (`poll_header`, which a card's poll row uses too). `Poll` or `Poll
closed` is white and bold, the rest dim. Then one row per option, in
order:

- **Votable** (open, and you haven't voted, `Poll::votable`): `[k] <label>`,
  `k` counting from 1, `[k]` orange and bold, the label white. No counts,
  bars or percentages: the results stay hidden until you vote.
- **Results** (you voted, or it is closed): `✓` (orange) on your choice and
  a blank on the others, the label padded to the longest label, a bar,
  and the percentage right-aligned in ` 100%`'s five columns. Your choice's
  label and percentage are white and bold and its bar orange; the others'
  labels are grey, their bars and percentages dim. The bar's empty part is
  `░` in the border color. A closed poll you never voted on marks nothing.

**Counts and percentages.** A poll's total is the sum of its options'
votes (`Poll::total`). It reads `1 vote` for one and `N votes` otherwise,
`N` short like a comment count (`compact`: `732`, `1.8k`). An option's
percentage is `(100 × votes + total / 2) / total` in integer arithmetic,
rounded half up (412 of 732 is `56%`, 1 of 3 is `33%`), and `0%` with no
votes at all (`Poll::percent`, in `u64` so it can't overflow). Percentages
aren't adjusted to add up to 100: three equal options show `33%` each. A
bar of `B` cells fills `(B × votes + total / 2) / total` of them.

**Narrow widths.** No row is ever wider than the post view's text area:

- `✓ ` takes 2 columns and the percentage 5. The label column and the bar
  share the rest, with a blank between them. The label column is as wide
  as the longest label and the bar takes what is left, up to
  `POLL_BAR_MAX` = 20, so it stays a bar on a wide terminal.
- With less room than the longest label plus a bar of `POLL_BAR_MIN` = 4,
  the bar shrinks to 4 and the label column takes the rest, cutting a
  longer label with `…`, as long as that leaves it `POLL_LABEL_MIN` = 12
  columns. Below that the bar goes: the label (cut with `…`) and the
  percentage are left. Under 7 columns the row is just cut.
- A votable row, and the header, are cut with `…` when they don't fit.

The block is part of the post view's lines, so the scroll clamp, the
reveal of a focused comment and the comment headers', `Reply`, `Edit` and
`Delete` regions are worked out as before, below it, and the poll scrolls
with the rest. A post without a poll draws exactly as before.

**Voting.** In the post view, focused comment or not and a find active or
not, the digit `k` votes for option `k` of the open post's poll
(`App::vote_poll`): that option's count goes up by 1, it becomes your
choice, and the toast reads `Vote recorded`. The poll then shows its
results. A left click on an option's row of a votable poll does the same
(see Mouse). After that:

- a digit naming no option (`0`, `5` on a four-option poll), or a digit on
  a post with no poll, does nothing, as it always did;
- on a closed poll every option's digit toasts `This poll is closed` and
  changes nothing. A closed poll says so first, voted on or not (one you
  voted on before it closed can only come from the state file);
- once you have voted, every option's digit toasts `You already voted` and
  changes nothing. A vote can't be changed or taken back.

A poll vote doesn't change the post's score, its vote, its read state, the
focus, the find or the feed's order (nothing is rebuilt). The digits keep
their other meanings: `1`-`4` still set the sort in the feed, digits do
nothing in a profile, are typed in search mode, the composer, the find bar
and the Create a post form, are swallowed while the help is open, and
just cancel while `D` asks. Your choice and its extra vote are saved (see
Persistence); whether a poll is closed is the seed's.

### Find in comments (`/`)

`/` in the post view, with or without a focused comment, opens the find bar.
`/` in the feed is still feed search, and `/` in search mode, the composer,
the find bar and the Create a post form is typed like any other printable
key.

**The bar** is a bordered box (orange, like the composer) docked at the
bottom of the post column, across its full width, one text row high (3 with
the border), titled ` Find in comments `. It shows the text as typed and the
search box's orange `▏` cursor right after it; text too long for the row
shows its end, so the cursor stays visible. Its bottom border shows,
right-aligned, `k/N`: the current match and the number of matches, `0/0`
with no match, and nothing while the text is empty. It docks exactly like
the composer: the post view keeps working above it as a viewport 3 rows
shorter (scroll clamp, reveal and click regions included), opening it asks
for a reveal of the focused header, the header, nav, sidebar and footer stay,
and when the column is shorter than 3 rows the bar takes all of it and is
clipped. It never panics, down to 1×1.

**What matches.** The text is one literal phrase: no quotes, no filters,
trimmed at both ends (`Query::phrase` makes a `Query` with that one folded
free-text term, or none when it is blank). A comment matches when its
**body** contains the phrase, compared as feed search compares free text
(`fold`: case-insensitive one char at a time, whitespace runs as one space,
`jalapeño` and `İ` included). Every comment in the tree counts, at any depth,
under a collapsed ancestor or not, yours included (an edited one by its new
text), except a `[deleted]` stub, which has no text left. Authors, the title and
the post's body never match. Matches are numbered in tree pre-order, which is
`CommentPath` order: a parent's path is a prefix of its replies'.

**Matches are never stored.** `find_matches` walks the whole tree whenever
they are needed (a keystroke, `n`/`p`, a frame with the bar open). The
current match is simply `Thread.focus`, and `k` is its number among the
matches (0 when the focused comment isn't one, which a click with a find
active can cause, see below). The focus is already shifted by `make_room`,
so a comment you write can't leave a stale match behind: one that matches
just becomes a match, the count goes up and the later matches renumber. A
delete or an edit can only take matches away: a removed comment, a stub or
an edited body that no longer has the phrase stops being one, and the
later matches renumber. If none is left, the find is cleared (an active
find always has a match). Otherwise it stays, and the focus goes where the
delete rule puts it, even onto a comment that isn't a match (`k` is 0
then, as after a click).

**Typing.** The bar is modal like the composer (see Key bindings). On every
change of the text, the focus moves to the first match at or after the
comment that was focused when the bar opened (the first match in the tree
when nothing was), wrapping to the first match when there is none after it,
and that match is shown. Typing is tentative: each change starts again from
the focus and the collapsed set from when the bar opened (`Find.before`),
not from the previous match, so only what the current match needs is
expanded. A prefix that matched something under a collapsed comment doesn't
leave it expanded once the text has moved on: typing `s` may expand a
thread to show a reply, and `see` matching another comment collapses that
thread again. With no match (or blank text) both the focus and the collapsed
set are back to what they were when the bar opened.

**Showing a match** (`Thread::show`, for typing and for `n`/`p`) expands
every collapsed ancestor of it, and the match itself if it is collapsed (its
body is what matched), focuses it and reveals its header once, like `n`/`p`.
No other comment's collapse state changes. Enter keeps exactly what the
current match needed.

**Leaving the bar.**

- `Enter` closes it. With a match, the find stays **active**: the focus
  stays on the current match and the highlights stay. With blank text or no
  match there is no active find, and the focus stays where typing left it
  (back where it was). Like a submit, Enter carries the shrunk viewport's
  scroll on.
- `Esc` cancels: the bar closes, no find is active (even one that was active
  before `/` reopened the bar), and the focus, the collapsed set and the
  scroll are exactly as before `/`, whatever typing expanded or scrolled.
  `Mode::Find` keeps the composer's `scroll`/`restore` pair for the scroll,
  and `Find.before` keeps a copy of the thread from when `/` opened the bar;
  Esc puts both back, and drops a reveal not yet drawn.

**An active find.** With the bar closed and a find active:

- `n`/`p` go to the next / previous **match** after / before the focus, in
  pre-order, not the next visible comment. They wrap at both ends (so with
  one match they stay on it), show the match as above, and toast
  `Match k of N`.
- `/` reopens the bar with the same text and the cursor at its end, moving
  nothing; typing then looks from the focus at that moment.
- `Esc` clears the find first, leaving the focus where it is; the next `Esc`
  unfocuses, and the next goes back to the feed, as without a find.
- Every other key works as without a find: votes on the focused comment,
  `Enter` collapsing (the focused match included; `n`/`p` still visit every
  match, expanding as needed), `r` and the composer, `s` (saving the
  focused match), `c`, `?` and scrolling.
- The mouse works as without a find (a click on a header focuses it, a click
  on `Reply` replies), and the find stays active.

**Highlighting.** While the bar is open or a find is active, every
occurrence of the phrase in every visible comment body is drawn black on
orange, like feed search highlights, in the original case, through the same
`Query::highlights` and `highlight_rows`. A match wrapped across rows lights
its part on each. It only restyles cells, so the content height and the
scroll clamp are the same as without it. Bodies never take the feed query's
highlights, and the title and post body keep the feed query's.

**Lifetime.** The find is session state for the open post: `App.find` is
cleared when you go back to the feed (`q`, `Backspace`, the last `Esc`) and
when a post is opened. It is never saved, and the state file doesn't change.

The renderer clamps the scroll position to the content height (after any
collapse) and writes it back into `Mode::Post { scroll }`. So `G` followed by
`k` moves right away, instead of first counting down from `u16::MAX`.

### Editing and deleting your comments (`e`, `D`)

Like Reddit, a comment you wrote this session (`Comment::mine`) can be
edited and deleted from the post view, and no other can. No seed comment is
ever yours, so any reply under one of yours is yours too. Rendered at
110×30 after editing `short`, deleting `my first take` (which has a reply),
then `D` on `short` again, scrolled to the bottom:

```
│ ⌂ Home             ││ ▲ 10 ▼   ▤ 10 Comments   ↗ Share   ☆ Save   ···      ││ Your personal workit         │
│ ↗ Popular          ││ ──────────────────────────────────────────────────── ││ frontpage. Come here to      │
│ ◎ All              ││ Sort by: Best ▾                                      ││ check in with your favorite  │
│ ☆ Saved            ││                                                      ││ groups.                      │
│ ⊘ Hidden           ││ u/ann · 1h ago                                       ││                              │
│                    ││ ann says hi                                          ││          Create Post         │
│ GROUPS             ││ ▲ 5 ▼   Reply   Share   ☆ Save                       │╰──────────────────────────────╯
│ ● w/Engineering    ││ │                                                    │╭ Trending today ──────────────╮
│ ● w/RemoteWork     ││ [deleted] · just now                                 ││ Mine title                   │
│ ● w/OfficeLife     ││ [deleted]                                            ││ w/Engineering · 10 comments  │
│ ● w/Hackathon      ││ │                                                    │╰──────────────────────────────╯
│ ○ w/Announcements  ││ │ u/you · just now                                   │╭ Popular groups ──────────────╮
│ ● w/Foodies        ││ │ my follow-up                                       ││ 1  w/Announcements  96k      │
│ ○ w/DogsOfTheOffice││ │ ▲ 1 ▼   Reply   Share   ☆ Save   Edit   Delete     ││ 2  w/Engineering  48.2k      │
│ ● w/OncallSurvivors││ │ │                                                  ││ 3  w/OfficeLife  30.5k       │
│                    ││ u/you · just now · edited                            ││ 4  w/DogsOfTheOffice  25.1k  │
│                    ││ short, now edited                                    ││ 5  w/RemoteWork  21.9k       │
│                    ││ ▲ 1 ▼   Reply   Share   ☆ Save   Edit   Delete       │╰──────────────────────────────╯
│                    ││ │                                                    │
│                    ││ u/fay · 1h ago                                       │
│                    ││ fay says hi                                          │
│                    ││ ▲ 5 ▼   Reply   Share   ☆ Save                       │
│                    ││ │                                                    │
│                    ││ ··· 5 more comments                                  │
╰────────────────────╯╰──────────────────────────────────────────────────────╯
 Delete this comment? (y/n)
```

**The action row.** Each of your comments that isn't a stub reads
`▲ score ▼   Reply   Share   ☆ Save   Edit   Delete`: the usual row, then
`Edit` and `Delete` styled like `Reply` (dim, bold), three blanks apart.
Other people's comments keep `▲ score ▼   Reply   Share   ☆ Save`. A click on `Edit` or
`Delete` acts like `e` or `D` on that comment, focusing it first (see
Mouse). Like every row, it is clipped at narrow widths.

**Editing (`e`).** With one of your comments focused, `e` opens the
composer on it, editing it. It is the composer above in every way (docked
at the bottom of the post column, 3 text rows, the viewport shrunk and the
focused header revealed, every printable key typed, Ctrl and Alt chords
ignored, the mouse ignored) except:

- its title is ` Editing your comment `, and its footer set `type edit`,
  `enter save`, `esc cancel`;
- the draft starts as the comment's current body, the cursor at its end, so
  `<n>/500` counts the prefilled text (your comments have at most 500 chars,
  so the prefill always fits);
- Enter on empty or whitespace-only text does nothing, as for a reply.
  Otherwise the text is trimmed. Equal to the current body, the composer
  closes and nothing changes (no toast). Different, it becomes the body,
  the comment is marked `edited` and the toast reads `Comment edited`. The
  focus stays on the comment, and its path, score, vote, age, replies and
  collapse state don't change: nothing is inserted or moved. Like a submit,
  Enter carries the shrunk viewport's scroll on;
- Esc leaves the comment as it was and restores the scroll from before the
  composer opened, exactly as for a reply.

`App.editing` says the composer is editing; `r` and a `Reply` click open it
answering, as before. An edited comment's header reads `u/you · <age> ·
edited`, the marker in the dim age style, also when collapsed:
`[+] u/you · <age> · edited (N replies)`. `e` on someone else's comment
shows the toast `You can only edit your own comments`; with no comment
focused it does nothing.

**Deleting (`D`).** With one of your comments focused, `D` asks first: the
footer row shows `Delete this comment? (y/n)` in place of the hints
(`App.deleting` holds the comment, always the focused one). `y` deletes.
Any other key press, left click or wheel event cancels and does nothing
else (`n` doesn't move the focus, `q` doesn't go back, a click on a header
doesn't focus it); the events the app ignores (moves, releases and the
rest) don't answer. Ctrl-C still quits. Then:

- **No replies:** the comment is removed from the tree. Its later siblings,
  and everything under them, move up one index, the reverse of an insert
  (see Data model). `comment_count` goes down by 1, so `··· N more
  comments` stays the same.
- **With replies:** it becomes a `[deleted]` stub in place, at the same
  path (`Comment::deleted`, its body emptied, its `saved` cleared). Its
  header reads `[deleted] · <age>` and its body is one dim row, `[deleted]`.
  It has no action row (no arrows, score, `Reply`, `Share`, `☆ Save`, `Edit`
  or `Delete`), and
  its replies are drawn as usual at their usual depth. `comment_count`
  doesn't change. The stub is focused with `n`/`p` and collapsed like any
  comment (by `Enter` or a click on its header), and its `[+]` header still
  counts its replies.
- **A stub left with no replies is removed too.** Deleting the last reply
  under a stub removes the stub as well, as a leaf delete would, and so on
  up the tree; `comment_count` goes down by the number of comments removed.
- **The focus.** A stub keeps it. When comments are removed, it moves to
  the comment that took the topmost removed one's place among its siblings,
  else the previous sibling, else the parent, and with none of those (the
  post's last comment) nothing is focused. The new focus is revealed once,
  like `n`/`p`.
- The toast reads `Comment deleted`. `D` on someone else's comment shows
  `You can only delete your own comments`; with no comment focused it does
  nothing.
- **A saved comment is unsaved** by its delete: removed outright, or a stub
  whose `saved` is cleared, so it leaves Saved's Comments tab at its next
  rebuild. Its saved replies stay saved.

**Stubs are no one's.** On a focused stub, `a`/`z` (no vote, no score
change), `r`, `e`, `D` and `u` are refused with the toast `This comment was
deleted`. `s` does nothing, not even toast: a stub is never saved, and with
a comment focused `s` is about the comment, not the post (see Saving
comments). `m` and `c` still act on the post, and the scrolling keys,
`n`/`p`, `Enter`, `/` and `?` work as on any comment. A stub never matches a
find, isn't on u/you's Comments tab or Saved's and isn't counted in u/you's
comment karma or comment count. It stays `mine`, so like everything of yours
it is never written to the state file.

`e`, `D` and `y` are typed like any printable key in search mode, the
composer, the find bar and the Create a post form, do nothing in the feed
and in a profile (`y` does nothing in the post view either, unless `D`
asked), and are swallowed while the help is open.

### Saving comments (`s`)

Like Reddit's Save under every comment, any comment that isn't a stub can
be saved, yours included, and saved comments are listed on Saved's
Comments tab (below).

- **`s`** in the post view (`Mode::Post`, a find active or not) with a
  comment focused saves or unsaves **that comment**, with the toast
  `Comment saved` or `Comment unsaved`. With no comment focused it saves or
  unsaves the post exactly as before (`Post saved` / `Post unsaved`).
  Before comments could be saved, `s` saved the post even with a comment
  focused; to save the post now, `Esc` the focus first (or use `s` on its
  card).
- **The label.** Every expanded comment that isn't a stub has a save label
  after `Share` (before `Edit` on yours): `☆ Save`, or `★ Saved` once
  saved, styled exactly as a card's (dim and bold, or orange and bold). A
  left click on it, exactly its drawn cells, focuses that comment and saves
  or unsaves it, as `s` would, with the same toast and no reveal (it is on
  screen). It is recorded like `Reply` (see Click regions), and works in
  the post view only.
- **Stubs** can't be saved: `s` on a focused one does nothing and shows no
  toast, and they have no label.
- **Yours** can be saved, for the session only: like everything of yours
  they never reach the state file (see Persistence). Deleting one unsaves
  it (see Editing and deleting your comments).
- **Posts and comments are apart.** Saving a comment never touches its
  post's `saved`, and saving the post never touches its comments'.

Saving a comment rebuilds nothing, moves no focus but a click's, and
scrolls nothing. `☆` and `★` were already drawn by cards and compact rows,
so no new glyph is involved.

### Saved's Comments tab (`t`)

Saved has two tabs, like Reddit's Saved page: **Posts**, which is the Saved
feed as it always was, and **Comments**. Captured from the real binary in a
110×24 tmux pane, after saving two comments of the first Home post, then
`]]]` and `t`:

```
╭────────────────────────────────────────────────────────────────────────────────────────────────────────────╮
│ ◉  workit     ⌕ Search Saved                                                          ● u/you  ✦ 1.3k karma│
╰────────────────────────────────────────────────────────────────────────────────────────────────────────────╯
╭────────────────────╮╭ Saved ───────────────────────────────────────────────╮╭ Saved ───────────────────────╮
│ ⌂ Home             ││ Posts 0   Comments 2                                 ││ Your personal workit         │
│ ↗ Popular          ││ 1 Hot   2 New   3 Top   4 Rising              ▦ Card ││ frontpage. Come here to      │
│ ◎ All              │╰────────────────────────────────────────── 2 comments ╯│ check in with your favorite  │
│ ☆ Saved            │╭──────────────────────────────────────────────────────╮│ groups.                      │
│ ⊘ Hidden           ││ w/Engineering · We deleted 40k lines of dead code a… ││                              │
│                    ││ ▲ 98 ▼ · u/dana_k · 2h ago   ★ Saved                 ││          Create Post         │
│ GROUPS             ││ They are resting now.                                │╰──────────────────────────────╯
│ ● w/Engineering    │╰──────────────────────────────────────────────────────╯╭ Trending today ──────────────╮
│ ● w/RemoteWork     │╭──────────────────────────────────────────────────────╮│ Hackathon 2026 is happening… │
│ ● w/OfficeLife     ││ w/Engineering · We deleted 40k lines of dead code a… ││ w/Announcements · 545 comme… │
│ ● w/Hackathon      ││ ▲ 402 ▼ · u/marco_p · 3h ago   ★ Saved               ││ Biscuit got his own visitor… │
│ ○ w/Announcements  ││ The best code is no code. Congrats team!             ││ w/DogsOfTheOffice · 406 com… │
│ ● w/Foodies        │╰──────────────────────────────────────────────────────╯│ Unpopular opinion: most of … │
│ ○ w/DogsOfTheOffice│                                                        │ w/Engineering · 393 comments │
│ ● w/OncallSurvivors│                                                        │ New building opens Monday: … │
│                    │                                                        │ w/Announcements · 332 comme… │
│                    │                                                        ╰──────────────────────────────╯
│                    │
╰────────────────────╯
 j/k move  t posts  enter open  a/z vote  s save  [/] feed  ? help  q quit
```

- **The box.** On Saved only, the tab box is one row taller. Its first
  inner row holds ` Posts N   Comments M`, drawn and clicked exactly like a
  profile's tabs (`tab_labels` draws both: the active one orange, bold and
  underlined, the other dim, each label a `Tab` region as far as it is
  drawn). N is what the Posts tab lists (`view.len()`), M the number of
  entries in the Comments tab's list. Its second row is the usual one,
  unchanged: the sort tabs and the view switch, with their regions. The
  bottom edge names the active tab's count, ` N posts ` or ` M comments `
  (always plural, as before). Every other feed's box is exactly as before,
  3 rows with the sort tabs on its only row.
- **The Posts tab** is the Saved feed as before: the same list, sorts,
  search, selection, keys, clicks, empty messages and view. Only its footer
  set is new (below), and `t` goes to Comments.
- **The Comments tab** lists every saved comment, on every post (hidden
  posts, and comments under a collapsed one, included), newest first, ties
  in seed order (by post, then in pre-order), the same order as a profile's
  Comments tab (`App::saved_comments`). Each entry is drawn like a
  profile's comment entry (`render_entry`), with two additions on its score
  row: the comment's author after the score, `▲ 98 ▼ · u/dana_k · 2h ago`,
  dim like the age, and its save label at the end, `★ Saved` or `☆ Save`,
  styled as on a card. The label isn't a button: a click anywhere on an
  entry opens it. Entries look the same in both views. The selected entry
  has an orange border, and the list scrolls like a profile's.
- **The list is kept, not live.** `Saved.list` is rebuilt when you go to
  Saved (by any route: `[`/`]` or the nav, so the count shows on the Posts
  tab too), when you switch to the Comments tab, and when you come back to
  it from a post opened from it. Nothing else rebuilds it. So `s` on an
  entry unsaves it in place (its label turns to `☆ Save`, the count stays)
  and `s` again saves it back, the way an unsaved card stays in Saved until
  the next rebuild, and a comment saved in a post opened from the Posts tab
  only counts once you switch to Comments.
- **Where the tab lives.** Going to Saved always starts on the Posts tab
  with the Comments selection at the top. Switching tabs keeps the
  Comments selection (as an index, clamped to the rebuilt list) for as long
  as you stay on Saved. Leaving Saved forgets both. The Create a post form
  and the help leave them alone, and the only trip that leaves the tab and
  comes back to it is into a post opened from it (and a profile opened from
  that post).
- **Opening a comment.** `Enter`, or a click on an entry, opens its post in
  the post view as a profile's comment entry does: the post marked read,
  that comment focused and revealed like `n`, nothing collapsed, no find,
  scroll 0. That post view is an ordinary one, and every key and click acts
  on that post (`a`, `s`, `r`, `e`/`D`, `n`/`p`, `/`, the poll digits,
  `u`), whatever the feed selects. Its last step back (`q`, `Backspace`, or
  the `Esc` after the find and the focus are cleared) lands on Saved's
  Comments tab, the list rebuilt and the selection **on the comment you
  opened**, wherever its path has moved (a reply you posted above it, a
  comment of yours deleted before it), if it is still saved; otherwise at
  the same index, clamped to the list. `u` there opens a profile whose way
  back is that post, and from there back again lands on the Comments tab
  the same way. The feed's `view`, `selected` and `offset` are untouched
  throughout.
- **Keys and clicks** are listed under Key bindings and Mouse. In short:
  movement, `Enter`, `a`/`z`, `s` and `c` act on the list; `t` goes to
  Posts; `/`, `1`-`4` and `Tab` (and a click on a sort tab or the search
  box) go to Posts first, then search or sort it; `v`, `?`, `C`, `q`, `[`/`]`
  and `Esc` (clearing a kept search, as the header offers) work as in the
  feed; `h`, `m`, `J` and `u` do nothing.
- **Empty.** With nothing in the list: **"No saved comments yet"** / "Press
  s on a focused comment to save it" (see Empty feed). `Enter`, `a`, `z`,
  `s` and `c` then do nothing.
- **Footer.** Saved's two tabs have sets of their own, so `t` names where
  it goes. Posts: `a/z vote`, `1-4 sort`, `[/] feed`, `/ search`, `s save`,
  `t comments`, `? help`, `q quit` (76 columns): the plain feed set with
  `t comments` (12), which would have made 84, so it leaves out `h hide`
  (8). On Saved every post is one you chose to keep, and hiding it takes it
  out of Saved altogether, so it is the hint least wanted there; `?` lists
  `h`. With a kept search the kept-search set shows instead, as on every
  feed. Comments: `j/k move`, `t posts`, `enter open`, `a/z vote`,
  `s save`, `[/] feed`, `? help`, `q quit` (75): moving to a comment,
  opening it and `s` are what the tab is for. It leaves out `1-4 sort` and
  `/ search` (they only go to the Posts tab first), `c` (only a toast, as
  in every set), `v view` (entries look the same in both views, as on a
  profile's Comments tab) and `C create` (no feed set has room for it).
  Both fit 80 columns in both views. A post opened from the tab shows the
  post view's sets.
- It draws without panicking down to 1×1, and uses no new glyph.

### Create a post (`C`)

`C` (capital) in the feed, or a left click on the sidebar's "Create Post"
button, opens the form. It works in every feed (an empty one included), in
both views, with or without a kept search. On a group feed the About box has
the Join button instead, which stays unclickable, so there `C` is the only
way in. `C` does nothing in the post view; in search mode, the composer and
the find bar it is typed, and with the help open it is swallowed like every
other key. Captured from a 110×24 render after `C`, `↓` twice and some
typing:

```
╭────────────────────────────────────────────────────────────────────────────────────────────────────────────╮
│ ◉  workit     ⌕ Search Home                                                           ● u/you  ✦ 1.3k karma│
╰────────────────────────────────────────────────────────────────────────────────────────────────────────────╯
╭────────────────────╮╭ Create a post ───────────────────────────────────────╮╭ Home ────────────────────────╮
│ ⌂ Home             ││ Post to w/OfficeLife                      ↓/↑ change ││ Your personal workit         │
│ ↗ Popular          │╰──────────────────────────────────────────────────────╯│ frontpage. Come here to      │
│ ◎ All              │╭ Title ───────────────────────────────────────────────╮│ check in with your favorite  │
│ ☆ Saved            ││ The new building's rooftop garden is open            ││ groups.                      │
│ ⊘ Hidden           ││                                                      ││                              │
│                    │╰────────────────────────────────────────────── 41/300 ╯│          Create Post         │
│ GROUPS             │╭ Body (optional) ─────────────────────────────────────╮╰──────────────────────────────╯
│ ● w/Engineering    ││ Benches, tomatoes and a view of the bay. Bring your  │╭ Trending today ──────────────╮
│ ● w/RemoteWork     ││ own lunch and leave the tomatoes alone.▏             ││ Hackathon 2026 is happening… │
│ ● w/OfficeLife     ││                                                      ││ w/Announcements · 545 comme… │
│ ● w/Hackathon      ││                                                      ││ Biscuit got his own visitor… │
│ ○ w/Announcements  ││                                                      ││ w/DogsOfTheOffice · 406 com… │
│ ● w/Foodies        ││                                                      ││ Unpopular opinion: most of … │
│ ○ w/DogsOfTheOffice││                                                      ││ w/Engineering · 393 comments │
│ ● w/OncallSurvivors││                                                      ││ New building opens Monday: … │
│                    ││                                                      ││ w/Announcements · 332 comme… │
│                    ││                                                      │╰──────────────────────────────╯
│                    ││                                                      │
╰────────────────────╯╰───────────────────────────────────────────── 91/2000 ╯
 ↓/↑ group  tab title/body  enter post  esc cancel
```

**The form** (`render_create` in `ui.rs`) replaces the feed column, the
sort-tab box and the cards or rows, while it is open. The header, nav and
sidebar (its button included) are drawn exactly as in the feed, and the
footer shows the form's set. From the top:

- a box titled ` Create a post ` with `Post to w/<group>`, and `↓/↑ change`
  right-aligned when it fits with two blank columns to spare. The group
  starts as the current group in a group feed, and elsewhere as the first
  joined group in seed order, or the first group when none is joined. `↓`
  and `↑` move to the next and previous group in seed order, wrapping,
  joined or not.
- the **Title** field, a bordered box titled ` Title `, 2 text rows
  (`FORM_TITLE_ROWS`) high, with `n/300` right-aligned on its bottom border.
- the **Body** field, ` Body (optional) `, taking the rest of the column,
  with `n/2000`.

The counters count chars, not bytes. The focused field (Title when the form
opens) has an orange border and the search box's orange `▏` cursor after its
last char; the other has the grey border and no cursor. Each field is
word-wrapped like the composer's draft (`typed_lines`, which the composer
now uses too, over `draft_rows`), and shows its last rows when it is taller
than its box, so the cursor stays visible. At 80×24 and 110×24 the body has
11 text rows. The boxes stack from the top and are clipped by the column,
never squeezed: on a short terminal the body goes first, then the title. It
never panics, down to 1×1.

**Typing** works as in the composer (see Key bindings), into the focused
field: every printable key, unmodified or with Shift, is typed, and none of
them acts; any other Ctrl or Alt chord does nothing, and Ctrl-C quits; a
field at its limit (`MAX_TITLE_CHARS` = 300, `MAX_BODY_CHARS` = 2000, in
`data.rs`) ignores further printable keys. Backspace deletes one char from
the focused field and does nothing on an empty one (it never moves to the
other field). `Tab` and `BackTab` (Shift-Tab) move the focus between Title
and Body. There are no newlines in either field. The mouse is ignored, as in
the composer.

**Esc** discards both fields and the group choice and returns to the feed
exactly as it was: the form never touches the feed, sort, view, kept search,
`view`, `selected` or `offset`, and the renderer doesn't draw the feed while
it is open, so it doesn't move `offset` either. The next `C` starts empty.

**Posting.** `Enter`, in either field, posts when the title has
non-whitespace text, and does nothing otherwise (an empty body is fine).
Title and body are trimmed at both ends, like a comment's draft. The post is
`Post::yours`: by `u/you`, `just now` (`hours_ago` 0), in the chosen group,
with no flair, already upvoted by you (score 1, `vote` `Up`), 0 comments, not
saved or hidden, read (you wrote it), and `mine`. Then:

- it is appended to the end of `posts`, so no other post's index changes;
- the app switches to the post's group feed, sorted by New, with any kept
  search cleared, and rebuilds the feed. Your post is first: no seed post is
  0 hours old, and New puts the later of two of yours first (see Sorts);
- it is selected and opened in the post view (`open_post`, so the thread
  and the find start fresh), with the toast `Post created`. `Esc`, `q` or
  `Backspace` from there lands on that group feed with your post selected
  at the top. The Card or Compact view is kept.

**Your post is an ordinary post** for the rest of the session. You can vote
on it, save, hide and unhide it, `m` it, comment on it and reply to those
comments, and find in its comments. Search matches its title, body, author
(`u/you`) and group like any other post, and every feed and sort treats it
by the usual rules: Home lists it only while its group is joined, Popular
only at a score of 500 or more, and Rising does, as it is 0 hours old. Its
card and compact row are drawn like any other (`u/you · just now`, no flair
tag), its title muted as a read post's is. One with no body has no preview
rows: its card is the meta row, the title and the action row, and the post
view leaves its body rows out too (see Post cards).
Several posts in one session all
work, two with the same title in the same group included: they are told
apart by index, like every post. None of them is ever saved (see
Persistence).

### Help overlay (`?`)

`?` in the feed (either view, any feed, an empty one and one with a kept
search included), in the post view (focused or not, with a find active or
not) or in a profile (either tab, an empty one included) opens a box titled
`Keys` over the body. In search mode `?` is typed
into the query like any other printable key, and so it is in the composer,
the find bar and the Create a post form. Captured from the real binary in a 110×24 tmux pane,
right after `?` on the frontpage:

```
╭────────────────────────────────────────────────────────────────────────────────────────────────────────────╮
│ ◉  workit     ⌕ Search Home                                                           ● u/you  ✦ 1.3k karma│
╰────────────────────────────────────────────────────────────────────────────────────────────────────────────╯
╭────────────────────╭ Keys ───────────────────────────────────────────────────────────╮─────────────────────╮
│ ⌂ Home             │ Feed                                                            │sonal workit         │
│ ↗ Popular          │   j/k, ↓/↑       select the next / previous post                │e. Come here to      │
│ ◎ All              │   PgDn/PgUp      move 5 posts down / up                         │ with your favorite  │
│ ☆ Saved            │   g/G, Home/End  first / last post                              │                     │
│ ⊘ Hidden           │   a/z            upvote / downvote, again to undo               │                     │
│                    │   s              save / unsave                                  │ Create Post         │
│ GROUPS             │   h              hide / unhide (hidden posts are in Hidden)     │─────────────────────╯
│ ● w/Engineering    │   m              mark read / unread (opening marks it read)     │ today ──────────────╮
│ ● w/RemoteWork     │   J              join / leave the group, on a group feed        │n 2026 is happening… │
│ ● w/OfficeLife     │   v              switch between the Card and Compact views      │cements · 545 comme… │
│ ● w/Hackathon      │   c              copy the post's link                           │got his own visitor… │
│ ○ w/Announcements  │   C              create a post                                  │TheOffice · 406 com… │
│ ● w/Foodies        │   enter          open the post                                  │r opinion: most of … │
│ ○ w/DogsOfTheOffice│   u              open the author's profile                      │ering · 393 comments │
│ ● w/OncallSurvivors│   t              switch between Posts and Comments, on Saved    │ding opens Monday: … │
│                    │   1-4            sort by Hot, New, Top, Rising                  │cements · 332 comme… │
│                    │   Tab            next sort                                      │─────────────────────╯
│                    │   [/]            previous / next feed                           │
╰────────────────────╰──────────────────────────────────────────────────── 1-18 of 134 ╯
 j/k scroll  g/G top/bottom  ?/esc close
```

- **One table.** Everything in the box comes from `HELP` in `ui.rs`: eleven
  sections (Feed, Post view, Profile, Saved comments, Search mode, Composer,
  Find in comments, Create a post, Mouse, This help, Anywhere for Ctrl-C), each a list of rows, each row its keys (shown joined by `, `) and
  what they do. It mirrors "Key bindings" and "Mouse" below, so change them
  together. A test fails if a key of any footer hint set is missing from its
  mode's section, so the footer can't name a key the help doesn't explain.
  The Feed and Post view sections list `m` and `u`, Search mode lists the
  `is:read/unread` filter under `w/ u/ flair:`, Feed lists `C` (`create a
  post`), Profile lists every key of a profile (`c`, `m`, `v` (left out on
  Comments), `PgDn/PgUp`, `g/G`, `q` and `Backspace`, which its footer sets
  leave out, included), Mouse lists `click Create` (the sidebar's button),
  `click u/name` and `click entry`, and says that `click tab` also switches
  a profile's tab, and Create a post lists `type`, `↓/↑`, `Tab, Shift-Tab`,
  `Backspace`, `enter` and `esc`. Post view lists `e` (`edit your focused
  comment`) and `D` (`delete your focused comment, y to confirm`), and
  Mouse `click Edit` and `click Delete`. Post view lists `1-9` (`vote for
  that option of an open poll, once`), and Mouse `click option` (`vote for
  it in an open poll, like its digit`). Post view's `s` row says `save /
  unsave the focused comment, or the post`; Feed lists `t` (`switch between
  Posts and Comments, on Saved`); Saved comments lists every key of Saved's
  Comments tab (`j/k`, `↓/↑`, `PgDn/PgUp`, `g/G`, `Home/End`, `t`, `enter`,
  `a/z`, `s`, `c`, `1-4`, `Tab`, `/`, `esc`, `v`, `C`, `[/]`, `?`, `q`);
  Mouse lists `click ☆ Save` (`save / unsave that comment, like s`), and
  `click tab` and `click entry` mention Saved's tabs and entries. None of
  the new rows is wider than the old widest, so the box is still 67
  columns.
- **Order.** The section for the mode it was opened from comes first (Feed,
  Post view, Profile, or Saved comments on Saved's Comments tab; a post
  opened from a profile or from that tab is the post view),
  then the others in table order. It never opens from search mode, the
  composer, the find bar or the Create a post form, which type `?` like any
  other printable key. A blank line separates
  sections. Headings are white and bold, keys orange and bold, as in the
  footer. Each section's key column is as wide as its longest keys.
- **Layout.** The box is centered over the body, whatever the mode drew
  there, and the header and footer stay. It is as wide as the widest line
  plus borders and a blank column each side (67 columns), or the body if
  narrower, and as tall as the content plus borders, or the body if shorter.
  So it always fits inside the body and never draws over the header or
  footer, and with no body rows it isn't drawn at all. Its cells are cleared
  first, so nothing shows through. Outside it the screen is drawn exactly as
  without the help. At 80 columns and wider no line is cut off. In a
  narrower box descriptions wrap under themselves, and a key wider than the
  box is clipped. It never panics, down to 1×1.
- **Scrolling.** `Help.scroll` is the first line shown. The renderer clamps
  it to the content height and writes it back on every frame, as in the post
  view, so `G` then `k` moves at once, and after a resize the scroll fits the
  new box: never past the last line, and none at all when everything fits. When there is more than fits, the bottom border
  shows the lines in view, `1-18 of 134` at 80×24. The 134 lines fit whole
  from 140 rows.
- **Modal.** The help sits on top of the mode and leaves it alone. Closing
  it returns to exactly the screen it was opened from: mode, feed, sort,
  kept search, selection, `offset`, view, post scroll, focus and collapse,
  and a profile's tab, selection and scroll.
  While it is open:
  - `?`, `Esc` and `q` close it. `q` never quits here.
  - `j`/`↓`, `k`/`↑` scroll 1 line, `PgDn`/`Space` and `PgUp` 10, `g`/`Home`
    and `G`/`End` go to the top and bottom.
  - Every other key does nothing. Voting, saving, hiding, `m`, joining, the
    view toggle, sorts, feeds, search, opening, comment focus and collapse,
    `u` and `t` never reach the screen underneath.
  - Any key press clears a toast, as always, and Ctrl-C still quits and
    saves.
  - The wheel scrolls it 3 lines per notch, anywhere on screen, clamped. A
    left click inside the box does nothing. A left click anywhere else
    closes it and does nothing more, even where the screen underneath drew a
    card, author, tab, switch, nav entry, search box, comment header or
    profile entry (see Mouse).
- **Not saved.** Whether it is open and its scroll are session state only.
  Every run starts with it closed, and the state file doesn't change.

## Data model (`src/data.rs`)

```rust
struct Group   { name, description, members, online, joined: bool }
struct Comment { author: &'static str, body: Cow<'static, str>, score,
                 hours_ago, replies: Vec<Comment>, vote: Vote,
                 mine: bool, edited: bool, deleted: bool, saved: bool }
struct Post    { group: usize, author: &'static str,
                 title: Cow<'static, str>, body: Cow<'static, str>,
                 flair: Option<&str>, score, hours_ago, comment_count: u32,
                 comments: Vec<Comment>, vote: Vote, saved: bool,
                 hidden: bool, read: bool, mine: bool,
                 poll: Option<Poll> }
struct Poll    { options: Vec<PollOption>, closed: bool,
                 choice: Option<usize> }
struct PollOption { label: &'static str, votes: u32 }
enum Vote { Up, None /* default */, Down }
```

- **`comment_count` is the displayed total and `comments` is only a sample.**
  A card may say "194 Comments" while the tree holds 5, just as most of a
  Reddit thread sits behind "load more". Don't "fix" the count to
  `comments.len()` or `Comment::total()`. The post view shows the difference
  as "N more comments". A comment you write adds 1 to `comment_count` as
  well as to the tree, so the card shows the new total and the difference
  stays the same. A delete takes from both the number of comments it
  removes (none for a stub, which stays in the tree).
- **Posts have no ID.** While running, they're identified by their index in
  `App.posts`. An index never changes once a post has it: the only change to
  the list while running is a post you write, appended at the end, and
  nothing is ever removed or reordered (feeds and sorts only reorder
  `view`). So `view`, `selected`, the click regions, the post view's
  "open post" and a profile's `Profile.open` (a post opened from a profile,
  such an index) stay valid across a post. Indices shift whenever the seed
  changes, so the state file names a post by its content instead (see
  Persistence).
- **Comments have no ID either.** The post view identifies a comment by its
  path (`CommentPath` in `app.rs`): its index among the top-level comments,
  then among that comment's replies, and so on. The state file names a
  comment by content, not by path. `Thread::visible` is the only walk
  over what is shown. It lists the visible comments in display order, with
  their paths and collapse state, and both `n`/`p` and the renderer use it.
  `find_matches` is the only other walk: it lists the paths of the comments
  the find matches, over the whole tree, collapsed or not, in the same
  pre-order, and is called afresh each time, never stored. A vote just
  follows the focused path down the tree.
- **How paths stay valid.** A tree changes shape while running in only two
  ways: a comment you write, inserted at index 0 of its parent's list, and
  a delete that removes one of yours (with any `[deleted]` stubs above it
  left with no replies). An insert moves every later sibling up one index,
  and with it every descendant of one, since a descendant's path starts
  with its ancestor's; a removal moves them down one. Nothing else moves:
  ancestors, earlier siblings and other branches keep their paths. An edit
  and a delete that leaves a stub change no path. Paths
  are held in only three places: `Thread.focus`, `Thread.collapsed` and the
  last frame's click regions (plus the copy of the thread in `Find.before`
  while the find bar is open, when no comment can be written or deleted;
  Enter empties it; `App.deleting` while `D` asks, when the next event
  answers before anything can move; the post view a profile was opened
  from, kept whole in `Origin::Post` to go back to; and the comment opened
  from Saved's Comments tab, `Saved.comment`, which the submit and the
  delete shift too). A profile's Comments tab holds no path: its
  selection and scroll are indices into a list worked out afresh. Saved's
  Comments list (`Saved.list`) does hold paths, but it is only read on
  that tab, which can't write or delete a comment, and it is rebuilt every
  time you come back to it, before anything reads it; on the Posts tab only
  its length (the `Comments M` count) is read. The find's matches aren't among them: they are worked out from the
  tree each time, and the current match is `Thread.focus`. Before anything
  reads them again, the submit
  calls `Thread::make_room(at)`, which, for the new comment's path `at` =
  `parent + [i]`, adds 1 at position `parent.len()` to every path that
  starts with `parent` and has an index of `i` or more there. So each
  collapsed comment is still collapsed and drawn as collapsed, and `n`/`p`
  and votes (which only ever follow `focus`) reach the comments you meant.
  The submit shifts a kept `Origin::Post` thread the same way when it is
  the same post (`shift`, the one rule both use), and, on a post opened
  from a profile, puts the Comments tab's selection and scroll back on the
  entries they were on: it notes them by post and path before the insert,
  shifts the paths, and finds them in the new list (your new comment can
  come before them in u/you's). Then the parent is removed from `collapsed`
  (a reply expands it) and the focus is set to `at`. The click regions are simply dropped, as a view
  toggle drops them, so a click before the next frame hits nothing; the
  next frame records them afresh. Paths stay plain paths and seed comments
  get no ID: the shift is a few lines in one place, and every other rule
  (pre-order walk, stale-region checks, persistence keys) is unchanged.
- **After a delete** that removes comments, with `top` the topmost one
  removed, `Thread::close_gap(top, next)` is the reverse: `unshift` drops
  every path that starts with `top` (the removed comments' own entries in
  `collapsed`) and takes 1 at position `top.len() - 1` from every path that
  starts with `top`'s parent and has a higher index there. A focus on a
  removed comment goes to `next` instead, which `successor` works out from
  the tree after the removal (the comment now at `top`, else the previous
  sibling, else the parent, else none) and is revealed once. The delete
  closes the gap in the open thread and in a kept `Origin::Post` thread on
  the same post (whose focus, if it was on a removed comment, moves by the
  same rule), and puts a profile's Comments selection and scroll back on
  the entries they were on (`kept_entries` notes them by post and path
  before, `follow_profile_comments` finds them after, through `unshift`).
  An entry no longer in the list, removed or now a stub, keeps its index
  instead, so the entry that took its place is selected, or the new last
  one, and the scroll is clamped to the selection; an empty tab is fine.
  It also clears a find that has no match left (the open one, and one kept
  in `Origin::Post` on the same post), and drops the click regions, as a
  submit does. A stub moves no path, so only the profile, the find and the
  regions need it. On a post opened from Saved's Comments tab, the opened
  comment's path (`Saved.comment`) is unshifted the same way, and forgotten
  when it was removed, so going back keeps the selection's index instead.
- **Comment text.** `author` stays `&'static str`: seed authors are literals
  and yours is the constant `YOU` (`"you"`, the same one the header draws as
  `u/you`). `body` is a `Cow<'static, str>`: `Borrowed` for the seed, so the
  seed allocates nothing and `c(…)` still takes a string literal, and
  `Owned` for a comment typed at runtime, so no text is leaked to fake a
  `'static`. A `String` would have worked too but would copy every seed body
  at startup for no gain. A separate type for your comments would have
  needed a second kind of node in `replies` (or a second tree), and every
  walk, the renderer and the key code to handle both, while yours behave
  exactly like seed comments apart from persistence. `mine` marks them; it
  is what keeps them out of the state file, rather than the author's name,
  so a seed comment by someone called `you` is still saved. An edit sets
  `body` to a new `Owned` string and `edited`. A delete that keeps a stub
  sets `deleted` and empties `body` (`Borrowed("")`), and leaves `author`,
  `mine` and the rest alone: `deleted` is what makes it no one's (header,
  profiles, karma, find, the refused keys), and `mine` still keeps it and
  its replies out of the state file. `Comment::editable` (`mine` and not
  `deleted`) is what `e`, `D` and the `Edit`/`Delete` labels need.
- **`saved` on a comment** is set and cleared by `s` on the focused comment
  (or its `☆ Save` label, or `s` on Saved's Comments tab), never by the
  post's own `saved`, which it never touches either. A stub never has it:
  the delete that makes one clears it, and `s` refuses one. It decides what
  Saved's Comments tab lists when it is rebuilt, and nothing else (no feed
  depends on it). A seeded comment's is saved like its vote; yours, like
  everything of yours, only lasts the session.
- **Post text.** `author` stays `&'static str`, as for comments: seed authors
  are literals and yours is `YOU`. `title` and `body` are
  `Cow<'static, str>`, for the same reasons as `Comment::body`: `Borrowed`
  for the seed (`Cow::Borrowed("…")` in each literal), so the seed still
  allocates nothing for its text, and `Owned` for a post typed at runtime,
  so no text is leaked to fake a `'static` (no `Box::leak` or
  `String::leak`). A `String` would copy every seed title and body at
  startup for no gain, and a second post type (or a side table of your
  text) would make every feed, search, render and persistence path handle
  two kinds of post that behave the same. Code that reads them derefs
  (`&post.title`); the tests' helpers take string literals and convert with
  `.into()`. A post with no body has an empty `body`.
- **`mine`** marks a post you wrote (`Post::yours(group, title, body)`:
  `u/you`, `hours_ago` 0, no flair, `vote` `Up`, `score` 1, no comments,
  read). Like `Comment::mine`, it is what keeps the post, and everything
  under it, out of the state file, rather than the author's name, so a seed
  post by someone called `you` is still saved. It changes nothing else
  except New's tie-break (see Sorts).
- **Polls.** `poll` is `None` on every post but three seed posts, and on
  every post you write (`Post::yours` sets it to `None`, and seed literals
  get it from `Default`). Each option has a `label` and a `votes` count,
  in the order they are listed; the seed's counts never include you.
  `closed` is fixed by the seed. `choice` is your vote, an index into
  `options`, `None` in the seed: voting sets it and adds 1 to that
  option's `votes`, so the count on screen includes you, and it is never
  cleared or moved. Labels stay `&'static str`: only seed posts have
  polls. `Poll::new(&[(label, votes), …])` builds an open one and
  `.closed()` closes it; `total`, `votable` (open, no choice) and
  `percent` (see Polls) are the arithmetic everything else uses.
- **Comments are built with `c(…)`** (and `.with(replies)`), which sets
  `vote` to `Vote::None` and `mine`, `edited`, `deleted` and `saved` to
  false, and keeps the seed as readable as before. The tests use the same
  helpers. `Comment::yours(body)` builds one of yours: `u/you`, `hours_ago`
  0, `vote` `Up`, `score` 1, `mine`, not edited, deleted or saved.
- **Ages:** stored as `hours_ago`, not timestamps, so ordering and the tests
  are deterministic.
- **Groups:** 8 groups. Six start joined: Engineering, RemoteWork, OfficeLife,
  Hackathon, Foodies and OncallSurvivors. Announcements and DogsOfTheOffice
  start unjoined, so their posts appear in Popular, All and their own group
  feed, but not in Home. `J` on a group's feed joins or leaves it.
- **Posts:** 24, built as `Post { …, ..Default::default() }` literals. Every
  name in the seed data is invented. None starts saved, hidden, read or
  `mine`, and no comment starts saved. Three have a poll (two open, one closed), none voted on. Yours
  are appended after them while running.
- **`hidden`** decides which feeds list the post (see Feeds) and keeps it out
  of Trending today. Its score, votes, comments and save work as usual while
  it is hidden.
- **`read`** is set when the post is opened and toggled by `m` (see Read
  posts). It only changes how the title is drawn in the feed and what
  `is:read` / `is:unread` match; it never decides which feed lists a post.

## App state (`src/app.rs`)

| Field | Meaning |
|---|---|
| `groups`, `posts` | seed data, with the state file applied by `main` before the first frame. `posts` is mutated in place by votes, saves (of posts and of comments), hides, reads (opening a post, `m`), the comments you write (inserted into `comments`, and `comment_count` + 1), your edits (a new `body`, `edited`) and deletes (a comment removed with `comment_count` down as many, or turned into a stub), and your poll votes (an option's `votes` + 1 and the poll's `choice`), and grows by the posts you write (appended, so no index changes); `groups[g].joined` by `J` |
| `view: Vec<usize>` | indices into `posts` after feed filter, search and sort. Changed only by a rebuild, except that `h` removes the card it takes out of the feed (see Selection behavior). Marking a post read or unread never changes it |
| `selected` | index into `view` |
| `offset` | first card (or compact row) drawn. Maintained by the renderer (see Scrolling) |
| `density: Density` | `Card` (the default) or `Compact`. Toggled by `v` and the view switch, never by a rebuild, and not saved |
| `sort: Sort` | `Hot`, `New`, `Top`, `Rising`. Set to `New` by posting |
| `feed: Feed` | `Home`, `Popular`, `All`, `Saved`, `Hidden`, `Group(usize)`. Set to the post's group by posting |
| `mode: Mode` | `Feed`, `Search`, `Profile` (a profile, see `profile`), `Post { scroll: u16 }`, `Compose { scroll: u16, restore: u16 }` (the post view with the composer open, answering or, with `editing` set, editing; `scroll` is the shrunk viewport's, which a submit or a save carries on, and `restore` the post view's scroll from before it opened, which Esc goes back to), `Find { scroll: u16, restore: u16 }` (the post view with the find bar open; the same pair, which Enter carries on and Esc goes back to), `Create` (the Create a post form in place of the feed column; the feed underneath is left alone, so Esc returns to it as it was). `scroll` is clamped, and moved to reveal a newly focused comment, by the renderer. `Mode` stays `Copy`: the draft lives in `draft` (and whether it edits in `editing`, so `Mode::Compose` keeps its shape), the `D` question in `deleting`, the find in `find`, the form in `form`, the profile in `profile`. The post the post view shows is `shown_index()`: `profile.open` when set, else `saved.open` when set (`base_post`), else `view[selected]` |
| `query: String` | search text, raw as typed. Kept after leaving search mode with Enter. Cleared by posting |
| `search: Query` | `query` parsed into free-text terms and filters (`groups`, `authors`, `flairs` and `states`, the `is:` values: `read`, `unread` and `poll` match). Re-parsed on every rebuild of `view`, and used both to filter and to highlight |
| `help: Option<Help>` | the `?` overlay: `None` when closed (at startup), else `Help { scroll: u16 }`. While it is open, keys and clicks go to it and `mode` is left as it was. `scroll` is clamped by the renderer. Not saved |
| `hits: Option<Hits>` | where the most recent frame drew each clickable thing, written by the renderer on every frame. `None` until the first frame (see Mouse). A submit and a delete empty its regions |
| `draft: String` | the composer's text, raw as typed, at most 500 chars. Emptied when the composer opens to answer, set to the comment's body when it opens to edit, and emptied on Esc and on a submit or save. Only used in `Mode::Compose`. What it answers, or edits, is `thread.focus`, which can't change while the composer is open |
| `editing: bool` | the composer is editing the focused comment (`e` or an `Edit` click) rather than answering it: its title, footer set and what Enter does. Set when it opens to edit, cleared when it opens to answer, on Esc and on a save. Not saved |
| `deleting: Option<CommentPath>` | while `D` (or a `Delete` click) asks `Delete this comment? (y/n)`: the comment asked about, always the focused one. Taken by the next key press, left click or wheel event, and only `y` deletes. Not saved |
| `find: Option<Find>` | find in comments: `None` with no find, else `Find { text, before }`, while the bar is open (`Mode::Find`) or the find is active (the post view, after Enter on a match). `text` is raw as typed, at most `MAX_FIND_CHARS` = 100 chars. `before` is the thread from when `/` opened the bar, for Esc, and empty once the bar closes. The matches and the current match aren't stored (see Find in comments). Cleared when a post is opened and when you go back to the feed or a profile; moved into `Origin::Post` when `u` opens a profile from the post view, and back when you return. Not saved |
| `form: PostForm` | the Create a post form: `group` (an index into `groups`), `title` and `body` (raw as typed, at most `MAX_TITLE_CHARS` = 300 and `MAX_BODY_CHARS` = 2000 chars) and `field: Field` (`Title`, the default, or `Body`), the focused one. Set afresh when the form opens (empty, on the starting group) and reset to the default on Esc and on a post. Only used in `Mode::Create`. Not saved |
| `thread: Thread` | the open post's comment state: `focus: Option<CommentPath>`, `collapsed: HashSet<CommentPath>` (see Data model, and how a submit or a delete shifts both) and `reveal: bool` (set when `focus` moves by `n`/`p`, a submit or a delete, cleared by the renderer once it has scrolled). Reset to the default whenever a post is opened, except that `Enter` on a profile's comment, or on an entry of Saved's Comments tab, focuses it and asks for a reveal, with nothing collapsed. Moved into `Origin::Post` when `u` opens a profile from the post view. Only read in the post view and the composer |
| `profile: Option<Profile>` | the open profile, also while a post opened from it is shown: `Profile { author, tab, posts, comments, origin, open }`. `tab` is `ProfileTab::Posts` or `Comments`; `posts` and `comments` are each tab's `Spot { selected, offset }`, indices into its list, `offset` maintained by the renderer; `origin` is the one return point, `Origin::Feed` or `Origin::Post { scroll, thread, find }` (the post view it was opened from, whole, its paths kept valid across a submit or a delete on the same post); `open` is the post opened from the profile (an index into `posts`) while the post view shows it, else `None`. The lists themselves aren't stored (see Profiles). `None` in the feed and in a post view opened from the feed. Not saved |
| `saved: Saved` | Saved's tabs: `tab` (`ProfileTab::Posts`, the default, or `Comments`), the Comments tab's kept `list` (`(post, path)` pairs, see `App::saved_comments`), its `spot` (`Spot`, `offset` maintained by the renderer), `open` (the post opened from the Comments tab, an index into `posts`, while the post view or a profile opened from it shows it) and `comment` (the opened comment's path in it, shifted by a submit and a delete there, `None` once removed). Reset to the default by every feed change (`set_feed`), with `list` built afresh when the new feed is Saved. `list` is rebuilt only then, on a switch to the Comments tab and on coming back from `open` (see Saved's Comments tab). Not saved |
| `status: Option<&'static str>` | toast text. Every toast in it is a fixed string. Cleared on the next key press, left click or wheel event |
| `match_toast: Option<(usize, usize)>` | the `Match k of N` toast after `n`/`p` with a find active, kept apart so `status` stays a fixed string. Shown and cleared like `status`, which wins if both are set (they never are) |
| `karma: u32` | fixed at 1,337 (shown as `1.3k`). Votes don't change it |
| `should_quit` | checked by the event loop in `main.rs`, and by `main`, which saves the state file only when it is set |

### Feeds (which posts are shown)

A hidden post is in the Hidden feed and in no other: every feed below but
Hidden first leaves out hidden posts, then applies its own rule.

- **Home:** posts from the groups that are joined when it is rebuilt. `J`
  only works on a group feed, so Home is never on screen while membership
  changes. Going back to it rebuilds it with the new membership.
- **Popular:** posts with score ≥ 500, under whatever sort is active. It is a
  filter only and doesn't force Hot.
- **All:** every post.
- **Saved:** posts with `saved` set, from any group, joined or not, that
  aren't hidden. That is Saved's Posts tab; its Comments tab lists saved
  comments, from `Saved.list` rather than `view` (see Saved's Comments
  tab).
- **Hidden:** every post with `hidden` set, saved or not, from any group.
  Sorts and search apply as in any other feed.
- **Group(g):** posts in group `g`, whether or not you've joined it.

`[` and `]` cycle Home → Popular → All → Saved → Hidden → each group in seed
order, wrapping in both directions. Every feed change goes through
`set_feed`, which forgets Saved's tabs, so arriving on Saved always shows
its Posts tab.

### Sorts (what order they're in)

- **Hot:** Reddit's formula, `signum(s)·log10(max(|s|, 1)) − hours_ago/12.5`.
  Reddit's 45000 s decay is 12.5 h. A score of 0 gives `signum` = 1.0 in Rust,
  but `log10(1)` = 0, so the term is still 0.
- **New:** `hours_ago` ascending. Your posts (`mine`) come before any seed
  post of the same age, and the later of two of yours before the earlier:
  they were written after startup, and in that order. The key is
  `(hours_ago, Reverse(mine.then_some(index)))`, so seed posts keep the
  rule below.
- **Top:** score descending.
- **Rising:** drops posts 24h or older, then orders by
  `score / (hours_ago + 2)`. It filters as well as sorts, which is why it can
  empty a feed.

All of these use Rust's stable sorts, so **tied posts keep their seed order**
(apart from your posts under New, above).
The unit tests rely on that for deterministic results.

### Search

The query is parsed once per rebuild by `Query::parse` in `app.rs`, into
`App.search`. The same `Query` filters the feed (`Query::matches`) and tells
the renderer what to highlight (`Query::highlights`). It combines with the
current feed and sort, and the view updates on every keystroke.

- **Terms:** the query splits on whitespace, except inside double quotes.
  `"dead code"` is one phrase term. An unclosed quote runs to the end of the
  query, so typing `"dead co` already filters by `dead co`. A term that is
  empty or only whitespace, such as `""` or `" "`, is ignored. A phrase with
  real text keeps its leading or trailing space, so `"dead "` needs the
  space after "dead". Quote characters are never part of a term.
- **Filters:** an unquoted term starting with `w/`, `u/`, `flair:` or `is:`
  (the prefix in any case) is a filter. `w/<v>` keeps posts whose group name
  starts with `<v>`, `u/<v>` those whose author does, and `flair:<v>` those
  whose flair does (a post with no flair never matches). `is:read` keeps the
  posts you've read, `is:unread` the others, and `is:poll` the posts with a
  poll, open or closed, voted on or not. Unlike the other three, an
  `is:` value is a whole word, not a prefix: any other value (`is:saved`,
  `is:re`, `is:pol`, `is:foo`) matches no post, as a filter that asks for
  something that doesn't exist should. Values compare case-insensitively
  (`IS:Unread`, `IS:Poll`) and may be quoted: `flair:"looking for"`,
  `is:"read"`, `is:"poll"`. A filter with an
  empty or whitespace-only value (`w/`, `flair:""`, `flair:" "`, `is:`,
  `is:""`) is ignored, so typing `w/` or `is:` doesn't empty the feed. A term
  that starts with a quote is always free text: `"w/eng"` and `"is:read"`
  are phrases.
- **Combining:** filters of the same kind are ORed (`w/eng w/food`,
  `is:read is:unread`, `is:read is:poll`), and different kinds are ANDed
  (`is:unread w/eng`, `is:poll w/eng`). Every free-text term must also
  match.
- **Free text:** each term is a case-insensitive substring of the title,
  body, author or group name. Poll labels aren't searched, just as
  comments aren't. Whitespace runs count as one space, in both
  the term and the text, so a phrase matches across a newline in a body.
- **No terms:** a query with no effective terms (blank, spaces only, or only
  ignored phrases and filters) matches every post in the feed, highlights
  nothing, and doesn't count as a search for the empty-feed message.
- **Folding:** matching works on chars, lowercased one char at a time, and
  each folded char remembers which original chars it came from. That is how
  `Query::highlights` maps a match back onto the original text, including
  non-ASCII text like `jalapeño` or `°F` and chars that lowercase into
  several (`İ`). Only free-text terms are highlighted, not filter values
  (`is:read` highlights no `read`).
- **Find in comments** reuses all of this: `Query::phrase` makes the bar's
  text one folded free-text term, `Query::found_in` tells whether a comment
  body contains it, and `Query::highlights` and `highlight_rows` light it up
  in the bodies (see Find in comments). It only looks at comment bodies,
  so it never matches a poll label.
- **Rendering:** `highlight_rows` in `ui.rs` walks the original text
  alongside the rows `wrap` made from it. `wrap` only drops whitespace and
  joins a row's words with one space, which stands for the whitespace run it
  replaced. `preview` also says how many leading chars of each row are body
  text, so the `…` of a cut row is never highlighted. A row with no match is
  styled exactly as before.

### Selection behavior

- **Rebuilding resets to the top.** Every rebuild of `view` sets `selected`
  and `offset` back to 0. A rebuild happens on a feed change, a sort change,
  each search keystroke, clearing the search, and posting.
- **Posting switches the feed.** Enter in the Create a post form appends
  your post, then sets the feed to its group, the sort to New and clears a
  kept search, and rebuilds. Then `selected` is set to your post's place in
  `view` (always 0, see Sorts) and the post is opened. Going back lands on
  that feed, at the top, with your post selected. Opening the form and
  leaving it with Esc rebuild nothing: the feed is exactly as before.
- **Votes and saves don't rebuild.** Voting changes the score by ±1, or ±2
  when flipping an existing vote, and pressing the same vote again clears it.
  `view` is not re-sorted afterwards, so the selected card doesn't jump away
  under the cursor. Reddit also leaves the order alone until you refresh.
  Unsaving in the Saved feed works the same way, whether from the card or
  from the post view: the card stays, now showing `☆ Save`, and leaves the
  feed at the next rebuild.
- **Hiding takes the card out at once, without a rebuild.** When `h` makes the
  selected post stop belonging to the feed (hiding it anywhere but Hidden,
  unhiding it in Hidden), its card is removed from `view` right away. Nothing
  is re-sorted: the other cards keep their order, `selected` keeps its index
  so the next card takes the removed one's place (or the new last card is
  selected when the last one went), and `offset` is clamped to `selected`, so
  it is never past it or past the end of `view`. Hiding the only card leaves
  the empty-feed message. A kept search, the sort and the feed stay. The
  renderer then scrolls as usual, and it records the click regions afresh, so
  the next click hits the card now drawn there.
- **Toggling the view doesn't rebuild.** `v` (or a click on the view switch)
  changes only `density`, and shows the toast `Compact view` or `Card view`.
  `view`, `selected`, the sort, the feed and a kept search stay as they are,
  and `offset` is left to the renderer, which keeps the selected post fully
  on screen (see Scrolling). It also drops the last frame's click regions,
  which belong to the old view, so a click can only hit what the next frame
  draws. The wheel still works in between. It works in an empty feed too,
  where only the toast and the switch change. Votes, saves, joins and hides
  follow the same rules in both views.
- **Joining and leaving don't rebuild either.** A group feed's posts don't
  depend on membership, so `J` keeps `view` and `selected` as they are, and
  a kept search stays too.
- **Read posts.** Opening a post marks it read, however it is opened: `Enter`
  on the selected card or row, or a left click on a card or compact row, in
  any feed and either view, with or without a kept search (`open_post` does
  it, and both paths go through it). Nothing else marks a post read:
  selecting it, voting, saving, hiding, sharing and scrolling past it don't.
  `m` toggles the selected post between read and unread in the feed, and the
  open post in the post view (focused comment or not), with the toast
  `Marked read` or `Marked unread`. So you can open a post and mark it
  unread again, and going back to the feed leaves it unread: only opening
  marks it, never leaving. `m` does nothing in an empty feed.
- **Marking read doesn't rebuild either.** Neither opening a post nor `m`
  re-sorts or rebuilds `view`, even when the post no longer matches a kept
  `is:` filter. With `is:unread` kept, opening a post and going back leaves
  its card in place, muted and still under the cursor, as does `m`, until
  the next rebuild (a sort, a feed change or a new search) drops it, just as
  an unsave does in the Saved feed. Unlike hiding, the card is still
  something you want to see: you've just read it, and taking it away under
  the cursor would lose your place.
- **Comment votes follow the same rules.** Posts and comments share one
  function for the arithmetic, and comments are never reordered.
- **Saving a comment rebuilds nothing.** Not `view`, and not Saved's
  Comments list either: an entry unsaved on that tab stays, showing
  `☆ Save`, until the list is rebuilt (going to Saved, switching to the
  tab, or coming back to it from a post opened from it), as an unsaved
  card stays in the Posts tab until the next rebuild. Switching tabs keeps
  the Comments selection as an index, clamped to the rebuilt list.
- **Going back to Saved's Comments tab finds the comment you opened.**
  `Saved.comment` follows the opened comment's path through a submit
  (`shift`) and a delete (`unshift`) on that post, made in the post view or
  in a post opened from a profile opened from it. Coming back rebuilds the
  list and selects the entry with that post and path; when there is none
  (the comment was unsaved, removed, or left as a stub, whose `saved` is
  cleared) the selection keeps its index, clamped to the list, and the
  scroll is clamped to the selection. The feed's `view`, `selected` and
  `offset` are never touched, as with a profile.
- **Poll votes touch nothing else.** A vote in a poll changes only that
  poll: not the post's score or vote, not its read state, and not `view`,
  `selected` or `offset`. `is:poll` doesn't depend on votes, so no kept
  search can lose the post over one.
- **A profile never touches the feed.** Opening one, everything done in it
  and in a post opened from it, and going back leave `feed`, `sort`, the
  kept search, `view`, `selected` and `offset` exactly as they were: a post
  opened from a profile is `Profile.open`, not the feed's selection, even
  when it isn't in the feed. Going back to the feed doesn't rebuild it, for
  the same reason a vote doesn't: you go back to find your place. So a post
  you unsaved from the profile stays in the Saved feed until the next
  rebuild, as an unsave in the feed would, and with `is:unread` kept a post
  read from the profile keeps its card. `v` is the exception, being one
  setting: the feed comes back in the view you picked, and the renderer
  scrolls as after any toggle. Every move into, out of or within a profile
  (a tab switch included) drops the last frame's click regions, since a
  profile's cards record the same `Card`/`Vote`/`Save` targets by index into
  another list.
- **Going back to the post view restores it whole.** A profile opened with
  `u` from the post view keeps that post view in `Origin::Post`: its scroll,
  `thread` (focus, collapsed set, reveal) and `find`. Going back puts them
  back, so `Esc` and `q` then behave as they did. A reply written in a post
  opened from the profile shifts the kept thread's paths if it is the same
  post (see Data model), so the focus still names the same comment, and a
  delete there closes the gap the same way: the same comments are focused
  and collapsed when you go back, and a kept focus on a comment that was
  removed moves by the delete's focus rule (see Editing and deleting your
  comments) and is revealed.
- **Going back to a profile keeps its place.** A profile's lists are worked
  out afresh, so they show what changed meanwhile, while each tab keeps its
  `Spot`. Posts never changes (nothing in a profile or its post view hides
  a post). Comments grows by a comment you write and, on u/you's profile
  only, shrinks by a delete (a removed comment, or one left as a stub, is
  no longer listed; other people's lists keep the same comments, whatever
  paths moved). Both keep the selection and scroll on the entries they
  were on: the submit moves them when your new comment lands before them,
  and the delete when a comment before them goes. If the selected entry
  itself went, the entry that took its index is selected, or the new last
  one, and the scroll is clamped to the selection. An empty tab is fine
  (its message shows, and `Enter` does nothing). An edit only changes the
  text shown.
- **These rules differ on purpose.** You change feed, sort or search to get a
  new list, so landing at its top is expected. You vote on a card while
  looking at it, so it should stay put. Hiding is different again: you hide a
  post because you don't want to see it, so leaving its card on screen until
  the next rebuild (as an unsave does) would defeat the point, while a full
  rebuild would throw away your place in the feed.

## Key bindings

**Global:** Ctrl-C quits from any mode, including search, the composer, the
find bar, the Create a post form, with the help open and while `D` asks. Like `q` in the feed, it saves the state file (see
Persistence).

| Key | Feed | Post view |
|---|---|---|
| `u` | open the selected post's author's profile (does nothing in an empty feed) | open the focused comment's author's profile, or the post's author's with none focused, a find active or not. On a `[deleted]` stub: the toast `This comment was deleted` |
| `j`/`↓`, `k`/`↑` | select next / prev | scroll 1 line |
| `PgDn` / `PgUp` | move 5 posts (cards or rows) | scroll 10 lines |
| `Space` | — | scroll 10 lines |
| `g`/`Home`, `G`/`End` | first / last card | top / bottom |
| `a` / `z` | upvote / downvote | same, for the focused comment, or the post with none focused. On a stub: no vote, the toast `This comment was deleted` |
| `n` / `p` | — | focus next / previous visible comment. With a find active: the next / previous match, wrapping, with a `Match k of N` toast |
| `s` | save / unsave (toast) | save / unsave the focused comment (toast: `Comment saved` / `Comment unsaved`), or the post with none focused (`Post saved` / `Post unsaved`). On a stub: nothing, no toast. (It used to save the post even with a comment focused; see Saving comments) |
| `t` | on Saved, switch between its Posts and Comments tabs (see Saved's Comments tab); elsewhere nothing | — |
| `h` | hide / unhide (toast: `Post hidden` / `Post unhidden`). Does nothing in an empty feed | — |
| `m` | mark read / unread (toast: `Marked read` / `Marked unread`). Does nothing in an empty feed. Never rebuilds the feed | same, for the open post, focused comment or not |
| `J` | join / leave the group (toast). Only on a group feed, with or without a kept search | — |
| `v` | switch between the Card and Compact views (toast: `Compact view` / `Card view`). Works in every feed, an empty one included, and with a kept search | — |
| `c` | "Link copied to clipboard!" toast | same, always for the post |
| `C` | open the Create a post form (see Create a post). Works in every feed, an empty one included, in both views, with or without a kept search | — |
| `r` | — | open the composer: a reply to the focused comment, or a top-level comment with none focused. On a stub: the toast `This comment was deleted` |
| `e` | — | edit the focused comment, one of yours, in the composer, prefilled with its body (see Editing and deleting your comments). Someone else's: the toast `You can only edit your own comments`; a stub: `This comment was deleted`; none focused: nothing |
| `D` | — | delete the focused comment, one of yours, after `Delete this comment? (y/n)`. Someone else's: the toast `You can only delete your own comments`; a stub: `This comment was deleted`; none focused: nothing |
| `y` | — | while `D` asks, delete; otherwise nothing. While `D` asks, every other key just cancels (Ctrl-C still quits) |
| `Enter` | open post, marking it read (does nothing in an empty feed) | collapse / expand the focused comment (nothing with none focused) |
| `1`-`4` / `Tab` | set / cycle sort | `Tab`: —. The digits vote in a poll (next row) |
| `1`-`9` | `1`-`4` as above; the others nothing | vote for option `k` of the open post's poll, focused comment or not, a find active or not: its count + 1, your choice set, the toast `Vote recorded` (see Polls). A closed poll: the toast `This poll is closed`; already voted: `You already voted`; neither changes anything. No such option (and `0`), or no poll: nothing |
| `[` / `]` | prev / next feed | — |
| `/` | enter search mode, editing any kept query | open the find bar, with an active find's text |
| `Esc` | clear a kept search. Otherwise nothing, so it never quits | clear an active find; else unfocus the comment; else back to feed (to the profile for a post opened from one) |
| `?` | open the help (see Help overlay) | same |
| `q` | quit | back to feed (or the profile) |
| `Backspace` | — | back to feed (or the profile) |

`—` means the key does nothing. In particular, `J` does nothing in the post
view, even on a post from a group feed. Like sorting and switching feeds, it
acts on the feed, so you go back to the feed to join or leave. `h` does
nothing in the post view either: like `J`, hiding acts on the feed. `C`
neither: you go back to the feed to write a post, as on Reddit's frontpage.
`v` neither, and going back to the feed returns to the view you left, with the
same selection. The `···`
on a card's action row stays decorative.

**Profile** (see Profiles):

| Key | Profile |
|---|---|
| `j`/`↓`, `k`/`↑` | select the next / previous post or comment in the active tab |
| `PgDn` / `PgUp` | move 5 entries |
| `g`/`Home`, `G`/`End` | first / last entry |
| `t` | switch between Posts and Comments, each keeping its selection and scroll |
| `Enter` | open the post in the post view, marking it read; on a comment, open its post, marking it read, with that comment focused and revealed like `n`, nothing collapsed |
| `a` / `z` | upvote / downvote the selected post or comment, the usual arithmetic, nothing re-sorted |
| `s` | save / unsave the selected post (toast). Nothing on the Comments tab |
| `m` | mark the selected post read / unread (toast). Nothing on the Comments tab |
| `c` | "Link copied to clipboard!" toast, either tab |
| `v` | switch between the Card and Compact views (toast), as in the feed, which shares the setting |
| `?` | open the help |
| `Esc`, `q`, `Backspace` | go back to where the profile was opened from (`q` never quits here) |
| Ctrl-C | quit, as everywhere |
| anything else | nothing: `u`, `h`, `J`, the digits, `Tab`, `[`, `]`, `/`, `r`, `n`, `p`, `e`, `D`, `y` and Space included |

In an empty tab, `Enter`, `a`, `z`, `s`, `m` and `c` do nothing. A post
opened from a profile takes the post view's keys above, with "back to feed"
meaning back to the profile, and `u` there opening the new profile in place
of the old one. Comments can't be saved from a profile's Comments tab: `s`
does nothing there, as before.

**Saved's Comments tab** (see Saved's Comments tab; its Posts tab takes the
feed's keys above):

| Key | Saved's Comments tab |
|---|---|
| `j`/`↓`, `k`/`↑` | select the next / previous entry |
| `PgDn` / `PgUp` | move 5 entries |
| `g`/`Home`, `G`/`End` | first / last entry |
| `t` | switch to the Posts tab |
| `Enter` | open the comment in its post, marking it read, focused and revealed like `n`, nothing collapsed; going back lands here, on it |
| `a` / `z` | upvote / downvote the selected comment, the usual arithmetic, nothing re-sorted |
| `s` | save / unsave the selected comment (toast: `Comment saved` / `Comment unsaved`); the entry stays until the list is rebuilt |
| `c` | "Link copied to clipboard!" toast |
| `/` | switch to the Posts tab, then enter search mode there |
| `1`-`4` / `Tab` | switch to the Posts tab, then set / cycle its sort |
| `v`, `?`, `C`, `[` / `]`, `q` | as in the feed (`[`/`]` leave Saved, forgetting the tab) |
| `Esc` | clear a kept search (it only ever filters the Posts tab), as in the feed |
| Ctrl-C | quit, as everywhere |
| anything else | nothing: `h`, `m`, `J`, `u`, the digits `5`-`9`, `n`, `p`, `r`, `e`, `D`, `y`, Space and Backspace included |

In an empty tab, `Enter`, `a`, `z`, `s` and `c` do nothing. A post opened
from the tab takes the post view's keys, with "back to feed" meaning back
to the tab.

**Search mode:**

- Every printable key, including `q`, `j`, `J`, `h`, `m`, `u`, `v`, `n`, `p`, `r`,
  `e`, `D`, `y`, `C`, `?`, `/` and digits, is typed into the query. Phrases and the `w/`, `u/`,
  `flair:` and `is:` filters are described under Search.
- Known limitation: modifiers are ignored here, so a Ctrl or Alt chord
  (Ctrl-W, Ctrl-U, Alt-x) is typed as its plain letter (`w`, `u`, `x`).
  Ctrl-C still quits. The composer doesn't have this quirk (below); search
  mode was left as it was.
- Backspace deletes a character.
- Enter returns to the feed and keeps the filter.
- Esc returns to the feed and clears it.

**Help overlay** (open over the feed, the post view or a profile):

| Key | Help |
|---|---|
| `j`/`↓`, `k`/`↑` | scroll 1 line |
| `PgDn`/`Space`, `PgUp` | scroll 10 lines |
| `g`/`Home`, `G`/`End` | top / bottom |
| `?`, `Esc`, `q` | close, back to exactly where it was opened |
| anything else | nothing (it never reaches the screen underneath) |

**Composer** (`r` or a `Reply` click in the post view, and `e` or an `Edit`
click to edit one of your comments, prefilled with its body):

- Every printable key, including `q`, `j`, `k`, `r`, `n`, `p`, `a`, `z`,
  `s`, `c`, `C`, `h`, `m`, `u`, `v`, `J`, `g`, `G`, `e`, `D`, `y`, `?`, `/`, space and digits, is typed into
  the draft, and none of them acts. Only unmodified or Shift-modified keys
  count: Shift is how capitals and symbols arrive. Any key with Ctrl, Alt or
  another modifier (Ctrl-W, Ctrl-U, Alt-x, Ctrl-Backspace, Alt-Enter) does
  nothing, except Ctrl-C, which quits as from any mode. Control characters
  aren't typed. Once the draft has 500 chars (chars, not bytes), further
  printable keys are ignored.
- Backspace deletes one char (`ñ` or `°` included), and does nothing on an
  empty draft.
- There are no newlines: Enter submits (see Submitting), or saves the edit
  (see Editing and deleting your comments), and does nothing on a draft
  that is empty or only whitespace.
- Tab, the arrow keys and every other key do nothing.
- Esc discards the draft (an edit leaves the comment as it was) and returns
  to the post view with the same focus and the exact scroll from before the
  composer opened, even if opening it scrolled to keep the focused header
  visible.

**Find bar** (`/` in the post view):

| Key | Find bar |
|---|---|
| any printable key (`n`, `p`, `q`, `j`, `r`, `m`, `u`, `e`, `D`, `y`, `C`, `?`, `/`, space, digits included), unmodified or with Shift | typed, up to 100 chars (chars, not bytes); the focus moves to the first match from where it was when the bar opened |
| `Backspace` | delete one char (nothing on empty text) |
| `Enter` | close the bar; the find stays active on a match, and is dropped with blank text or no match |
| `Esc` | cancel: no find, and the focus, collapsed set and scroll from before `/` |
| Ctrl-C | quit, as from any mode |
| any other Ctrl or Alt chord, Tab, the arrows, anything else | nothing |

`/` in each mode: in the feed it enters search mode; in search mode, the
composer, the find bar and the Create a post form it is typed; in the post
view it opens the find bar (with an active find's text); with the help open
it does nothing.

**Create a post** (`C` or the sidebar's "Create Post" in the feed):

| Key | Create a post |
|---|---|
| any printable key (`q`, `j`, `k`, `a`, `z`, `s`, `h`, `m`, `v`, `c`, `C`, `J`, `r`, `n`, `p`, `e`, `D`, `y`, `g`, `G`, `?`, `/`, `[`, `]`, space, digits included), unmodified or with Shift | typed into the focused field, up to 300 chars in Title and 2000 in Body (chars, not bytes); none of them acts. Control characters aren't typed |
| `Tab`, `BackTab` (Shift-Tab) | move the focus between Title and Body |
| `↓` / `↑` | next / previous group in seed order, wrapping, joined or not |
| `Backspace` | delete one char from the focused field (nothing on an empty one; it never moves to the other field) |
| `Enter` | post, when the title has non-whitespace text; otherwise nothing (see Create a post) |
| `Esc` | discard both fields and the group, back to the feed exactly as it was |
| Ctrl-C | quit, as from any mode |
| any other Ctrl or Alt chord, the other arrows, anything else | nothing |

`C` in each mode: in the feed it opens the form; in the post view it does
nothing; in search mode, the composer, the find bar and the form it is
typed; with the help open it does nothing.

## Mouse

`main.rs` turns mouse capture on after `ratatui::init()` and off again
before `ratatui::restore()`. ratatui's panic hook restores the terminal but
knows nothing of mouse capture, so `main` chains its own hook in front of it
that turns capture off first. A panic never leaves the terminal reporting
mouse events. `App::handles_mouse` says whether a mouse event counts (see
below), and only those go to `App::on_mouse`.

**Which events count.** Only left-button presses and the wheel (up and
down). Releases, drags, moves, right and middle clicks and horizontal scrolls
are ignored completely, so they don't even clear the toast. A left press or
a wheel event clears the toast first, as a key press does, even when it
lands on nothing. In search mode and while the composer, the find bar or the
Create a post form is open every mouse event is ignored, clicks and the
wheel included, and so is any event before the first frame is drawn. While
`D` asks `Delete this comment? (y/n)`, a left press or a wheel event only
cancels it (and clears nothing else, there being no toast): it doesn't
focus, collapse, reply or scroll. `handles_mouse` is that rule, and
`on_mouse` checks it first, so an event it rejects changes no state.

| Where | Feed | Post view |
|---|---|---|
| a card: any cell of its drawn rectangle, borders and the visible part of a clipped card included | select it and open it, like `Enter`, which marks it read | — |
| a card's `▲` / `▼` | select it and vote, like `a` / `z`. Doesn't open the post or re-sort | — |
| a card's `☆ Save` / `★ Saved` | select it and save / unsave (toast), like `s` | — |
| a card's `u/<author>` on its meta row: exactly its drawn cells, `u/` included, not `Posted by`; none when the row has dropped the author | open the author's profile, like `u` on it. Doesn't open the post and doesn't move the selection, so going back lands on the feed exactly as before the click (`selected` and `offset` included) | — |
| a compact row: any cell of it, the meta and blanks included | select it and open it, like `Enter`, which marks it read | — |
| a compact row's `▲` / `▼` | select it and vote, like `a` / `z`. Doesn't open the post or re-sort | — |
| a compact row's `☆` / `★` | select it and save / unsave (toast), like `s` | — |
| a sort tab, its number or label | like its digit, `1`-`4` (on Saved's Comments tab, after switching to the Posts tab) | not drawn |
| on Saved, a tab label, `Posts N` or `Comments M` | switch to that tab, like `t` (the active one: nothing) | not drawn |
| the view switch (`▦ Card` / `≡ Compact`), where drawn | toggle the view, like `v` | not drawn |
| a nav entry's row (`⊘ Hidden` included) | switch to that feed, as `[`/`]` would landing on it. A kept search stays. The current feed: nothing, so the view and selection stay | — |
| the header search box | enter search mode, like `/` (on Saved's Comments tab, after switching to the Posts tab) | — |
| the sidebar's "Create Post" button (Home, Popular, All, Saved, Hidden), exactly its 13 drawn cells | open the Create a post form, like `C` | drawn, does nothing |
| a comment's header row (`u/<author> · <age>`, `[+]` headers included), across the post box | not drawn | focus it. If it is already focused, collapse / expand it, like `Enter` |
| a comment's `Reply` label, exactly its 5 cells | not drawn | focus that comment and open the composer for it, in one click, like `r`. On the focused comment it just opens the composer |
| a comment's `☆ Save` / `★ Saved` label, exactly its drawn cells (6 or 7) | not drawn | focus that comment and save / unsave it (toast), like `s` on it. Never the post |
| the `Edit` label on one of your comments, exactly its 4 cells | not drawn | focus that comment and open the composer to edit it, like `e` |
| the `Delete` label on one of your comments, exactly its 6 cells | not drawn | focus that comment and ask `Delete this comment? (y/n)`, like `D` |
| an option's row of a votable poll (`[k] <label>`), exactly its drawn cells | not drawn | vote for that option, like its digit `k`. Once the results show (you voted, or the poll is closed), the rows aren't clickable |
| the wheel, anywhere | select the next / previous card or row, like `j` / `k` (on Saved's Comments tab, the entry) | scroll 3 lines, clamped like `j` / `k` |
| on Saved's Comments tab, any cell of an entry, its border and save label included | open it, like `Enter` | — |

In a profile:

| Where | Profile |
|---|---|
| a tab label, `Posts N` or `Comments M` | switch to that tab, like `t` (the active one: nothing) |
| on Posts: a card or compact row, its `▲` / `▼`, its Save / star | as in the feed: open (marking it read), vote, save / unsave |
| on Posts: a card's `u/<author>` (the profile's own author) | nothing |
| on Comments: any cell of an entry, its border included | open it, like `Enter` |
| the wheel, anywhere | select the next / previous entry, like `j` / `k` |
| the nav, the header search box, the sidebar, anything else | nothing |

**While the help is open** (feed, post view or profile underneath), the
tables above don't apply. The wheel scrolls the help 3 lines per notch, clamped like
its `j`/`k`. A left click inside its box, borders included, does nothing.
A left click anywhere else closes it and does nothing more: it never votes,
opens, saves, sorts, toggles the view, switches feeds, enters search or
focuses a comment, whatever the screen underneath drew there. The events
ignored everywhere (releases, moves, drags, right and middle clicks,
horizontal scroll) are ignored here too, and cause no redraw.

`—` means the click does nothing. So do the `GROUPS` heading, the blank nav
row, every border outside a card, the logo, the user and karma, the sidebar
apart from "Create Post" (the group feeds' Join button included, which
stays unclickable: `J` toggles it) and the footer. In the post view only comment
headers, the `Reply`, `☆ Save`, `Edit` and `Delete` labels and a votable
poll's option rows are clickable: the poll's header and result rows, bodies,
the rest of the action rows (the arrows, the blanks and `Share`, which
stays decorative), a stub's `[deleted]` row, the post itself, the nav and
the search box do nothing. The nav isn't drawn below 70 columns, and then
nothing in it is clickable.

A click never scrolls by itself. Focusing a comment by clicking its header
(or its `Delete` or `☆ Save` label) doesn't set `Thread.reveal`, since it is already on
screen. A click on `Reply` or `Edit` opens the composer, and that may scroll, by the least amount that
keeps the comment's header above the composer (see the composer in Post
view). Esc then restores the scroll from before the click. Collapsing by click
works like `Enter`: it only removes rows below the header, and the renderer
re-clamps the scroll to the shorter content.

**Click regions.** On every frame the renderer records what it drew where in
`App.hits` (`Hits` in `app.rs`): `regions`, a list of `(Rect, Target)` in
drawing order, and `max_scroll`, the scroll clamp of what the wheel scrolls
(the help while it is open, else the post view, 0 in the feed). `Target` is
`Card(i)`, `Vote(i, Vote)`, `Save(i)` or `Author(i)` with `i` an index into
`view`, or into a profile's Posts on a profile (a compact row records the
first three), `Sort(Sort)`, `Density` (the view switch), `Feed(Feed)`,
`Search`, `Comment(CommentPath)`, `Reply(CommentPath)`, `Edit(CommentPath)`,
`Delete(CommentPath)` (the labels on your comments' action rows),
`SaveComment(CommentPath)` (a comment's `☆ Save` label),
`PollOption(post, option)` (a votable poll's option row, by index into
`posts` and into its options), `Tab(ProfileTab)`
(a profile's tab label, or Saved's), `Entry(i)` (a comment entry, by index
into a profile's Comments list, or into Saved's on its Comments tab),
`CreatePost` (the sidebar's button) or `Help` (the help's box). A click takes the last region containing the cell,
so a card's arrows and Save label, and a compact row's arrows and star,
recorded after the card or row, win over it.

- Regions cover only what was drawn: nav rows only when the nav is drawn and
  only the rows that fit, a clipped card's visible part, arrows and Save
  labels only when their row is drawn, comment headers and `Reply`
  labels (and `Edit` and `Delete`) only inside the scrolled viewport (above
  the composer or the find bar when one is open), and "Create Post" only when the sidebar is drawn
  (100 columns and up), on a feed that draws it, and only when its row is
  inside the About box (not cut off on a short terminal). Everything is clipped like the widgets, so a click
  follows the responsive layout, the feed offset and the post-view scroll.
- `Author` covers exactly the cells of `u/<author>` on the meta row, from
  `meta_line_and_author`, which builds the row: the same `Line` as before
  (`meta_line` is its first half), plus the author's columns when the
  shortening kept the author. It is clipped to the card's text area like
  the row, so a card clipped above its meta row records none.
- The arrows are drawn one cell each, where a centered one-cell line goes,
  so the cell recorded is the cell drawn. The Save label's columns come from
  `actions_line`, which builds the row. A compact row's `▲`, `▼` and star
  columns come from `compact_row`, which builds that row, and each is
  recorded as one cell only when it is inside the row's area. The view
  switch is recorded only when it is drawn, so only in the feed (and in
  search mode, where clicks are ignored).
- `Reply` is recorded on exactly the cells it is drawn on, in the post view
  only. Its columns come from `comment_lines`, which builds the action row
  (the label is a span of its own, styled as before, so the row renders the
  same), and are clipped to the post box's text area like the row: at a
  narrow width only the visible part of the label is a region, and none
  when it is cut off entirely. Collapsed comments have no action row and so
  no `Reply`. The regions are also recorded while the composer is open, for
  the shorter viewport, though no click reaches them.
- `Edit` and `Delete` are recorded exactly as `Reply` is: their columns come
  from the same action row in `comment_lines` (each label a span of its
  own, returned with `Reply`'s in `Actions`), only the drawn cells, clipped
  to the text area at narrow widths, none when cut off, in the post view
  only, and only on your comments that aren't stubs (a stub has no action
  row, so no `Reply` either).
- `SaveComment` is recorded exactly as `Reply` is too, on every comment
  that has an action row (none on stubs or collapsed comments): its
  columns (`Actions.save`, 6 for `☆ Save`, 7 for `★ Saved`) come from the
  same row, only the drawn cells count, clipped to the text area, none when
  cut off, in the post view only. A click on a region left from an earlier
  frame does nothing when the comment is no longer visible or is now a
  stub.
- Saved's `Tab` regions are on the tab box's first row, from the same
  `tab_labels` as a profile's, and its sort tabs and view switch on the
  second; on its Comments tab every drawn entry is an `Entry` region, as on
  a profile's, and the save label on it is none of its own.
- `PollOption` is recorded only on the option rows of a poll that takes
  your vote, only in the post view itself: unlike `Reply`, never while the
  composer or the find bar is open. It covers exactly the cells the row
  draws, from the text area's left edge (`poll_lines` returns each row's
  width, already cut to the area), clipped like every row: none when the
  row is scrolled off or the area has no width. The header and the result
  rows record nothing, so once you vote the next frame has no option
  regions.
- `on_mouse` decides what a target does from the mode: card, author, sort,
  view switch, nav, search and `CreatePost` targets only act in the feed
  (the card targets only off Saved's Comments tab, and `Tab` and `Entry`
  only on Saved, `Entry` only on its Comments tab), `Comment`, `Reply`,
  `SaveComment`, `Edit`, `Delete` and `PollOption` only in the post view (a find
  active or not: it stays active), `Tab`, `Entry` and the card targets in a profile
  (`on_profile_click`, the card targets only on Posts and `Entry` only on
  Comments), and nothing in search mode, the composer, the find bar or the
  form. `CreatePost` also does nothing on a group feed, where the button
  isn't drawn, and in a profile, whose About box has no button: a region
  left from an earlier frame can't open the form. It ignores a target that
  no longer applies, such as a card index past the end of `view` or of the
  profile's list, a region from the profile's other tab, or a comment
  hidden under a collapsed ancestor, so a stale region can't break the
  focus invariants; `Edit` and `Delete` also need the comment to be yours
  and not a stub, and `PollOption` needs its post to be the one shown and
  its poll to still take your vote (a click on a region left from before a
  vote does nothing, not even toast). A submit
  shifts paths (see Data model), so it drops the last frame's regions
  rather than leave any that name a path from before the insert, and a
  delete does the same.
- The wheel in the post view clamps to `max_scroll` straight away, and the
  renderer clamps again as it does for `j`. So does the wheel in the help
  (before the first frame after `?`, against the stale `max_scroll`, which
  the next frame corrects).
- While the help is open, the renderer draws the screen underneath as
  usual, then drops every region it recorded and records only the help's
  box as `Help`, with the help's `max_scroll`. `on_mouse` handles the help
  before looking at the mode: a click is inside only when it hits `Help`,
  so even a click before the first frame after `?`, while the old regions
  are still there, can only close the help.
- `app.rs` only hit-tests rectangles. It has no rendering code.

**No redraw for ignored events.** Mouse capture turns on any-motion
tracking, so the terminal sends a steady stream of `Moved` events while the
pointer moves. The event loop draws a frame only after an event that may
have changed something: a key press, a mouse event `handles_mouse` accepts,
or any non-mouse event (a resize, for one). `handles_mouse` rejects every
mouse event in search mode, the composer, the find bar and the Create a
post form, so those cost no redraw either. A mouse event it rejects changes
nothing, so the frame on screen, and the click regions recorded with it,
are still current. Measured in a 110×24 tmux pane, 300 pointer moves and
a click used to cost 302 full renders, and now cost 2 (startup and the
click). One render takes about 0.3 ms in a release build and 2.6 ms in a
debug build at that size.

## Persistence (`src/state.rs`)

Your vote on each post and on each comment, each post's `saved`, `hidden`
and `read` flags, each comment's `saved` flag, your vote in each poll and
each group's `joined` flag are kept in a small text file between runs. Nothing else is: every run starts on Home, Hot, at the top,
with no query, focus, collapse or toast, the help and the form closed, no
profile open, on Saved's Posts tab whenever Saved is reached, and with the
seed's posts and comment trees. Profiles and Saved's Comments tab add
nothing to the file and don't change its format or version: a vote, save
or read made from a profile or that tab, or in a post opened from one,
sets the same field as from the feed and is saved the same way.

**Your posts and comments are never saved.** The posts and comments you
write last for the session only (see Non-goals). `items`, the one list of
what can be saved, skips every post with `mine` set and everything under it
(its comments, which hang off a post that isn't saved, yours or not), and
every comment with `mine` set and everything under one (which can only be
yours, and whose key would contain your text anyway). It goes by `mine`,
never by the author's name. From that:

- no record is ever written for one of your posts or comments: not a post's
  key, the upvote it starts with, any vote you cast on it, its save, hide
  or read state, nor any comment on it or vote on one; not a comment's
  text, its upvote, any vote on it or its save;
- writing posts and comments changes nothing in the file. The records come
  in seed order; your posts are appended after the seed and skipped, and
  inserting your comments doesn't change the relative order of the seeded
  ones, so with the same votes, saves, hides, reads and joins on seeded
  items the file is byte for byte what it would be without them.
  `comment_count` was never saved, so the higher count isn't either;
- your post or comment can never own or shadow a seeded one's key, even
  when its group, author and title (or author and text) are exactly a
  seeded post's (or sibling's), with a seed author called `you`: it isn't
  in the list the first-owner rule picks from;
- loading never touches your posts or comments: a record can only resolve
  to an item in that list, so one naming your post's key, or a comment
  under it, matches nothing and is dropped without counting as malformed.
  At load time there are none anyway (`main` loads before the first
  frame), but the code doesn't rely on it.

**Edits and deletes are never saved either.** Only your comments can be
edited or deleted, and they aren't items, nor is anything under them. An
edit changes only a comment of yours; a stub stays `mine`, and its replies
are yours; a removed comment was yours. So with the same votes, saves,
hides, reads and joins on seeded items the file is byte for byte what it
would be without any edit or delete, and edits and deletes alone create no
file. The file format and version don't change, and every run starts with
the seed tree: nothing edited, no stub.

A seeded comment that one of yours pushed to a later index (or that moved
back up when one of yours was deleted) still saves
under its own key and loads back onto it: the key is built from content
(the authors and bodies on the way down), never from the path, and `items`
pairs each key with the comment's current path when it is built, at save
time. On the next run the comment is back at its seed path, which is the
path `items` finds for that key then.

**What is stored.** Only differences from the seed: a group whose `joined`
differs from the seed's (both joining an unjoined group and leaving a joined
one), each saved post, each hidden post, each read post, each post whose
poll you voted on, each saved comment, and each post or comment with a
vote. The seed has no votes, saves (of posts or comments), hidden or read
posts, and no poll votes (tests check it). An entry you undo (vote again, unsave, unhide, mark unread,
re-join) isn't written by the next save, so it doesn't come back. Scores are
not stored: a post's or comment's `score` already includes your vote, so the
file keeps the vote and loading applies it to the seed score with `cast`'s
arithmetic. An upvoted post comes back at
seed + 1, and `a` clears it back to the seed score. Poll counts aren't
stored either: the file keeps the label of the option you chose, and
loading adds 1 to that option's seed count and sets your choice. A poll
vote can't be undone, so its record stays in every later save.

**Keys.** The seed keeps changing, so indices and `CommentPath`s can't be
keys. Every key is built from content instead:

- a group: its `name`;
- a post: its group's `name`, its `author` and its `title`;
- a comment: its post's key, then the `author` and `body` of each comment on
  the way down to it, from the top-level ancestor to the comment itself.

So state follows the same item when groups, posts or sibling comments are
reordered or new ones are inserted anywhere. Changing any field in a key
(renaming a group, editing a title or body, moving a post to another group or
a reply to another parent) makes it a different item, and its old entry stops
matching. A record whose key matches nothing in the current seed is dropped
without an error, and the next save leaves it out. No hashing is involved,
so keys don't depend on the Rust release.

**Shared keys.** Two items could share a key, say two seeded posts with the
same group, author and title (two posts of yours never do: they aren't
items), or two sibling replies with the same author and body.
Then the first in seed order (groups, then each post followed by its comments
in pre-order) owns the key. The others are never written or loaded: their
votes, saves, hides and reads last for the session only. A test checks that
every key in the real seed is unique, so this only matters if a duplicate is
added.

**Format.** UTF-8 text. The first line is the version, `workit-state 1`,
`workit-state 2`, `workit-state 3`, `workit-state 4` or `workit-state 5`
(see Versions).
Every other line is one record: tab-separated fields, ending in a newline. In each field, `\` is
written `\\`, a tab `\t`, a newline `\n` and a carriage return `\r`, and
everything else as is (`=` and non-ASCII included), so any string
round-trips. The records, in seed order:

```
workit-state 1
group	left	Engineering
group	joined	Announcements
vote	up	Engineering	dana_k	We deleted 40k lines of dead code and the build got 30% faster
vote	down	Engineering	dana_k	We deleted 40k lines of dead code and the build got 30% faster	lin_tran	212 diffs?! Who reviewed all of these, and are they okay?	oz_reviewer	I have seen things you people wouldn't believe.
saved	OfficeLife	priya_r	PSA: the espresso machine on floor 3 is FIXED
```

- `group`, `joined` or `left`, the group's name.
- `saved`, then the post's key (3 fields), or, only in a `workit-state 5`
  file, a comment's key: the post's key, then the author and body of each
  comment down to it (3 + 2 per level), the same key a comment `vote`
  record uses.
- `hidden`, then the post's key (3 fields). Only in a `workit-state 2`
  file or later.
- `read`, then the post's key (3 fields). Only in a `workit-state 3` file
  or later.
- `poll`, then the post's key (3 fields), then the label of the option you
  voted for: 5 fields in all. Only in a `workit-state 4` or `workit-state 5`
  file.
- `vote`, `up` or `down`, then the key of a post (3 fields) or a comment
  (3 + 2 per level).

A post's records come in the order `saved`, `hidden`, `read`, `poll`, then
its `vote`, followed by its comments' records in pre-order, each comment's
`saved` before its `vote`. With a hidden post the same file
reads:

```
workit-state 2
group	left	Engineering
group	joined	Announcements
vote	up	Engineering	dana_k	We deleted 40k lines of dead code and the build got 30% faster
vote	down	Engineering	dana_k	We deleted 40k lines of dead code and the build got 30% faster	lin_tran	212 diffs?! Who reviewed all of these, and are they okay?	oz_reviewer	I have seen things you people wouldn't believe.
saved	OfficeLife	priya_r	PSA: the espresso machine on floor 3 is FIXED
hidden	OfficeLife	priya_r	PSA: the espresso machine on floor 3 is FIXED
```

And with that post read too, and the first one opened:

```
workit-state 3
group	left	Engineering
group	joined	Announcements
read	Engineering	dana_k	We deleted 40k lines of dead code and the build got 30% faster
vote	up	Engineering	dana_k	We deleted 40k lines of dead code and the build got 30% faster
vote	down	Engineering	dana_k	We deleted 40k lines of dead code and the build got 30% faster	lin_tran	212 diffs?! Who reviewed all of these, and are they okay?	oz_reviewer	I have seen things you people wouldn't believe.
saved	OfficeLife	priya_r	PSA: the espresso machine on floor 3 is FIXED
hidden	OfficeLife	priya_r	PSA: the espresso machine on floor 3 is FIXED
read	OfficeLife	priya_r	PSA: the espresso machine on floor 3 is FIXED
```

And after opening the microservices post and pressing `1` in its poll:

```
workit-state 4
group	left	Engineering
group	joined	Announcements
read	Engineering	dana_k	We deleted 40k lines of dead code and the build got 30% faster
vote	up	Engineering	dana_k	We deleted 40k lines of dead code and the build got 30% faster
vote	down	Engineering	dana_k	We deleted 40k lines of dead code and the build got 30% faster	lin_tran	212 diffs?! Who reviewed all of these, and are they okay?	oz_reviewer	I have seen things you people wouldn't believe.
saved	OfficeLife	priya_r	PSA: the espresso machine on floor 3 is FIXED
hidden	OfficeLife	priya_r	PSA: the espresso machine on floor 3 is FIXED
read	OfficeLife	priya_r	PSA: the espresso machine on floor 3 is FIXED
read	Engineering	grumpy_staff_eng	Unpopular opinion: most of our microservices should be one service
poll	Engineering	grumpy_staff_eng	Unpopular opinion: most of our microservices should be one service	Merge them into one service
```

A file from a run that opened the first Home post, saved marco's comment
and dana's `They are resting now.` (a reply to lin, `n` then `/resting`),
and changed nothing else, as the real binary wrote it:

```
workit-state 5
read	Engineering	dana_k	We deleted 40k lines of dead code and the build got 30% faster
saved	Engineering	dana_k	We deleted 40k lines of dead code and the build got 30% faster	marco_p	The best code is no code. Congrats team!
saved	Engineering	dana_k	We deleted 40k lines of dead code and the build got 30% faster	lin_tran	212 diffs?! Who reviewed all of these, and are they okay?	dana_k	They are resting now.
```

Saved comments follow the rules votes follow: a comment that is `mine`, or
under one, isn't an item, so it is never written, nor does it count for the
version; a comment that doesn't own its key (see Shared keys) is skipped;
and a saved comment on a hidden post is written like any other.

**Versions.** An older build refuses any version line it doesn't know and
leaves the file alone, but within a version it does accept it skips a
record kind it doesn't know as malformed, and then drops it on its next save.
A build from before hiding reads only `workit-state 1`; one from after hiding
but before reading reads `workit-state 1` and `2`; one from after reading
but before polls reads `1` to `3`; one from after polls but before saved
comments reads `1` to `4`, and would take a `saved` line with a comment's
key for a malformed one and drop it on its next save, silently losing your
saved comments. So that none of them can ever silently
delete what it doesn't understand, a save writes the oldest version that
knows every record it writes:

- `workit-state 5` when it writes at least one `saved` record with a
  comment's key,
- otherwise `workit-state 4` when it writes at least one `poll` record,
- otherwise `workit-state 3` when it writes at least one `read` record,
- otherwise `workit-state 2` when it writes at least one `hidden` record,
- otherwise `workit-state 1`.

With no poll vote, a save is byte for byte what it was before polls,
version line included, and with no saved comment, byte for byte what it
was before saved comments: `workit-state 1` to `4` files load and are
written back exactly as before. Unsaving the last saved comment (on Saved's
Comments tab, or in its post) brings the file back to `4`, `3`, `2` or `1`
on the next save, by the rule above.

An older build then refuses a file with records it would drop, while someone
who never reads (or hides) a post can still go back to it. Marking every read
post unread brings the file back to `workit-state 2` (with a hidden post
left) or `workit-state 1` on the next save, as unhiding the last hidden post
brings a `workit-state 2` file back to `1`. A poll vote can't be undone,
so a file only leaves `workit-state 4` when its `poll` records stop
matching (a renamed option, say) and are dropped. All five versions load.
They differ only in the kinds they know: `hidden` is known in versions 2
to 5, `read` in versions 3 to 5, `poll` in versions 4 and 5, and `saved`
with a comment's key only in version 5. A `hidden`
line in a `workit-state 1` file, a `read` line in a `workit-state 1` or
`workit-state 2` file, a `poll` line in a `workit-state 1`, `2` or `3`
file, or a comment's `saved` line in a `workit-state 1` to `4` file, is
malformed (skipped, counted and reported like any bad line, and
dropped by the next save). A `workit-state 1` or `workit-state 2` file from before reading loads
exactly as before, and is written back byte for byte when the run reads no
post and changes nothing. Since opening a post now writes a `read` record,
the first run that opens one moves the file to `workit-state 3`, and the
first that votes in a poll to `workit-state 4`.

**Loading a comment's `saved` record** saves the comment its key names
(the first owner of the key, at its current path); a key naming nothing is
dropped without counting as malformed, as for any record. A repeated one
saves it again, so it stays saved.

**Loading a `poll` record** sets your choice in that post's poll and adds
1 to the option with that label, open or closed: the vote was cast while
the poll was open. A record whose post has no poll, or whose label is not
one of its options (labels compare exactly), matches nothing and is
dropped, as an unknown key is, without counting as malformed. Only the
first `poll` record that applies to a post counts: a repeated or second
one for the same post is dropped, so a count never goes up twice, and the
next save writes the one that counted.

**Location.** `$WORKIT_STATE` if it is set and non-empty, used as given.
Otherwise `$XDG_STATE_HOME/workit/state` when `XDG_STATE_HOME` is an absolute
path. Otherwise `$HOME/.local/state/workit/state` when `HOME` is an absolute
path. When none applies, the app runs without persistence. `state::path`
takes the three values as arguments, so the tests never touch the process
environment.

**When.** `main` builds the `App` with `App::new()` and loads the file into it
before `ratatui::init()`, so before the first frame. Loading applies each
record as the keys would (`cast` for votes), then rebuilds `view`, so restored
state behaves as if you had made those changes by hand: a restored membership
is in Home's first build, a restored save is in Saved, a restored hidden
post is only in Hidden, and a restored read post has its title muted and
matches `is:read`. `App::new()` and `App::with_data` stay pure and never
touch the file. Saving happens after `ratatui::restore()`, and only when
`should_quit` is set, by `q` in the feed or Ctrl-C in any mode. A panic, or an
I/O error that ends the event loop, doesn't save. When nothing differs from
the seed and there is no file, none is created. Otherwise the whole file is
rewritten atomically: missing parent directories are created, the new contents
go to a temp file `.<name>.<pid>.tmp` (`.state.<pid>.tmp` by default) in the
same directory and are synced, and the temp file is renamed over the old one.
When a regular file is already there (after following symlinks), the temp file
gets its permissions before anything is written to it, so a `0600` file stays
`0600`. A new file gets the default mode. The file always holds either the old
contents or the new ones. A run killed in the middle can leave the temp file
behind, but never a truncated state file. With two instances running at once,
each writes what it saw, and the last one to quit wins.

**Errors.** Bad input never crashes the app or loses the file:

- A missing file means the seed, silently.
- Only a regular file of at most 1 MiB is read (symlinks are followed; the
  seed with every item changed comes to a few dozen KiB). The metadata is
  checked before the file is opened, so a FIFO is never opened and can't
  hang the app before the first frame, and a device such as `/dev/zero`
  can't exhaust memory. The opened file is checked again, and at most 1 MiB
  plus one byte is read, in case it changed in between. Anything else
  (a directory, a FIFO, a device, a bigger file) is handled like a read
  error, below.
- A malformed line (a bad escape, an unknown record kind or value, the wrong
  number of fields, invalid UTF-8, a `hidden` record in a `workit-state 1`
  file, a `read` record in a `workit-state 1` or `2` file, a `poll` record
  in a `workit-state 1`, `2` or `3` file, a `saved` record with a comment's
  key in a `workit-state 1` to `4` file) is skipped and the rest still
  loads. Blank lines are ignored. A record
  repeated in the file sets the same state again, so a vote isn't toggled off.
  The next save drops the bad lines.
- A file whose first line isn't exactly `workit-state 1`, `workit-state 2`,
  `workit-state 3`, `workit-state 4` or `workit-state 5` (empty, garbage,
  binary, a future `workit-state 6`) loads nothing and is never
  overwritten. The message names all five.
- A read error other than a missing file (permissions, not a regular file,
  over 1 MiB) loads nothing, and that run doesn't save, so a file it couldn't
  read is never replaced.
- On a save error (a directory that can't be created, a full disk, a failed
  rename), the temp file is removed and the old file stays as it was.

Each of these except the missing file is reported as one `workit: …` line on
stderr after the terminal is restored, never in the TUI, and the exit carries
on normally.

## Files

```
workit/
  PLAN.md
  Cargo.toml    edition 2024, depends on ratatui
  src/
    main.rs     ratatui::init()/restore() (restores the terminal on panic), mouse
                capture (also turned off on panic), event loop (no redraw for
                ignored mouse events), loading the state file before the first
                frame and saving it after the restore, messages on stderr
    app.rs      state, feeds, sorts, voting, saving (posts and comments),
                Saved's tabs (the Comments tab's kept list, its keys and
                clicks, opening a comment and finding it again on the way
                back), hiding, read posts,
                joining, the Card/Compact toggle, the Create a post form
                (opening, typing, the group, posting and landing on it),
                profiles (their lists, karma, keys, going back, following
                a submit), search
                (query parsing, matching, highlight positions), comment focus
                and collapse, the composer (typing, submitting, inserting your
                comment and shifting the paths), editing and deleting your
                comments (the prompt, stubs, closing the gap, the focus
                rule, following the profile and the find), find in comments (matching,
                typing, showing a match, `n`/`p` between matches), voting in
                polls (the digits, the option click, `is:poll`), key handling (the help's keys
                included), mouse handling (hit-testing the click regions). No
                rendering
    data.rs     seed groups, posts, comments (with their `saved` flag) and the
                three polls; `Post::yours`,
                `Comment::yours`, `Comment::editable`, `Poll` (`total`,
                `votable`, `percent`), `YOU`, and the 500-, 300- and 2000-char
                limits
    state.rs    the state file: content keys (never for your posts or
                comments), format (comment `saved` records included)
                and its five versions, loading, atomic saving, path selection
    ui.rs       all rendering (cards and compact rows, read titles muted, the
                view switch, the sidebar's Create Post button, the Create a
                post form, the profile screen and its About box, the
                composer (answering or editing), the `edited` marker,
                `[deleted]` stubs, the `Edit`/`Delete` labels, the comment
                `☆ Save` label, Saved's two-row tab box and Comments tab
                (its entries and empty message), the delete
                prompt, the find bar and its highlights, the poll block and
                a card's poll row,
                the help overlay and its table, the footer's hint sets),
                including offset upkeep, post-view and help scroll clamping,
                revealing the focused comment and recording the click regions
```

## Testing

388 unit tests, run with `cargo test`:

- **`app.rs`** (173), on small custom data sets and the seed:
  - Home hides unjoined groups, and Popular hides low scores.
  - The exact order for each sort.
  - Feed cycling wraps in both directions, with Saved and then Hidden between
    All and the groups.
  - Joining a group adds its posts to Home and leaving one removes them. `J`
    on a group feed keeps `view` and `selected`, and a kept search. It does
    nothing on Home, Popular, All, Saved and Hidden or in the post view, and
    is typed into the query in search mode.
  - Saved lists exactly the saved posts, combined with a search and with
    Rising. Unsaving there, from the card or from the post view, keeps the
    card until the next rebuild.
  - Hiding in Home, All, a group feed and Saved removing exactly that card,
    the others keeping their order and `selected` its index; a kept search and
    the sort staying; hiding the last card selecting the new last one; hiding
    the only card emptying the feed, after which `h` and Enter do nothing.
  - `h` doing nothing in an empty Hidden feed and in the post view, and being
    typed in search mode.
  - Hidden posts, saved or not and from any group, listed in Hidden and in no
    other feed.
  - Unhiding in Hidden removing the card at once, and the post back in its
    group and in Saved at the next rebuild. Sorting, votes, saves and the post
    view working on hidden posts.
  - Vote toggling and flipping, without reordering the feed.
  - Selection clamping.
  - Search: live filtering, typing `q` doesn't quit, Esc clears.
  - Esc in the feed never quits.
  - Opening and leaving the post view, and Enter in an empty feed.
  - The query tokenizer: whitespace runs, phrases, an unclosed quote, `""`,
    filter prefixes in mixed case, `flair:"looking for"`, a quoted `"w/eng"`
    staying free text, and empty filter values being dropped.
  - Free-text terms ANDing even when not adjacent (`dead faster`), and a
    term that matches nothing emptying the feed.
  - A phrase matching across a newline in a body.
  - `w/` and `u/` prefix filters ORing within a kind and ANDing across kinds.
  - `flair:` never matching a post without a flair.
  - Blank queries and ignored filters matching every post in the feed.
  - Whitespace-only phrases and filter values ignored (they match every post
    and highlight nothing), while `"dead "` keeps its trailing space.
  - `Query::highlights`: overlapping terms, whitespace runs, filters not
    marked, non-ASCII text, and `İ` (which lowercases into two chars).
  - Comments, on a tree four levels deep: `n`, `p` and `Enter` doing
    nothing (and not panicking) on a post without comments; pre-order focus
    stopping at both ends, `p` with no focus doing nothing, and a reveal
    asked for only when the focus moves; `n`/`p` skipping a collapsed
    comment's replies, and a reply staying collapsed while its parent is
    collapsed and expanded; comment vote toggling and flipping without
    touching the post or the order; comment votes kept across reopening
    while focus and collapse reset; `Esc` unfocusing before leaving, and `q`
    and `Backspace` leaving while focused; `s` saving the focused comment
    (not the post) and `c` acting on the post while focused, and `Enter`
    with no focus doing nothing; `n` and `p`
    doing nothing in the feed and being typed in search mode.
  - Mouse events before the first frame doing nothing, toast included, and
    stale regions (a card past the end of `view`, a comment hidden under a
    collapsed one) being ignored.
  - `v` toggling Card and Compact with the `Compact view` / `Card view`
    toasts, keeping `view`, `selected`, the sort, the feed and a kept
    search; doing nothing in the post view, going back returning to the
    Compact view, and being typed in search mode; working in an empty
    Hidden feed.
  - A toggle dropping the old view's click regions (a stale card region
    opens nothing) while the wheel still works.
  - Hiding in the Compact view removing exactly that post, `selected`
    keeping its index.
  - The help closed at startup, and `?` opening it, changing nothing else,
    from the Card and Compact views, a group feed, an empty Hidden feed, a
    kept search, and the post view with and without a focused comment (and
    a collapsed one); `?` typed into the query in search mode; `q` closing
    it without quitting (the next `q` quits) and Ctrl-C quitting with it
    open from the feed and the post view; a key press clearing a toast while
    `a` does nothing.
  - The composer: `r` with and without a focused comment opening it for
    that comment or the post, keeping the scroll; `r` doing nothing in the
    feed and typed in search mode; `q`, `j`, `r`, `a`, `z`, `s`, `c`, `h`,
    `v`, `J`, digits and more typed without acting (no quit, no vote, no
    toast, posts and thread unchanged); Backspace deleting `°` and `ñ` one
    char each; the 500-char limit counted in chars, with room again after a
    Backspace; Tab, the arrows and other keys doing nothing; Esc discarding
    the draft and keeping the focus and scroll, and the next composer
    starting empty; Ctrl-C quitting from it.
  - Enter on an empty, a spaces-only and a no-break-space draft doing
    nothing and keeping the composer and the draft.
  - A top-level comment (trimmed) and a nested reply landing first among
    their siblings, by `you`, `just now`, score 1 and upvoted, then `a`
    clearing it to 0 and `z` flipping it to -1; `comment_count` + 1; the
    focus on the new comment with a reveal asked for; the `Comment posted`
    and `Reply posted` toasts.
  - Replying to a collapsed comment expanding it.
  - After a top-level insert, a later sibling and a descendant of one still
    collapsed (their shifted paths in `collapsed`), `n`/`p` walking the
    tree in order, and a vote landing on the comment meant; the same after
    a deep insert, with a comment in another branch untouched, and a
    collapsed comment expanded afterwards showing its reply, which takes a
    vote. `make_room` on its own shifting exactly the later siblings and
    their descendants, the focus included.
  - Replying on a post with no seeded comments, to your own comments five
    levels deep, a second top-level comment going before the first, and on
    a hidden post.
  - A submit dropping the last frame's click regions, so a click before the
    next frame does nothing.
  - Ctrl-W, Ctrl-U, Alt-x, Alt-q, Ctrl-Alt-a, Ctrl-Shift-W, Super-j,
    Ctrl/Alt-Backspace, Ctrl/Alt-Enter and Alt-Esc doing nothing in the
    composer (draft, mode, posts and thread unchanged), Shift-modified `A`,
    `?`, `Ñ` and Shift-Backspace working, Ctrl-C still quitting; search mode
    still typing Ctrl-W and Alt-x as `w` and `x`.
  - Opening the composer asking for a reveal, with `restore` set to the
    scroll; Esc returning to `restore` even when the composer's scroll
    moved, and dropping a pending reveal; a submit carrying the composer's
    scroll on and revealing the new comment.
  - Find in comments, on a tree of eight comments four levels deep whose
    post body and title mention the phrase and whose authors don't appear
    in any body:
    - `/` opening the bar with and without a focused comment (empty text,
      the focus kept, a reveal asked for, `restore` set); `/` still entering
      search mode in the feed and typed in the composer.
    - `n`, `p`, `q`, `j`, `k`, `r`, `?`, `/`, space, digits and more typed
      without acting; Backspace deleting `ñ` as one char; Ctrl-W, Ctrl-U,
      Alt-x, Alt-n, Ctrl-Backspace, Alt-Enter and Alt-Esc doing nothing,
      Shift-`Q` typed; the 100-char limit counted in chars, with room again
      after a Backspace; Tab and the arrows doing nothing; Ctrl-C quitting.
    - Matching: case, a whitespace run in the body and in the text, a
      non-ASCII phrase in either case, trimmed text, quotes and `u/`
      taken literally, a phrase only in an author, the post body or the
      title matching nothing, empty and blank text matching nothing, `İ`
      matching itself, and a comment under a collapsed ancestor and one of
      yours counting.
    - Typing from no focus and from each comment landing on the first match
      at or after it, wrapping from after the last; every change looking
      from the starting comment again (`roll`, `roll b`, and back), the
      trimmed `roll ` included; no match and empty text going back to the
      starting focus; typing being tentative: `s` focusing dave and
      expanding alice, then `see` focusing frank with alice collapsed again,
      kept by Enter; a phrase extended past its last match putting back the
      focus and the collapsed set from before `/`; Backspace back onto a
      match showing it again; no match with nothing focused leaving nothing focused,
      and Enter then keeping no find.
    - A match under a collapsed grandparent, its parent and itself
      collapsed: exactly those expanded, a collapsed sibling of an ancestor
      and another branch left collapsed, and Esc putting all of them back;
      a prefix's match left collapsed once the text moves on; `p` with a
      find active
      expanding only the match's ancestor.
    - Esc restoring the focus, the collapsed set and the scroll exactly,
      even when typing expanded a comment and a frame scrolled, and straight
      after opening; Enter keeping the find on a match (carrying the scroll
      on, `before` emptied, `1/3`); Enter with no match or empty text
      dropping it, the focus left where it was, `n` back to comments.
    - With a find active: `n`/`p` visiting the matches in order and wrapping
      at both ends with the `Match k of N` toast and a reveal, the next key
      clearing the toast; collapsing the focused match and `n`/`p` expanding
      it again; `n`/`p` from a comment that isn't a match; one match
      staying put; votes, `s` (saving the focused match, not the post),
      `c`, scrolling, the help, `Enter` and the composer working as usual
      and the find staying; `/` reopening with the
      same text, moving nothing, typing from there, and Esc dropping the
      find; `Esc` clearing it, then unfocusing, then going back.
    - A matching reply to the first match renumbering the later ones (`2/4`,
      then `n` to carol's shifted path as `3 of 4`), a reply that doesn't
      match showing `0/4`, and with the last match current, a click on an
      earlier comment's `Reply` (the find staying active) inserting a match
      before it.
    - `q` and `Backspace` clearing the find, opening a post starting with
      none, and `n` back to comments.
    - Every mouse event ignored while the bar is open (`handles_mouse` false,
      nothing changed), and with a find active a click focusing a comment,
      the wheel scrolling and the find staying.
  - Read posts: every post unread at the start, the seed's included; `Enter`
    marking the post read on Home, in the Compact view, with a kept search
    and on a group feed, and going back or opening again keeping it read;
    selecting, voting, saving, sharing, `PgDn`/`PgUp`, the wheel, the view
    toggle, hiding and unhiding, and clicks on `▲` and Save marking nothing;
    a card click marking it read in both views, and a stale card region
    marking nothing.
  - `m` toggling the selected post with the `Marked read` / `Marked unread`
    toasts without opening it; in the post view toggling the open post,
    keeping the scroll and the focused comment; opening, `m`, then `Esc`,
    `q` or `Backspace` leaving it unread; `m` doing nothing in an empty
    feed; typed in search mode (a live search for `m`), in the composer and
    in the find bar; swallowed with the help open.
  - `is:read`, `is:unread`, `IS:Unread`, `is:"read"`, an unclosed
    `Is:"UNREAD`, `is:`, `is:""` and `is:" "` ignored, `is:foo`,
    `is:saved`, `is:re`, `is:reads` and `is:" read"` matching nothing,
    `is:read is:unread` ORed, `is:unread w/eng` and `is:read w/eng` ANDed,
    `is:read two`, and `"is:read"` a phrase; `Query::parse` putting the
    values in `states`, `is:foo` counting as a filter, and no highlight on
    filter values.
  - With `is:unread` kept, opening a post and going back, and `m`, keeping
    the card in place under the cursor until a sort drops it (the search
    kept); with `is:read` kept, `m` in the feed and in the post view keeping
    the cards until a feed change.
  - Create a post, on three groups (the first not joined) with a post in
    each:
    - `C` opening an empty form, changing nothing else, and Esc giving back
      exactly the feed, on Home in both views, Popular, All and each group
      feed (joined or not) in both views, an empty Saved in both views, and
      with a kept search on Home in both views and on a group feed; the
      starting group the current group on a group feed, else the first
      joined one, and the first group when none is joined.
    - `C` doing nothing in the post view, typed in the composer, the find
      bar and search mode, and swallowed with the help open over the feed
      and the post view.
    - A `CreatePost` click opening the form on Home, doing nothing on a
      group feed (a region from before the feed change), before the first
      frame and in the post view; every mouse event ignored while the form
      is open (`handles_mouse` false, nothing changed).
    - `q`, `j`, `k`, `a`, `z`, `s`, `h`, `m`, `v`, `c`, `C`, `J`, `r`, `n`,
      `p`, `g`, `G`, `?`, `/`, `[`, `]`, space, digits, `ñ` and `°` typed
      into the focused field without acting; `Tab`, `BackTab` and
      Shift-`BackTab` moving the focus; Backspace deleting `ñ` and `°` one
      char each, and doing nothing on an empty field, never reaching the
      other one.
    - The 300 and 2000 limits counted in chars (`ñ`), with room again after
      a Backspace.
    - `↓` and `↑` wrapping over the groups, joined or not.
    - Ctrl-W, Ctrl-U, Alt-x, Alt-q, Ctrl-Shift-C, Super-j, Ctrl/Alt-Backspace,
      Ctrl/Alt-Enter, Alt-Esc, Ctrl-Tab, Alt-Down, Ctrl-Up, the other
      arrows, Home, End, PgUp, PgDn, Delete, Insert, F1 and control chars
      doing nothing; Shift-`A`, `?` and `Ñ` typed; Ctrl-C quitting.
    - Enter with an empty, a spaces-only and a no-break-space title (and a
      body) doing nothing, from either field.
    - Posting from the Compact view under Top: appended (the other posts
      unchanged), trimmed, by `you`, no flair, score 1 and upvoted,
      `hours_ago` 0, no comments, read, `mine`, owned title and body (and
      every seed post's title and body borrowed, none `mine`); then the group
      feed, New, your post first and selected, the post view with a fresh
      thread, `Post created`, the Compact view kept and the form reset;
      `Esc` landing on it at the top, and the next `C` starting on that
      group. Posting with no body from All with a kept search and Rising
      clearing the search, and `q` landing on it. Two posts with the same
      title in one group, the newer first, each opening its own body.
    - Esc from the form restoring a scrolled Compact view with a kept
      search exactly (`offset` included), and reopening starting empty.
    - Your posts in Home only while the group is joined, in All, not in
      Popular until its score reaches 500, in Rising; matched by `u/you`,
      `you`, a title word, a body word, `w/` and `is:read u/you`.
    - Your post voted on (cleared, flipped, back up), saved, marked unread,
      commented on and replied to, found in, listed in Saved, hidden and
      unhidden, back in its group, and marked read again.
  - Profiles, on the seed:
    - `u` opening the selected author's profile (Posts, at the top, back to
      the feed) in the Card and Compact views and with a kept search, and
      doing nothing in an empty feed; in the post view, the post's author
      with no focus, the focused comment's author, and with a find active,
      kept with the post view; typed in search, the composer and the find
      bar, and swallowed by the help (over the feed, the post view and a
      profile).
    - A card's `Author` target opening the profile without opening the
      post or moving the selection, doing nothing on the profile's own
      card, and a stale one doing nothing.
    - The lists and karma of `dana_k` (two comments tied at 2h in
      pre-order), `comms_team` and `oncall_vet` (no posts), and `you`
      (nothing); a hidden post leaving Posts while its comment and its
      karma stay.
    - Karma following votes on the post and a comment (flipped, cleared),
      nothing re-sorted in the profile or the feed.
    - Every movement key, clamped, `t` keeping each tab's selection and
      scroll, the wheel, `PgDn`/`PgUp` by 5, and a profile opening fresh.
    - `Enter` on a post and on a comment (focused, revealed, nothing
      collapsed though it was, read), the feed's state untouched even for a
      post not in the feed; votes, saves, `m` and the find working there;
      `Esc` unfocusing then going back to the profile, `q` and `Backspace`
      going back to it.
    - `a`/`z`/`s`/`m`/`c` with their toasts on Posts, `a` on a comment and
      `s`/`m` doing nothing on Comments, `v` on both, `?`; an empty tab
      ignoring `Enter`, `a`, `z`, `s`, `m`, `c`; `u`, `h`, `J`, digits,
      `Tab`, `[`, `]`, `/`, `r`, `n`, `p`, Space and others doing nothing on
      both tabs; Ctrl-C quitting.
    - Going back to the feed exactly (feed, sort, search, `view`,
      `selected`, `offset`, view) with `Esc`, `q` and `Backspace`; an
      unsave from the profile keeping the card in Saved until a rebuild;
      going back to the post view exactly (scroll, focus, collapsed, find),
      then `Esc` clearing the find, unfocusing and leaving as before.
    - `u` in a post opened from a profile replacing it fresh, the same
      author included, with the first return point (the feed or a post
      view) kept.
    - A reply in a post opened from dana's profile shifting her selected
      comment's path, the selection still on it; in u/you's profile, a
      reply landing before the selected comment in the list, the selection
      following it to index 1, and the post view the profile came from
      still focused on the same comment.
    - Mouse targets in a profile: arrows, Save and cards on Posts, tab
      labels, entries on Comments, and stale or out-of-place targets
      (past the end, the other tab's, the feed's, the post view's) doing
      nothing; with the help open, a click only closing it.
  - Editing and deleting your comments, on a tree mixing seeded comments
    and yours (a, one with its reply one-a, b, two, three with three-a and
    three-b, f):
    - `e` opening the composer on your comment: `editing`, the draft its
      body, `restore` the scroll, a reveal asked for, typing and the 500
      limit counting the prefill, and `r` afterwards answering again.
    - An edit trimmed into the body, `edited`, the `Comment edited` toast,
      the focus, score, vote, age, replies, collapse state and count kept,
      nothing moved; unchanged text (also once trimmed) closing with no
      toast; blank and no-break-space text keeping the composer open; Esc
      restoring the scroll and leaving the comment alone.
    - `e` and `D` on someone else's comment toasting, and doing nothing
      unfocused, as does `y`.
    - `D` asking (`deleting` set, nothing changed yet); `n`, `q`, Esc,
      `Y`, `a`, Enter, `?`, Ctrl-`y`, a wheel notch and a click each only
      cancelling (focus, scroll, collapse, votes, the help and the tree
      unchanged), an ignored mouse move not answering, `y` deleting, and
      Ctrl-C quitting while it asks.
    - A leaf deleted: the outline without it, `comment_count` - 1, `N more`
      the same, a collapsed later sibling still collapsed at its shifted
      path, a later sibling's path down one, the focus on the next sibling
      and revealed, `n` and a vote reaching the comments meant.
    - A comment with replies becoming a stub (`deleted`, body empty, still
      `mine`, its replies kept, the count and `N more` the same, the focus
      kept); deleting a stub's last reply removing the stub too, the focus
      on the comment that took its place; a chain of two stubs removed
      with the leaf under them, the focus on the previous sibling; the
      previous sibling, the parent and nothing (the post's last comment,
      after which the comment keys do nothing).
    - A stub refusing `a`, `z`, `r`, `e`, `D` and `u` with `This comment
      was deleted` (the posts, mode and profile unchanged), focused by
      `n`/`p`, collapsed by `Enter` and by clicks on its header, `s` doing
      nothing on it (no toast, nothing saved), and `m` still acting on the
      post.
    - From a post view, `u` and `Enter` on a comment opening the same post
      from f's profile and from u/you's, and a delete there: going back,
      the profile on the same entry (or the one after the removed one),
      and the kept post view with the same comment focused and collapsed,
      or the focus moved by the rule and revealed.
    - u/you's Comments tab across deletes: the selection and scroll kept on
      their entries after a delete before them, the new last one selected
      when the selected one went, the entry that took a stub's index
      selected, the scroll clamped, karma leaving stubs out, an edit's new
      text listed, down to an empty tab where `Enter` does nothing; f's and
      b's lists the same comments at their new paths.
    - The find: an edited comment matching by its new text, an edit that
      takes the last match away clearing it; a delete keeping the find
      with matches left and the focus on a non-match (`0/2`), a stub
      matching nothing, and a delete leaving no match clearing it.
    - `Edit` and `Delete` targets focusing your comment and opening the
      edit composer or asking, without a reveal; someone else's comment,
      one under a collapsed comment, a stub and the feed doing nothing.
    - `e`, `D` and `y` doing nothing in the feed and on both profile tabs
      (and `y` in the post view with nothing asked), typed in search mode,
      the composer (answering and editing), the find bar and the form,
      and swallowed by the help.
  - Polls, on the seed:
    - Exactly the three polls, their labels, counts and closed state, with
      no choice, and `Post::yours` with none.
    - A digit voting: the count + 1, the choice, `Vote recorded`, the
      results showing; then every digit `You already voted`, nothing
      changed; the score, vote, read state (and `m`'s), `view`,
      `selected`, the feed and the sort unchanged, going back included.
    - Voting with a comment focused (the focus and the comments untouched)
      and with a find active (kept).
    - A closed poll toasting `This poll is closed` for each option, nothing
      changed; `0`, `5`, `6`, `9` on a four-option poll and every digit on
      a post with no poll doing nothing, no toast.
    - Digits in every other mode: sorting in the feed with a poll post
      selected, nothing in its author's profile, typed in search mode, the
      composer, the find bar and the form, swallowed by the help, and only
      cancelling while `D` asks (the next one votes); no poll changed.
    - `PollOption` targets voting like the digit, and doing nothing from
      another post, after the vote (a stale region), on a closed poll, in
      the feed and in a profile.
    - `is:poll`, `IS:Poll`, `is:POLL`, `is:"poll"` and an unclosed
      `Is:"pOll` listing the three posts, `is:pol`, `is:polls`,
      `is:" poll"` and `"is:poll"` nothing; `is:read is:poll` ORed;
      `is:poll w/eng`, `w/remote IS:POLL`, `is:poll u/benefits` and
      `is:poll sydney` ANDed; no highlight on the value.
    - Poll labels matching no free-text search, and the find in comments
      finding none.
  - Saved comments, on three posts (one hidden) whose comments tie in age
    across posts and depths:
    - `s` with a focus saving and unsaving the comment with its toasts and
      not the post, and without one the post, neither touching the other.
    - `SaveComment` targets focusing the comment (no reveal) and toggling
      it; one under a collapsed comment, one in the feed, one in a profile
      and one on a stub doing nothing.
    - Deleting a saved comment of yours: a leaf leaving the list, a comment
      with a reply becoming a stub with `saved` cleared, its saved reply
      still listed.
    - The Comments tab's order: newest first, ties by post then pre-order,
      the hidden post's comments and a comment under a collapsed one
      included; the Posts tab still the feed.
    - `t` and `Tab` targets switching tabs on Saved only (nothing on Home);
      the list built on going to Saved; card, arrow, Save and author
      targets on the Comments tab, an entry past the end and an entry on
      the Posts tab doing nothing.
    - The kept list: `s` unsaving in place with its toast, the entry and
      count staying, `s` saving it back, the Posts tab not rebuilding it,
      switching back rebuilding it with the selection kept as an index, a
      save elsewhere showing only then.
    - `a`/`z` on an entry (up, clear, down, flip), the post and the order
      unchanged, and `c` toasting.
    - `/` going to the Posts tab and search mode, a kept search filtering
      Posts only and `Esc` clearing it from the Comments tab; `1`-`3`,
      `Tab`, a sort target and the search box target going to Posts first.
    - `h`, `m`, `J`, `u`, digits, `n`, `p`, `r`, `e`, `D`, `y`, Space,
      Backspace and `Esc` (no kept search) doing nothing there; `v`, `?`,
      `C` (and Esc back to the same tab and selection) and `q` as in the
      feed.
    - An empty tab ignoring `Enter`, `a`, `z`, `s`, `c`, the movement keys
      and an entry click.
    - `]`, `[` and nav clicks leaving Saved forgetting the tab and coming
      back on Posts at the top; a click on Saved's own nav entry changing
      nothing; posting from the tab leaving Saved.
    - The wheel moving and clamping the entry selection, not the feed's,
      and an entry click opening it.
    - `Enter` on bob, under a collapsed ann: the post opened read, bob
      focused and revealed, nothing collapsed, no find, scroll 0, while the
      feed selects another post; `a`, `n`, the find, `s` (the post, once
      unfocused) and a reply acting on that post; back on the Comments tab
      on bob at his shifted path; the feed's `view`, `selected` and
      `offset` the same throughout.
    - Back after a saved reply posted above the opened comment (selected at
      its new index and path), after deleting a saved comment of yours
      before it (its path moved back up, its index one less), and after
      unsaving it (the same index, clamped at the end).
    - `u` from the opened post and back, twice, the second time replying in
      the same post opened from the profile: the kept post view's focus and
      the opened comment's path both shifted, and back on the Comments tab
      on it, the feed untouched.
    - With an open poll on both the feed's selected post and the saved
      comment's post: a digit, `m` and (unfocused) `a` in the post opened
      from the Comments tab all landing on that post, the feed's selected
      post (poll included) and `view`, `selected` and `offset` untouched,
      before and after going back.
- **`ui.rs`** (160), rendering into a `TestBackend`:
  - The helpers `compact`, `age`, `wrap` and `truncate`.
  - The frontpage contents.
  - Sidebars hidden at narrow widths.
  - Sidebar boxes skipped, not squeezed, at 24 rows.
  - The meta row's shortening order, and that it never overflows at any
    width.
  - The selected card staying visible after `G`.
  - Both empty-feed messages, and the empty-Saved one (but not when a search
    or Rising is what empties Saved, or when every saved post is hidden).
  - Hidden's "No hidden posts" with nothing hidden, but "Nothing here yet"
    when Rising filters every hidden post out and "couldn't find any results"
    for a search, live and kept.
  - Hiding cards near the bottom of a scrolled feed, one by one down to none,
    rendering after every key: `offset` never past `selected` or the end of
    `view`, the selected card always drawn, and the post count dropping by one
    each time. Hiding every card of a group feed ending on `0 posts` and
    "Nothing here yet".
  - A hidden post leaving Trending today, the 5th most commented post taking
    its place.
  - Comments in the post view, and scroll clamping.
  - `☆ Saved` right below `◎ All` in the nav, and Saved's sidebar.
  - `⊘ Hidden` right below `☆ Saved`, a click on its row switching to Hidden
    with a kept search staying, and Hidden's sidebar.
  - The group sidebar button and nav mark flipping with `J`.
  - Every hint set (feed, kept search, search, post view unfocused and
    focused, the composer for a comment and for the post, the find bar, an
    active find, help) fitting in 80 columns on every feed, Hidden
    included, in both the Card and Compact views, with the exact plain and
    group feed sets (and on Saved its Posts tab's set, with `t comments`
    for `h hide`), `h hide` everywhere but Saved and `? help` in all,
    `J join` only in the feed set on group feeds, the exact search-mode, post-view (`/ find` in
    both, `r reply` only unfocused), composer, find bar, active find and
    help sets, the toggle's toast, a toast replacing the focused set,
    typing (`?` included) keeping the composer's and the find bar's set,
    `Esc` from the composer bringing back the post set it came from, `n`
    with a find active showing the `Match` toast, `Esc` clearing the find
    bringing back the focused set, `Esc` from the find bar bringing back
    the unfocused one, and `Esc` bringing back the unfocused one. Closing
    the help bringing back the set it replaced.
  - The composer at 110×24 and 80×24, row by row: the ` Commenting on the
    post ` and ` Replying to u/bob ` titles, the cursor in orange right
    after the last char, `0/500` and `<n>/500` right-aligned on the bottom
    border, a long draft showing exactly the last 3 rows `wrap` makes, the
    post box ending right above it, and the composer's hints. `draft_rows`
    on its own: an empty draft, a trailing run shown as one space, a full
    row pushing the cursor down, non-ASCII chars, width 0.
  - At 24 rows and every width from 1 to 120, with the post scrolled: every
    cell outside the composer identical to the post view without it (at 19
    rows inside the post column, at 24 outside it), the composer's corners
    and sides on the column's edges, and the scroll, the scroll clamp and
    the comment and `Reply` regions those of the 19-row view, all above the
    composer. Tiny terminals (down to 1×1) not panicking.
  - A posted comment drawn first and focused, its trimmed body below, its
    `▲ 1 ▼` orange, then `▲ 0 ▼` after `a`, `··· 4 more comments` unchanged
    and the card back in the feed saying `▤ 11 Comments`. A reply to the
    last comment scrolled into view once, opening the composer keeping
    the last comment's header above it, the submit carrying that scroll on,
    and `k` free afterwards.
  - Collapsed `[+]` headers still drawn collapsed, their replies hidden,
    after a top-level insert and after a reply to an earlier comment.
  - `Reply` regions exactly on the drawn labels, 5 cells each, one per
    expanded comment; the blanks beside a label doing nothing; a click on
    its last cell focusing that comment and opening ` Replying to u/dan `
    (its header already above the composer, so nothing scrolls), and
    posting from there; a click on the focused
    comment's `Reply` opening the composer without collapsing; no `Reply`
    region in the feed. At every width from 8 to 60, scrolling through a
    deep thread, every region inside the viewport and the text area, its
    cells spelling the visible part of `Reply`, and every whole label drawn
    having a region.
  - With the composer open, left, right and middle clicks, releases, drags,
    moves and the wheel, on a header, a `Reply`, the composer, the search
    box and the nav: `handles_mouse` false and nothing changed, the draft
    included.
  - Opening the composer at 110×24 with dan's or fay's header at every
    scroll position: a header already above the composer not scrolling, one
    in the last 5 rows landing on the last row above it (the least scroll),
    one off screen brought into view, and Esc restoring the exact scroll and
    header row each time. With nothing focused, opening never scrolls and
    Esc restores the scroll. A click on dan's `Reply` on the last row of the
    post box scrolling by 3 so dan's header sits right above the composer,
    and Esc restoring the scroll with dan still focused.
  - Highlight cells: a title match black on orange and still bold, in the
    original case, with its neighbors untouched, in a kept search too.
  - A phrase wrapping across two title rows highlighted on both.
  - Overlapping terms drawn as one run.
  - `°f` on a card and `jalapeño` in the post view body highlighting exactly
    their cells, while the comment mentioning it stays plain. `İ` in a post
    and a query doesn't panic.
  - A match cut by the preview's `…` highlighted only in its visible part.
  - Filters alone rendering exactly, styles included, like no query, in the
    feed and in the post view.
  - Highlighting never changing the text on screen, the feed offset, or the
    post-view scroll clamp.
  - A whitespace-only phrase rendering like no query, with no highlights.
  - The empty-feed message ignoring a query with no effective terms (`w/`,
    spaces, `" "`), live and kept, in empty Saved and under Rising, while a
    real filter that finds nothing still says "couldn't find any results".
  - Collapsed comments: `[+]` headers ending in ` (2 replies)`,
    ` (1 reply)` and nothing, each followed by its guide row, with bodies,
    action rows and nested replies gone, no marker on expanded comments, and
    the focused header (only) in the focus style.
  - Comment vote colors (orange up, periwinkle down, dim otherwise, `1.2k`
    compacted) and the post's score left alone.
  - "N more comments" unchanged by collapsing, and a collapse re-clamping
    the scroll so `k` moves right away.
  - The focused comment scrolled into view by the least amount, down and
    up, not at all when already visible, and not pulled back after `k`.
  - A kept search still highlighting the title with a comment focused,
    while the comment, its header and its `[+]` header stay plain.
  - The seed data: the first Home post's three top-level comments
    collapsed by key presses alone, with the exact `[+] u/marco_p · 3h ago
    (1 reply)`, `[+] u/lin_tran · 2h ago (2 replies)` and
    `[+] u/sam_builds · 1h ago` headers, and `··· 188 more comments` before
    and after.
  - Tiny post views (40×12 and 30×8, no sidebars) on a thread five levels
    deep, rendering after every key: walking `n` to the end and `p` back,
    collapsing and expanding, voting on the deepest reply, and `g`/`G`/`k`,
    with the focused header on screen after every `n`/`p` and `scroll`
    always within the clamp.
  - Mouse, with coordinates found in the rendered buffer and a render
    between events, as in the event loop:
    - A card click after scrolling opening `view[offset]`, not `view[0]`,
      and a border cell counting.
    - The visible part of a card clipped at the bottom, down to its two
      border rows, opening it.
    - `▲` and `▼` selecting the card and voting, flipping and clearing,
      without opening or re-sorting. The blank cell beside an arrow opens
      the card.
    - Save and Saved toggling with the toast, without opening.
    - Sort tabs by label and by digit, the current tab resetting the
      selection, and the gap between tabs doing nothing.
    - Nav clicks anywhere on an entry's row, a kept search staying, the
      current feed keeping view and selection, and the heading, blank row
      and border doing nothing. At 60 columns no nav region exists.
    - The search box entering search mode, editing a kept query.
    - Every mouse event in search mode leaving the query, view, feed and
      mode alone.
    - Moves, releases, drags and right and middle clicks leaving the toast,
      and a left click on nothing or a wheel event clearing it.
    - The wheel moving the feed selection from anywhere, clamped at both
      ends, and scrolling the post view by 3, clamped at both ends.
    - Focusing a comment by its header after scrolling, the scroll staying
      put, and bodies, action rows, guides, the post, the nav, the tabs
      area and the search box doing nothing in the post view.
    - Clicking the focused header collapsing it and its `[+]` header
      expanding it, and a collapsed unfocused header being focused, not
      expanded.
    - Tabs, nav and search box working in an empty feed, where the message
      isn't clickable.
    - After hiding the first card, its `▲` and the card itself acting on the
      card now drawn there, never the hidden one.
    - A compact row click after scrolling opening `view[offset]`, its meta
      and blank cells counting, Esc returning to the Compact view with the
      same selection; `▲` and `▼` selecting the row and voting and flipping
      without opening or re-sorting; `☆` saving with the toast and `★`
      unsaving.
    - After a toggle, a click on a cell where the old view drew a card's `▲`
      (or a row's `☆`) acting on what the new view draws there.
    - The wheel moving the selection in the Compact view, clamped, with the
      selected row on screen.
    - The view switch: `▦ Card` and `≡ Compact` at their exact columns at
      110 wide, a click on each toggling with the toast; at 46 columns
      `≡ Compact` drawn one blank after `Rising` and at 45 neither drawn nor
      clickable (`▦ Card`: 43 and 42), and never more than one switch
      region at any width; nothing drawn or clickable in the post view.
  - Compact rows:
    - The exact text of the first two Home rows at 140 columns, one upvoted
      and saved (`★`, orange `▲`, score and star) and one downvoted
      (periwinkle `▼` and score), dim arrows and a white score otherwise, a
      dim meta, and the selected row on `HIGHLIGHT_BG` across its width
      with an orange bold title.
    - The meta dropping the group at 65 columns, the comment count at 49
      and everything at 41, never coming back as the width shrinks, the
      title keeping 20 columns down to 34 and cut below that, no `…` with
      no room, and no row of any seed post wider than its area at any width
      from 1 to 120. Rendering every width from 1 to 120, every arrow and
      star region one cell inside its row, on the glyph drawn.
    - The arrows, star and title in the same columns for scores 1.2k, 845,
      7 and -12.
    - Title highlighting: a match cut by the `…` highlighted only in its
      visible part, the `…` keeping the selected title style, the meta
      plain, the text unchanged; every occurrence in the original case,
      overlapping terms as one run, in a kept search too. Filters alone
      rendering exactly like no query.
    - 24 rows showing 17 posts against 2 cards' arrows, and the selected row
      on screen in the selected style after `G` (offset 2), `k`, `g`, each
      `PgDn` and `PgUp` (5 posts) and `k` all the way up.
    - Switching from Compact to Card with the last post selected scrolling
      on the first frame until that card is whole, bottom border included.
    - Hiding the second row removing exactly it, the next row moving up into
      its place, and the post count dropping by one.
    - `▦` and `≡` one cell wide in ratatui and found nowhere else on the
      Card, Compact and post view screens.
    - `handles_mouse` accepting exactly left presses and the vertical
      wheel, in the feed and the post view, and nothing in search mode or
      before the first frame. Every event it rejects (moves, releases,
      drags, right and middle buttons, horizontal scroll) leaves every
      field of `App` unchanged, the toast included.
  - The help overlay:
    - At 80×24, the box centered over the body (67×20 at column 6),
      titled ` Keys `, the header unchanged, the footer the help's set,
      every cell outside the box as without the help, and inside exactly the
      help's lines with blank padding: nothing shows through and nothing
      wraps. The feed's section first and `1-18 of N` on the bottom border.
    - The current mode's section first: Feed (with a kept search too), or
      Post view then Feed, the rest in table order (Search mode, Composer,
      Find in comments, Create a post, Mouse, This help, Anywhere, with
      Profile and Saved comments before them).
    - At 80×24, 100×30, 110×24 and 200×80, from the feed and the post view,
      scrolling through all of it: every line, and every description whole,
      on screen. Tall enough (200×96), no scrolling and no position shown.
    - Each scrolling key, clamped at both ends; `G` storing `u16::MAX` and
      the renderer clamping it so the last row (`Ctrl-C`) is the box's last;
      `G` then `k` moving at once; the feed never moving. (The help is now
      134 lines, so the whole-help checks use 200×140 and 80×140, where it
      just fits.)
    - The wheel scrolling 3 lines from inside the box and from anywhere
      else, clamped at both ends, in the feed and the post view, the post's
      own scroll untouched.
    - A click outside closing it and changing nothing else (every field of
      `App` the same after a render) where the help-free frame drew a card,
      its `▲`, `▼` and `★ Saved`, a sort tab, the view switch, a nav entry,
      the search box and a comment header; also with no frame drawn since
      `?`. Clicks inside (corners, title, padding, text, over cards and
      comment headers) changing nothing.
    - With no frame drawn since `?`, so `hits` still holds the screen's
      regions and no box: a click on a card's `▲` and `▼`, the card, a sort
      tab, a nav entry, an unfocused comment header and the focused one
      (which a click would collapse), each first checked to be that region,
      closing the help and changing nothing else, before and after the next
      frame; the wheel not reaching the feed or the post.
    - Resizing while open: after `G` at 80×24, 80×50, 30×8, 80×80 and back
      at 80×24, the scroll re-clamped to the new content and box, the last
      line on the box's last row (the whole content, unscrolled, when it
      fits) and `k` moving on the very next frame; a scroll left at the old
      bottom clamped by a bigger box alone (to none at 80×96, where it
      fits), and down to 1×1 no panic.
    - From cards and compact rows scrolled down, a group feed with a kept
      search, an empty feed and a post view with a focused and a collapsed
      comment, scrolled: `?`, `Esc` and `q` each closing it and restoring
      every field of `App`.
    - `a`, `z`, `s`, `h`, `J`, `v`, `c`, `n`, `p`, the digits, `[`, `]`,
      `/`, Enter, Tab, Backspace and other keys changing nothing, rendering
      after each, on a group feed, in the Compact view with a kept search
      and in the post view with a focused comment.
    - The mouse events the app ignores changing nothing and not counting,
      with the help open, inside and outside the box.
    - Every size from 1×1 to 32×12, plus 80×4, 80×5, 200×4, 30×24, 79×24
      and 63×22, from the feed and the post view: no panic, the box inside
      the body (or not drawn with no body), the header as without the help,
      the footer the help's set (where the body has 2 rows or more), and the
      scroll within its clamp after `G`.
    - Every key of every footer hint set listed in the help table under its
      mode's section (the composer's sets under Composer, the find bar's
      under Find in comments, the active find's under Post view, the form's
      under Create a post), along with the keys the feed and post view sets
      leave out, the form's `Backspace` and `Shift-Tab`, and `C` under Feed;
      each section once; and the footer only ever showing one of those sets,
      walking through the feed, search, the post view, the help, the
      composer for a reply and a comment, the find bar, an active find, the
      form and a profile's two tabs. The Profile section is listed once,
      with the keys its sets leave out, and `u` is in the Feed and Post view
      sections.
    - Every char of the help table and the hint sets (the find bar's, the
      active find's, the form's and the profile's included, and the bar's
      title) one cell wide in ratatui (`↓`, `↑`, `▲`, `▼` and `☆` included),
      and `▦`/`≡` unused.
  - Find in comments, on a post whose title and body mention the phrase,
    with alice's body holding it twice, carol's `jalapeño` twice, fillers,
    and zed's at the bottom:
    - The bar at 110×24 and 80×24, row by row: ` Find in comments ` on its
      top border right below the post box, the text and the orange cursor
      right after it, nothing on the bottom border with empty text, `1/2`,
      `0/0` with no match, `1/2` with a trailing space (trimmed), the bar's
      hints; after Enter the bar gone and the active find's hints, `n`
      toasting `Match 2 of 2` with zed focused on screen; `/` reopening it
      with the same text and `2/2`; a 100-char text showing its end and the
      cursor.
    - Highlights black on orange, colors only, on every occurrence in a
      body, with the bar open and with the find kept, in the original case,
      `JALAPEÑO` lighting both `jalapeño` and `JALAPEÑO`; a body with no
      match, the title, the post body and the header plain; a kept feed
      search lighting the title but no body, and a find next to it lighting
      only its own phrase in the bodies; Esc clearing them.
    - Highlighting changing no text, scroll clamp or click region at 110,
      60, 40 and 30 columns, after `G`; a match wrapped across two rows lit
      on both.
    - At widths from 12 to 120, the post view above the bar identical to the
      same post at 21 rows (scroll clamp included), the header unchanged,
      the bar's corners on the column's edges.
    - Typing scrolling zed's header into view above the bar, clicks and the
      wheel on it doing nothing (every field of `App` unchanged), and Esc
      restoring the scroll.
    - Every size from 1×1 to 32×12, plus 80×4 to 80×7, 200×5 and 30×24:
      no panic, the header unchanged, the bar's top-left corner at the
      bottom of the body (or its first row when the body is shorter than
      3), the bar's hints in the footer, and `n` with the find kept.
  - Read posts:
    - Cards: the two read titles `DIM` and not bold, the unread one white
      and bold, the selected read card keeping its orange border and
      highlighted vote column; every cell that differs from the same screen
      with nothing read being a title cell with the same symbol and
      background; the post view of a read post identical to an unread one.
    - Compact rows: a read row's title `DIM` and not bold, the selected read
      row on `HIGHLIGHT_BG` across its width with an orange, non-bold title,
      an unread row white and bold, the same check that only title cells
      differ, and selecting the unread row giving its orange bold title.
    - A kept `HUGE is:read` search highlighting the match in a read title in
      both views, the rest of the title keeping its style.
    - Rendered clicks: a card click and a compact row click opening the post
      and marking it read, its title muted after going back; a card's `▲`
      and `☆ Save` and a row's `▲` and `☆` acting without marking it.
    - Every click on a card's `▲`, `▼` (flipping, then clearing), `☆ Save`
      and `★ Saved`, and on a compact row's `▲`, `▼`, `☆` and `★`, voting or
      saving with the selection moved and the post never marked read or
      opened; a click on the card or row itself then opening and marking it.
  - Create a post:
    - At 110×24 and 80×24, every cell outside the feed column as in the
      feed (header, nav, sidebar), the form's footer; ` Create a post `,
      `Post to w/Engineering` and `↓/↑ change` right-aligned, the Title box
      with `Hello ñ`, the orange cursor right after it and `7/300` (chars),
      the Body box with `0/2000`, the focused box orange and the other grey,
      one cursor on screen; after Tab, `↓` and a body of over 1000 chars, the
      group `w/RemoteWork`, the borders swapped, the count, and the body's
      11 rows exactly the last rows `draft_rows` makes, the cursor on the
      last and the end of the text visible.
    - Every size from 1×1 to 32×12, plus 30×8, 80×4, 80×5, 80×7, 200×4 and
      30×24, with either field focused: no panic; at 30×8 the group box and
      the Title box's top.
    - Your post's card (`w/Engineering · Posted by u/you · just now`, no
      flair, a muted title, its body, `▤ 0 Comments`, an orange `▲` and
      `1`) and compact row (`▲     1 ▼ ☆ Hello there` and
      `w/Engineering · just now · ▤ 0`, a blank column before the edge).
    - Its post view with a body (title, blank, body, blank, `▲ 1 ▼`) and
      with none (title, one blank row, `▲ 1 ▼`, then the rule), with the
      `Post created` toast.
    - "Create Post" on Home, Popular, All, Saved and Hidden: exactly its 13
      orange cells a `CreatePost` region, one region, none on the rows
      around; a click on its first and last cell opening the form and Esc
      restoring the feed; the cell beside it doing nothing.
    - A group feed drawing no "Create Post" and recording no region, the
      ` Joined ` button opening nothing; a click before the first frame,
      after a feed change with no frame since, and after an 80-column frame
      (no sidebar) doing nothing; in the post view the region recorded and
      a click doing nothing; with the form open the click ignored.
    - At 110 columns and every height from 4 to 40, a region exactly where
      ` Create Post ` is drawn, and from 12 rows.
    - The form's footer, ` ↓/↑ group  tab title/body  enter post  esc
      cancel`, on every feed in both views, under 80 columns, kept while
      typing (`?` included) and after Tab, Esc bringing back the feed's set
      (the kept search's set too); no `? help` in it.
    - The help listing `C` under Feed, `click Create` under Mouse and every
      key of the form's section, with the box still 67 columns.
    - The form's labels and `↓`, `↑`, `▏` one cell wide.
    - A card with no body: no preview row, 5 rows high, `▼` beside the
      action row and still a vote region, at 80 and 110 columns; a seed
      card keeping its two preview rows.
    - A post with a 300-char title and a 2000-char body: the form at 80×24
      and 110×24 showing `300/300`, `2000/2000`, the title's end with the
      cursor and the body's end, and the body's cursor after a Tab; extra
      keys ignored at both limits; the post view with the whole title and,
      after `G`, the body's end and the action row; the card whole on
      screen (every title row, the cut preview, the action row and both
      borders, nothing past the column); the compact row cut with `…`
      before `just now · ▤ 0`.
    - The form's three boxes' corners on the feed column's edges, and
      `↓/↑ change` right-aligned, at 60, 69, 70, 99, 100, 109 and 110
      columns, with the nav from 70 and the sidebar from 100.
  - Profiles:
    - Both tabs at 80×24 and 110×24 in both views: the header and nav as
      in the feed, the ` u/dana_k ` box and ` Posts 1   Comments 4 ` with
      the active tab orange, bold and underlined, the card or the very same
      compact row as the feed's, the selected card's orange border, the
      About box (`1.2k post karma`, `708 comment karma`,
      `1 post · 4 comments`, no Create Post) with Trending below it at 110
      and no sidebar at 80, each tab's footer set; after `G` on Comments the
      last entry whole and orange, its post row cut with `…`, and `g`
      back at the top.
    - An entry cutting a long body to 2 rows with `…` and coloring a
      downvote periwinkle.
    - Both empty-tab messages, with `0 posts · 3 comments` and no card
      regions.
    - The About box following a vote, Popular groups skipped at 24 rows,
      only About at 9 rows, every box at 40.
    - Every size from 1×1 to 40×12, plus 30×8, 80×5 and 200×4, on both
      tabs in both views after `G`: no panic, `offset` within `selected`,
      every region inside the buffer.
    - The meta row: the exact `Line` (spans and styles) as before for the
      full, short and minimal forms, `meta_line` the same at every width,
      and the author's columns spelling `u/dana_k` whenever they exist.
    - Rendered author clicks: the frame unchanged, a region on exactly the
      drawn `u/<author>` of every card, its first, second and last cells
      opening the profile without reading the post, the `·` before it and
      the blank after it opening the post, `Posted by` opening the post at
      200 columns, the region count matching the meta rows that show an
      author at every width from 20 to 120 (some width dropping it), the
      profile's own author doing nothing, and a stale region after hiding
      the card doing nothing.
    - Rendered profile clicks: a tab label (not the gap) switching tabs;
      the nav, search box, sidebar and footer doing nothing; an entry's
      border opening its comment focused on screen; `▲`, `☆ Save` and a
      card acting as in the feed; the wheel moving and clamping the
      selection with the card on screen; the help's click rule.
    - The profile's footer sets within 80 columns, a toast replacing them,
      the help's set over them, the Profile section first in a 67-column
      help, the `u`, `click u/name` and `click entry` rows, and a post
      opened from the profile showing the post view's sets.
    - At 200×24, with the feed scrolled (`offset` above 0 and below
      `selected`), a click on the first drawn card's `u/<author>` opening
      that author's profile with `selected` and `offset` untouched, and
      `Esc`, `q` and `Backspace` each going back to the very same screen.
    - With `code` kept as a feed search (in dana's title and her
      comments): the feed highlighting it, then her profile's Posts in
      both views and her Comments at 80 and 110 columns drawing no
      highlight, every cell below the header (styles included) the same as
      her profile with no search, and the feed back with its highlights
      and the same screen.
  - Editing and deleting your comments:
    - At 80×40 and 110×40: an edited comment's `u/you · just now · edited`
      header (still focused), its new body and its `▲ 1 ▼   Reply   Share
      ☆ Save   Edit   Delete` row, unedited comments with no marker; the
      `Delete this comment? (y/n)` footer (white, then orange `(y/n)`);
      after `y`, the focused `[deleted] · just now` stub, its dim
      `[deleted]` row, no arrows, score, `Reply`, `Share`, `Edit` or
      `Delete` under it, its reply drawn one level in, and `··· 5 more
      comments`; at 24 rows every region inside the frame. Every new state
      (the edit composer, the prompt, a stub, a collapsed stub) drawn at
      1×1 up to 80×5 without panicking.
    - The edit composer at 80×24 and 110×24: ` Editing your comment ` on
      its top border, docked at row 18, the body and the orange cursor
      right after it, ` 5/500 ` then ` 7/500 ` right-aligned, the focused
      header above it, `type edit  enter save  esc cancel`, and Esc
      bringing back the focused set, which adds neither `e` nor `D`.
    - `[+] u/you · just now · edited (1 reply)`, and a collapsed stub's
      `[+] [deleted] · just now (1 reply)`, focused, its reply hidden.
    - At 110×40, `Edit` and `Delete` regions exactly on the drawn labels (4
      and 6 cells) of your three comments and of no one else's (ann's row
      ends at `☆ Save`); the blanks around them doing nothing; `Edit`'s last
      cell opening the edit composer and `Delete`'s first cell on another
      comment focusing it and asking, nothing scrolled; after `y` the stub
      without labels, the regions dropped until the next frame, and none
      in the feed.
    - At every width from 8 to 70, scrolling through a thread of yours,
      every `Edit` and `Delete` region inside the viewport and the text
      area, its cells spelling the visible part of its label, and every
      whole label drawn having a region. (`Edit` now needs 34 columns of
      text, after `☆ Save`.)
  - Polls, on the seed:
    - `1 vote`, `N votes` and `1.8k votes`; percentages rounding half up
      (412 of 732 is 56, 1 of 3 is 33, 2 of 3 is 67, 1 of 8 is 13), 0 with
      no votes, no overflow at `u32::MAX`, and three thirds adding up to
      99; the headers `Poll · 732 votes`, `Poll · 0 votes`,
      `Poll closed · 1.8k votes` and `Poll · 1 vote · Voted`.
    - At 80×24 and 110×24, a votable poll right after the body and a blank
      row: the header, `[1]`…`[3]` rows (`[k]` orange and bold), a blank
      row, the action row, and no `%`, bar, `✓` or `Voted` on screen.
    - After `1` at 80×24 and 110×24, the exact result rows (the `✓` orange,
      the label white, the others grey, the bars and ` 56%` / ` 12%` /
      ` 32%`), one `✓`, the toast, and no option region.
    - The closed poll's results (`64%`, `36%`, a bar, no `✓`) and its toast;
      the Sydney poll after `2`: a full bar and `100%`, three `0%`.
    - `poll_lines` at every width from 0 to 200 for a votable, a voted, a
      closed and a no-votes poll: no row wider than the width, the header
      and a votable row cut with `…`, every result row ending in `%` from 7
      columns, the bar as wide as the room allows up to 20, then 4 with
      labels cut, then gone; no clickable rows once results show.
    - At 110, 80 and 60 columns and 14 rows, votable and voted: walking
      `n`/`p`, every comment header region on the row drawing its author
      and the focused one on screen; `G` putting `··· 390 more comments`
      on the last row and `k` moving at once.
    - Option regions exactly on the three drawn rows at 110×30; the blank
      after a row and the header doing nothing; a row's last cell voting;
      a stale region doing nothing; no regions after the vote, with the
      composer or the find bar open, in the feed or in a profile, and
      three again in a post opened from the profile, where a click votes.
    - At every width from 8 to 69, scrolling through the post, every option
      region inside the text area, its cells spelling the visible part of
      its row with a blank after, every option row drawn having a region,
      and every option seen.
    - The card row: `Poll · 732 votes` right above `▤ 393 Comments` at 80
      and 110 columns, `card_height` one more than without the poll,
      `Poll · 1 vote · Voted` and `Poll closed · 1.8k votes` cards; on a
      profile's Posts tab at both widths, its Save label on the row below
      it saving the post.
    - Compact rows at 80, 110 and 140 columns identical with and without
      the polls.
    - At 80×24 and 110×24, with the poll card first or the card above it
      first: every card region on a drawn card's corners; the next card's
      top border opening it, its `▲` voting on it, its `u/<author>` opening
      that profile and its title opening it, when drawn; the poll card's
      Save label saving it and its poll row opening it.
    - Every size from 1×1 to 40×12, plus 80×5, 200×4, 30×24, 80×24 and
      110×24, on a votable, a closed and a voted poll, the feed with a poll
      card and a profile: no panic, every region inside the buffer.
  - Saved comments, on the seed with the first Home post and two of its
    comments saved:
    - At 110×40 and 80×24, Saved's box: ` Saved ` on top, ` Posts 1
      Comments 2` on its first row with Posts orange, bold and underlined
      and Comments dim, the sort tabs and `▦ Card` on its second row, ` 1
      posts ` on the bottom edge and the card right below; exactly the two
      drawn labels as `Tab` regions, every sort and switch region on the
      second row, the Posts set in the footer. On Comments the other tab
      active, ` 2 comments ` on the bottom edge, the Comments set; clicks on
      a label switching and on the gap doing nothing.
    - Every other feed, at 110 and 80 columns, with its sort tabs on the
      box's only row, ` N posts ` right below, and no `Tab` region.
    - At both sizes, an entry's `▲ 98 ▼ · u/dana_k · 2h ago   ★ Saved`
      (dim arrows and author, an orange bold `★`), its post row and body,
      the selected entry's orange border; after `s` the toast and a dim
      bold `☆ Save` with the counts unchanged, then after `t` twice
      `Comments 1` and ` 1 comments `.
    - The empty tab's centered `No saved comments yet` / `Press s on a
      focused comment to save it`, ` 0 comments `, no entry region, and
      the Posts tab's own message.
    - Rendered clicks: an entry's border opening its comment, focused on
      screen; back on the tab on it; the wheel moving and clamping; a sort
      tab going to Posts and sorting.
    - Both tabs after `G` at every size from 1×1 to 40×12, plus 30×8,
      80×5, 200×4, 80×24 and 110×24: no panic, every region inside the
      buffer, the offset within the selection.
    - At 110×40, the comment action rows `▲ 5 ▼   Reply   Share   ☆ Save`
      and, on yours, `☆ Save` before `Edit   Delete`; a `SaveComment`
      region on exactly each drawn `☆ Save` (6 cells, dim) and not on the
      post's own; its last cell saving and focusing, the blank after it
      doing nothing, `★ Saved` (orange, 7 cells) after; none on a stub, a
      collapsed comment or in the feed.
    - At every width from 8 to 70, scrolling through a deep thread with
      some comments saved, every `SaveComment` region inside the viewport
      and the text area, its cells spelling the visible part of its label,
      and every whole label drawn having a region.
    - Saved's two footer sets: 76 and 75 columns, `t comments`, `t posts`
      and `s save`, every key under Feed or Saved comments in the help (and
      what the Comments set leaves out), one cell per char, on screen under
      80 columns in both views; the kept-search set on Posts with a search
      kept, the Comments set on Comments, and the post view's set in a post
      opened from it.
    - The help's new rows (Post view's `s`, Feed's `t`, `click ☆ Save`,
      `click tab` and `click entry` naming Saved, the Saved comments
      section once), the box still 67 columns, and that section first when
      opened from the Comments tab (the Feed's from Posts), on screen at
      80×24.
    - The help listing `1-9` under Post view and `click option` under
      Mouse, on screen at 80×24, the box still 67 columns; the post view's
      sets the same with a votable poll and after a vote (79 columns,
      within 80); `✓`, `█`, `░` and the poll's texts one cell per char.
    - The help listing `e` and `D` under Post view and `click Edit` and
      `click Delete` under Mouse, on screen at 80×24, the box still 67
      columns; the edit set's keys under Composer, 35 columns, the focused
      set still 77, the new texts one cell per char; the edit set and the
      prompt in the footer at 80 columns, and `n` cancelling back to the
      focused set.
- **`state.rs`** (55), on in-memory strings and on files in a directory
  under the system temp dir that each test creates and removes itself. No
  test reads or writes a real state file or reads `HOME`, `XDG_STATE_HOME`
  or `WORKIT_STATE`:
  - A round trip, by key presses, of a post upvote and downvote, a comment
    downvote at depth 2 and an upvote at depth 0, a save, joining an
    unjoined group and leaving a joined one, and the post opened to vote on
    its comments read: the exact file contents (`workit-state 3`), the
    exact restored scores (seed ± 1), the read post read and its neighbors
    not, Home's first build with the restored membership and Saved with the
    restored save.
  - A saved upvote, loaded and undone with `a`, giving the seed score and a
    file with no entries; undoing every change (`m` marking the read post
    unread) leaving a file with only the version line; no file, and no
    directory, created when nothing changed.
  - Keys surviving a seed whose groups, posts and comments are reordered,
    with a new group, a new post and new sibling comments at depths 0 and 2:
    the right items restored, read state included, the new ones untouched,
    and the records written back in the new seed order.
  - Keys matching nothing (an unknown group, post or comment, a reply named
    as top-level) dropped without counting as malformed.
  - Keys holding a tab, a newline, a carriage return, backslashes, `=` and
    non-ASCII text round-tripping, next to a post whose title is the first
    one's escaped form, which stays untouched.
  - Every kind of malformed line (bad escape, trailing `\`, unknown kind and
    vote value, missing or extra fields, invalid UTF-8) skipped and counted
    while valid lines load, a repeated vote not toggling, and a last line
    with no newline.
  - An empty, blank, garbage, binary, `workit-state 6`, `workit-state 5 `,
    `workit-state 4 `, `workit-state 3 `, `workit-state 2 ` or
    `workit-state 1 ` (trailing space) first line loading nothing and the
    file left byte for byte as it was after a save, and a `workit-state 6`
    file with `hidden` and `read` records left alone too, after a run that
    opened and hid a post, its message naming all five versions. (Both used
    `workit-state 4` as the unknown version before polls made it a real
    one, and `workit-state 5` before saved comments did.)
  - A round trip, by key presses, of a hidden post that is also saved and
    upvoted, next to a downvote: the exact file with `workit-state 2` and the
    records in seed order, the post restored hidden (missing from Home and
    Saved, listed in Hidden), and the file written back the same.
  - Unhiding the only hidden post bringing the file back to `workit-state 1`
    with the other records, and the post back on Home.
  - A `hidden` line in a `workit-state 1` file skipped and counted while the
    rest loads, and dropped by the next save; the same line loading in a
    `workit-state 2` file, where a `hidden` record with the wrong fields is
    still malformed and one matching nothing is dropped.
  - A `workit-state 1` file written back byte for byte when nothing changed.
  - A directory at the path: reported, nothing written on save; and as a
    save error, reported with no temp file left.
  - A directory, `/dev/zero`, a FIFO and a symlink to the FIFO each refused
    without blocking: reported, nothing loaded, nothing written. The FIFO
    comes from `mkfifo`, and that case is skipped when `mkfifo` isn't
    available. A symlink to a regular file loads.
  - A file of exactly 1 MiB loading, and one byte more refused and left as
    it was.
  - A save keeping the old file's `0600`, `0640` and `0400` modes, and a new
    file getting the default.
  - Path selection from the three values, including an empty
    `WORKIT_STATE`, a relative `XDG_STATE_HOME` and a relative or missing
    `HOME`.
  - A save creating missing directories and leaving no temp file behind.
  - A shared key belonging to the first item, for posts and comments.
  - Every key in the real seed unique, and the seed with no votes, saves,
    hidden or read posts.
  - Ctrl-C with the help open saving the vote made before it and nothing
    pressed while it was open, the file unchanged in format, and the next
    run starting with the help closed.
  - A run that writes a top-level comment and votes on it, replies to a
    seeded reply and to that reply, then votes on a seeded reply and a
    seeded top-level comment that were both pushed down, saving a file byte
    for byte the one the same votes save without the comments (both with
    the opened post's `read` record); loading it restoring those votes onto
    the right comments, with the seed tree and seed comment count back; and
    the file written back the same.
  - Writing comments and nothing else (the post marked unread again with
    `m`) creating no file.
  - A run that edits a comment of yours, leaves a stub with an edited
    reply in front of marco, deletes a leaf and a stub's last reply
    (taking the stub along), then votes on lin and sam at their shifted
    paths, saving a file byte for byte the one the same votes save without
    them; the next run starting with the seed tree (nothing edited,
    deleted or yours) and writing it back the same; edits and deletes
    alone creating no file.
  - Loading into an app that has your comments: records naming their keys
    matching nothing, your comments unchanged, a seeded record landing on
    the seeded comment at its shifted path.
  - A comment of yours with exactly a seeded sibling's key (a seed author
    called `you`, the same text) never saved and never taking the key: only
    the post's `read` and the seeded comment's vote are written, and the
    vote loads onto the seeded comment, with or without yours in front of it.
  - A read post round-tripping, by key presses, with exactly
    `workit-state 3` and its `read` record, restored read (its neighbors
    not, Home unchanged, `is:read` listing it), and written back the same.
  - A post that is read, hidden, saved and upvoted, next to a read and
    downvoted post with an upvoted comment: the exact file, each post's
    records in the order `saved`, `hidden`, `read`, vote, comment votes;
    all four restored, the post only in Hidden; written back the same.
  - Marking every read post unread (`m` in Home and in Hidden) taking that
    file down to `workit-state 2`, its hidden post left; and a file with
    read posts but nothing hidden going down to `workit-state 1` (`m` in the
    post view and in the feed).
  - A `read` line skipped and counted in a `workit-state 1` file (with a
    `hidden` one) and in a `workit-state 2` file (where `hidden` loads),
    both loading in `workit-state 3`; in version 3, `read` records with the
    wrong fields malformed and one matching nothing dropped; the next save
    of the version 1 and 2 files dropping the bad line.
  - A `workit-state 2` and a `workit-state 3` file written back byte for
    byte after a run that moves around, switches feeds, views and searches
    but opens no post.
  - Read state following the post's key into the reordered seed (restored
    on the same posts, the new post and the others unread), written back in
    the new seed order, and a `read` record matching nothing dropped
    without counting as malformed.
  - Your posts: a run that makes `change_everything`'s changes and writes
    two posts (one downvoted, saved, read, commented on with the comment
    downvoted and replied to, then hidden; one with no body, upvoted and
    read as it starts) saving byte for byte the file of the same changes
    without them, with the posts before or after the changes; loading it
    restoring the seeded changes and no post of yours, and writing it back
    the same.
  - Writing posts and nothing else creating no file.
  - A post of yours with exactly a seeded post's key (a seed author called
    `you`, the same group and title) never saved and never taking the key:
    only the seeded post's vote is written, and it loads onto the seeded
    post, with or without yours in the app, yours untouched.
  - Loading `saved`, `hidden`, `read` and `vote` records naming your post's
    key, and a vote naming a comment under it, matching nothing and
    counting nothing as malformed, your post unchanged, while a seeded
    record in the same file loads; no item ever pointing at your post.
  - A run that votes, saves and reads through two profiles (one opened
    from the feed, one from the post view) and a post opened from one,
    saving a file byte for byte the one the same changes made in the feed
    save (`workit-state 3`); the next run starting in the feed with no
    profile and writing it back the same.
  - Polls, on `seed` with an open and a closed poll added:
    - A poll vote by key presses round-tripping with exactly
      `workit-state 4`, its `read` and `poll` records; restored once (the
      count up by 1, not 2), the post's score alone, a digit toasting
      `You already voted`, and written back the same; the real seed's
      record ending in the option's label.
    - A post saved, hidden, read, voted on in its poll, upvoted and with an
      upvoted comment: the records in the order `saved`, `hidden`, `read`,
      `poll`, `vote`, comment vote; all restored, written back the same.
    - With no poll vote, `change_everything` saving `CHANGED_READ` byte for
      byte; `workit-state 4` files whose `poll` record matches nothing
      written back as `workit-state 3`, `2` and `1` (and just the version
      line), and one whose record matches staying at 4.
    - `poll` records with an unknown label, a label in another case, a
      post with no poll, an unknown post and a comment's text as the label
      dropped without counting as malformed, the rest loading.
    - Only the first record that applies counting (after one that doesn't),
      a repeated one and a second label dropped, a closed poll's record
      counting, one record each written back, and a digit on that closed
      poll still toasting `This poll is closed`.
    - A `poll` line in a `workit-state 1`, `2` and `3` file skipped,
      counted and reported while the rest loads, and dropped by the next
      save; in version 4, `poll` records with the wrong number of fields or
      a bad escape malformed.
    - A `workit-state 6` file with a `poll` record left alone after a run
      that votes, the message naming all five versions (it was
      `workit-state 5` before saved comments).
  - Saved comments, on `seed` (and `poll_seed`):
    - Two comments saved by key presses (one also downvoted) round-tripping
      with exactly `workit-state 5`, each comment's `saved` before its
      `vote` after the post's `read`; restored saved (the others and the
      post not), on Saved's Comments tab, and written back the same.
    - Your comment and your reply to it, saved, writing only the read post
      (`workit-state 3`); next to a saved seeded comment pushed down by
      yours, only that one written.
    - Of two siblings with the same key, the second's save never written
      (`workit-state 1`), the first's written and loading onto the first
      only.
    - A saved comment on a hidden post written after its `hidden` record,
      and restored.
    - With nothing else, a hidden, a read or a poll vote stored, or a saved
      post: saving a comment moving the file to `workit-state 5` with one
      more line, and unsaving it bringing back `1`, `2`, `3`, `4` and `1`
      byte for byte; a comment saved and unsaved before
      `change_everything` leaving `CHANGED_READ`.
    - Unsaving both comments on the Comments tab of a `workit-state 5` run
      (the entries kept) writing `workit-state 3`.
    - A comment's `saved` line in a `workit-state 1`, `2`, `3` and `4` file
      skipped and counted while the rest loads, reported, and dropped by the
      next save; in version 5 loading, with an odd-length key malformed and
      a key naming nothing dropped.
    - A `workit-state 6` file with a comment's `saved` record left alone
      after a run that saves a comment, the message naming all five.

Lint with `arc f`, `arc lint` and `arc rust-clippy`. The `arc lint -e extra`
engine isn't configured for `users/`.
