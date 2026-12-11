use super::*;
use rusqlite::{params, Connection};
use std::fs;
use tempfile::TempDir;

#[test]
fn opens_an_existing_vault_created_before_the_snapshot_boundary() {
    let tmp = TempDir::new().unwrap();
    let vault_root = tmp.path().join("TripVault");
    fs::create_dir_all(vault_root.join("assets/existing-trip")).unwrap();
    let fixture = Connection::open(vault_root.join("trip_planner.db")).unwrap();
    fixture
        .execute_batch(include_str!("../../tests/fixtures/existing_vault.sql"))
        .unwrap();
    drop(fixture);

    let service = VaultService::open(vault_root).expect("existing Vault should open");

    let trips = service.list_trips().expect("existing Trips should load");
    assert_eq!(trips.len(), 1);
    assert_eq!(trips[0].id, "existing-trip");
    assert_eq!(trips[0].title, "Saved Siquijor Trip");
    assert_eq!(trips[0].day_count, 1);

    let snapshot = service
        .get_trip_snapshot("existing-trip")
        .expect("existing Trip snapshot should load");
    assert_eq!(snapshot.cards.len(), 1);
    assert_eq!(snapshot.cards[0].title.as_deref(), Some("Coco Grove"));
    assert_eq!(snapshot.groups.len(), 1);
    assert_eq!(snapshot.groups[0].title, "Stay");
    assert_eq!(snapshot.schedule_days.len(), 1);
    assert_eq!(snapshot.schedule_days[0].sections.len(), 1);
    assert_eq!(
        snapshot.schedule_days[0].sections[0].entries[0]
            .linked_card
            .as_ref()
            .and_then(|card| card.title.as_deref()),
        Some("Coco Grove")
    );
}

#[test]
fn trip_snapshot_keeps_canvas_and_schedule_consistent_during_a_concurrent_write() {
    let tmp = TempDir::new().unwrap();
    let vault_root = tmp.path().join("TripVault");
    let reader = VaultService::open(vault_root.clone()).unwrap();
    let writer = VaultService::open(vault_root).unwrap();
    let trip = reader
        .create_trip(CreateTripInput {
            title: "Siquijor".into(),
            start_date: None,
            day_count: Some(1),
            currency: None,
            budget_minor: None,
            default_travel_mode: None,
            distance_unit: None,
        })
        .unwrap();
    let card = reader
        .create_card(CreateCardInput {
            trip_id: trip.id.clone(),
            title: Some("Old title".into()),
            notes: None,
            source_url: None,
            pos_x: 10.0,
            pos_y: 20.0,
            category_id: None,
            price_min_minor: None,
            price_max_minor: None,
            location: None,
        })
        .unwrap();
    let section_id = reader.get_trip_schedule_days(&trip.id).unwrap()[0].sections[0]
        .id
        .clone();
    reader
        .create_linked_entry(CreateLinkedEntryInput {
            section_id,
            card_id: card.id.clone(),
            notes: None,
            price_min_minor: None,
            price_max_minor: None,
            travel_mode_override: None,
        })
        .unwrap();

    let snapshot = reader
        .get_trip_snapshot_after_canvas_read(&trip.id, || {
            writer
                .update_card(UpdateCardInput {
                    id: card.id.clone(),
                    title: Some("New title".into()),
                    notes: None,
                    source_url: None,
                    category_id: None,
                    price_min_minor: None,
                    price_max_minor: None,
                    location: None,
                })
                .unwrap();
        })
        .unwrap();

    assert_eq!(snapshot.cards[0].title.as_deref(), Some("Old title"));
    assert_eq!(
        snapshot.schedule_days[0].sections[0].entries[0]
            .linked_card
            .as_ref()
            .and_then(|linked| linked.title.as_deref()),
        Some("Old title")
    );
    assert_eq!(
        writer.list_cards(&trip.id).unwrap()[0].title.as_deref(),
        Some("New title")
    );
}

#[test]
fn open_initializes_vault_directories_and_database_offline() {
    let tmp = TempDir::new().unwrap();
    let vault_root = tmp.path().join("TripVault");

    let service = VaultService::open(vault_root.clone()).expect("open should succeed");

    assert!(vault_root.exists(), "Vault root should be created");
    assert!(vault_root.join("assets").exists(), "assets dir should be created");
    assert!(vault_root.join("trip_planner.db").exists(), "SQLite db should be created");

    let trips = service.list_trips().expect("list_trips should succeed");
    assert!(trips.is_empty());
}

#[test]
fn create_trip_defaults_to_three_days_each_with_all_day_section_and_persists() {
    let tmp = TempDir::new().unwrap();
    let vault_root = tmp.path().join("TripVault");
    let service = VaultService::open(vault_root.clone()).unwrap();

    let created = service
        .create_trip(CreateTripInput {
            title: "Siquijor Getaway".into(),
            start_date: Some("2026-06-12".into()),
            day_count: None,
            currency: None,
            budget_minor: None,
            default_travel_mode: None,
            distance_unit: None,
        })
        .expect("create_trip should succeed");

    assert_eq!(created.title, "Siquijor Getaway");
    assert_eq!(created.start_date.as_deref(), Some("2026-06-12"));
    assert_eq!(created.day_count, 3);
    assert_eq!(created.camera_zoom, 1.0);
    assert!(service.trip_assets_dir(&created.id).exists());

    let days = service
        .get_trip_schedule_days(&created.id)
        .expect("get_trip_schedule_days should succeed");
    assert_eq!(days.len(), 3);
    for (idx, day) in days.iter().enumerate() {
        assert_eq!(day.sort_order, idx as i64);
        assert_eq!(day.sections.len(), 1);
        assert_eq!(day.sections[0].name, "All-Day");
        assert!(day.sections[0].is_default_all_day);
        assert_eq!(day.sections[0].sort_order, 0);
    }

    // Re-open VaultService from disk to verify offline persistence
    drop(service);
    let reopened = VaultService::open(vault_root).unwrap();
    let trips = reopened.list_trips().unwrap();
    assert_eq!(trips.len(), 1);
    assert_eq!(trips[0].id, created.id);
    assert_eq!(trips[0].day_count, 3);
}

#[test]
fn create_trip_supports_custom_day_count_and_rejects_invalid_input() {
    let tmp = TempDir::new().unwrap();
    let service = VaultService::open(tmp.path().join("TripVault")).unwrap();

    let created = service
        .create_trip(CreateTripInput {
            title: "  Weekend in Kyoto  ".into(),
            start_date: None,
            day_count: Some(5),
            currency: None,
            budget_minor: None,
            default_travel_mode: None,
            distance_unit: None,
        })
        .unwrap();
    assert_eq!(created.title, "Weekend in Kyoto");
    assert_eq!(created.start_date, None);
    assert_eq!(created.day_count, 5);

    let empty_title = service.create_trip(CreateTripInput {
        title: "   ".into(),
        start_date: None,
        day_count: None,
        currency: None,
        budget_minor: None,
        default_travel_mode: None,
        distance_unit: None,
    });
    assert!(matches!(empty_title, Err(VaultError::Validation(_))));

    let zero_days = service.create_trip(CreateTripInput {
        title: "Zero Days".into(),
        start_date: None,
        day_count: Some(0),
        currency: None,
        budget_minor: None,
        default_travel_mode: None,
        distance_unit: None,
    });
    assert!(matches!(zero_days, Err(VaultError::Validation(_))));
}

#[test]
fn update_trip_edits_metadata_and_adds_days_with_all_day_sections() {
    let tmp = TempDir::new().unwrap();
    let service = VaultService::open(tmp.path().join("TripVault")).unwrap();

    let created = service
        .create_trip(CreateTripInput {
            title: "Draft Trip".into(),
            start_date: None,
            day_count: Some(2),
            currency: None,
            budget_minor: None,
            default_travel_mode: None,
            distance_unit: None,
        })
        .unwrap();

    let updated = service
        .update_trip(UpdateTripInput {
            id: created.id.clone(),
            title: "Confirmed Bohol Trip".into(),
            start_date: Some("2026-07-01".into()),
            day_count: Some(4),
            trim_mode: None,
            currency: None,
            budget_minor: None,
            default_travel_mode: None,
            distance_unit: None,
        })
        .expect("update_trip should succeed");

    assert_eq!(updated.title, "Confirmed Bohol Trip");
    assert_eq!(updated.start_date.as_deref(), Some("2026-07-01"));
    assert_eq!(updated.day_count, 4);

    let days = service.get_trip_schedule_days(&created.id).unwrap();
    assert_eq!(days.len(), 4);
    assert_eq!(days[2].sort_order, 2);
    assert_eq!(days[3].sort_order, 3);
    assert_eq!(days[3].sections[0].name, "All-Day");
    assert!(days[3].sections[0].is_default_all_day);

    // Decreasing day_count to 2 removes trailing days
    let trimmed = service
        .update_trip(UpdateTripInput {
            id: created.id.clone(),
            title: "Confirmed Bohol Trip".into(),
            start_date: None,
            day_count: Some(2),
            trim_mode: None,
            currency: None,
            budget_minor: None,
            default_travel_mode: None,
            distance_unit: None,
        })
        .unwrap();
    assert_eq!(trimmed.day_count, 2);
    assert_eq!(trimmed.start_date, None);
    assert_eq!(service.get_trip_schedule_days(&created.id).unwrap().len(), 2);

    // Unknown trip returns NotFound
    let missing = service.update_trip(UpdateTripInput {
        id: "nonexistent".into(),
        title: "X".into(),
        start_date: None,
        day_count: None,
        trim_mode: None,
        currency: None,
        budget_minor: None,
        default_travel_mode: None,
        distance_unit: None,
    });
    assert!(matches!(missing, Err(VaultError::NotFound(_))));
}

#[test]
fn delete_trip_removes_sqlite_records_and_assets_directory() {
    let tmp = TempDir::new().unwrap();
    let service = VaultService::open(tmp.path().join("TripVault")).unwrap();

    let created = service
        .create_trip(CreateTripInput {
            title: "Delete Me".into(),
            start_date: None,
            day_count: Some(2),
            currency: None,
            budget_minor: None,
            default_travel_mode: None,
            distance_unit: None,
        })
        .unwrap();

    let assets_dir = service.trip_assets_dir(&created.id);
    fs::write(assets_dir.join("photo.jpg"), b"fake-image-bytes").unwrap();
    assert!(assets_dir.join("photo.jpg").exists());

    service
        .delete_trip(&created.id)
        .expect("delete_trip should succeed");

    assert!(service.list_trips().unwrap().is_empty());
    assert!(!assets_dir.exists(), "trip asset directory should be removed");
    assert!(matches!(
        service.get_trip_schedule_days(&created.id),
        Err(VaultError::NotFound(_))
    ));

    let missing = service.delete_trip(&created.id);
    assert!(matches!(missing, Err(VaultError::NotFound(_))));
}

#[test]
fn create_section_adds_custom_sections_and_rejects_empty_or_duplicate_names() {
    let tmp = TempDir::new().unwrap();
    let service = VaultService::open(tmp.path().join("TripVault")).unwrap();
    let trip = service
        .create_trip(CreateTripInput {
            title: "Siquijor".into(),
            start_date: None,
            day_count: Some(2),
            currency: None,
            budget_minor: None,
            default_travel_mode: None,
            distance_unit: None,
        })
        .unwrap();
    let days = service.get_trip_schedule_days(&trip.id).unwrap();
    let day1_id = &days[0].id;

    let morning = service
        .create_section(day1_id, "Morning")
        .expect("create_section should succeed");
    assert_eq!(morning.name, "Morning");
    assert!(!morning.is_default_all_day);
    assert_eq!(morning.sort_order, 1);
    assert!(morning.entries.is_empty());

    let evening = service
        .create_section(day1_id, "  Sunset Drinks  ")
        .expect("create_section should trim");
    assert_eq!(evening.name, "Sunset Drinks");
    assert_eq!(evening.sort_order, 2);

    let updated_days = service.get_trip_schedule_days(&trip.id).unwrap();
    assert_eq!(updated_days[0].sections.len(), 3);
    assert_eq!(updated_days[0].sections[0].name, "All-Day");
    assert_eq!(updated_days[0].sections[1].name, "Morning");
    assert_eq!(updated_days[0].sections[2].name, "Sunset Drinks");

    // Empty or duplicate (case-insensitive) should fail validation
    assert!(matches!(
        service.create_section(day1_id, "   "),
        Err(VaultError::Validation(_))
    ));
    assert!(matches!(
        service.create_section(day1_id, "morning"),
        Err(VaultError::Validation(_))
    ));
    assert!(matches!(
        service.create_section(day1_id, "All-Day"),
        Err(VaultError::Validation(_))
    ));
    assert!(matches!(
        service.create_section("nonexistent-day", "Afternoon"),
        Err(VaultError::NotFound(_))
    ));
}

#[test]
fn rename_and_reorder_custom_sections_protects_all_day_and_validates() {
    let tmp = TempDir::new().unwrap();
    let service = VaultService::open(tmp.path().join("TripVault")).unwrap();
    let trip = service
        .create_trip(CreateTripInput {
            title: "Bohol".into(),
            start_date: None,
            day_count: Some(1),
            currency: None,
            budget_minor: None,
            default_travel_mode: None,
            distance_unit: None,
        })
        .unwrap();
    let days = service.get_trip_schedule_days(&trip.id).unwrap();
    let day_id = &days[0].id;
    let all_day_id = &days[0].sections[0].id;

    let sec_a = service.create_section(day_id, "Morning").unwrap();
    let sec_b = service.create_section(day_id, "Afternoon").unwrap();

    // Cannot rename All-Day
    assert!(matches!(
        service.rename_section(all_day_id, "Anything"),
        Err(VaultError::Validation(_))
    ));

    // Cannot rename to empty or duplicate
    assert!(matches!(
        service.rename_section(&sec_a.id, "  "),
        Err(VaultError::Validation(_))
    ));
    assert!(matches!(
        service.rename_section(&sec_a.id, "afternoon"),
        Err(VaultError::Validation(_))
    ));

    let renamed = service
        .rename_section(&sec_a.id, "Early Morning")
        .expect("rename_section should succeed");
    assert_eq!(renamed.name, "Early Morning");

    // Reorder custom sections: put Afternoon before Early Morning (All-Day stays first)
    service
        .reorder_sections(
            day_id,
            &[
                all_day_id.clone(),
                sec_b.id.clone(),
                sec_a.id.clone(),
            ],
        )
        .expect("reorder_sections should succeed");

    let updated = service.get_trip_schedule_days(&trip.id).unwrap();
    let names: Vec<&str> = updated[0]
        .sections
        .iter()
        .map(|s| s.name.as_str())
        .collect();
    assert_eq!(names, vec!["All-Day", "Afternoon", "Early Morning"]);

    // Cannot move All-Day out of first position
    assert!(matches!(
        service.reorder_sections(
            day_id,
            &[sec_b.id.clone(), all_day_id.clone(), sec_a.id.clone()]
        ),
        Err(VaultError::Validation(_))
    ));
}

#[test]
fn standalone_schedule_entry_crud_persists_and_validates() {
    let tmp = TempDir::new().unwrap();
    let service = VaultService::open(tmp.path().join("TripVault")).unwrap();
    let trip = service
        .create_trip(CreateTripInput {
            title: "Palawan".into(),
            start_date: None,
            day_count: Some(1),
            currency: None,
            budget_minor: None,
            default_travel_mode: None,
            distance_unit: None,
        })
        .unwrap();
    let days = service.get_trip_schedule_days(&trip.id).unwrap();
    let all_day_id = &days[0].sections[0].id;

    // Create standalone entries
    let flight = service
        .create_standalone_entry(CreateStandaloneEntryInput {
            section_id: all_day_id.clone(),
            title: "  Flight arrives 10:30am  ".into(),
            notes: Some("Terminal 3".into()),
            price_min_minor: None,
            price_max_minor: None,
            category_id: None,
            location: None,
            travel_mode_override: None,
        })
        .expect("create_standalone_entry should succeed");
    assert_eq!(flight.title.as_deref(), Some("Flight arrives 10:30am"));
    assert_eq!(flight.notes.as_deref(), Some("Terminal 3"));
    assert_eq!(flight.card_id, None);
    assert_eq!(flight.sort_order, 0);

    let ferry = service
        .create_standalone_entry(CreateStandaloneEntryInput {
            section_id: all_day_id.clone(),
            title: "Port Barton van".into(),
            notes: Some("   ".into()),
            price_min_minor: None,
            price_max_minor: None,
            category_id: None,
            location: None,
            travel_mode_override: None,
        })
        .unwrap();
    assert_eq!(ferry.notes, None);
    assert_eq!(ferry.sort_order, 1);

    // Reject empty title
    assert!(matches!(
        service.create_standalone_entry(CreateStandaloneEntryInput {
            section_id: all_day_id.clone(),
            title: "   ".into(),
            notes: None,
            price_min_minor: None,
            price_max_minor: None,
            category_id: None,
            location: None,
            travel_mode_override: None,
        }),
        Err(VaultError::Validation(_))
    ));

    // Update entry
    let updated = service
        .update_schedule_entry(UpdateScheduleEntryInput {
            id: flight.id.clone(),
            title: Some("Flight arrives 11:00am".into()),
            notes: Some("Delayed 30m".into()),
            price_min_minor: None,
            price_max_minor: None,
            category_id: None,
            location: None,
            travel_mode_override: None,
        })
        .expect("update_schedule_entry should succeed");
    assert_eq!(updated.title.as_deref(), Some("Flight arrives 11:00am"));
    assert_eq!(updated.notes.as_deref(), Some("Delayed 30m"));

    // Delete entry
    service
        .delete_schedule_entry(&flight.id)
        .expect("delete_schedule_entry should succeed");

    let reloaded = service.get_trip_schedule_days(&trip.id).unwrap();
    assert_eq!(reloaded[0].sections[0].entries.len(), 1);
    assert_eq!(reloaded[0].sections[0].entries[0].id, ferry.id);
    assert_eq!(reloaded[0].sections[0].entries[0].sort_order, 0);

    assert!(matches!(
        service.delete_schedule_entry(&flight.id),
        Err(VaultError::NotFound(_))
    ));
}

#[test]
fn delete_section_protects_all_day_and_migrates_entries_into_all_day() {
    let tmp = TempDir::new().unwrap();
    let service = VaultService::open(tmp.path().join("TripVault")).unwrap();
    let trip = service
        .create_trip(CreateTripInput {
            title: "Siquijor".into(),
            start_date: None,
            day_count: Some(1),
            currency: None,
            budget_minor: None,
            default_travel_mode: None,
            distance_unit: None,
        })
        .unwrap();
    let days = service.get_trip_schedule_days(&trip.id).unwrap();
    let day_id = &days[0].id;
    let all_day_id = &days[0].sections[0].id;

    let morning = service.create_section(day_id, "Morning").unwrap();
    let evening = service.create_section(day_id, "Evening").unwrap();

    // Existing entry in All-Day
    service
        .create_standalone_entry(CreateStandaloneEntryInput {
            section_id: all_day_id.clone(),
            title: "Scooter rental".into(),
            notes: None,
            price_min_minor: None,
            price_max_minor: None,
            category_id: None,
            location: None,
            travel_mode_override: None,
        })
        .unwrap();

    // Two entries in Morning
    service
        .create_standalone_entry(CreateStandaloneEntryInput {
            section_id: morning.id.clone(),
            title: "Cambugahay Falls".into(),
            notes: None,
            price_min_minor: None,
            price_max_minor: None,
            category_id: None,
            location: None,
            travel_mode_override: None,
        })
        .unwrap();
    service
        .create_standalone_entry(CreateStandaloneEntryInput {
            section_id: morning.id.clone(),
            title: "Salagdoong Beach".into(),
            notes: None,
            price_min_minor: None,
            price_max_minor: None,
            category_id: None,
            location: None,
            travel_mode_override: None,
        })
        .unwrap();

    // Cannot delete All-Day
    assert!(matches!(
        service.delete_section(all_day_id),
        Err(VaultError::Validation(_))
    ));

    // Deleting Morning moves its entries to All-Day in order after existing All-Day entries
    service
        .delete_section(&morning.id)
        .expect("delete_section should succeed");

    let updated = service.get_trip_schedule_days(&trip.id).unwrap();
    assert_eq!(updated[0].sections.len(), 2);
    assert_eq!(updated[0].sections[0].id, *all_day_id);
    assert_eq!(updated[0].sections[1].id, evening.id);
    assert_eq!(updated[0].sections[1].sort_order, 1);

    let all_day_titles: Vec<&str> = updated[0].sections[0]
        .entries
        .iter()
        .map(|e| e.title.as_deref().unwrap())
        .collect();
    assert_eq!(
        all_day_titles,
        vec!["Scooter rental", "Cambugahay Falls", "Salagdoong Beach"]
    );

    assert!(matches!(
        service.delete_section(&morning.id),
        Err(VaultError::NotFound(_))
    ));
}

#[test]
fn move_schedule_entry_reorders_within_section_and_moves_across_sections_and_days() {
    let tmp = TempDir::new().unwrap();
    let service = VaultService::open(tmp.path().join("TripVault")).unwrap();
    let trip = service
        .create_trip(CreateTripInput {
            title: "Siquijor".into(),
            start_date: None,
            day_count: Some(2),
            currency: None,
            budget_minor: None,
            default_travel_mode: None,
            distance_unit: None,
        })
        .unwrap();
    let days = service.get_trip_schedule_days(&trip.id).unwrap();
    let day1_all_day = &days[0].sections[0].id;
    let day2_all_day = &days[1].sections[0].id;
    let day1_morning = service.create_section(&days[0].id, "Morning").unwrap();

    let e1 = service
        .create_standalone_entry(CreateStandaloneEntryInput {
            section_id: day1_all_day.clone(),
            title: "First".into(),
            notes: None,
            price_min_minor: None,
            price_max_minor: None,
            category_id: None,
            location: None,
            travel_mode_override: None,
        })
        .unwrap();
    let e2 = service
        .create_standalone_entry(CreateStandaloneEntryInput {
            section_id: day1_all_day.clone(),
            title: "Second".into(),
            notes: None,
            price_min_minor: None,
            price_max_minor: None,
            category_id: None,
            location: None,
            travel_mode_override: None,
        })
        .unwrap();
    let e3 = service
        .create_standalone_entry(CreateStandaloneEntryInput {
            section_id: day1_all_day.clone(),
            title: "Third".into(),
            notes: None,
            price_min_minor: None,
            price_max_minor: None,
            category_id: None,
            location: None,
            travel_mode_override: None,
        })
        .unwrap();

    // 1. Reorder within same section: move Third to index 0 -> [Third, First, Second]
    service
        .move_schedule_entry(MoveScheduleEntryInput {
            entry_id: e3.id.clone(),
            target_section_id: day1_all_day.clone(),
            target_index: 0,
        })
        .expect("reorder within section should succeed");

    let d = service.get_trip_schedule_days(&trip.id).unwrap();
    let titles: Vec<&str> = d[0].sections[0]
        .entries
        .iter()
        .map(|e| e.title.as_deref().unwrap())
        .collect();
    assert_eq!(titles, vec!["Third", "First", "Second"]);

    // 2. Move across sections on same day: move First to Morning index 0
    service
        .move_schedule_entry(MoveScheduleEntryInput {
            entry_id: e1.id.clone(),
            target_section_id: day1_morning.id.clone(),
            target_index: 0,
        })
        .expect("move across sections should succeed");

    let d = service.get_trip_schedule_days(&trip.id).unwrap();
    assert_eq!(d[0].sections[0].entries.len(), 2);
    assert_eq!(d[0].sections[1].entries.len(), 1);
    assert_eq!(d[0].sections[1].entries[0].id, e1.id);

    // 3. Move across days: move Second to Day 2 All-Day
    service
        .move_schedule_entry(MoveScheduleEntryInput {
            entry_id: e2.id.clone(),
            target_section_id: day2_all_day.clone(),
            target_index: 0,
        })
        .expect("move across days should succeed");

    let d = service.get_trip_schedule_days(&trip.id).unwrap();
    assert_eq!(d[0].sections[0].entries.len(), 1);
    assert_eq!(d[0].sections[0].entries[0].id, e3.id);
    assert_eq!(d[1].sections[0].entries.len(), 1);
    assert_eq!(d[1].sections[0].entries[0].id, e2.id);
}

#[test]
fn reorder_days_moves_sections_and_entries_atomically_and_validates() {
    let dir = TempDir::new().unwrap();
    let service = VaultService::open(dir.path().to_path_buf()).unwrap();
    let trip = service
        .create_trip(CreateTripInput {
            title: "Siquijor".into(),
            start_date: Some("2026-06-12".into()),
            day_count: Some(3),
            currency: None,
            budget_minor: None,
            default_travel_mode: None,
            distance_unit: None,
        })
        .unwrap();

    let days = service.get_trip_schedule_days(&trip.id).unwrap();
    let d1_id = days[0].id.clone();
    let d2_id = days[1].id.clone();
    let d3_id = days[2].id.clone();

    // Populate Day 1, Day 2, Day 3 with custom sections and entries
    let d1_morning = service.create_section(&d1_id, "Morning").unwrap();
    service
        .create_standalone_entry(CreateStandaloneEntryInput {
            section_id: d1_morning.id.clone(),
            title: "D1 Ferry".into(),
            notes: None,
            price_min_minor: None,
            price_max_minor: None,
            category_id: None,
            location: None,
            travel_mode_override: None,
        })
        .unwrap();

    let d2_evening = service.create_section(&d2_id, "Evening").unwrap();
    service
        .create_standalone_entry(CreateStandaloneEntryInput {
            section_id: days[1].sections[0].id.clone(),
            title: "D2 Resort".into(),
            notes: None,
            price_min_minor: None,
            price_max_minor: None,
            category_id: None,
            location: None,
            travel_mode_override: None,
        })
        .unwrap();
    service
        .create_standalone_entry(CreateStandaloneEntryInput {
            section_id: d2_evening.id.clone(),
            title: "D2 Sunset".into(),
            notes: None,
            price_min_minor: None,
            price_max_minor: None,
            category_id: None,
            location: None,
            travel_mode_override: None,
        })
        .unwrap();

    // Validation: missing day, duplicate day, unknown trip
    assert!(matches!(
        service.reorder_days(&trip.id, &[d1_id.clone(), d2_id.clone()]),
        Err(VaultError::Validation(_))
    ));
    assert!(matches!(
        service.reorder_days(&trip.id, &[d1_id.clone(), d1_id.clone(), d3_id.clone()]),
        Err(VaultError::Validation(_))
    ));
    assert!(matches!(
        service.reorder_days("nonexistent-trip", &[d1_id.clone(), d2_id.clone(), d3_id.clone()]),
        Err(VaultError::NotFound(_))
    ));

    // Reorder: [Day 3, Day 1, Day 2]
    service
        .reorder_days(&trip.id, &[d3_id.clone(), d1_id.clone(), d2_id.clone()])
        .expect("reorder_days should succeed");

    let reordered = service.get_trip_schedule_days(&trip.id).unwrap();
    assert_eq!(reordered.len(), 3);
    assert_eq!(reordered[0].id, d3_id);
    assert_eq!(reordered[0].sort_order, 0);
    assert_eq!(reordered[1].id, d1_id);
    assert_eq!(reordered[1].sort_order, 1);
    assert_eq!(reordered[1].sections[1].name, "Morning");
    assert_eq!(reordered[1].sections[1].entries[0].title.as_deref(), Some("D1 Ferry"));
    assert_eq!(reordered[2].id, d2_id);
    assert_eq!(reordered[2].sort_order, 2);
    assert_eq!(reordered[2].sections[0].entries[0].title.as_deref(), Some("D2 Resort"));
    assert_eq!(reordered[2].sections[1].name, "Evening");
    assert_eq!(reordered[2].sections[1].entries[0].title.as_deref(), Some("D2 Sunset"));
}

