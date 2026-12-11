use serde::Serialize;
use serde_json::{json, Number, Value};
use trip_planner_core::itinerary::{format_minor_amount, format_price_range};
use trip_planner_core::vault::{
    BudgetRollup, BudgetStatus, CategoryBudgetSummary, PriceRange, TripBudgetSummary,
    VaultService, DEFAULT_TRIP_CURRENCY, MAX_MONETARY_MINOR,
};

use crate::protocol::ToolError;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SemanticPrice {
    pub min: Value,
    pub max: Value,
    pub formatted: String,
}

impl SemanticPrice {
    pub fn from_range(range: PriceRange, currency: &str) -> Self {
        Self {
            min: minor_to_json_major(range.min_minor),
            max: minor_to_json_major(range.max_minor),
            formatted: format_price_range(range.min_minor, range.max_minor, currency),
        }
    }

    pub fn from_optional_bounds(
        min_minor: Option<i64>,
        max_minor: Option<i64>,
        currency: &str,
    ) -> Option<Self> {
        match (min_minor, max_minor) {
            (Some(min_minor), Some(max_minor)) => Some(Self::from_range(
                PriceRange {
                    min_minor,
                    max_minor,
                },
                currency,
            )),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SemanticRollup {
    pub min: Option<Value>,
    pub max: Option<Value>,
    pub formatted: Option<String>,
    pub priced_count: usize,
    pub unpriced_count: usize,
}

impl SemanticRollup {
    pub fn from_rollup(rollup: &BudgetRollup, currency: &str) -> Self {
        if rollup.has_priced_items() {
            Self {
                min: Some(minor_to_json_major(rollup.min_minor)),
                max: Some(minor_to_json_major(rollup.max_minor)),
                formatted: Some(format_price_range(
                    rollup.min_minor,
                    rollup.max_minor,
                    currency,
                )),
                priced_count: rollup.priced_count,
                unpriced_count: rollup.unpriced_count,
            }
        } else {
            Self {
                min: None,
                max: None,
                formatted: None,
                priced_count: 0,
                unpriced_count: rollup.unpriced_count,
            }
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum SemanticBudgetStatus {
    #[serde(rename_all = "camelCase")]
    Within {
        remaining_min: Value,
        remaining_max: Value,
        formatted: String,
    },
    #[serde(rename_all = "camelCase")]
    Straddling {
        remaining_max: Value,
        overage_max: Value,
        formatted: String,
    },
    #[serde(rename_all = "camelCase")]
    Over {
        overage_min: Value,
        overage_max: Value,
        formatted: String,
    },
}

impl SemanticBudgetStatus {
    pub fn from_status(status: &BudgetStatus, currency: &str) -> Self {
        match status {
            BudgetStatus::Within {
                remaining_min_minor,
                remaining_max_minor,
            } => {
                let formatted = if remaining_min_minor == remaining_max_minor {
                    format!("{} left", format_minor_amount(*remaining_min_minor, currency))
                } else {
                    format!(
                        "{}–{} left",
                        format_minor_amount(*remaining_min_minor, currency),
                        format_minor_amount(*remaining_max_minor, currency)
                    )
                };
                Self::Within {
                    remaining_min: minor_to_json_major(*remaining_min_minor),
                    remaining_max: minor_to_json_major(*remaining_max_minor),
                    formatted,
                }
            }
            BudgetStatus::Straddling {
                remaining_max_minor,
                overage_max_minor,
            } => Self::Straddling {
                remaining_max: minor_to_json_major(*remaining_max_minor),
                overage_max: minor_to_json_major(*overage_max_minor),
                formatted: format!(
                    "up to {} over",
                    format_minor_amount(*overage_max_minor, currency)
                ),
            },
            BudgetStatus::Over {
                overage_min_minor,
                overage_max_minor,
            } => {
                let formatted = if overage_min_minor == overage_max_minor {
                    format!("{} over", format_minor_amount(*overage_min_minor, currency))
                } else {
                    format!(
                        "{}–{} over",
                        format_minor_amount(*overage_min_minor, currency),
                        format_minor_amount(*overage_max_minor, currency)
                    )
                };
                Self::Over {
                    overage_min: minor_to_json_major(*overage_min_minor),
                    overage_max: minor_to_json_major(*overage_max_minor),
                    formatted,
                }
            }
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SemanticCategoryBudget {
    pub category_id: Option<String>,
    pub category_name: String,
    pub color: Option<String>,
    pub subtotal: SemanticRollup,
}

impl SemanticCategoryBudget {
    pub fn from_summary(summary: &CategoryBudgetSummary, currency: &str) -> Self {
        Self {
            category_id: summary.category_id.clone(),
            category_name: summary.category_name.clone(),
            color: summary.color.clone(),
            subtotal: SemanticRollup::from_rollup(&summary.rollup, currency),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SemanticBudgetSummary {
    pub currency: String,
    pub budget: Option<Value>,
    pub budget_formatted: Option<String>,
    pub total: SemanticRollup,
    pub status: Option<SemanticBudgetStatus>,
    pub categories: Vec<SemanticCategoryBudget>,
}

impl SemanticBudgetSummary {
    pub fn from_summary(summary: &TripBudgetSummary) -> Self {
        let currency = summary.currency.as_str();
        Self {
            currency: summary.currency.clone(),
            budget: summary.budget_minor.map(minor_to_json_major),
            budget_formatted: summary
                .budget_minor
                .map(|b| format_minor_amount(b, currency)),
            total: SemanticRollup::from_rollup(&summary.total, currency),
            status: summary
                .status
                .as_ref()
                .map(|s| SemanticBudgetStatus::from_status(s, currency)),
            categories: summary
                .categories
                .iter()
                .map(|c| SemanticCategoryBudget::from_summary(c, currency))
                .collect(),
        }
    }
}

pub fn minor_to_json_major(minor: i64) -> Value {
    if minor % 100 == 0 {
        json!(minor / 100)
    } else {
        let sign = if minor < 0 { "-" } else { "" };
        let abs = minor.unsigned_abs();
        let whole = abs / 100;
        let cents = abs % 100;
        let formatted = if cents % 10 == 0 {
            format!("{sign}{whole}.{}", cents / 10)
        } else {
            format!("{sign}{whole}.{cents:02}")
        };
        serde_json::from_str::<Value>(&formatted).unwrap_or_else(|_| json!(minor as f64 / 100.0))
    }
}

/// Strictly converts a non-negative JSON major-unit decimal number (at most 2 decimal places)
/// into 1/100 integer minor units without floating-point rounding drift.
pub fn parse_major_number_to_minor(num: &Number, field_name: &str) -> Result<i64, ToolError> {
    if let Some(u) = num.as_u64() {
        let max_major = (MAX_MONETARY_MINOR as u64) / 100;
        if u > max_major {
            return Err(ToolError::InvalidParams(format!(
                "{field_name} exceeds maximum allowed amount ({max_major})"
            )));
        }
        return Ok((u as i64) * 100);
    }

    if let Some(i) = num.as_i64() {
        if i < 0 {
            return Err(ToolError::InvalidParams(format!(
                "{field_name} cannot be negative"
            )));
        }
        let max_major = MAX_MONETARY_MINOR / 100;
        if i > max_major {
            return Err(ToolError::InvalidParams(format!(
                "{field_name} exceeds maximum allowed amount ({max_major})"
            )));
        }
        return Ok(i * 100);
    }

    let Some(f) = num.as_f64() else {
        return Err(ToolError::InvalidParams(format!(
            "{field_name} must be a finite number"
        )));
    };
    if !f.is_finite() {
        return Err(ToolError::InvalidParams(format!(
            "{field_name} must be a finite number"
        )));
    }
    if f < 0.0 {
        return Err(ToolError::InvalidParams(format!(
            "{field_name} cannot be negative"
        )));
    }

    let raw = num.to_string();
    parse_decimal_str_to_minor(&raw, field_name)
}

fn parse_decimal_str_to_minor(raw: &str, field_name: &str) -> Result<i64, ToolError> {
    let trimmed = raw.trim();
    if trimmed.starts_with('-') {
        return Err(ToolError::InvalidParams(format!(
            "{field_name} cannot be negative"
        )));
    }

    let (mantissa, exp) = match trimmed.find(['e', 'E']) {
        Some(idx) => {
            let exp_val = trimmed[idx + 1..].parse::<i32>().map_err(|_| {
                ToolError::InvalidParams(format!("{field_name} is not a valid decimal number"))
            })?;
            (&trimmed[..idx], exp_val)
        }
        None => (trimmed, 0),
    };

    let (int_part, frac_part) = match mantissa.split_once('.') {
        Some((i, f)) => (i, f),
        None => (mantissa, ""),
    };

    if !int_part.bytes().all(|b| b.is_ascii_digit())
        || !frac_part.bytes().all(|b| b.is_ascii_digit())
        || (int_part.is_empty() && frac_part.is_empty())
    {
        return Err(ToolError::InvalidParams(format!(
            "{field_name} is not a valid decimal number"
        )));
    }

    let mut digits = String::with_capacity(int_part.len() + frac_part.len());
    digits.push_str(int_part);
    digits.push_str(frac_part);

    let trimmed_digits = digits.trim_start_matches('0');
    if trimmed_digits.is_empty() {
        return Ok(0);
    }

    // Shift needed to express the value in 1/100 minor units (multiply by 10^(exp - frac_len + 2)).
    let total_shift = exp as i64 - frac_part.len() as i64 + 2;

    let minor_str = if total_shift < 0 {
        let trim_count = (-total_shift) as usize;
        if trim_count >= trimmed_digits.len() {
            return Err(ToolError::InvalidParams(format!(
                "{field_name} must have at most 2 decimal places"
            )));
        }
        let split_at = trimmed_digits.len() - trim_count;
        let (head, tail) = trimmed_digits.split_at(split_at);
        if tail.bytes().any(|b| b != b'0') {
            return Err(ToolError::InvalidParams(format!(
                "{field_name} must have at most 2 decimal places"
            )));
        }
        head.to_string()
    } else {
        let pad = total_shift as usize;
        if trimmed_digits.len().saturating_add(pad) > 13 {
            return Err(ToolError::InvalidParams(format!(
                "{field_name} exceeds maximum allowed amount ({})",
                MAX_MONETARY_MINOR / 100
            )));
        }
        let mut s = String::with_capacity(trimmed_digits.len() + pad);
        s.push_str(trimmed_digits);
        for _ in 0..pad {
            s.push('0');
        }
        s
    };

    let minor = minor_str.parse::<i64>().map_err(|_| {
        ToolError::InvalidParams(format!(
            "{field_name} exceeds maximum allowed amount ({})",
            MAX_MONETARY_MINOR / 100
        ))
    })?;
    if minor > MAX_MONETARY_MINOR {
        return Err(ToolError::InvalidParams(format!(
            "{field_name} exceeds maximum allowed amount ({})",
            MAX_MONETARY_MINOR / 100
        )));
    }
    Ok(minor)
}

/// Parses optional create-time `price_min` / `price_max` major-unit numbers.
/// Providing `price_min` alone sets an exact price (`min == max`).
pub fn parse_create_price_bounds(
    price_min: Option<&Number>,
    price_max: Option<&Number>,
) -> Result<(Option<i64>, Option<i64>), ToolError> {
    match (price_min, price_max) {
        (None, None) => Ok((None, None)),
        (None, Some(_)) => Err(ToolError::InvalidParams(
            "price_max cannot be provided without price_min".into(),
        )),
        (Some(min_num), None) => {
            let min_minor = parse_major_number_to_minor(min_num, "price_min")?;
            Ok((Some(min_minor), Some(min_minor)))
        }
        (Some(min_num), Some(max_num)) => {
            let min_minor = parse_major_number_to_minor(min_num, "price_min")?;
            let max_minor = parse_major_number_to_minor(max_num, "price_max")?;
            if max_minor < min_minor {
                return Err(ToolError::InvalidParams(
                    "price_max cannot be less than price_min".into(),
                ));
            }
            Ok((Some(min_minor), Some(max_minor)))
        }
    }
}

/// Parses optional/nullable patch-time `price_min` / `price_max` major-unit numbers.
/// - Both omitted -> `(None, None)` (preserve existing price)
/// - `price_min: null` (with `price_max` omitted or `null`) -> `(Some(None), Some(None))` (clear price)
/// - `price_min: <num>` (with `price_max` omitted or `null`) -> exact price `(Some(Some(min)), Some(Some(min)))`
/// - `price_min: <num>` + `price_max: <num>` -> validated range
/// - `price_max` provided without `price_min` -> error
pub fn parse_patch_price_bounds(
    price_min: Option<Option<&Number>>,
    price_max: Option<Option<&Number>>,
) -> Result<(Option<Option<i64>>, Option<Option<i64>>), ToolError> {
    match (price_min, price_max) {
        (None, None) => Ok((None, None)),
        (Some(None), None) | (Some(None), Some(None)) => Ok((Some(None), Some(None))),
        (None, Some(None)) => Err(ToolError::InvalidParams(
            "To clear price, pass price_min: null (optionally with price_max: null)".into(),
        )),
        (None, Some(Some(_))) | (Some(None), Some(Some(_))) => Err(ToolError::InvalidParams(
            "price_max cannot be provided without price_min".into(),
        )),
        (Some(Some(min_num)), None) | (Some(Some(min_num)), Some(None)) => {
            let min_minor = parse_major_number_to_minor(min_num, "price_min")?;
            Ok((Some(Some(min_minor)), Some(Some(min_minor))))
        }
        (Some(Some(min_num)), Some(Some(max_num))) => {
            let min_minor = parse_major_number_to_minor(min_num, "price_min")?;
            let max_minor = parse_major_number_to_minor(max_num, "price_max")?;
            if max_minor < min_minor {
                return Err(ToolError::InvalidParams(
                    "price_max cannot be less than price_min".into(),
                ));
            }
            Ok((Some(Some(min_minor)), Some(Some(max_minor))))
        }
    }
}

pub fn parse_patch_budget(
    budget: Option<Option<&Number>>,
) -> Result<Option<Option<i64>>, ToolError> {
    match budget {
        None => Ok(None),
        Some(None) => Ok(Some(None)),
        Some(Some(num)) => Ok(Some(Some(parse_major_number_to_minor(num, "budget")?))),
    }
}

pub fn resolve_trip_currency(vault: &VaultService, trip_id: &str) -> String {
    vault
        .list_trips()
        .ok()
        .and_then(|trips| trips.into_iter().find(|t| t.id == trip_id))
        .map(|t| t.currency)
        .unwrap_or_else(|| DEFAULT_TRIP_CURRENCY.to_string())
}

pub fn resolve_trip_currency_for_day(
    vault: &VaultService,
    trip_id_hint: Option<&str>,
    day_id: &str,
) -> String {
    if let Some(trip_id) = trip_id_hint {
        return resolve_trip_currency(vault, trip_id);
    }
    if let Ok(trips) = vault.list_trips() {
        for trip in trips {
            if let Ok(days) = vault.get_trip_schedule_days(&trip.id) {
                if days.iter().any(|d| d.id == day_id) {
                    return trip.currency;
                }
            }
        }
    }
    DEFAULT_TRIP_CURRENCY.to_string()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn parses_valid_major_decimals_without_float_drift() {
        let cases = [
            (json!(0), 0),
            (json!(480), 48_000),
            (json!(12.5), 1_250),
            (json!(12.50), 1_250),
            (json!(19.99), 1_999),
            (json!(0.01), 1),
            (json!(1000000000), 100_000_000_000),
        ];
        for (val, expected) in cases {
            let num = val.as_number().unwrap();
            assert_eq!(
                parse_major_number_to_minor(num, "price").unwrap(),
                expected,
                "failed for {val}"
            );
        }
    }

    #[test]
    fn rejects_invalid_major_decimals() {
        for bad in [
            json!(-1),
            json!(-0.01),
            json!(12.345),
            json!(0.001),
            json!(1000000000.01),
            json!(1000000001),
        ] {
            let num = bad.as_number().unwrap();
            assert!(
                parse_major_number_to_minor(num, "price").is_err(),
                "expected error for {bad}"
            );
        }
    }

    #[test]
    fn converts_minor_back_to_clean_major_json() {
        assert_eq!(minor_to_json_major(0), json!(0));
        assert_eq!(minor_to_json_major(48_000), json!(480));
        assert_eq!(minor_to_json_major(1_250), json!(12.5));
        assert_eq!(minor_to_json_major(1_999), json!(19.99));
        assert_eq!(minor_to_json_major(1), json!(0.01));
    }
}
