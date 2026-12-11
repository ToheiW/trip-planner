use tempfile::TempDir;
use trip_planner_core::vault::layout::{
    estimate_card_footprint, estimate_group_footprint, estimate_root_footprints,
    find_open_position_for_card, find_open_position_for_group, Rect, Size,
    DEFAULT_GROUP_WRAP_WIDTH, EMPTY_CANVAS_ORIGIN,
};
use trip_planner_core::vault::{
    BatchCardInput, Card, CreateCardInput, CreateCardsBatchInput, CreateGroupInput,
    CreateGroupNodeInput, CreateGroupTreeInput, CreateTripInput, Group, VaultService,
};

fn make_card(
    id: &str,
    group_id: Option<&str>,
    sort_order: i64,
    pos_x: f64,
    pos_y: f64,
) -> Card {
    Card {
        id: id.to_string(),
        trip_id: "trip-1".to_string(),
        group_id: group_id.map(str::to_string),
        category_id: None,
        sort_order,
        title: Some(format!("Card {id}")),
        notes: None,
        source_url: None,
        price_min_minor: None,
        price_max_minor: None,
        location: None,
        image_path: None,
        image_fit: "fill".to_string(),
        pos_x,
        pos_y,
        width: 240.0,
        image_height: 160.0,
        created_at: "2026-05-01T00:00:00Z".to_string(),
        updated_at: "2026-05-01T00:00:00Z".to_string(),
    }
}

fn make_group(
    id: &str,
    parent_group_id: Option<&str>,
    sort_order: i64,
    pos_x: f64,
    pos_y: f64,
    wrap_width: Option<f64>,
) -> Group {
    Group {
        id: id.to_string(),
        trip_id: "trip-1".to_string(),
        parent_group_id: parent_group_id.map(str::to_string),
        title: format!("Group {id}"),
        color: "sky".to_string(),
        sort_order,
        pos_x,
        pos_y,
        wrap_width,
        created_at: "2026-05-01T00:00:00Z".to_string(),
        updated_at: "2026-05-01T00:00:00Z".to_string(),
    }
}

#[test]
fn card_footprint_accounts_for_width_image_wrapped_text_and_url() {
    let minimal = make_card("c1", None, 0, 100.0, 100.0);
    let minimal_size = estimate_card_footprint(&minimal);
    assert_eq!(minimal_size.width, 240.0);
    assert!(
        minimal_size.height >= 100.0,
        "even a minimal card needs header + footer + padding height, got {}",
        minimal_size.height
    );

    let mut with_image = minimal.clone();
    with_image.image_path = Some("assets/trip-1/photo.png".to_string());
    with_image.image_height = 220.0;
    let image_size = estimate_card_footprint(&with_image);
    assert!(
        image_size.height >= minimal_size.height + 220.0,
        "image height must increase estimated card height by at least image_height"
    );

    let mut with_notes_and_url = minimal.clone();
    with_notes_and_url.title = Some(
        "A remarkably long hotel name in central Kyoto near the river that wraps over multiple lines"
            .to_string(),
    );
    with_notes_and_url.notes = Some(
        "Line one of detailed travel notes with breakfast included.\nLine two with check-in at 3pm.\n\nLine four after blank line with extra details about luggage storage and station walking distance."
            .to_string(),
    );
    with_notes_and_url.source_url = Some("https://example.com/kyoto/ryokan".to_string());
    let rich_size = estimate_card_footprint(&with_notes_and_url);
    assert!(
        rich_size.height >= minimal_size.height + 140.0,
        "wrapped title, multiline notes, and source URL must substantially increase height: minimal={}, rich={}",
        minimal_size.height,
        rich_size.height
    );

    // Narrower card wraps the same text into more lines and becomes taller
    let mut narrow = with_notes_and_url.clone();
    narrow.width = 180.0;
    let narrow_size = estimate_card_footprint(&narrow);
    assert_eq!(narrow_size.width, 180.0);
    assert!(
        narrow_size.height > rich_size.height,
        "narrower card should wrap text into more lines: narrow={}, rich={}",
        narrow_size.height,
        rich_size.height
    );
}

