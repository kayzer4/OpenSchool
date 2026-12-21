# Local patch

This copy stays at `day-toolkit-uikit` 0.7.1 to match the pinned Day runtime.

UIKit tab hosts live in `NAV_TABS` and do not have a `NAV_STATE`. The published
renderer handled `NavPatch::Title` only after looking up `NAV_STATE`, so a live
title patch for the selected tab was silently ignored. This is visible when a
localized static navigation item, such as Settings, changes language at runtime.

The local renderer handles `NavPatch::Title` for `NAV_TABS` first and applies it
to the selected controller and its visible navigation-stack page.
