//! What the content column shows when nothing is open.
//!
//! One file for both halves, and that is not an abstraction over them. The two
//! screens share no data, no vocabulary and no sections — they share a SHAPE:
//! a greeting, the thing you type into, and what you might pick up. Two files
//! would be two copies of that shape drifting apart, and the shape is the only
//! part that is common.
//!
//! WHAT IS NOT HERE, and why. The mockups' home screens are dense with numbers
//! this app has no source for — dollars spent today, containers warm of six,
//! round-trip p50/p99, server memory, session budget, queue depth.
//! `crates/opencode-client` has no endpoint for any of it. The owner's
//! instruction was to ship only what is real, so a row with no source is
//! ABSENT rather than zeroed: a tile reading `$0.00 / $4.00` is not honest
//! emptiness, it is a wrong number.
//!
//! CONTEXT-WINDOW SIZE IS NOT ON THAT LIST, though this file claimed twice
//! that it was. `Usage` is not "tokens in and out" — `src/state.rs:178`
//! declares it `(tokens used, context limit)` and the fill site reads goose's
//! own `used` and `contextLimit` off a `usage_update`. So the mockups' "1M
//! context" chip is honest, and `views::chat::crowding` was already computing
//! the percentage. Corrected here rather than left standing, because a wrong
//! comment about what the wire carries is how a real source stays unused.
//!
//! The consequence is that these are sparser than the picture, and that is the
//! intended outcome rather than an unfinished one. What is here is measured
//! from `AppCtx` and nothing else.

use dioxus::dioxus_core::spawn_forever;
use dioxus::prelude::*;
use goose_acp_client::ConfigOption;

use crate::icons::Icon;
use crate::nav::Plane;
use crate::state::AppCtx;
use crate::views::session_settings::{option_choices, ChoicePickerSheet};

/// The part of the day, for the greeting.
///
/// `hour` is a parameter rather than read from the clock, for the reason
/// `sidebar::band_of` states: a function that asked the clock itself could
/// only be checked by a test that also asked it, which is an assertion
/// supplying its own needle.
///
/// The boundaries are the ordinary English ones. There is no "good night"
/// because the greeting is a salutation, not an observation about the hour —
/// someone working at 2am is being greeted, not told they should be asleep.
pub(crate) const fn part_of_day(hour: u32) -> &'static str {
    match hour {
        0..12 => "Good morning",
        12..18 => "Good afternoon",
        _ => "Good evening",
    }
}

/// One honest line under the greeting, or none.
///
/// It says what is TRUE right now and nothing else. Disconnected is the case
/// worth getting right: the mockup's line talks about threads and streaming,
/// which are facts about a server this app may not be talking to, and saying
/// "12 conversations" over a dead socket is the kind of confident wrongness
/// that makes a reader stop trusting the whole screen.
pub(crate) fn standing(plane: Plane, connected: bool, count: usize) -> String {
    if !connected {
        return match plane {
            Plane::Chat => "Not connected — set a server in Settings.".to_owned(),
            Plane::Code => "Not connected — set the code server in Settings.".to_owned(),
        };
    }
    match (plane, count) {
        (Plane::Chat, 0) => "No conversations yet. Ask goose anything.".to_owned(),
        (Plane::Chat, 1) => "One conversation on the server.".to_owned(),
        (Plane::Chat, n) => format!("{n} conversations on the server."),
        (Plane::Code, 0) => "No working trees yet.".to_owned(),
        (Plane::Code, 1) => "One working tree.".to_owned(),
        (Plane::Code, n) => format!("{n} working trees."),
    }
}

/// What the composer offers to do, per half.
pub(crate) const fn compose_placeholder(plane: Plane) -> &'static str {
    match plane {
        Plane::Chat => "Ask goose anything…",
        Plane::Code => "Describe a change — it runs on its own branch…",
    }
}

/// A count worth putting on the Code half's home screen.
///
/// Only five, and every one of them is read off a signal. The mockup has nine;
/// four of them (spend, containers warm, queue depth, cold-start seconds,
/// runners busy) have no source on this side of the wire at all. The fifth was
/// **pull requests**, and it was never on that list — #77's whole argument is
/// that its number IS on the wire and costs no container: `chat_pulls` is the
/// manager answering GitHub with its own credential, never proxied, so the
/// plane-wide sweep behind it wakes nothing (`code::refresh_plane_pulls`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Tile {
    /// A COUNT, not a string, and that is load-bearing rather than tidy: every
    /// one of these is `something.len()`, and [`Tile::press`] has to ask
    /// whether the number is zero. Held as a `String` it asked by comparing
    /// against `"0"`.
    pub value: usize,
    pub label: &'static str,
    /// The mockup's second line. `None` where there is no SECOND fact — a
    /// blank sub-line is a data slot pretending to be data.
    pub sub: Option<String>,
    /// Something is awake. The accent's one use in this block.
    pub live: bool,
    /// Amber when it is a number the reader has to act on. Exactly one tile
    /// can be, and it is the one counting questions the agents are blocked on
    /// — the same fact `sidebar::Mark::Waiting` paints on a row.
    pub urgent: bool,
    /// The slice of the board directly under it that this tile names, when
    /// there is one — #203, and the whole of what makes a tile a control.
    ///
    /// **Only where the number and the rows AGREE by construction**, which is
    /// why two of the five are `None` rather than pointed somewhere plausible.
    /// A tile that reads `5` and filters to four rows is a worse control than
    /// a tile that does not press: the reader has no way to tell which of the
    /// two numbers is the lie. `repos` counts groups and no subset of rows;
    /// `pull requests` counts pull REQUESTS, and a branch that was reopened
    /// has two of them on one row. See [`code_tiles`].
    pub filter: Option<BoardFilter>,
}

impl Tile {
    /// The filter pressing this tile selects, or `None` when pressing it would
    /// do nothing.
    ///
    /// A count of zero has no rows to select, so the tile renders as the `div`
    /// it always was rather than as a control that empties the board. That is
    /// also what keeps `Home` from having to handle a filtered board with
    /// nothing in it: the only filters reachable are the ones with rows.
    pub(crate) const fn press(&self) -> Option<BoardFilter> {
        match self.filter {
            Some(f) if self.value > 0 => Some(f),
            _ => None,
        }
    }
}

/// Which slice of the board the tiles are asking for — #203.
///
/// Three, and each is the predicate its own tile counts with, not a
/// paraphrase of it. That is the only reason the set is three rather than
/// five: a filter whose row count can differ from the number on the tile that
/// opened it is a filter that makes the screen less trustworthy, not more.
///
/// [`Self::Awake`] reads `ChatMeta::is_running` and NOT `TreeState::Awake`,
/// and the difference is the whole trap. A tree whose container is up and
/// which is also blocked on the reader is `TreeState::Waiting` — waiting
/// outranks awake, for `sidebar::Mark`'s reason — while the `awake` tile
/// counts it, because its container really is up. Filtering on the row's
/// state would show one row under a tile reading `2`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum BoardFilter {
    #[default]
    All,
    Waiting,
    Awake,
}

/// The Code half's counts, from `AppCtx` and nothing else.
pub(crate) fn code_tiles(ctx: &AppCtx) -> Vec<Tile> {
    let chats = (ctx.code_chats)();
    let awake = chats.iter().filter(|c| c.is_running()).count();
    let asleep = chats.len().saturating_sub(awake);
    // TREES, NOT ASKS, and that is a correction. `code_permissions` is a FIFO
    // of asks tagged by chat, so two questions parked in one container read as
    // two trees waiting on you — while the board three inches below paints one
    // amber row. The tile and the rows have to agree.
    let waiting = (ctx.code_permissions)()
        .iter()
        .map(|(chat, _)| chat.clone())
        .collect::<std::collections::HashSet<String>>()
        .len();
    let repos = {
        let mut names: Vec<&str> = chats
            .iter()
            .map(|c| c.repo.as_str())
            .filter(|r| !r.trim().is_empty())
            .collect();
        names.sort_unstable();
        names.dedup();
        names.len()
    };
    let allowed = (ctx.code_repos)().len();
    let mut tiles = vec![
        Tile {
            value: chats.len(),
            label: "working trees",
            sub: None,
            urgent: false,
            live: false,
            // The whole board, which is what pressing it selects: it is how
            // the reader gets back from one of the two below.
            filter: Some(BoardFilter::All),
        },
        Tile {
            value: waiting,
            label: "waiting on you",
            sub: None,
            urgent: waiting > 0,
            live: false,
            // THE ONE #203 IS ABOUT. It is the only tile painted urgent, so
            // it is the loudest object on the screen, and it was the one that
            // did nothing. Its count is distinct chats in `code_permissions`
            // and `code_board` tags a row `Waiting` off the same list, so the
            // number and the rows cannot disagree.
            filter: Some(BoardFilter::Waiting),
        },
        // "AWAKE", NOT "RUNNING NOW", and it is a correction rather than a
        // rewording. `ChatMeta.status` is the CONTAINER's lifecycle —
        // `running | stopped | absent` — and not a turn's; `code::status_label`
        // reads the same field and calls that state "idle" when no turn is in
        // flight. Nothing on the manager's index says whether an agent is
        // mid-turn, so a tile headed "running now" was over-claiming, directly
        // above rows that would have had to say "idle".
        Tile {
            value: awake,
            label: "awake",
            sub: (asleep > 0).then(|| format!("{asleep} asleep")),
            urgent: false,
            live: awake > 0,
            // `is_running`, the same field this count is built from — see
            // `BoardFilter::Awake` for why it is not the row's own state.
            filter: Some(BoardFilter::Awake),
        },
    ];
    tiles.extend(pull_tile(ctx, &chats));
    tiles.push(Tile {
        value: repos,
        label: "repos",
        sub: (allowed > 0).then(|| format!("{allowed} allowed")),
        urgent: false,
        live: false,
        // INERT, and #203 asked the question honestly rather than guessing an
        // answer. This value is groups on the board, its sub-line is the
        // manager's ALLOWLIST — a different set — and there is no repos
        // screen anywhere in the app and no endpoint behind one. The nearest
        // thing that exists is "start a session in a repo", which is a verb
        // and not this noun.
        filter: None,
    });
    tiles
}

/// The plane's open pull requests, or `None` when the count would be short.
///
/// **The absence is the honest answer and it is the whole of this function.**
/// `PullsState::by_chat` holds an entry per chat the sweep has ANSWERED for,
/// and `refresh_plane_pulls` caps a sweep at `SWEEP_MAX_CHATS` (24) — so on a
/// fleet of thirty, or in the seconds before the first sweep finishes,
/// flattening the map gives a number that is silently smaller than the truth
/// and drifts upward while the reader watches it. #77 gave two ways out ("say
/// so on the subtitle, or leave the tile off past the cap") and this takes the
/// second: a tile that is missing is a reader who goes and looks, and a tile
/// reading `3` when it is `9` is a reader who does not.
///
/// So the tile appears only when **every tree on the board has been asked
/// about**. `by_chat` is pruned against the whole index by the sweep, so
/// "asked about" is exactly `contains_key`, and a chat mapped to an empty list
/// is an answer — it has no pull requests — rather than a gap.
///
/// Draft and red are counted among the OPEN ones only. A merged pull request
/// with a red build is nobody's problem, which is `code::row_checks_label`'s
/// rule in its own words, one screen up.
fn pull_tile(ctx: &AppCtx, chats: &[opencode_client::ChatMeta]) -> Option<Tile> {
    let pulls = (ctx.code_pulls)();
    if !chats.iter().all(|c| pulls.by_chat.contains_key(&c.id)) {
        return None;
    }
    let open: Vec<&opencode_client::PullRequest> = chats
        .iter()
        .filter_map(|c| pulls.by_chat.get(&c.id))
        .flatten()
        .filter(|p| matches!(p.state, opencode_client::PullState::Open))
        .collect();
    let draft = open.iter().filter(|p| p.draft).count();
    let red = open
        .iter()
        .filter(|p| matches!(p.checks, opencode_client::Checks::Failing))
        .count();
    let mut facts: Vec<String> = Vec::new();
    if draft > 0 {
        facts.push(format!("{draft} draft"));
    }
    if red > 0 {
        facts.push(format!("{red} red"));
    }
    Some(Tile {
        value: open.len(),
        label: "pull requests",
        sub: (!facts.is_empty()).then(|| facts.join(" \u{b7} ")),
        urgent: false,
        live: false,
        // INERT, for the reason on `Tile::filter`: this counts pull requests
        // and the board counts trees, and a branch someone reopened carries
        // two of them on one row (`PullsState::plane_pull` says so where it
        // takes the first). A filter that could show four rows under a tile
        // reading five is the defect #203 is complaining about, not its fix.
        filter: None,
    })
}

/// What a working tree is doing, in the one word a board has room for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TreeState {
    /// An ask is parked in it. Outranks awake, for `sidebar::Mark`'s reason.
    Waiting,
    Awake,
    Asleep,
}

impl TreeState {
    pub(crate) const fn class(self) -> &'static str {
        match self {
            Self::Waiting => "tree waiting",
            Self::Awake => "tree awake",
            Self::Asleep => "tree",
        }
    }

    /// The same words the tiles above use, deliberately: a board that headed a
    /// tile "awake" over a row reading "running" would be the app disagreeing
    /// with itself in one column.
    pub(crate) const fn word(self) -> &'static str {
        match self {
            Self::Waiting => "waiting on you",
            Self::Awake => "awake",
            Self::Asleep => "asleep",
        }
    }
}

