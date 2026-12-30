# gpui-fast-macos 0.1.22, patched for RustGrid

This is the published `gpui-fast-macos` 0.1.22 crate, wired in through `[patch.crates-io]` in the
root `Cargo.toml`. Licence: see `LICENSE` alongside.

## Why

Switching to another app closed whatever popup was open (context menus, dropdowns, field pickers).
Upstream treats both a click on another application and the application deactivating as a press
outside the popup, and every popup closes on `on_mouse_down_out`.

## Changes

1. `src/fast/popup_host/input.rs`:
   - No longer sends `PopupFrame::outside_press` for presses the global event monitor sees or for
     `NSApplicationDidResignActiveNotification`. Presses inside RustGrid (content, title bar,
     another RustGrid window) still close popups.

## Removing it

Revert to the crates.io crate once upstream lets a popup stay open across app switches. Bump this
copy together with `gpui-fast`: the versions must match.