#[test]
fn update_trip_safe_duration_trimming_handles_empty_rescue_and_delete_modes() {
    let dir = TempDir::new().unwrap();
    let service = VaultService::open(dir.path().to_path_buf()).unwrap();
    let trip = service
        .create_trip(CreateTripInput {
            title: "Siquijor".into(),
            start_date: None,
            day_count: Some(4),
            currency: None,
            budget_minor: None,
            default_travel_mode: None,
            distance_unit: None,
        })
        .unwrap();

    let days = service.get_trip_schedule_days(&trip.id).unwrap();
    let d2_all_day = days[1].sections[0].id.clone();
    let d3_all_day = days[2].sections[0].id.clone();
    let d4_all_day = days[3].sections[0].id.clone();

    // Day 2 already has an entry in All-Day
    service
        .create_standalone_entry(CreateStandaloneEntryInput {
            section_id: d2_all_day.clone(),
            title: "D2 Existing".into(),
            notes: None,
            price_min_minor: None,
            price_max_minor: None,
            category_id: None,
            location: None,
            travel_mode_override: None,
        })
        .unwrap();

    // Day 3 has an entry in All-Day and a custom section entry
    service
        .create_standalone_entry(CreateStandaloneEntryInput {
            section_id: d3_all_day,
            title: "D3 All-Day".into(),
            notes: None,
            price_min_minor: None,
            price_max_minor: None,
            category_id: None,
            location: None,
            travel_mode_override: None,
        })
        .unwrap();
    let d3_evening = service.create_section(&days[2].id, "Evening").unwrap();
    service
        .create_standalone_entry(CreateStandaloneEntryInput {
            section_id: d3_evening.id,
            title: "D3 Evening".into(),
            notes: None,
            price_min_minor: None,
            price_max_minor: None,
            category_id: None,
            location: None,
            travel_mode_override: None,
        })
        .unwrap();

    // Day 4 has an entry
    service
        .create_standalone_entry(CreateStandaloneEntryInput {
            section_id: d4_all_day,
            title: "D4 Morning Ferry".into(),
            notes: None,
            price_min_minor: None,
            price_max_minor: None,
            category_id: None,
            location: None,
            travel_mode_override: None,
        })
        .unwrap();

    // Trimming to 2 days without trim_mode must fail when trimmed days have entries
    let missing_mode = service.update_trip(UpdateTripInput {
        id: trip.id.clone(),
        title: "Siquijor".into(),
        start_date: None,
        day_count: Some(2),
        trim_mode: None,
        currency: None,
        budget_minor: None,
        default_travel_mode: None,
        distance_unit: None,
    });
    assert!(matches!(missing_mode, Err(VaultError::Validation(_))));
    assert_eq!(service.get_trip_schedule_days(&trip.id).unwrap().len(), 4);

    // Mode 1: move_to_last_day_all_day rescues Day 3 & Day 4 entries into Day 2 All-Day in order
    let rescued = service
        .update_trip(UpdateTripInput {
            id: trip.id.clone(),
            title: "Siquijor".into(),
            start_date: None,
            day_count: Some(2),
            trim_mode: Some(TrimDaysMode::MoveToLastDayAllDay),
            currency: None,
            budget_minor: None,
            default_travel_mode: None,
            distance_unit: None,
        })
        .expect("move_to_last_day_all_day trim should succeed");
    assert_eq!(rescued.day_count, 2);

    let after_rescue = service.get_trip_schedule_days(&trip.id).unwrap();
    assert_eq!(after_rescue.len(), 2);
    let d2_titles: Vec<&str> = after_rescue[1].sections[0]
        .entries
        .iter()
        .filter_map(|e| e.title.as_deref())
        .collect();
    assert_eq!(
        d2_titles,
        vec!["D2 Existing", "D3 All-Day", "D3 Evening", "D4 Morning Ferry"]
    );

    // Mode 2: delete_entries removes Day 2 and its entries when trimming from 2 -> 1
    let deleted = service
        .update_trip(UpdateTripInput {
            id: trip.id.clone(),
            title: "Siquijor".into(),
            start_date: None,
            day_count: Some(1),
            trim_mode: Some(TrimDaysMode::DeleteEntries),
            currency: None,
            budget_minor: None,
            default_travel_mode: None,
            distance_unit: None,
        })
        .expect("delete_entries trim should succeed");
    assert_eq!(deleted.day_count, 1);

    let after_delete = service.get_trip_schedule_days(&trip.id).unwrap();
    assert_eq!(after_delete.len(), 1);
    assert!(after_delete[0].sections[0].entries.is_empty());

    // Growing back to 3 and trimming empty Day 3 -> 2 succeeds with trim_mode: None
    service
        .update_trip(UpdateTripInput {
            id: trip.id.clone(),
            title: "Siquijor".into(),
            start_date: None,
            day_count: Some(3),
            trim_mode: None,
            currency: None,
            budget_minor: None,
            default_travel_mode: None,
            distance_unit: None,
        })
        .unwrap();
    let trimmed_empty = service
        .update_trip(UpdateTripInput {
            id: trip.id.clone(),
            title: "Siquijor".into(),
            start_date: None,
            day_count: Some(2),
            trim_mode: None,
            currency: None,
            budget_minor: None,
            default_travel_mode: None,
            distance_unit: None,
        })
        .expect("trimming empty trailing days should succeed without trim_mode");
    assert_eq!(trimmed_empty.day_count, 2);
}

#[test]
fn create_card_and_list_cards_persist_blank_text_and_link_cards() {
    let tmp = TempDir::new().unwrap();
    let vault_root = tmp.path().join("TripVault");
    let service = VaultService::open(vault_root.clone()).unwrap();

    let trip = service
        .create_trip(CreateTripInput {
            title: "Siquijor".into(),
            start_date: None,
            day_count: None,
            currency: None,
            budget_minor: None,
            default_travel_mode: None,
            distance_unit: None,
        })
        .unwrap();

    let blank = service
        .create_card(CreateCardInput {
            trip_id: trip.id.clone(),
            title: None,
            notes: None,
            source_url: None,
            pos_x: 120.5,
            pos_y: 80.0,
            category_id: None,
            price_min_minor: None,
            price_max_minor: None,
            location: None,
        })
        .expect("blank card should be created");

    assert_eq!(blank.trip_id, trip.id);
    assert_eq!(blank.pos_x, 120.5);
    assert_eq!(blank.pos_y, 80.0);
    assert_eq!(blank.width, 240.0);
    assert_eq!(blank.image_fit, "fill");
    assert_eq!(blank.title, None);

    let link = service
        .create_card(CreateCardInput {
            trip_id: trip.id.clone(),
            title: Some("  airbnb.com  ".into()),
            notes: Some("Oceanfront villa".into()),
            source_url: Some("https://www.airbnb.com/rooms/123".into()),
            pos_x: 400.0,
            pos_y: 220.0,
            category_id: None,
            price_min_minor: None,
            price_max_minor: None,
            location: None,
        })
        .expect("link card should be created");

    assert_eq!(link.title.as_deref(), Some("airbnb.com"));
    assert_eq!(link.notes.as_deref(), Some("Oceanfront villa"));
    assert_eq!(
        link.source_url.as_deref(),
        Some("https://www.airbnb.com/rooms/123")
    );

    let cards = service.list_cards(&trip.id).unwrap();
    assert_eq!(cards.len(), 2);

    // Missing trip returns NotFound
    let missing = service.create_card(CreateCardInput {
        trip_id: "nonexistent".into(),
        title: None,
        notes: None,
        source_url: None,
        pos_x: 0.0,
        pos_y: 0.0,
        category_id: None,
        price_min_minor: None,
        price_max_minor: None,
        location: None,
    });
    assert!(matches!(missing, Err(VaultError::NotFound(_))));
}

#[test]
fn update_card_position_and_delete_card_persist_changes() {
    let tmp = TempDir::new().unwrap();
    let service = VaultService::open(tmp.path().join("TripVault")).unwrap();

    let trip = service
        .create_trip(CreateTripInput {
            title: "Palawan".into(),
            start_date: None,
            day_count: None,
            currency: None,
            budget_minor: None,
            default_travel_mode: None,
            distance_unit: None,
        })
        .unwrap();

    let card = service
        .create_card(CreateCardInput {
            trip_id: trip.id.clone(),
            title: Some("Old Title".into()),
            notes: None,
            source_url: None,
            pos_x: 10.0,
            pos_y: 20.0,
            category_id: None,
            price_min_minor: None,
            price_max_minor: None,
            location: None,
        })
        .unwrap();

    let updated = service
        .update_card(UpdateCardInput {
            id: card.id.clone(),
            title: Some("El Nido Lagoon".into()),
            notes: Some("Book kayak early".into()),
            source_url: Some("https://example.com/lagoon".into()),
            category_id: None,
            price_min_minor: None,
            price_max_minor: None,
            location: None,
        })
        .expect("update_card should succeed");

    assert_eq!(updated.title.as_deref(), Some("El Nido Lagoon"));
    assert_eq!(updated.notes.as_deref(), Some("Book kayak early"));
    assert_eq!(
        updated.source_url.as_deref(),
        Some("https://example.com/lagoon")
    );
    assert_eq!(updated.pos_x, 10.0);

    let moved = service
        .update_card_position(UpdateCardPositionInput {
            id: card.id.clone(),
            pos_x: 345.5,
            pos_y: -120.25,
        })
        .expect("update_card_position should succeed");

    assert_eq!(moved.pos_x, 345.5);
    assert_eq!(moved.pos_y, -120.25);
    assert_eq!(moved.title.as_deref(), Some("El Nido Lagoon"));

    service
        .delete_card(&card.id, None)
        .expect("delete_card should succeed");
    assert!(service.list_cards(&trip.id).unwrap().is_empty());

    let missing = service.delete_card(&card.id, None);
    assert!(matches!(missing, Err(VaultError::NotFound(_))));
}

#[test]
fn update_trip_camera_persists_pan_zoom_and_initialized_flag() {
    let tmp = TempDir::new().unwrap();
    let vault_root = tmp.path().join("TripVault");
    let service = VaultService::open(vault_root.clone()).unwrap();

    let trip = service
        .create_trip(CreateTripInput {
            title: "Bohol".into(),
            start_date: None,
            day_count: None,
            currency: None,
            budget_minor: None,
            default_travel_mode: None,
            distance_unit: None,
        })
        .unwrap();
    assert!(!trip.camera_initialized);
    assert_eq!(trip.camera_x, 0.0);
    assert_eq!(trip.camera_y, 0.0);
    assert_eq!(trip.camera_zoom, 1.0);

    let updated = service
        .update_trip_camera(UpdateTripCameraInput {
            trip_id: trip.id.clone(),
            camera_x: -180.5,
            camera_y: 95.25,
            camera_zoom: 1.4,
        })
        .expect("update_trip_camera should succeed");

    assert!(updated.camera_initialized);
    assert_eq!(updated.camera_x, -180.5);
    assert_eq!(updated.camera_y, 95.25);
    assert_eq!(updated.camera_zoom, 1.4);

    drop(service);
    let reopened = VaultService::open(vault_root).unwrap();
    let trips = reopened.list_trips().unwrap();
    assert!(trips[0].camera_initialized);
    assert_eq!(trips[0].camera_x, -180.5);
    assert_eq!(trips[0].camera_y, 95.25);
    assert_eq!(trips[0].camera_zoom, 1.4);

    let invalid_zoom = reopened.update_trip_camera(UpdateTripCameraInput {
        trip_id: trip.id,
        camera_x: 0.0,
        camera_y: 0.0,
        camera_zoom: 0.0,
    });
    assert!(matches!(invalid_zoom, Err(VaultError::Validation(_))));
}

#[test]
fn update_trip_camera_clamps_positive_zoom_to_shared_bounds_and_rejects_invalid_values() {
    let tmp = TempDir::new().unwrap();
    let service = VaultService::open(tmp.path().join("TripVault")).unwrap();
    let trip = service
        .create_trip(CreateTripInput {
            title: "Cebu".into(),
            start_date: None,
            day_count: None,
            currency: None,
            budget_minor: None,
            default_travel_mode: None,
            distance_unit: None,
        })
        .unwrap();

    let clamped_min = service
        .update_trip_camera(UpdateTripCameraInput {
            trip_id: trip.id.clone(),
            camera_x: 10.0,
            camera_y: 20.0,
            camera_zoom: 0.05,
        })
        .expect("positive zoom below min should clamp to 0.2");
    assert_eq!(clamped_min.camera_zoom, 0.2);

    let clamped_max = service
        .update_trip_camera(UpdateTripCameraInput {
            trip_id: trip.id.clone(),
            camera_x: 10.0,
            camera_y: 20.0,
            camera_zoom: 5.0,
        })
        .expect("positive zoom above max should clamp to 3.0");
    assert_eq!(clamped_max.camera_zoom, 3.0);

    for invalid in [0.0, -1.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let result = service.update_trip_camera(UpdateTripCameraInput {
            trip_id: trip.id.clone(),
            camera_x: 0.0,
            camera_y: 0.0,
            camera_zoom: invalid,
        });
        assert!(
            matches!(result, Err(VaultError::Validation(_))),
            "expected validation error for zoom {invalid}"
        );
    }
}

#[test]
fn create_card_from_image_bytes_and_file_save_verbatim_and_normalize_size() {
    let tmp = TempDir::new().unwrap();
    let vault_root = tmp.path().join("TripVault");
    let service = VaultService::open(vault_root.clone()).unwrap();

    let trip = service
        .create_trip(CreateTripInput {
            title: "Siquijor".into(),
            start_date: None,
            day_count: None,
            currency: None,
            budget_minor: None,
            default_travel_mode: None,
            distance_unit: None,
        })
        .unwrap();

    let raw_png_bytes = b"\x89PNG\r\n\x1a\nfake-png-payload-123".to_vec();
    let bytes_card = service
        .create_card_from_image_bytes(CreateCardFromImageBytesInput {
            trip_id: trip.id.clone(),
            bytes: raw_png_bytes.clone(),
            extension: "png".into(),
            pos_x: 120.0,
            pos_y: 80.0,
            title: None,
        })
        .expect("create_card_from_image_bytes should succeed");

    let rel_path = bytes_card
        .image_path
        .as_deref()
        .expect("image_path should be set");
    assert!(rel_path.starts_with(&format!("assets/{}/", trip.id)));
    assert!(rel_path.ends_with(".png"));
    assert_eq!(bytes_card.image_fit, "fill");
    assert_eq!(bytes_card.width, 240.0);
    assert_eq!(bytes_card.image_height, 160.0);
    assert_eq!(fs::read(vault_root.join(rel_path)).unwrap(), raw_png_bytes);

    let external_file = tmp.path().join("beach-sunset.JPEG");
    let raw_jpg_bytes = {
        let img = image::RgbImage::from_pixel(4, 4, image::Rgb([240, 140, 60]));
        let mut buf = std::io::Cursor::new(Vec::new());
        img.write_to(&mut buf, image::ImageFormat::Jpeg).unwrap();
        buf.into_inner()
    };
    fs::write(&external_file, &raw_jpg_bytes).unwrap();

    let file_card = service
        .create_card_from_image_file(CreateCardFromImageFileInput {
            trip_id: trip.id.clone(),
            file_path: external_file.to_string_lossy().into_owned(),
            pos_x: 300.0,
            pos_y: 200.0,
        })
        .expect("create_card_from_image_file should succeed");

    let file_rel = file_card
        .image_path
        .as_deref()
        .expect("image_path should be set");
    assert!(file_rel.starts_with(&format!("assets/{}/", trip.id)));
    assert!(file_rel.ends_with(".jpeg"));
    assert_eq!(file_card.image_fit, "fill");
    assert_eq!(file_card.width, 240.0);
    assert_eq!(file_card.image_height, 160.0);
    assert_eq!(fs::read(vault_root.join(file_rel)).unwrap(), raw_jpg_bytes);

    let empty_err = service.create_card_from_image_bytes(CreateCardFromImageBytesInput {
        trip_id: trip.id,
        bytes: vec![],
        extension: "png".into(),
        pos_x: 0.0,
        pos_y: 0.0,
        title: None,
    });
    assert!(matches!(empty_err, Err(VaultError::Validation(_))));
}

#[test]
fn attach_and_replace_card_image_and_delete_card_cleans_up_orphans() {
    let tmp = TempDir::new().unwrap();
    let vault_root = tmp.path().join("TripVault");
    let service = VaultService::open(vault_root.clone()).unwrap();

    let trip = service
        .create_trip(CreateTripInput {
            title: "Palawan".into(),
            start_date: None,
            day_count: None,
            currency: None,
            budget_minor: None,
            default_travel_mode: None,
            distance_unit: None,
        })
        .unwrap();

    let card = service
        .create_card(CreateCardInput {
            trip_id: trip.id.clone(),
            title: Some("Lagoon".into()),
            notes: None,
            source_url: None,
            pos_x: 10.0,
            pos_y: 20.0,
            category_id: None,
            price_min_minor: None,
            price_max_minor: None,
            location: None,
        })
        .unwrap();
    let img1_bytes = b"\x89PNG\r\n\x1a\nfirst-image".to_vec();
    let attached1 = service
        .attach_image_bytes_to_card(AttachImageBytesInput {
            card_id: card.id.clone(),
            bytes: img1_bytes.clone(),
            extension: "png".into(),
        })
        .expect("attach_image_bytes_to_card should succeed");

    let rel1 = attached1.image_path.clone().unwrap();
    assert!(vault_root.join(&rel1).exists());
    assert_eq!(fs::read(vault_root.join(&rel1)).unwrap(), img1_bytes);

    let external_img2 = tmp.path().join("second.webp");
    let img2_bytes = {
        let img = image::RgbImage::from_pixel(4, 4, image::Rgb([60, 180, 120]));
        let mut buf = std::io::Cursor::new(Vec::new());
        img.write_to(&mut buf, image::ImageFormat::WebP).unwrap();
        buf.into_inner()
    };
    fs::write(&external_img2, &img2_bytes).unwrap();

    let attached2 = service
        .attach_image_file_to_card(AttachImageFileInput {
            card_id: card.id.clone(),
            file_path: external_img2.to_string_lossy().into_owned(),
        })
        .expect("attach_image_file_to_card should succeed");

    let rel2 = attached2.image_path.clone().unwrap();
    assert_ne!(rel1, rel2);
    assert!(!vault_root.join(&rel1).exists(), "replaced image should be deleted");
    assert!(vault_root.join(&rel2).exists());

    service
        .delete_card(&card.id, None)
        .expect("delete_card should succeed");
    assert!(!vault_root.join(&rel2).exists(), "deleted card image should be cleaned up");
}

#[test]
fn update_card_image_fit_and_size_persist_and_clamp_bounds() {
    let tmp = TempDir::new().unwrap();
    let vault_root = tmp.path().join("TripVault");
    let service = VaultService::open(vault_root.clone()).unwrap();

    let trip = service
        .create_trip(CreateTripInput {
            title: "Siargao".into(),
            start_date: None,
            day_count: None,
            currency: None,
            budget_minor: None,
            default_travel_mode: None,
            distance_unit: None,
        })
        .unwrap();

    let card = service
        .create_card_from_image_bytes(CreateCardFromImageBytesInput {
            trip_id: trip.id.clone(),
            bytes: b"\x89PNG\r\n\x1a\npayload".to_vec(),
            extension: "png".into(),
            pos_x: 0.0,
            pos_y: 0.0,
            title: None,
        })
        .unwrap();

    let fitted = service
        .update_card_image_fit(UpdateCardImageFitInput {
            id: card.id.clone(),
            image_fit: "fit".into(),
        })
        .expect("update_card_image_fit should succeed");
    assert_eq!(fitted.image_fit, "fit");

    let invalid_fit = service.update_card_image_fit(UpdateCardImageFitInput {
        id: card.id.clone(),
        image_fit: "stretch".into(),
    });
    assert!(matches!(invalid_fit, Err(VaultError::Validation(_))));

    let resized = service
        .update_card_size(UpdateCardSizeInput {
            id: card.id.clone(),
            width: 420.0,
            image_height: 280.0,
        })
        .expect("update_card_size should succeed");
    assert_eq!(resized.width, 420.0);
    assert_eq!(resized.image_height, 280.0);

    // Clamping to min/max bounds
    let clamped_min = service
        .update_card_size(UpdateCardSizeInput {
            id: card.id.clone(),
            width: 40.0,
            image_height: 10.0,
        })
        .unwrap();
    assert_eq!(clamped_min.width, 180.0);
    assert_eq!(clamped_min.image_height, 100.0);

    let clamped_max = service
        .update_card_size(UpdateCardSizeInput {
            id: card.id.clone(),
            width: 1200.0,
            image_height: 999.0,
        })
        .unwrap();
    assert_eq!(clamped_max.width, 640.0);
    assert_eq!(clamped_max.image_height, 600.0);

    for (width, image_height) in [(f64::NAN, 200.0), (240.0, f64::INFINITY)] {
        let invalid_size = service.update_card_size(UpdateCardSizeInput {
            id: card.id.clone(),
            width,
            image_height,
        });
        assert!(matches!(invalid_size, Err(VaultError::Validation(_))));
    }

    drop(service);
    let reopened = VaultService::open(vault_root).unwrap();
    let cards = reopened.list_cards(&trip.id).unwrap();
    assert_eq!(cards[0].image_fit, "fit");
    assert_eq!(cards[0].width, 640.0);
    assert_eq!(cards[0].image_height, 600.0);
}

#[test]
fn group_crud_nesting_wrap_width_and_validation() {
    let tmp = TempDir::new().unwrap();
    let vault_root = tmp.path().join("TripVault");
    let service = VaultService::open(vault_root.clone()).unwrap();

    let trip = service
        .create_trip(CreateTripInput {
            title: "Siquijor".into(),
            start_date: None,
            day_count: None,
            currency: None,
            budget_minor: None,
            default_travel_mode: None,
            distance_unit: None,
        })
        .unwrap();
    let other_trip = service
        .create_trip(CreateTripInput {
            title: "Bohol".into(),
            start_date: None,
            day_count: None,
            currency: None,
            budget_minor: None,
            default_travel_mode: None,
            distance_unit: None,
        })
        .unwrap();

    let root_group = service
        .create_group(CreateGroupInput {
            trip_id: trip.id.clone(),
            parent_group_id: None,
            title: "  Siquijor  ".into(),
            color: Some("sky".into()),
            pos_x: 120.0,
            pos_y: 80.0,
            wrap_width: Some(640.0),
        })
        .expect("create root group should succeed");

    assert_eq!(root_group.title, "Siquijor");
    assert_eq!(root_group.color, "sky");
    assert_eq!(root_group.parent_group_id, None);
    assert_eq!(root_group.pos_x, 120.0);
    assert_eq!(root_group.pos_y, 80.0);
    assert_eq!(root_group.wrap_width, Some(640.0));

    let stay_group = service
        .create_group(CreateGroupInput {
            trip_id: trip.id.clone(),
            parent_group_id: Some(root_group.id.clone()),
            title: "Stay".into(),
            color: Some("mint".into()),
            pos_x: 0.0,
            pos_y: 0.0,
            wrap_width: None,
        })
        .expect("create nested child group should succeed");
    assert_eq!(stay_group.parent_group_id.as_deref(), Some(root_group.id.as_str()));
    assert_eq!(stay_group.sort_order, 0);

    let beachfront = service
        .create_group(CreateGroupInput {
            trip_id: trip.id.clone(),
            parent_group_id: Some(stay_group.id.clone()),
            title: "Beachfront".into(),
            color: None,
            pos_x: 0.0,
            pos_y: 0.0,
            wrap_width: None,
        })
        .expect("create 3rd level nested group should succeed");
    assert_eq!(beachfront.parent_group_id.as_deref(), Some(stay_group.id.as_str()));
    assert_eq!(beachfront.color, "sky");

    let updated = service
        .update_group(UpdateGroupInput {
            id: root_group.id.clone(),
            title: "Siquijor Island".into(),
            color: "peach".into(),
        })
        .expect("update_group should succeed");
    assert_eq!(updated.title, "Siquijor Island");
    assert_eq!(updated.color, "peach");

    let moved = service
        .update_group_position(UpdateGroupPositionInput {
            id: root_group.id.clone(),
            pos_x: 310.5,
            pos_y: -45.0,
        })
        .expect("update_group_position should succeed");
    assert_eq!(moved.pos_x, 310.5);
    assert_eq!(moved.pos_y, -45.0);

    let resized = service
        .update_group_wrap_width(UpdateGroupWrapWidthInput {
            id: root_group.id.clone(),
            wrap_width: Some(820.0),
        })
        .expect("update_group_wrap_width should succeed");
    assert_eq!(resized.wrap_width, Some(820.0));

    // Validation: empty title, invalid wrap_width, cross-trip parent
    assert!(matches!(
        service.create_group(CreateGroupInput {
            trip_id: trip.id.clone(),
            parent_group_id: None,
            title: "   ".into(),
            color: None,
            pos_x: 0.0,
            pos_y: 0.0,
            wrap_width: None,
        }),
        Err(VaultError::Validation(_))
    ));
    assert!(matches!(
        service.update_group_wrap_width(UpdateGroupWrapWidthInput {
            id: root_group.id.clone(),
            wrap_width: Some(40.0),
        }),
        Err(VaultError::Validation(_))
    ));
    assert!(matches!(
        service.create_group(CreateGroupInput {
            trip_id: other_trip.id.clone(),
            parent_group_id: Some(root_group.id.clone()),
            title: "Cross-trip".into(),
            color: None,
            pos_x: 0.0,
            pos_y: 0.0,
            wrap_width: None,
        }),
        Err(VaultError::Validation(_))
    ));

    // Reopen vault to confirm SQLite persistence
    drop(service);
    let reopened = VaultService::open(vault_root).unwrap();
    let groups = reopened.list_groups(&trip.id).unwrap();
    assert_eq!(groups.len(), 3);
    let loaded_root = groups.iter().find(|g| g.id == root_group.id).unwrap();
    assert_eq!(loaded_root.title, "Siquijor Island");
    assert_eq!(loaded_root.color, "peach");
    assert_eq!(loaded_root.pos_x, 310.5);
    assert_eq!(loaded_root.pos_y, -45.0);
    assert_eq!(loaded_root.wrap_width, Some(820.0));
}

#[test]
fn group_wrap_width_validates_against_shared_bounds_on_create_and_update() {
    let tmp = TempDir::new().unwrap();
    let service = VaultService::open(tmp.path().join("TripVault")).unwrap();
    let trip = service
        .create_trip(CreateTripInput {
            title: "Palawan".into(),
            start_date: None,
            day_count: None,
            currency: None,
            budget_minor: None,
            default_travel_mode: None,
            distance_unit: None,
        })
        .unwrap();

    for invalid in [279.0, 1401.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let created = service.create_group(CreateGroupInput {
            trip_id: trip.id.clone(),
            parent_group_id: None,
            title: "Invalid Width".into(),
            color: None,
            pos_x: 0.0,
            pos_y: 0.0,
            wrap_width: Some(invalid),
        });
        assert!(
            matches!(created, Err(VaultError::Validation(_))),
            "expected create_group validation error for wrap_width {invalid}"
        );
    }

    let min_group = service
        .create_group(CreateGroupInput {
            trip_id: trip.id.clone(),
            parent_group_id: None,
            title: "Min Width".into(),
            color: None,
            pos_x: 0.0,
            pos_y: 0.0,
            wrap_width: Some(280.0),
        })
        .expect("create_group should accept shared min wrap_width 280");
    assert_eq!(min_group.wrap_width, Some(280.0));

    let max_group = service
        .create_group(CreateGroupInput {
            trip_id: trip.id.clone(),
            parent_group_id: None,
            title: "Max Width".into(),
            color: None,
            pos_x: 100.0,
            pos_y: 0.0,
            wrap_width: Some(1400.0),
        })
        .expect("create_group should accept shared max wrap_width 1400");
    assert_eq!(max_group.wrap_width, Some(1400.0));

    for invalid in [279.0, 1401.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let updated = service.update_group_wrap_width(UpdateGroupWrapWidthInput {
            id: min_group.id.clone(),
            wrap_width: Some(invalid),
        });
        assert!(
            matches!(updated, Err(VaultError::Validation(_))),
            "expected update_group_wrap_width validation error for wrap_width {invalid}"
        );
    }

    let updated_max = service
        .update_group_wrap_width(UpdateGroupWrapWidthInput {
            id: min_group.id.clone(),
            wrap_width: Some(1400.0),
        })
        .expect("update_group_wrap_width should accept 1400");
    assert_eq!(updated_max.wrap_width, Some(1400.0));

    let updated_min = service
        .update_group_wrap_width(UpdateGroupWrapWidthInput {
            id: min_group.id.clone(),
            wrap_width: Some(280.0),
        })
        .expect("update_group_wrap_width should accept 280");
    assert_eq!(updated_min.wrap_width, Some(280.0));

    let cleared = service
        .update_group_wrap_width(UpdateGroupWrapWidthInput {
            id: min_group.id,
            wrap_width: None,
        })
        .expect("update_group_wrap_width should accept None");
    assert_eq!(cleared.wrap_width, None);
}