#[test]
fn top_level_group_reserves_wrap_width_or_default_600px_and_simulates_recursive_flex_wrap() {
    let empty_default = make_group("g1", None, 0, 80.0, 80.0, None);
    let empty_size = estimate_group_footprint(&empty_default, &[], &[empty_default.clone()]);
    assert_eq!(empty_size.width, DEFAULT_GROUP_WRAP_WIDTH);
    assert_eq!(empty_size.width, 600.0);
    assert!(
        empty_size.height >= 120.0,
        "empty group needs padding + header + min body height, got {}",
        empty_size.height
    );

    let custom_wrap = make_group("g2", None, 0, 80.0, 80.0, Some(920.0));
    let custom_size = estimate_group_footprint(&custom_wrap, &[], &[custom_wrap.clone()]);
    assert_eq!(custom_size.width, 920.0);

    // Inside a 600px group (inner ~570px), two 240px cards fit on 1 row (240 + 12 + 240 = 492 <= 570),
    // while a third card wraps onto a 2nd row and increases group height by at least one card height.
    let two_cards = vec![
        make_card("c1", Some("g1"), 0, 0.0, 0.0),
        make_card("c2", Some("g1"), 1, 0.0, 0.0),
    ];
    let three_cards = vec![
        make_card("c1", Some("g1"), 0, 0.0, 0.0),
        make_card("c2", Some("g1"), 1, 0.0, 0.0),
        make_card("c3", Some("g1"), 2, 0.0, 0.0),
    ];
    let two_size = estimate_group_footprint(&empty_default, &two_cards, &[empty_default.clone()]);
    let three_size =
        estimate_group_footprint(&empty_default, &three_cards, &[empty_default.clone()]);
    assert_eq!(two_size.width, 600.0);
    assert_eq!(three_size.width, 600.0);
    assert!(
        three_size.height > two_size.height + 100.0,
        "3rd card in 600px group must wrap onto a second flex row: two={}, three={}",
        two_size.height,
        three_size.height
    );

    // Nested subgroup with cards adds its recursive height to the parent group
    let sub = make_group("sub1", Some("g1"), 3, 0.0, 0.0, None);
    let mut sub_cards = three_cards.clone();
    sub_cards.push(make_card("sc1", Some("sub1"), 0, 0.0, 0.0));
    sub_cards.push(make_card("sc2", Some("sub1"), 1, 0.0, 0.0));
    let with_sub_size = estimate_group_footprint(
        &empty_default,
        &sub_cards,
        &[empty_default.clone(), sub],
    );
    assert!(
        with_sub_size.height > three_size.height + 150.0,
        "nested subgroup with cards must increase parent group height: without={}, with={}",
        three_size.height,
        with_sub_size.height
    );
}

#[test]
fn auto_placement_starts_near_80_80_places_groups_side_by_side_and_wraps_without_overlap() {
    // Empty canvas starts at (80, 80)
    let first = find_open_position_for_group(&[], Size { width: 600.0, height: 150.0 });
    assert_eq!(first, EMPTY_CANVAS_ORIGIN);
    assert_eq!(first, (80.0, 80.0));

    // Place 6 top-level groups sequentially; first row sits side-by-side, later groups wrap cleanly
    let mut groups: Vec<Group> = Vec::new();
    for i in 0..6 {
        let obstacles = estimate_root_footprints(&[], &groups);
        let (x, y) =
            find_open_position_for_group(&obstacles, Size { width: 600.0, height: 220.0 });
        groups.push(make_group(&format!("g{i}"), None, 0, x, y, None));
    }

    // First 3 groups must share the initial horizontal row (y == 80.0) with generous horizontal gaps
    assert_eq!(groups[0].pos_y, 80.0);
    assert_eq!(groups[1].pos_y, 80.0);
    assert_eq!(groups[2].pos_y, 80.0);
    assert!(groups[1].pos_x >= groups[0].pos_x + 600.0 + 48.0);
    assert!(groups[2].pos_x >= groups[1].pos_x + 600.0 + 48.0);

    // By the 6th group, a wrap to a lower horizontal band must have occurred
    assert!(
        groups.iter().any(|g| g.pos_y > 80.0 + 220.0),
        "groups should wrap to a clean band below once the row fills: {:?}",
        groups.iter().map(|g| (g.pos_x, g.pos_y)).collect::<Vec<_>>()
    );

    // Zero pairwise intersection across all placed groups
    let final_rects = estimate_root_footprints(&[], &groups);
    assert_no_pairwise_overlap(&final_rects.iter().map(|f| f.rect).collect::<Vec<_>>());
}

