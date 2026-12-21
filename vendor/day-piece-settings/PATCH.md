# Local patch

This copy stays at `day-piece-settings` 0.7.1 to match the pinned Day runtime.
The UIKit grouped-table renderer used `TextSource::initial()` inside the reactive
locale update for section headers and footers. `initial()` deliberately untracks
its source, so `set_locale()` never changed native `UITableView` section headers.
`src/lib-uikit.rs` now resolves dynamic sources while tracked, allowing the table
patch to update `General` and `Security` immediately.

The published navigation item also called `TextSource::initial()` when creating
the Settings tab. `src/lib.rs` now uses the tracked resolver there, so the tab
title itself follows the locale as well.