#[test]
fn move_group_and_move_card_handle_reordering_nesting_root_extraction_and_cycle_rejection() {
    let tmp = TempDir::new().unwrap();
    let service = VaultService::open(tmp.path().join("TripVault")).unwrap();
    let trip = service
        .create_trip(CreateTripInput {
            title: "Siquijor".into(),
            start_date: None,
            day_count: None,
            currency: None,
            budget_minor: None,
            default_travel_mode: None,
            distance_unit: None,
        })
        .unwrap();

    let group_a = service
        .create_group(CreateGroupInput {
            trip_id: trip.id.clone(),
            parent_group_id: None,
            title: "Siquijor".into(),
            color: Some("sky".into()),
            pos_x: 100.0,
            pos_y: 100.0,
            wrap_width: None,
        })
        .unwrap();
    let group_b = service
        .create_group(CreateGroupInput {
            trip_id: trip.id.clone(),
            parent_group_id: Some(group_a.id.clone()),
            title: "Stay".into(),
            color: Some("mint".into()),
            pos_x: 0.0,
            pos_y: 0.0,
            wrap_width: None,
        })
        .unwrap();
    let group_c = service
        .create_group(CreateGroupInput {
            trip_id: trip.id.clone(),
            parent_group_id: Some(group_b.id.clone()),
            title: "Beachfront".into(),
            color: Some("peach".into()),
            pos_x: 0.0,
            pos_y: 0.0,
            wrap_width: None,
        })
        .unwrap();

    let card_1 = service
        .create_card(CreateCardInput {
            trip_id: trip.id.clone(),
            title: Some("Coco Grove".into()),
            notes: None,
            source_url: None,
            pos_x: 0.0,
            pos_y: 0.0,
            category_id: None,
            price_min_minor: None,
            price_max_minor: None,
            location: None,
        })
        .unwrap();
    let card_2 = service
        .create_card(CreateCardInput {
            trip_id: trip.id.clone(),
            title: Some("White Villas".into()),
            notes: None,
            source_url: None,
            pos_x: 0.0,
            pos_y: 0.0,
            category_id: None,
            price_min_minor: None,
            price_max_minor: None,
            location: None,
        })
        .unwrap();

    // Move card_1 and card_2 into group_a
    let card_1 = service
        .move_card(MoveCardInput {
            card_id: card_1.id.clone(),
            target_group_id: Some(group_a.id.clone()),
            target_index: None,
            pos_x: None,
            pos_y: None,
        })
        .unwrap();
    assert_eq!(card_1.group_id.as_deref(), Some(group_a.id.as_str()));
    assert_eq!(card_1.sort_order, 1);

    let card_2 = service
        .move_card(MoveCardInput {
            card_id: card_2.id.clone(),
            target_group_id: Some(group_a.id.clone()),
            target_index: Some(0),
            pos_x: None,
            pos_y: None,
        })
        .unwrap();
    assert_eq!(card_2.sort_order, 0);

    let groups = service.list_groups(&trip.id).unwrap();
    let updated_b = groups.iter().find(|g| g.id == group_b.id).unwrap();
    assert_eq!(updated_b.sort_order, 1);

    // Cycle rejection: self, child, grandchild
    assert!(matches!(
        service.move_group(MoveGroupInput {
            group_id: group_a.id.clone(),
            target_parent_group_id: Some(group_a.id.clone()),
            target_index: None,
            pos_x: None,
            pos_y: None,
        }),
        Err(VaultError::Validation(_))
    ));
    assert!(matches!(
        service.move_group(MoveGroupInput {
            group_id: group_a.id.clone(),
            target_parent_group_id: Some(group_b.id.clone()),
            target_index: None,
            pos_x: None,
            pos_y: None,
        }),
        Err(VaultError::Validation(_))
    ));
    assert!(matches!(
        service.move_group(MoveGroupInput {
            group_id: group_a.id.clone(),
            target_parent_group_id: Some(group_c.id.clone()),
            target_index: None,
            pos_x: None,
            pos_y: None,
        }),
        Err(VaultError::Validation(_))
    ));

    // Move group_c from group_b into group_a at index 1
    let moved_c = service
        .move_group(MoveGroupInput {
            group_id: group_c.id.clone(),
            target_parent_group_id: Some(group_a.id.clone()),
            target_index: Some(1),
            pos_x: None,
            pos_y: None,
        })
        .unwrap();
    assert_eq!(moved_c.parent_group_id.as_deref(), Some(group_a.id.as_str()));
    assert_eq!(moved_c.sort_order, 1);

    // Move group_c and card_1 out to root Canvas
    let root_c = service
        .move_group(MoveGroupInput {
            group_id: group_c.id.clone(),
            target_parent_group_id: None,
            target_index: None,
            pos_x: Some(500.0),
            pos_y: Some(250.0),
        })
        .unwrap();
    assert_eq!(root_c.parent_group_id, None);
    assert_eq!(root_c.pos_x, 500.0);
    assert_eq!(root_c.pos_y, 250.0);

    let root_card_1 = service
        .move_card(MoveCardInput {
            card_id: card_1.id.clone(),
            target_group_id: None,
            target_index: None,
            pos_x: Some(620.0),
            pos_y: Some(310.0),
        })
        .unwrap();
    assert_eq!(root_card_1.group_id, None);
    assert_eq!(root_card_1.pos_x, 620.0);
    assert_eq!(root_card_1.pos_y, 310.0);
}

#[test]
fn delete_group_promotes_direct_children_atomically_for_nested_and_top_level() {
    let tmp = TempDir::new().unwrap();
    let service = VaultService::open(tmp.path().join("TripVault")).unwrap();
    let trip = service
        .create_trip(CreateTripInput {
            title: "Siquijor".into(),
            start_date: None,
            day_count: None,
            currency: None,
            budget_minor: None,
            default_travel_mode: None,
            distance_unit: None,
        })
        .unwrap();

    let root = service
        .create_group(CreateGroupInput {
            trip_id: trip.id.clone(),
            parent_group_id: None,
            title: "Siquijor".into(),
            color: Some("sky".into()),
            pos_x: 100.0,
            pos_y: 150.0,
            wrap_width: None,
        })
        .unwrap();
    let sub = service
        .create_group(CreateGroupInput {
            trip_id: trip.id.clone(),
            parent_group_id: Some(root.id.clone()),
            title: "Stay".into(),
            color: Some("mint".into()),
            pos_x: 0.0,
            pos_y: 0.0,
            wrap_width: None,
        })
        .unwrap();
    let grandchild = service
        .create_group(CreateGroupInput {
            trip_id: trip.id.clone(),
            parent_group_id: Some(sub.id.clone()),
            title: "Resorts".into(),
            color: Some("lavender".into()),
            pos_x: 0.0,
            pos_y: 0.0,
            wrap_width: None,
        })
        .unwrap();

    let card_1 = service
        .create_card(CreateCardInput {
            trip_id: trip.id.clone(),
            title: Some("Ferry".into()),
            notes: None,
            source_url: None,
            pos_x: 0.0,
            pos_y: 0.0,
            category_id: None,
            price_min_minor: None,
            price_max_minor: None,
            location: None,
        })
        .unwrap();
    let card_2 = service
        .create_card(CreateCardInput {
            trip_id: trip.id.clone(),
            title: Some("Coco Grove".into()),
            notes: None,
            source_url: None,
            pos_x: 0.0,
            pos_y: 0.0,
            category_id: None,
            price_min_minor: None,
            price_max_minor: None,
            location: None,
        })
        .unwrap();

    service
        .move_card(MoveCardInput {
            card_id: card_1.id.clone(),
            target_group_id: Some(root.id.clone()),
            target_index: None,
            pos_x: None,
            pos_y: None,
        })
        .unwrap();
    service
        .move_card(MoveCardInput {
            card_id: card_2.id.clone(),
            target_group_id: Some(sub.id.clone()),
            target_index: None,
            pos_x: None,
            pos_y: None,
        })
        .unwrap();

    // Delete nested group `sub`: grandchild + card_2 should be promoted to `root`
    service.delete_group(&sub.id).expect("delete nested group should succeed");

    let groups_after_sub = service.list_groups(&trip.id).unwrap();
    assert_eq!(groups_after_sub.len(), 2);
    assert!(groups_after_sub.iter().all(|g| g.id != sub.id));
    let promoted_grandchild = groups_after_sub
        .iter()
        .find(|g| g.id == grandchild.id)
        .unwrap();
    assert_eq!(
        promoted_grandchild.parent_group_id.as_deref(),
        Some(root.id.as_str())
    );

    let cards_after_sub = service.list_cards(&trip.id).unwrap();
    assert_eq!(cards_after_sub.len(), 2);
    let promoted_card_2 = cards_after_sub.iter().find(|c| c.id == card_2.id).unwrap();
    assert_eq!(promoted_card_2.group_id.as_deref(), Some(root.id.as_str()));
    assert!(promoted_grandchild.sort_order < promoted_card_2.sort_order);

    // Delete top-level group `root`: grandchild, card_2, card_1 promoted to root Canvas with non-overlapping positions
    service.delete_group(&root.id).expect("delete top-level group should succeed");

    let groups_after_root = service.list_groups(&trip.id).unwrap();
    assert_eq!(groups_after_root.len(), 1);
    let root_grandchild = &groups_after_root[0];
    assert_eq!(root_grandchild.id, grandchild.id);
    assert_eq!(root_grandchild.parent_group_id, None);

    let cards_after_root = service.list_cards(&trip.id).unwrap();
    assert_eq!(cards_after_root.len(), 2);
    for c in &cards_after_root {
        assert_eq!(c.group_id, None);
    }

    // Verify all 3 promoted items have distinct non-overlapping positions near (100, 150)
    let positions: Vec<(i64, i64)> = std::iter::once((root_grandchild.pos_x as i64, root_grandchild.pos_y as i64))
        .chain(cards_after_root.iter().map(|c| (c.pos_x as i64, c.pos_y as i64)))
        .collect();
    let unique: std::collections::HashSet<_> = positions.iter().copied().collect();
    assert_eq!(unique.len(), 3);
}

#[test]
fn create_linked_entry_supports_multi_slot_live_card_updates_and_per_entry_notes() {
    let tmp = TempDir::new().unwrap();
    let service = VaultService::open(tmp.path().join("TripVault")).unwrap();

    let trip = service
        .create_trip(CreateTripInput {
            title: "Siquijor".into(),
            start_date: Some("2026-06-12".into()),
            day_count: Some(3),
            currency: None,
            budget_minor: None,
            default_travel_mode: None,
            distance_unit: None,
        })
        .unwrap();
    let other_trip = service
        .create_trip(CreateTripInput {
            title: "Bohol".into(),
            start_date: None,
            day_count: Some(1),
            currency: None,
            budget_minor: None,
            default_travel_mode: None,
            distance_unit: None,
        })
        .unwrap();

    let days = service.get_trip_schedule_days(&trip.id).unwrap();
    let day1_all_day = days[0].sections[0].id.clone();
    let day2_custom = service.create_section(&days[1].id, "Afternoon").unwrap();
    let day3_all_day = days[2].sections[0].id.clone();

    let card = service
        .create_card(CreateCardInput {
            trip_id: trip.id.clone(),
            title: Some("Coco Grove Resort".into()),
            notes: Some("Beachfront cottages".into()),
            source_url: Some("https://cocogrove.ph".into()),
            pos_x: 50.0,
            pos_y: 60.0,
            category_id: None,
            price_min_minor: None,
            price_max_minor: None,
            location: None,
        })
        .unwrap();

    let e1 = service
        .create_linked_entry(CreateLinkedEntryInput {
            section_id: day1_all_day.clone(),
            card_id: card.id.clone(),
            notes: Some("Check-in 2pm".into()),
            price_min_minor: None,
            price_max_minor: None,
            travel_mode_override: None,
        })
        .expect("link on day 1 should succeed");
    let e2 = service
        .create_linked_entry(CreateLinkedEntryInput {
            section_id: day2_custom.id.clone(),
            card_id: card.id.clone(),
            notes: None,
            price_min_minor: None,
            price_max_minor: None,
            travel_mode_override: None,
        })
        .expect("link on day 2 should succeed");
    let e3 = service
        .create_linked_entry(CreateLinkedEntryInput {
            section_id: day3_all_day.clone(),
            card_id: card.id.clone(),
            notes: Some("Check-out 11am".into()),
            price_min_minor: None,
            price_max_minor: None,
            travel_mode_override: None,
        })
        .expect("link on day 3 should succeed");

    assert_eq!(e1.card_id.as_deref(), Some(card.id.as_str()));
    assert_eq!(e1.notes.as_deref(), Some("Check-in 2pm"));
    assert_eq!(
        e1.linked_card.as_ref().and_then(|c| c.title.as_deref()),
        Some("Coco Grove Resort")
    );

    let other_days = service.get_trip_schedule_days(&other_trip.id).unwrap();
    let cross_trip = service.create_linked_entry(CreateLinkedEntryInput {
        section_id: other_days[0].sections[0].id.clone(),
        card_id: card.id.clone(),
        notes: None,
        price_min_minor: None,
        price_max_minor: None,
        travel_mode_override: None,
    });
    assert!(matches!(cross_trip, Err(VaultError::Validation(_))));

    service
        .update_card(UpdateCardInput {
            id: card.id.clone(),
            title: Some("Coco Grove Beach Resort".into()),
            notes: Some("Updated beachfront".into()),
            source_url: Some("https://www.cocogrove.ph".into()),
            category_id: None,
            price_min_minor: None,
            price_max_minor: None,
            location: None,
        })
        .unwrap();

    service
        .update_schedule_entry(UpdateScheduleEntryInput {
            id: e2.id.clone(),
            title: None,
            notes: Some("Pool day".into()),
            price_min_minor: None,
            price_max_minor: None,
            category_id: None,
            location: None,
            travel_mode_override: None,
        })
        .unwrap();

    let updated_days = service.get_trip_schedule_days(&trip.id).unwrap();
    let d1_entry = &updated_days[0].sections[0].entries[0];
    let d2_entry = &updated_days[1].sections[1].entries[0];
    let d3_entry = &updated_days[2].sections[0].entries[0];

    assert_eq!(d1_entry.id, e1.id);
    assert_eq!(d3_entry.id, e3.id);
    for entry in [d1_entry, d2_entry, d3_entry] {
        let linked = entry.linked_card.as_ref().expect("linked_card should be present");
        assert_eq!(linked.title.as_deref(), Some("Coco Grove Beach Resort"));
        assert_eq!(linked.notes.as_deref(), Some("Updated beachfront"));
        assert_eq!(linked.source_url.as_deref(), Some("https://www.cocogrove.ph"));
    }
    assert_eq!(d1_entry.notes.as_deref(), Some("Check-in 2pm"));
    assert_eq!(d2_entry.notes.as_deref(), Some("Pool day"));
    assert_eq!(d3_entry.notes.as_deref(), Some("Check-out 11am"));
}

#[test]
fn delete_card_requires_mode_when_linked_and_supports_delete_or_detach_entries() {
    let tmp = TempDir::new().unwrap();
    let service = VaultService::open(tmp.path().join("TripVault")).unwrap();

    let trip = service
        .create_trip(CreateTripInput {
            title: "Siquijor".into(),
            start_date: None,
            day_count: Some(2),
            currency: None,
            budget_minor: None,
            default_travel_mode: None,
            distance_unit: None,
        })
        .unwrap();
    let days = service.get_trip_schedule_days(&trip.id).unwrap();
    let day1_all_day = days[0].sections[0].id.clone();
    let day2_all_day = days[1].sections[0].id.clone();

    let card_a = service
        .create_card(CreateCardInput {
            trip_id: trip.id.clone(),
            title: Some("Siquijor Ferry".into()),
            notes: Some("OceanJet".into()),
            source_url: None,
            pos_x: 10.0,
            pos_y: 20.0,
            category_id: None,
            price_min_minor: None,
            price_max_minor: None,
            location: None,
        })
        .unwrap();
    let card_b = service
        .create_card(CreateCardInput {
            trip_id: trip.id.clone(),
            title: Some("Paliton Beach".into()),
            notes: Some("Sunset spot".into()),
            source_url: Some("https://maps.example.com/paliton".into()),
            pos_x: 30.0,
            pos_y: 40.0,
            category_id: None,
            price_min_minor: None,
            price_max_minor: None,
            location: None,
        })
        .unwrap();

    service
        .create_linked_entry(CreateLinkedEntryInput {
            section_id: day1_all_day.clone(),
            card_id: card_a.id.clone(),
            notes: Some("Check-in 8am".into()),
            price_min_minor: None,
            price_max_minor: None,
            travel_mode_override: None,
        })
        .unwrap();
    service
        .create_linked_entry(CreateLinkedEntryInput {
            section_id: day2_all_day.clone(),
            card_id: card_a.id.clone(),
            notes: None,
            price_min_minor: None,
            price_max_minor: None,
            travel_mode_override: None,
        })
        .unwrap();
    service
        .create_linked_entry(CreateLinkedEntryInput {
            section_id: day1_all_day.clone(),
            card_id: card_b.id.clone(),
            notes: Some("Bring towel".into()),
            price_min_minor: None,
            price_max_minor: None,
            travel_mode_override: None,
        })
        .unwrap();

    let missing_mode = service.delete_card(&card_a.id, None);
    assert!(matches!(missing_mode, Err(VaultError::Validation(_))));

    service
        .delete_card(&card_a.id, Some(DeleteCardMode::DeleteEntries))
        .expect("delete_entries should succeed");

    let days_after_delete = service.get_trip_schedule_days(&trip.id).unwrap();
    assert_eq!(days_after_delete[0].sections[0].entries.len(), 1);
    assert!(days_after_delete[1].sections[0].entries.is_empty());

    service
        .delete_card(&card_b.id, Some(DeleteCardMode::DetachEntries))
        .expect("detach_entries should succeed");

    assert!(service.list_cards(&trip.id).unwrap().is_empty());
    let days_after_detach = service.get_trip_schedule_days(&trip.id).unwrap();
    assert_eq!(days_after_detach[0].sections[0].entries.len(), 1);
    let detached = &days_after_detach[0].sections[0].entries[0];
    assert_eq!(detached.card_id, None);
    assert_eq!(detached.linked_card, None);
    assert_eq!(detached.title.as_deref(), Some("Paliton Beach"));
    assert_eq!(
        detached.notes.as_deref(),
        Some("Sunset spot\n\nBring towel")
    );
}

#[test]
fn open_configures_busy_timeout_so_brief_write_contention_waits_and_succeeds() {
    let tmp = TempDir::new().unwrap();
    let vault_root = tmp.path().join("TripVault");
    let service = VaultService::open(vault_root.clone()).unwrap();

    let db_path = vault_root.join("trip_planner.db");
    let blocker = Connection::open(&db_path).unwrap();
    blocker.execute_batch("BEGIN IMMEDIATE;").unwrap();

    let release_handle = std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(120));
        blocker.execute_batch("COMMIT;").unwrap();
    });

    let created = service
        .create_trip(CreateTripInput {
            title: "Waited For Lock".into(),
            start_date: None,
            day_count: Some(1),
            currency: None,
            budget_minor: None,
            default_travel_mode: None,
            distance_unit: None,
        })
        .expect("create_trip should wait out brief SQLite lock contention");

    release_handle.join().unwrap();
    assert_eq!(created.title, "Waited For Lock");
}

#[test]
fn open_applies_each_migration_in_a_transaction_and_rolls_back_on_failure() {
    let tmp = TempDir::new().unwrap();
    let vault_root = tmp.path().join("TripVault");
    fs::create_dir_all(vault_root.join("assets")).unwrap();
    let db_path = vault_root.join("trip_planner.db");

    // Pre-populate a Vault at migration version 3 and inject a failure when
    // recording version 4 so migration 4 fails mid-way after running its DDL.
    {
        let conn = Connection::open(&db_path).unwrap();
        conn.execute_batch(
            "CREATE TABLE _migrations (
                version INTEGER PRIMARY KEY,
                applied_at TEXT NOT NULL
            );",
        )
        .unwrap();
        conn.execute_batch(include_str!("../../migrations/0001_initial.sql"))
            .unwrap();
        conn.execute_batch(include_str!("../../migrations/0002_schedule_entries.sql"))
            .unwrap();
        conn.execute_batch(include_str!("../../migrations/0002_cards_and_camera.sql"))
            .unwrap();
        for version in 1..=3 {
            conn.execute(
                "INSERT INTO _migrations (version, applied_at) VALUES (?1, datetime('now'))",
                params![version],
            )
            .unwrap();
        }
        conn.execute_batch(
            "CREATE TRIGGER fail_migration_4
             BEFORE INSERT ON _migrations
             WHEN NEW.version = 4
             BEGIN
                 SELECT RAISE(ABORT, 'simulated migration 4 failure');
             END;",
        )
        .unwrap();
    }

    let err = VaultService::open(vault_root.clone())
        .err()
        .expect("open should fail when migration 4 fails");
    assert!(matches!(err, VaultError::Db(_)));

    // Because migration 4 must execute atomically, its `groups` table must
    // not be left behind after the rollback.
    {
        let conn = Connection::open(&db_path).unwrap();
        let groups_table_exists: bool = conn
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = 'groups')",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert!(
            !groups_table_exists,
            "failed migration 4 should roll back its DDL instead of leaving half-applied tables"
        );
        conn.execute_batch("DROP TRIGGER fail_migration_4;").unwrap();
    }

    // Once the failure cause is removed, opening the Vault should cleanly
    // apply migration 4 and support Groups.
    let service = VaultService::open(vault_root).expect("retry open should succeed");
    let trip = service
        .create_trip(CreateTripInput {
            title: "Recovered".into(),
            start_date: None,
            day_count: Some(1),
            currency: None,
            budget_minor: None,
            default_travel_mode: None,
            distance_unit: None,
        })
        .unwrap();
    let group = service
        .create_group(CreateGroupInput {
            trip_id: trip.id,
            parent_group_id: None,
            title: "Stay".into(),
            color: None,
            pos_x: 0.0,
            pos_y: 0.0,
            wrap_width: None,
        })
        .unwrap();
    assert_eq!(group.title, "Stay");
}

#[test]
fn card_creation_and_position_updates_reject_non_finite_coordinates() {
    let tmp = TempDir::new().unwrap();
    let service = VaultService::open(tmp.path().join("TripVault")).unwrap();
    let trip = service
        .create_trip(CreateTripInput {
            title: "Coordinate Safety".into(),
            start_date: None,
            day_count: Some(1),
            currency: None,
            budget_minor: None,
            default_travel_mode: None,
            distance_unit: None,
        })
        .unwrap();

    let valid_card = service
        .create_card(CreateCardInput {
            trip_id: trip.id.clone(),
            title: Some("Valid Card".into()),
            notes: None,
            source_url: None,
            pos_x: 120.0,
            pos_y: 240.0,
            category_id: None,
            price_min_minor: None,
            price_max_minor: None,
            location: None,
        })
        .unwrap();

    let sample_image_path = tmp.path().join("sample.png");
    let png_bytes = vec![0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 1, 2, 3, 4];
    fs::write(&sample_image_path, &png_bytes).unwrap();

    let bad_coords = [
        (f64::NAN, 10.0),
        (10.0, f64::NAN),
        (f64::INFINITY, 10.0),
        (10.0, f64::NEG_INFINITY),
    ];

    for (pos_x, pos_y) in bad_coords {
        assert!(
            matches!(
                service.create_card(CreateCardInput {
                    trip_id: trip.id.clone(),
                    title: Some("Bad".into()),
                    notes: None,
                    source_url: None,
                    pos_x,
                    pos_y,
                    category_id: None,
                    price_min_minor: None,
                    price_max_minor: None,
                    location: None,
                }),
                Err(VaultError::Validation(_))
            ),
            "create_card should reject ({pos_x:?}, {pos_y:?})"
        );

        assert!(
            matches!(
                service.update_card_position(UpdateCardPositionInput {
                    id: valid_card.id.clone(),
                    pos_x,
                    pos_y,
                }),
                Err(VaultError::Validation(_))
            ),
            "update_card_position should reject ({pos_x:?}, {pos_y:?})"
        );

        assert!(
            matches!(
                service.create_card_from_image_bytes(CreateCardFromImageBytesInput {
                    trip_id: trip.id.clone(),
                    bytes: png_bytes.clone(),
                    extension: "png".into(),
                    pos_x,
                    pos_y,
                    title: Some("Bad Image".into()),
                }),
                Err(VaultError::Validation(_))
            ),
            "create_card_from_image_bytes should reject ({pos_x:?}, {pos_y:?})"
        );

        assert!(
            matches!(
                service.create_card_from_image_file(CreateCardFromImageFileInput {
                    trip_id: trip.id.clone(),
                    file_path: sample_image_path.to_string_lossy().into_owned(),
                    pos_x,
                    pos_y,
                }),
                Err(VaultError::Validation(_))
            ),
            "create_card_from_image_file should reject ({pos_x:?}, {pos_y:?})"
        );
    }

    // Existing Card position remains unchanged and no extra Cards or asset files were created
    let cards = service.list_cards(&trip.id).unwrap();
    assert_eq!(cards.len(), 1);
    assert_eq!(cards[0].id, valid_card.id);
    assert_eq!(cards[0].pos_x, 120.0);
    assert_eq!(cards[0].pos_y, 240.0);

    let asset_files: Vec<_> = fs::read_dir(service.trip_assets_dir(&trip.id))
        .unwrap()
        .collect();
    assert!(asset_files.is_empty());
}

