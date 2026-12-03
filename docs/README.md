# TurboZone design

## Configuration contract

TurboZone is rule-driven, without configurable groups or rule inheritance.
The Rust config types define the accepted structure. An explicit generator binary produces the
canonical schema referenced by configs for [editor completion and validation](README-Schema.md).
[config.d.ts](config.d.ts) illustrates the shared configuration types; [data/config.toml](../data/config.toml) is a validated sample.

Each `Rule` contains:

1. A required unique `name`; UI group headings show it.
2. `program` and `window` filters containing authored `Pattern` values.
3. A `priority` that defaults to zero.
4. A `move` centering permission that defaults to true (`relocate` in Rust).
5. A `resize` option that defaults to false (`ResizeOptions` in Rust).

Rule names are plain strings validated as lowercase TOML-style dotted bare keys, such as
`vscode.main`:

```regex
^[a-z0-9_-]+(?:\.[a-z0-9_-]+)*$
```

Names are not trimmed or normalized. Omitted `rules` means an empty rule list.
Unknown properties, including the removed `description`, old `match_*`, `set_position`, and
`set_size` keys, and unsupported matcher forms are rejected. There are no compatibility aliases.

`turbozone_engine::config_parser::parse_config()` rejects the complete document only for invalid
TOML or top-level structure: an unknown top-level key, or a `rules` value that is not an array.
Each rule is then deserialized from its own value tree and verified independently. An invalid rule
is logged as `skipping rules[i] "name": reason` and dropped; valid rules retain declaration order.
Among valid duplicates the first declaration wins, and a skipped rule never claims its name. An
empty document, or one whose rules are all invalid, is a valid configuration with no rules.

`parse_config()` returns the same `Config` model used by Serde and schema generation.
Configured sizes are `euclid::default::Size2D<i32>` values shared directly with runtime
geometry. Euclid’s Serde support preserves `[width, height]` pairs, and schema overrides
retain the fixed-array input contract.
`verify_config(Config) -> Config` applies the same semantic checks to deserialized or manually
constructed values, returning only valid rules and logging each dropped one by its index.
Accepted rules keep their authored text and resize variants. `EngineImpl::new` takes ownership of
verified `Vec<Rule>` values and exposes name-based rule lookup; direct callers must verify first.
Program case folding occurs only in matching and grouping; authored text is never rewritten.

## Startup and diagnostics

1. Request per-monitor-v2 DPI awareness through `turbozone_windows::dpi` before the config
   dialog or any window exists. The first successful request fixes the process mode, so the
   dialog, the eframe window, and backend geometry all use physical pixels; winit's own later
   request is refused and ignored. When Windows has already fixed the mode, such as under a
   compatibility high-DPI override, TurboZone's request is refused too; startup logs a warning
   and continues in that mode, where geometry on monitors whose DPI differs from the system
   DPI may not be physical pixels.
2. Select `-c`/`--config <PATH>`, else `TURBOZONE_CONFIG`, else ask through a native
   open-file dialog filtered to `.toml` files. Overrides reach the loader unchanged, so
   filesystem access resolves relative paths against the working directory and diagnostics
   name them as given; empty values and unknown arguments are clap usage errors. Cancelling
   the dialog, or failing to show it, exits nonzero before the UI opens. The loader rejects
   empty paths and paths without a file name before filesystem access.
3. Leave existing config bytes untouched, including comments, schema directives, BOM, and line
   endings. Create a missing file exclusively with only the canonical remote `#:schema` comment.
   Parent directories must already exist. Concurrent creation never authorizes overwriting the file.
4. Parse and verify via `turbozone-engine`, logging a document error or each skipped rule, then
   launch the UI with the valid source-ordered `Rule` values owned directly by `EngineImpl`.

Unreadable config, creation failure, and document-level errors exit nonzero before the UI opens.
Invalid individual rules only log errors; startup continues without them.
Startup never generates schemas, and user-authored config is never rewritten automatically.

TurboZone assumes a terminal is available. The Windows binary installs
`pretty_env_logger::init()` without a custom filter builder; `RUST_LOG` controls filtering.
Diagnostics omit TOML source excerpts. Per-window and action failures use the backend handle's
best-effort Display identity and the full contextual error chain. Windows Display includes the
native hex identity and an escaped current title when available; it does not promise a historical
title or executable path. Captured and Display titles both come from live
[`GetWindowTextW`](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-getwindowtextw)
reads, which send `WM_GETTEXT` to windows owned by the calling process and can block on an
unresponsive one; this native limitation is inherited rather than guarded.

