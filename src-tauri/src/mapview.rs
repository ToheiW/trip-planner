use serde::{Deserialize, Serialize};

pub const NATIVE_MAP_EVENT_NAME: &str = "native-map-event";

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NativeMapRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AppKitRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum NativeMapStyle {
    Standard,
    Satellite,
    Hybrid,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum NativeMapDisplayPriority {
    Low,
    High,
    Required,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NativeMapMarker {
    pub id: String,
    pub title: String,
    pub subtitle: Option<String>,
    pub latitude: f64,
    pub longitude: f64,
    pub category_color: Option<String>,
    pub scheduled: bool,
    pub glyph_text: Option<String>,
    pub display_priority: NativeMapDisplayPriority,
    pub clustering_identifier: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NativeMapPolyline {
    pub id: String,
    pub coordinates: Vec<[f64; 2]>,
    pub dashed: bool,
    pub highlighted: bool,
    pub dimmed: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NativeMapSyncInput {
    pub visible: bool,
    pub rect: NativeMapRect,
    pub style: NativeMapStyle,
    pub markers: Vec<NativeMapMarker>,
    pub polylines: Vec<NativeMapPolyline>,
    pub selected_marker_id: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NativeMapRegion {
    pub center_lat: f64,
    pub center_lng: f64,
    pub span_lat_delta: f64,
    pub span_lng_delta: f64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum NativeMapEvent {
    MarkerSelected {
        #[serde(rename = "markerId")]
        marker_id: String,
    },
    BackgroundClicked,
}

/// Converts a WebView CSS rect (top-left origin, y increasing downward, logical points)
/// to a macOS AppKit `NSView` frame (bottom-left origin unless `is_flipped == true`).
pub fn css_rect_to_appkit_frame(
    css_rect: NativeMapRect,
    content_height: f64,
    is_flipped: bool,
) -> AppKitRect {
    let width = if css_rect.width.is_finite() {
        css_rect.width.max(0.0)
    } else {
        0.0
    };
    let height = if css_rect.height.is_finite() {
        css_rect.height.max(0.0)
    } else {
        0.0
    };
    let x = if css_rect.x.is_finite() {
        css_rect.x
    } else {
        0.0
    };
    let y = if css_rect.y.is_finite() {
        css_rect.y
    } else {
        0.0
    };
    let safe_content_height = if content_height.is_finite() {
        content_height.max(0.0)
    } else {
        0.0
    };

    let appkit_y = if is_flipped {
        y
    } else {
        safe_content_height - y - height
    };

    AppKitRect {
        x,
        y: appkit_y,
        width,
        height,
    }
}

#[cfg(target_os = "macos")]
mod macos {
    use super::*;
    use std::ffi::{c_char, c_int, c_void, CStr, CString};
    use std::sync::{Arc, Mutex};
    use tauri::{AppHandle, Emitter, Manager, WebviewWindow};

    type TPMapEventCallback = extern "C" fn(*const c_char, *mut c_void);

    extern "C" {
        fn tp_mapview_ensure(
            ns_window_ptr: *mut c_void,
            callback: TPMapEventCallback,
            user_data: *mut c_void,
        ) -> *mut c_void;
        fn tp_mapview_content_metrics(
            controller_ptr: *mut c_void,
            out_height: *mut f64,
            out_is_flipped: *mut c_int,
        ) -> c_int;
        fn tp_mapview_set_frame(
            controller_ptr: *mut c_void,
            x: f64,
            y: f64,
            width: f64,
            height: f64,
        );
        fn tp_mapview_sync(controller_ptr: *mut c_void, payload_json: *const c_char);
        fn tp_mapview_hide(controller_ptr: *mut c_void);
        fn tp_mapview_fit_region(
            controller_ptr: *mut c_void,
            center_lat: f64,
            center_lng: f64,
            span_lat_delta: f64,
            span_lng_delta: f64,
            animated: c_int,
        );
        fn tp_mapview_focus_marker(
            controller_ptr: *mut c_void,
            marker_id: *const c_char,
            lat: f64,
            lng: f64,
            animated: c_int,
        );
        fn tp_mapview_destroy(controller_ptr: *mut c_void);
    }

    struct CallbackContext {
        app_handle: AppHandle,
    }

    extern "C" fn on_native_map_event(event_json: *const c_char, user_data: *mut c_void) {
        if event_json.is_null() || user_data.is_null() {
            return;
        }
        unsafe {
            let ctx = &*(user_data as *const CallbackContext);
            if let Ok(raw) = CStr::from_ptr(event_json).to_str() {
                if let Ok(parsed) = serde_json::from_str::<NativeMapEvent>(raw) {
                    let _ = ctx.app_handle.emit(NATIVE_MAP_EVENT_NAME, parsed);
                }
            }
        }
    }

    struct ControllerSlot {
        controller_ptr: usize,
        callback_ctx_ptr: usize,
    }

    #[derive(Clone, Default)]
    pub struct NativeMapState {
        slot: Arc<Mutex<Option<ControllerSlot>>>,
    }

    impl NativeMapState {
        pub fn is_supported(&self) -> bool {
            true
        }

        fn ensure_controller_on_main_thread(
            &self,
            window: &WebviewWindow,
        ) -> Result<usize, String> {
            let mut guard = self
                .slot
                .lock()
                .map_err(|_| "Native map state lock poisoned".to_string())?;
            if let Some(existing) = guard.as_ref() {
                return Ok(existing.controller_ptr);
            }

            let ns_window = window
                .ns_window()
                .map_err(|e| format!("Failed to access NSWindow: {e}"))?;
            let ctx = Box::new(CallbackContext {
                app_handle: window.app_handle().clone(),
            });
            let ctx_ptr = Box::into_raw(ctx);
            let controller = unsafe {
                tp_mapview_ensure(ns_window, on_native_map_event, ctx_ptr as *mut c_void)
            };
            if controller.is_null() {
                unsafe {
                    drop(Box::from_raw(ctx_ptr));
                }
                return Err("Failed to initialize native MKMapView controller".to_string());
            }

            let ptr_val = controller as usize;
            *guard = Some(ControllerSlot {
                controller_ptr: ptr_val,
                callback_ctx_ptr: ctx_ptr as usize,
            });
            Ok(ptr_val)
        }

        pub fn sync(&self, window: &WebviewWindow, input: NativeMapSyncInput) -> Result<(), String> {
            let visible = input.visible;
            let css_rect = input.rect;
            let payload_json = serde_json::to_string(&input)
                .map_err(|e| format!("Failed to serialize map sync payload: {e}"))?;
            let c_json = CString::new(payload_json)
                .map_err(|e| format!("Invalid map sync JSON string: {e}"))?;
            let state = self.clone();
            let win = window.clone();
            window
                .run_on_main_thread(move || {
                    if let Ok(ptr) = state.ensure_controller_on_main_thread(&win) {
                        unsafe {
                            if visible {
                                let mut content_height: f64 = 0.0;
                                let mut is_flipped: c_int = 0;
                                if tp_mapview_content_metrics(
                                    ptr as *mut c_void,
                                    &mut content_height,
                                    &mut is_flipped,
                                ) != 0
                                {
                                    let frame = css_rect_to_appkit_frame(
                                        css_rect,
                                        content_height,
                                        is_flipped != 0,
                                    );
                                    tp_mapview_set_frame(
                                        ptr as *mut c_void,
                                        frame.x,
                                        frame.y,
                                        frame.width,
                                        frame.height,
                                    );
                                }
                            }
                            tp_mapview_sync(ptr as *mut c_void, c_json.as_ptr());
                        }
                    }
                })
                .map_err(|e| format!("Failed to dispatch sync_native_map to main thread: {e}"))
        }

        pub fn hide(&self, window: &WebviewWindow) -> Result<(), String> {
            let ptr = {
                let guard = self
                    .slot
                    .lock()
                    .map_err(|_| "Native map state lock poisoned".to_string())?;
                guard.as_ref().map(|s| s.controller_ptr)
            };
            let Some(ptr) = ptr else {
                return Ok(());
            };
            window
                .run_on_main_thread(move || unsafe {
                    tp_mapview_hide(ptr as *mut c_void);
                })
                .map_err(|e| format!("Failed to dispatch hide_native_map to main thread: {e}"))
        }

        pub fn fit_region(
            &self,
            window: &WebviewWindow,
            region: NativeMapRegion,
            animated: bool,
        ) -> Result<(), String> {
            let state = self.clone();
            let win = window.clone();
            window
                .run_on_main_thread(move || {
                    if let Ok(ptr) = state.ensure_controller_on_main_thread(&win) {
                        unsafe {
                            tp_mapview_fit_region(
                                ptr as *mut c_void,
                                region.center_lat,
                                region.center_lng,
                                region.span_lat_delta,
                                region.span_lng_delta,
                                if animated { 1 } else { 0 },
                            );
                        }
                    }
                })
                .map_err(|e| format!("Failed to dispatch fit_native_map to main thread: {e}"))
        }

        pub fn focus_marker(
            &self,
            window: &WebviewWindow,
            marker_id: String,
            latitude: f64,
            longitude: f64,
            animated: bool,
        ) -> Result<(), String> {
            let c_id = CString::new(marker_id)
                .map_err(|e| format!("Invalid marker ID string: {e}"))?;
            let state = self.clone();
            let win = window.clone();
            window
                .run_on_main_thread(move || {
                    if let Ok(ptr) = state.ensure_controller_on_main_thread(&win) {
                        unsafe {
                            tp_mapview_focus_marker(
                                ptr as *mut c_void,
                                c_id.as_ptr(),
                                latitude,
                                longitude,
                                if animated { 1 } else { 0 },
                            );
                        }
                    }
                })
                .map_err(|e| {
                    format!("Failed to dispatch focus_native_map_marker to main thread: {e}")
                })
        }

        pub fn destroy(&self) {
            if let Ok(mut guard) = self.slot.lock() {
                if let Some(slot) = guard.take() {
                    unsafe {
                        tp_mapview_destroy(slot.controller_ptr as *mut c_void);
                        drop(Box::from_raw(slot.callback_ctx_ptr as *mut CallbackContext));
                    }
                }
            }
        }
    }
}

#[cfg(not(target_os = "macos"))]
mod fallback {
    use super::*;
    use tauri::WebviewWindow;

    #[derive(Clone, Default)]
    pub struct NativeMapState;

    impl NativeMapState {
        pub fn is_supported(&self) -> bool {
            false
        }

        pub fn sync(
            &self,
            _window: &WebviewWindow,
            _input: NativeMapSyncInput,
        ) -> Result<(), String> {
            Ok(())
        }

        pub fn hide(&self, _window: &WebviewWindow) -> Result<(), String> {
            Ok(())
        }

        pub fn fit_region(
            &self,
            _window: &WebviewWindow,
            _region: NativeMapRegion,
            _animated: bool,
        ) -> Result<(), String> {
            Ok(())
        }

        pub fn focus_marker(
            &self,
            _window: &WebviewWindow,
            _marker_id: String,
            _latitude: f64,
            _longitude: f64,
            _animated: bool,
        ) -> Result<(), String> {
            Ok(())
        }

        pub fn destroy(&self) {}
    }
}

#[cfg(target_os = "macos")]
pub use macos::NativeMapState;

#[cfg(not(target_os = "macos"))]
pub use fallback::NativeMapState;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_css_top_left_rect_to_appkit_bottom_left_frame() {
        // Window 1280x800, Trips sidebar 256px + Map list 300px = x 556px,
        // Header 56px + MapToolbar 44px = y 100px, remaining height 700px.
        let css = NativeMapRect {
            x: 556.0,
            y: 100.0,
            width: 724.0,
            height: 700.0,
        };
        let frame = css_rect_to_appkit_frame(css, 800.0, false);
        assert_eq!(
            frame,
            AppKitRect {
                x: 556.0,
                y: 0.0,
                width: 724.0,
                height: 700.0,
            }
        );
    }

    #[test]
    fn converts_css_rect_with_bottom_margin_and_collapsed_sidebar() {
        // Window height 640px, y = 100px, height = 480px -> AppKit y = 60px from bottom.
        let css = NativeMapRect {
            x: 300.0,
            y: 100.0,
            width: 660.0,
            height: 480.0,
        };
        let frame = css_rect_to_appkit_frame(css, 640.0, false);
        assert_eq!(
            frame,
            AppKitRect {
                x: 300.0,
                y: 60.0,
                width: 660.0,
                height: 480.0,
            }
        );
    }

    #[test]
    fn preserves_y_when_content_view_is_flipped() {
        let css = NativeMapRect {
            x: 256.0,
            y: 100.0,
            width: 704.0,
            height: 540.0,
        };
        let frame = css_rect_to_appkit_frame(css, 640.0, true);
        assert_eq!(
            frame,
            AppKitRect {
                x: 256.0,
                y: 100.0,
                width: 704.0,
                height: 540.0,
            }
        );
    }

    #[test]
    fn clamps_negative_and_non_finite_dimensions_safely() {
        let css = NativeMapRect {
            x: f64::NAN,
            y: 100.0,
            width: -40.0,
            height: f64::INFINITY,
        };
        let frame = css_rect_to_appkit_frame(css, 720.0, false);
        assert_eq!(
            frame,
            AppKitRect {
                x: 0.0,
                y: 620.0,
                width: 0.0,
                height: 0.0,
            }
        );
    }

    #[test]
    fn native_map_event_roundtrips_json_wire_format() {
        let selected = NativeMapEvent::MarkerSelected {
            marker_id: "card:c1".to_string(),
        };
        let json = serde_json::to_string(&selected).unwrap();
        assert_eq!(json, r#"{"kind":"marker_selected","markerId":"card:c1"}"#);
        let parsed: NativeMapEvent = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed, selected);

        let bg: NativeMapEvent = serde_json::from_str(r#"{"kind":"background_clicked"}"#).unwrap();
        assert_eq!(bg, NativeMapEvent::BackgroundClicked);
    }
}