#[test]
fn delete_card_detach_entries_resolves_card_display_title_fallbacks() {
    let tmp = TempDir::new().unwrap();
    let vault_root = tmp.path().join("TripVault");
    let service = VaultService::open(vault_root.clone()).unwrap();

    let trip = service
        .create_trip(CreateTripInput {
            title: "Title Fallbacks".into(),
            start_date: None,
            day_count: Some(1),
            currency: None,
            budget_minor: None,
            default_travel_mode: None,
            distance_unit: None,
        })
        .unwrap();
    let days = service.get_trip_schedule_days(&trip.id).unwrap();
    let all_day_id = days[0].sections[0].id.clone();

    // 1. Titled Card
    let titled = service
        .create_card(CreateCardInput {
            trip_id: trip.id.clone(),
            title: Some("  Paliton Beach  ".into()),
            notes: None,
            source_url: Some("https://example.com/paliton".into()),
            pos_x: 0.0,
            pos_y: 0.0,
            category_id: None,
            price_min_minor: None,
            price_max_minor: None,
            location: None,
        })
        .unwrap();

    // 2. URL-only Card
    let url_only = service
        .create_card(CreateCardInput {
            trip_id: trip.id.clone(),
            title: None,
            notes: None,
            source_url: Some("https://maps.example.com/cambugahay".into()),
            pos_x: 10.0,
            pos_y: 0.0,
            category_id: None,
            price_min_minor: None,
            price_max_minor: None,
            location: None,
        })
        .unwrap();

    // 3. Whitespace-titled Card with non-blank source_url (stored untrimmed in SQLite)
    let whitespace_with_url = service
        .create_card(CreateCardInput {
            trip_id: trip.id.clone(),
            title: Some("Placeholder".into()),
            notes: None,
            source_url: Some("https://example.com/ferry".into()),
            pos_x: 20.0,
            pos_y: 0.0,
            category_id: None,
            price_min_minor: None,
            price_max_minor: None,
            location: None,
        })
        .unwrap();

    // 4. Whitespace-titled Card with whitespace-only source_url (stored untrimmed in SQLite)
    let whitespace_only = service
        .create_card(CreateCardInput {
            trip_id: trip.id.clone(),
            title: Some("Placeholder 2".into()),
            notes: None,
            source_url: Some("https://example.com/blank".into()),
            pos_x: 30.0,
            pos_y: 0.0,
            category_id: None,
            price_min_minor: None,
            price_max_minor: None,
            location: None,
        })
        .unwrap();

    {
        let conn = Connection::open(vault_root.join("trip_planner.db")).unwrap();
        conn.execute(
            "UPDATE cards SET title = '   \t  ', source_url = '  https://example.com/ferry  ' WHERE id = ?1",
            params![whitespace_with_url.id],
        )
        .unwrap();
        conn.execute(
            "UPDATE cards SET title = '   ', source_url = '  \n  ' WHERE id = ?1",
            params![whitespace_only.id],
        )
        .unwrap();
    }

    // 5. Photo-only Card (no title, no source_url)
    let photo_only = service
        .create_card_from_image_bytes(CreateCardFromImageBytesInput {
            trip_id: trip.id.clone(),
            bytes: vec![0x89, 0x50, 0x4E, 0x47, 1, 2, 3, 4],
            extension: "png".into(),
            pos_x: 40.0,
            pos_y: 0.0,
            title: None,
        })
        .unwrap();

    let cases = [
        (&titled.id, "Paliton Beach"),
        (&url_only.id, "https://maps.example.com/cambugahay"),
        (&whitespace_with_url.id, "https://example.com/ferry"),
        (&whitespace_only.id, "Untitled Card"),
        (&photo_only.id, "Untitled Card"),
    ];

    let mut entry_ids = Vec::new();
    for (card_id, _) in &cases {
        let entry = service
            .create_linked_entry(CreateLinkedEntryInput {
                section_id: all_day_id.clone(),
                card_id: (*card_id).clone(),
                notes: None,
                price_min_minor: None,
                price_max_minor: None,
                travel_mode_override: None,
            })
            .unwrap();
        entry_ids.push(entry.id);
    }

    for (card_id, _) in &cases {
        service
            .delete_card(card_id, Some(DeleteCardMode::DetachEntries))
            .unwrap();
    }

    let days_after = service.get_trip_schedule_days(&trip.id).unwrap();
    let entries = &days_after[0].sections[0].entries;
    assert_eq!(entries.len(), cases.len());

    for (entry_id, (_, expected_title)) in entry_ids.iter().zip(cases.iter()) {
        let detached = entries.iter().find(|e| &e.id == entry_id).unwrap();
        assert_eq!(detached.card_id, None);
        assert_eq!(detached.linked_card, None);
        assert_eq!(detached.title.as_deref(), Some(*expected_title));
    }
}

#[test]
fn move_card_and_move_group_enforce_identical_reparenting_validation_and_ordering_rules() {
    let tmp = TempDir::new().unwrap();
    let service = VaultService::open(tmp.path().join("TripVault")).unwrap();

    let trip_a = service
        .create_trip(CreateTripInput {
            title: "Siquijor".into(),
            start_date: None,
            day_count: Some(1),
            currency: None,
            budget_minor: None,
            default_travel_mode: None,
            distance_unit: None,
        })
        .unwrap();
    let trip_b = service
        .create_trip(CreateTripInput {
            title: "Bohol".into(),
            start_date: None,
            day_count: Some(1),
            currency: None,
            budget_minor: None,
            default_travel_mode: None,
            distance_unit: None,
        })
        .unwrap();

    let foreign_group = service
        .create_group(CreateGroupInput {
            trip_id: trip_b.id.clone(),
            parent_group_id: None,
            title: "Foreign".into(),
            color: None,
            pos_x: 0.0,
            pos_y: 0.0,
            wrap_width: None,
        })
        .unwrap();

    let src_group = service
        .create_group(CreateGroupInput {
            trip_id: trip_a.id.clone(),
            parent_group_id: None,
            title: "Source".into(),
            color: None,
            pos_x: 10.0,
            pos_y: 20.0,
            wrap_width: None,
        })
        .unwrap();
    let dst_group = service
        .create_group(CreateGroupInput {
            trip_id: trip_a.id.clone(),
            parent_group_id: None,
            title: "Destination".into(),
            color: None,
            pos_x: 300.0,
            pos_y: 20.0,
            wrap_width: None,
        })
        .unwrap();

    let sub_group = service
        .create_group(CreateGroupInput {
            trip_id: trip_a.id.clone(),
            parent_group_id: Some(src_group.id.clone()),
            title: "Sub".into(),
            color: None,
            pos_x: 15.0,
            pos_y: 25.0,
            wrap_width: None,
        })
        .unwrap();
    let leaf_group = service
        .create_group(CreateGroupInput {
            trip_id: trip_a.id.clone(),
            parent_group_id: Some(sub_group.id.clone()),
            title: "Leaf".into(),
            color: None,
            pos_x: 20.0,
            pos_y: 30.0,
            wrap_width: None,
        })
        .unwrap();

    let card_1 = service
        .create_card(CreateCardInput {
            trip_id: trip_a.id.clone(),
            title: Some("Card 1".into()),
            notes: None,
            source_url: None,
            pos_x: 40.0,
            pos_y: 50.0,
            category_id: None,
            price_min_minor: None,
            price_max_minor: None,
            location: None,
        })
        .unwrap();
    let card_2 = service
        .create_card(CreateCardInput {
            trip_id: trip_a.id.clone(),
            title: Some("Card 2".into()),
            notes: None,
            source_url: None,
            pos_x: 60.0,
            pos_y: 70.0,
            category_id: None,
            price_min_minor: None,
            price_max_minor: None,
            location: None,
        })
        .unwrap();
    let dst_card = service
        .create_card(CreateCardInput {
            trip_id: trip_a.id.clone(),
            title: Some("Dst Card".into()),
            notes: None,
            source_url: None,
            pos_x: 80.0,
            pos_y: 90.0,
            category_id: None,
            price_min_minor: None,
            price_max_minor: None,
            location: None,
        })
        .unwrap();

    // Seed src_group with [sub_group (0), card_1 (1), card_2 (2)] and dst_group with [dst_card (0)]
    service
        .move_card(MoveCardInput {
            card_id: card_1.id.clone(),
            target_group_id: Some(src_group.id.clone()),
            target_index: None,
            pos_x: None,
            pos_y: None,
        })
        .unwrap();
    service
        .move_card(MoveCardInput {
            card_id: card_2.id.clone(),
            target_group_id: Some(src_group.id.clone()),
            target_index: None,
            pos_x: None,
            pos_y: None,
        })
        .unwrap();
    service
        .move_card(MoveCardInput {
            card_id: dst_card.id.clone(),
            target_group_id: Some(dst_group.id.clone()),
            target_index: None,
            pos_x: None,
            pos_y: None,
        })
        .unwrap();

    // 1. Non-finite coordinates rejected identically for both move_card and move_group
    for (bad_x, bad_y) in [
        (Some(f64::NAN), None),
        (None, Some(f64::INFINITY)),
        (Some(f64::NEG_INFINITY), Some(0.0)),
    ] {
        assert!(matches!(
            service.move_card(MoveCardInput {
                card_id: card_1.id.clone(),
                target_group_id: None,
                target_index: None,
                pos_x: bad_x,
                pos_y: bad_y,
            }),
            Err(VaultError::Validation(_))
        ));
        assert!(matches!(
            service.move_group(MoveGroupInput {
                group_id: sub_group.id.clone(),
                target_parent_group_id: None,
                target_index: None,
                pos_x: bad_x,
                pos_y: bad_y,
            }),
            Err(VaultError::Validation(_))
        ));
    }

    // 2. Missing target Group returns NotFound for both
    assert!(matches!(
        service.move_card(MoveCardInput {
            card_id: card_1.id.clone(),
            target_group_id: Some("missing-group".into()),
            target_index: None,
            pos_x: None,
            pos_y: None,
        }),
        Err(VaultError::NotFound(_))
    ));
    assert!(matches!(
        service.move_group(MoveGroupInput {
            group_id: sub_group.id.clone(),
            target_parent_group_id: Some("missing-group".into()),
            target_index: None,
            pos_x: None,
            pos_y: None,
        }),
        Err(VaultError::NotFound(_))
    ));

    // 3. Cross-Trip target Group returns Validation for both
    assert!(matches!(
        service.move_card(MoveCardInput {
            card_id: card_1.id.clone(),
            target_group_id: Some(foreign_group.id.clone()),
            target_index: None,
            pos_x: None,
            pos_y: None,
        }),
        Err(VaultError::Validation(_))
    ));
    assert!(matches!(
        service.move_group(MoveGroupInput {
            group_id: sub_group.id.clone(),
            target_parent_group_id: Some(foreign_group.id.clone()),
            target_index: None,
            pos_x: None,
            pos_y: None,
        }),
        Err(VaultError::Validation(_))
    ));

    // 4. Cycle rejection for move_group leaves src_group & descendants intact
    for bad_target in [&src_group.id, &sub_group.id, &leaf_group.id] {
        assert!(matches!(
            service.move_group(MoveGroupInput {
                group_id: src_group.id.clone(),
                target_parent_group_id: Some(bad_target.clone()),
                target_index: Some(0),
                pos_x: None,
                pos_y: None,
            }),
            Err(VaultError::Validation(_))
        ));
    }
    let groups_after_cycle = service.list_groups(&trip_a.id).unwrap();
    let src_after_cycle = groups_after_cycle.iter().find(|g| g.id == src_group.id).unwrap();
    assert_eq!(src_after_cycle.parent_group_id, None);
    assert_eq!(src_after_cycle.pos_x, 10.0);
    assert_eq!(src_after_cycle.pos_y, 20.0);

    // 5. Move sub_group from src_group -> dst_group at clamped out-of-bounds index (99 => index 1)
    let moved_sub = service
        .move_group(MoveGroupInput {
            group_id: sub_group.id.clone(),
            target_parent_group_id: Some(dst_group.id.clone()),
            target_index: Some(99),
            pos_x: None,
            pos_y: None,
        })
        .unwrap();
    assert_eq!(moved_sub.parent_group_id.as_deref(), Some(dst_group.id.as_str()));
    assert_eq!(moved_sub.sort_order, 1);

    // Source group siblings [card_1, card_2] should be reindexed to 0, 1
    let cards = service.list_cards(&trip_a.id).unwrap();
    assert_eq!(cards.iter().find(|c| c.id == card_1.id).unwrap().sort_order, 0);
    assert_eq!(cards.iter().find(|c| c.id == card_2.id).unwrap().sort_order, 1);

    // Move card_1 from src_group -> dst_group at index 1 (between dst_card and sub_group)
    let moved_card_1 = service
        .move_card(MoveCardInput {
            card_id: card_1.id.clone(),
            target_group_id: Some(dst_group.id.clone()),
            target_index: Some(1),
            pos_x: None,
            pos_y: None,
        })
        .unwrap();
    assert_eq!(moved_card_1.group_id.as_deref(), Some(dst_group.id.as_str()));
    assert_eq!(moved_card_1.sort_order, 1);

    // Verify src_group reindexed remaining card_2 -> 0, and dst_group mixed children are [dst_card (0), card_1 (1), sub_group (2)]
    let cards = service.list_cards(&trip_a.id).unwrap();
    let groups = service.list_groups(&trip_a.id).unwrap();
    assert_eq!(cards.iter().find(|c| c.id == card_2.id).unwrap().sort_order, 0);
    assert_eq!(cards.iter().find(|c| c.id == dst_card.id).unwrap().sort_order, 0);
    assert_eq!(cards.iter().find(|c| c.id == card_1.id).unwrap().sort_order, 1);
    assert_eq!(groups.iter().find(|g| g.id == sub_group.id).unwrap().sort_order, 2);

    // 6. Reorder sub_group within dst_group to index 0 => [sub_group (0), dst_card (1), card_1 (2)]
    let reordered_sub = service
        .move_group(MoveGroupInput {
            group_id: sub_group.id.clone(),
            target_parent_group_id: Some(dst_group.id.clone()),
            target_index: Some(0),
            pos_x: None,
            pos_y: None,
        })
        .unwrap();
    assert_eq!(reordered_sub.sort_order, 0);
    let cards = service.list_cards(&trip_a.id).unwrap();
    assert_eq!(cards.iter().find(|c| c.id == dst_card.id).unwrap().sort_order, 1);
    assert_eq!(cards.iter().find(|c| c.id == card_1.id).unwrap().sort_order, 2);

    // 7. Extract sub_group (with explicit coords) and dst_card (with omitted coords -> preserve existing) to root Canvas
    let extracted_sub = service
        .move_group(MoveGroupInput {
            group_id: sub_group.id.clone(),
            target_parent_group_id: None,
            target_index: None,
            pos_x: Some(410.0),
            pos_y: Some(220.0),
        })
        .unwrap();
    assert_eq!(extracted_sub.parent_group_id, None);
    assert_eq!(extracted_sub.sort_order, 0);
    assert_eq!(extracted_sub.pos_x, 410.0);
    assert_eq!(extracted_sub.pos_y, 220.0);

    // Remaining dst_group children [dst_card, card_1] reindexed to 0, 1
    let cards = service.list_cards(&trip_a.id).unwrap();
    assert_eq!(cards.iter().find(|c| c.id == dst_card.id).unwrap().sort_order, 0);
    assert_eq!(cards.iter().find(|c| c.id == card_1.id).unwrap().sort_order, 1);

    let extracted_dst_card = service
        .move_card(MoveCardInput {
            card_id: dst_card.id.clone(),
            target_group_id: None,
            target_index: None,
            pos_x: None,
            pos_y: None,
        })
        .unwrap();
    assert_eq!(extracted_dst_card.group_id, None);
    assert_eq!(extracted_dst_card.sort_order, 0);
    assert_eq!(extracted_dst_card.pos_x, 80.0);
    assert_eq!(extracted_dst_card.pos_y, 90.0);

    // Remaining dst_group child card_1 reindexed to 0
    let cards = service.list_cards(&trip_a.id).unwrap();
    assert_eq!(cards.iter().find(|c| c.id == card_1.id).unwrap().sort_order, 0);
}

#[test]
fn get_trip_schedule_days_uses_constant_query_count_regardless_of_days_and_sections() {
    let tmp = TempDir::new().unwrap();
    let service = VaultService::open(tmp.path().join("TripVault")).unwrap();

    // Small Trip: 1 day, 1 section (All-Day), 1 standalone + 1 linked entry
    let small_trip = service
        .create_trip(CreateTripInput {
            title: "Small Trip".into(),
            start_date: None,
            day_count: Some(1),
            currency: None,
            budget_minor: None,
            default_travel_mode: None,
            distance_unit: None,
        })
        .unwrap();
    let small_card = service
        .create_card(CreateCardInput {
            trip_id: small_trip.id.clone(),
            title: Some("Cafe".into()),
            notes: None,
            source_url: None,
            pos_x: 0.0,
            pos_y: 0.0,
            category_id: None,
            price_min_minor: None,
            price_max_minor: None,
            location: None,
        })
        .unwrap();
    let small_all_day = service.get_trip_schedule_days(&small_trip.id).unwrap()[0].sections[0]
        .id
        .clone();
    service
        .create_standalone_entry(CreateStandaloneEntryInput {
            section_id: small_all_day.clone(),
            title: "Flight".into(),
            notes: None,
            price_min_minor: None,
            price_max_minor: None,
            category_id: None,
            location: None,
            travel_mode_override: None,
        })
        .unwrap();
    service
        .create_linked_entry(CreateLinkedEntryInput {
            section_id: small_all_day,
            card_id: small_card.id,
            notes: Some("Morning coffee".into()),
            price_min_minor: None,
            price_max_minor: None,
            travel_mode_override: None,
        })
        .unwrap();

    // Large Trip: 5 days, 3 sections per day (15 sections total), multiple entries
    let large_trip = service
        .create_trip(CreateTripInput {
            title: "Large Trip".into(),
            start_date: None,
            day_count: Some(5),
            currency: None,
            budget_minor: None,
            default_travel_mode: None,
            distance_unit: None,
        })
        .unwrap();
    let shared_card = service
        .create_card(CreateCardInput {
            trip_id: large_trip.id.clone(),
            title: Some("Base Hotel".into()),
            notes: Some("Check-in".into()),
            source_url: None,
            pos_x: 10.0,
            pos_y: 20.0,
            category_id: None,
            price_min_minor: None,
            price_max_minor: None,
            location: None,
        })
        .unwrap();
    let large_days_initial = service.get_trip_schedule_days(&large_trip.id).unwrap();
    for (day_idx, day) in large_days_initial.iter().enumerate() {
        let morning = service.create_section(&day.id, "Morning").unwrap();
        let evening = service.create_section(&day.id, "Evening").unwrap();
        service
            .create_linked_entry(CreateLinkedEntryInput {
                section_id: day.sections[0].id.clone(),
                card_id: shared_card.id.clone(),
                notes: Some(format!("Day {} stay", day_idx + 1)),
                price_min_minor: None,
                price_max_minor: None,
                travel_mode_override: None,
            })
            .unwrap();
        service
            .create_standalone_entry(CreateStandaloneEntryInput {
                section_id: morning.id,
                title: format!("Day {} walk", day_idx + 1),
                notes: None,
                price_min_minor: None,
                price_max_minor: None,
                category_id: None,
                location: None,
                travel_mode_override: None,
            })
            .unwrap();
        service
            .create_linked_entry(CreateLinkedEntryInput {
                section_id: evening.id,
                card_id: shared_card.id.clone(),
                notes: None,
                price_min_minor: None,
                price_max_minor: None,
                travel_mode_override: None,
            })
            .unwrap();
    }

    let (small_queries, small_days) =
        service.count_sql_statements(|| service.get_trip_schedule_days(&small_trip.id).unwrap());
    let (large_queries, large_days) =
        service.count_sql_statements(|| service.get_trip_schedule_days(&large_trip.id).unwrap());

    assert_eq!(small_days.len(), 1);
    assert_eq!(small_days[0].sections[0].entries.len(), 2);
    assert_eq!(
        small_days[0].sections[0].entries[1]
            .linked_card
            .as_ref()
            .and_then(|c| c.title.as_deref()),
        Some("Cafe")
    );

    assert_eq!(large_days.len(), 5);
    for (day_idx, day) in large_days.iter().enumerate() {
        assert_eq!(day.sort_order, day_idx as i64);
        assert_eq!(day.sections.len(), 3);
        assert_eq!(day.sections[0].name, "All-Day");
        assert_eq!(day.sections[1].name, "Morning");
        assert_eq!(day.sections[2].name, "Evening");
        assert_eq!(day.sections[0].entries.len(), 1);
        assert_eq!(
            day.sections[0].entries[0]
                .linked_card
                .as_ref()
                .and_then(|c| c.title.as_deref()),
            Some("Base Hotel")
        );
        assert_eq!(
            day.sections[1].entries[0].title.as_deref(),
            Some(format!("Day {} walk", day_idx + 1).as_str())
        );
        assert_eq!(
            day.sections[2].entries[0]
                .linked_card
                .as_ref()
                .and_then(|c| c.title.as_deref()),
            Some("Base Hotel")
        );
    }

    assert_eq!(
        large_queries, small_queries,
        "get_trip_schedule_days query count should stay O(1) as days/sections grow (small={small_queries}, large={large_queries})"
    );
}

#[test]
fn get_trip_snapshot_uses_constant_query_count_and_preserves_not_found_error() {
    let tmp = TempDir::new().unwrap();
    let service = VaultService::open(tmp.path().join("TripVault")).unwrap();

    let missing = service.get_trip_snapshot("missing-trip");
    assert!(
        matches!(&missing, Err(VaultError::NotFound(msg)) if msg == "Trip missing-trip not found"),
        "expected exact Trip not found error, got {missing:?}"
    );

    // Small Trip: 1 day, 1 section, 1 card, 1 group, 1 linked entry
    let small_trip = service
        .create_trip(CreateTripInput {
            title: "Small Snapshot Trip".into(),
            start_date: Some("2026-06-01".into()),
            day_count: Some(1),
            currency: None,
            budget_minor: None,
            default_travel_mode: None,
            distance_unit: None,
        })
        .unwrap();
    let small_group = service
        .create_group(CreateGroupInput {
            trip_id: small_trip.id.clone(),
            parent_group_id: None,
            title: "Stay".into(),
            color: None,
            pos_x: 0.0,
            pos_y: 0.0,
            wrap_width: None,
        })
        .unwrap();
    let small_card = service
        .create_card(CreateCardInput {
            trip_id: small_trip.id.clone(),
            title: Some("Resort".into()),
            notes: Some("Ocean view".into()),
            source_url: Some("https://example.com/resort".into()),
            pos_x: 12.0,
            pos_y: 24.0,
            category_id: None,
            price_min_minor: None,
            price_max_minor: None,
            location: None,
        })
        .unwrap();
    let small_all_day = service.get_trip_schedule_days(&small_trip.id).unwrap()[0].sections[0]
        .id
        .clone();
    service
        .create_linked_entry(CreateLinkedEntryInput {
            section_id: small_all_day,
            card_id: small_card.id.clone(),
            notes: Some("Check-in".into()),
            price_min_minor: None,
            price_max_minor: None,
            travel_mode_override: None,
        })
        .unwrap();

    // Large Trip: 5 days, 3 sections/day, multiple groups, reused card across all 5 days
    let large_trip = service
        .create_trip(CreateTripInput {
            title: "Large Snapshot Trip".into(),
            start_date: Some("2026-07-01".into()),
            day_count: Some(5),
            currency: None,
            budget_minor: None,
            default_travel_mode: None,
            distance_unit: None,
        })
        .unwrap();
    for idx in 0..3 {
        service
            .create_group(CreateGroupInput {
                trip_id: large_trip.id.clone(),
                parent_group_id: None,
                title: format!("Group {idx}"),
                color: None,
                pos_x: idx as f64 * 100.0,
                pos_y: 0.0,
                wrap_width: None,
            })
            .unwrap();
    }
    let reused_card = service
        .create_card(CreateCardInput {
            trip_id: large_trip.id.clone(),
            title: Some("Boutique Hotel".into()),
            notes: Some("Shared across days".into()),
            source_url: None,
            pos_x: 50.0,
            pos_y: 60.0,
            category_id: None,
            price_min_minor: None,
            price_max_minor: None,
            location: None,
        })
        .unwrap();
    let large_days = service.get_trip_schedule_days(&large_trip.id).unwrap();
    for (day_idx, day) in large_days.iter().enumerate() {
        let morning = service.create_section(&day.id, "Morning").unwrap();
        let night = service.create_section(&day.id, "Night").unwrap();
        service
            .create_linked_entry(CreateLinkedEntryInput {
                section_id: day.sections[0].id.clone(),
                card_id: reused_card.id.clone(),
                notes: Some(format!("Stay night {}", day_idx + 1)),
                price_min_minor: None,
                price_max_minor: None,
                travel_mode_override: None,
            })
            .unwrap();
        service
            .create_standalone_entry(CreateStandaloneEntryInput {
                section_id: morning.id,
                title: format!("Breakfast {}", day_idx + 1),
                notes: None,
                price_min_minor: None,
                price_max_minor: None,
                category_id: None,
                location: None,
                travel_mode_override: None,
            })
            .unwrap();
        service
            .create_linked_entry(CreateLinkedEntryInput {
                section_id: night.id,
                card_id: reused_card.id.clone(),
                notes: None,
                price_min_minor: None,
                price_max_minor: None,
                travel_mode_override: None,
            })
            .unwrap();
    }

    let (small_queries, small_snapshot) =
        service.count_sql_statements(|| service.get_trip_snapshot(&small_trip.id).unwrap());
    let (large_queries, large_snapshot) =
        service.count_sql_statements(|| service.get_trip_snapshot(&large_trip.id).unwrap());

    assert_eq!(small_snapshot.groups, vec![small_group]);
    assert_eq!(small_snapshot.cards, vec![small_card.clone()]);
    assert_eq!(
        small_snapshot.schedule_days[0].sections[0].entries[0].linked_card,
        Some(small_card)
    );

    assert_eq!(large_snapshot.groups.len(), 3);
    assert_eq!(large_snapshot.cards, vec![reused_card.clone()]);
    assert_eq!(large_snapshot.schedule_days.len(), 5);
    for day in &large_snapshot.schedule_days {
        assert_eq!(day.sections.len(), 3);
        assert_eq!(day.sections[0].entries[0].linked_card, Some(reused_card.clone()));
        assert_eq!(day.sections[1].entries[0].linked_card, None);
        assert_eq!(day.sections[2].entries[0].linked_card, Some(reused_card.clone()));
    }

    assert_eq!(
        large_queries, small_queries,
        "get_trip_snapshot query count should stay O(1) as days/sections grow (small={small_queries}, large={large_queries})"
    );
}

#[test]
fn full_trip_snapshot_keeps_trip_metadata_canvas_and_schedule_consistent_during_concurrent_write() {
    let tmp = TempDir::new().unwrap();
    let vault_root = tmp.path().join("TripVault");
    let reader = VaultService::open(vault_root.clone()).unwrap();
    let writer = VaultService::open(vault_root).unwrap();

    let trip = reader
        .create_trip(CreateTripInput {
            title: "Original Trip Title".into(),
            start_date: Some("2026-08-01".into()),
            day_count: Some(1),
            currency: None,
            budget_minor: None,
            default_travel_mode: None,
            distance_unit: None,
        })
        .unwrap();
    let card = reader
        .create_card(CreateCardInput {
            trip_id: trip.id.clone(),
            title: Some("Old Card Title".into()),
            notes: None,
            source_url: None,
            pos_x: 10.0,
            pos_y: 20.0,
            category_id: None,
            price_min_minor: None,
            price_max_minor: None,
            location: None,
        })
        .unwrap();
    let section_id = reader.get_trip_schedule_days(&trip.id).unwrap()[0].sections[0]
        .id
        .clone();
    reader
        .create_linked_entry(CreateLinkedEntryInput {
            section_id,
            card_id: card.id.clone(),
            notes: None,
            price_min_minor: None,
            price_max_minor: None,
            travel_mode_override: None,
        })
        .unwrap();

    let full_snapshot = reader
        .load_full_trip_snapshot_after_canvas_read(&trip.id, || {
            writer
                .update_trip(UpdateTripInput {
                    id: trip.id.clone(),
                    title: "Updated Trip Title".into(),
                    start_date: Some("2026-09-15".into()),
                    day_count: None,
                    trim_mode: None,
                    currency: None,
                    budget_minor: None,
                    default_travel_mode: None,
                    distance_unit: None,
                })
                .unwrap();
            writer
                .update_card(UpdateCardInput {
                    id: card.id.clone(),
                    title: Some("New Card Title".into()),
                    notes: None,
                    source_url: None,
                    category_id: None,
                    price_min_minor: None,
                    price_max_minor: None,
                    location: None,
                })
                .unwrap();
        })
        .unwrap();

    assert_eq!(full_snapshot.trip.title, "Original Trip Title");
    assert_eq!(full_snapshot.trip.start_date.as_deref(), Some("2026-08-01"));
    assert_eq!(full_snapshot.trip.day_count, 1);
    assert_eq!(full_snapshot.cards[0].title.as_deref(), Some("Old Card Title"));
    assert_eq!(
        full_snapshot.schedule_days[0].sections[0].entries[0]
            .linked_card
            .as_ref()
            .and_then(|linked| linked.title.as_deref()),
        Some("Old Card Title")
    );

    // Concurrent writer's committed state is visible to subsequent reads
    let latest = writer.list_trips().unwrap();
    assert_eq!(latest[0].title, "Updated Trip Title");
    assert_eq!(
        writer.list_cards(&trip.id).unwrap()[0].title.as_deref(),
        Some("New Card Title")
    );
}