/// One working tree on the board.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Tree {
    pub id: String,
    pub title: String,
    pub branch: Option<String>,
    /// `ChatMeta.base` is empty for every chat made before the base picker
    /// existed, which is a default rather than a migration — so an empty one
    /// renders no line instead of the word "from".
    ///
    /// NOT DRAWN ANY MORE — [`Tree::branch_sub`] is what the row's second
    /// branch line says, and this is one of the two things it can be. Kept as
    /// its own field because [`RepoGroup::base`] is a claim about the raw ref
    /// and would be wrong built from a line that might say `#121 open`.
    pub base: Option<String>,
    /// The line under the branch name: how far the tree has moved, the pull
    /// request off it, `from <base>` where it has neither — #82.
    pub branch_sub: Option<String>,
    /// `(additions, deletions)` off THIS TREE'S OWN compare, and only where a
    /// server sent both — #81.
    ///
    /// It used to come off the tree's pull request, which meant a branch
    /// nobody had opened one for had no numbers at all;
    /// `opencode_client::ChatStat` is one container-free compare per tree and
    /// arrives whether or not anyone did. What has NOT changed is that absent
    /// is absent: a tree the manager could not measure draws nothing here, not
    /// zeroes.
    ///
    /// A LOWER BOUND WHEN [`Tree::capped`], which is why the two fields are
    /// read together — see there.
    pub num: Option<(u32, u32)>,
    /// How many files that pair was summed over. Its own `Option` because a
    /// manager can send it without the pair or the pair without it.
    pub files: Option<u32>,
    /// The compare stopped at GitHub's 300-file cap, so [`Tree::num`] and
    /// [`Tree::files`] are floors rather than totals.
    ///
    /// The row says so with a `+` on the file count and nowhere else, because
    /// the cap is a cap on the FILE LIST — one glyph on the number it was
    /// applied to, rather than four across a pair that would then read as two
    /// separate claims. That is also the whole reason `tree_of` refuses the
    /// pair when a capped stat carried no file count: with nothing to hang the
    /// `+` on, `+77 −33` would be a total, and it would be wrong.
    pub capped: bool,
    /// What this tree may contribute to the heading's total, which is NOT
    /// [`Tree::num`] and must not be confused with it.
    ///
    /// `ChatStat::total_diffstat` is what fills it, and the difference is the
    /// cap: a row may draw a floor because the reader can see whose it is and
    /// the row marks it, and a sum may not, because a total over four trees of
    /// which one is a floor is a number with no name. So a capped tree has
    /// numbers of its own and nothing to add, and [`group_total`] refuses the
    /// whole heading over it.
    pub total: Option<(u32, u32)>,
    /// The ask that is parked in it, or nothing. The mockup's own content here
    /// is the live shell command, which no index on this wire carries.
    pub say: Option<String>,
    pub state: TreeState,
    /// Whether the CONTAINER is up, which is not [`TreeState::Awake`] — a tree
    /// that is both up and blocked on the reader is `Waiting`. This is the
    /// field [`BoardFilter::Awake`] selects on, so that the filter and the
    /// tile that opened it count the same thing.
    pub awake: bool,
    pub age: Option<String>,
}

/// A repo, and the trees cut from it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RepoGroup {
    pub repo: String,
    /// Only when every tree in the group was cut from the same ref. Two bases
    /// in one repo is a fact about the trees, not about the repo, so the
    /// heading says nothing rather than picking one.
    pub base: Option<String>,
    pub awake: usize,
    pub waiting: usize,
    /// The mockup's `.rhead .rt` total, `+108 −30`, or `None`.
    ///
    /// [`group_total`] is what answers it, and the refusal is in ITS return
    /// type rather than in a comment here: one tree in the group that no
    /// server measured and there is no total. Summing only the trees that
    /// happen to be measured would put a plausible figure on a heading, and
    /// plausible is worse than absent — the reader cannot tell a total of four
    /// trees from a total of two.
    ///
    /// It used to be `None` for almost every heading, because it was summed
    /// over pull requests and most trees have none. Now it is answerable for
    /// any group whose every tree the manager compared, which is most of them.
    pub num: Option<(u32, u32)>,
    pub trees: Vec<Tree>,
}

/// The heading's `+N −M`, or nothing at all.
///
/// A function rather than a note, because the note is the thing that gets
/// ignored: the caller passes what each tree may CONTRIBUTE
/// ([`Tree::total`]) and gets one answer, so there is no argument to make at
/// the call site and no way to sum "the ones that have numbers".
///
/// It moved here from `code::PullsState`, where it read the group's pull
/// requests. That is no longer where a tree's size comes from — `ChatStat` is
/// on the tree itself — and the move takes an `expect(dead_code)` with it:
/// the function is the desktop board's alone and this file is not compiled
/// into a phone.
///
/// A group of one measured tree is a real total and answers, because that sum
/// is a number the server did send. An EMPTY group answers nothing, and that
/// case is unreachable from [`code_board`] — a group is made by its first
/// tree — which is exactly why it is decided here rather than left to
/// `Iterator::sum`'s `0`.
fn group_total(trees: &[Tree]) -> Option<(u32, u32)> {
    let mut total = (0_u32, 0_u32);
    for tree in trees {
        let (plus, minus) = tree.total?;
        total = (total.0.checked_add(plus)?, total.1.checked_add(minus)?);
    }
    (!trees.is_empty()).then_some(total)
}

/// One tree's commit count, in words. `None` where nothing measured the
/// branch — a tree nobody compared has no commits anybody counted, and
/// `0 commits` would be a claim (#82).
fn commits_word(n: u32) -> String {
    if n == 1 {
        "1 commit".to_owned()
    } else {
        format!("{n} commits")
    }
}

/// HOW FAR THE TREE HAS MOVED, as one clause — #82.
///
/// `3 commits` is the ahead count and it is a WORD, because that is the
/// mockup's own line and what this row already said. `\u{2193}7` is the base
/// moving on underneath, and it is a GLYPH, because `3 commits · \u{2193}7
/// behind · #118 open` measures 208.6px in a 167.1px cell and ellipsises away
/// the pull request — measured against the sheet list `docs/audit.js` builds,
/// in the 1440x860 window `src/main.rs` opens, on the captured
/// `desktop-code-list`. This form is 151.7px and clears it by 15.4. (Both
/// figures are the cell's own scale: a clone measured in `document.body`
/// leaves `.app > .shell`, where `00-tokens.css` restates the type ladder, and
/// reports the phone's rung — 202.3px for the string the real cell lays out in
/// 132.8.)
///
/// `\u{2191}` is not on the row and would be redundant: the ahead count IS the
/// commit count, which is why the mockup's `3 commits \u{b7} \u{2191}3 ahead`
/// is one number said twice. Both arrows are in `docs/audit.js`'s pinned mono
/// face — measured with `CSS.getPlatformFontsForNode`, `isCustomFont: true` —
/// so neither can fall through to the host and fail the run's family guard.
///
/// **`None` at zero, which is the one number on this row that is louder
/// absent.** `behind: 0` IS a measurement (`ChatStat` says so where it decodes
/// it) and this still declines to print it, which looks like the rule the rest
/// of this file follows turned upside down. It is not the same rule. Elsewhere
/// an absence means "nobody measured"; here the clause is a WARNING — your
/// branch has fallen behind — and a warning that fires at zero is `\u{2193}0`
/// on every tree that is up to date. The measured zero is not lost: it is the
/// reason there is nothing here to read.
fn moved_word(ahead: Option<u32>, behind: Option<u32>) -> Option<String> {
    let behind = behind.filter(|n| *n > 0).map(|n| format!("\u{2193}{n}"));
    match (ahead.map(commits_word), behind) {
        (Some(ahead), Some(behind)) => Some(format!("{ahead} {behind}")),
        (Some(one), None) | (None, Some(one)) => Some(one),
        (None, None) => None,
    }
}

/// The file count, in words, for the row's number column.
///
/// `capped` is GitHub's 300-file limit on the compare, and the `+` is the
/// whole of how this cell says the pair above it is a floor — see
/// [`Tree::capped`]. It is not pluralised away: `300+ files` is the only
/// shape a capped count can take, because the cap is 300.
fn files_word(n: u32, capped: bool) -> String {
    match (n, capped) {
        (n, true) => format!("{n}+ files"),
        (1, false) => "1 file".to_owned(),
        (n, false) => format!("{n} files"),
    }
}

/// The mockup's five-cell `+/−` sparkline, as one `true` per added-cell.
///
/// It is a RATIO and nothing else — five cells split between the additions and
/// the deletions — so it renders exactly wherever `+N −M` does and says
/// nothing the pair beside it does not. #81 asked for it in those words.
///
/// **Empty when there is nothing to divide.** A pull request that added and
/// removed nothing draws no bar at all rather than five blank cells: an empty
/// cell would be a fill with no meaning, and `docs/audit.js`'s indicator walk
/// would measure it as one. That is also why the two painted kinds are the
/// only kinds — the mockup's grey `i.e` filler is a background-painted mark
/// carrying nothing, which is a finding rather than a design.
///
/// Both clamps are the honest half of the rounding: a side with any change at
/// all keeps a cell, so `+84 −1` shows the deletion instead of rounding it
/// away, and `+1 −84` still shows the addition.
fn spark(add: u32, del: u32) -> Vec<bool> {
    let total = u64::from(add) + u64::from(del);
    if total == 0 {
        return Vec::new();
    }
    let mut green = (5 * u64::from(add) + total / 2) / total;
    if add > 0 {
        green = green.max(1);
    }
    if del > 0 {
        green = green.min(4);
    }
    (0..5).map(|i| i < green).collect()
}

/// One row, from the index entry, the ask parked in it and the newest pull
/// request off its branch.
///
/// Its own function because [`code_board`] is a grouping loop and this is a
/// dozen field decisions, four of which (`branch_sub`, `num`, `files`,
/// `total`) are the whole of #81 and #82 and want to be read together rather
/// than found among the bucketing.
///
/// THE SIZE COMES OFF THE TREE AND THE PULL REQUEST IS NO LONGER ASKED FOR
/// ONE. `ChatMeta::stat` is one container-free compare per tree, so the four
/// rows in five that never opened a pull request are measured too — and the
/// pull request keeps the two facts only it has: which number it is and what
/// state it is in. It also keeps `commits` as a FALLBACK, for a manager old
/// enough to send a pull's counts and no stat at all; that arrives as a count
/// with no diffstat beside it, which is honest — they are two measurements and
/// only one of them landed.
fn tree_of(
    meta: &opencode_client::ChatMeta,
    ask: Option<&(String, opencode_client::CodePermission)>,
    pull: Option<&opencode_client::PullRequest>,
    state: TreeState,
    now: i64,
) -> Tree {
    let base = (!meta.base.trim().is_empty()).then(|| format!("from {}", meta.base));
    let stat = meta.stat;
    let capped = stat.is_some_and(|s| s.truncated);
    let files = stat.and_then(|s| s.files);
    // `ahead` FIRST AND `commits` SECOND, and the order is the point rather
    // than a preference. Today they are one number — the manager sends
    // GitHub's `ahead_by` under both names — but `ChatStat` decodes them
    // separately precisely so that a manager which stopped doing that could be
    // seen, and the sentence this row writes is "commits this branch has that
    // its base does not". That is `ahead_by`. `total_commits` in the same slot
    // would put a count on the row that its own `\u{2193}N behind` contradicts.
    let ahead = stat
        .and_then(|s| s.ahead.or(s.commits))
        .or_else(|| pull.and_then(|p| p.commits));
    // TWO clauses and not three, joined by the middot the mockup uses, and the
    // width is why — `moved_word` carries the measurement. Built as a list
    // because either may be missing and both combinations ship against the
    // code fake's own fixtures.
    let sub: Vec<String> = [
        moved_word(ahead, stat.and_then(|s| s.behind)),
        pull.map(crate::code::row_pull_word),
    ]
    .into_iter()
    .flatten()
    .collect();
    Tree {
        id: meta.id.clone(),
        title: if meta.title.trim().is_empty() {
            meta.id.clone()
        } else {
            meta.title.clone()
        },
        branch: (!meta.branch.trim().is_empty()).then(|| meta.branch.clone()),
        base: base.clone(),
        // THE MOCKUP'S FINISHED ROW, `4 commits · merged #124`, plus the one
        // fact neither it nor any earlier route had: how far the base has
        // moved on underneath. The mockup's other second line, `3 commits ·
        // ↑3 ahead`, is one number said twice and is said once here — which is
        // why the arrow that survives is the DOWN one.
        //
        // `from <base>` is what is left when a tree has none of the three, and
        // it is now the early-life case alone: a branch that was never pushed
        // has no compare and no pull request, and the heading directly above
        // the row already says the same words.
        branch_sub: (!sub.is_empty()).then(|| sub.join(" \u{b7} ")).or(base),
        // A CAPPED STAT WITH NO FILE COUNT DRAWS NO PAIR. Everything else
        // about the cap is a `+` on the file count (see `Tree::capped`), and
        // with no count on the row there is nowhere to put it — so the pair
        // would read as a total, and `+77 −33` where the truth is "at least
        // that" is the one shape this column exists to refuse.
        num: stat
            .filter(|s| !s.truncated || files.is_some())
            .and_then(|s| s.diffstat()),
        files,
        capped,
        total: stat.and_then(|s| s.total_diffstat()),
        say: ask
            .map(|(_, p)| p.title.trim().to_owned())
            .filter(|t| !t.is_empty()),
        state,
        awake: meta.is_running(),
        // Guarded against a stamp in the FUTURE, which is a clock skew between
        // this machine and the manager and would otherwise render as "in 3
        // hours". `now` is an `i64` of seconds and `last_active` an `f64` of
        // the same; the cast is scoped to this one comparison and is exact for
        // any epoch second this century.
        age: {
            #[expect(
                clippy::cast_precision_loss,
                reason = "an epoch second is ~2^31, three orders of magnitude \
                          below where f64 stops representing integers exactly"
            )]
            let now = now as f64;
            (meta.last_active > 0.0 && meta.last_active <= now)
                .then(|| crate::state::relative_time_secs(meta.last_active))
        },
    }
}

