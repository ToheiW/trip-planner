use std::collections::{HashMap, HashSet};

use super::types::{Card, Group};

/// Default starting point on an empty Canvas.
pub const EMPTY_CANVAS_ORIGIN: (f64, f64) = (80.0, 80.0);

/// Default Card width (matches SQLite column default and `CardItem.svelte`).
pub const DEFAULT_CARD_WIDTH: f64 = 240.0;

/// Default Card image height (matches SQLite column default and `CardItem.svelte`).
pub const DEFAULT_CARD_IMAGE_HEIGHT: f64 = 160.0;

/// Default horizontal width reserved for top-level Groups without an explicit `wrap_width`
/// (matches `max-width: 600px` in `GroupContainer.svelte`).
pub const DEFAULT_GROUP_WRAP_WIDTH: f64 = 600.0;

/// Minimum width of a top-level Group (`canvas-bounds.json` `groupWrapWidth.min`).
pub const MIN_TOP_LEVEL_GROUP_WIDTH: f64 = 280.0;

/// Minimum width of a nested sub-Group (`min-width: 220px` in `GroupContainer.svelte`).
pub const MIN_NESTED_GROUP_WIDTH: f64 = 220.0;

/// Generous horizontal spacing between sibling top-level Groups.
pub const GROUP_HORIZONTAL_GAP: f64 = 64.0;

/// Generous vertical spacing when wrapping to a fresh horizontal Canvas band.
pub const GROUP_ROW_VERTICAL_GAP: f64 = 80.0;

/// Target width for a horizontal row of top-level Groups (~4 default 600px Groups across).
pub const GROUP_ROW_MAX_WIDTH: f64 = 2640.0;

/// Spacing between ungrouped root Cards in an auto-placed cluster.
pub const CARD_CLUSTER_GAP: f64 = 32.0;

/// Target width for a horizontal cluster row of ungrouped Cards (~4 default 240px Cards across).
pub const CARD_CLUSTER_ROW_MAX_WIDTH: f64 = 1100.0;

// Conservative CSS geometry constants matching `CardItem.svelte` and `GroupContainer.svelte`,
// biased slightly large so real DOM rendering never exceeds the Rust estimate.
const CARD_PADDING_X: f64 = 26.0; // p-3 (12px * 2) + 2px border
const CARD_PADDING_Y: f64 = 26.0; // p-3 (12px * 2) + 2px border
const CARD_ACTION_BUTTONS_WIDTH: f64 = 84.0; // drag grip + Edit button + gap-2
const CARD_IMAGE_MARGIN_BOTTOM: f64 = 8.0; // mb-2
const CARD_TITLE_MIN_ROW_HEIGHT: f64 = 24.0;
const CARD_TITLE_LINE_HEIGHT: f64 = 22.0; // text-sm (20px) + safety
const CARD_TITLE_AVG_CHAR_WIDTH: f64 = 8.5;
const CARD_NOTES_MARGIN_TOP: f64 = 8.0; // mt-1.5 (6px) + safety
const CARD_NOTES_LINE_HEIGHT: f64 = 18.0; // text-xs (16px) + safety
const CARD_NOTES_AVG_CHAR_WIDTH: f64 = 7.2;
const CARD_URL_ROW_HEIGHT: f64 = 26.0; // mt-2 + truncated 11px link
const CARD_CATEGORY_PILL_HEIGHT: f64 = 28.0; // h-5 (20px) + mt-1.5/mb-1.5 (6px) + safety
const CARD_EMPTY_PLACEHOLDER_HEIGHT: f64 = 22.0;
const CARD_FOOTER_HEIGHT: f64 = 48.0; // mt-2.5 pt-2 border-t + badge/button row
const CARD_SAFETY_BUFFER_Y: f64 = 12.0;