Repeated snapshot failures are compared with the immediately preceding snapshot. Per-window
failures are keyed by native handle identity and compare complete rendered chains (`{error:#}`),
so a changed title never makes an error new, while distinct error types with identical rendered
chains are indistinguishable. Enumeration failures compare complete chains the same way, including
nested causes. Recovery, disappearance, or an enumeration outage breaks per-window dedup history
without logging a recovery, so a recurring failure is reported again. User-requested action
failures are always logged. The UI displays current snapshot errors even when logging is disabled.

## Actions and resize modes

`move` enables centering the controllable client area in its monitor's work area. It defaults
to true, so every matched group offers centering unless its rule sets `move = false`.

`ResizeOptions` is an untagged union:

| Configuration | Primary size | Selector settings | UI |
| --- | --- | --- | --- |
| Omitted or `resize = false` | None | None | No resize controls |
| `resize = true` or `resize = {}` | None | Unbounded limits | Size selector |
| `resize = [1440, 900]` | That default | That default with unbounded limits | Primary button plus selector |
| `resize.exact = [1440, 900]` | That size | None | Exact resize button only |
| `resize = { default = [1440, 900], min = [960, 540], max = [3840, 2400] }` | That default | Those settings | Primary button plus selector |

`ResizeOptions::primary_size()` and `ResizeOptions::selector()` interpret these modes on demand.
The authored enum remains the source of truth; exact mode cannot coexist with selector mode.

Selector `default`, `min`, and `max` are all optional. Exact and selector fields cannot be
mixed. All sizes are two-element arrays `[width, height]` of physical-pixel integers from `1`
through `16,384`; incomplete pairs, extra components, fractional dimensions, and larger values
are rejected.

Minimum bounds must not exceed maximum bounds on either axis. Resize bounds constrain both
the default target and built-in menu choices, inclusively. A default outside either bound, invalid
dimensions, and inverted bounds each reject their rule. `primary_size()` still omits an
out-of-bounds default from manually constructed, unverified values. A default or exact target need
not appear in the built-in manifest. A selector with no surviving choices shows an explanatory message.

Position and resize permissions are independent. A matched rule with neither action remains an
intentional actionless group. Native controls require both a successful window capture
and a matching rule that enables the action.
Configuration validation prevents pathological dimensions but does not guarantee that every
accepted size can be applied. Native resize operations remain fallible because the compositor
or target application may impose a smaller dynamic limit.

## Patterns and rule selection

A pattern string matches exactly. A partial object supports `starts_with`, `ends_with`, and
`contains`; all nonempty components are ANDed, and at least one must be nonempty. Exact-string
objects, regexes, and globs are not accepted.

Configuration matching compares program paths and names case-insensitively through
`Pattern::matches_ignore_case()`, which compares UTF-8 bytes with ASCII case folding and
allocates nothing, preserving authored patterns. Only ASCII letters fold; non-ASCII letters must
match exactly. Titles use case-sensitive `Pattern::matches()`. Both methods share one private
evaluator for exact or ANDed partial patterns, differing only in their byte-slice equality.
Entirely empty partials are rejected by validation and fail closed if constructed manually. Absent
filters remain `None` and need no matching conversion. Grouping folds program paths with the same
ASCII-only policy (see below). Matching normalization is independent of platform-backend cache
identity.

`EngineImpl<P>` directly owns one source-order `Vec<Rule>`. Its uncached `view()` query evaluates
each complete `WindowInfo` against those rules:

1. Scan all rules in source order.
2. AND all configured filters.
3. Replace the winner only when a matching rule has strictly greater priority.
4. Equal priority therefore favors the first rule.

Only successful captures participate in matching and native actions; failed captures never match a
rule.

`matching_rule_name(rules, window)` returns the winning name and `EngineImpl::rule(name)` resolves
it. Name-based lookup preserves source-order UI groups without allowing array positions to escape
as identity. No additional priority index is needed for the expected
rule/window counts.

## Window geometry and snapshots

The core crate owns the non-generic `WindowInfo`, `ProgramInfo`, `WindowState`, and the
generic `Platform` and `Engine<P>` contracts. The Windows crate owns the concrete `Handle<HWND>`. A successful
`WindowInfo` directly contains its title, visual state, monitor work area, client rectangle,
and immutable `Rc<ProgramInfo>`. It carries no handle: snapshots and views pair each observation
with its handle, so a window's identity is stored once. Multiple windows can share one program snapshot.
Owned UTF-8 text crossing TurboZone boundaries uses `SmolStr`; external string formats and
persisted bytes remain unchanged.