#[test]
fn auto_placement_avoids_scattered_user_items_and_places_card_clusters_cleanly() {
    let mut cards = vec![
        make_card("user-1", None, 0, 90.0, 90.0),
        make_card("user-2", None, 0, 760.0, 120.0),
    ];
    let mut groups = vec![make_group("user-g1", None, 0, 400.0, 60.0, Some(300.0))];

    // Place 5 ungrouped cards and 2 new groups around user items
    for i in 0..5 {
        let new_card = make_card(&format!("ai-c{i}"), None, 0, 0.0, 0.0);
        let size = estimate_card_footprint(&new_card);
        let obstacles = estimate_root_footprints(&cards, &groups);
        let (x, y) = find_open_position_for_card(&obstacles, size);
        let mut placed = new_card;
        placed.pos_x = x;
        placed.pos_y = y;
        cards.push(placed);
    }

    for i in 0..2 {
        let obstacles = estimate_root_footprints(&cards, &groups);
        let (x, y) =
            find_open_position_for_group(&obstacles, Size { width: 600.0, height: 260.0 });
        groups.push(make_group(&format!("ai-g{i}"), None, 0, x, y, None));
    }

    let all_rects: Vec<Rect> = estimate_root_footprints(&cards, &groups)
        .into_iter()
        .map(|f| f.rect)
        .collect();
    assert_no_pairwise_overlap(&all_rects);
}

fn assert_no_pairwise_overlap(rects: &[Rect]) {
    for i in 0..rects.len() {
        for j in (i + 1)..rects.len() {
            assert!(
                !rects[i].intersects(&rects[j]),
                "rect {i} ({:?}) overlaps rect {j} ({:?})",
                rects[i],
                rects[j]
            );
        }
    }
}

