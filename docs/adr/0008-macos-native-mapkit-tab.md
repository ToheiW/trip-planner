# macOS-Native MapKit Interactive Map Tab and Cached Route Polylines

Add **Map** as a 3rd peer workspace tab (`Canvas | Schedule | Map`) powered by Apple's native macOS `MKMapView` embedded as an AppKit subview aligned to a non-overlapping rectangle beside Svelte toolbar and side-panel chrome, and extend SQLite `route_cache` to persist Driving and Walking `MKRoute.polyline` geometry alongside cached route metrics.

## Considered Options

- **WebView vector map (`MapLibre GL JS` + `OpenFreeMap`)**: Smooth DOM/Svelte layering and cross-platform support with zero API keys, but `openfreemap.org` and `openstreetmap.org` are blocked behind China's Great Firewall without a VPN, OSM detail in mainland China is sparse, and OSM's WGS-84 tiles misalign by ~100–700 m against the GCJ-02 coordinates Apple's `MKLocalSearch` returns inside mainland China.
- **WebView raster map (`Leaflet` + CARTO / OpenStreetMap tiles)**: Lightweight and easy to layer inside Svelte, but shares the same mainland China connectivity, data-detail, and GCJ-02 coordinate offset issues as OpenFreeMap, with lower visual fidelity on Retina displays.
- **Apple MapKit JS inside the WebView**: Uses Apple Maps styling in HTML/DOM, but requires a paid Apple Developer Program membership (\$99/year) to sign JWT tokens, violating the zero-paid-API constraint.
- **Static `MKMapSnapshotter` images only**: Free, native Apple Maps quality, and easy to layer in HTML, but cannot provide interactive panning, zooming, clustering, or marker/route exploration.
- **Separate native macOS pop-out window (`NSWindow` hosting `MKMapView`)**: Eliminates AppKit-over-WebView z-ordering constraints and enables side-by-side viewing, but splits the single-window tabbed **Trip** workflow and requires duplicating rich Svelte **Card** inspection and scheduling controls in AppKit or coordinating state across two windows.

## Consequences

Native `MKMapView` runs locally on macOS with zero API keys or paid developer accounts, works natively inside mainland China without a VPN via Apple's AutoNavi (AMap) data partnership, and aligns 1:1 with the GCJ-02/WGS-84 coordinates already returned by `MKLocalSearch` and `MKDirections`. Because an AppKit `MKMapView` sits above Tauri's `WKWebView`, all **Map** tab controls (Day/Scope selector, **Category** filters, map style toggle, `Routes` toggle, list/inspector stack, and inline `Add to Day…` picker) live strictly beside the map rectangle with no downward HTML popovers crossing over it, and the native view hides cleanly whenever a full-window Svelte modal opens. Driving and Walking `MKRoute.polyline` geometry is cached in SQLite `route_cache` (so revisiting a day works offline and avoids MapKit throttling), while Transit legs and offline/loading states render dashed geodesic connectors. Non-macOS builds and Vitest suites substitute a deterministic Svelte stub map surface behind the `MapOperations` platform seam.