`Platform::snapshot()` returns `anyhow::Result<Vec<(H, anyhow::Result<WindowInfo>)>>`.
The vector retains successful and failed captures together in backend enumeration order.
A hash map would discard that order, and an insertion-ordered map would add a dependency to a
purely sequential capture flow. Each included handle occurs exactly once, and the tuple handle is
the entry's only identity for both successes and failures.
Unmatched successful windows remain in raw state because matching is a derived query.

The outer error invalidates the entire enumeration. An inner error retains the original cause
beside its handle. Required queries stop at the first failure; partial fields do not cross this
boundary. Enumeration order is preserved within each observation, not guaranteed stable between
observations. Optional title/description behavior remains unchanged. APIs with documented native errors
retain those causes; APIs without a last-error contract report an explicit failure message.
A failed entry therefore carries only its handle and first error. Every snapshot recaptures each
window, so the next update retries it; cached deterministic program-path failures are reused until
program-cache eviction.

The backend filters native relevance before the engine sees the snapshot. Empty or unreadable titles
remain excluded even if required capture fails. Program Manager is excluded only when successful
capture identifies explorer.exe. Capture still precedes those title/program filters so cache refresh
behavior remains unchanged. These omissions are not per-window failures exposed to the UI.

Both rectangles use physical screen coordinates. `monitor_rect` is the work area excluding
taskbars, not the full monitor extent. `content_rect` is the live client rectangle for normal
windows, or inferred restored client geometry for minimized/maximized windows.