#[test]
fn vault_atomic_group_tree_and_card_batches_rollback_on_validation_error_and_never_overlap() {
    let tmp = TempDir::new().unwrap();
    let vault = VaultService::open(tmp.path().join("TripVault")).unwrap();
    let trip = vault
        .create_trip(CreateTripInput {
            title: "Kyoto".into(),
            start_date: None,
            day_count: Some(3),
            currency: None,
            budget_minor: None,
            default_travel_mode: None,
            distance_unit: None,
        })
        .unwrap();

    // User-placed root Group and Card that MUST stay untouched forever
    let user_group = vault
        .create_group(CreateGroupInput {
            trip_id: trip.id.clone(),
            parent_group_id: None,
            title: "User Pinned".into(),
            color: Some("sand".into()),
            pos_x: 115.0,
            pos_y: 95.0,
            wrap_width: Some(420.0),
        })
        .unwrap();
    let user_card = vault
        .create_card(CreateCardInput {
            trip_id: trip.id.clone(),
            title: Some("User Loose Card".into()),
            notes: Some("Do not move me".into()),
            source_url: None,
            pos_x: 610.0,
            pos_y: 120.0,
            category_id: None,
            price_min_minor: None,
            price_max_minor: None,
            location: None,
        })
        .unwrap();

    // Invalid nested subgroup title must roll back the entire group tree creation
    let bad_tree = vault.create_group_tree_auto_placed(CreateGroupTreeInput {
        trip_id: trip.id.clone(),
        parent_group_id: None,
        root: CreateGroupNodeInput {
            title: "Hotels".into(),
            color: Some("mint".into()),
            cards: vec![BatchCardInput {
                title: Some("Valid Card".into()),
                ..Default::default()
            }],
            subgroups: vec![CreateGroupNodeInput {
                title: "   ".into(),
                color: Some("sky".into()),
                cards: vec![],
                subgroups: vec![],
            }],
        },
    });
    assert!(bad_tree.is_err(), "empty nested subgroup title must fail");
    assert_eq!(vault.list_groups(&trip.id).unwrap().len(), 1);
    assert_eq!(vault.list_cards(&trip.id).unwrap().len(), 1);

    // Invalid image_fit in a card batch must roll back completely
    let bad_batch = vault.create_cards_auto_placed(CreateCardsBatchInput {
        trip_id: trip.id.clone(),
        group_id: None,
        cards: vec![
            BatchCardInput {
                title: Some("Card 1".into()),
                ..Default::default()
            },
            BatchCardInput {
                title: Some("Card 2".into()),
                image_fit: Some("stretch".into()),
                ..Default::default()
            },
        ],
    });
    assert!(bad_batch.is_err(), "invalid image_fit must roll back batch");
    assert_eq!(vault.list_cards(&trip.id).unwrap().len(), 1);

    // Valid atomic Group tree with nested subgroup and cards
    let tree = vault
        .create_group_tree_auto_placed(CreateGroupTreeInput {
            trip_id: trip.id.clone(),
            parent_group_id: None,
            root: CreateGroupNodeInput {
                title: "Stays".into(),
                color: Some("mint".into()),
                cards: vec![
                    BatchCardInput {
                        title: Some("Hotel A".into()),
                        notes: Some("Near Kyoto Station".into()),
                        source_url: Some("https://example.com/a".into()),
                        category_id: None,
                        image_fit: Some("fit".into()),
                        image: None,
                        price_min_minor: None,
                        price_max_minor: None,
                        location: None,
                    },
                    BatchCardInput {
                        title: Some("Hotel B".into()),
                        ..Default::default()
                    },
                ],
                subgroups: vec![CreateGroupNodeInput {
                    title: "Gion Ryokans".into(),
                    color: Some("lavender".into()),
                    cards: vec![BatchCardInput {
                        title: Some("Ryokan C".into()),
                        ..Default::default()
                    }],
                    subgroups: vec![],
                }],
            },
        })
        .expect("valid group tree should succeed");
    assert_eq!(tree.cards.len(), 2);
    assert_eq!(tree.subgroups.len(), 1);
    assert_eq!(tree.subgroups[0].cards.len(), 1);

    // Batch of ungrouped root Cards
    let loose_batch = vault
        .create_cards_auto_placed(CreateCardsBatchInput {
            trip_id: trip.id.clone(),
            group_id: None,
            cards: (0..4)
                .map(|i| BatchCardInput {
                    title: Some(format!("Loose {i}")),
                    notes: Some("Multi-line note\nwith details".into()),
                    ..Default::default()
                })
                .collect(),
        })
        .expect("root card batch should succeed");
    assert_eq!(loose_batch.len(), 4);

    // Extract nested subgroup and a grouped card to root, then delete top-level AI group
    let extracted_card = vault
        .move_card_auto_placed(&tree.cards[0].id, None, None)
        .expect("root extraction of card should succeed");
    assert!(extracted_card.group_id.is_none());

    let summary = vault
        .delete_group_with_summary(&tree.group.id)
        .expect("delete top-level group should promote children safely");
    assert_eq!(summary.promoted_to_parent_group_id, None);
    assert_eq!(summary.promoted_card_ids.len(), 1);
    assert_eq!(summary.promoted_group_ids.len(), 1);

    // Verify ZERO pairwise overlap across every root item on the Canvas
    let final_cards = vault.list_cards(&trip.id).unwrap();
    let final_groups = vault.list_groups(&trip.id).unwrap();
    let footprints = estimate_root_footprints(&final_cards, &final_groups);
    assert_no_pairwise_overlap(&footprints.iter().map(|f| f.rect).collect::<Vec<_>>());

    // Pre-existing user items MUST remain at their exact original coordinates
    let ug_after = final_groups.iter().find(|g| g.id == user_group.id).unwrap();
    assert_eq!((ug_after.pos_x, ug_after.pos_y), (115.0, 95.0));
    let uc_after = final_cards.iter().find(|c| c.id == user_card.id).unwrap();
    assert_eq!((uc_after.pos_x, uc_after.pos_y), (610.0, 120.0));
}

