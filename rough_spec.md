# Visual Trip Canvas & Scheduler — MVP Specification

## 1. Overview
A local-first, offline macOS desktop application for visual trip planning (international vacations, island/city trips, cycling routes, hiking, and weekend getaways). It combines an infinite spatial canvas for pasting and comparing screenshots/social posts with a collapsible day-by-day schedule drawer that exports into a clean, shareable itinerary.

## 2. Target Platform & Tech Stack
* **Platform:** macOS (offline-first desktop app; mobile/sharing handled via exported HTML/PDF)
* **Framework:** Tauri v2 (Rust backend + TypeScript frontend)
* **Frontend:** Svelte + TypeScript + Tailwind CSS
* **Canvas Library:** **Svelte Flow (`@xyflow/svelte`)** — DOM-based rendering so cards support real clickable links, text notes, tags, and interactive buttons. Connection handles hidden to act as a pure spatial card board with pan/zoom and group frames.
* **Database:** Local SQLite (bundled via Rust)
* **File Storage:** Managed local vault folder (`~/TripVault/<trip-id>/`)

## 3. File & Data Architecture
* **Clipboard-First Storage:** When the user hits `Cmd+V` on the canvas with an image in the clipboard, the Rust backend saves the image file locally into `~/TripVault/<trip-id>/assets/` and creates a corresponding card node in SQLite.
* **No Scraping Fragility:** Instead of brittle Instagram/TikTok scrapers, users paste a screenshot + optional URL/caption. Works 100% offline and never breaks.

### High-Level SQLite Schema
* `trips` (`id`, `title`, `start_date`, `num_days`, `created_at`, `updated_at`)
* `canvas_groups` (`id`, `trip_id`, `title`, `color`, `pos_x`, `pos_y`, `width`, `height`)
* `cards` (`id`, `trip_id`, `group_id`, `title`, `notes`, `source_url`, `image_path`, `pos_x`, `pos_y`, `width`, `height`, `created_at`)
* `schedule_items` (`id`, `trip_id`, `card_id`, `day_number`, `time_slot`, `sort_order`) — `time_slot` in `('morning', 'afternoon', 'evening')`

## 4. Core MVP Features (v1)

### 1. Clipboard-First Inspiration Canvas
* **Trip Sidebar:** Switch between trips (e.g., *Siquijor Island, PH*, *Highlands Camping*, *Weekend Cycling Route*, *Osaka, JP*).
* **Instant Paste (`Cmd+V`):** Paste screenshots, photos, or links anywhere on the canvas to spawn a draggable visual card.
* **Spatial Clustering:** Drag cards freely and organize them into labeled, color-coded group frames (e.g., *Stay: Glamping / Beach Resort*, *Do/Eat: Tubod Marine Sanctuary*, *Snorkeling & Hike*, *Logistics*) to compare options side-by-side.
* **Card Content:** Image thumbnail, editable title, short notes, clickable source URL, and a quick action to send to a schedule day.

### 2. Canvas-to-Schedule Drawer
* **Collapsible Right Sidebar:** Displays tabs for `Day 1`, `Day 2`, `Day 3`, etc., divided into **Morning**, **Afternoon**, and **Evening** slots.
* **Drag-to-Schedule:** Drag winning cards from the canvas into a time slot (or click a card's "Add to Day" button).
* **Non-Destructive:** Cards added to the schedule remain on the canvas (with a subtle badge indicating which day they're scheduled for), while unpicked cards stay on the board as backup options.

### 3. Shareable Itinerary Exporter
* **One-Click Export:** Generates a clean, chronological itinerary from the Schedule Drawer.
* **Formats:**
  * **Single-File Offline HTML:** Self-contained HTML with embedded base64 thumbnails, notes, and clickable links—easy to AirDrop to a phone for airplane-mode reference or drop into a group chat.
  * **Print-Ready PDF:** Clean formatted layout for sharing or printing.

## 5. UI & Visual Reference
Refer to the generated UI mockups (`watermarked_img_4108331859281669756.jpg`, right panels) and architecture sketch (`watermarked_img_129222375868302937.jpg`, right page):
* **Style:** Open, tactile, dot-grid infinite canvas with soft pastel group frames, crisp white photo cards, and a clean macOS top toolbar (add card, group, zoom, delete).
* **Screen 1 (Canvas + Schedule Drawer):** Left trip list, central dot-grid canvas with grouped hotel/activity cards, and right-hand collapsible `Canvas-to-Schedule` drawer showing Day 1–3 Morning/Afternoon/Evening slots and the blue "Export Shareable Itinerary (Generate HTML / PDF)" button.
* **Screen 2 (Full Canvas View):** Wide spatial board showing color-coded cluster frames (*Stay*, *Do/Eat*, *Snorkeling & Hike*, *Logistics*) for side-by-side visual comparison.

## 6. Explicitly Cut from v1
* Interactive maps or GPX track rendering.
* Automatic social media (Instagram/TikTok) URL scraping.
* Real-time multiplayer editing or cloud sync.