#[test]
fn update_trip_trimmed_day_rescue_avoids_per_day_query_loops_and_preserves_order() {
    let tmp = TempDir::new().unwrap();
    let service = VaultService::open(tmp.path().join("TripVault")).unwrap();

    // Trip A: trim 1 day with 1 rescued entry
    let trip_a = service
        .create_trip(CreateTripInput {
            title: "Trim One".into(),
            start_date: None,
            day_count: Some(2),
            currency: None,
            budget_minor: None,
            default_travel_mode: None,
            distance_unit: None,
        })
        .unwrap();
    let days_a = service.get_trip_schedule_days(&trip_a.id).unwrap();
    service
        .create_standalone_entry(CreateStandaloneEntryInput {
            section_id: days_a[1].sections[0].id.clone(),
            title: "Rescued A".into(),
            notes: None,
            price_min_minor: None,
            price_max_minor: None,
            category_id: None,
            location: None,
            travel_mode_override: None,
        })
        .unwrap();

    let (one_trimmed_queries, _) = service.count_sql_statements(|| {
        service
            .update_trip(UpdateTripInput {
                id: trip_a.id.clone(),
                title: "Trim One".into(),
                start_date: None,
                day_count: Some(1),
                trim_mode: Some(TrimDaysMode::MoveToLastDayAllDay),
                currency: None,
                budget_minor: None,
                default_travel_mode: None,
                distance_unit: None,
            })
            .unwrap()
    });

    // Trip B: trim 5 days with 1 rescued entry (on day 5)
    let trip_b = service
        .create_trip(CreateTripInput {
            title: "Trim Five".into(),
            start_date: None,
            day_count: Some(6),
            currency: None,
            budget_minor: None,
            default_travel_mode: None,
            distance_unit: None,
        })
        .unwrap();
    let days_b = service.get_trip_schedule_days(&trip_b.id).unwrap();
    service
        .create_standalone_entry(CreateStandaloneEntryInput {
            section_id: days_b[4].sections[0].id.clone(),
            title: "Rescued B".into(),
            notes: None,
            price_min_minor: None,
            price_max_minor: None,
            category_id: None,
            location: None,
            travel_mode_override: None,
        })
        .unwrap();

    let (many_trimmed_queries, _) = service.count_sql_statements(|| {
        service
            .update_trip(UpdateTripInput {
                id: trip_b.id.clone(),
                title: "Trim Five".into(),
                start_date: None,
                day_count: Some(1),
                trim_mode: Some(TrimDaysMode::MoveToLastDayAllDay),
                currency: None,
                budget_minor: None,
                default_travel_mode: None,
                distance_unit: None,
            })
            .unwrap()
    });

    assert_eq!(
        many_trimmed_queries, one_trimmed_queries,
        "trimmed-day rescue should not issue per-day SELECT loops (1-day={one_trimmed_queries}, 5-days={many_trimmed_queries})"
    );

    // Trip C: verify rescue ordering across multiple trimmed days and custom sections
    let trip_c = service
        .create_trip(CreateTripInput {
            title: "Rescue Order".into(),
            start_date: None,
            day_count: Some(4),
            currency: None,
            budget_minor: None,
            default_travel_mode: None,
            distance_unit: None,
        })
        .unwrap();
    let days_c = service.get_trip_schedule_days(&trip_c.id).unwrap();
    service
        .create_standalone_entry(CreateStandaloneEntryInput {
            section_id: days_c[0].sections[0].id.clone(),
            title: "Day 1 Existing".into(),
            notes: None,
            price_min_minor: None,
            price_max_minor: None,
            category_id: None,
            location: None,
            travel_mode_override: None,
        })
        .unwrap();
    let day2_morning = service.create_section(&days_c[1].id, "Morning").unwrap();
    service
        .create_standalone_entry(CreateStandaloneEntryInput {
            section_id: days_c[1].sections[0].id.clone(),
            title: "Day 2 All-Day".into(),
            notes: None,
            price_min_minor: None,
            price_max_minor: None,
            category_id: None,
            location: None,
            travel_mode_override: None,
        })
        .unwrap();
    service
        .create_standalone_entry(CreateStandaloneEntryInput {
            section_id: day2_morning.id,
            title: "Day 2 Morning".into(),
            notes: None,
            price_min_minor: None,
            price_max_minor: None,
            category_id: None,
            location: None,
            travel_mode_override: None,
        })
        .unwrap();
    service
        .create_standalone_entry(CreateStandaloneEntryInput {
            section_id: days_c[2].sections[0].id.clone(),
            title: "Day 3 All-Day".into(),
            notes: None,
            price_min_minor: None,
            price_max_minor: None,
            category_id: None,
            location: None,
            travel_mode_override: None,
        })
        .unwrap();
    let day4_evening = service.create_section(&days_c[3].id, "Evening").unwrap();
    service
        .create_standalone_entry(CreateStandaloneEntryInput {
            section_id: day4_evening.id,
            title: "Day 4 Evening".into(),
            notes: None,
            price_min_minor: None,
            price_max_minor: None,
            category_id: None,
            location: None,
            travel_mode_override: None,
        })
        .unwrap();

    service
        .update_trip(UpdateTripInput {
            id: trip_c.id.clone(),
            title: "Rescue Order".into(),
            start_date: None,
            day_count: Some(1),
            trim_mode: Some(TrimDaysMode::MoveToLastDayAllDay),
            currency: None,
            budget_minor: None,
            default_travel_mode: None,
            distance_unit: None,
        })
        .unwrap();

    let remaining = service.get_trip_schedule_days(&trip_c.id).unwrap();
    assert_eq!(remaining.len(), 1);
    let titles: Vec<&str> = remaining[0].sections[0]
        .entries
        .iter()
        .map(|e| e.title.as_deref().unwrap())
        .collect();
    assert_eq!(
        titles,
        vec![
            "Day 1 Existing",
            "Day 2 All-Day",
            "Day 2 Morning",
            "Day 3 All-Day",
            "Day 4 Evening",
        ]
    );
    let orders: Vec<i64> = remaining[0].sections[0]
        .entries
        .iter()
        .map(|e| e.sort_order)
        .collect();
    assert_eq!(orders, vec![0, 1, 2, 3, 4]);
}

#[test]
fn delete_card_rollback_preserves_card_and_image_file_on_disk() {
    let tmp = TempDir::new().unwrap();
    let vault_root = tmp.path().join("TripVault");
    let service = VaultService::open(vault_root.clone()).unwrap();

    let trip = service
        .create_trip(CreateTripInput {
            title: "Rollback Trip".into(),
            start_date: None,
            day_count: Some(1),
            currency: None,
            budget_minor: None,
            default_travel_mode: None,
            distance_unit: None,
        })
        .unwrap();
    let image_bytes = vec![137, 80, 78, 71, 13, 10, 26, 10, 1, 2, 3, 4];
    let card = service
        .create_card_from_image_bytes(CreateCardFromImageBytesInput {
            trip_id: trip.id.clone(),
            bytes: image_bytes.clone(),
            extension: "png".into(),
            pos_x: 10.0,
            pos_y: 20.0,
            title: Some("Saved Photo".into()),
        })
        .unwrap();
    let rel_path = card.image_path.clone().expect("card should have image_path");
    let full_path = vault_root.join(&rel_path);
    assert!(full_path.exists());

    // Force SQLite to fail at COMMIT (after `DELETE FROM cards` has executed)
    // using a deferred foreign-key reference to the card.
    {
        let conn = Connection::open(vault_root.join("trip_planner.db")).unwrap();
        conn.execute_batch(
            "PRAGMA foreign_keys = ON;
             CREATE TABLE test_card_commit_guard (
                 card_id TEXT NOT NULL REFERENCES cards(id) DEFERRABLE INITIALLY DEFERRED
             );",
        )
        .unwrap();
        conn.execute(
            "INSERT INTO test_card_commit_guard (card_id) VALUES (?1)",
            params![card.id],
        )
        .unwrap();
    }

    let err = service
        .delete_card(&card.id, None)
        .expect_err("delete_card should fail when deferred FK fails at commit");
    assert!(matches!(err, VaultError::Db(_)));

    let cards = service.list_cards(&trip.id).unwrap();
    assert_eq!(cards.len(), 1);
    assert_eq!(cards[0].id, card.id);
    assert_eq!(cards[0].image_path.as_deref(), Some(rel_path.as_str()));
    assert!(
        full_path.exists(),
        "image file must remain on disk when delete_card rolls back at commit"
    );
    assert_eq!(fs::read(&full_path).unwrap(), image_bytes);
}

#[test]
fn delete_card_preserves_shared_image_and_ignores_missing_or_obstructed_asset() {
    let tmp = TempDir::new().unwrap();
    let vault_root = tmp.path().join("TripVault");
    let service = VaultService::open(vault_root.clone()).unwrap();

    let trip = service
        .create_trip(CreateTripInput {
            title: "Shared And Best Effort".into(),
            start_date: None,
            day_count: Some(1),
            currency: None,
            budget_minor: None,
            default_travel_mode: None,
            distance_unit: None,
        })
        .unwrap();

    // 1) Shared image protection: two cards referencing the same asset path.
    let shared_card_a = service
        .create_card_from_image_bytes(CreateCardFromImageBytesInput {
            trip_id: trip.id.clone(),
            bytes: vec![1, 2, 3, 4],
            extension: "png".into(),
            pos_x: 0.0,
            pos_y: 0.0,
            title: Some("Shared A".into()),
        })
        .unwrap();
    let shared_rel_path = shared_card_a.image_path.clone().unwrap();
    let shared_full_path = vault_root.join(&shared_rel_path);

    let shared_card_b = service
        .create_card(CreateCardInput {
            trip_id: trip.id.clone(),
            title: Some("Shared B".into()),
            notes: None,
            source_url: None,
            pos_x: 10.0,
            pos_y: 10.0,
            category_id: None,
            price_min_minor: None,
            price_max_minor: None,
            location: None,
        })
        .unwrap();
    {
        let conn = Connection::open(vault_root.join("trip_planner.db")).unwrap();
        conn.execute(
            "UPDATE cards SET image_path = ?1 WHERE id = ?2",
            params![shared_rel_path, shared_card_b.id],
        )
        .unwrap();
    }

    service.delete_card(&shared_card_a.id, None).unwrap();
    assert!(
        shared_full_path.exists(),
        "shared image file must not be deleted while another card still references it"
    );

    service.delete_card(&shared_card_b.id, None).unwrap();
    assert!(
        !shared_full_path.exists(),
        "image file should be deleted once the final referencing card is deleted"
    );

    // 2) Missing asset file on disk: delete_card still succeeds.
    let missing_asset_card = service
        .create_card_from_image_bytes(CreateCardFromImageBytesInput {
            trip_id: trip.id.clone(),
            bytes: vec![5, 6, 7],
            extension: "jpg".into(),
            pos_x: 20.0,
            pos_y: 20.0,
            title: Some("Missing File".into()),
        })
        .unwrap();
    let missing_path = vault_root.join(missing_asset_card.image_path.as_deref().unwrap());
    fs::remove_file(&missing_path).unwrap();
    service
        .delete_card(&missing_asset_card.id, None)
        .expect("delete_card should succeed when asset file is already missing");

    // 3) Obstructed asset path (replaced by a non-empty directory so remove_file fails):
    //    delete_card still succeeds once SQLite commits.
    let obstructed_card = service
        .create_card_from_image_bytes(CreateCardFromImageBytesInput {
            trip_id: trip.id.clone(),
            bytes: vec![8, 9, 10],
            extension: "png".into(),
            pos_x: 30.0,
            pos_y: 30.0,
            title: Some("Obstructed File".into()),
        })
        .unwrap();
    let obstructed_path = vault_root.join(obstructed_card.image_path.as_deref().unwrap());
    fs::remove_file(&obstructed_path).unwrap();
    fs::create_dir_all(obstructed_path.join("nested")).unwrap();
    fs::write(obstructed_path.join("nested/keep.txt"), b"busy").unwrap();

    service
        .delete_card(&obstructed_card.id, None)
        .expect("delete_card should succeed even if post-commit file removal fails");
    assert!(service.list_cards(&trip.id).unwrap().is_empty());
}

#[test]
fn attach_image_writes_before_tx_cleans_up_new_on_rollback_and_removes_old_post_commit_best_effort()
{
    let tmp = TempDir::new().unwrap();
    let vault_root = tmp.path().join("TripVault");
    let service = VaultService::open(vault_root.clone()).unwrap();

    let trip = service
        .create_trip(CreateTripInput {
            title: "Replace Image Trip".into(),
            start_date: None,
            day_count: Some(1),
            currency: None,
            budget_minor: None,
            default_travel_mode: None,
            distance_unit: None,
        })
        .unwrap();
    let old_bytes = vec![10, 20, 30, 40];
    let card = service
        .create_card_from_image_bytes(CreateCardFromImageBytesInput {
            trip_id: trip.id.clone(),
            bytes: old_bytes.clone(),
            extension: "png".into(),
            pos_x: 0.0,
            pos_y: 0.0,
            title: Some("Hero".into()),
        })
        .unwrap();
    let old_rel_path = card.image_path.clone().unwrap();
    let old_full_path = vault_root.join(&old_rel_path);
    assert!(old_full_path.exists());

    // 1) Force SQLite commit failure after UPDATE cards SET image_path = ...
    {
        let conn = Connection::open(vault_root.join("trip_planner.db")).unwrap();
        conn.execute_batch(
            "PRAGMA foreign_keys = ON;
             CREATE TABLE test_commit_fail_guard (
                 bad_trip_id TEXT NOT NULL REFERENCES trips(id) DEFERRABLE INITIALLY DEFERRED
             );
             CREATE TRIGGER test_fail_card_image_commit
             AFTER UPDATE OF image_path ON cards
             BEGIN
                 INSERT INTO test_commit_fail_guard (bad_trip_id) VALUES ('nonexistent-trip');
             END;",
        )
        .unwrap();
    }

    let err = service
        .attach_image_bytes_to_card(AttachImageBytesInput {
            card_id: card.id.clone(),
            bytes: vec![99, 98, 97],
            extension: "jpg".into(),
        })
        .expect_err("attach_image_bytes_to_card should fail when commit rolls back");
    assert!(matches!(err, VaultError::Db(_)));

    let cards_after_rollback = service.list_cards(&trip.id).unwrap();
    assert_eq!(
        cards_after_rollback[0].image_path.as_deref(),
        Some(old_rel_path.as_str())
    );
    assert!(
        old_full_path.exists(),
        "previous image file must remain on disk when replacement rolls back at commit"
    );
    assert_eq!(fs::read(&old_full_path).unwrap(), old_bytes);

    let asset_entries: Vec<_> = fs::read_dir(service.trip_assets_dir(&trip.id))
        .unwrap()
        .collect::<Result<Vec<_>, _>>()
        .unwrap();
    assert_eq!(
        asset_entries.len(),
        1,
        "newly written replacement file must be cleaned up when transaction rolls back"
    );

    // Remove failure trigger.
    {
        let conn = Connection::open(vault_root.join("trip_planner.db")).unwrap();
        conn.execute_batch(
            "DROP TRIGGER test_fail_card_image_commit;
             DROP TABLE test_commit_fail_guard;",
        )
        .unwrap();
    }

    // 2) Shared old image protection via attach_image_file_to_card.
    let second_card = service
        .create_card(CreateCardInput {
            trip_id: trip.id.clone(),
            title: Some("Sharer".into()),
            notes: None,
            source_url: None,
            pos_x: 50.0,
            pos_y: 50.0,
            category_id: None,
            price_min_minor: None,
            price_max_minor: None,
            location: None,
        })
        .unwrap();
    {
        let conn = Connection::open(vault_root.join("trip_planner.db")).unwrap();
        conn.execute(
            "UPDATE cards SET image_path = ?1 WHERE id = ?2",
            params![old_rel_path, second_card.id],
        )
        .unwrap();
    }

    let source_img = tmp.path().join("replacement.webp");
    let replacement_webp = {
        let img = image::RgbImage::from_pixel(4, 4, image::Rgb([80, 120, 220]));
        let mut buf = std::io::Cursor::new(Vec::new());
        img.write_to(&mut buf, image::ImageFormat::WebP).unwrap();
        buf.into_inner()
    };
    fs::write(&source_img, &replacement_webp).unwrap();
    let replaced_first = service
        .attach_image_file_to_card(AttachImageFileInput {
            card_id: card.id.clone(),
            file_path: source_img.to_string_lossy().to_string(),
        })
        .unwrap();
    assert_ne!(
        replaced_first.image_path.as_deref(),
        Some(old_rel_path.as_str())
    );
    assert!(
        old_full_path.exists(),
        "shared old image must remain on disk when another card still references it"
    );

    // 3) Best-effort post-commit cleanup when old image path is obstructed by a non-empty dir.
    fs::remove_file(&old_full_path).unwrap();
    fs::create_dir_all(old_full_path.join("blocker")).unwrap();
    fs::write(old_full_path.join("blocker/lock.txt"), b"x").unwrap();

    let replaced_second = service
        .attach_image_bytes_to_card(AttachImageBytesInput {
            card_id: second_card.id.clone(),
            bytes: vec![1, 3, 5, 7],
            extension: "png".into(),
        })
        .expect("attach_image_bytes_to_card should succeed even when old asset removal fails");
    let new_second_path = replaced_second.image_path.as_deref().unwrap();
    assert_ne!(new_second_path, old_rel_path.as_str());
    assert!(vault_root.join(new_second_path).exists());
}

#[test]
fn delete_trip_succeeds_when_asset_dir_is_missing_or_obstructed() {
    let tmp = TempDir::new().unwrap();
    let vault_root = tmp.path().join("TripVault");
    let service = VaultService::open(vault_root).unwrap();

    // 1) Missing trip asset directory.
    let trip_missing = service
        .create_trip(CreateTripInput {
            title: "Missing Assets".into(),
            start_date: None,
            day_count: Some(1),
            currency: None,
            budget_minor: None,
            default_travel_mode: None,
            distance_unit: None,
        })
        .unwrap();
    let missing_dir = service.trip_assets_dir(&trip_missing.id);
    fs::remove_dir_all(&missing_dir).unwrap();
    assert!(!missing_dir.exists());

    service
        .delete_trip(&trip_missing.id)
        .expect("delete_trip should succeed when assets dir is already missing");
    assert!(service.list_trips().unwrap().is_empty());

    // 2) Obstructed trip asset directory (replaced by a regular file so remove_dir_all fails).
    let trip_obstructed = service
        .create_trip(CreateTripInput {
            title: "Obstructed Assets".into(),
            start_date: None,
            day_count: Some(1),
            currency: None,
            budget_minor: None,
            default_travel_mode: None,
            distance_unit: None,
        })
        .unwrap();
    let obstructed_dir = service.trip_assets_dir(&trip_obstructed.id);
    fs::remove_dir_all(&obstructed_dir).unwrap();
    fs::write(&obstructed_dir, b"not a directory").unwrap();

    service
        .delete_trip(&trip_obstructed.id)
        .expect("delete_trip should succeed even when post-commit dir removal fails");
    assert!(service.list_trips().unwrap().is_empty());
}

#[test]
fn create_trip_prepares_asset_dir_before_commit_and_cleans_up_on_rollback() {
    let tmp = TempDir::new().unwrap();
    let vault_root = tmp.path().join("TripVault");
    let service = VaultService::open(vault_root.clone()).unwrap();
    let assets_root = vault_root.join("assets");

    // 1) Filesystem failure when preparing the trip asset directory must fail
    //    before SQLite commits any trip row.
    fs::remove_dir_all(&assets_root).unwrap();
    fs::write(&assets_root, b"obstructed assets root").unwrap();

    let io_err = service
        .create_trip(CreateTripInput {
            title: "Blocked By FS".into(),
            start_date: None,
            day_count: Some(2),
            currency: None,
            budget_minor: None,
            default_travel_mode: None,
            distance_unit: None,
        })
        .expect_err("create_trip should fail when asset directory cannot be created");
    assert!(matches!(io_err, VaultError::Io(_)));
    assert!(
        service.list_trips().unwrap().is_empty(),
        "failed asset dir creation must not leave a committed trip row in SQLite"
    );

    // Restore assets root.
    fs::remove_file(&assets_root).unwrap();
    fs::create_dir_all(&assets_root).unwrap();

    // 2) SQLite rollback must clean up the newly created empty trip asset directory.
    {
        let conn = Connection::open(vault_root.join("trip_planner.db")).unwrap();
        conn.execute_batch(
            "CREATE TRIGGER test_fail_trip_insert
             BEFORE INSERT ON trips
             BEGIN
                 SELECT RAISE(ABORT, 'simulated trip insert failure');
             END;",
        )
        .unwrap();
    }

    let db_err = service
        .create_trip(CreateTripInput {
            title: "Rolled Back Trip".into(),
            start_date: None,
            day_count: Some(2),
            currency: None,
            budget_minor: None,
            default_travel_mode: None,
            distance_unit: None,
        })
        .expect_err("create_trip should fail when SQLite rolls back");
    assert!(matches!(db_err, VaultError::Db(_)));
    assert!(service.list_trips().unwrap().is_empty());

    let leftover_dirs: Vec<_> = fs::read_dir(&assets_root)
        .unwrap()
        .collect::<Result<Vec<_>, _>>()
        .unwrap();
    assert!(
        leftover_dirs.is_empty(),
        "rolled-back create_trip must clean up its empty per-trip asset directory"
    );

    // 3) Once DB succeeds, the per-trip asset directory exists on return.
    {
        let conn = Connection::open(vault_root.join("trip_planner.db")).unwrap();
        conn.execute_batch("DROP TRIGGER test_fail_trip_insert;")
            .unwrap();
    }

    let trip = service
        .create_trip(CreateTripInput {
            title: "Healthy Trip".into(),
            start_date: None,
            day_count: Some(2),
            currency: None,
            budget_minor: None,
            default_travel_mode: None,
            distance_unit: None,
        })
        .unwrap();
    assert!(service.trip_assets_dir(&trip.id).is_dir());
}

#[test]
fn data_version_increments_on_external_wal_commits_and_ignores_same_connection_writes() {
    let tmp = TempDir::new().unwrap();
    let vault_root = tmp.path().join("TripVault");
    let desktop_vault = VaultService::open(vault_root.clone()).unwrap();
    let external_vault = VaultService::open(vault_root).unwrap();

    let v0 = desktop_vault.data_version().unwrap();
    assert_eq!(desktop_vault.data_version().unwrap(), v0);

    // Same-connection writes must not change PRAGMA data_version
    let trip = desktop_vault
        .create_trip(CreateTripInput {
            title: "Siquijor".into(),
            start_date: None,
            day_count: Some(2),
            currency: None,
            budget_minor: None,
            default_travel_mode: None,
            distance_unit: None,
        })
        .unwrap();
    desktop_vault
        .create_card(CreateCardInput {
            trip_id: trip.id.clone(),
            title: Some("Local Card".into()),
            notes: None,
            source_url: None,
            pos_x: 10.0,
            pos_y: 20.0,
            category_id: None,
            price_min_minor: None,
            price_max_minor: None,
            location: None,
        })
        .unwrap();
    assert_eq!(
        desktop_vault.data_version().unwrap(),
        v0,
        "same-connection writes should not bump data_version"
    );

    // External read-only query must not change PRAGMA data_version
    assert_eq!(external_vault.list_trips().unwrap().len(), 1);
    assert_eq!(
        desktop_vault.data_version().unwrap(),
        v0,
        "external read-only queries should not bump data_version"
    );

    // External connection write must increment PRAGMA data_version on desktop_vault
    external_vault
        .create_card(CreateCardInput {
            trip_id: trip.id.clone(),
            title: Some("MCP Card".into()),
            notes: None,
            source_url: None,
            pos_x: 300.0,
            pos_y: 80.0,
            category_id: None,
            price_min_minor: None,
            price_max_minor: None,
            location: None,
        })
        .unwrap();

    let v1 = desktop_vault.data_version().unwrap();
    assert!(
        v1 > v0,
        "external WAL commit must increment data_version (v0={v0}, v1={v1})"
    );
    assert_eq!(
        desktop_vault.data_version().unwrap(),
        v1,
        "repeated reads with no new external commits should stay stable"
    );

    // Local write after external commit still leaves data_version unchanged
    desktop_vault
        .update_trip_camera(UpdateTripCameraInput {
            trip_id: trip.id.clone(),
            camera_x: 50.0,
            camera_y: -30.0,
            camera_zoom: 1.25,
        })
        .unwrap();
    assert_eq!(desktop_vault.data_version().unwrap(), v1);

    // Second external commit bumps data_version again
    external_vault
        .create_group(CreateGroupInput {
            trip_id: trip.id,
            parent_group_id: None,
            title: "Food".into(),
            color: Some("mint".into()),
            pos_x: 80.0,
            pos_y: 80.0,
            wrap_width: None,
        })
        .unwrap();

    let v2 = desktop_vault.data_version().unwrap();
    assert!(
        v2 > v1,
        "subsequent external WAL commit must increment data_version again (v1={v1}, v2={v2})"
    );
}

#[test]
fn concurrent_wal_read_then_write_transactions_succeed_with_immediate_behavior() {
    let tmp = TempDir::new().unwrap();
    let vault_root = tmp.path().join("TripVault");

    // Simultaneously open & migrate a brand new vault from multiple threads
    let init_handles: Vec<_> = (0..4)
        .map(|_| {
            let root = vault_root.clone();
            std::thread::spawn(move || VaultService::open(root).expect("concurrent open/migrate"))
        })
        .collect();
    let services: Vec<VaultService> = init_handles
        .into_iter()
        .map(|h| h.join().unwrap())
        .collect();

    let trip = services[0]
        .create_trip(CreateTripInput {
            title: "Concurrent WAL".into(),
            start_date: None,
            day_count: Some(2),
            currency: None,
            budget_minor: None,
            default_travel_mode: None,
            distance_unit: None,
        })
        .unwrap();

    // Run heavy read-then-write operations concurrently across 4 independent VaultService connections.
    // With DEFERRED transactions this reliably failed with immediate SQLITE_BUSY; with IMMEDIATE
    // transactions + PRAGMA busy_timeout first, every write waits cleanly and succeeds.
    let barrier = std::sync::Arc::new(std::sync::Barrier::new(services.len()));
    let write_handles: Vec<_> = services
        .into_iter()
        .enumerate()
        .map(|(worker_idx, service)| {
            let trip_id = trip.id.clone();
            let barrier = std::sync::Arc::clone(&barrier);
            std::thread::spawn(move || {
                barrier.wait();
                for iter in 0..10 {
                    service
                        .create_cards_auto_placed(CreateCardsBatchInput {
                            trip_id: trip_id.clone(),
                            group_id: None,
                            cards: vec![BatchCardInput {
                                title: Some(format!("W{worker_idx}-{iter}")),
                                ..Default::default()
                            }],
                        })
                        .expect("concurrent read-then-write must not fail with SQLITE_BUSY");
                }
            })
        })
        .collect();

    for handle in write_handles {
        handle.join().unwrap();
    }

    let verifier = VaultService::open(vault_root).unwrap();
    assert_eq!(verifier.list_cards(&trip.id).unwrap().len(), 40);
}

