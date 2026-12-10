use std::sync::LazyLock;

use serde::Deserialize;

use super::types::VaultError;

const RAW_CANVAS_BOUNDS: &str = include_str!("../../../../canvas-bounds.json");

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct NumericRange {
    pub min: f64,
    pub max: f64,
}

impl NumericRange {
    pub fn clamp(self, value: f64) -> f64 {
        value.clamp(self.min, self.max)
    }

    pub fn contains(self, value: f64) -> bool {
        value.is_finite() && value >= self.min && value <= self.max
    }
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct CanvasBounds {
    pub zoom: NumericRange,
    pub card_width: NumericRange,
    pub card_image_height: NumericRange,
    pub group_wrap_width: NumericRange,
}

static CANVAS_BOUNDS: LazyLock<CanvasBounds> = LazyLock::new(|| {
    let bounds: CanvasBounds =
        serde_json::from_str(RAW_CANVAS_BOUNDS).expect("canvas-bounds.json must be valid JSON");
    assert!(
        bounds.zoom.min.is_finite() && bounds.zoom.min > 0.0 && bounds.zoom.max >= bounds.zoom.min,
        "canvas-bounds.json zoom bounds must be valid"
    );
    assert!(
        bounds.card_width.min.is_finite() && bounds.card_width.max >= bounds.card_width.min,
        "canvas-bounds.json cardWidth bounds must be valid"
    );
    assert!(
        bounds.card_image_height.min.is_finite()
            && bounds.card_image_height.max >= bounds.card_image_height.min,
        "canvas-bounds.json cardImageHeight bounds must be valid"
    );
    assert!(
        bounds.group_wrap_width.min.is_finite()
            && bounds.group_wrap_width.max >= bounds.group_wrap_width.min,
        "canvas-bounds.json groupWrapWidth bounds must be valid"
    );
    bounds
});

pub(super) fn canvas_bounds() -> &'static CanvasBounds {
    &CANVAS_BOUNDS
}

pub(super) fn validate_group_wrap_width(wrap_width: Option<f64>) -> Result<(), VaultError> {
    if let Some(w) = wrap_width {
        let range = canvas_bounds().group_wrap_width;
        if !range.contains(w) {
            return Err(VaultError::Validation(format!(
                "Group wrap width must be between {}px and {}px",
                range.min, range.max
            )));
        }
    }
    Ok(())
}
