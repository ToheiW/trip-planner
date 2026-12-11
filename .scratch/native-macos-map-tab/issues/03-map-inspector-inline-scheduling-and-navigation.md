# 03: Map Location Inspector, Inline Scheduling & Two-Way Navigation

**What to build:** Connect clicking any marker on the **Map** or any row in the left list to a 2-mode List ↔ Inspector panel stack with rich **Card** / **Schedule Entry** details, an inline `Add to Day…` scheduling accordion (zero overlays crossing `MKMapView`), one-click `Jump to Canvas` / `Jump to Schedule` / `Open in Apple Maps`, and `Show on Map` entry points from **Canvas** and **Schedule**.

**Blocked by:** 02: Map Workspace Tab, Native MKMapView Surface & All-Locations View

**Status:** ready-for-agent

- [ ] Clicking a marker on the **Map** (native event or stub click) or a row in the left panel selects and focuses that marker and swaps the 300px left panel cleanly into Inspector mode without resizing or shifting the map rectangle; clicking `← Back`, pressing `Escape`, or clicking empty map background returns to List mode and clears selection.
- [ ] Inspector displays optional 16:9 cover image (when present on a **Card**), title, **Category** pill, **Price** range (formatted in the **Trip**'s currency), scheduled Day/Section badges (or muted `Unscheduled` badge), **Location** display name, address, coordinates (`tabular-nums`), and notes.
- [ ] For **Cards**, clicking `Add to Day…` expands an inline Day + **Section** picker directly inside the left panel flow (never rendering a floating popover over `MKMapView`), scheduling the **Card** into the chosen **Section** and immediately upgrading its marker and scheduled Day badges.
- [ ] Sticky Inspector action bar provides `Jump to Canvas` (for **Cards** — switches to **Canvas**, centers viewport on the **Card**, and selects it), `Jump to Schedule` (for scheduled items — switches to **Schedule** and scrolls to/highlights the **Schedule Entry**), and `Open in Apple Maps`.
- [ ] Located **Cards** (inside the **Location** popover on **Canvas**) and located **Schedule Entries** (on **Schedule**) expose a `Show on Map` action that switches to the **Map** tab and focuses/selects that exact **Location**'s marker.
- [ ] Vitest tests verify marker/row selection, Inspector details & dismissal (`← Back`, `Escape`, map background click), inline `Add to Day…`, and two-way `Show on Map` ↔ `Jump to Canvas` / `Jump to Schedule` navigation.