#[test]
fn promoted_cards_from_deleted_group_wrap_multiple_cards_per_row() {
    use trip_planner_core::vault::layout::{
        find_open_position_for_promoted_card, Rect, RootFootprint, RootItemKind, Size,
    };

    let card_size = Size {
        width: 240.0,
        height: 200.0,
    };
    let anchor = (100.0, 100.0);
    // Band width holds 2 cards side-by-side (240 + 24 + 240 = 504 <= 528)
    let band_width = 528.0;

    let mut obstacles: Vec<RootFootprint> = Vec::new();
    let mut positions: Vec<(f64, f64)> = Vec::new();
    for idx in 0..5 {
        let (x, y) = find_open_position_for_promoted_card(&obstacles, card_size, anchor, band_width);
        positions.push((x, y));
        obstacles.push(RootFootprint {
            id: format!("promoted-{idx}"),
            kind: RootItemKind::Card,
            rect: Rect {
                x,
                y,
                width: card_size.width,
                height: card_size.height,
            },
        });
    }

    assert_no_pairwise_overlap(&obstacles.iter().map(|f| f.rect).collect::<Vec<_>>());

    // Row 1: cards 0 and 1 share anchor.y
    assert_eq!(positions[0].1, anchor.1);
    assert_eq!(positions[1].1, anchor.1);
    assert!(positions[1].0 > positions[0].0);

    // Row 2: cards 2 and 3 MUST share row 2's y (not stack 1-per-row onto row 3)
    assert!(positions[2].1 > anchor.1);
    assert_eq!(
        positions[3].1, positions[2].1,
        "4th promoted card must sit beside 3rd promoted card on row 2, got positions={positions:?}"
    );
    assert!(positions[3].0 > positions[2].0);

    // Row 3: card 4 wraps below row 2
    assert!(positions[4].1 > positions[3].1);
}

#[test]
fn card_footprint_and_batch_auto_placement_account_for_category_pill_height() {
    let uncategorized = make_card("c-plain", None, 0, 80.0, 80.0);
    let mut categorized = uncategorized.clone();
    categorized.id = "c-cat".to_string();
    categorized.category_id = Some("cat-1".to_string());

    let plain_size = estimate_card_footprint(&uncategorized);
    let cat_size = estimate_card_footprint(&categorized);

    assert!(
        cat_size.height >= plain_size.height + 26.0,
        "categorized card must reserve at least 26px extra height for Category pill: plain={}, cat={}",
        plain_size.height,
        cat_size.height
    );

    // Also verify staged batch auto-placement with category_id never overlaps when wrapping rows
    let dir = TempDir::new().unwrap();
    let vault = VaultService::open(dir.path().to_path_buf()).unwrap();
    let trip = vault
        .create_trip(CreateTripInput {
            title: "Category Layout".into(),
            start_date: None,
            day_count: Some(1),
            currency: None,
            budget_minor: None,
            default_travel_mode: None,
            distance_unit: None,
        })
        .unwrap();
    let cats = vault.list_categories(&trip.id).unwrap();
    let cat_id = cats[0].id.clone();

    let batch = vault
        .create_cards_auto_placed(CreateCardsBatchInput {
            trip_id: trip.id.clone(),
            group_id: None,
            cards: (0..6)
                .map(|i| BatchCardInput {
                    title: Some(format!("Spot {i}")),
                    category_id: Some(cat_id.clone()),
                    ..Default::default()
                })
                .collect(),
        })
        .unwrap();
    assert_eq!(batch.len(), 6);

    let footprints = estimate_root_footprints(&batch, &[]);
    assert_no_pairwise_overlap(&footprints.iter().map(|f| f.rect).collect::<Vec<_>>());
}
