---
description: Which GPUI revision was inspected, which backends expose native surfaces and accessibility, and which dependencies the licence gate rejects.
tags: [research, rendering, platforms]
---

# GPUI platform and licence evidence

Checked 2026-12-01. Zed commit `e09d1f018fca98faff8e8eb3c8beddf9d29e2231` contains the current GPUI source. The standalone GPUI repository contains a README. The `gpui` registry package still reports 0.2.2, published 2025-10-22. The upstream crate manifest also says 0.2.2, so that number alone cannot identify the source. GPUI Community Edition is a separately maintained Apache-2.0 fork whose README warns of API divergence.

**Candidate pin (recommendation).** Use the measured `gpui-pre` and `gpui-pre-platform` snapshot `=0.3.14` as a matched pair for isolated Linux experiments. Its manifest identifies Zed revision `f126950f9d3b62666f97437ae5d4ccac2272c4db`. The weekly 0.3.15 release is newer and has no measurements here. A git dependency on Zed pins the upstream source directly but also pulls its workspace revisions. An update needs a fresh gate run and measurement. See [[research/rendering-performance]] and [[research/platform-spikes]].

## Platform mechanisms

| Question                                    | Evidence at the December Zed revision                                                                                                                                                                                                             | Consequence (inference)                                                                                                                                                                                                                                       |
| ------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Which backend owns a window?                | `gpui_platform::current_platform` selects iOS, macOS, Windows, Linux/FreeBSD or web. It has no Android or tvOS branch. The Android tracking issue is closed as not planned.                                                                       | Selecting Linux on an Android target cannot bootstrap GPUI. A shell needs an actual platform implementation. SDL can supply a window and input, but it does not implement GPUI's platform traits.                                                             |
| How does rendering stay local?              | `Entity<T>::cached(StyleRefinement)` defers rebuilding an entity's element subtree when the view can reuse it. GPUI maintains a frame arena that allocates chunks as needed.                                                                      | Independently changing regions need stable entity identities and a cache boundary. Logical focus and the scroll window can invalidate different entities. Count render invocations as well as timings.                                                        |
| What does GPUI supply for focus?            | A focus handle and tab order plus key dispatch. The tab example invokes next/previous.                                                                                                                                                            | A stable item id and per-row focus memory belong in the model. Resolve spatial movement in shared behaviours, then apply the OS focus action in the adapter.                                                                                                  |
| Can an element host native video?           | `surface` accepts a CoreVideo buffer only on macOS/iOS. `NativeView::new` documents an NSView on macOS and failure elsewhere.                                                                                                                     | Use separately composited native surfaces. The X11 experiment demonstrates one configuration. Wayland needs its own parent/child surface ownership test.                                                                                                      |
| Can assistive technology operate a control? | GPUI's accessibility guide requires a global element identity and a role for a programmatic node. Linux X11 and Wayland implement AccessKit's Unix adapter, macOS implements its subclassing adapter, and Windows implements its Windows adapter. | The GPUI adapter must expose the primitive's role, state, stable identity, actions and the component's localised label. Verify the exposed tree, focus changes and actions with a screen reader. Mobile assistive-technology support remains unverified here. |

## Dependency gate

The GPUI, GPUI platform and Linux backend crates declare Apache-2.0. An isolated manifest selected the paired 0.3.14 crates with both defaults disabled and only the platform's `wayland` and `x11` features enabled. It had no component library, asset bundle or development dependencies. Cargo 1.99.1 resolved 650 packages across targets. With `--exclude-dev`, the repository's cargo-deny licence check exited 4. The Linux duplicate-version check separately exited 2 with 16 conflicting crate families.

| Additional licence needed | Rejected crates in the Linux graph                                                                                                                   | Additional crates when checking every target |
| ------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------- | -------------------------------------------- |
| BSD-2-Clause              | arrayref 0.3.9                                                                                                                                       | —                                            |
| BSD-3-Clause              | encoding_rs 0.8.44 (also requires Apache-2.0 or MIT), exr 1.74.3, lebe 0.5.3, sha1_smol 1.0.1, subtle 2.6.1, tiny-skia 0.11.4, tiny-skia-path 0.11.4 | —                                            |
| Zlib                      | foldhash 0.2.0, slotmap 1.1.1                                                                                                                        | —                                            |
| ISC                       | libloading 0.8.9                                                                                                                                     | —                                            |
| MPL-2.0                   | option-ext 0.2.0                                                                                                                                     | cbindgen 0.28.0, dwrote 0.11.5               |
| CC0-1.0                   | tiny-keccak 2.0.2                                                                                                                                    | —                                            |

The December upstream manifest itself requires tiny-skia-path 0.12 and resvg 0.49. Its lockfile resolves tiny-skia-path through arrayref 0.3.9. Pinning the newer source therefore leaves at least the BSD-2-Clause issue open. That path check is not a full audit of the December revision.

**Owner decision.** The owner authorised exact Linux GPUI dependency exceptions. Remove optional features and consolidate compatible duplicates first. Bind remaining exceptions to their crate and resolved version, with notices and implementation obligations recorded. Recheck whenever resolution changes. The all-target table includes future shells. Restrict any shipping approval to the actual platform graph. The native player library is a separate distribution question under LGPL-2.1.

## References

- [GPUI project](https://gpui.rs/)
- [GPUI registry versions](https://index.crates.io/gp/ui/gpui)
- [Measured snapshot manifest and source revision](https://docs.rs/crate/gpui-pre/0.3.14/source/Cargo.toml)
- [Zed platform selection at the inspected revision](https://github.com/zed-industries/zed/blob/e09d1f018fca98faff8e8eb3c8beddf9d29e2231/crates/gpui_platform/src/gpui_platform.rs)
- [GPUI manifest](https://github.com/zed-industries/zed/blob/e09d1f018fca98faff8e8eb3c8beddf9d29e2231/crates/gpui/Cargo.toml)
- [Zed dependency lock](https://github.com/zed-industries/zed/blob/e09d1f018fca98faff8e8eb3c8beddf9d29e2231/Cargo.lock)
- [View caching](https://github.com/zed-industries/zed/blob/e09d1f018fca98faff8e8eb3c8beddf9d29e2231/crates/gpui/src/view.rs)
- [GPUI frame arena](https://github.com/zed-industries/zed/blob/e09d1f018fca98faff8e8eb3c8beddf9d29e2231/crates/gpui/src/arena.rs)
- [Focus traversal example](https://github.com/zed-industries/zed/blob/e09d1f018fca98faff8e8eb3c8beddf9d29e2231/crates/gpui/examples/focus_visible.rs)
- [CoreVideo surface](https://github.com/zed-industries/zed/blob/e09d1f018fca98faff8e8eb3c8beddf9d29e2231/crates/gpui/src/elements/surface.rs)
- [Native view contract](https://github.com/zed-industries/zed/blob/e09d1f018fca98faff8e8eb3c8beddf9d29e2231/crates/gpui/src/window/native_view.rs)
- [Accessibility guide](https://github.com/zed-industries/zed/blob/e09d1f018fca98faff8e8eb3c8beddf9d29e2231/crates/gpui/src/_accessibility.rs)
- [Linux Wayland accessibility implementation](https://github.com/zed-industries/zed/blob/e09d1f018fca98faff8e8eb3c8beddf9d29e2231/crates/gpui_linux/src/linux/wayland/window.rs)
- [Android upstream issue](https://github.com/zed-industries/zed/issues/43207)
- [Community Edition status](https://github.com/gpui-ce/gpui-ce)
- [VideoLAN libVLC](https://www.videolan.org/vlc/libvlc.html)