#[test]
fn resolve_vault_asset_path_rejects_traversal_absolute_outside_assets_and_symlinks() {
    let tmp = TempDir::new().unwrap();
    let vault_root = tmp.path().join("TripVault");
    let service = VaultService::open(vault_root.clone()).unwrap();
    let trip = service
        .create_trip(CreateTripInput {
            title: "Asset Guard".into(),
            start_date: None,
            day_count: Some(1),
            currency: None,
            budget_minor: None,
            default_travel_mode: None,
            distance_unit: None,
        })
        .unwrap();
    let card = service
        .create_card(CreateCardInput {
            trip_id: trip.id.clone(),
            title: Some("Target".into()),
            notes: None,
            source_url: None,
            pos_x: 0.0,
            pos_y: 0.0,
            category_id: None,
            price_min_minor: None,
            price_max_minor: None,
            location: None,
        })
        .unwrap();

    let outside_secret = tmp.path().join("secret.txt");
    fs::write(&outside_secret, b"top-secret").unwrap();

    // Reject path traversal, absolute paths, and non-assets paths
    assert!(matches!(
        resolve_vault_asset_path(&vault_root, "../secret.txt"),
        Err(VaultError::Validation(_))
    ));
    assert!(matches!(
        resolve_vault_asset_path(&vault_root, "assets/../trip_planner.db"),
        Err(VaultError::Validation(_))
    ));
    assert!(matches!(
        resolve_vault_asset_path(&vault_root, "trip_planner.db"),
        Err(VaultError::Validation(_))
    ));
    assert!(matches!(
        resolve_vault_asset_path(&vault_root, outside_secret.to_str().unwrap()),
        Err(VaultError::Validation(_))
    ));

    // Tamper DB image_path with traversal and confirm read_card_image rejects it
    {
        let conn = Connection::open(vault_root.join("trip_planner.db")).unwrap();
        conn.execute(
            "UPDATE cards SET image_path = ?1 WHERE id = ?2",
            params!["../secret.txt", card.id],
        )
        .unwrap();
    }
    assert!(matches!(
        service.read_card_image(&card.id),
        Err(VaultError::Validation(_))
    ));

    // Deleting a card with a tampered traversal path must NOT delete outside_secret
    service.delete_card(&card.id, None).unwrap();
    assert!(
        outside_secret.exists(),
        "PostCommitEffects must never delete files outside vault_root/assets/"
    );

    #[cfg(unix)]
    {
        use std::os::unix::fs::symlink;
        let trip_assets = vault_root.join("assets").join(&trip.id);
        fs::create_dir_all(&trip_assets).unwrap();
        let link_path = trip_assets.join("evil.png");
        symlink(&outside_secret, &link_path).unwrap();
        assert!(matches!(
            resolve_vault_asset_path(&vault_root, &format!("assets/{}/evil.png", trip.id)),
            Err(VaultError::Validation(_))
        ));
    }
}

#[test]
fn read_validated_image_file_and_decode_limits_reject_non_images_oversized_and_bombs() {
    let tmp = TempDir::new().unwrap();

    // Non-image text disguised with .png extension
    let fake_png = tmp.path().join("fake.png");
    fs::write(&fake_png, b"<html>not an image</html>").unwrap();
    assert!(matches!(
        read_validated_image_file(&fake_png),
        Err(VaultError::Validation(_))
    ));

    // Directory masquerading with .png suffix
    let dir_png = tmp.path().join("folder.png");
    fs::create_dir_all(&dir_png).unwrap();
    assert!(matches!(
        read_validated_image_file(&dir_png),
        Err(VaultError::Validation(_))
    ));

    // Crafted PNG header claiming 20000x20000 (exceeds MAX_IMAGE_DIMENSION=16384)
    let mut bomb_png = Vec::new();
    bomb_png.extend_from_slice(b"\x89PNG\r\n\x1a\n");
    // IHDR chunk length = 13
    bomb_png.extend_from_slice(&13u32.to_be_bytes());
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(b"IHDR");
    ihdr.extend_from_slice(&20_000u32.to_be_bytes());
    ihdr.extend_from_slice(&20_000u32.to_be_bytes());
    ihdr.extend_from_slice(&[8, 2, 0, 0, 0]);
    bomb_png.extend_from_slice(&ihdr);
    bomb_png.extend_from_slice(&0u32.to_be_bytes());
    assert!(matches!(
        decode_image_with_limits(&bomb_png, Some(image::ImageFormat::Png)),
        Err(VaultError::Validation(_))
    ));
}

#[test]
fn patch_trip_updates_partial_fields_atomically_without_clobbering_omitted_fields() {
    let tmp = TempDir::new().unwrap();
    let service = VaultService::open(tmp.path().join("TripVault")).unwrap();
    let trip = service
        .create_trip(CreateTripInput {
            title: "Original".into(),
            start_date: Some("2026-08-10".into()),
            day_count: Some(3),
            currency: None,
            budget_minor: None,
            default_travel_mode: None,
            distance_unit: None,
        })
        .unwrap();

    // Patch only title -> preserves start_date and day_count
    let patched1 = service
        .patch_trip(PatchTripInput {
            id: trip.id.clone(),
            title: Some("Renamed".into()),
            start_date: None,
            day_count: None,
            trim_mode: None,
            currency: None,
            budget_minor: None,
            default_travel_mode: None,
            distance_unit: None,
        })
        .unwrap();
    assert_eq!(patched1.title, "Renamed");
    assert_eq!(patched1.start_date.as_deref(), Some("2026-08-10"));
    assert_eq!(patched1.day_count, 3);

    // Patch start_date to Some(None) -> clears start_date while preserving title
    let patched2 = service
        .patch_trip(PatchTripInput {
            id: trip.id.clone(),
            title: None,
            start_date: Some(None),
            day_count: Some(4),
            trim_mode: None,
            currency: None,
            budget_minor: None,
            default_travel_mode: None,
            distance_unit: None,
        })
        .unwrap();
    assert_eq!(patched2.title, "Renamed");
    assert_eq!(patched2.start_date, None);
    assert_eq!(patched2.day_count, 4);
}

#[test]
fn migration_0005_upgrades_v4_vault_seeding_default_categories_without_touching_existing_cards() {
    let tmp = TempDir::new().unwrap();
    let vault_root = tmp.path().join("TripVault");
    fs::create_dir_all(vault_root.join("assets")).unwrap();
    let db_path = vault_root.join("trip_planner.db");

    // Pre-populate a v4 Vault with two existing Trips, a Group, and two Cards.
    {
        let conn = Connection::open(&db_path).unwrap();
        conn.execute_batch("PRAGMA foreign_keys = ON;").unwrap();
        conn.execute_batch(
            "CREATE TABLE _migrations (
                version INTEGER PRIMARY KEY,
                applied_at TEXT NOT NULL
            );",
        )
        .unwrap();
        conn.execute_batch(include_str!("../../migrations/0001_initial.sql"))
            .unwrap();
        conn.execute_batch(include_str!("../../migrations/0002_schedule_entries.sql"))
            .unwrap();
        conn.execute_batch(include_str!("../../migrations/0002_cards_and_camera.sql"))
            .unwrap();
        conn.execute_batch(include_str!("../../migrations/0004_groups.sql"))
            .unwrap();
        for version in 1..=4 {
            conn.execute(
                "INSERT INTO _migrations (version, applied_at) VALUES (?1, datetime('now'))",
                params![version],
            )
            .unwrap();
        }

        let now = "2026-05-01T00:00:00Z";
        conn.execute(
            "INSERT INTO trips (id, title, start_date, camera_x, camera_y, camera_zoom, created_at, updated_at)
             VALUES ('trip-a', 'Kyoto', '2026-10-01', 12.0, 24.0, 1.0, ?1, ?1)",
            params![now],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO trips (id, title, start_date, camera_x, camera_y, camera_zoom, created_at, updated_at)
             VALUES ('trip-b', 'Osaka', NULL, 0.0, 0.0, 1.0, ?1, ?1)",
            params![now],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO groups (id, trip_id, parent_group_id, title, color, sort_order, pos_x, pos_y, wrap_width, created_at, updated_at)
             VALUES ('grp-1', 'trip-a', NULL, 'Gion', 'mint', 0, 100.0, 200.0, NULL, ?1, ?1)",
            params![now],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO cards (id, trip_id, group_id, sort_order, title, notes, source_url, image_path, image_fit, pos_x, pos_y, width, image_height, created_at, updated_at)
             VALUES ('card-root', 'trip-a', NULL, 0, 'Fushimi Inari', 'Go early', NULL, NULL, 'fill', 42.5, 88.0, 240.0, 160.0, ?1, ?1)",
            params![now],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO cards (id, trip_id, group_id, sort_order, title, notes, source_url, image_path, image_fit, pos_x, pos_y, width, image_height, created_at, updated_at)
             VALUES ('card-grouped', 'trip-a', 'grp-1', 0, 'Kikunoi', NULL, NULL, NULL, 'fill', 0.0, 0.0, 240.0, 160.0, ?1, ?1)",
            params![now],
        )
        .unwrap();
    }

    let service = VaultService::open(vault_root).expect("v4 -> v5 upgrade should succeed");

    for trip_id in ["trip-a", "trip-b"] {
        let snapshot = service.get_trip_snapshot(trip_id).unwrap();
        let names_and_colors: Vec<(&str, &str, i64)> = snapshot
            .categories
            .iter()
            .map(|c| (c.name.as_str(), c.color.as_str(), c.sort_order))
            .collect();
        assert_eq!(
            names_and_colors,
            vec![
                ("Places to Go", "sky", 0),
                ("Places to Eat", "peach", 1),
                ("Places to Stay", "lavender", 2),
            ]
        );
    }

    let kyoto = service.get_trip_snapshot("trip-a").unwrap();
    assert_eq!(kyoto.cards.len(), 2);
    let root_card = kyoto.cards.iter().find(|c| c.id == "card-root").unwrap();
    assert_eq!(root_card.category_id, None);
    assert_eq!(root_card.pos_x, 42.5);
    assert_eq!(root_card.pos_y, 88.0);
    assert_eq!(root_card.group_id, None);

    let grouped_card = kyoto.cards.iter().find(|c| c.id == "card-grouped").unwrap();
    assert_eq!(grouped_card.category_id, None);
    assert_eq!(grouped_card.group_id.as_deref(), Some("grp-1"));
}

#[test]
fn create_trip_seeds_default_categories_and_leaves_canvas_blank() {
    let tmp = TempDir::new().unwrap();
    let service = VaultService::open(tmp.path().join("TripVault")).unwrap();
    let trip = service
        .create_trip(CreateTripInput {
            title: "Lisbon".into(),
            start_date: None,
            day_count: Some(2),
            currency: None,
            budget_minor: None,
            default_travel_mode: None,
            distance_unit: None,
        })
        .unwrap();

    let snapshot = service.get_trip_snapshot(&trip.id).unwrap();
    assert!(snapshot.cards.is_empty());
    assert!(snapshot.groups.is_empty());
    let names_and_colors: Vec<(&str, &str, i64)> = snapshot
        .categories
        .iter()
        .map(|c| (c.name.as_str(), c.color.as_str(), c.sort_order))
        .collect();
    assert_eq!(
        names_and_colors,
        vec![
            ("Places to Go", "sky", 0),
            ("Places to Eat", "peach", 1),
            ("Places to Stay", "lavender", 2),
        ]
    );
}

#[test]
fn category_crud_validates_names_colors_and_per_trip_uniqueness() {
    let tmp = TempDir::new().unwrap();
    let service = VaultService::open(tmp.path().join("TripVault")).unwrap();
    let trip_a = service
        .create_trip(CreateTripInput {
            title: "Kyoto".into(),
            start_date: None,
            day_count: Some(2),
            currency: None,
            budget_minor: None,
            default_travel_mode: None,
            distance_unit: None,
        })
        .unwrap();
    let trip_b = service
        .create_trip(CreateTripInput {
            title: "Tokyo".into(),
            start_date: None,
            day_count: Some(2),
            currency: None,
            budget_minor: None,
            default_travel_mode: None,
            distance_unit: None,
        })
        .unwrap();

    let seeded = service.list_categories(&trip_a.id).unwrap();
    assert_eq!(seeded.len(), 3);

    // Create custom category with explicit color and trimmed name
    let transit = service
        .create_category(CreateCategoryInput {
            trip_id: trip_a.id.clone(),
            name: "  Transit  ".into(),
            color: Some("MINT".into()),
        })
        .unwrap();
    assert_eq!(transit.name, "Transit");
    assert_eq!(transit.color, "mint");
    assert_eq!(transit.sort_order, 3);

    // Default color when omitted is "sky"
    let gear = service
        .create_category(CreateCategoryInput {
            trip_id: trip_a.id.clone(),
            name: "Gear".into(),
            color: None,
        })
        .unwrap();
    assert_eq!(gear.color, "sky");
    assert_eq!(gear.sort_order, 4);

    // Reject empty name, invalid color, case-insensitive duplicate in same Trip, missing Trip
    assert!(matches!(
        service.create_category(CreateCategoryInput {
            trip_id: trip_a.id.clone(),
            name: "   ".into(),
            color: Some("rose".into()),
        }),
        Err(VaultError::Validation(_))
    ));
    assert!(matches!(
        service.create_category(CreateCategoryInput {
            trip_id: trip_a.id.clone(),
            name: "Nightlife".into(),
            color: Some("neon".into()),
        }),
        Err(VaultError::Validation(_))
    ));
    assert!(matches!(
        service.create_category(CreateCategoryInput {
            trip_id: trip_a.id.clone(),
            name: "  places to go ".into(),
            color: Some("sand".into()),
        }),
        Err(VaultError::Validation(_))
    ));
    assert!(matches!(
        service.create_category(CreateCategoryInput {
            trip_id: "missing-trip".into(),
            name: "Transit".into(),
            color: Some("mint".into()),
        }),
        Err(VaultError::NotFound(_))
    ));

    // Same name allowed in another Trip
    let transit_b = service
        .create_category(CreateCategoryInput {
            trip_id: trip_b.id.clone(),
            name: "Transit".into(),
            color: Some("rose".into()),
        })
        .unwrap();
    assert_eq!(transit_b.trip_id, trip_b.id);
    assert_eq!(transit_b.color, "rose");

    // Rename & recolor a seeded default category
    let places_to_go = &seeded[0];
    let updated = service
        .update_category(UpdateCategoryInput {
            id: places_to_go.id.clone(),
            name: " Sights ".into(),
            color: "lemon".into(),
        })
        .unwrap();
    assert_eq!(updated.name, "Sights");
    assert_eq!(updated.color, "lemon");

    // Updating casing of its own name succeeds
    let recased = service
        .update_category(UpdateCategoryInput {
            id: places_to_go.id.clone(),
            name: "SIGHTS".into(),
            color: "sand".into(),
        })
        .unwrap();
    assert_eq!(recased.name, "SIGHTS");
    assert_eq!(recased.color, "sand");

    // Partial patch via update_category_fields
    let patched = service
        .update_category_fields(UpdateCategoryFieldsInput {
            id: places_to_go.id.clone(),
            name: Some("Sights & Walks".into()),
            color: None,
        })
        .unwrap();
    assert_eq!(patched.name, "Sights & Walks");
    assert_eq!(patched.color, "sand");

    // Reject duplicate name of another category, empty name, invalid color, missing id
    assert!(matches!(
        service.update_category(UpdateCategoryInput {
            id: places_to_go.id.clone(),
            name: "places to eat".into(),
            color: "sky".into(),
        }),
        Err(VaultError::Validation(_))
    ));
    assert!(matches!(
        service.update_category(UpdateCategoryInput {
            id: places_to_go.id.clone(),
            name: "".into(),
            color: "sky".into(),
        }),
        Err(VaultError::Validation(_))
    ));
    assert!(matches!(
        service.update_category(UpdateCategoryInput {
            id: places_to_go.id.clone(),
            name: "Valid".into(),
            color: "magenta".into(),
        }),
        Err(VaultError::Validation(_))
    ));
    assert!(matches!(
        service.update_category(UpdateCategoryInput {
            id: "missing-cat".into(),
            name: "Valid".into(),
            color: "sky".into(),
        }),
        Err(VaultError::NotFound(_))
    ));

    // Delete category and verify it disappears; deleting again returns NotFound
    let deleted = service.delete_category_with_summary(&gear.id).unwrap();
    assert_eq!(deleted.deleted_category_id, gear.id);
    assert_eq!(deleted.cleared_card_count, 0);
    assert!(!service
        .list_categories(&trip_a.id)
        .unwrap()
        .iter()
        .any(|c| c.id == gear.id));
    assert!(matches!(
        service.delete_category(&gear.id),
        Err(VaultError::NotFound(_))
    ));

    // Deleting Trip cascades its Categories
    service.delete_trip(&trip_b.id).unwrap();
    assert!(matches!(
        service.list_categories(&trip_b.id),
        Err(VaultError::NotFound(_))
    ));
}

#[test]
fn card_category_assignment_validation_deletion_and_schedule_link_roundtrip() {
    let tmp = TempDir::new().unwrap();
    let service = VaultService::open(tmp.path().join("TripVault")).unwrap();
    let trip_a = service
        .create_trip(CreateTripInput {
            title: "Kyoto".into(),
            start_date: None,
            day_count: Some(2),
            currency: None,
            budget_minor: None,
            default_travel_mode: None,
            distance_unit: None,
        })
        .unwrap();
    let trip_b = service
        .create_trip(CreateTripInput {
            title: "Osaka".into(),
            start_date: None,
            day_count: Some(1),
            currency: None,
            budget_minor: None,
            default_travel_mode: None,
            distance_unit: None,
        })
        .unwrap();

    let cats_a = service.list_categories(&trip_a.id).unwrap();
    let cats_b = service.list_categories(&trip_b.id).unwrap();
    let go_cat = &cats_a[0];
    let eat_cat = &cats_a[1];
    let stay_cat = &cats_a[2];
    let other_trip_cat = &cats_b[0];

    // Create card with category_id
    let card1 = service
        .create_card(CreateCardInput {
            trip_id: trip_a.id.clone(),
            title: Some("Fushimi Inari".into()),
            notes: None,
            source_url: None,
            category_id: Some(go_cat.id.clone()),
            pos_x: 10.0,
            pos_y: 20.0,
            price_min_minor: None,
            price_max_minor: None,
            location: None,
        })
        .unwrap();
    assert_eq!(card1.category_id.as_deref(), Some(go_cat.id.as_str()));

    // Reject cross-trip and missing category_id on create_card
    assert!(matches!(
        service.create_card(CreateCardInput {
            trip_id: trip_a.id.clone(),
            title: Some("Bad Cross".into()),
            notes: None,
            source_url: None,
            category_id: Some(other_trip_cat.id.clone()),
            pos_x: 0.0,
            pos_y: 0.0,
            price_min_minor: None,
            price_max_minor: None,
            location: None,
        }),
        Err(VaultError::Validation(_))
    ));
    assert!(matches!(
        service.create_card(CreateCardInput {
            trip_id: trip_a.id.clone(),
            title: Some("Missing".into()),
            notes: None,
            source_url: None,
            category_id: Some("missing-cat".into()),
            pos_x: 0.0,
            pos_y: 0.0,
            price_min_minor: None,
            price_max_minor: None,
            location: None,
        }),
        Err(VaultError::NotFound(_))
    ));

    // update_card with category_id: None preserves existing category_id
    let text_updated = service
        .update_card(UpdateCardInput {
            id: card1.id.clone(),
            title: Some("Fushimi Inari Taisha".into()),
            notes: Some("Arrive at 7am".into()),
            source_url: None,
            category_id: None,
            price_min_minor: None,
            price_max_minor: None,
            location: None,
        })
        .unwrap();
    assert_eq!(text_updated.category_id.as_deref(), Some(go_cat.id.as_str()));

    // JSON deserialization of UpdateCardInput distinguishes omitted vs null vs string
    let omitted_input: UpdateCardInput = serde_json::from_str(&format!(
        r#"{{"id":"{}","title":"Keep Cat","notes":null,"sourceUrl":null}}"#,
        card1.id
    ))
    .unwrap();
    assert_eq!(omitted_input.category_id, None);
    let kept = service.update_card(omitted_input).unwrap();
    assert_eq!(kept.category_id.as_deref(), Some(go_cat.id.as_str()));

    let clear_input: UpdateCardInput = serde_json::from_str(&format!(
        r#"{{"id":"{}","title":"Clear Cat","notes":null,"sourceUrl":null,"categoryId":null}}"#,
        card1.id
    ))
    .unwrap();
    assert_eq!(clear_input.category_id, Some(None));
    let cleared = service.update_card(clear_input).unwrap();
    assert_eq!(cleared.category_id, None);

    // update_card_category sets & validates same-trip
    let reassigned = service
        .update_card_category(UpdateCardCategoryInput {
            card_id: card1.id.clone(),
            category_id: Some(eat_cat.id.clone()),
        })
        .unwrap();
    assert_eq!(reassigned.category_id.as_deref(), Some(eat_cat.id.as_str()));
    assert!(matches!(
        service.update_card_category(UpdateCardCategoryInput {
            card_id: card1.id.clone(),
            category_id: Some(other_trip_cat.id.clone()),
        }),
        Err(VaultError::Validation(_))
    ));

    // update_card_fields preserves when None, sets when Some(Some), clears when Some(None)
    let fields_kept = service
        .update_card_fields(UpdateCardFieldsInput {
            id: card1.id.clone(),
            title: Some(Some("Ramen Shop".into())),
            notes: None,
            source_url: None,
            image_fit: None,
            category_id: None,
            price_min_minor: None,
            price_max_minor: None,
            location: None,
        })
        .unwrap();
    assert_eq!(fields_kept.category_id.as_deref(), Some(eat_cat.id.as_str()));
    let fields_swapped = service
        .update_card_fields(UpdateCardFieldsInput {
            id: card1.id.clone(),
            title: None,
            notes: None,
            source_url: None,
            image_fit: None,
            category_id: Some(Some(stay_cat.id.clone())),
            price_min_minor: None,
            price_max_minor: None,
            location: None,
        })
        .unwrap();
    assert_eq!(
        fields_swapped.category_id.as_deref(),
        Some(stay_cat.id.as_str())
    );

    // Schedule linked entry includes linked_card.category_id
    let days = service.get_trip_schedule_days(&trip_a.id).unwrap();
    let entry = service
        .create_linked_entry(CreateLinkedEntryInput {
            section_id: days[0].sections[0].id.clone(),
            card_id: card1.id.clone(),
            notes: None,
            price_min_minor: None,
            price_max_minor: None,
            travel_mode_override: None,
        })
        .unwrap();
    assert_eq!(
        entry
            .linked_card
            .as_ref()
            .and_then(|c| c.category_id.as_deref()),
        Some(stay_cat.id.as_str())
    );
    let reloaded_days = service.get_trip_schedule_days(&trip_a.id).unwrap();
    assert_eq!(
        reloaded_days[0].sections[0].entries[0]
            .linked_card
            .as_ref()
            .and_then(|c| c.category_id.as_deref()),
        Some(stay_cat.id.as_str())
    );

    // Second card in stay_cat, then delete stay_cat -> non-destructive reset of both cards
    let card2 = service
        .create_card(CreateCardInput {
            trip_id: trip_a.id.clone(),
            title: Some("Ryokan".into()),
            notes: None,
            source_url: None,
            category_id: Some(stay_cat.id.clone()),
            pos_x: 30.0,
            pos_y: 40.0,
            price_min_minor: None,
            price_max_minor: None,
            location: None,
        })
        .unwrap();
    let deleted = service.delete_category_with_summary(&stay_cat.id).unwrap();
    assert_eq!(deleted.deleted_category_id, stay_cat.id);
    assert_eq!(deleted.cleared_card_count, 2);

    assert_eq!(service.get_card(&card1.id).unwrap().category_id, None);
    assert_eq!(service.get_card(&card2.id).unwrap().category_id, None);
}

#[test]
fn batch_card_and_group_tree_creation_supports_and_prevalidates_category_id() {
    let tmp = TempDir::new().unwrap();
    let service = VaultService::open(tmp.path().join("TripVault")).unwrap();
    let trip_a = service
        .create_trip(CreateTripInput {
            title: "Kyoto".into(),
            start_date: None,
            day_count: Some(2),
            currency: None,
            budget_minor: None,
            default_travel_mode: None,
            distance_unit: None,
        })
        .unwrap();
    let trip_b = service
        .create_trip(CreateTripInput {
            title: "Osaka".into(),
            start_date: None,
            day_count: Some(1),
            currency: None,
            budget_minor: None,
            default_travel_mode: None,
            distance_unit: None,
        })
        .unwrap();

    let cats_a = service.list_categories(&trip_a.id).unwrap();
    let cats_b = service.list_categories(&trip_b.id).unwrap();

    let created_cards = service
        .create_cards_auto_placed(CreateCardsBatchInput {
            trip_id: trip_a.id.clone(),
            group_id: None,
            cards: vec![BatchCardInput {
                title: Some("Kiyomizu".into()),
                category_id: Some(cats_a[0].id.clone()),
                ..Default::default()
            }],
        })
        .unwrap();
    assert_eq!(
        created_cards[0].category_id.as_deref(),
        Some(cats_a[0].id.as_str())
    );

    let created_tree = service
        .create_group_tree_auto_placed(CreateGroupTreeInput {
            trip_id: trip_a.id.clone(),
            parent_group_id: None,
            root: CreateGroupNodeInput {
                title: "Day 1 Ideas".into(),
                color: Some("mint".into()),
                cards: vec![BatchCardInput {
                    title: Some("Nishiki Market".into()),
                    category_id: Some(cats_a[1].id.clone()),
                    ..Default::default()
                }],
                subgroups: vec![CreateGroupNodeInput {
                    title: "Evening".into(),
                    color: Some("lavender".into()),
                    cards: vec![BatchCardInput {
                        title: Some("Gion Hotel".into()),
                        category_id: Some(cats_a[2].id.clone()),
                        ..Default::default()
                    }],
                    subgroups: vec![],
                }],
            },
        })
        .unwrap();
    assert_eq!(
        created_tree.cards[0].category_id.as_deref(),
        Some(cats_a[1].id.as_str())
    );
    assert_eq!(
        created_tree.subgroups[0].cards[0].category_id.as_deref(),
        Some(cats_a[2].id.as_str())
    );

    // Cross-trip category_id rejects before writing any image asset to disk
    let err = service
        .create_cards_auto_placed(CreateCardsBatchInput {
            trip_id: trip_a.id.clone(),
            group_id: None,
            cards: vec![BatchCardInput {
                title: Some("Should Fail".into()),
                category_id: Some(cats_b[0].id.clone()),
                image: Some(PreloadedImage {
                    bytes: b"fake-png-bytes".to_vec(),
                    extension: "png".into(),
                }),
                ..Default::default()
            }],
        })
        .unwrap_err();
    assert!(matches!(err, VaultError::Validation(_)));
    let asset_files: Vec<_> = fs::read_dir(service.trip_assets_dir(&trip_a.id))
        .unwrap()
        .collect();
    assert!(
        asset_files.is_empty(),
        "invalid category_id must not leave orphan image files on disk"
    );
}

#[test]
fn add_day_appends_new_schedule_day_with_all_day_section_and_updates_day_count() {
    let tmp = TempDir::new().unwrap();
    let service = VaultService::open(tmp.path().join("TripVault")).unwrap();
    let trip = service
        .create_trip(CreateTripInput {
            title: "Siquijor".into(),
            start_date: Some("2026-06-12".into()),
            day_count: Some(2),
            currency: None,
            budget_minor: None,
            default_travel_mode: None,
            distance_unit: None,
        })
        .unwrap();

    let added = service.add_day(&trip.id).unwrap();
    assert_eq!(added.trip_id, trip.id);
    assert_eq!(added.sort_order, 2);
    assert_eq!(added.sections.len(), 1);
    assert!(added.sections[0].is_default_all_day);
    assert_eq!(added.sections[0].name, "All-Day");
    assert!(added.sections[0].entries.is_empty());

    let trips = service.list_trips().unwrap();
    assert_eq!(trips[0].day_count, 3);
    assert_eq!(service.get_trip_schedule_days(&trip.id).unwrap().len(), 3);

    assert!(matches!(
        service.add_day("missing-trip"),
        Err(VaultError::NotFound(_))
    ));
}

