use serde::{Deserialize, Deserializer, Serialize};
use thiserror::Error;

use super::location::{DistanceUnit, Location, TravelMode};

pub fn deserialize_optional_nullable<'de, D, T>(
    deserializer: D,
) -> Result<Option<Option<T>>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    Option::<T>::deserialize(deserializer).map(Some)
}

#[derive(Debug, Error)]
pub enum VaultError {
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
    #[error("Database error: {0}")]
    Db(#[from] rusqlite::Error),
    #[error("Validation error: {0}")]
    Validation(String),
    #[error("Not found: {0}")]
    NotFound(String),
    #[error("Vault error: {0}")]
    Internal(String),
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Trip {
    pub id: String,
    pub title: String,
    pub start_date: Option<String>,
    pub currency: String,
    pub budget_minor: Option<i64>,
    pub default_travel_mode: TravelMode,
    pub distance_unit: DistanceUnit,
    pub camera_x: f64,
    pub camera_y: f64,
    pub camera_zoom: f64,
    pub camera_initialized: bool,
    pub day_count: usize,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ScheduleEntry {
    pub id: String,
    pub section_id: String,
    pub card_id: Option<String>,
    pub title: Option<String>,
    pub notes: Option<String>,
    pub price_min_minor: Option<i64>,
    pub price_max_minor: Option<i64>,
    pub category_id: Option<String>,
    pub location: Option<Location>,
    pub travel_mode_override: Option<TravelMode>,
    pub sort_order: i64,
    #[serde(default)]
    pub linked_card: Option<Card>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Section {
    pub id: String,
    pub day_id: String,
    pub name: String,
    pub is_default_all_day: bool,
    pub sort_order: i64,
    pub entries: Vec<ScheduleEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ScheduleDay {
    pub id: String,
    pub trip_id: String,
    pub sort_order: i64,
    pub sections: Vec<Section>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Category {
    pub id: String,
    pub trip_id: String,
    pub name: String,
    pub color: String,
    pub sort_order: i64,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateCategoryInput {
    pub trip_id: String,
    pub name: String,
    pub color: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateCategoryInput {
    pub id: String,
    pub name: String,
    pub color: String,
}

#[derive(Debug, Clone)]
pub struct UpdateCategoryFieldsInput {
    pub id: String,
    pub name: Option<String>,
    pub color: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeleteCategoryResult {
    pub deleted_category_id: String,
    pub cleared_card_count: usize,
    pub cleared_entry_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TripSnapshot {
    pub cards: Vec<Card>,
    pub groups: Vec<Group>,
    pub categories: Vec<Category>,
    pub schedule_days: Vec<ScheduleDay>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FullTripSnapshot {
    pub trip: Trip,
    pub cards: Vec<Card>,
    pub groups: Vec<Group>,
    pub categories: Vec<Category>,
    pub schedule_days: Vec<ScheduleDay>,
}

impl From<FullTripSnapshot> for TripSnapshot {
    fn from(snapshot: FullTripSnapshot) -> Self {
        Self {
            cards: snapshot.cards,
            groups: snapshot.groups,
            categories: snapshot.categories,
            schedule_days: snapshot.schedule_days,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateTripInput {
    pub title: String,
    pub start_date: Option<String>,
    pub day_count: Option<usize>,
    #[serde(default)]
    pub currency: Option<String>,
    #[serde(default)]
    pub budget_minor: Option<i64>,
    #[serde(default)]
    pub default_travel_mode: Option<TravelMode>,
    #[serde(default)]
    pub distance_unit: Option<DistanceUnit>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TrimDaysMode {
    MoveToLastDayAllDay,
    DeleteEntries,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateTripInput {
    pub id: String,
    pub title: String,
    pub start_date: Option<String>,
    pub day_count: Option<usize>,
    #[serde(default)]
    pub trim_mode: Option<TrimDaysMode>,
    #[serde(default)]
    pub currency: Option<String>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "deserialize_optional_nullable"
    )]
    pub budget_minor: Option<Option<i64>>,
    #[serde(default)]
    pub default_travel_mode: Option<TravelMode>,
    #[serde(default)]
    pub distance_unit: Option<DistanceUnit>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PatchTripInput {
    pub id: String,
    pub title: Option<String>,
    pub start_date: Option<Option<String>>,
    pub day_count: Option<usize>,
    #[serde(default)]
    pub trim_mode: Option<TrimDaysMode>,
    #[serde(default)]
    pub currency: Option<String>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "deserialize_optional_nullable"
    )]
    pub budget_minor: Option<Option<i64>>,
    #[serde(default)]
    pub default_travel_mode: Option<TravelMode>,
    #[serde(default)]
    pub distance_unit: Option<DistanceUnit>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateStandaloneEntryInput {
    pub section_id: String,
    pub title: String,
    pub notes: Option<String>,
    #[serde(default)]
    pub price_min_minor: Option<i64>,
    #[serde(default)]
    pub price_max_minor: Option<i64>,
    #[serde(default)]
    pub category_id: Option<String>,
    #[serde(default)]
    pub location: Option<Location>,
    #[serde(default)]
    pub travel_mode_override: Option<TravelMode>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateLinkedEntryInput {
    pub section_id: String,
    pub card_id: String,
    pub notes: Option<String>,
    #[serde(default)]
    pub price_min_minor: Option<i64>,
    #[serde(default)]
    pub price_max_minor: Option<i64>,
    #[serde(default)]
    pub travel_mode_override: Option<TravelMode>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateScheduleEntryInput {
    pub id: String,
    pub title: Option<String>,
    pub notes: Option<String>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "deserialize_optional_nullable"
    )]
    pub price_min_minor: Option<Option<i64>>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "deserialize_optional_nullable"
    )]
    pub price_max_minor: Option<Option<i64>>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "deserialize_optional_nullable"
    )]
    pub category_id: Option<Option<String>>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "deserialize_optional_nullable"
    )]
    pub location: Option<Option<Location>>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "deserialize_optional_nullable"
    )]
    pub travel_mode_override: Option<Option<TravelMode>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateScheduleEntryTravelModeInput {
    pub entry_id: String,
    pub travel_mode_override: Option<TravelMode>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MoveScheduleEntryInput {
    pub entry_id: String,
    pub target_section_id: String,
    pub target_index: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateTripCameraInput {
    pub trip_id: String,
    pub camera_x: f64,
    pub camera_y: f64,
    pub camera_zoom: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Card {
    pub id: String,
    pub trip_id: String,
    pub group_id: Option<String>,
    pub category_id: Option<String>,
    pub sort_order: i64,
    pub title: Option<String>,
    pub notes: Option<String>,
    pub source_url: Option<String>,
    pub price_min_minor: Option<i64>,
    pub price_max_minor: Option<i64>,
    pub location: Option<Location>,
    pub image_path: Option<String>,
    pub image_fit: String,
    pub pos_x: f64,
    pub pos_y: f64,
    pub width: f64,
    pub image_height: f64,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateCardInput {
    pub trip_id: String,
    pub title: Option<String>,
    pub notes: Option<String>,
    pub source_url: Option<String>,
    #[serde(default)]
    pub category_id: Option<String>,
    #[serde(default)]
    pub price_min_minor: Option<i64>,
    #[serde(default)]
    pub price_max_minor: Option<i64>,
    #[serde(default)]
    pub location: Option<Location>,
    pub pos_x: f64,
    pub pos_y: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateCardInput {
    pub id: String,
    pub title: Option<String>,
    pub notes: Option<String>,
    pub source_url: Option<String>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "deserialize_optional_nullable"
    )]
    pub category_id: Option<Option<String>>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "deserialize_optional_nullable"
    )]
    pub price_min_minor: Option<Option<i64>>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "deserialize_optional_nullable"
    )]
    pub price_max_minor: Option<Option<i64>>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "deserialize_optional_nullable"
    )]
    pub location: Option<Option<Location>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateCardLocationInput {
    pub card_id: String,
    pub location: Option<Location>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateCardCategoryInput {
    pub card_id: String,
    pub category_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateCardPriceInput {
    pub card_id: String,
    pub price_min_minor: Option<i64>,
    pub price_max_minor: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateCardPositionInput {
    pub id: String,
    pub pos_x: f64,
    pub pos_y: f64,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum DeleteCardMode {
    DeleteEntries,
    DetachEntries,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateCardFromImageBytesInput {
    pub trip_id: String,
    pub bytes: Vec<u8>,
    pub extension: String,
    pub pos_x: f64,
    pub pos_y: f64,
    pub title: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateCardFromImageFileInput {
    pub trip_id: String,
    pub file_path: String,
    pub pos_x: f64,
    pub pos_y: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AttachImageBytesInput {
    pub card_id: String,
    pub bytes: Vec<u8>,
    pub extension: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AttachImageFileInput {
    pub card_id: String,
    pub file_path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateCardImageFitInput {
    pub id: String,
    pub image_fit: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateCardSizeInput {
    pub id: String,
    pub width: f64,
    pub image_height: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Group {
    pub id: String,
    pub trip_id: String,
    pub parent_group_id: Option<String>,
    pub title: String,
    pub color: String,
    pub sort_order: i64,
    pub pos_x: f64,
    pub pos_y: f64,
    pub wrap_width: Option<f64>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateGroupInput {
    pub trip_id: String,
    pub parent_group_id: Option<String>,
    pub title: String,
    pub color: Option<String>,
    pub pos_x: f64,
    pub pos_y: f64,
    pub wrap_width: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateGroupInput {
    pub id: String,
    pub title: String,
    pub color: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateGroupPositionInput {
    pub id: String,
    pub pos_x: f64,
    pub pos_y: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateGroupWrapWidthInput {
    pub id: String,
    pub wrap_width: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MoveGroupInput {
    pub group_id: String,
    pub target_parent_group_id: Option<String>,
    pub target_index: Option<usize>,
    pub pos_x: Option<f64>,
    pub pos_y: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MoveCardInput {
    pub card_id: String,
    pub target_group_id: Option<String>,
    pub target_index: Option<usize>,
    pub pos_x: Option<f64>,
    pub pos_y: Option<f64>,
}

/// Pre-validated image payload for atomic batch Card creation (used by MCP local/remote image support).
#[derive(Debug, Clone, Default)]
pub struct PreloadedImage {
    pub bytes: Vec<u8>,
    pub extension: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CardImageAsset {
    pub card_id: String,
    pub relative_path: String,
    pub bytes: Vec<u8>,
}

#[derive(Debug, Clone, Default)]
pub struct BatchCardInput {
    pub title: Option<String>,
    pub notes: Option<String>,
    pub source_url: Option<String>,
    pub category_id: Option<String>,
    pub price_min_minor: Option<i64>,
    pub price_max_minor: Option<i64>,
    pub location: Option<Location>,
    pub image_fit: Option<String>,
    pub image: Option<PreloadedImage>,
}

#[derive(Debug, Clone)]
pub struct CreateCardsBatchInput {
    pub trip_id: String,
    pub group_id: Option<String>,
    pub cards: Vec<BatchCardInput>,
}

#[derive(Debug, Clone)]
pub struct CreateGroupNodeInput {
    pub title: String,
    pub color: Option<String>,
    pub cards: Vec<BatchCardInput>,
    pub subgroups: Vec<CreateGroupNodeInput>,
}

#[derive(Debug, Clone)]
pub struct CreateGroupTreeInput {
    pub trip_id: String,
    pub parent_group_id: Option<String>,
    pub root: CreateGroupNodeInput,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CreatedGroupTree {
    pub group: Group,
    pub cards: Vec<Card>,
    pub subgroups: Vec<CreatedGroupTree>,
}

#[derive(Debug, Clone)]
pub struct UpdateCardFieldsInput {
    pub id: String,
    pub title: Option<Option<String>>,
    pub notes: Option<Option<String>>,
    pub source_url: Option<Option<String>>,
    pub category_id: Option<Option<String>>,
    pub price_min_minor: Option<Option<i64>>,
    pub price_max_minor: Option<Option<i64>>,
    pub location: Option<Option<Location>>,
    pub image_fit: Option<String>,
}

#[derive(Debug, Clone)]
pub struct UpdateGroupFieldsInput {
    pub id: String,
    pub title: Option<String>,
    pub color: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeleteGroupResult {
    pub deleted_group_id: String,
    pub promoted_to_parent_group_id: Option<String>,
    pub promoted_card_ids: Vec<String>,
    pub promoted_group_ids: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScheduleSectionTarget {
    SectionId {
        section_id: String,
        expected_trip_id: Option<String>,
    },
    DaySection {
        trip_id: String,
        day_number: usize,
        section_name: Option<String>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BatchScheduleEntryKind {
    Linked { card_id: String },
    Standalone { title: String },
}

#[derive(Debug, Clone, PartialEq)]
pub struct BatchScheduleEntryInput {
    pub target: ScheduleSectionTarget,
    pub kind: BatchScheduleEntryKind,
    pub notes: Option<String>,
    pub price_min_minor: Option<i64>,
    pub price_max_minor: Option<i64>,
    pub category_id: Option<String>,
    pub location: Option<Location>,
    pub travel_mode_override: Option<TravelMode>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CreatedSectionSummary {
    pub id: String,
    pub day_id: String,
    pub day_number: usize,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedScheduleEntry {
    pub entry: ScheduleEntry,
    pub day_id: String,
    pub day_number: usize,
    pub section_name: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BatchAddScheduleEntriesResult {
    pub entries: Vec<ResolvedScheduleEntry>,
    pub created_sections: Vec<CreatedSectionSummary>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PatchScheduleEntryInput {
    pub id: String,
    pub title: Option<String>,
    pub notes: Option<Option<String>>,
    pub price_min_minor: Option<Option<i64>>,
    pub price_max_minor: Option<Option<i64>>,
    pub category_id: Option<Option<String>>,
    pub location: Option<Option<Location>>,
    pub travel_mode_override: Option<Option<TravelMode>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SemanticMoveScheduleEntryTarget {
    SectionId(String),
    DaySection {
        day_number: usize,
        section_name: Option<String>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MoveScheduleEntrySemanticInput {
    pub entry_id: String,
    pub expected_trip_id: Option<String>,
    pub target: SemanticMoveScheduleEntryTarget,
    pub target_index: Option<usize>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MoveScheduleEntrySemanticResult {
    pub entry: ResolvedScheduleEntry,
    pub section_created: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScheduleDayTarget {
    DayId(String),
    TripDay { trip_id: String, day_number: usize },
}

#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedSectionResult {
    pub section: Section,
    pub day_number: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeleteSectionSummary {
    pub deleted_section_id: String,
    pub day_id: String,
    pub all_day_section_id: String,
    pub rescued_entry_count: usize,
}
