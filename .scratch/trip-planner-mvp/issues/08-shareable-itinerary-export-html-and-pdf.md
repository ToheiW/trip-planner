# 08: Shareable Itinerary Export (Offline HTML, Backup Appendix & Print-Ready PDF)

**What to build:** Deliver one-click shareable **Itinerary** export from the **Schedule** drawer so travelers can take their finished plan offline on their phone or print/share it cleanly. Supports exporting (1) a self-contained, mobile-friendly Offline HTML file (with downscaled, JPEG-compressed base64 thumbnails, notes, per-entry notes, and clickable source URLs) via a native macOS Save dialog, (2) an optional "Include unscheduled backup ideas" toggle that appends unscheduled **Canvas** **Cards** grouped hierarchically by their **Group** nesting, and (3) a Print-Ready PDF rendered from the exact same HTML layout with `@media print` styling via macOS native print/PDF support.

**Blocked by:** 03: Image Capture, Normalized Sizing, Manual Card Resize & Lightbox, 04: Nested Auto-Layout Groups, 06: Canvas-to-Schedule Linking, Day Badges & Safe Card Deletion

**Status:** ready-for-agent

- [ ] Clicking "Export Shareable Itinerary" in the **Schedule** drawer opens an export popover/dialog offering Offline HTML and Print-Ready PDF plus an "Include unscheduled backup ideas" toggle (defaulting to off).
- [ ] Exporting Offline HTML prompts for a destination via the native macOS Save dialog and writes a single self-contained, mobile-responsive `.html` file with zero external network dependencies.
- [ ] Exported Offline HTML presents every day in order (with optional calendar dates), every non-empty **Section**, and every **Schedule Entry** with its title, notes, per-entry note, clickable source URL, and downscaled JPEG-compressed base64 thumbnail (max ~800px wide) while leaving original **Vault** images untouched.
- [ ] When "Include unscheduled backup ideas" is enabled, the exported **Itinerary** appends an appendix of **Cards** not linked to any **Schedule Entry**, organized under nested headings mirroring their **Group** hierarchy (plus an Ungrouped section if applicable).
- [ ] Exporting Print-Ready PDF renders the exact same **Itinerary** HTML with clean `@media print` CSS (page breaks, crisp print typography, no clipped cards) and triggers macOS native print/PDF export through the platform adapter.
- [ ] Rust **Vault** Service integration tests verify chronological day/**Section**/entry rendering, image downscaling and base64 embedding, clickable link escaping/rendering, per-entry notes, and the hierarchical Backup Ideas appendix toggle (on vs. off).
- [ ] Svelte App integration tests verify the export UI flow, toggle state propagation, and Offline HTML / Print-Ready PDF invocation through the typed platform adapter.
