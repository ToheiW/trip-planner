# 03: Image Capture, Normalized Sizing, Manual Card Resize & Lightbox

**What to build:** Add full visual media support to **Cards** so travelers can paste screenshots (`Cmd+V` on empty **Canvas** or directly onto a selected **Card**), drag image files from macOS Finder onto the **Canvas**, or pick images via the native macOS file picker. Images save verbatim into `assets/<trip-id>/` with automatic orphan cleanup on replace or delete; **Cards** start at a normalized default size so large screenshots never randomly dwarf smaller photos, while offering a **Fill** / **Fit** image toggle, click-to-Lightbox full-resolution preview, and persisted manual corner resize handles to visually highlight favorite options.

**Blocked by:** 02: Custom Svelte DOM Canvas & Text/Link Cards

**Status:** ready-for-agent

- [ ] Pressing `Cmd+V` on an empty **Canvas** with a clipboard image saves the image verbatim into the **Trip**'s **Vault** asset folder and spawns an image **Card**.
- [ ] Pressing `Cmd+V` with an image or URL while a **Card** is selected (and no text input is focused) attaches or replaces that **Card**'s image or `source_url`, removing the previous image file from disk if no longer referenced.
- [ ] Dragging image files from macOS Finder onto the **Canvas** or choosing files via the native macOS file picker (from the top toolbar or inside a **Card**'s editor) ingests images into the **Vault** and creates/updates **Cards**.
- [ ] Deleting a **Card** (or replacing its image) cleans up its unused asset file from the **Vault**.
- [ ] Newly created image **Cards** start at a normalized default width and capped thumbnail height regardless of source resolution or aspect ratio, with **Fill** (`object-cover`) as the default and a per-**Card** toggle to **Fit** (uncropped within the preview box).
- [ ] Clicking a **Card**'s image opens a full-resolution Lightbox overlay that can be dismissed with Escape or clicking outside.
- [ ] Every **Card** provides a manual corner resize handle (clamped to sensible min/max bounds) whose resized dimensions persist to SQLite.
- [ ] Rust **Vault** Service integration tests verify image ingestion, asset replacement, orphan file cleanup, `image_fit` persistence, and resize dimension persistence.
- [ ] Svelte App integration tests verify `Cmd+V` onto empty **Canvas** vs. selected **Card**, file-picker import, Fill/Fit toggling, Lightbox open/close, and manual corner resizing.