const GROUP_PADDING_X: f64 = 30.0; // p-3.5 (14px * 2) + 2px border
const GROUP_PADDING_Y: f64 = 30.0; // p-3.5 (14px * 2) + 2px border
const GROUP_HEADER_HEIGHT: f64 = 42.0; // header text/button + mb-2.5
const GROUP_EMPTY_BODY_MIN_HEIGHT: f64 = 60.0; // min-h-[56px] + safety
const GROUP_FLEX_GAP: f64 = 12.0; // gap-3
const GROUP_SAFETY_BUFFER_Y: f64 = 12.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Size {
    pub width: f64,
    pub height: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl Rect {
    pub fn right(&self) -> f64 {
        self.x + self.width
    }

    pub fn bottom(&self) -> f64 {
        self.y + self.height
    }

    /// Returns true if two axis-aligned rectangles overlap with positive area.
    pub fn intersects(&self, other: &Rect) -> bool {
        self.x < other.right()
            && other.x < self.right()
            && self.y < other.bottom()
            && other.y < self.bottom()
    }

    /// Returns true if two rectangles overlap or come strictly closer than `gap` pixels.
    pub fn intersects_with_gap(&self, other: &Rect, gap: f64) -> bool {
        self.x < other.right() + gap
            && other.x < self.right() + gap
            && self.y < other.bottom() + gap
            && other.y < self.bottom() + gap
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RootItemKind {
    Group,
    Card,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RootFootprint {
    pub id: String,
    pub kind: RootItemKind,
    pub rect: Rect,
}

/// Estimates a conservative pixel footprint `(width, height)` for a rendered Card.
pub fn estimate_card_footprint(card: &Card) -> Size {
    estimate_card_fields_footprint(
        card.width,
        card.image_height,
        card.image_path.is_some(),
        card.title.as_deref(),
        card.notes.as_deref(),
        card.source_url.as_deref(),
        card.category_id.is_some(),
    )
}

/// Estimates a conservative pixel footprint for a Card from its content fields.
pub fn estimate_card_fields_footprint(
    width: f64,
    image_height: f64,
    has_image: bool,
    title: Option<&str>,
    notes: Option<&str>,
    source_url: Option<&str>,
    has_category: bool,
) -> Size {
    let resolved_width = if width.is_finite() && width > 0.0 {
        width.max(180.0)
    } else {
        DEFAULT_CARD_WIDTH
    };
    let inner_width = (resolved_width - CARD_PADDING_X).max(80.0);

    let mut height = CARD_PADDING_Y;

    if has_image {
        let img_h = if image_height.is_finite() && image_height > 0.0 {
            image_height.max(100.0)
        } else {
            DEFAULT_CARD_IMAGE_HEIGHT
        };
        height += img_h + CARD_IMAGE_MARGIN_BOTTOM;
    }

    let trimmed_title = title.map(str::trim).filter(|s| !s.is_empty());
    let trimmed_notes = notes.map(str::trim).filter(|s| !s.is_empty());
    let trimmed_url = source_url.map(str::trim).filter(|s| !s.is_empty());

    let title_height = match trimmed_title {
        Some(text) => {
            let title_col_width = (inner_width - CARD_ACTION_BUTTONS_WIDTH).max(60.0);
            let lines = estimate_wrapped_lines(text, title_col_width, CARD_TITLE_AVG_CHAR_WIDTH);
            (lines as f64 * CARD_TITLE_LINE_HEIGHT).max(CARD_TITLE_MIN_ROW_HEIGHT)
        }
        None => CARD_TITLE_MIN_ROW_HEIGHT,
    };
    height += title_height;

    if has_category {
        height += CARD_CATEGORY_PILL_HEIGHT;
    }

    if let Some(text) = trimmed_notes {
        let lines = estimate_wrapped_lines(text, inner_width, CARD_NOTES_AVG_CHAR_WIDTH);
        height += CARD_NOTES_MARGIN_TOP + (lines as f64 * CARD_NOTES_LINE_HEIGHT);
    }

    if trimmed_url.is_some() {
        height += CARD_URL_ROW_HEIGHT;
    }

    if !has_image && trimmed_title.is_none() && trimmed_notes.is_none() && trimmed_url.is_none() {
        height += CARD_EMPTY_PLACEHOLDER_HEIGHT;
    }

    height += CARD_FOOTER_HEIGHT + CARD_SAFETY_BUFFER_Y;

    Size {
        width: resolved_width,
        height,
    }
}

/// Estimates a conservative pixel footprint for a Group (top-level or nested).
///
/// Top-level Groups always reserve at least `wrap_width.unwrap_or(600.0)` horizontally so empty
/// Groups placed before their Cards are populated never expand horizontally into neighboring items.
pub fn estimate_group_footprint(group: &Group, all_cards: &[Card], all_groups: &[Group]) -> Size {
    let mut cards_by_group: HashMap<&str, Vec<&Card>> = HashMap::new();
    for card in all_cards {
        if let Some(gid) = card.group_id.as_deref() {
            cards_by_group.entry(gid).or_default().push(card);
        }
    }

    let mut groups_by_parent: HashMap<&str, Vec<&Group>> = HashMap::new();
    for g in all_groups {
        if let Some(pid) = g.parent_group_id.as_deref() {
            groups_by_parent.entry(pid).or_default().push(g);
        }
    }

    let mut visited = HashSet::new();
    estimate_top_level_group_size(group, &cards_by_group, &groups_by_parent, &mut visited)
}

/// Computes conservative bounding boxes for every root-level item (top-level Groups and ungrouped
/// Cards) on a Canvas.
pub fn estimate_root_footprints(cards: &[Card], groups: &[Group]) -> Vec<RootFootprint> {
    estimate_root_footprints_excluding(cards, groups, None, None)
}

/// Computes conservative root bounding boxes while optionally excluding a specific Group or Card ID
/// (for example, the Group currently being deleted or an item being moved).
pub fn estimate_root_footprints_excluding(
    cards: &[Card],
    groups: &[Group],
    exclude_group_id: Option<&str>,
    exclude_card_id: Option<&str>,
) -> Vec<RootFootprint> {
    let mut cards_by_group: HashMap<&str, Vec<&Card>> = HashMap::new();
    for card in cards {
        if let Some(gid) = card.group_id.as_deref() {
            cards_by_group.entry(gid).or_default().push(card);
        }
    }

    let mut groups_by_parent: HashMap<&str, Vec<&Group>> = HashMap::new();
    for g in groups {
        if let Some(pid) = g.parent_group_id.as_deref() {
            groups_by_parent.entry(pid).or_default().push(g);
        }
    }

    let mut footprints = Vec::new();

    for group in groups {
        if group.parent_group_id.is_some() {
            continue;
        }
        if exclude_group_id == Some(group.id.as_str()) {
            continue;
        }
        let mut visited = HashSet::new();
        let size =
            estimate_top_level_group_size(group, &cards_by_group, &groups_by_parent, &mut visited);
        footprints.push(RootFootprint {
            id: group.id.clone(),
            kind: RootItemKind::Group,
            rect: Rect {
                x: group.pos_x,
                y: group.pos_y,
                width: size.width,
                height: size.height,
            },
        });
    }

    for card in cards {
        if card.group_id.is_some() {
            continue;
        }
        if exclude_card_id == Some(card.id.as_str()) {
            continue;
        }
        let size = estimate_card_footprint(card);
        footprints.push(RootFootprint {
            id: card.id.clone(),
            kind: RootItemKind::Card,
            rect: Rect {
                x: card.pos_x,
                y: card.pos_y,
                width: size.width,
                height: size.height,
            },
        });
    }

    footprints
}

/// Finds an open, non-overlapping `(pos_x, pos_y)` for a new top-level Group.
pub fn find_open_position_for_group(obstacles: &[RootFootprint], size: Size) -> (f64, f64) {
    if obstacles.is_empty() {
        return EMPTY_CANVAS_ORIGIN;
    }

    let existing_groups: Vec<&RootFootprint> = obstacles
        .iter()
        .filter(|obs| obs.kind == RootItemKind::Group)
        .collect();

    let (band_origin_x, band_y) = if !existing_groups.is_empty() {
        let last_band_y = existing_groups
            .iter()
            .map(|g| g.rect.y)
            .fold(f64::NEG_INFINITY, f64::max);
        let origin_x = existing_groups
            .iter()
            .filter(|g| (g.rect.y - last_band_y).abs() < 1.0)
            .map(|g| g.rect.x)
            .fold(f64::INFINITY, f64::min);
        (origin_x, last_band_y)
    } else {
        EMPTY_CANVAS_ORIGIN
    };

    let row_max_right = band_origin_x + GROUP_ROW_MAX_WIDTH.max(size.width);
    if let Some(x) = scan_row_for_open_x(
        obstacles,
        band_y,
        size,
        band_origin_x,
        row_max_right,
        GROUP_HORIZONTAL_GAP,
    ) {
        return (x, band_y);
    }

    let max_bottom = max_obstacle_bottom(obstacles);
    let next_band_y = max_bottom + GROUP_ROW_VERTICAL_GAP;
    let fallback_x = if existing_groups.is_empty() {
        EMPTY_CANVAS_ORIGIN.0
    } else {
        band_origin_x
    };
    (fallback_x, next_band_y)
}

/// Finds an open, non-overlapping `(pos_x, pos_y)` for a new ungrouped root Card.
pub fn find_open_position_for_card(obstacles: &[RootFootprint], size: Size) -> (f64, f64) {
    if obstacles.is_empty() {
        return EMPTY_CANVAS_ORIGIN;
    }

    let existing_cards: Vec<&RootFootprint> = obstacles
        .iter()
        .filter(|obs| obs.kind == RootItemKind::Card)
        .collect();

    if !existing_cards.is_empty() {
        let last_band_y = existing_cards
            .iter()
            .map(|c| c.rect.y)
            .fold(f64::NEG_INFINITY, f64::max);
        let band_cards: Vec<&RootFootprint> = existing_cards
            .iter()
            .copied()
            .filter(|c| (c.rect.y - last_band_y).abs() < 1.0)
            .collect();
        let band_origin_x = band_cards
            .iter()
            .map(|c| c.rect.x)
            .fold(f64::INFINITY, f64::min);
        let row_max_right = band_origin_x + CARD_CLUSTER_ROW_MAX_WIDTH.max(size.width);

        if let Some(x) = scan_row_for_open_x(
            obstacles,
            last_band_y,
            size,
            band_origin_x,
            row_max_right,
            CARD_CLUSTER_GAP,
        ) {
            return (x, last_band_y);
        }

        // Try the next row directly below the existing card band if clear of all obstacles.
        let band_max_bottom = band_cards
            .iter()
            .map(|c| c.rect.bottom())
            .fold(f64::NEG_INFINITY, f64::max);
        let next_row_y = band_max_bottom + CARD_CLUSTER_GAP;
        if let Some(x) = scan_row_for_open_x(
            obstacles,
            next_row_y,
            size,
            band_origin_x,
            row_max_right,
            CARD_CLUSTER_GAP,
        ) {
            return (x, next_row_y);
        }
    } else {
        // Only top-level Groups exist so far: try placing to the right on the latest Group band
        // so existing Groups can continue growing downward without colliding with the new Card.
        let existing_groups: Vec<&RootFootprint> = obstacles
            .iter()
            .filter(|obs| obs.kind == RootItemKind::Group)
            .collect();
        if !existing_groups.is_empty() {
            let last_band_y = existing_groups
                .iter()
                .map(|g| g.rect.y)
                .fold(f64::NEG_INFINITY, f64::max);
            let band_origin_x = existing_groups
                .iter()
                .filter(|g| (g.rect.y - last_band_y).abs() < 1.0)
                .map(|g| g.rect.x)
                .fold(f64::INFINITY, f64::min);
            let row_max_right = band_origin_x + GROUP_ROW_MAX_WIDTH.max(size.width);
            if let Some(x) = scan_row_for_open_x(
                obstacles,
                last_band_y,
                size,
                band_origin_x,
                row_max_right,
                GROUP_HORIZONTAL_GAP,
            ) {
                return (x, last_band_y);
            }
        }
    }

    let max_bottom = max_obstacle_bottom(obstacles);
    (EMPTY_CANVAS_ORIGIN.0, max_bottom + GROUP_ROW_VERTICAL_GAP)
}

/// Finds an open, non-overlapping position for a Card promoted from a deleted top-level Group,
/// preferring the vacated anchor region (wrapping cleanly across rows) and falling back to general
/// open Canvas space.
pub fn find_open_position_for_promoted_card(
    obstacles: &[RootFootprint],
    size: Size,
    anchor: (f64, f64),
    band_width: f64,
) -> (f64, f64) {
    let max_right = anchor.0 + band_width.max(size.width);
    let mut row_y = anchor.1;

    for _ in 0..=obstacles.len() {
        if let Some(x) = scan_row_for_open_x(
            obstacles,
            row_y,
            size,
            anchor.0,
            max_right,
            CARD_CLUSTER_GAP,
        ) {
            return (x, row_y);
        }

        let row_bottom = obstacles
            .iter()
            .filter(|obs| {
                obs.rect.x < max_right
                    && obs.rect.right() > anchor.0
                    && obs.rect.y < row_y + size.height + CARD_CLUSTER_GAP
                    && obs.rect.bottom() > row_y - CARD_CLUSTER_GAP
            })
            .map(|obs| obs.rect.bottom())
            .fold(row_y, f64::max);

        let next_row_y = row_bottom + CARD_CLUSTER_GAP;
        if next_row_y <= row_y {
            break;
        }
        row_y = next_row_y;
    }

    find_open_position_for_card(obstacles, size)
}

/// Finds an open, non-overlapping position for a sub-Group promoted to root Canvas when its parent
/// top-level Group is deleted, preferring the vacated anchor when free.
pub fn find_open_position_for_promoted_group(
    obstacles: &[RootFootprint],
    size: Size,
    anchor: (f64, f64),
) -> (f64, f64) {
    let candidate = Rect {
        x: anchor.0,
        y: anchor.1,
        width: size.width,
        height: size.height,
    };
    if obstacles
        .iter()
        .all(|obs| !candidate.intersects_with_gap(&obs.rect, CARD_CLUSTER_GAP))
    {
        return anchor;
    }

    find_open_position_for_group(obstacles, size)
}

/// Estimates the conservative size of an as-yet-uncreated top-level Group tree (cards + subgroups).
pub fn estimate_planned_group_tree_footprint(
    wrap_width: Option<f64>,
    card_sizes: &[Size],
    subgroups: &[PlannedGroupFootprint],
) -> Size {
    let max_direct_card_w = card_sizes
        .iter()
        .map(|s| s.width)
        .fold(0.0_f64, f64::max);
    let reserved_width = wrap_width
        .unwrap_or(DEFAULT_GROUP_WRAP_WIDTH)
        .max(MIN_TOP_LEVEL_GROUP_WIDTH)
        .max(max_direct_card_w + GROUP_PADDING_X);
    let inner_width = (reserved_width - GROUP_PADDING_X).max(MIN_NESTED_GROUP_WIDTH);

    let mut child_sizes: Vec<Size> = Vec::with_capacity(card_sizes.len() + subgroups.len());
    child_sizes.extend_from_slice(card_sizes);
    for sub in subgroups {
        child_sizes.push(estimate_planned_nested_group_size(sub, inner_width));
    }

    let (_, body_height) = simulate_flex_wrap(&child_sizes, inner_width);
    Size {
        width: reserved_width,
        height: GROUP_PADDING_Y
            + GROUP_HEADER_HEIGHT
            + body_height.max(GROUP_EMPTY_BODY_MIN_HEIGHT)
            + GROUP_SAFETY_BUFFER_Y,
    }
}

#[derive(Debug, Clone)]
pub struct PlannedGroupFootprint {
    pub card_sizes: Vec<Size>,
    pub subgroups: Vec<PlannedGroupFootprint>,
}

fn estimate_planned_nested_group_size(node: &PlannedGroupFootprint, max_width: f64) -> Size {
    let clamped_max = max_width.max(MIN_NESTED_GROUP_WIDTH);
    if node.card_sizes.is_empty() && node.subgroups.is_empty() {
        return Size {
            width: MIN_NESTED_GROUP_WIDTH.min(clamped_max),
            height: GROUP_PADDING_Y
                + GROUP_HEADER_HEIGHT
                + GROUP_EMPTY_BODY_MIN_HEIGHT
                + GROUP_SAFETY_BUFFER_Y,
        };
    }

    let inner_max = (clamped_max - GROUP_PADDING_X).max(180.0);
    let mut child_sizes: Vec<Size> = Vec::with_capacity(node.card_sizes.len() + node.subgroups.len());
    child_sizes.extend_from_slice(&node.card_sizes);
    for sub in &node.subgroups {
        child_sizes.push(estimate_planned_nested_group_size(sub, inner_max));
    }

    let (used_width, body_height) = simulate_flex_wrap(&child_sizes, inner_max);
    let outer_width = (used_width + GROUP_PADDING_X)
        .max(MIN_NESTED_GROUP_WIDTH)
        .min(clamped_max);
    Size {
        width: outer_width,
        height: GROUP_PADDING_Y
            + GROUP_HEADER_HEIGHT
            + body_height.max(GROUP_EMPTY_BODY_MIN_HEIGHT)
            + GROUP_SAFETY_BUFFER_Y,
    }
}

fn estimate_top_level_group_size<'a>(
    group: &'a Group,
    cards_by_group: &HashMap<&'a str, Vec<&'a Card>>,
    groups_by_parent: &HashMap<&'a str, Vec<&'a Group>>,
    visited: &mut HashSet<&'a str>,
) -> Size {
    visited.insert(group.id.as_str());

    let direct_cards = cards_by_group
        .get(group.id.as_str())
        .map(Vec::as_slice)
        .unwrap_or(&[]);
    let max_direct_card_w = direct_cards
        .iter()
        .map(|c| estimate_card_footprint(c).width)
        .fold(0.0_f64, f64::max);

    let reserved_width = group
        .wrap_width
        .unwrap_or(DEFAULT_GROUP_WRAP_WIDTH)
        .max(MIN_TOP_LEVEL_GROUP_WIDTH)
        .max(max_direct_card_w + GROUP_PADDING_X);
    let inner_width = (reserved_width - GROUP_PADDING_X).max(MIN_NESTED_GROUP_WIDTH);

    let child_sizes = ordered_group_child_sizes(
        group.id.as_str(),
        inner_width,
        cards_by_group,
        groups_by_parent,
        visited,
    );
    let (_, body_height) = simulate_flex_wrap(&child_sizes, inner_width);

    Size {
        width: reserved_width,
        height: GROUP_PADDING_Y
            + GROUP_HEADER_HEIGHT
            + body_height.max(GROUP_EMPTY_BODY_MIN_HEIGHT)
            + GROUP_SAFETY_BUFFER_Y,
    }
}

fn estimate_nested_group_size<'a>(
    group: &'a Group,
    max_width: f64,
    cards_by_group: &HashMap<&'a str, Vec<&'a Card>>,
    groups_by_parent: &HashMap<&'a str, Vec<&'a Group>>,
    visited: &mut HashSet<&'a str>,
) -> Size {
    let clamped_max = max_width.max(MIN_NESTED_GROUP_WIDTH);
    if !visited.insert(group.id.as_str()) {
        return Size {
            width: MIN_NESTED_GROUP_WIDTH.min(clamped_max),
            height: GROUP_PADDING_Y + GROUP_HEADER_HEIGHT + GROUP_EMPTY_BODY_MIN_HEIGHT,
        };
    }

    let inner_max = (clamped_max - GROUP_PADDING_X).max(180.0);
    let child_sizes = ordered_group_child_sizes(
        group.id.as_str(),
        inner_max,
        cards_by_group,
        groups_by_parent,
        visited,
    );

    if child_sizes.is_empty() {
        return Size {
            width: MIN_NESTED_GROUP_WIDTH.min(clamped_max),
            height: GROUP_PADDING_Y
                + GROUP_HEADER_HEIGHT
                + GROUP_EMPTY_BODY_MIN_HEIGHT
                + GROUP_SAFETY_BUFFER_Y,
        };
    }

    let (used_width, body_height) = simulate_flex_wrap(&child_sizes, inner_max);
    let outer_width = (used_width + GROUP_PADDING_X)
        .max(MIN_NESTED_GROUP_WIDTH)
        .min(clamped_max);
    Size {
        width: outer_width,
        height: GROUP_PADDING_Y
            + GROUP_HEADER_HEIGHT
            + body_height.max(GROUP_EMPTY_BODY_MIN_HEIGHT)
            + GROUP_SAFETY_BUFFER_Y,
    }
}

enum OrderedChild<'a> {
    Card(&'a Card),
    Group(&'a Group),
}

fn ordered_group_child_sizes<'a>(
    group_id: &'a str,
    available_inner_width: f64,
    cards_by_group: &HashMap<&'a str, Vec<&'a Card>>,
    groups_by_parent: &HashMap<&'a str, Vec<&'a Group>>,
    visited: &mut HashSet<&'a str>,
) -> Vec<Size> {
    let mut children: Vec<(i64, &'a str, &'a str, OrderedChild<'a>)> = Vec::new();

    if let Some(cards) = cards_by_group.get(group_id) {
        for card in cards {
            children.push((
                card.sort_order,
                card.created_at.as_str(),
                card.id.as_str(),
                OrderedChild::Card(card),
            ));
        }
    }
    if let Some(groups) = groups_by_parent.get(group_id) {
        for g in groups {
            children.push((
                g.sort_order,
                g.created_at.as_str(),
                g.id.as_str(),
                OrderedChild::Group(g),
            ));
        }
    }

    children.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(b.1)).then_with(|| a.2.cmp(b.2)));

    children
        .into_iter()
        .map(|(_, _, _, child)| match child {
            OrderedChild::Card(card) => estimate_card_footprint(card),
            OrderedChild::Group(sub) => estimate_nested_group_size(
                sub,
                available_inner_width,
                cards_by_group,
                groups_by_parent,
                visited,
            ),
        })
        .collect()
}

/// Simulates CSS `flex flex-wrap gap-3 items-start` and returns `(max_row_width, total_height)`.
fn simulate_flex_wrap(children: &[Size], container_width: f64) -> (f64, f64) {
    if children.is_empty() {
        return (0.0, 0.0);
    }

    let mut max_row_width = 0.0_f64;
    let mut total_height = 0.0_f64;
    let mut row_width = 0.0_f64;
    let mut row_height = 0.0_f64;
    let mut row_count = 0usize;

    for child in children {
        if row_count == 0 {
            row_width = child.width;
            row_height = child.height;
            row_count = 1;
        } else if row_width + GROUP_FLEX_GAP + child.width <= container_width {
            row_width += GROUP_FLEX_GAP + child.width;
            row_height = row_height.max(child.height);
            row_count += 1;
        } else {
            max_row_width = max_row_width.max(row_width);
            total_height += row_height + GROUP_FLEX_GAP;
            row_width = child.width;
            row_height = child.height;
            row_count = 1;
        }
    }

    max_row_width = max_row_width.max(row_width);
    total_height += row_height;
    (max_row_width, total_height)
}

fn estimate_wrapped_lines(text: &str, available_width: f64, avg_char_width: f64) -> usize {
    let chars_per_line = (available_width / avg_char_width).floor().max(1.0) as usize;
    let mut total_lines = 0usize;

    for raw_line in text.split('\n') {
        let trimmed = raw_line.trim_end();
        if trimmed.is_empty() {
            total_lines += 1;
            continue;
        }

        let mut line_count = 1usize;
        let mut col = 0usize;

        for word in trimmed.split_whitespace() {
            let word_len = word.chars().count();
            if col == 0 {
                if word_len <= chars_per_line {
                    col = word_len;
                } else {
                    let extra_wraps = (word_len - 1) / chars_per_line;
                    line_count += extra_wraps;
                    col = word_len - extra_wraps * chars_per_line;
                }
            } else if col + 1 + word_len <= chars_per_line {
                col += 1 + word_len;
            } else {
                line_count += 1;
                if word_len <= chars_per_line {
                    col = word_len;
                } else {
                    let extra_wraps = (word_len - 1) / chars_per_line;
                    line_count += extra_wraps;
                    col = word_len - extra_wraps * chars_per_line;
                }
            }
        }

        total_lines += line_count;
    }

    total_lines.max(1)
}

fn scan_row_for_open_x(
    obstacles: &[RootFootprint],
    y: f64,
    size: Size,
    start_x: f64,
    max_right: f64,
    gap: f64,
) -> Option<f64> {
    let mut x = start_x;
    loop {
        if x + size.width > max_right {
            return None;
        }
        let candidate = Rect {
            x,
            y,
            width: size.width,
            height: size.height,
        };
        let mut blocking_right: Option<f64> = None;
        for obs in obstacles {
            if candidate.intersects_with_gap(&obs.rect, gap) {
                let next_x = obs.rect.right() + gap;
                blocking_right = Some(match blocking_right {
                    Some(prev) => prev.max(next_x),
                    None => next_x,
                });
            }
        }
        match blocking_right {
            None => return Some(x),
            Some(next_x) if next_x > x => x = next_x,
            Some(_) => return None,
        }
    }
}

fn max_obstacle_bottom(obstacles: &[RootFootprint]) -> f64 {
    obstacles
        .iter()
        .map(|obs| obs.rect.bottom())
        .fold(EMPTY_CANVAS_ORIGIN.1, f64::max)
}
