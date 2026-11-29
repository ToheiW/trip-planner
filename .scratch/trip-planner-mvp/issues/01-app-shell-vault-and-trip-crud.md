# 01: App Shell, Vault Initialization & Trip CRUD

**What to build:** Stand up the runnable offline-first macOS Tauri v2 (Rust + Svelte + TypeScript + Tailwind) desktop app backed by a single user-visible **Vault** (`~/TripVault/`, per ADR-0001) containing one bundled SQLite database and per-**Trip** asset folders. Establish the Rust **Vault** Service facade, the typed frontend transport/platform adapter, and both testing harnesses so users can create a **Trip** (title, optional start date, default 3 days), browse and switch between **Trips** in the left sidebar, edit **Trip** settings, and delete a **Trip** with confirmation (removing its database records and stored assets).

**Blocked by:** None (can start immediately)

**Status:** ready-for-agent

- [ ] Launching the app initializes the user-visible **Vault** directory (`~/TripVault/`), runs SQLite migrations automatically, and loads any existing **Trips** offline.
- [ ] Users can create a new **Trip** with a title, an optional start date, and an initial number of days (defaulting to 3), and each newly created day is initialized with its default permanent **All-Day** **Section**.
- [ ] All **Trips** appear in the left sidebar and clicking a **Trip** switches the active **Trip** immediately.
- [ ] Users can edit a **Trip**'s title and optional start date (and add days when increasing duration).
- [ ] Deleting a **Trip** requires confirmation and removes both its SQLite records and its `assets/<trip-id>/` directory from the **Vault**.
- [ ] Backend integration tests run through the Rust **Vault** Service seam against a real temporary **Vault** directory and real SQLite database (zero mocks) covering **Trip** CRUD, default day/**Section** initialization, and asset directory cleanup.
- [ ] Frontend integration tests render the Svelte app against an in-memory typed backend/platform adapter covering creating, switching, editing, and confirming deletion of a **Trip**.
