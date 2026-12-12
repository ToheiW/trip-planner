# Trip Planner

**Turn unstructured travel inspiration into a day-by-day itinerary — completely local, visual, and private.**

Trip Planner is a local-first desktop app for macOS (with an optional built-in MCP server for AI assistants) that bridges the gap between messy travel notes and a real schedule. Collect photos, links, prices, and places on a free-form **Canvas**, arrange them into a day-by-day **Schedule** with travel times and budget tracking, explore everything on an interactive native **Map**, and export a clean offline **Itinerary** to take with you.

![Trip Planner Canvas showing grouped travel cards with photos, categories, prices, and locations](docs/screenshots/canvas.png)

---

## Why Trip Planner?

- **Local-first & private** — Everything lives in a single **Vault** folder on your machine (`~/TripVault`) backed by SQLite and your saved images. No accounts, no subscriptions, no cloud lock-in.
- **Think visually first** — Paste screenshots (`⌘V`), import photos, drop links, and organize **Cards** into color-coded **Groups** before committing to specific days.
- **Schedule with real logistics** — Drag or add **Cards** into day-by-day **Sections**, see automatic **Travel Legs** (driving, transit, or walking time and distance) between stops, and track **Prices** against your **Trip Budget**.
- **See the geography** — Plot every located **Card** and **Schedule Entry** on a native Apple Maps **Map** with category-colored pins, day filters, and per-day routes.
- **Plan alongside your AI assistant** — Connect the included `trip-planner-mcp` server to Gemini, Claude Desktop, Cursor, or Antigravity to brainstorm, add cards, build schedules, and export itineraries with live sync in the desktop app.

---

## Key Features

### 1. Visual Canvas
Collect ideas without forcing them into a rigid table.
- **Cards** hold photos (paste from clipboard, drag-and-drop, or import files), notes, source links, a **Category**, an optional **Price** (exact or min–max range), and a **Location**.
- **Groups** are pastel, color-coded containers (`Sights & Shrines`, `Food & Tea`, `Places to Stay`, etc.) that automatically lay out **Cards** and optional nested sub-**Groups** as you add them.
- Filter the **Canvas** by **Category**, pan and zoom freely, and click **Fit All** to frame your whole trip at a glance.

### 2. Day-by-Day Schedule & Budget Tracking
Turn your favorite **Cards** into a concrete plan without losing your original ideas.

![Trip Planner Schedule board with day columns, sections, travel legs, and budget progress](docs/screenshots/schedule.png)

- **Reusable Cards** — Link a **Card** to one or more days (for example, a hotel across Nights 1–3) or add standalone **Schedule Entries** for flights, trains, and quick notes.
- **Custom Sections** — Every day starts with an `All-Day` **Section** and lets you add custom **Sections** like `Morning`, `Afternoon`, or `Evening`.
- **Automatic Travel Legs** — Consecutive located stops on the same day automatically display estimated travel time and distance, with a trip-wide default mode (`Driving`, `Transit`, or `Walking`) and per-leg overrides.
- **Price & Budget Rollups** — Linked **Schedule Entries** inherit their **Card**'s **Price** (or override it per night/stop). Track per-section subtotals, per-day totals, and overall spend against your optional **Trip Budget**.
- **Offline Itinerary Export** — Export a self-contained HTML **Itinerary** (or print to PDF) with your full schedule, optional budget breakdown, and optional unscheduled backup ideas.

### 3. Interactive Native Map
Spot geographic clusters and avoid cross-town backtracking.

![Trip Planner native macOS Map view showing Kyoto locations and day badges](docs/screenshots/map.png)

- View every located **Card** and standalone **Schedule Entry** plotted with **Category**-colored pins and day badges (`D1`, `D2`, etc.).
- Filter by **All**, **Unscheduled**, or a single day to inspect that day's stop order and **Travel Leg** routes.
- Click any marker or list item to open the inspector, jump straight to the **Card** on the **Canvas**, or schedule it directly into a day.

### 4. AI Co-Planning via MCP (Optional)
Trip Planner ships with `trip-planner-mcp`, a standalone local [Model Context Protocol (MCP)](https://modelcontextprotocol.io) server that reads and writes your **Vault** directly.
- Ask your AI assistant to research destinations, create **Groups** and **Cards** (with images, **Categories**, and **Prices**), draft a multi-day **Schedule**, or export an HTML **Itinerary**.
- When the desktop app is open side-by-side, it automatically detects commits from `trip-planner-mcp` and live-refreshes your **Canvas**, **Schedule**, and **Map** in under a second.
- See [docs/mcp.md](docs/mcp.md) for full client setup instructions and the complete list of 28 MCP tools.

---

## Installation (macOS)

### Prerequisites
- **macOS** (Apple Silicon or Intel)
- **Rust toolchain** (`1.90+`) — install via [rustup.rs](https://rustup.rs)
- **Node.js** (`20+`) and `npm`

### Build & Install Everything
Clone the repository and run the installer script:

```sh
git clone https://github.com/ToheiW/trip-planner.git
cd trip-planner
./install.sh
```

`install.sh` will:
1. Build and install **`Trip Planner.app`** into `/Applications` (or `~/Applications` if `/Applications` isn't writable).
2. Build and install the **`trip-planner-mcp`** binary into `~/.local/bin`.
3. Print ready-to-paste MCP configuration snippets for the Gemini Mac App, Antigravity, Claude Desktop, Cursor, and Gemini CLI.

#### Installer Options
```sh
./install.sh --skip-mcp                 # Desktop app only
./install.sh --skip-app                 # MCP server only
./install.sh --vault ~/MyCustomVault    # Use a custom Vault path in printed MCP config
./install.sh --app-dir ~/Applications   # Custom app install directory
```

---

## Where Your Data Lives

All trips, cards, schedules, cached routes, and saved photos are stored locally in your **Vault**:

```text
~/TripVault/
├── trip_planner.db     # SQLite database (WAL mode)
└── assets/             # Saved card images, organized by trip
```

Because your **Vault** is just a normal folder, you can back it up with Time Machine, iCloud Drive, or any folder sync tool you prefer.

---

## Development

```sh
# Install frontend dependencies
npm install

# Run the desktop app in development mode
npm run tauri dev

# Run frontend unit & integration tests
npm test

# Type-check Svelte & TypeScript
npm run check

# Run Rust workspace tests
cargo test
```

For architecture notes and domain terminology, see [GLOSSARY.md](GLOSSARY.md) and [docs/mcp.md](docs/mcp.md).
