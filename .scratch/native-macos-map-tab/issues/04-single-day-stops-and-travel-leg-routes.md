# 04: Single-Day Numbered Stops & Travel Leg Routes on the Map

**What to build:** Upgrade single-Day views on the **Map** tab to display bold sequential stop numbers (`1, 2, 3…`) on markers, a chronological stop list interleaved with clickable **Travel Leg** connectors and daily travel totals, and cached solid Atlas Teal Driving/Walking polylines with dashed geodesic fallbacks for Transit, loading, and offline legs.

**Blocked by:** 01: Route Polyline Extraction & SQLite Caching, 02: Map Workspace Tab, Native MKMapView Surface & All-Locations View

**Status:** ready-for-agent

- [ ] Selecting a specific **Day** renders bold sequential stop numbers (`1`, `2`, `3…`) inside each stop's **Category**-tinted marker (combining numbers such as `1, 4` when the same **Card** appears more than once in the same day) and displays the day's chronological stops + daily travel total summary in the left panel.
- [ ] Map toolbar includes an inline `Routes` toggle that defaults ON in single-Day view and OFF in `All` view (user-toggleable), and automatically disables/pauses routes with a clear explanatory tooltip whenever a **Category** filter hides intermediate stops on a **Day**.
- [ ] Single-Day left panel interleaves slim clickable **Travel Leg** connector pills (`[ModeIcon] duration · distance`, dashed estimate, or `Same spot`) between consecutive located stops; clicking a leg highlights that route segment on the **Map** (elevated width, sibling legs dimmed) and fits the camera to its endpoints.
- [ ] Native `MKMapView` (and the Vitest/non-macOS stub) renders Driving and Walking **Travel Legs** using cached/fetched `MKRoute.polyline` geometry as solid white-cased Atlas Teal strokes, renders Transit legs and loading/offline fallbacks as dashed geodesic connectors immediately, and upgrades Driving/Walking legs smoothly in place as background polyline fetches resolve without blocking spinners.
- [ ] Pure Map projection tests, `VaultState` lazy-polyline resolution tests, and Vitest UI tests verify stop numbering (including same-day revisits), `Routes` toggle defaults & **Category**-filter pause, solid vs. dashed leg rendering, and click-to-focus **Travel Leg** behavior.