#[test]
fn migration_0006_upgrades_v5_vault_to_cny_and_preserves_existing_data() {
    let tmp = TempDir::new().unwrap();
    let vault_root = tmp.path().join("TripVault");
    fs::create_dir_all(vault_root.join("assets")).unwrap();
    let db_path = vault_root.join("trip_planner.db");

    // Create a v5 database using the existing v4 fixture + migration 0005.
    {
        let conn = rusqlite::Connection::open(&db_path).unwrap();
        let v4_sql = include_str!("../../tests/fixtures/existing_vault.sql");
        let v5_sql = include_str!("../../migrations/0005_categories.sql");
        conn.execute_batch(v4_sql).unwrap();
        conn.execute_batch(v5_sql).unwrap();
        conn.execute(
            "INSERT INTO _migrations (version, applied_at) VALUES (5, '2026-01-02 00:00:00')",
            [],
        )
        .unwrap();
    }

    // Opening VaultService runs migration 0006 cleanly.
    let service = VaultService::open(vault_root).unwrap();
    let trips = service.list_trips().unwrap();
    assert_eq!(trips.len(), 1);
    assert_eq!(trips[0].id, "existing-trip");
    assert_eq!(trips[0].currency, "CNY");
    assert_eq!(trips[0].budget_minor, None);

    let snapshot = service.load_full_trip_snapshot("existing-trip").unwrap();
    assert_eq!(snapshot.cards.len(), 1);
    assert_eq!(snapshot.cards[0].price_min_minor, None);
    assert_eq!(snapshot.cards[0].price_max_minor, None);
    assert_eq!(snapshot.schedule_days[0].sections[0].entries.len(), 1);
    let entry = &snapshot.schedule_days[0].sections[0].entries[0];
    assert_eq!(entry.price_min_minor, None);
    assert_eq!(entry.price_max_minor, None);
    assert_eq!(entry.category_id, None);
}

#[test]
fn trip_currency_and_budget_crud_normalizes_and_validates() {
    let tmp = TempDir::new().unwrap();
    let service = VaultService::open(tmp.path().join("TripVault")).unwrap();

    // Default currency is CNY with no budget
    let default_trip = service
        .create_trip(CreateTripInput {
            title: "Chengdu".into(),
            start_date: None,
            day_count: Some(2),
            currency: None,
            budget_minor: None,
            default_travel_mode: None,
            distance_unit: None,
        })
        .unwrap();
    assert_eq!(default_trip.currency, "CNY");
    assert_eq!(default_trip.budget_minor, None);

    // Custom currency normalizes whitespace and casing; budget persists in minor units
    let tokyo = service
        .create_trip(CreateTripInput {
            title: "Tokyo".into(),
            start_date: None,
            day_count: Some(3),
            currency: Some(" jpy ".into()),
            budget_minor: Some(250_000_00),
            default_travel_mode: None,
            distance_unit: None,
        })
        .unwrap();
    assert_eq!(tokyo.currency, "JPY");
    assert_eq!(tokyo.budget_minor, Some(250_000_00));

    // Invalid currency codes and invalid budgets are rejected
    for bad_currency in ["", "US", "USDX", "12A", "¥¥¥"] {
        assert!(matches!(
            service.create_trip(CreateTripInput {
                title: "Bad".into(),
                start_date: None,
                day_count: Some(1),
                currency: Some(bad_currency.into()),
                budget_minor: None,
                default_travel_mode: None,
                distance_unit: None,
            }),
            Err(VaultError::Validation(_))
        ));
    }
    assert!(matches!(
        service.create_trip(CreateTripInput {
            title: "Neg".into(),
            start_date: None,
            day_count: Some(1),
            currency: None,
            budget_minor: Some(-1),
            default_travel_mode: None,
            distance_unit: None,
        }),
        Err(VaultError::Validation(_))
    ));
    assert!(matches!(
        service.create_trip(CreateTripInput {
            title: "Huge".into(),
            start_date: None,
            day_count: Some(1),
            currency: None,
            budget_minor: Some(MAX_MONETARY_MINOR + 1),
            default_travel_mode: None,
            distance_unit: None,
        }),
        Err(VaultError::Validation(_))
    ));

    // Omitting currency/budget on update_trip preserves existing values
    let preserved = service
        .update_trip(UpdateTripInput {
            id: tokyo.id.clone(),
            title: "Tokyo Autumn".into(),
            start_date: None,
            day_count: None,
            trim_mode: None,
            currency: None,
            budget_minor: None,
            default_travel_mode: None,
            distance_unit: None,
        })
        .unwrap();
    assert_eq!(preserved.currency, "JPY");
    assert_eq!(preserved.budget_minor, Some(250_000_00));

    // Switching currency relabels without rescaling budget_minor; explicit Some(None) clears budget
    let relabeled = service
        .patch_trip(PatchTripInput {
            id: tokyo.id.clone(),
            title: None,
            start_date: None,
            day_count: None,
            trim_mode: None,
            currency: Some("usd".into()),
            budget_minor: None,
            default_travel_mode: None,
            distance_unit: None,
        })
        .unwrap();
    assert_eq!(relabeled.currency, "USD");
    assert_eq!(relabeled.budget_minor, Some(250_000_00));

    let cleared = service
        .update_trip(UpdateTripInput {
            id: tokyo.id.clone(),
            title: "Tokyo Autumn".into(),
            start_date: None,
            day_count: None,
            trim_mode: None,
            currency: None,
            budget_minor: Some(None),
            default_travel_mode: None,
            distance_unit: None,
        })
        .unwrap();
    assert_eq!(cleared.budget_minor, None);
}

#[test]
fn card_price_crud_quick_update_batch_and_validation() {
    let tmp = TempDir::new().unwrap();
    let service = VaultService::open(tmp.path().join("TripVault")).unwrap();
    let trip = service
        .create_trip(CreateTripInput {
            title: "Kyoto".into(),
            start_date: None,
            day_count: Some(2),
            currency: None,
            budget_minor: None,
            default_travel_mode: None,
            distance_unit: None,
        })
        .unwrap();

    let card = service
        .create_card(CreateCardInput {
            trip_id: trip.id.clone(),
            title: Some("Ryokan".into()),
            notes: None,
            source_url: None,
            category_id: None,
            price_min_minor: Some(48_000),
            price_max_minor: Some(65_000),
            pos_x: 10.0,
            pos_y: 20.0,
            location: None,
        })
        .unwrap();
    assert_eq!(card.price_min_minor, Some(48_000));
    assert_eq!(card.price_max_minor, Some(65_000));

    // update_card with omitted price preserves existing price
    let kept = service
        .update_card(UpdateCardInput {
            id: card.id.clone(),
            title: Some("Ryokan Deluxe".into()),
            notes: None,
            source_url: None,
            category_id: None,
            price_min_minor: None,
            price_max_minor: None,
            location: None,
        })
        .unwrap();
    assert_eq!(kept.price_min_minor, Some(48_000));
    assert_eq!(kept.price_max_minor, Some(65_000));

    // update_card_price sets Free (0..=0) and clears back to None
    let free_card = service
        .update_card_price(UpdateCardPriceInput {
            card_id: card.id.clone(),
            price_min_minor: Some(0),
            price_max_minor: Some(0),
        })
        .unwrap();
    assert_eq!(free_card.price_min_minor, Some(0));
    assert_eq!(free_card.price_max_minor, Some(0));

    let cleared = service
        .update_card_price(UpdateCardPriceInput {
            card_id: card.id.clone(),
            price_min_minor: None,
            price_max_minor: None,
        })
        .unwrap();
    assert_eq!(cleared.price_min_minor, None);
    assert_eq!(cleared.price_max_minor, None);

    // Validation rejects negative, min > max, half-populated, and overflow
    for (min, max) in [
        (Some(-1), Some(100)),
        (Some(500), Some(100)),
        (Some(100), None),
        (None, Some(100)),
        (Some(0), Some(MAX_MONETARY_MINOR + 1)),
    ] {
        assert!(matches!(
            service.update_card_price(UpdateCardPriceInput {
                card_id: card.id.clone(),
                price_min_minor: min,
                price_max_minor: max,
            }),
            Err(VaultError::Validation(_))
        ));
    }

    // Batch creation persists prices and validates up front
    let batch = service
        .create_cards_auto_placed(CreateCardsBatchInput {
            trip_id: trip.id.clone(),
            group_id: None,
            cards: vec![BatchCardInput {
                title: Some("Ramen".into()),
                price_min_minor: Some(8_500),
                price_max_minor: Some(12_000),
                ..Default::default()
            }],
        })
        .unwrap();
    assert_eq!(batch[0].price_min_minor, Some(8_500));
    assert_eq!(batch[0].price_max_minor, Some(12_000));
}

#[test]
fn schedule_entry_pricing_standalone_categories_and_delete_category() {
    let tmp = TempDir::new().unwrap();
    let service = VaultService::open(tmp.path().join("TripVault")).unwrap();
    let trip_a = service
        .create_trip(CreateTripInput {
            title: "Kyoto".into(),
            start_date: None,
            day_count: Some(2),
            currency: None,
            budget_minor: None,
            default_travel_mode: None,
            distance_unit: None,
        })
        .unwrap();
    let trip_b = service
        .create_trip(CreateTripInput {
            title: "Osaka".into(),
            start_date: None,
            day_count: Some(1),
            currency: None,
            budget_minor: None,
            default_travel_mode: None,
            distance_unit: None,
        })
        .unwrap();

    let cats_a = service.list_categories(&trip_a.id).unwrap();
    let cats_b = service.list_categories(&trip_b.id).unwrap();
    let eat_cat = &cats_a[1];
    let days = service.get_trip_schedule_days(&trip_a.id).unwrap();
    let sec_id = &days[0].sections[0].id;

    // Standalone entry supports price + same-trip category
    let standalone = service
        .create_standalone_entry(CreateStandaloneEntryInput {
            section_id: sec_id.clone(),
            title: "Airport Express".into(),
            notes: None,
            price_min_minor: Some(12_000),
            price_max_minor: Some(15_000),
            category_id: Some(eat_cat.id.clone()),
            location: None,
            travel_mode_override: None,
        })
        .unwrap();
    assert_eq!(standalone.price_min_minor, Some(12_000));
    assert_eq!(standalone.price_max_minor, Some(15_000));
    assert_eq!(standalone.category_id.as_deref(), Some(eat_cat.id.as_str()));

    // Cross-trip category rejected on standalone entry
    assert!(matches!(
        service.create_standalone_entry(CreateStandaloneEntryInput {
            section_id: sec_id.clone(),
            title: "Bad Cat".into(),
            notes: None,
            price_min_minor: None,
            price_max_minor: None,
            category_id: Some(cats_b[0].id.clone()),
            location: None,
            travel_mode_override: None,
        }),
        Err(VaultError::Validation(_))
    ));

    // Linked entry inherits card price & rejects category_id on update/patch/batch
    let card = service
        .create_card(CreateCardInput {
            trip_id: trip_a.id.clone(),
            title: Some("Kiyomizu".into()),
            notes: None,
            source_url: None,
            category_id: Some(eat_cat.id.clone()),
            price_min_minor: Some(5_000),
            price_max_minor: Some(5_000),
            pos_x: 0.0,
            pos_y: 0.0,
            location: None,
        })
        .unwrap();
    let linked = service
        .create_linked_entry(CreateLinkedEntryInput {
            section_id: sec_id.clone(),
            card_id: card.id.clone(),
            notes: None,
            price_min_minor: None,
            price_max_minor: None,
            travel_mode_override: None,
        })
        .unwrap();
    assert_eq!(
        resolve_effective_entry_price(&linked),
        EffectiveEntryPrice {
            range: Some(PriceRange {
                min_minor: 5_000,
                max_minor: 5_000,
            }),
            is_override: false,
        }
    );

    // Reject setting category_id on linked entry
    assert!(matches!(
        service.update_schedule_entry(UpdateScheduleEntryInput {
            id: linked.id.clone(),
            title: None,
            notes: None,
            price_min_minor: None,
            price_max_minor: None,
            category_id: Some(Some(eat_cat.id.clone())),
            location: None,
            travel_mode_override: None,
        }),
        Err(VaultError::Validation(_))
    ));
    assert!(matches!(
        service.patch_schedule_entry(PatchScheduleEntryInput {
            id: linked.id.clone(),
            title: None,
            notes: None,
            price_min_minor: None,
            price_max_minor: None,
            category_id: Some(None),
            location: None,
            travel_mode_override: None,
        }),
        Err(VaultError::Validation(_))
    ));
    assert!(matches!(
        service.add_schedule_entries_batch(vec![BatchScheduleEntryInput {
            target: ScheduleSectionTarget::SectionId {
                section_id: sec_id.clone(),
                expected_trip_id: Some(trip_a.id.clone()),
            },
            kind: BatchScheduleEntryKind::Linked {
                card_id: card.id.clone(),
            },
            notes: None,
            price_min_minor: None,
            price_max_minor: None,
            category_id: Some(eat_cat.id.clone()),
            location: None,
            travel_mode_override: None,
        }]),
        Err(VaultError::Validation(_))
    ));

    // Override linked entry price to Free (0..=0), then clear override back to inherit
    let overridden = service
        .update_schedule_entry(UpdateScheduleEntryInput {
            id: linked.id.clone(),
            title: None,
            notes: Some("Multi-day pass".into()),
            price_min_minor: Some(Some(0)),
            price_max_minor: Some(Some(0)),
            category_id: None,
            location: None,
            travel_mode_override: None,
        })
        .unwrap();
    assert_eq!(
        resolve_effective_entry_price(&overridden),
        EffectiveEntryPrice {
            range: Some(PriceRange {
                min_minor: 0,
                max_minor: 0,
            }),
            is_override: true,
        }
    );

    let reset = service
        .update_schedule_entry(UpdateScheduleEntryInput {
            id: linked.id.clone(),
            title: None,
            notes: None,
            price_min_minor: Some(None),
            price_max_minor: Some(None),
            category_id: None,
            location: None,
            travel_mode_override: None,
        })
        .unwrap();
    assert_eq!(
        resolve_effective_entry_price(&reset),
        EffectiveEntryPrice {
            range: Some(PriceRange {
                min_minor: 5_000,
                max_minor: 5_000,
            }),
            is_override: false,
        }
    );

    // Deleting category clears category_id on both cards and standalone entries
    let summary = service.delete_category_with_summary(&eat_cat.id).unwrap();
    assert_eq!(summary.cleared_card_count, 1);
    assert_eq!(summary.cleared_entry_count, 1);

    let updated_card = service.get_card(&card.id).unwrap();
    assert_eq!(updated_card.category_id, None);
    let refreshed_days = service.get_trip_schedule_days(&trip_a.id).unwrap();
    let refreshed_standalone = refreshed_days[0].sections[0]
        .entries
        .iter()
        .find(|e| e.id == standalone.id)
        .unwrap();
    assert_eq!(refreshed_standalone.category_id, None);
}

#[test]
fn delete_card_detach_entries_preserves_category_and_effective_price() {
    let tmp = TempDir::new().unwrap();
    let service = VaultService::open(tmp.path().join("TripVault")).unwrap();
    let trip = service
        .create_trip(CreateTripInput {
            title: "Siquijor".into(),
            start_date: None,
            day_count: Some(2),
            currency: None,
            budget_minor: None,
            default_travel_mode: None,
            distance_unit: None,
        })
        .unwrap();
    let stay_cat = &service.list_categories(&trip.id).unwrap()[2];
    let days = service.get_trip_schedule_days(&trip.id).unwrap();
    let day1_sec = &days[0].sections[0].id;
    let day2_sec = &days[1].sections[0].id;

    let hotel = service
        .create_card(CreateCardInput {
            trip_id: trip.id.clone(),
            title: Some("Coco Grove".into()),
            notes: Some("Beachfront".into()),
            source_url: None,
            category_id: Some(stay_cat.id.clone()),
            price_min_minor: Some(48_000),
            price_max_minor: Some(65_000),
            pos_x: 0.0,
            pos_y: 0.0,
            location: None,
        })
        .unwrap();

    // Entry 1 inherits card price; Entry 2 overrides with Free (0..=0)
    let entry_inherit = service
        .create_linked_entry(CreateLinkedEntryInput {
            section_id: day1_sec.clone(),
            card_id: hotel.id.clone(),
            notes: None,
            price_min_minor: None,
            price_max_minor: None,
            travel_mode_override: None,
        })
        .unwrap();
    let entry_override = service
        .create_linked_entry(CreateLinkedEntryInput {
            section_id: day2_sec.clone(),
            card_id: hotel.id.clone(),
            notes: Some("Comp night".into()),
            price_min_minor: Some(0),
            price_max_minor: Some(0),
            travel_mode_override: None,
        })
        .unwrap();

    service
        .delete_card(&hotel.id, Some(DeleteCardMode::DetachEntries))
        .unwrap();

    let updated_days = service.get_trip_schedule_days(&trip.id).unwrap();
    let detached1 = &updated_days[0].sections[0].entries[0];
    let detached2 = &updated_days[1].sections[0].entries[0];

    assert_eq!(detached1.id, entry_inherit.id);
    assert_eq!(detached1.card_id, None);
    assert_eq!(detached1.category_id.as_deref(), Some(stay_cat.id.as_str()));
    assert_eq!(detached1.price_min_minor, Some(48_000));
    assert_eq!(detached1.price_max_minor, Some(65_000));

    assert_eq!(detached2.id, entry_override.id);
    assert_eq!(detached2.card_id, None);
    assert_eq!(detached2.category_id.as_deref(), Some(stay_cat.id.as_str()));
    assert_eq!(detached2.price_min_minor, Some(0));
    assert_eq!(detached2.price_max_minor, Some(0));
}

#[test]
fn compute_trip_budget_summary_rollups_categories_free_vs_unpriced_and_budget_status() {
    let tmp = TempDir::new().unwrap();
    let service = VaultService::open(tmp.path().join("TripVault")).unwrap();
    let trip = service
        .create_trip(CreateTripInput {
            title: "Kyoto Budget".into(),
            start_date: None,
            day_count: Some(2),
            currency: Some("CNY".into()),
            budget_minor: Some(100_000), // ¥1,000,
            default_travel_mode: None,
            distance_unit: None,
        })
        .unwrap();

    let cats = service.list_categories(&trip.id).unwrap();
    let go_cat = &cats[0];
    let eat_cat = &cats[1];
    let stay_cat = &cats[2];

    let days = service.get_trip_schedule_days(&trip.id).unwrap();
    let day1_all_day = &days[0].sections[0].id;
    let day1_evening = service.create_section(&days[0].id, "Evening").unwrap();
    let day2_all_day = &days[1].sections[0].id;

    // Hotel card: ¥400–¥500 (Stay), scheduled on both Day 1 and Day 2 (counts once per placement)
    let hotel = service
        .create_card(CreateCardInput {
            trip_id: trip.id.clone(),
            title: Some("Hotel".into()),
            notes: None,
            source_url: None,
            category_id: Some(stay_cat.id.clone()),
            price_min_minor: Some(40_000),
            price_max_minor: Some(50_000),
            pos_x: 0.0,
            pos_y: 0.0,
            location: None,
        })
        .unwrap();

    // Day 1 All-Day: hotel (¥400-¥500) + free park (¥0) + unpriced standalone (Uncategorized)
    service
        .create_linked_entry(CreateLinkedEntryInput {
            section_id: day1_all_day.clone(),
            card_id: hotel.id.clone(),
            notes: None,
            price_min_minor: None,
            price_max_minor: None,
            travel_mode_override: None,
        })
        .unwrap();
    service
        .create_standalone_entry(CreateStandaloneEntryInput {
            section_id: day1_all_day.clone(),
            title: "Free Park".into(),
            notes: None,
            price_min_minor: Some(0),
            price_max_minor: Some(0),
            category_id: Some(go_cat.id.clone()),
            location: None,
            travel_mode_override: None,
        })
        .unwrap();
    service
        .create_standalone_entry(CreateStandaloneEntryInput {
            section_id: day1_all_day.clone(),
            title: "Mystery Souvenir".into(),
            notes: None,
            price_min_minor: None,
            price_max_minor: None,
            category_id: None,
            location: None,
            travel_mode_override: None,
        })
        .unwrap();

    // Day 1 Evening: standalone dinner (Eat) ¥100–¥150
    service
        .create_standalone_entry(CreateStandaloneEntryInput {
            section_id: day1_evening.id.clone(),
            title: "Izakaya".into(),
            notes: None,
            price_min_minor: Some(10_000),
            price_max_minor: Some(15_000),
            category_id: Some(eat_cat.id.clone()),
            location: None,
            travel_mode_override: None,
        })
        .unwrap();

    // Day 2 All-Day: hotel overridden to ¥450–¥600
    service
        .create_linked_entry(CreateLinkedEntryInput {
            section_id: day2_all_day.clone(),
            card_id: hotel.id.clone(),
            notes: Some("Weekend rate".into()),
            price_min_minor: Some(45_000),
            price_max_minor: Some(60_000),
            travel_mode_override: None,
        })
        .unwrap();

    // Total = (400..500) + (0..0) + unpriced + (100..150) + (450..600) = 950..1250 (4 priced, 1 unpriced)
    // Budget = 1000 => Straddling (remainingMax = 50, overageMax = 250)
    let snapshot = service.load_full_trip_snapshot(&trip.id).unwrap();
    let summary = compute_trip_budget_summary(&snapshot);
    assert_eq!(summary.currency, "CNY");
    assert_eq!(summary.budget_minor, Some(100_000));
    assert_eq!(
        summary.total,
        BudgetRollup {
            min_minor: 95_000,
            max_minor: 125_000,
            priced_count: 4,
            unpriced_count: 1,
        }
    );
    assert_eq!(
        summary.status,
        Some(BudgetStatus::Straddling {
            remaining_max_minor: 5_000,
            overage_max_minor: 25_000,
        })
    );

    // Day 1: 500..650 (3 priced, 1 unpriced); Day 2: 450..600 (1 priced, 0 unpriced)
    assert_eq!(summary.days.len(), 2);
    assert_eq!(
        summary.days[0].rollup,
        BudgetRollup {
            min_minor: 50_000,
            max_minor: 65_000,
            priced_count: 3,
            unpriced_count: 1,
        }
    );
    assert_eq!(
        summary.days[0].sections[0].rollup,
        BudgetRollup {
            min_minor: 40_000,
            max_minor: 50_000,
            priced_count: 2,
            unpriced_count: 1,
        }
    );
    assert_eq!(
        summary.days[0].sections[1].rollup,
        BudgetRollup {
            min_minor: 10_000,
            max_minor: 15_000,
            priced_count: 1,
            unpriced_count: 0,
        }
    );
    assert_eq!(
        summary.days[1].rollup,
        BudgetRollup {
            min_minor: 45_000,
            max_minor: 60_000,
            priced_count: 1,
            unpriced_count: 0,
        }
    );

    // Category breakdown in Trip category sort order + Uncategorized at end
    assert_eq!(summary.categories.len(), 4);
    assert_eq!(summary.categories[0].category_name, "Places to Go");
    assert_eq!(
        summary.categories[0].rollup,
        BudgetRollup {
            min_minor: 0,
            max_minor: 0,
            priced_count: 1,
            unpriced_count: 0,
        }
    );
    assert_eq!(summary.categories[1].category_name, "Places to Eat");
    assert_eq!(summary.categories[1].rollup.min_minor, 10_000);
    assert_eq!(summary.categories[2].category_name, "Places to Stay");
    assert_eq!(summary.categories[2].rollup.min_minor, 85_000);
    assert_eq!(summary.categories[2].rollup.max_minor, 110_000);
    assert_eq!(summary.categories[3].category_name, "Uncategorized");
    assert_eq!(summary.categories[3].category_id, None);
    assert_eq!(summary.categories[3].rollup.priced_count, 0);
    assert_eq!(summary.categories[3].rollup.unpriced_count, 1);

    // Budget status transitions: Within and Over
    assert_eq!(
        evaluate_budget_status(&summary.total, Some(150_000)),
        Some(BudgetStatus::Within {
            remaining_min_minor: 25_000,
            remaining_max_minor: 55_000,
        })
    );
    assert_eq!(
        evaluate_budget_status(&summary.total, Some(80_000)),
        Some(BudgetStatus::Over {
            overage_min_minor: 15_000,
            overage_max_minor: 45_000,
        })
    );
    assert_eq!(evaluate_budget_status(&summary.total, None), None);
}


#[test]
fn migration_0007_upgrades_v6_trips_without_data_loss() {
    let dir = TempDir::new().unwrap();
    let db_path = dir.path().join("trip_planner.db");
    {
        let conn = Connection::open(&db_path).unwrap();
        conn.execute_batch(
            "CREATE TABLE _migrations (version INTEGER PRIMARY KEY, applied_at TEXT NOT NULL);",
        )
        .unwrap();
        let v1_to_v6: &[(i64, &str)] = &[
            (1, include_str!("../../migrations/0001_initial.sql")),
            (2, include_str!("../../migrations/0002_schedule_entries.sql")),
            (3, include_str!("../../migrations/0002_cards_and_camera.sql")),
            (4, include_str!("../../migrations/0004_groups.sql")),
            (5, include_str!("../../migrations/0005_categories.sql")),
            (6, include_str!("../../migrations/0006_budgeting.sql")),
        ];
        for (version, sql) in v1_to_v6 {
            conn.execute_batch(sql).unwrap();
            conn.execute(
                "INSERT INTO _migrations (version, applied_at) VALUES (?1, datetime('now'))",
                params![version],
            )
            .unwrap();
        }
        conn.execute(
            "INSERT INTO trips (id, title, start_date, currency, budget_minor, camera_x, camera_y, camera_zoom, created_at, updated_at)
             VALUES ('trip-v6', 'Kyoto v6', '2026-04-01', 'JPY', 500000, 0.0, 0.0, 1.0, '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z')",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO schedule_days (id, trip_id, sort_order) VALUES ('day-v6', 'trip-v6', 0)",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO sections (id, day_id, name, is_default_all_day, sort_order)
             VALUES ('sec-v6', 'day-v6', 'All-Day', 1, 0)",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO cards (id, trip_id, group_id, category_id, sort_order, title, notes, source_url, image_path, image_fit, pos_x, pos_y, width, image_height, created_at, updated_at)
             VALUES ('card-v6', 'trip-v6', NULL, NULL, 0, 'Fushimi Inari', NULL, NULL, NULL, 'fill', 10.0, 20.0, 240.0, 160.0, '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z')",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO schedule_entries (id, section_id, card_id, title, notes, sort_order)
             VALUES ('entry-v6', 'sec-v6', NULL, 'Arrival', NULL, 0)",
            [],
        )
        .unwrap();
    }

    let service = VaultService::open(dir.path().to_path_buf()).unwrap();
    let trips = service.list_trips().unwrap();
    assert_eq!(trips.len(), 1);
    assert_eq!(trips[0].title, "Kyoto v6");
    assert_eq!(trips[0].default_travel_mode, TravelMode::Driving);
    assert_eq!(trips[0].distance_unit, DistanceUnit::Km);

    let snapshot = service.load_full_trip_snapshot("trip-v6").unwrap();
    assert_eq!(snapshot.cards.len(), 1);
    assert_eq!(snapshot.cards[0].location, None);
    assert_eq!(snapshot.schedule_days[0].sections[0].entries.len(), 1);
    assert_eq!(snapshot.schedule_days[0].sections[0].entries[0].location, None);
    assert_eq!(
        snapshot.schedule_days[0].sections[0].entries[0].travel_mode_override,
        None
    );
}

