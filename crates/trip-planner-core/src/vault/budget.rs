use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use super::types::{FullTripSnapshot, ScheduleDay, ScheduleEntry, Section, VaultError};

pub const DEFAULT_TRIP_CURRENCY: &str = "CNY";

/// Upper bound of 1 billion major units in 1/100 minor units (`100 = 1.00`),
/// keeping rollup sums safely within both `i64` and JS `Number.MAX_SAFE_INTEGER`.
pub const MAX_MONETARY_MINOR: i64 = 100_000_000_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PriceRange {
    pub min_minor: i64,
    pub max_minor: i64,
}

impl PriceRange {
    pub fn is_free(&self) -> bool {
        self.min_minor == 0 && self.max_minor == 0
    }

    pub fn is_exact(&self) -> bool {
        self.min_minor == self.max_minor
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EffectiveEntryPrice {
    pub range: Option<PriceRange>,
    pub is_override: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BudgetRollup {
    pub min_minor: i64,
    pub max_minor: i64,
    pub priced_count: usize,
    pub unpriced_count: usize,
}

impl BudgetRollup {
    pub fn has_priced_items(&self) -> bool {
        self.priced_count > 0
    }

    pub fn total_count(&self) -> usize {
        self.priced_count + self.unpriced_count
    }

    pub fn add_price(&mut self, range: Option<PriceRange>) {
        match range {
            Some(price) => {
                self.min_minor = self.min_minor.saturating_add(price.min_minor);
                self.max_minor = self.max_minor.saturating_add(price.max_minor);
                self.priced_count += 1;
            }
            None => {
                self.unpriced_count += 1;
            }
        }
    }

    pub fn merge(&mut self, other: &BudgetRollup) {
        self.min_minor = self.min_minor.saturating_add(other.min_minor);
        self.max_minor = self.max_minor.saturating_add(other.max_minor);
        self.priced_count += other.priced_count;
        self.unpriced_count += other.unpriced_count;
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum BudgetStatus {
    Within {
        #[serde(rename = "remainingMinMinor")]
        remaining_min_minor: i64,
        #[serde(rename = "remainingMaxMinor")]
        remaining_max_minor: i64,
    },
    Straddling {
        #[serde(rename = "remainingMaxMinor")]
        remaining_max_minor: i64,
        #[serde(rename = "overageMaxMinor")]
        overage_max_minor: i64,
    },
    Over {
        #[serde(rename = "overageMinMinor")]
        overage_min_minor: i64,
        #[serde(rename = "overageMaxMinor")]
        overage_max_minor: i64,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SectionBudgetSummary {
    pub section_id: String,
    pub rollup: BudgetRollup,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DayBudgetSummary {
    pub day_id: String,
    pub rollup: BudgetRollup,
    pub sections: Vec<SectionBudgetSummary>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CategoryBudgetSummary {
    pub category_id: Option<String>,
    pub category_name: String,
    pub color: Option<String>,
    pub rollup: BudgetRollup,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TripBudgetSummary {
    pub currency: String,
    pub budget_minor: Option<i64>,
    pub total: BudgetRollup,
    pub status: Option<BudgetStatus>,
    pub days: Vec<DayBudgetSummary>,
    pub categories: Vec<CategoryBudgetSummary>,
}

pub fn normalize_and_validate_currency(raw: Option<&str>) -> Result<String, VaultError> {
    match raw {
        None => Ok(DEFAULT_TRIP_CURRENCY.to_string()),
        Some(value) => {
            let normalized = value.trim().to_ascii_uppercase();
            if normalized.len() == 3 && normalized.bytes().all(|b| b.is_ascii_alphabetic()) {
                Ok(normalized)
            } else {
                Err(VaultError::Validation(format!(
                    "Invalid currency code '{value}'; expected a 3-letter ISO code (e.g. CNY, USD, EUR)"
                )))
            }
        }
    }
}

pub fn validate_budget_minor(value: Option<i64>) -> Result<Option<i64>, VaultError> {
    match value {
        None => Ok(None),
        Some(amount) if amount < 0 => Err(VaultError::Validation(
            "Trip Budget cannot be negative".into(),
        )),
        Some(amount) if amount > MAX_MONETARY_MINOR => Err(VaultError::Validation(format!(
            "Trip Budget exceeds maximum allowed amount ({MAX_MONETARY_MINOR} minor units)"
        ))),
        Some(amount) => Ok(Some(amount)),
    }
}

pub fn validate_price_bounds(
    min_minor: Option<i64>,
    max_minor: Option<i64>,
) -> Result<Option<PriceRange>, VaultError> {
    match (min_minor, max_minor) {
        (None, None) => Ok(None),
        (Some(_), None) | (None, Some(_)) => Err(VaultError::Validation(
            "Price min and max must both be provided or both be empty".into(),
        )),
        (Some(min), Some(max)) => {
            if min < 0 || max < 0 {
                return Err(VaultError::Validation("Price cannot be negative".into()));
            }
            if min > max {
                return Err(VaultError::Validation(
                    "Price min cannot exceed price max".into(),
                ));
            }
            if max > MAX_MONETARY_MINOR {
                return Err(VaultError::Validation(format!(
                    "Price exceeds maximum allowed amount ({MAX_MONETARY_MINOR} minor units)"
                )));
            }
            Ok(Some(PriceRange {
                min_minor: min,
                max_minor: max,
            }))
        }
    }
}

pub fn resolve_effective_entry_price(entry: &ScheduleEntry) -> EffectiveEntryPrice {
    if let (Some(min_minor), Some(max_minor)) = (entry.price_min_minor, entry.price_max_minor) {
        return EffectiveEntryPrice {
            range: Some(PriceRange {
                min_minor,
                max_minor,
            }),
            is_override: entry.card_id.is_some(),
        };
    }

    if let Some(card) = entry.linked_card.as_ref() {
        if let (Some(min_minor), Some(max_minor)) = (card.price_min_minor, card.price_max_minor) {
            return EffectiveEntryPrice {
                range: Some(PriceRange {
                    min_minor,
                    max_minor,
                }),
                is_override: false,
            };
        }
    }

    EffectiveEntryPrice {
        range: None,
        is_override: false,
    }
}

pub fn resolve_effective_entry_category_id(entry: &ScheduleEntry) -> Option<&str> {
    if entry.card_id.is_some() {
        entry
            .linked_card
            .as_ref()
            .and_then(|card| card.category_id.as_deref())
    } else {
        entry.category_id.as_deref()
    }
}

pub fn evaluate_budget_status(
    rollup: &BudgetRollup,
    budget_minor: Option<i64>,
) -> Option<BudgetStatus> {
    let budget = budget_minor?;
    if rollup.max_minor <= budget {
        Some(BudgetStatus::Within {
            remaining_min_minor: budget - rollup.max_minor,
            remaining_max_minor: budget - rollup.min_minor,
        })
    } else if rollup.min_minor <= budget {
        Some(BudgetStatus::Straddling {
            remaining_max_minor: budget - rollup.min_minor,
            overage_max_minor: rollup.max_minor - budget,
        })
    } else {
        Some(BudgetStatus::Over {
            overage_min_minor: rollup.min_minor - budget,
            overage_max_minor: rollup.max_minor - budget,
        })
    }
}

pub fn compute_section_budget(section: &Section) -> SectionBudgetSummary {
    let mut rollup = BudgetRollup::default();
    for entry in &section.entries {
        rollup.add_price(resolve_effective_entry_price(entry).range);
    }
    SectionBudgetSummary {
        section_id: section.id.clone(),
        rollup,
    }
}

pub fn compute_day_budget(day: &ScheduleDay) -> DayBudgetSummary {
    let mut rollup = BudgetRollup::default();
    let mut sections = Vec::with_capacity(day.sections.len());
    for section in &day.sections {
        let section_summary = compute_section_budget(section);
        rollup.merge(&section_summary.rollup);
        sections.push(section_summary);
    }
    DayBudgetSummary {
        day_id: day.id.clone(),
        rollup,
        sections,
    }
}

pub fn compute_trip_budget_summary(snapshot: &FullTripSnapshot) -> TripBudgetSummary {
    let mut total = BudgetRollup::default();
    let mut days = Vec::with_capacity(snapshot.schedule_days.len());
    let mut category_rollups: HashMap<Option<&str>, BudgetRollup> = HashMap::new();

    for day in &snapshot.schedule_days {
        let day_summary = compute_day_budget(day);
        total.merge(&day_summary.rollup);
        days.push(day_summary);

        for section in &day.sections {
            for entry in &section.entries {
                let effective_price = resolve_effective_entry_price(entry).range;
                let effective_category_id = resolve_effective_entry_category_id(entry);
                category_rollups
                    .entry(effective_category_id)
                    .or_default()
                    .add_price(effective_price);
            }
        }
    }

    let mut categories = Vec::new();
    for category in &snapshot.categories {
        if let Some(rollup) = category_rollups.remove(&Some(category.id.as_str())) {
            categories.push(CategoryBudgetSummary {
                category_id: Some(category.id.clone()),
                category_name: category.name.clone(),
                color: Some(category.color.clone()),
                rollup,
            });
        }
    }

    // Any remaining entries (including entries with None category_id or a dangling category_id)
    // fold into Uncategorized.
    let mut uncategorized = category_rollups.remove(&None).unwrap_or_default();
    for (_, leftover) in category_rollups {
        uncategorized.merge(&leftover);
    }
    if uncategorized.total_count() > 0 {
        categories.push(CategoryBudgetSummary {
            category_id: None,
            category_name: "Uncategorized".to_string(),
            color: None,
            rollup: uncategorized,
        });
    }

    let status = evaluate_budget_status(&total, snapshot.trip.budget_minor);

    TripBudgetSummary {
        currency: snapshot.trip.currency.clone(),
        budget_minor: snapshot.trip.budget_minor,
        total,
        status,
        days,
        categories,
    }
}