/// THE CODE HALF'S BOARD: per-repo groups of working trees.
///
/// `now` is a parameter for `sidebar::band_of`'s reason — a function that read
/// the clock could only be checked by a test that also read it.
///
/// `filter` selects rows BEFORE they are grouped, so a group with nothing left
/// in it is never made and every count on a heading describes what is under
/// it. See [`BoardFilter`] for why the set is three.
pub(crate) fn code_board(ctx: &AppCtx, now: i64, filter: BoardFilter) -> Vec<RepoGroup> {
    // The FRONT of each chat's queue, which is what `views::code` already does
    // with the same list: a board row is not the place to work through a
    // backlog, it is the place to say there is one.
    let asks = (ctx.code_permissions)();
    // ONE READ FOR THE WHOLE BOARD, which is `views::code`'s habit with the
    // same map: `plane_pull` is a hash lookup, but the signal behind it is a
    // clone of every pull request the sweep has seen.
    let pulls = (ctx.code_pulls)();

    let mut chats = (ctx.code_chats)();
    // Newest first, `sidebar::code_rows`' own comparator.
    chats.sort_by(|a, b| b.last_active.total_cmp(&a.last_active));

    let mut groups: Vec<RepoGroup> = Vec::new();
    for meta in &chats {
        let repo = meta.repo.trim();
        // The manager can send a chat with no repo at all — the field is
        // `serde(default)`. Bucketed under a name rather than dropped, because
        // a tree missing from the board is worse than one filed oddly.
        let repo = if repo.is_empty() { "no repo" } else { repo };
        let ask = asks.iter().find(|(chat, _)| chat == &meta.id);
        let state = if ask.is_some() {
            TreeState::Waiting
        } else if meta.is_running() {
            TreeState::Awake
        } else {
            TreeState::Asleep
        };
        let keep = match filter {
            BoardFilter::All => true,
            BoardFilter::Waiting => state == TreeState::Waiting,
            BoardFilter::Awake => meta.is_running(),
        };
        if !keep {
            continue;
        }
        // The newest pull request off this branch, or nothing at all. Every
        // number on the row hangs off this one read, and `plane_pull`'s own
        // doc is where the three limits it inherits are written down.
        let tree = tree_of(meta, ask, pulls.plane_pull(&meta.id), state, now);
        if let Some(group) = groups.iter_mut().find(|g| g.repo == repo) {
            group.trees.push(tree);
        } else {
            groups.push(RepoGroup {
                repo: repo.to_owned(),
                base: None,
                awake: 0,
                waiting: 0,
                num: None,
                trees: vec![tree],
            });
        }
    }
    for group in &mut groups {
        // THE GROUP TOTAL IS NOT SUMMED HERE, and that is the point. It is
        // asked of `group_total`, which refuses a group holding a tree no
        // server measured or one whose compare hit the cap — the refusal is a
        // return type rather than a note, so this call site has no argument to
        // make.
        group.num = group_total(&group.trees);
        group.awake = group
            .trees
            .iter()
            .filter(|t| t.state == TreeState::Awake)
            .count();
        group.waiting = group
            .trees
            .iter()
            .filter(|t| t.state == TreeState::Waiting)
            .count();
        // One base or none — see the field.
        let mut bases: Vec<&str> = group
            .trees
            .iter()
            .filter_map(|t| t.base.as_deref())
            .collect();
        bases.sort_unstable();
        bases.dedup();
        group.base = match bases.as_slice() {
            [one] if group.trees.iter().all(|t| t.base.is_some()) => Some((*one).to_owned()),
            _ => None,
        };
    }
    groups
}

// THE LEDE IS GONE, AND IT WAS THE MOCKUP'S OWN THREE SENTENCES.
//
// The owner's call, against a real server: "I don't think this text is really
// necessary. Let's remove it." Recorded as a comment rather than dropped
// silently, because what it deletes is a deliberate divergence from the
// reference — `Lede::opening` carried "Nothing on this side touches a repo."
// verbatim from `10-home-chat.html` — and #148 should hold it as a decision
// rather than as a gap somebody later closes back the other way.
//
// WHAT WENT WITH IT. The only sentence on the screen saying what the Chat half
// is FOR: the plane badge and the segmented control both say "Chat" and neither
// says what that means. And 68px of the column — a 608x44 box plus its 24px
// bottom margin, measured on the captured `desktop-chats` at 1440x860.
//
// The host this half is on comes from the configured URL, which `host_of`
// reduces to a `host:port` pair or `None`. Two things render that value: the
// top band's connection, fed by `mod.rs`'s `plane_host`, and the inspector's
// host row — so nothing on this home itself names the host, and the band
// above it is the one place on screen where it appears.

/// The scheduled recipe worth naming, and how many others there are.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Sched {
    pub name: String,
    pub what: String,
    pub more: usize,
}

/// NOT "Next on this side", and that is the one deviation from the mockup in
/// this block.
///
/// `ScheduledJob` carries `cron`, `last_run` and `job_start_time` and NO
/// next-run field; goose's `schedules/list` does not compute one, and this app
/// cannot — `hour_now` above records that there is no timezone source anywhere
/// in the tree, so a cron expression cannot be turned into a wall-clock "next
/// at 09:30" that would be right for the reader. What IS real is the cadence,
/// which `cron::summary` already says in a sentence, and a run happening right
/// now, which `job_start_time` dates.
///
/// A running job outranks the server's order because it is the only fact on
/// this row that is about this moment.
pub(crate) fn sched_line(ctx: &AppCtx, now: i64) -> Option<Sched> {
    let jobs = (ctx.scheduler.list)().items;
    let live = jobs.iter().filter(|j| !j.paused).count();
    let job = jobs
        .iter()
        .find(|j| j.currently_running)
        .or_else(|| jobs.iter().find(|j| !j.paused))?;
    Some(Sched {
        name: crate::scheduler::title_for(&job.id),
        what: if job.currently_running {
            crate::scheduler::running_for(job.job_start_time.as_deref(), now)
        } else {
            crate::cron::summary(&job.cron)
        },
        more: live.saturating_sub(1),
    })
}

// AND THE FOOTNOTE, on the same call: "this doesn't seem necessary either. We
// can just remove that." Its first sentence was the mockups' too.
//
// THREE THINGS WENT WITH IT, and the first is the one to notice. The column's
// bottom hairline lived on `.home-footnote`'s `border-top`, so the chat home now
// ends at the dashed schedule pill that `margin-top: auto` pushes to the bottom
// edge — a rule with nothing under it would be a line to nowhere, so nothing
// replaces it. The second was the only cross-plane count anywhere on this
// screen: the band's counts are per-half, the segmented control carries none,
// and the sidebar shows one plane's list at a time. The third is 49px, a 712x35
// box plus its 14px top margin.

/// WHAT THE READER WAS LAST DOING, offered back.
///
/// This block was cut once, on the reasoning that the sidebar three inches to
/// the left is already listing the same sessions. That reasoning was wrong and
/// the mockups say so directly: `10-home-chat.html` renders BOTH — twelve rows
/// in `.side` AND three `.crow`s here — because they are not the same row. The
/// sidebar's is a title, a message count and an age, compacted to fit 252px.
/// This one carries the last thing that was actually SAID in the conversation,
/// which is the only piece of real conversation content anywhere on the screen
/// and the thing that makes "pick up where you left off" a question the reader
/// can answer without opening anything.
///
/// Three, not twelve. The sidebar is the index; this is the shortcut, and a
/// shortcut as long as the index is just the index again.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Recent {
    pub id: String,
    pub title: String,
    /// The last message, as the server summarised it. `None` renders no quote
    /// rather than an empty one — a session with nothing said in it is a row
    /// with two lines, not a row with a blank third.
    pub quote: Option<String>,
    /// "6 turns", or `None` where the server sent no count.
    pub turns: Option<String>,
    pub age: Option<String>,
    pub state: RecentState,
}

/// What the row's dot and its trailing word say.
///
/// The same three states `sidebar::Mark` paints, deliberately — a conversation
/// that is streaming is streaming in both columns, and two enums would be two
/// chances for the sidebar and the home screen to disagree about it in the
/// same window. It is a separate type only because this one has a WORD as well
/// as a dot, which a 252px row has no room for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RecentState {
    /// An agent is mid-turn.
    Running,
    /// An agent asked something and is blocked on the answer. Outranks
    /// running, for `sidebar::Mark`'s reason: a question waiting on the reader
    /// is the only one of the three states that is about THEM.
    Waiting,
    Idle,
}

impl RecentState {
    /// The word beside the dot, or `None` for a conversation that is merely
    /// finished — which is most of them, and which needs no label.
    pub(crate) const fn word(self) -> Option<&'static str> {
        match self {
            Self::Running => Some("streaming"),
            Self::Waiting => Some("needs you"),
            Self::Idle => None,
        }
    }

    pub(crate) const fn class(self) -> &'static str {
        match self {
            Self::Running => "recent running",
            Self::Waiting => "recent waiting",
            Self::Idle => "recent",
        }
    }
}

/// The three most recent conversations, newest first.
///
/// `now` is a parameter for `sidebar::band_of`'s reason: a function that read
/// the clock could only be checked by a test that also read it.
pub(crate) fn recent_for(ctx: &AppCtx, now: i64) -> Vec<Recent> {
    /// Three is the mockups' own count, and it is also what fits above the
    /// fold of the 860pt window `src/main.rs:108` opens once the composer and
    /// a section heading are above it. It said 820 until this line was
    /// re-derived against the window the app actually opens; the count does
    /// not move, because the mockups' three is the binding half and a taller
    /// window can only fit more.
    const MOST: usize = 3;

    let running = (ctx.running_sessions)();
    let waiting: std::collections::HashSet<String> = (ctx.goose_pending_permissions)()
        .iter()
        .map(|p| p.session_id.clone())
        .collect();

    let mut sessions = (ctx.sessions)();
    sessions.sort_by_key(|s| {
        std::cmp::Reverse(
            s.updated_at
                .as_deref()
                .and_then(crate::state::rfc3339_to_epoch)
                .unwrap_or(i64::MIN),
        )
    });

    sessions
        .iter()
        .take(MOST)
        .map(|info| Recent {
            id: info.session_id.clone(),
            title: info
                .title
                .clone()
                .filter(|t| !t.trim().is_empty())
                .unwrap_or_else(|| "Untitled chat".to_owned()),
            quote: info
                .last_message_snippet()
                .map(|s| s.trim().to_owned())
                .filter(|s| !s.is_empty()),
            turns: info.message_count().map(|n| {
                if n == 1 {
                    "1 turn".to_owned()
                } else {
                    format!("{n} turns")
                }
            }),
            age: info
                .updated_at
                .as_deref()
                .and_then(crate::state::rfc3339_to_epoch)
                .filter(|stamp| *stamp <= now)
                .map(crate::state::relative_time),
            state: if waiting.contains(&info.session_id) {
                RecentState::Waiting
            } else if running.contains(&info.session_id) {
                RecentState::Running
            } else {
                RecentState::Idle
            },
        })
        .collect()
}

/// One thing the reader could start with that is not a blank prompt.
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct Starter {
    pub name: String,
    /// The server's own one-line description of it. This is what makes a card
    /// worth reading: `.start .s` in the mockups carries "summarises overnight
    /// runs", not the word "recipe". `None` where the server sent none.
    pub description: Option<String>,
    /// "recipe" or "skill" — the word the server uses, so the screen says what
    /// the thing IS rather than inventing a category for it.
    pub kind: &'static str,
    pub icon: &'static str,
    /// Where pressing it goes. The starter does not RUN anything: a recipe
    /// with parameters needs a form, and launching one blind would start a
    /// session against arguments nobody chose. It opens the library screen
    /// that knows how to ask.
    pub tab: crate::state::Tab,
}

/// What the chat half offers to start with, from the server's own lists.
///
/// Capped, because this is a shortcut rather than an index — the Library has
/// the full lists and is one click away. Recipes first: a recipe is a thing
/// to RUN and a skill is a thing the agent knows, so a recipe is the closer
/// answer to "what could I do now".
pub(crate) fn starters_for(ctx: &AppCtx) -> Vec<Starter> {
    const MOST: usize = 4;
    let mut out: Vec<Starter> = (ctx.recipes.list)()
        .items
        .iter()
        .map(|entry| Starter {
            name: entry.recipe.title.clone(),
            description: one_line(&entry.recipe.description),
            kind: "recipe",
            icon: "book",
            tab: crate::state::Tab::Recipes,
        })
        .collect();
    out.extend((ctx.skills.list)().items.iter().map(|skill| Starter {
        name: skill.name.clone(),
        description: one_line(&skill.description),
        kind: "skill",
        icon: "sparkle",
        tab: crate::state::Tab::Skills,
    }));
    out.retain(|s| !s.name.trim().is_empty());
    out.truncate(MOST);
    out
}