#[test]
fn location_validation_persistence_and_detach_preservation() {
    let _dir = TempDir::new().unwrap();
    let service = VaultService::open(_dir.path().to_path_buf()).unwrap();
    let trip = service
        .create_trip(CreateTripInput {
            title: "Tokyo".into(),
            start_date: None,
            day_count: Some(2),
            currency: Some("JPY".into()),
            budget_minor: None,
            default_travel_mode: Some(TravelMode::Transit),
            distance_unit: Some(DistanceUnit::Mi),
        })
        .unwrap();
    assert_eq!(trip.default_travel_mode, TravelMode::Transit);
    assert_eq!(trip.distance_unit, DistanceUnit::Mi);

    // Update trip travel defaults
    let updated_trip = service
        .update_trip(UpdateTripInput {
            id: trip.id.clone(),
            title: trip.title.clone(),
            start_date: None,
            day_count: Some(2),
            trim_mode: None,
            currency: None,
            budget_minor: None,
            default_travel_mode: Some(TravelMode::Walking),
            distance_unit: Some(DistanceUnit::Km),
        })
        .unwrap();
    assert_eq!(updated_trip.default_travel_mode, TravelMode::Walking);
    assert_eq!(updated_trip.distance_unit, DistanceUnit::Km);

    // Reject invalid locations
    assert!(matches!(
        service.create_card(CreateCardInput {
            trip_id: trip.id.clone(),
            title: Some("Bad".into()),
            notes: None,
            source_url: None,
            category_id: None,
            price_min_minor: None,
            price_max_minor: None,
            location: Some(Location {
                name: "   ".into(),
                address: None,
                latitude: 35.7,
                longitude: 139.7,
            }),
            pos_x: 0.0,
            pos_y: 0.0,
        }),
        Err(VaultError::Validation(_))
    ));
    assert!(matches!(
        service.create_card(CreateCardInput {
            trip_id: trip.id.clone(),
            title: Some("Bad Lat".into()),
            notes: None,
            source_url: None,
            category_id: None,
            price_min_minor: None,
            price_max_minor: None,
            location: Some(Location {
                name: "North Pole+".into(),
                address: None,
                latitude: 95.0,
                longitude: 139.7,
            }),
            pos_x: 0.0,
            pos_y: 0.0,
        }),
        Err(VaultError::Validation(_))
    ));
    assert!(matches!(
        validate_location(Location {
            name: "Bad Lng".into(),
            address: None,
            latitude: 35.7,
            longitude: f64::NAN,
        }),
        Err(VaultError::Validation(_))
    ));

    let sensoji = Location {
        name: "Senso-ji".into(),
        address: Some("2-3-1 Asakusa, Taito, Tokyo".into()),
        latitude: 35.714765,
        longitude: 139.796655,
    };
    let card = service
        .create_card(CreateCardInput {
            trip_id: trip.id.clone(),
            title: Some("Senso-ji Temple".into()),
            notes: None,
            source_url: None,
            category_id: None,
            price_min_minor: None,
            price_max_minor: None,
            location: Some(sensoji.clone()),
            pos_x: 10.0,
            pos_y: 20.0,
        })
        .unwrap();
    assert_eq!(card.location, Some(sensoji.clone()));

    // Quick location update & clear
    let shibuya = Location {
        name: "Shibuya Crossing".into(),
        address: Some("Shibuya, Tokyo".into()),
        latitude: 35.659482,
        longitude: 139.700559,
    };
    let moved = service
        .update_card_location(UpdateCardLocationInput {
            card_id: card.id.clone(),
            location: Some(shibuya.clone()),
        })
        .unwrap();
    assert_eq!(moved.location, Some(shibuya.clone()));

    let days = service.get_trip_schedule_days(&trip.id).unwrap();
    let day1_sec = days[0].sections[0].id.clone();

    // Linked entry inherits Card's Location and rejects explicit location writes
    let linked = service
        .create_linked_entry(CreateLinkedEntryInput {
            section_id: day1_sec.clone(),
            card_id: card.id.clone(),
            notes: None,
            price_min_minor: None,
            price_max_minor: None,
            travel_mode_override: Some(TravelMode::Transit),
        })
        .unwrap();
    assert_eq!(resolve_effective_entry_location(&linked), Some(&shibuya));
    assert_eq!(linked.travel_mode_override, Some(TravelMode::Transit));

    assert!(matches!(
        service.update_schedule_entry(UpdateScheduleEntryInput {
            id: linked.id.clone(),
            title: None,
            notes: None,
            price_min_minor: None,
            price_max_minor: None,
            category_id: None,
            location: Some(Some(sensoji.clone())),
            travel_mode_override: None,
        }),
        Err(VaultError::Validation(_))
    ));

    // Dedicated travel_mode_override update works on linked entries
    let linked_walking = service
        .update_schedule_entry_travel_mode(UpdateScheduleEntryTravelModeInput {
            entry_id: linked.id.clone(),
            travel_mode_override: Some(TravelMode::Walking),
        })
        .unwrap();
    assert_eq!(linked_walking.travel_mode_override, Some(TravelMode::Walking));

    // Detaching the Card preserves its Location onto the resulting standalone Schedule Entry
    service
        .delete_card(&card.id, Some(DeleteCardMode::DetachEntries))
        .unwrap();
    let days_after = service.get_trip_schedule_days(&trip.id).unwrap();
    let detached = &days_after[0].sections[0].entries[0];
    assert_eq!(detached.card_id, None);
    assert_eq!(detached.location, Some(shibuya));
    assert_eq!(detached.travel_mode_override, Some(TravelMode::Walking));
}

#[test]
fn route_cache_same_spot_hit_miss_and_no_error_caching() {
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use std::sync::Arc;

    struct FakeMapProvider {
        calls: AtomicUsize,
        should_fail: AtomicBool,
    }

    impl MapProvider for FakeMapProvider {
        fn search_locations(
            &self,
            _query: &str,
            _region: Option<&LocationSearchRegion>,
        ) -> Result<Vec<LocationSearchResult>, MapError> {
            Ok(vec![])
        }

        fn calculate_route(
            &self,
            _origin_lat: f64,
            _origin_lng: f64,
            _dest_lat: f64,
            _dest_lng: f64,
            _travel_mode: TravelMode,
            _include_polyline: bool,
        ) -> Result<MapRouteResult, MapError> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            if self.should_fail.load(Ordering::SeqCst) {
                return Err(MapError::Unavailable("offline".into()));
            }
            Ok(MapRouteResult {
                distance_meters: 6_250,
                duration_seconds: 840,
                polyline: None,
            })
        }
    }

    let dir = TempDir::new().unwrap();
    let provider = Arc::new(FakeMapProvider {
        calls: AtomicUsize::new(0),
        should_fail: AtomicBool::new(false),
    });
    let service = VaultService::open_with_map_provider(dir.path().to_path_buf(), provider.clone())
        .unwrap();

    // 1. Same spot (< 50m) short-circuits without calling MapProvider
    let same_spot_query = RoutePairQuery {
        origin_lat: 35.71476,
        origin_lng: 139.79665,
        dest_lat: 35.71480,
        dest_lng: 139.79668,
        travel_mode: TravelMode::Walking,
        include_polyline: false,
    };
    let same = service.resolve_route(&same_spot_query).unwrap();
    assert_eq!(same.source, RouteSource::SameSpot);
    assert_eq!(same.distance_meters, 0);
    assert_eq!(same.duration_seconds, Some(0));
    assert_eq!(same.polyline, None);
    assert_eq!(provider.calls.load(Ordering::SeqCst), 0);

    // 2. Transient error returns StraightLineFallback and does NOT cache in SQLite
    let pair = RoutePairQuery {
        origin_lat: 35.71476,
        origin_lng: 139.79665,
        dest_lat: 35.65948,
        dest_lng: 139.70056,
        travel_mode: TravelMode::Transit,
        include_polyline: false,
    };
    provider.should_fail.store(true, Ordering::SeqCst);
    let fallback = service.resolve_route(&pair).unwrap();
    assert_eq!(fallback.source, RouteSource::StraightLineFallback);
    assert_eq!(fallback.duration_seconds, None);
    assert!(fallback.distance_meters > 9_000);
    assert_eq!(provider.calls.load(Ordering::SeqCst), 1);
    assert!(service.get_cached_routes(&[pair.clone()]).unwrap().is_empty());

    // 3. Recovery calls MapProvider, persists to SQLite, and subsequent call hits cache
    provider.should_fail.store(false, Ordering::SeqCst);
    let fresh = service.resolve_route(&pair).unwrap();
    assert_eq!(fresh.source, RouteSource::Mapkit);
    assert_eq!(fresh.distance_meters, 6_250);
    assert_eq!(fresh.duration_seconds, Some(840));
    assert_eq!(provider.calls.load(Ordering::SeqCst), 2);

    let cached = service.resolve_route(&pair).unwrap();
    assert_eq!(cached.source, RouteSource::Cache);
    assert_eq!(cached.distance_meters, 6_250);
    assert_eq!(cached.duration_seconds, Some(840));
    assert_eq!(provider.calls.load(Ordering::SeqCst), 2);

    let batch = service
        .get_cached_routes(&[pair.clone(), same_spot_query])
        .unwrap();
    assert_eq!(batch.len(), 2);
}

#[test]
fn migration_0008_upgrades_v7_route_cache_preserving_rows_with_null_polyline() {
    let dir = TempDir::new().unwrap();
    let db_path = dir.path().join("trip_planner.db");
    {
        let conn = Connection::open(&db_path).unwrap();
        conn.execute_batch(
            "CREATE TABLE _migrations (version INTEGER PRIMARY KEY, applied_at TEXT NOT NULL);",
        )
        .unwrap();
        let v1_to_v7: &[(i64, &str)] = &[
            (1, include_str!("../../migrations/0001_initial.sql")),
            (2, include_str!("../../migrations/0002_schedule_entries.sql")),
            (3, include_str!("../../migrations/0002_cards_and_camera.sql")),
            (4, include_str!("../../migrations/0004_groups.sql")),
            (5, include_str!("../../migrations/0005_categories.sql")),
            (6, include_str!("../../migrations/0006_budgeting.sql")),
            (7, include_str!("../../migrations/0007_locations_and_routes.sql")),
        ];
        for (version, sql) in v1_to_v7 {
            conn.execute_batch(sql).unwrap();
            conn.execute(
                "INSERT INTO _migrations (version, applied_at) VALUES (?1, datetime('now'))",
                params![version],
            )
            .unwrap();
        }
        conn.execute(
            "INSERT INTO route_cache (
                origin_lat_e5, origin_lng_e5, dest_lat_e5, dest_lng_e5,
                travel_mode, distance_meters, duration_seconds, fetched_at
             ) VALUES (3571476, 13979665, 3565948, 13970056, 'driving', 11200, 1500, '2026-01-01T00:00:00Z')",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO route_cache (
                origin_lat_e5, origin_lng_e5, dest_lat_e5, dest_lng_e5,
                travel_mode, distance_meters, duration_seconds, fetched_at
             ) VALUES (3571476, 13979665, 3565948, 13970056, 'transit', 10500, 1800, '2026-01-01T00:00:00Z')",
            [],
        )
        .unwrap();
    }

    let service = VaultService::open(dir.path().to_path_buf()).unwrap();
    let driving_query = RoutePairQuery {
        origin_lat: 35.71476,
        origin_lng: 139.79665,
        dest_lat: 35.65948,
        dest_lng: 139.70056,
        travel_mode: TravelMode::Driving,
        include_polyline: false,
    };
    let transit_query = RoutePairQuery {
        travel_mode: TravelMode::Transit,
        ..driving_query.clone()
    };

    let cached = service
        .get_cached_routes(&[driving_query, transit_query])
        .unwrap();
    assert_eq!(cached.len(), 2);
    let driving = cached
        .iter()
        .find(|est| est.travel_mode == TravelMode::Driving)
        .unwrap();
    assert_eq!(driving.distance_meters, 11_200);
    assert_eq!(driving.duration_seconds, Some(1_500));
    assert_eq!(driving.source, RouteSource::Cache);
    assert_eq!(driving.polyline, None);

    let transit = cached
        .iter()
        .find(|est| est.travel_mode == TravelMode::Transit)
        .unwrap();
    assert_eq!(transit.distance_meters, 10_500);
    assert_eq!(transit.duration_seconds, Some(1_800));
    assert_eq!(transit.polyline, None);
}

#[test]
fn route_polyline_persistence_legacy_upgrade_transit_null_and_no_error_caching() {
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex};

    struct PolylineFakeProvider {
        calls: AtomicUsize,
        should_fail: AtomicBool,
        seen_requests: Mutex<Vec<(TravelMode, bool)>>,
    }

    impl MapProvider for PolylineFakeProvider {
        fn search_locations(
            &self,
            _query: &str,
            _region: Option<&LocationSearchRegion>,
        ) -> Result<Vec<LocationSearchResult>, MapError> {
            Ok(vec![])
        }

        fn calculate_route(
            &self,
            origin_lat: f64,
            origin_lng: f64,
            dest_lat: f64,
            dest_lng: f64,
            travel_mode: TravelMode,
            include_polyline: bool,
        ) -> Result<MapRouteResult, MapError> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            self.seen_requests
                .lock()
                .unwrap()
                .push((travel_mode, include_polyline));
            if self.should_fail.load(Ordering::SeqCst) {
                return Err(MapError::Unavailable("offline".into()));
            }
            let polyline = if include_polyline {
                Some(vec![
                    [origin_lat, origin_lng],
                    [(origin_lat + dest_lat) / 2.0 + 0.002, (origin_lng + dest_lng) / 2.0],
                    [dest_lat, dest_lng],
                ])
            } else {
                None
            };
            Ok(MapRouteResult {
                distance_meters: 4_800,
                duration_seconds: 660,
                polyline,
            })
        }
    }

    let dir = TempDir::new().unwrap();
    let provider = Arc::new(PolylineFakeProvider {
        calls: AtomicUsize::new(0),
        should_fail: AtomicBool::new(false),
        seen_requests: Mutex::new(Vec::new()),
    });
    let service = VaultService::open_with_map_provider(dir.path().to_path_buf(), provider.clone())
        .unwrap();

    // 1. Driving lookup with include_polyline=true persists polyline and hits cache on repeat
    let driving_query = RoutePairQuery {
        origin_lat: 34.98585,
        origin_lng: 135.75877,
        dest_lat: 34.96714,
        dest_lng: 135.77267,
        travel_mode: TravelMode::Driving,
        include_polyline: true,
    };
    let fresh = service.resolve_route(&driving_query).unwrap();
    assert_eq!(fresh.source, RouteSource::Mapkit);
    assert_eq!(fresh.polyline.as_ref().map(|p| p.len()), Some(3));
    assert_eq!(provider.calls.load(Ordering::SeqCst), 1);

    let hit = service.resolve_route(&driving_query).unwrap();
    assert_eq!(hit.source, RouteSource::Cache);
    assert_eq!(hit.polyline, fresh.polyline);
    assert_eq!(provider.calls.load(Ordering::SeqCst), 1);

    let batch = service.get_cached_routes(&[driving_query.clone()]).unwrap();
    assert_eq!(batch.len(), 1);
    assert_eq!(batch[0].polyline, fresh.polyline);

    // 2. Legacy v7 Walking row (polyline = NULL):
    //    - non-polyline lookup hits cache without provider call
    //    - polyline lookup when offline falls back gracefully to cached metrics without overwriting
    //    - polyline lookup when online upgrades the row in SQLite
    let walking_key = RouteCacheKey::from_coords(
        34.96714,
        135.77267,
        34.99486,
        135.78505,
        TravelMode::Walking,
    );
    service
        .store_cached_route(walking_key, 3_200, 2_400)
        .unwrap();

    let walking_eta_query = RoutePairQuery {
        origin_lat: 34.96714,
        origin_lng: 135.77267,
        dest_lat: 34.99486,
        dest_lng: 135.78505,
        travel_mode: TravelMode::Walking,
        include_polyline: false,
    };
    let walking_eta = service.resolve_route(&walking_eta_query).unwrap();
    assert_eq!(walking_eta.source, RouteSource::Cache);
    assert_eq!(walking_eta.distance_meters, 3_200);
    assert_eq!(walking_eta.duration_seconds, Some(2_400));
    assert_eq!(walking_eta.polyline, None);
    assert_eq!(provider.calls.load(Ordering::SeqCst), 1);

    let walking_poly_query = RoutePairQuery {
        include_polyline: true,
        ..walking_eta_query.clone()
    };
    provider.should_fail.store(true, Ordering::SeqCst);
    let offline_fallback = service.resolve_route(&walking_poly_query).unwrap();
    assert_eq!(offline_fallback.source, RouteSource::Cache);
    assert_eq!(offline_fallback.distance_meters, 3_200);
    assert_eq!(offline_fallback.duration_seconds, Some(2_400));
    assert_eq!(offline_fallback.polyline, None);
    assert_eq!(provider.calls.load(Ordering::SeqCst), 2);

    // Still intact in SQLite after offline upgrade attempt
    let still_cached = service
        .get_cached_routes(&[walking_eta_query.clone()])
        .unwrap();
    assert_eq!(still_cached.len(), 1);
    assert_eq!(still_cached[0].distance_meters, 3_200);
    assert_eq!(still_cached[0].polyline, None);

    // Now online -> upgrades legacy row with polyline
    provider.should_fail.store(false, Ordering::SeqCst);
    let upgraded = service.resolve_route(&walking_poly_query).unwrap();
    assert_eq!(upgraded.source, RouteSource::Mapkit);
    assert_eq!(upgraded.distance_meters, 4_800);
    assert_eq!(upgraded.polyline.as_ref().map(|p| p.len()), Some(3));
    assert_eq!(provider.calls.load(Ordering::SeqCst), 3);

    let upgraded_hit = service.resolve_route(&walking_poly_query).unwrap();
    assert_eq!(upgraded_hit.source, RouteSource::Cache);
    assert_eq!(upgraded_hit.polyline, upgraded.polyline);
    assert_eq!(provider.calls.load(Ordering::SeqCst), 3);

    // 3. Transit always requests include_polyline=false and stores polyline=NULL
    let transit_query = RoutePairQuery {
        origin_lat: 34.98585,
        origin_lng: 135.75877,
        dest_lat: 35.01164,
        dest_lng: 135.67676,
        travel_mode: TravelMode::Transit,
        include_polyline: true,
    };
    let transit_res = service.resolve_route(&transit_query).unwrap();
    assert_eq!(transit_res.source, RouteSource::Mapkit);
    assert_eq!(transit_res.polyline, None);
    assert_eq!(provider.calls.load(Ordering::SeqCst), 4);
    assert_eq!(
        *provider.seen_requests.lock().unwrap().last().unwrap(),
        (TravelMode::Transit, false)
    );
    // Repeat Transit lookup with include_polyline=true hits cache with 0 provider calls
    let transit_hit = service.resolve_route(&transit_query).unwrap();
    assert_eq!(transit_hit.source, RouteSource::Cache);
    assert_eq!(transit_hit.polyline, None);
    assert_eq!(provider.calls.load(Ordering::SeqCst), 4);

    // 4. Transient error on uncached Driving pair is never cached
    let failing_query = RoutePairQuery {
        origin_lat: 35.68124,
        origin_lng: 139.76712,
        dest_lat: 35.71476,
        dest_lng: 139.79665,
        travel_mode: TravelMode::Driving,
        include_polyline: true,
    };
    provider.should_fail.store(true, Ordering::SeqCst);
    let err_fallback = service.resolve_route(&failing_query).unwrap();
    assert_eq!(err_fallback.source, RouteSource::StraightLineFallback);
    assert_eq!(err_fallback.polyline, None);
    assert!(service
        .get_cached_routes(&[failing_query])
        .unwrap()
        .is_empty());

    // 5. StubMapProvider deterministic route & polyline support + normalize_polyline bounds
    let stub_default = StubMapProvider::default();
    assert!(stub_default
        .calculate_route(35.0, 135.0, 35.1, 135.1, TravelMode::Driving, true)
        .is_err());

    let stub_det = StubMapProvider::with_deterministic_routes();
    let stub_drive = stub_det
        .calculate_route(35.0, 135.0, 35.1, 135.1, TravelMode::Driving, true)
        .unwrap();
    assert!(stub_drive.distance_meters > 0);
    assert_eq!(stub_drive.polyline.as_ref().map(|p| p.len()), Some(3));
    let stub_transit = stub_det
        .calculate_route(35.0, 135.0, 35.1, 135.1, TravelMode::Transit, true)
        .unwrap();
    assert_eq!(stub_transit.polyline, None);

    let dense: Vec<[f64; 2]> = (0..1000)
        .map(|i| [35.0 + (i as f64) * 0.0001, 135.0 + (i as f64) * 0.0001])
        .collect();
    let normalized = normalize_polyline(dense.clone()).unwrap();
    assert_eq!(normalized.len(), MAX_POLYLINE_POINTS);
    assert_eq!(normalized.first(), dense.first());
    assert_eq!(normalized.last(), dense.last());
    assert_eq!(normalize_polyline(vec![[35.0, 135.0]]), None);
}

#[test]
fn travel_leg_chaining_and_daily_summaries() {
    let _dir = TempDir::new().unwrap();
    let service = VaultService::open(_dir.path().to_path_buf()).unwrap();
    let trip = service
        .create_trip(CreateTripInput {
            title: "Kyoto".into(),
            start_date: None,
            day_count: Some(2),
            currency: None,
            budget_minor: None,
            default_travel_mode: Some(TravelMode::Driving),
            distance_unit: Some(DistanceUnit::Km),
        })
        .unwrap();

    let days = service.get_trip_schedule_days(&trip.id).unwrap();
    let day1_all_day = days[0].sections[0].id.clone();
    let day1_morning = service.create_section(&days[0].id, "Morning").unwrap().id;
    let day2_all_day = days[1].sections[0].id.clone();

    let loc_a = Location {
        name: "Kyoto Station".into(),
        address: None,
        latitude: 34.985849,
        longitude: 135.758767,
    };
    let loc_b = Location {
        name: "Fushimi Inari".into(),
        address: None,
        latitude: 34.967140,
        longitude: 135.772672,
    };
    let loc_c = Location {
        name: "Kiyomizu-dera".into(),
        address: None,
        latitude: 34.994856,
        longitude: 135.785046,
    };

    // Day 1 All-Day: A (located), Note (unlocated)
    service
        .create_standalone_entry(CreateStandaloneEntryInput {
            section_id: day1_all_day.clone(),
            title: "Arrive Kyoto Station".into(),
            notes: None,
            price_min_minor: None,
            price_max_minor: None,
            category_id: None,
            location: Some(loc_a.clone()),
            travel_mode_override: None,
        })
        .unwrap();
    service
        .create_standalone_entry(CreateStandaloneEntryInput {
            section_id: day1_all_day.clone(),
            title: "Buy ICOCA card".into(),
            notes: None,
            price_min_minor: None,
            price_max_minor: None,
            category_id: None,
            location: None,
            travel_mode_override: None,
        })
        .unwrap();

    // Day 1 Morning: B (located, transit override), C (located, default driving)
    let entry_b = service
        .create_standalone_entry(CreateStandaloneEntryInput {
            section_id: day1_morning.clone(),
            title: "Fushimi Inari".into(),
            notes: None,
            price_min_minor: None,
            price_max_minor: None,
            category_id: None,
            location: Some(loc_b.clone()),
            travel_mode_override: Some(TravelMode::Transit),
        })
        .unwrap();
    let entry_c = service
        .create_standalone_entry(CreateStandaloneEntryInput {
            section_id: day1_morning.clone(),
            title: "Kiyomizu-dera".into(),
            notes: None,
            price_min_minor: None,
            price_max_minor: None,
            category_id: None,
            location: Some(loc_c.clone()),
            travel_mode_override: None,
        })
        .unwrap();

    // Day 2 All-Day: single located entry -> 0 legs (resets per day!)
    service
        .create_standalone_entry(CreateStandaloneEntryInput {
            section_id: day2_all_day,
            title: "Arashiyama".into(),
            notes: None,
            price_min_minor: None,
            price_max_minor: None,
            category_id: None,
            location: Some(loc_a.clone()),
            travel_mode_override: None,
        })
        .unwrap();

    let key_ab = RouteCacheKey::from_coords(
        loc_a.latitude,
        loc_a.longitude,
        loc_b.latitude,
        loc_b.longitude,
        TravelMode::Transit,
    );
    service.store_cached_route(key_ab, 3_100, 600).unwrap();

    let reloaded_days = service.get_trip_schedule_days(&trip.id).unwrap();
    let cached_map = service
        .load_schedule_cached_routes_map(&reloaded_days, TravelMode::Driving)
        .unwrap();
    let summaries = compute_trip_travel_summaries(&reloaded_days, TravelMode::Driving, &cached_map);

    assert_eq!(summaries.len(), 2);
    // Day 1: 2 legs (A->B crosses section, skips unlocated note, uses Transit cache; B->C uses Driving Haversine fallback)
    assert_eq!(summaries[0].leg_count, 2);
    assert_eq!(summaries[0].routed_leg_count, 1);
    assert_eq!(summaries[0].estimated_leg_count, 1);
    assert!(summaries[0].has_estimates);

    let leg_ab = &summaries[0].legs[0];
    assert_eq!(leg_ab.to_entry_id, entry_b.id);
    assert!(leg_ab.crosses_section);
    assert_eq!(leg_ab.travel_mode, TravelMode::Transit);
    assert!(leg_ab.is_mode_override);
    assert_eq!(leg_ab.distance_meters, 3_100);
    assert_eq!(leg_ab.duration_seconds, Some(600));
    assert!(!leg_ab.is_estimate);

    let leg_bc = &summaries[0].legs[1];
    assert_eq!(leg_bc.to_entry_id, entry_c.id);
    assert!(!leg_bc.crosses_section);
    assert_eq!(leg_bc.travel_mode, TravelMode::Driving);
    assert!(!leg_bc.is_mode_override);
    assert!(leg_bc.is_estimate);
    assert_eq!(leg_bc.duration_seconds, None);

    // Day 2: 0 legs
    assert_eq!(summaries[1].leg_count, 0);

    // Formatting & Apple Maps URL helpers
    assert_eq!(format_distance(20.0, DistanceUnit::Km), "Same spot");
    assert_eq!(format_distance(354.0, DistanceUnit::Km), "350 m");
    assert_eq!(format_distance(1_420.0, DistanceUnit::Km), "1.4 km");
    assert_eq!(format_distance(14_200.0, DistanceUnit::Km), "14 km");
    assert_eq!(format_distance(100.0, DistanceUnit::Mi), "350 ft");
    assert_eq!(format_distance(3_700.0, DistanceUnit::Mi), "2.3 mi");
    assert_eq!(format_distance(29_000.0, DistanceUnit::Mi), "18 mi");
    assert_eq!(format_duration(45), "< 1 min");
    assert_eq!(format_duration(840), "14 min");
    assert_eq!(format_duration(4_800), "1h 20m");
    assert_eq!(format_duration(7_200), "2h");
    assert_eq!(
        build_apple_maps_url(&loc_a),
        "https://maps.apple.com/?ll=34.985849,135.758767&q=Kyoto%20Station"
    );
}


#[test]
fn day_travel_summary_does_not_count_same_spot_as_routed() {
    let _dir = TempDir::new().unwrap();
    let service = VaultService::open(_dir.path().to_path_buf()).unwrap();
    let trip = service
        .create_trip(CreateTripInput {
            title: "Same Spot Mix".into(),
            start_date: None,
            day_count: Some(1),
            currency: None,
            budget_minor: None,
            default_travel_mode: Some(TravelMode::Walking),
            distance_unit: Some(DistanceUnit::Km),
        })
        .unwrap();
    let days = service.get_trip_schedule_days(&trip.id).unwrap();
    let sec_id = days[0].sections[0].id.clone();

    let spot_a1 = Location {
        name: "Lobby".into(),
        address: None,
        latitude: 35.71476,
        longitude: 139.79665,
    };
    let spot_a2 = Location {
        name: "Cafe Next Door".into(),
        address: None,
        latitude: 35.71480,
        longitude: 139.79668,
    };
    let spot_far = Location {
        name: "Shibuya".into(),
        address: None,
        latitude: 35.65948,
        longitude: 139.70056,
    };

    for (title, loc) in [("Lobby", spot_a1), ("Cafe", spot_a2), ("Shibuya", spot_far)] {
        service
            .create_standalone_entry(CreateStandaloneEntryInput {
                section_id: sec_id.clone(),
                title: title.into(),
                notes: None,
                price_min_minor: None,
                price_max_minor: None,
                category_id: None,
                location: Some(loc),
                travel_mode_override: None,
            })
            .unwrap();
    }

    let reloaded = service.get_trip_schedule_days(&trip.id).unwrap();
    let summary = compute_day_travel_summary(&reloaded[0], TravelMode::Walking, &std::collections::HashMap::new());
    assert_eq!(summary.leg_count, 2);
    assert!(summary.legs[0].is_same_spot);
    assert!(summary.legs[1].is_estimate);
    assert_eq!(summary.routed_leg_count, 0);
    assert_eq!(summary.estimated_leg_count, 1);
    assert!(summary.has_estimates);
}