Restored placement uses standard frame offsets at the window's DPI. Workspace coordinates are
converted to screen coordinates for ordinary top-level windows; tool-window placement already
uses screen coordinates. See the
[Win32 placement contract](https://learn.microsoft.com/en-us/windows/win32/api/winuser/ns-winuser-windowplacement)
and [DPI-aware frame calculation](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-adjustwindowrectexfordpi).
Custom non-client layouts and wrapped menus are not fully inferable from window styles; restored
client geometry retains this limitation of the standard-frame approach.

Each `Platform::snapshot()` call owns call-local monitor and process-path caches. Monitor results are
shared by all window-capture queries for that monitor, including failures. Process-path results are
shared by process ID so multiple windows from one process issue only one path query during the
snapshot. Both caches are discarded when the call returns: monitor work areas may change, monitors
may disappear, and process IDs may be reused.

The Windows `PlatformImpl` separately caches complete program results by the exact native `OsString`
path. It does not case-fold or normalize separators for cache identity. Successful entries share an
immutable `Rc<ProgramInfo>`; deterministic path-conversion failures can occupy the same cache.
Missing, empty, or unreadable version metadata produces a successful program detail whose display
description falls back to the program filename. Program-cache retention is an internal backend
policy rather than part of the shared snapshot contract. Its threshold remains 600 enumeration-attempt
sequence steps (roughly 200 seconds at steady 3 Hz polling, faster with actions). Failed enumeration
advances the sequence but skips eviction; this is not a wall-clock expiration policy. Existing snapshots keep their program
details alive independently through `Rc`. Native actions query current geometry separately.

## Size filters

`window.min` and `window.max` filter rule eligibility using `content_rect.size`.
They are independent of `resize.min` and `resize.max`, which constrain resize defaults and selector choices.

Bounds are inclusive on both axes, limited to `1` through `16,384` when present, and otherwise
unrestricted. Normal windows use live client size; minimized/maximized windows use restored
client size. Any required query failure excludes that window from matching, even for
unfiltered rules.

Matching is reevaluated whenever a view is requested. Moving, resizing, or query recovery can
change a window's winning rule after the next native snapshot.

## Classification and UI

`Engine::update()` performs pending actions, captures and stores raw backend state, and compares
errors with the previous snapshot using a temporary borrowed lookup by handle. Entry reordering
never makes a failure new; newly emitted window warnings follow enumeration order. It performs
no grouping. `EngineImpl::snapshot()` borrows that raw Result; `Engine::view()` returns `Result<EngineView<'_, H>, &anyhow::Error>` on demand:

```text
Raw snapshot
    Err(enumeration error) -> EngineView query returns the same borrowed error
    Ok(ordered outcomes) -> group successful matches and collect borrowed error entries

Successful window
    no winning rule -> retained in raw snapshot, absent from groups
    winning rule    -> borrowed member of a (rule, ASCII-lowercase program path) group
```

`EngineView` contains `Vec<WindowGroup<'_, H>>` and `Vec<(H, &anyhow::Error)>`. Its error entries retain
the relative enumeration order of failures. `group_windows()` accepts an iterator of
`(H, &WindowInfo)` pairs, so the engine can select successes without an intermediate window list.
Each group borrows its rule name, first member's ProgramInfo, and member windows through
`WindowView`, which copies the member's handle beside its borrowed `WindowInfo` for row identity
and action targets. Group and window rows carry derived `ActionAvailability` values. No window,
error, or program Rc is cloned. Groups are nonempty, ordered by rule source order and then
ASCII-lowercase program path, matching how rules compare programs, so paths differing only in
non-ASCII letter case form separate groups. Members preserve enumeration order and
representative display casing.
The query has no native effects, logs, or grouping cache. Calling it once per paint, plus once after each update for diagnostic text,
means grouping at approximately 33 Hz; native capture remains independently paced at 3 Hz.

Windows from the same program matching the same rule share a group. Different paths or winning
rules form separate groups. Each group shows its program description, member count, and rule name,
then its program path, then one group action row. Clicking the title block or the arrow in that
row's gutter reveals the member rows. While the title is hovered, its text and the arrow both take
the theme's hovered text color. The arrow's gutter is the member rows' indent, so group and member
actions align. A member row shows the window's captured title, visual-state marker, and current
size above that window's own actions. Groups start collapsed; open state is keyed by rule name and program path,
so it survives membership and order changes, and lasts only for the session because eframe
persistence is disabled. Actionless matches still appear as intentional groups: group and member
action rows both show `MOVE DISABLED` and `RESIZE DISABLED` labels in place of controls.
Program descriptions remain display-only; rules match executable filenames.

Snapshot failures have explicit UI states:

1. An enumeration error replaces previous groups and failed-window rows with `Couldn't read windows`,
   the full wrapped cause, and `Retrying automatically.`
2. Per-window errors appear in `Windows with errors (N)` below usable groups. Each row shows the
   handle's Display description and full wrapped, selectable error chain. Failed rows have no actions.
3. An errors-only view shows that section without the ordinary empty message. No groups or errors
   shows `- nothing here -`. Recovery replaces error state on the next update.

The App captures failed-handle descriptions and error text after each update and sorts those rows
by description independently of raw enumeration order. Repainting reuses the text, avoiding
repeated native title reads. Widget identity uses the handle rather than the mutable description or row position. The engine owns original errors;
these cached strings are presentation data only. Action failures remain logs without persistent UI
state. No diagnostic page, modal, or manual retry control is added.

The UI bundles its complete font stack from `assets/fonts/` and reads no system fonts.
`turbozone_ui::fonts::definitions()` starts from egui's defaults and replaces every slot of egui's
main typeface (`Ubuntu-Light`) with Ubuntu Nerd Font Propo Light (Nerd Fonts v3.5.1) followed by
Noto Sans CJK SC Light (noto-cjk Sans2.004, static language-specific build). The proportional
family always starts with that pair, even when egui's defaults omit the main typeface. The Nerd
Font supplies Latin text and the Font Awesome icons exported as `fonts::ICON_*`, resolved from their
`nf-fa-*` cheat-sheet names by `nf_icons::nf!` and followed by a space; Noto Sans CJK SC supplies
CJK, kana, and Hangul text in titles and descriptions. Monospace text, which is limited to rule
names, uses egui's bundled Hack, so `turbozone-ui` enables egui's `default_fonts` feature; egui
ships no fonts at all without it. `App::setup_egui` installs the stack, and the composition root
installs no fonts. Each bundled font's licence accompanies it in `assets/fonts/`.

## Native paths and actions

Windows is assumed to return paths with backslash separators. The native path must be representable
as Rust UTF-8 text; otherwise program-detail capture fails and the complete window capture is
unavailable for that snapshot. After conversion, the adapter replaces backslashes with forward
slashes without lexical normalization or filesystem canonicalization. Display casing is preserved.
Configured patterns are not path-normalized, and backslashes in them are rejected.

Centering aligns the client-area center with the monitor work-area center. Resizing preserves
the integer client-area center, including odd-sized targets. Actions preserve activation, z-order,
and normal/maximized/minimized state; restored actions update placement rather than restoring
the window. Oversized targets that cannot fit native dimensions return errors.

Individual actions capture one handle from the rendered snapshot. Group controls append one
action per eligible handle. The shared exhaustive `WindowAction` contains `Resize(size)` and
`Center`. The engine queues `(handle, action)` pairs and drains them in order by calling
`Platform::perform(handle, action)`, then refreshes through `Platform::snapshot()`. The backend
owns variant dispatch; because every backend lives in the workspace, adding a variant is a compile
error until each backend handles it.

The engine starts with an empty successful snapshot and owns no clock state. The App records
the completion time of every engine update, including failure, and updates immediately at startup,
when an action is pending, or at its presentation-owned 3 Hz cadence using that private completion
timestamp. Painting remains independent at 30 Hz. A snapshot is not an atomic OS
transaction: windows can disappear or change between queries and actions, so native actions
remain fallible.

If top-level enumeration fails, the raw snapshot becomes an error, so no stale groups can be
derived. Per-window capture failures do not invalidate other windows. User-requested action
failures are always logged and do not abort actions for the remaining targets.

## Source layout

1. `turbozone-core/src/`: shared configuration/schema types and their intrinsic value methods,
   window models, Platform and Engine contracts, and borrowed view types.
2. `turbozone-engine/src/`: configuration parsing/validation, EngineImpl, matching, grouping, action availability, queued actions,
   raw snapshot lifecycle, and logging policy. It depends only on core and supporting libraries.
3. `turbozone-ui/src/`: generic `App<E, P>`, app-owned scheduling, egui presentation, and the bundled
   font stack with its icon glyphs. Production code and tests have no dependency on the engine crate.
4. `turbozone-windows/src/`: native handles, snapshot adaptation and caching, geometry queries,
   process DPI awareness, and the concrete `turbozone_windows::PlatformImpl` implementing the core Platform contract. Native behavior remains behind this boundary.
5. `turbozone/src/`: Windows composition root, command line, config file dialog, logger, config filesystem loading/path selection, and construction of
   EngineImpl followed by App. App receives an existing engine instead of constructing it.

The four-method `Engine<P>` contract exposes update, view, queue, and pending-action status.
Raw snapshot and rule inspection remain inherent EngineImpl methods. Views derive per-window
and group action permission and satisfaction using core value methods. A group is satisfied only
when every member is satisfied; because groups are never empty, satisfaction cannot hold
vacuously. Group commands retain all rendered members in order. Exact mode
has no selector. The UI keeps its preset catalog and uses supplied ResizeSelector bounds to filter menu entries.

## Verification

The [testing convention](README-Testing.md) keeps all test bodies and fixtures under `tests/`.
Suites are integration targets exercising public contracts; production modules contain no
private test-access traits or included test modules.

Committed tests guard stable contracts only; task-specific scaffolding is deleted before commit.
They cover document rejection and per-rule recovery, private-safe parser diagnostics, the
resize-form table, mixed-form rejection, inclusive per-axis bounds, rule-name grammar,
duplicate names, the TOML fixed-array quirk, ASCII-only and field-specific case policy,
priority ties, grouping identity and order, non-normalizing verification, and schema/runtime
agreement on dimension limits. The sample `data/config.toml` is parsed and verified by an engine regression test.

Core tests cover the generic cache's hit refresh and eviction boundary. Windows-specific
program-cache identity and its 600-tick retention policy do not have direct instrumentation.
Windows tests operate on fixture-owned windows and cover empty-title exclusion and recovery,
Program Manager retention for non-shell windows, the filename description fallback, odd-size
resize centering, preserved native causes, and escaped Display identity. Synthetic
failed-capture/filter combinations and Explorer identity are not injected through private hooks.
The monitor and process-path caches remain private implementation details; their snapshot-local
ownership is documented rather than instrumented directly.

Startup loader tests live with the `turbozone` composition root, use fixture-owned paths, and
cover config creation, byte preservation, and read failures without parent-directory creation.
Process-level tests spawn the built executable against invalid configs, so it exits before the
UI opens, and cover flag-over-environment precedence, working-directory resolution of
overrides, and continued startup when a compatibility layer refuses the DPI-awareness request.
The file-dialog fallback and GUI launch need a person and are not automated.

UI font tests check that the bundled fonts replace egui's main typeface without leaving dangling
family entries, and that icons and CJK text resolve to the Nerd Font and Noto Sans CJK SC through
egui's own fallback chain rather than to other fallbacks. A monospace check guards the
`default_fonts` feature by requiring equal advances for narrow and wide letters.

Engine orchestration, logging deduplication, and UI rendering, interaction, and pacing have no
committed tests; changes there are validated with temporary scaffolding. Verification uses
release-mode workspace tests and Clippy with warnings denied. Formatting is manual; no
formatter is run. Interactive UI checks remain manual.