/// WHAT THE "WAYS TO START" HEADING SAYS ON ITS TRAILING EDGE.
///
/// `.home-section` is a two-item row — the name of the section on one side,
/// what it holds on the other — and this one shipped with the second item
/// missing, so the two headings on the chat home were asymmetric: one carried
/// a value and one carried nothing. The mockups' own is
/// `<span class="meta">recipes &amp; skills</span>`.
///
/// DERIVED FROM THE CARDS ON SCREEN rather than pasted from the mockup, and
/// the difference shows up on a real server. `starters_for` caps at four with
/// recipes first, so a server with nine recipes and three skills draws four
/// recipe cards — and a heading reading "recipes & skills" over four recipes
/// names a kind the reader cannot see. This says what is actually in the grid
/// underneath it, which is the same rule as the count beside "Pick up where
/// you left off": a section's meta is a fact about that section.
///
/// `None` for an empty list, which the caller never asks about — the section
/// does not render at all without starters. It is `Option` anyway rather than
/// an empty string, because an empty `span` inside a `space-between` row is
/// not nothing: it is a flex item, and it would hold the heading over on the
/// left while looking like a heading that had lost its value.
pub(crate) fn starter_kinds(starters: &[Starter]) -> Option<&'static str> {
    let recipes = starters.iter().any(|s| s.kind == "recipe");
    let skills = starters.iter().any(|s| s.kind == "skill");
    match (recipes, skills) {
        (true, true) => Some("recipes & skills"),
        (true, false) => Some("recipes"),
        (false, true) => Some("skills"),
        (false, false) => None,
    }
}

/// The first line of a description, trimmed, or `None` if there is not one.
///
/// A recipe's description is free text the author wrote and some of them run
/// to a paragraph. A card in a four-across grid has room for one line, and the
/// CSS clamps — but clamping a paragraph mid-sentence reads as a bug, whereas
/// its first line reads as a summary, which is what the author put there.
fn one_line(text: &str) -> Option<String> {
    let line = text.trim().lines().next().unwrap_or("").trim();
    (!line.is_empty()).then(|| line.to_owned())
}

/// WHAT A CHIP OPENS, for the ones that are controls rather than facts.
///
/// `assets/desktop/40-home-chat.css` states the grammar this belongs to and
/// used to state it as a permanent rule: the mockups draw two visual classes in
/// a composer bar — a bordered box with a chevron for a thing you can CHANGE
/// and bare text for a thing you can only READ — and *"every chip this app puts
/// here is the second kind"*. That paragraph named its own expiry: *"the moment
/// either becomes a picker, the bordered form has to come back."* This is that
/// moment (#79, #194), and the form comes back with it.
///
/// FIVE, AND IT WAS THREE. *"Three, and no fourth. The mode belongs to a turn
/// rather than to a session about to exist"* — that was true of a composer
/// that handed the session over to another screen to be created, and #281 is
/// that hand-off going away. A turn is exactly what the arrow now starts, so
/// the mode is a parameter of the thing this row makes; the extension count
/// stays read-only, and the context window stays a fact about a model rather
/// than a choice — #287, and `views::code`'s note on the one route that
/// rewrites it for the mechanism.
///
/// The two model entries are not one entry used twice. They read different
/// catalogues off different servers — goose's `config_options` against the
/// manager's `ModelInfo` list — and the sheets they open share nothing but
/// [`ChoicePickerSheet`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Pick {
    /// The chat half's model, chosen before the session exists. #194.
    Model,
    /// The code half's repo, out of the manager's allowlist. #79.
    Repo,
    /// The ref the working tree's own branch is cut from. #79.
    Base,
    /// The code half's model. #281 — and the one `can_start` refuses without.
    CodeModel,
    /// What the first turn runs as. #281.
    Mode,
}

impl Pick {
    /// The control's accessible name — what `views::press` locates it by, and
    /// the only name it has once the face is a value and a chevron.
    ///
    /// [`Self::Model`] and [`Self::CodeModel`] answer the same word, and that
    /// is not a collision: they are one word to the reader, on two screens
    /// that are never on at once, and a "Code model" nobody asked for would be
    /// the app explaining its own plumbing.
    pub(crate) const fn title(self) -> &'static str {
        match self {
            Self::Model | Self::CodeModel => "Model",
            Self::Repo => "Repository",
            Self::Base => "Base branch",
            Self::Mode => "Mode",
        }
    }
}

/// One fact under the composer, said in as few characters as it takes.
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct Chip {
    pub text: String,
    /// Set where the value is an address or an identifier rather than a word —
    /// a host, a path, a model reference. Those are things you COMPARE
    /// character by character, and a proportional face makes that harder for
    /// no gain. It is the one place this shell reaches for `--font-mono`.
    pub mono: bool,
    /// What pressing it opens, or `None` for a fact. A fact is a `span`; a
    /// control is a `button` wearing `.picker`.
    pub pick: Option<Pick>,
    /// A leading glyph, and only the controls have one — it is what the
    /// mockups' `.picker` puts in front of the value, and what tells two
    /// bordered boxes apart at a glance before either is read.
    pub icon: Option<&'static str>,
    /// The send button is waiting on this one — design rule 8, state is a dot,
    /// and the same amber dot the list puts on a chat that is waiting on you.
    ///
    /// It exists because a disabled arrow says nothing about WHICH of the
    /// controls beside it is why, which is the objection #79 declined the
    /// one-step send over. Only ever true of [`Pick::CodeModel`] today; it is a
    /// field rather than a `matches!` at the render because the question is
    /// "is this value still missing", and the day a second parameter becomes
    /// required the answer belongs where the chip is built.
    pub needed: bool,
}

impl Chip {
    /// A thing you can only read.
    const fn fact(text: String, mono: bool) -> Self {
        Self {
            text,
            mono,
            pick: None,
            icon: None,
            needed: false,
        }
    }

    /// A thing you can change.
    const fn control(text: String, pick: Pick, icon: Option<&'static str>) -> Self {
        Self {
            text,
            mono: false,
            pick: Some(pick),
            icon,
            needed: false,
        }
    }

    /// A thing you can change and the arrow is waiting for.
    ///
    /// Not `const`, unlike the two above it: a struct update expression drops
    /// the fields it did not move out of the base, and dropping a `String` is
    /// a destructor, which a const function may not run.
    fn wanted(text: String, pick: Pick, icon: Option<&'static str>) -> Self {
        Self {
            needed: true,
            ..Self::control(text, pick, icon)
        }
    }
}

/// What the composer knows about the session it is about to start.
///
/// The mockup's row is `Opus 5 · goose server · tail-mini:3285 · 7 extensions
/// · 1M context · $0.41 today`. Five of those six have a source here; the
/// spend does not, and no cost figure exists on either wire, so it is absent
/// rather than zeroed.
///
/// **THE HOST IS NOT ON THE ROW ANY MORE, AND THAT IS #287.** It was the
/// widest chip on it and the one fact that never changes between sessions.
/// The owner's words: *"the url doesn't need to be here."*
///
/// MEASURED, on the owner's own four chips — `Claude Opus 4.5`,
/// `ai-brain.tail5ac550.ts.net:3284`, `19 extensions`, `1.0M context` —
/// rendered against the sheet list `docs/audit.js` builds. The host is
/// **214.6px of a 534.1px row**. At 1440x860 that row fits either way and
/// nothing was being lost; where it was being lost is the three sizes at which
/// both side columns are up and `.home-chips` is 266px, and there the scroller
/// held 290px out of sight before and holds 60px after.
///
/// WHAT IT WAS DOING THERE IS REAL AND IS NOW THE BAND'S ALONE. This is a
/// two-server app and the normal state today is a brain on one half and a
/// local fake on the other, so "which server does the next message go to" is a
/// question the composer was answering. It is answered one line up:
/// `mod.rs`'s `PlaneConn` picks its host BY PLANE (`plane_host`), so the band
/// above this screen already reads `goose 1.46.0 ai-brain.tail5ac550.ts…` on
/// the Chat half and `127.0.0.1:4399` on the Code half. Said twice, 60px
/// apart, the second one was costing the controls their width.
///
/// It goes from BOTH halves, because it was the same chip on both —
/// `97-home-code.css` gives `.home-dock` no chip row of its own — and a rule
/// that removed it from one would be the two composers drifting.
///
/// The separator cannot be left stranded by the removal, which #230 is the
/// reason to check rather than assume: `.home-chip:not(.picker) +
/// .home-chip:not(.picker)::before` hangs the middot off the SECOND of a pair,
/// so a chip that goes takes its own leading separator with it and can never
/// leave a trailing one.
///
/// The context size took two tries. It was called sourceless on the strength
/// of a comment saying `Usage` is tokens in and out; it is
/// `(used, context limit)`, so the limit is exactly the mockup's "1M context"
/// and `views::chat::format_tokens` already knows how to say it. It appears
/// only once a `usage_update` has arrived, which is honest: before the first
/// turn the app genuinely does not know the window, and a guessed 200k would
/// be the wrong kind of confident.
/// `picked` is what the reader chose on this screen and the server has not been
/// told about yet — the chat half's model, which cannot be written through
/// [`crate::state::set_config_option`] because that needs a session that does
/// not exist. It outranks `current_value` for exactly as long as that is true.
pub(crate) fn compose_chips(ctx: &AppCtx, plane: Plane, picked: Option<&str>) -> Vec<Chip> {
    let mut out = Vec::new();
    match plane {
        Plane::Chat => {
            let option = (ctx.config_options)()
                .iter()
                .find(|o| o.config_id == "model")
                .cloned();
            // THE MODEL IS A CONTROL NOW, and only where choosing would decide
            // something: `is_adjustable` is false for a one-value select, and
            // offering that as a menu is design rule 11's control that does
            // nothing. With no option at all — a cold launch, before any
            // session has said what the agent offers — there is no chip, which
            // is what shipped and stays true.
            let adjustable = option.as_ref().is_some_and(ConfigOption::is_adjustable);
            let label = picked
                .map(|value| model_label(value, option.as_ref()))
                .or_else(|| {
                    option
                        .as_ref()
                        .and_then(ConfigOption::current_label)
                        .map(str::to_owned)
                });
            if let Some(label) = label {
                out.push(if adjustable {
                    Chip::control(label, Pick::Model, None)
                } else {
                    Chip::fact(label, false)
                });
            }
            let loaded = (ctx.extensions.list)().items.len();
            if loaded > 0 {
                out.push(Chip::fact(format!("{loaded} extensions"), false));
            }
            if let Some((_, limit)) = (ctx.usage)().filter(|(_, limit)| *limit > 0) {
                out.push(Chip::fact(
                    format!("{} context", crate::views::chat::format_tokens(limit)),
                    true,
                ));
            }
        }
        Plane::Code => {
            // WHERE THE TREE GETS CUT, as two controls — #79. They lead the row
            // because they are the only two facts on it the reader decides, and
            // because the send button below cannot act on the sentence without
            // them: `views::code::can_start` wants a repo before it wants
            // anything else.
            //
            // Keep the sheet reachable when the initial request needs a retry.
            let where_ = (ctx.new_where)();
            let has_repos = !(ctx.code_repos)().is_empty();
            if has_repos || (ctx.code_repos_status)() != crate::code::PickerStatus::Idle {
                out.push(Chip::control(
                    if where_.repo.is_empty() {
                        Pick::Repo.title().to_owned()
                    } else {
                        crate::views::code::repo_chip_label(&where_.repo).to_owned()
                    },
                    Pick::Repo,
                    Some("repo"),
                ));
            }
            if has_repos {
                out.push(Chip::control(
                    crate::views::code::branch_chip_label(where_.base_branch.as_deref()).to_owned(),
                    Pick::Base,
                    Some("git-branch"),
                ));
            }
        }
    }
    out
}

/// Whether the composer is showing the controls that make its sentence
/// startable — #281.
///
/// A function so the rule is one line with a name rather than a condition
/// spelled out at the render, and so both of its halves can be checked: the
/// argument for each is on `HomeCompose`'s `open` signal, and the half that
/// cannot be got wrong quietly is `!draft.trim().is_empty()`. A composer
/// holding a sentence is a session about to be created, `can_start` refuses
/// without a model, and a disabled arrow over a row with no model picker on it
/// is a refusal with no reason on screen.
fn composer_open(plane: Plane, focused: bool, draft: &str) -> bool {
    plane == Plane::Code && (focused || !draft.trim().is_empty())
}

/// THE TWO CONTROLS THE ARROW IS WAITING FOR, and only while the composer is
/// expanded — #281.
///
/// Separate from [`compose_chips`] because it answers a different question.
/// That one is *what will this session be*, and every entry has a value
/// already; this one is *what has still to be decided before it can exist*,
/// and the model's whole point is that it may not have one. Concatenated in
/// this order at the render, which is the mockup's: what the tree is cut from,
/// then what runs on it.
///
/// EMPTY WHEN COLLAPSED, rather than hidden by a rule. A picker that exists in
/// the DOM behind `display: none` is still in the tab order of some engines and
/// still in `docs/audit.js`'s walk, and the composer's collapsed state is a
/// claim about what is on screen.
///
/// The mode is not gated on the agent list having arrived, and the model is not
/// gated on the catalogue: both are fetched by the press that opens their
/// sheet, so a chip that waited for its list would be a control that appears
/// only after you have used it.
fn start_chips(
    ctx: &AppCtx,
    expanded: bool,
    model: Option<&str>,
    agent: Option<&str>,
) -> Vec<Chip> {
    if !expanded {
        return Vec::new();
    }
    let agents = (ctx.code_agents)();
    // Resolved once and used for both the face and the glyph, which is
    // `CodeNewView`'s own rule: reading the signal raw in one place and
    // `resolve_agent` in the other is how a chip came to say `Build` on a
    // server whose list has no `build`.
    let resolved = opencode_client::resolve_agent(agent, &agents);
    vec![
        // `Model` before a choice, which is the one place a chip in this app
        // may name its own control rather than a value — there is nothing true
        // to say yet and the control IS the thing being asked for.
        if model.is_none() {
            Chip::wanted(
                crate::views::code::new_model_label(None, &[]),
                Pick::CodeModel,
                None,
            )
        } else {
            Chip::control(
                crate::views::code::new_model_label(model, &(ctx.code_models)()),
                Pick::CodeModel,
                None,
            )
        },
        Chip::control(
            crate::views::code::code_mode_label(resolved),
            Pick::Mode,
            Some(crate::views::session_settings::mode_icon(
                resolved.unwrap_or(opencode_client::DEFAULT_AGENT),
            )),
        ),
    ]
}

/// A model reference as the catalogue names it, or the reference itself.
///
/// [`ConfigOption::current_label`] does exactly this for the value the SERVER
/// holds, and cannot be asked about one it has not been told yet — which is
/// every model picked on the home screen, right up until the session exists.
fn model_label(value: &str, option: Option<&ConfigOption>) -> String {
    option
        .and_then(|o| o.options.iter().find(|c| c.value == value))
        .map_or(value, |c| c.name.as_str())
        .to_owned()
}

/// The host and port out of a configured URL, or `None` if there is not one.
///
/// The scheme and any path are dropped: what identifies the server on a
/// tailnet is the name and the port, and `https://` in front of it is six
/// characters of a chip that has about thirty.
pub(crate) fn host_of(url: &str) -> Option<String> {
    let rest = url
        .trim()
        .split_once("://")
        .map_or_else(|| url.trim(), |(_, rest)| rest);
    let host = rest.split(['/', '?']).next().unwrap_or("");
    (!host.is_empty()).then(|| host.to_owned())
}

/// Now's hour, local. Split out so the component has one clock and everything
/// above it has none.
fn hour_now() -> u32 {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    // UTC. The app has no timezone source — no `chrono`, no `libc` binding —
    // and inventing one would be a dependency for a salutation. Written down
    // because it IS wrong for anyone far from UTC, and it is the kind of wrong
    // that looks like a bug rather than a limitation.
    u32::try_from((secs / 3_600) % 24).unwrap_or(0)
}

/// DIAL THE CODE GATEWAY ON ARRIVAL.
///
/// Its own component with nothing to render, because MOUNTING is the trigger
/// and a `use_effect` on `Home` could not be. `Home` is one component for both
/// halves, so switching plane changes a PROP rather than remounting — and a
/// `use_effect` does not re-run for a prop, only for a signal it read. Worse,
/// the first draft read `plane` before it read `code_conn` and returned early
/// on the chat half, so it subscribed to nothing at all and could never re-run
/// for any reason. Measured: the Code plane sat at "Not connected" with the
/// gateway answering, and the mock server's log had not one request in it.
///
/// `use_hook` and not `use_effect`, which is `views::code::CodeSessionsView`'s
/// own shape for the same job, down to the two guards: nothing to do if a
/// client already exists, and nothing to dial if no gateway is configured.
#[component]
fn CodeDial() -> Element {
    let ctx = crate::state::use_app_ctx();
    use_hook(|| {
        if ctx.code_client.peek().is_none()
            && !ctx.settings.peek().code_server_url.trim().is_empty()
        {
            spawn_forever(async move {
                if crate::code::code_connect(&ctx).await {
                    crate::code::start_code_poll(&ctx);
                }
            });
        }
    });
    rsx! {}
}

/// What is inside a count tile, whichever element is carrying it.
///
/// A component rather than a copy, because #203 turns three of the five tiles
/// into `button`s and leaves two as `div`s: written twice, the three class
/// names inside would be two places to rename, and
/// `every_class_the_desktop_shell_renders_is_in_the_captured_store` counts a
/// literal it finds in either.
#[component]
fn TileFace(tile: Tile) -> Element {
    rsx! {
        div { class: "home-tile-value", "{tile.value}" }
        div { class: "home-tile-label", "{tile.label}" }
        if let Some(sub) = tile.sub {
            div { class: "home-tile-sub", "{sub}" }
        }
    }
}

/// The plane's home screen.
///
/// Its own component rather than rsx inside `AppShell`, for `SidebarList`'s
/// reason: `AppShell` calls `dioxus::desktop::window()` and cannot be mounted
/// in a test, and this reads `AppCtx` and nothing else.
#[component]
pub(crate) fn Home(plane: Plane) -> Element {
    let ctx = crate::state::use_app_ctx();

    let connected = match plane {
        Plane::Chat => (ctx.conn)().is_connected(),
        Plane::Code => (ctx.code_conn)().is_connected(),
    };
    let count = match plane {
        Plane::Chat => (ctx.sessions)().len(),
        Plane::Code => (ctx.code_chats)().len(),
    };

    // WHICH SLICE OF THE BOARD THE TILES ARE ASKING FOR — #203.
    //
    // The screen's own signal and not `AppCtx`'s, deliberately: it is a view
    // of a list rather than a fact about the plane, and leaving the shell
    // resets it, which is the right answer to "I filtered to `waiting`, went
    // and answered it, and came back".
    let mut want = use_signal(BoardFilter::default);
    let tiles = if plane == Plane::Code {
        code_tiles(&ctx)
    } else {
        Vec::new()
    };
    // A FILTER WHOSE COUNT HAS FALLEN TO ZERO IS NOT A FILTER, and this is
    // read rather than written back, because writing a signal during a render
    // is how a render loop starts. Reachable without any race: filter to
    // `waiting on you`, answer the last ask in another window, and the poll
    // empties the queue under a board that would otherwise show nothing at
    // all with no way back.
    let filter = match want() {
        BoardFilter::All => BoardFilter::All,
        other => {
            if tiles.iter().any(|t| t.press() == Some(other)) {
                other
            } else {
                BoardFilter::All
            }
        }
    };

    let starters = if plane == Plane::Chat {
        starters_for(&ctx)
    } else {
        Vec::new()
    };
    let recent = if plane == Plane::Chat {
        recent_for(&ctx, crate::state::now_secs())
    } else {
        Vec::new()
    };

    // THIS SCREEN FETCHES WHAT IT SHOWS, and until now it did not.
    //
    // `starters_for` reads `ctx.recipes.list` and `ctx.skills.list`, and the
    // only things that ever filled those were `RecipesView` and `SkillsView`'s
    // own mount effects — so "Ways to start" appeared only after the reader had
    // visited the Library, which is precisely the click the section exists to
    // save. Same for the extensions chip. On a cold launch the captured home
    // screen rendered a placeholder comment where the section should be.
    //
    // Reactive rather than a one-shot, and the reason is `RecipesView`'s
    // verbatim: the fetch is worth starting the moment there is a connection to
    // make it over, including one that arrives after this screen is already up
    // — which on the desktop is the common case, because the home screen is
    // what the window opens on.
    //
    // THE SCHEDULER IS ON THIS LIST NOW, and it was the last block on the
    // screen that was code nobody could reach. `sched_line` reads
    // `ctx.scheduler.list`, and the only writer of that signal is
    // `scheduler::ensure_loaded`, called from exactly one place in `src/` —
    // `views::scheduler`'s own mount. So the dashed row at the bottom of this
    // column appeared only once the reader had been to Library -> Scheduler in
    // that process, which is precisely the click the row exists to save. It is
    // the same defect the paragraph above records for "Ways to start", one
    // block further down the page, and it survived that fix because the fix
    // listed the signals it knew about rather than the ones this screen reads.
    //
    // THE SIGNAL IS READ BEFORE THE PROP, and that is load-bearing rather than
    // tidy. A `use_effect` subscribes to what it actually READS, and `plane`
    // is a prop: `plane == Plane::Chat && (ctx.conn)()…` short-circuits on the
    // code half, so on a window that opened there the closure subscribed to
    // NOTHING and could never run again — including after the reader switched
    // to Chat, because `Home` is one component for both halves and a prop
    // change is not a signal change. `CodeDial` below carries the same lesson
    // in its own words, measured: "it subscribed to nothing at all and could
    // never re-run for any reason". Reading `conn` unconditionally is what
    // keeps the connection arriving under an already-open screen a trigger.
    use_effect(move || {
        let connected = (ctx.conn)().is_connected();
        if plane == Plane::Chat && connected {
            crate::recipes::refresh(&ctx);
            crate::skills::ensure_loaded(&ctx);
            crate::scheduler::ensure_loaded(&ctx);
            let ctx = ctx;
            spawn(async move { crate::extensions::refresh(&ctx).await });
        }
    });

    rsx! {
        // `home-code` ON THE `main` THAT ALREADY CARRIES `home` — #76, and the
        // whole of it. Seven rules in `assets/desktop/97-home-code.css` have
        // been correct and emitted by nothing since `c5db8a0`: the code half
        // wore the chat half's geometry because it had no class of its own to
        // hang a rule on, and no CSS could fix that.
        //
        // TWO TOP-LEVEL BRANCHES, and it is the shape rather than a preference.
        // The mockup's code home is three rows — a board that scrolls, and a
        // composer welded to the bottom edge that never does — and the chat
        // home is one column with the composer THIRD. rsx has no conditional
        // wrapper, so the composer is a component (`HomeCompose`) and each half
        // says where it goes. What the two branches share is the shape this
        // file's header names: a thing you type into, and what you might pick
        // up. They never shared an order.
        main {
            class: if plane == Plane::Code { "scroll home home-code" } else { "scroll home" },
            div { class: "home-inner",
                if plane == Plane::Code {
                    // THE BOARD IS ITS OWN SCROLL REGION, which is what the
                    // dock is for: with nine trees the column measured 1133px
                    // in an 826px pane and the last working-tree row sat 307px
                    // below the fold, while the box you type into was the first
                    // thing on screen. Now the rows scroll under a composer
                    // that does not move.
                    div { class: "home-board",
                        // THE CODE HALF HAS TO DIAL ITSELF, and nothing on the
                        // desktop ever did: `views::code::CodeSessionsView` is
                        // the only thing in the app that calls `code_connect`,
                        // and this shell renders `Home` where that view would
                        // be. So the board, the sidebar's tree list and every
                        // tile read an empty `code_chats` forever, with the
                        // standing line correctly reporting a socket nobody had
                        // tried to open.
                        CodeDial {}
                        // Disconnected, the reason — and on this half the sheet
                        // draws it as the amber banner `.home-code
                        // .home-standing` has been holding for it, rather than
                        // as 22px of grey body text.
                        if !connected {
                            p { class: "home-standing", "{standing(plane, connected, count)}" }
                        }
                        // THREE OF THE FIVE PRESS, AND TWO DO NOT — #203, and
                        // the split is the answer rather than a shortfall.
                        // The issue asked honestly what each tile could go to
                        // and found two with no destination; `Tile::filter`
                        // carries which is which and says why. A `button`
                        // where a `div` was costs no class name, so what the
                        // capture gate sees added here is nothing — the
                        // pressed state travels on `aria-pressed`, which is
                        // also the attribute a screen reader needs.
                        //
                        // NO FILL ON HOVER OR ON PRESS, and that is measured
                        // rather than taste: `40-home-chat.css` records that
                        // `--text-secondary` on `--surface-card` is 4.64:1 in
                        // light and that `--surface-raise` would take
                        // `.home-tile-label` to 4.01 and fail the text walk.
                        // The whole treatment is therefore an edge.
                        div { class: "home-tiles",
                            for tile in tiles {
                                if let Some(pick) = tile.press() {
                                    button {
                                        key: "{tile.label}",
                                        class: if tile.urgent {
                                            "home-tile urgent"
                                        } else if tile.live {
                                            "home-tile live"
                                        } else {
                                            "home-tile"
                                        },
                                        "aria-pressed": if filter == pick { "true" } else { "false" },
                                        // Pressing the engaged one clears it,
                                        // which is what a toggle is: there is
                                        // no other affordance on this screen
                                        // for "show me all of them again"
                                        // except the `working trees` tile,
                                        // and that one IS this gesture.
                                        onclick: move |_| {
                                            want.set(
                                                if filter == pick { BoardFilter::All } else { pick },
                                            );
                                        },
                                        TileFace { tile: tile.clone() }
                                    }
                                }
                                if tile.press().is_none() {
                                    div {
                                        key: "{tile.label}",
                                        class: if tile.urgent {
                                            "home-tile urgent"
                                        } else if tile.live {
                                            "home-tile live"
                                        } else {
                                            "home-tile"
                                        },
                                        TileFace { tile: tile.clone() }
                                    }
                                }
                            }
                        }

                        // THE BOARD: what is actually in each repo. Every child
                        // of a row is a span — the mockup puts an "Answer"
                        // button on three of its six rows, and a button inside a
                        // button makes the parser hoist the inner one, which
                        // re-parents everything after it. That shape produced
                        // 1600 audit findings the one time it shipped here. The
                        // whole row is the target and it opens the chat, where
                        // the permission modal offers the same two answers with
                        // the ask beside them.
                        for group in code_board(&ctx, crate::state::now_secs(), filter) {
                            div { key: "{group.repo}", class: "repo-group",
                                div { class: "repo-head",
                                    Icon { name: "repo" }
                                    span { class: "repo-head-name", "{group.repo}" }
                                    span { class: "repo-head-base",
                                        if let Some(base) = group.base.clone() {
                                            "{base} \u{b7} {group.trees.len()} trees"
                                        } else {
                                            "{group.trees.len()} trees"
                                        }
                                    }
                                    span { class: "repo-head-facts",
                                        if group.waiting > 0 {
                                            span { class: "warn", "{group.waiting} waiting" }
                                        }
                                        if group.awake > 0 {
                                            span { class: "live", "{group.awake} awake" }
                                        }
                                        // THE MOCKUP'S `+108 −30`, and it is
                                        // answerable for most headings now
                                        // that every tree is compared rather
                                        // than only the ones with a pull
                                        // request. See `RepoGroup::num`: one
                                        // tree in the group that no server
                                        // measured, or one whose compare hit
                                        // the cap, and `group_total` answers
                                        // nothing — this slot cannot carry a
                                        // figure nobody sent.
                                        if let Some((add, del)) = group.num {
                                            span { class: "repo-head-num",
                                                span { class: "tree-add", "+{add}" }
                                                " "
                                                span { class: "tree-del", "\u{2212}{del}" }
                                            }
                                        }
                                    }
                                }
                                for tree in group.trees {
                                    button {
                                        key: "{tree.id}",
                                        class: tree.state.class(),
                                        title: "{tree.title}",
                                        // Enter the plane first —
                                        // `open_code_chat` sets `code_screen`
                                        // and not `tab`, and `nav::current`
                                        // reads the tab first. The bug
                                        // `sidebar.rs` writes up at length.
                                        onclick: {
                                            let id = tree.id.clone();
                                            move |_| {
                                                (crate::nav::primary(Plane::Code).go)(&ctx);
                                                if let Some(meta) =
                                                    (ctx.code_chats)().iter().find(|c| c.id == id)
                                                {
                                                    crate::code::open_code_chat(&ctx, meta.clone());
                                                }
                                            }
                                        },
                                        // `role="img"` IS LOAD-BEARING AND IS
                                        // NOT DECORATION. A bare `<span>` maps
                                        // to `role=generic`, and ARIA 1.2 lists
                                        // `aria-label` as PROHIBITED on that
                                        // role — a conforming user agent is
                                        // expected to ignore it, so the word
                                        // below could reach no assistive
                                        // technology at all. Chromium honours
                                        // it anyway (`role=generic
                                        // name="waiting on you"
                                        // from=["relatedElement","attribute"]`,
                                        // measured over this board with
                                        // `Accessibility.getFullAXTree`), which
                                        // is repair behaviour by one engine and
                                        // not a guarantee; this app ships on
                                        // WebKit. `img` permits a name, and it
                                        // is what this element is: an 8px mark
                                        // whose whole content is a state.
                                        //
                                        // IT IS NOT BELT AND BRACES. Below a
                                        // 476px board `97-home-code.css` drops
                                        // `.tree-state` — 13 of the 36 cells
                                        // `docs/audit.js` walks — on the
                                        // strength of this label surviving, so
                                        // in those cells it is the only place
                                        // the word exists.
                                        span {
                                            class: "tree-mark",
                                            role: "img",
                                            "aria-label": tree.state.word(),
                                        }
                                        span { class: "tree-text",
                                            span { class: "tree-title", "{tree.title}" }
                                            if let Some(say) = tree.say.clone() {
                                                span { class: "tree-say q", "{say}" }
                                            }
                                        }
                                        span { class: "tree-branch",
                                            if let Some(branch) = tree.branch.clone() {
                                                span { class: "tree-branch-name", "{branch}" }
                                            }
                                            // `4 commits · ↓7 behind · #121
                                            // open`, in whatever subset of
                                            // the three a server measured,
                                            // and `from main` for the tree
                                            // that was never pushed — #82.
                                            // Same class, same geometry; what
                                            // changed is that the count no
                                            // longer waits for somebody to
                                            // open a pull request first.
                                            if let Some(sub) = tree.branch_sub.clone() {
                                                span { class: "tree-branch-base", "{sub}" }
                                            }
                                        }
                                        // THE 84px COLUMN THE ROW HAS NEVER
                                        // HAD — #81. Emitted whether or not
                                        // it has anything in it, because it
                                        // is a grid cell: an unmeasured tree
                                        // that skipped its `span` would slide
                                        // its state and its age one column
                                        // left and the board would stop
                                        // lining up.
                                        span { class: "tree-num",
                                            if let Some((add, del)) = tree.num {
                                                span { class: "tree-add", "+{add}" }
                                                " "
                                                span { class: "tree-del", "\u{2212}{del}" }
                                            }
                                            // TWO LINES AND NOT THREE, and it
                                            // is measured: the file count on
                                            // a line of its own took this
                                            // cell to 51px inside a row whose
                                            // other columns are 38, so every
                                            // measured row stood 13px taller
                                            // than every unmeasured one and
                                            // the board went ragged. The
                                            // count and the sparkline share
                                            // the second line and every row
                                            // is 60px again.
                                            if tree.num.is_some() || tree.files.is_some() {
                                                span { class: "tree-sub",
                                                    if let Some(files) = tree.files {
                                                        span { class: "tree-files",
                                                            {files_word(files, tree.capped)}
                                                        }
                                                    }
                                                    if let Some((add, del)) = tree.num {
                                                        span { class: "tree-bars",
                                                            for (i, on) in spark(add, del).into_iter().enumerate() {
                                                                i {
                                                                    key: "{i}",
                                                                    class: if on {
                                                                        "tree-bar tree-add"
                                                                    } else {
                                                                        "tree-bar tree-del"
                                                                    },
                                                                }
                                                            }
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                        span { class: "tree-state", {tree.state.word()} }
                                        if let Some(age) = tree.age.clone() {
                                            span { class: "tree-age", "{age}" }
                                        }
                                    }
                                }
                            }
                        }
                    }

                    // WELDED TO THE BOTTOM EDGE, and LAST. `flex: 0 0 auto`
                    // over a board that takes the slack, which is the mockup's
                    // three-row `.main`. On the chat half the composer is third
                    // in one scrolling column; here it is a region.
                    div { class: "home-dock",
                        HomeCompose { plane }
                    }
                } else {
                    // NO GREETING ON THE CODE HALF, which is why this is inside
                    // the chat branch rather than guarded. The mockup has none
                    // — that side opens on a board, because what a working tree
                    // is doing is the question, and `hour_now` is UTC and says
                    // so.
                    h1 { class: "home-greeting", "{part_of_day(hour_now())}." }
                    // ONE SENTENCE UNDER THE GREETING, AND ONLY WHEN IT IS OWED.
                    //
                    // This was the `else` of the lede's `if let`; with the lede
                    // gone it stands on its own, and the branch it lost is the
                    // decision #200 left open. CONNECTED, BOTH HALVES SAY
                    // NOTHING HERE, which was already the code half's rule and
                    // its reason carries over: the tiles and the board are that
                    // half's standing line, and on this one the count is on the
                    // section heading three inches down — `.home-section-meta`
                    // reads "12 threads" beside "Pick up where you left off". A
                    // sentence here would be the same number said twice, which
                    // is what the owner called unnecessary. Disconnected, both
                    // halves still owe the reader the reason, and nothing else
                    // on the screen gives it.
                    if !connected {
                        p { class: "home-standing", "{standing(plane, connected, count)}" }
                    }

                    // THE COMPOSER IS THE NEW-SESSION AFFORDANCE, which is why
                    // the sidebar's New button hides while this is on screen.
                    // The owner's words: "I don't think we need a new chat
                    // button when the big chat box is visible in the middle."
                    HomeCompose { plane }

                    // PICK UP WHERE YOU LEFT OFF.
                    //
                    // See `Recent` for why this is here after being cut once.
                    // The short version: the sidebar's row and this one are not
                    // the same row, and the mockups render both.
                    if !recent.is_empty() {
                        div { class: "home-recent",
                            h2 { class: "home-section",
                                "Pick up where you left off"
                                span { class: "home-section-meta",
                                    {
                                        let n = (ctx.sessions)().len();
                                        if n == 1 { "1 thread".to_owned() } else { format!("{n} threads") }
                                    }
                                }
                            }
                            for row in recent {
                                button {
                                    key: "{row.id}",
                                    class: row.state.class(),
                                    title: "{row.title}",
                                    // The sidebar row's sequence, and it has to
                                    // be this order: `open_session` sets
                                    // `screen`, not `tab`, and `nav::current`
                                    // reads the tab first — so a row pressed
                                    // from any other destination would open a
                                    // session the window was not looking at.
                                    // Entering the plane first is what makes the
                                    // press land.
                                    onclick: {
                                        let id = row.id;
                                        move |_| {
                                            (crate::nav::primary(Plane::Chat).go)(&ctx);
                                            // Looked up rather than carried:
                                            // `Recent` is what the row DRAWS,
                                            // and `open_session` needs the whole
                                            // `SessionInfo` — its cwd, its kind,
                                            // the fields a summary has no
                                            // business holding a stale copy of.
                                            if let Some(info) =
                                                (ctx.sessions)().iter().find(|s| s.session_id == id)
                                            {
                                                crate::state::open_session(&ctx, info.clone());
                                            }
                                        }
                                    },
                                    span { class: "recent-dot" }
                                    span { class: "recent-text",
                                        span { class: "recent-title", "{row.title}" }
                                        if let Some(quote) = row.quote.clone() {
                                            span { class: "recent-quote", "{quote}" }
                                        }
                                    }
                                    span { class: "recent-facts",
                                        if let Some(turns) = row.turns.clone() {
                                            span { class: "recent-fact", "{turns}" }
                                        }
                                        if let Some(word) = row.state.word() {
                                            span { class: "recent-state", "{word}" }
                                        } else if let Some(age) = row.age.clone() {
                                            span { class: "recent-fact", "{age}" }
                                        }
                                    }
                                }
                            }
                        }
                    }

                    // WAYS TO START, and only on the chat half.
                    //
                    // Recipes and skills are the two things this half can begin
                    // with that are not a blank prompt, and the sidebar keeps
                    // them behind the Library disclosure — so this is the one
                    // place they are visible without a click. Named from the
                    // server's own list rather than invented.
                    if !starters.is_empty() {
                        div { class: "home-starters",
                            h2 { class: "home-section",
                                "Ways to start"
                                if let Some(kinds) = starter_kinds(&starters) {
                                    span { class: "home-section-meta", "{kinds}" }
                                }
                            }
                            div { class: "home-starter-grid",
                                for starter in starters {
                                    button {
                                        key: "{starter.kind}-{starter.name}",
                                        class: "home-starter",
                                        title: "{starter.name}",
                                        onclick: move |_| {
                                            let mut tab = ctx.tab;
                                            tab.set(starter.tab);
                                        },
                                        Icon { name: starter.icon }
                                        span { class: "home-starter-text",
                                            span { class: "home-starter-name", "{starter.name}" }
                                            // The taxonomy word AND the
                                            // sentence, in that order and
                                            // separated by a middot — the
                                            // mockups' own "recipe · summarises
                                            // overnight runs". The word alone
                                            // was the whole second line, which
                                            // told the reader what the card IS
                                            // and nothing about what it would
                                            // do.
                                            span { class: "home-starter-kind",
                                                "{starter.kind}"
                                                if let Some(what) = starter.description.clone() {
                                                    span { class: "home-starter-what", " · {what}" }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }

                    // THE BLOCK THAT CLOSES THE CHAT COLUMN, and it is one now
                    // rather than two. The mockups end with a dashed schedule
                    // row pushed to the bottom and a hairline footnote under it;
                    // the footnote is the owner's cut (#200), so the pill on the
                    // column's bottom edge is the whole ending. `margin-top:
                    // auto` in `40-home-chat.css` is what puts it there, and
                    // that only works because `.home-inner` is
                    // `min-height: 100%`.
                    if let Some(sched) = sched_line(&ctx, crate::state::now_secs()) {
                        button {
                            class: "home-sched",
                            title: "Open the scheduler",
                            onclick: move |_| {
                                let mut tab = ctx.tab;
                                tab.set(crate::state::Tab::Scheduler);
                            },
                            Icon { name: "clock" }
                            span { class: "home-sched-name", "{sched.name}" }
                            span { class: "home-sched-what", "{sched.what}" }
                            if sched.more > 0 {
                                span { class: "home-sched-more", "+{sched.more} more" }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// THE THING YOU TYPE INTO, on either half.
///
/// Its own component because #76 moved it: the chat home renders it third, in
/// one scrolling column, and the code home renders it LAST, inside a
/// `.home-dock` that does not scroll. rsx has no conditional wrapper, so the
/// two orders are two branches, and a block that appears in both has to be a
/// component rather than a copy.
///
/// The Goose draft lives with its account so a response can return
/// unsent text even after the desktop Home component unmounts.
#[component]
fn HomeCompose(plane: Plane) -> Element {
    let ctx = crate::state::use_app_ctx();
    let code_draft = use_signal(String::new);
    let mut draft = match plane {
        Plane::Code => code_draft,
        Plane::Chat => ctx.home_draft,
    };
    // THE MODEL, HELD HERE UNTIL THERE IS A SESSION TO PUT IT ON — #194.
    //
    // `state::set_config_option` needs a `session_id` and the home screen's
    // whole premise is that there is not one, so a picker that wrote through it
    // would have been a control that silently did nothing. The choice waits in
    // this signal, the chip shows it, and `state::start_chat_and_send_prompt` applies
    // it to the session it creates before the first word goes out.
    let model = use_signal(|| None::<String>);
    let mut sheet = use_signal(|| None::<Pick>);
    // THE CODE HALF'S OWN TWO, and they are not the chat half's wearing a
    // second value — a different catalogue, a different picker, a different
    // wire. `code_model` is `provider/model` from the manager's list;
    // `agent` is what the composer calls the mode, `None` until the reader
    // picks or the server's list resolves one (`views::code::initial_mode`
    // says why `None` is the honest start and not `Some("build")`).
    let code_model = use_signal(|| None::<String>);
    let agent = use_signal(|| None::<String>);
    // EXPANDED, AND IT IS DERIVED RATHER THAN TOGGLED — #281.
    //
    // The owner: *"I would prefer that this thing just expands to look like
    // this as soon as you click on it."* What it expands into is the three
    // controls a code session cannot be created without, so the state has one
    // hard requirement: THE ARROW AND ITS REASONS MUST BE ON SCREEN TOGETHER.
    // `can_start` refuses without a model, and a disabled arrow over a
    // collapsed row would be #79's second objection arriving anyway — "a send
    // that refuses with three pills' worth of reasons and no room to say
    // which".
    //
    // So it is `open || the field has text`, and neither half is redundant:
    //
    // - FOCUS, NOT CLICK, is what sets `open`. They differ for the keyboard —
    //   tabbing into the field would expand on focus and not on click — and a
    //   composer whose model picker only exists after a mouse press is a
    //   composer a keyboard cannot start a session from. `onfocusin` bubbles,
    //   so pressing a chip inside the composer keeps it open rather than
    //   racing a blur; there is deliberately no `onfocusout`, because focus
    //   moving to a chip fires one before the chip's own focus arrives.
    // - ESCAPE clears it, and Escape alone. A click-away would need a listener
    //   on the document, which this shell does not have and will not add —
    //   `src/viewport.rs` records why: the native renderer sends every
    //   listened-to event through a synchronous XHR. A blur-collapse is the
    //   other candidate and would shut the composer the instant the reader
    //   reached for `Model`.
    // - TEXT HOLDS IT OPEN even after Escape, which is the derived half. A
    //   sentence sitting in the field is a session about to be started, and
    //   its parameters are what the reader is being asked for. Escape is not a
    //   no-op there — it clears `open`, so clearing the field then collapses —
    //   it just cannot take the controls away from a draft that needs them.
    //
    // THE CHAT HALF DOES NOT EXPAND, and that is a difference between the two
    // rather than a gap in one. It has one parameter, the model, and that chip
    // is on its row unconditionally; there is nothing for a second state to
    // reveal. The Code half has four, and three of them had to be reached
    // through a screen of their own.
    let mut open = use_signal(|| false);

    // WHERE THE TREE GETS CUT, seeded the way `CodeNewView` seeds its own
    // pills, and for its reason rather than by copying it: the chip has to be
    // able to say `goose-phone-app` and `main` before either is opened, or the
    // reader is told to choose something that already has an answer.
    //
    // A write during render, which `CodeNewView` also does and which cannot
    // loop here: `choose_new_repo` returns early when the repo is unchanged,
    // and the base is only written once, when a fetched default arrives for the
    // repo now chosen.
    if plane == Plane::Code {
        let where_ = (ctx.new_where)();
        if where_.repo.is_empty() {
            if let Some(first) = (ctx.code_repos)().first() {
                crate::code::choose_new_repo(&ctx, &first.name);
            }
        } else if where_.base_branch.is_none() {
            let branches = (ctx.code_branches)();
            if branches.repo == where_.repo {
                if let Some(default) = branches.default {
                    crate::code::choose_new_base(&ctx, Some(default));
                }
            }
        }
    }

    let creation = (plane == Plane::Code).then(|| crate::code::creation(&ctx));
    let start = move || {
        match plane {
            Plane::Chat => {
                // The composer itself, handed over: it is emptied at once so a
                // second press cannot make a second session while the create is
                // in flight, and refilled by whichever path fails. The model
                // goes with it, because it is the one thing about the session
                // that has to be decided before its first turn runs and the
                // only channel for it is this call (#194).
                crate::state::start_chat_and_send_prompt(&ctx, draft, model.peek().clone());
            }
            Plane::Code => {
                // AND THIS ARM CREATES THE SESSION NOW — #281, which reverses
                // #79's decline.
                //
                // The owner: *"after you select the options and type your text
                // and click enter or the arrow, it actually starts the code
                // session, and doesn't take you to a weird intermediate
                // screen."* What stood here was `new_task.set(…)` and
                // `screen.set(CodeScreen::New)`, and the two objections it
                // recorded were real. Both are ANSWERED rather than overruled,
                // and the answer is the row below rather than an argument:
                //
                //   - `can_start` wants a MODEL, "the one parameter that
                //     decides what the work costs, how good it is, and, through
                //     privacy hard rule 1, who gets to see the code". The
                //     expanded composer IS the fourth picker, with the same
                //     amber "still needed" mark the new-session screen puts on
                //     it, so the arrow refuses with its reason beside it
                //     instead of refusing silently.
                //   - `CodeNewView` "owns the only attach tray a new code
                //     session has and the only mode picker, so creating from
                //     here would take both off the desktop". They move rather
                //     than disappear: the tray is above this row and the mode
                //     is the chip next to the model.
                //
                // THE VIEW IS NOT DELETED. `grep -rn 'CodeScreen::New' src`
                // finds two other writers, both in `views/code.rs` and both
                // the PHONE's: `CodeSessionsView`'s new-session FAB and
                // `CodeChatView`'s topbar. This shell renders `Home` where
                // that root would be and reaches neither, so what changes here
                // is one shell's routing; the phone keeps the screen and both
                // ways in. (Named rather than cited by line: #82's own body
                // records what happened to the line numbers that used to be
                // here.)
                //
                // THE DRAFT IS NOT BLANKED, which is a change of rule and not
                // an omission. The old arm could not fail — setting a screen is
                // not a round trip — and this one can: no client, or a create
                // the manager refuses. `new_code_chat` navigates on success, so
                // this component is gone and the signal with it; on failure
                // nothing was cleared and the reader still has the sentence
                // they wrote, as on the Goose side.
                let Some((status, attempt)) = creation else {
                    return;
                };
                if !status.can_start() {
                    return;
                }
                let files = ctx.new_attachments.peek().clone();
                crate::code::new_code_chat(
                    &ctx,
                    attempt,
                    crate::code::NewCodeChatSpec {
                        repo: ctx.new_where.peek().repo.clone(),
                        task: draft.peek().trim().to_owned(),
                        // Empty is the manager's own default and is a choice
                        // the picker offers; `None` here would mean the same
                        // thing to `create_chat` and something different to a
                        // reader of this call.
                        model: code_model.peek().clone().filter(|m| !m.is_empty()),
                        // Resolved against the server's list rather than the
                        // raw signal, which is `CodeNewView`'s own rule and its
                        // reason: what the chip claims is what the session is
                        // created with.
                        agent: opencode_client::resolve_agent(
                            agent.peek().as_deref(),
                            &(ctx.code_agents)(),
                        )
                        .map(str::to_owned),
                        base_branch: ctx.new_where.peek().base_branch.clone(),
                    },
                    files,
                );
            }
        }
    };

    // Read once and used by four things below, so the row, the field, the
    // arrow and the wrapper cannot disagree about which state they are in.
    let expanded = composer_open(plane, open(), &draft());
    // What the arrow will actually do, asked of the same function
    // `CodeNewView` asks — one rule for "can this session exist", not two.
    let ready = match plane {
        Plane::Chat => !draft().trim().is_empty(),
        Plane::Code => {
            crate::views::code::can_start(
                &ctx.new_where.peek().repo,
                code_model().as_deref(),
                &draft(),
            ) && creation.is_some_and(|(status, _)| status.can_start())
        }
    };

    rsx! {
        div {
            // A `data-` ATTRIBUTE AND NOT A CLASS, which is this shell's own
            // idiom for a state the sheet reads — `.shell` carries `data-nav`,
            // `data-insp`, `data-fullscreen` and `data-detail` for exactly the
            // same job. It also keeps two ledgers honest. `open` is on
            // `src/inherit.rs`'s `UNDECIDED` list (the sidebar's Library
            // disclosure renders it and `assets/shared.css` styles it), so a
            // rule whose subject was `.home-compose.open` would take the name
            // off that list and quietly leave the disclosure's `.open`
            // undecided with nothing recording it.
            class: "home-compose",
            "data-open": if expanded { "true" } else { "false" },
            // FOCUS IS WHAT OPENS IT, and this listener is on the WRAPPER
            // rather than on the field: `focusin` bubbles, so the chips inside
            // hold the composer open by being pressed. See the signal above for
            // why there is no `focusout` beside it.
            onfocusin: move |_| open.set(true),
            onkeydown: move |e: Event<KeyboardData>| {
                if e.key() == Key::Escape {
                    open.set(false);
                }
            },
            if plane == Plane::Chat {
                crate::views::chat::RestoreUnsentMessage { composer: draft }
            }
            textarea {
                class: "input",
                placeholder: compose_placeholder(plane),
                value: "{draft}",
                // TWO, AND NOT THREE, AND NOT ONE.
                //
                // Three made the resting composer a 148px slab with two empty
                // lines under the placeholder, against the mockups' 100px —
                // measured, `.home-compose` was 640x148 where `.launch.calm` is
                // 712x100, with the 17/18/15 field padding identical on both
                // sides and only the line count different. It is 48px of the
                // 110px by which this column ran off the bottom of the window.
                //
                // One would be the mockups' own number and cannot ship: nothing
                // in this app grows a textarea. There is no `field-sizing`, no
                // `scrollHeight` read and no resize hook anywhere in `src/`, and
                // `assets/shared.css`'s `max-height` only CAPS a field that
                // grows by this attribute. At one row a second line of a prompt
                // would scroll inside a box the height of a single line, which
                // is worse than the slab. Two is the smallest count that still
                // shows the reader the line they just wrapped.
                //
                // FOUR WHILE IT IS EXPANDED, and that is the "expands" in the
                // owner's sentence: the resting composer keeps the 100px the
                // paragraph above measured it to, and the one you are actually
                // writing a task into gets the room to see it. An attribute
                // rather than a rule, because it is the same knob — nothing in
                // this app grows a textarea and `shared.css`'s `max-height`
                // only caps what this attribute asks for.
                rows: if expanded { 4 } else { 2 },
                oninput: move |e| draft.set(e.value()),
                onkeydown: move |e: Event<KeyboardData>| {
                    if e.key() == Key::Enter && !e.modifiers().contains(Modifiers::SHIFT) {
                        e.prevent_default();
                        // `ready`, not "has text", and on the Code half those
                        // differ: Enter on a sentence with no model chosen
                        // would create nothing and say nothing. The chip says
                        // which one is missing; this declines to act rather
                        // than act half-way.
                        if ready {
                            start();
                        }
                    }
                },
            }
            // WHAT IS ATTACHED, above the control row and inside the composer
            // — `views::code::CodeNewView`'s own placement, and its reason
            // verbatim: a file name is server-length text and the control row
            // has a width budget the send button has to survive.
            //
            // `NEW_CONVERSATION`, which is the tray for a session that does
            // not exist yet (`crate::code::NEW_CONVERSATION`), so a photo
            // picked here cannot land in whichever chat was last open. That
            // required widening `attach::conversation_key`, which had keyed the
            // new-session tray to `CodeScreen::New` — a screen this shell no
            // longer routes to.
            if expanded {
                crate::views::attach::AttachTray {
                    target: crate::attach::AttachTarget::Code,
                    conversation: crate::code::NEW_CONVERSATION.to_owned(),
                }
            }
            div { class: "home-compose-row",
                // WHAT THE SESSION WILL BE, before it exists — and two of these
                // are now controls rather than facts.
                //
                // The mockup puts six facts here; three of them have no source
                // on the wire and are absent rather than guessed. Of the ones
                // that are left, the model (#194) and the code half's repo and
                // base (#79) are things you CHANGE, and `assets/desktop/40-home-
                // chat.css` has always said what that means: a bordered box with
                // a chevron, because a chip that is pressable and drawn like the
                // read-only chips beside it is worse than either.
                div { class: "home-chips",
                    // ONE ROW AND NOT TWO, which is the one place this differs
                    // from `CodeNewView`'s shape. That screen has a page to
                    // spend and splits "what the session runs ON" from "what
                    // its first turn runs AS"; this is a dock at the bottom of
                    // a board, and a second row would take another 47px off it
                    // every time the reader touched the field. `.home-chips` is
                    // `.chip-row`'s scroller, so five controls in a 266px
                    // column are reachable rather than clipped — which is the
                    // valve that row was given for exactly this.
                    for chip in compose_chips(&ctx, plane, model().as_deref())
                        .into_iter()
                        .chain(start_chips(&ctx, expanded, code_model().as_deref(), agent().as_deref()))
                    {
                        if let Some(pick) = chip.pick {
                            button {
                                key: "{chip.text}",
                                class: "home-chip picker",
                                // The control's only name once its face is a
                                // value: `views::press` locates by this, and a
                                // screen reader reads it.
                                title: pick.title(),
                                "aria-label": pick.title(),
                                // THE AMBER DOT, and it is the vocabulary the
                                // new-session screen already uses for this —
                                // `composer-chip action model needed`. An
                                // attribute rather than that class for the
                                // reason the wrapper's `data-open` is one: a
                                // `.needed` rule here would take `needed` off
                                // `UNDECIDED` and leave `views::code`'s own
                                // undecided with nothing saying so.
                                //
                                // PRESENT OR ABSENT, not `true`/`false`, which
                                // is the one place this diverges from `.shell`'s
                                // `data-nav`: that attribute names which of two
                                // states a thing is IN, and this one marks the
                                // exception. Four of the five chips would
                                // otherwise carry `data-needed="false"` to say
                                // nothing at all.
                                "data-needed": chip.needed.then_some("true"),
                                onclick: move |_| {
                                    // Asked on the press rather than on the
                                    // render, exactly as `CodeNewView`'s pills
                                    // ask. The branches come from GitHub on the
                                    // manager's own credential and wake no
                                    // container; the catalogue and the agent
                                    // list are a session's, so they are a real
                                    // round trip nobody has asked for until the
                                    // sheet is opened. All three return at once
                                    // when the answer is already in hand.
                                    match pick {
                                        Pick::Base => {
                                            let repo = ctx.new_where.peek().repo.clone();
                                            crate::code::ensure_code_branches(&ctx, &repo);
                                        }
                                        Pick::CodeModel => crate::code::ensure_code_catalogue(&ctx),
                                        Pick::Mode => {
                                            let repo = ctx.new_where.peek().repo.clone();
                                            crate::code::ensure_code_agent_list(&ctx, &repo);
                                        }
                                        Pick::Model | Pick::Repo => {}
                                    }
                                    sheet.set(Some(pick));
                                },
                                if let Some(icon) = chip.icon {
                                    Icon { name: icon }
                                }
                                "{chip.text}"
                                Icon { name: "chevron-down" }
                            }
                        } else {
                            span {
                                key: "{chip.text}",
                                class: if chip.mono { "home-chip mono" } else { "home-chip" },
                                "{chip.text}"
                            }
                        }
                    }
                    // THE `+`, AND IT IS THIS ROW'S OWN RATHER THAN
                    // `views::attach::AttachButton`.
                    //
                    // NO `onclick`, which is the half that is not a choice:
                    // `attach::PICK_FILES` catches the press in the CAPTURE
                    // phase and finds the element with `closest('.attach')`,
                    // because iOS opens its photo sheet only from inside the
                    // real touch event and a Rust handler runs a round trip too
                    // late. `data-attach` and `data-conversation` are the rest
                    // of that address, and both are written from the same
                    // constants the component uses.
                    // `the_home_composers_attach_button_is_the_one_the_picker_
                    // js_looks_for` holds the two in step.
                    //
                    // The half that IS a choice is the face. That component
                    // wears `composer-chip action attach` — the phone's 36px
                    // filled pill at a full radius — and this row is 32px
                    // transparent boxes at `--radius-md` inside a control zone
                    // measured as 7 + 32 + 8. Measured with the component in
                    // place: the row went 32px to 36 and the pill was the only
                    // filled object among four outlines. Wearing `.home-chip
                    // .picker` it is the row's own shape and needs no rule to
                    // make it one — which also leaves `attach` on
                    // `src/inherit.rs`'s `UNDECIDED`, where it still describes
                    // the code chat's composer, instead of being struck off by
                    // a rule about this one.
                    if expanded {
                        button {
                            class: "home-chip picker attach",
                            "data-attach": crate::attach::AttachTarget::Code.as_str(),
                            "data-conversation": crate::code::NEW_CONVERSATION,
                            value: ctx.code_owner.read().picker_tag().to_owned(),
                            title: "Attach an image or a file",
                            "aria-label": "Attach an image or a file",
                            Icon { name: "plus" }
                        }
                    }
                }
                // `.send`, the circle, and NOT `.btn primary`.
                //
                // It is the same control the transcript's composer already uses
                // (`assets/shared.css`), which is the point: the thing you press
                // to send is one shape everywhere in the app, and the reader
                // meets it here first. A 131x40 rectangle reading "Start a chat"
                // was saying out loud what an arrow in a circle says by being
                // where it is — and, being `--bg-inverse` when live and
                // `--bg-tertiary` when not, it was also the reason a resting
                // home screen had no accent on it anywhere.
                button {
                    class: "send",
                    // A name of its own, so the control is findable by something
                    // other than the words inside it — which is what a screen
                    // reader needs and what `views::press` locates by. It
                    // carries the whole label now that the face is a glyph.
                    title: match plane {
                        Plane::Chat => "Start a chat",
                        Plane::Code => "Start a session",
                    },
                    "aria-label": match plane {
                        Plane::Chat => "Start a chat",
                        Plane::Code => "Start a session",
                    },
                    // AN EMPTY COMPOSER STARTS NOTHING. Without this a stray
                    // press makes a session on the server — a real object with a
                    // real id that nobody asked for and someone now has to
                    // delete.
                    //
                    // On the Code half it is `can_start`, which wants a repo
                    // and a model as well, and that is the whole of why the
                    // composer expands: a disabled arrow is only honest while
                    // the controls it is waiting on are on screen.
                    disabled: !ready,
                    onclick: move |_| start(),
                    Icon { name: "arrow-up" }
                }
            }
        }
        {home_sheet(&ctx, Picks { sheet, model, code_model, agent })}
    }
}

/// What the composer has settled and has nowhere to write yet.
///
/// One struct rather than four arguments, which is the shape `views::code`'s
/// own `NewSheet` takes for the same job: every one of these is a choice made
/// on a screen whose whole premise is that the session does not exist, so none
/// of them can be written through a `set_config_option` that needs a session
/// id. They wait here until the create carries them.
#[derive(Clone, Copy)]
pub(crate) struct Picks {
    pub sheet: Signal<Option<Pick>>,
    /// The chat half's model — goose's `config_options`.
    pub model: Signal<Option<String>>,
    /// The code half's, which is a different catalogue on a different server.
    pub code_model: Signal<Option<String>>,
    /// What the code half's first turn runs as.
    pub agent: Signal<Option<String>>,
}

/// Whichever chip's sheet is open.
///
/// [`ChoicePickerSheet`] and nothing of this screen's own, which is #194's
/// instruction in its own words: *"reuse it rather than inventing a second one,
/// so the two screens cannot drift."* The repo, branch, model and mode rows are
/// `views::code`'s too — the same `repo_choices`, `branch_choices`,
/// `model_sheet_choices` and `agent_choices` the new-session screen builds, so
/// a repo is described the same way in both places and the privacy rule that
/// withholds a free model from a private repo is applied by one function
/// rather than by two that could drift apart.
fn home_sheet(ctx: &AppCtx, picks: Picks) -> Element {
    let ctx = *ctx;
    let Picks {
        mut sheet,
        mut model,
        code_model,
        agent,
    } = picks;
    match sheet() {
        None => rsx! {},
        Some(Pick::Model) => {
            let option = (ctx.config_options)()
                .iter()
                .find(|o| o.config_id == "model")
                .cloned();
            // What this screen has settled outranks what the server holds, for
            // as long as the two can differ — which is until the session exists.
            let current = model().or_else(|| option.as_ref().and_then(|o| o.current_value.clone()));
            let choices = option.as_ref().map(option_choices).unwrap_or_default();
            rsx! {
                ChoicePickerSheet {
                    title: "Select model",
                    backend: "goose",
                    // NOT "applies from your next message", which is the default
                    // and is false here: there is no next message on this screen,
                    // there is a first one, and this is the same distinction
                    // `ChoicePickerSheet::subtitle` was added for.
                    subtitle: "the chat you start runs on this from its first message",
                    choices,
                    current,
                    // Unreachable while the chip renders only for an adjustable
                    // option, and stated anyway, by the rule `views::chat`'s mode
                    // sheet states it under: an empty picker with nothing in it
                    // and nothing to say is the one outcome a reader cannot act
                    // on.
                    empty: "This agent offers no other model.",
                    onchoose: move |value: String| {
                        model.set(Some(value));
                        sheet.set(None);
                    },
                    onclose: move |()| sheet.set(None),
                }
            }
        }
        Some(Pick::Repo) => {
            let repos = (ctx.code_repos)();
            let count = repos.len();
            rsx! {
                ChoicePickerSheet {
                    title: "Repositories ({count})",
                    backend: "code agent",
                    subtitle: "from the brain's allowlist",
                    choices: crate::views::code::repo_choices(&repos),
                    current: Some((ctx.new_where)().repo),
                    empty: crate::views::code::empty_repos((ctx.code_repos_status)()),
                    onretry: ((ctx.code_repos_status)() == crate::code::PickerStatus::Failed)
                        .then(|| EventHandler::new(move |()| crate::code::retry_code_repos(&ctx))),
                    onchoose: move |value: String| {
                        crate::code::choose_new_repo(&ctx, &value);
                        sheet.set(None);
                    },
                    onclose: move |()| sheet.set(None),
                }
            }
        }
        Some(Pick::Base) => {
            let branches = (ctx.code_branches)();
            rsx! {
                ChoicePickerSheet {
                    title: "Choose base branch",
                    backend: "code agent",
                    subtitle: "the session's own branch is cut from this one",
                    // The manager stops at 500. Said above the rows, because
                    // with a filter over a list that has been cut short,
                    // "Nothing matches" about a branch that exists is a lie the
                    // reader has no way to catch.
                    note: branches.truncated.then(|| {
                        format!(
                            "{} branches — this repo has more than the manager will \
                             read, so one that is missing here may still exist.",
                            branches.names.len(),
                        )
                    }),
                    choices: crate::views::code::branch_choices(&branches),
                    current: (ctx.new_where)().base_branch,
                    empty: crate::views::code::empty_branches(branches.status),
                    onretry: (branches.status == crate::code::PickerStatus::Failed)
                        .then(|| EventHandler::new(move |()| crate::code::retry_code_branches(&ctx, &ctx.new_where.peek().repo))),
                    onchoose: move |value: String| {
                        crate::code::choose_new_base(&ctx, Some(value));
                        sheet.set(None);
                    },
                    onclose: move |()| sheet.set(None),
                }
            }
        }
        Some(Pick::CodeModel) => code_model_sheet(&ctx, sheet, code_model),
        Some(Pick::Mode) => code_mode_sheet(&ctx, sheet, agent),
    }
}

/// THE MODEL THE TREE WILL RUN ON — #281.
///
/// The new-session screen's sheet down to the note, and `model_sheet_choices`
/// is why that matters rather than being tidy: it is what applies privacy hard
/// rule 1 — a model that trains on its input is withheld unless the repo is a
/// public throwaway — and `withheld_note` is what says so out loud. The props
/// are rebuilt here because a sheet is four of them; the RULE is not, and it
/// could not be without two places to change it.
///
/// `loading` is the difference between "there is no catalogue" and "the
/// catalogue has not arrived", and it has to be asked because the fetch starts
/// on the same press that opens this — so on a first open the list is empty and
/// in flight at once.
fn code_model_sheet(
    ctx: &AppCtx,
    mut sheet: Signal<Option<Pick>>,
    mut model: Signal<Option<String>>,
) -> Element {
    let ctx = *ctx;
    let models = (ctx.code_models)();
    let loading = (ctx.code_models_loading)();
    let allow_free = crate::code::repo_allows_free_models(&ctx, &ctx.new_where.peek().repo);
    let (choices, withheld) = crate::views::code::model_sheet_choices(&models, allow_free, loading);
    rsx! {
        ChoicePickerSheet {
            title: "Select model",
            backend: "code agent",
            subtitle: "the session runs on this from its first message",
            note: crate::views::code::withheld_note(withheld),
            choices,
            current: model(),
            empty: if loading {
                "Asking a session's container for its model catalogue…"
            } else {
                "Every model this server offers trains on its input, and this \
                 repo is not a public throwaway — start this session on a repo \
                 flagged public_throwaway, or give the server a model that does \
                 not train."
            },
            onchoose: move |value: String| {
                model.set(Some(value));
                sheet.set(None);
            },
            onclose: move |()| sheet.set(None),
        }
    }
}

/// HOW THE FIRST TURN RUNS — #281.
///
/// `borrowed_agents_from` is the one thing this sheet says that the model's
/// does not: `GET /agent` is a route on a chat's own server, the session this
/// composer is about to make has none, so the list may have come off another
/// repo's container — and a repository can define agents of its own, which
/// makes a borrowed list a good guess rather than an answer.
fn code_mode_sheet(
    ctx: &AppCtx,
    mut sheet: Signal<Option<Pick>>,
    mut agent: Signal<Option<String>>,
) -> Element {
    let ctx = *ctx;
    let agents = (ctx.code_agents)();
    let repo = ctx.new_where.peek().repo.clone();
    rsx! {
        ChoicePickerSheet {
            title: "Select mode",
            backend: "code agent",
            subtitle: "how the first turn runs",
            note: crate::code::borrowed_agents_from(&ctx, &repo).map(|donor| {
                format!(
                    "Borrowed from {donor} — nothing on this repo to ask, and a \
                     repository can define agents of its own."
                )
            }),
            choices: crate::views::code::agent_choices(&agents),
            // Resolved, not raw — the same expression the chip's face is built
            // from, so the tick and the pill cannot disagree about which agent
            // the first turn runs as.
            current: opencode_client::resolve_agent(agent().as_deref(), &agents).map(str::to_owned),
            empty: if (ctx.code_agents_loading)() {
                "Asking a session's container which agents it has…"
            } else {
                "No agent list yet — the session starts on the server's default."
            },
            onchoose: move |value: String| {
                agent.set(Some(value));
                sheet.set(None);
            },
            onclose: move |()| sheet.set(None),
        }
    }
}

#[cfg(test)]
#[expect(
    clippy::expect_used,
    reason = "test scaffolding: a fixture this file wrote that will not parse \
              is a broken test rather than a runtime condition"
)]
mod tests;
