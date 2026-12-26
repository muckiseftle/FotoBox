//! Integration test exercising migrations and the photo/settings queries
//! against a real temporary SQLite database.

use snap_core::{
    db,
    models::{Event, NewPhoto, Photo},
    settings,
};

#[tokio::test]
async fn migrate_settings_and_photos_roundtrip() {
    let dir = tempfile::tempdir().unwrap();
    let pool = db::connect(&dir.path().join("test.db")).await.unwrap();

    // Settings round-trip (upsert semantics).
    settings::set(&pool, settings::keys::EVENT_NAME, "Hochzeit")
        .await
        .unwrap();
    settings::set(&pool, settings::keys::EVENT_NAME, "Geburtstag")
        .await
        .unwrap();
    assert_eq!(
        settings::get_or(&pool, settings::keys::EVENT_NAME, "?")
            .await
            .unwrap(),
        "Geburtstag"
    );
    assert!(!settings::is_setup_complete(&pool).await.unwrap());

    // Insert a photo and read it back through each query path.
    let inserted = Photo::insert(
        &pool,
        NewPhoto {
            session_id: None,
            original_path: "photos/2026/a.jpg".into(),
            thumb_path: Some("photos/2026/a_thumb.jpg".into()),
            width: Some(6000),
            height: Some(4000),
            kind: "single".into(),
        },
    )
    .await
    .unwrap();

    assert_eq!(inserted.ulid.len(), 26);
    assert_eq!(inserted.token.len(), 24);

    let listed = Photo::list(&pool, 10, 0).await.unwrap();
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].id, inserted.id);

    let by_token = Photo::by_token(&pool, &inserted.token).await.unwrap();
    assert_eq!(by_token.original_path, "photos/2026/a.jpg");

    assert_eq!(Photo::count(&pool).await.unwrap(), 1);
    assert!(matches!(
        Photo::by_token(&pool, "does-not-exist").await,
        Err(snap_core::Error::NotFound)
    ));
}

/// Each event keeps its own design and settings; box settings are shared.
#[tokio::test]
async fn settings_belong_to_the_active_event() {
    use settings::keys;
    let dir = tempfile::tempdir().unwrap();
    let pool = db::connect(&dir.path().join("test.db")).await.unwrap();
    let get = |k: &'static str| {
        let pool = pool.clone();
        async move { settings::get_or(&pool, k, "-").await.unwrap() }
    };

    let a = Event::create(&pool, "Hochzeit").await.unwrap();
    let b = Event::create(&pool, "Firmenfeier").await.unwrap();
    settings::set(&pool, keys::ACTIVE_EVENT, &a.ulid)
        .await
        .unwrap();
    settings::set(&pool, keys::COUNTDOWN_SECONDS, "5")
        .await
        .unwrap();
    settings::set(&pool, keys::PRINTER, "Selphy").await.unwrap();
    settings::event_set(&pool, &a.ulid, keys::EXPORT_TOKEN, "geheim")
        .await
        .unwrap();

    settings::set(&pool, keys::ACTIVE_EVENT, &b.ulid)
        .await
        .unwrap();
    assert_eq!(get(keys::COUNTDOWN_SECONDS).await, "-");
    assert_eq!(get(keys::PRINTER).await, "Selphy");

    settings::event_copy(&pool, &a.ulid, &b.ulid).await.unwrap();
    assert_eq!(get(keys::COUNTDOWN_SECONDS).await, "5");
    settings::set(&pool, keys::COUNTDOWN_SECONDS, "10")
        .await
        .unwrap();
    assert_eq!(
        settings::event_with(&pool, keys::EXPORT_TOKEN, "geheim")
            .await
            .unwrap(),
        Some(a.ulid.clone())
    );

    settings::set(&pool, keys::ACTIVE_EVENT, &a.ulid)
        .await
        .unwrap();
    assert_eq!(get(keys::COUNTDOWN_SECONDS).await, "5");

    Event::delete(&pool, b.id).await.unwrap();
    assert!(settings::event_get(&pool, &b.ulid, keys::COUNTDOWN_SECONDS)
        .await
        .unwrap()
        .is_none());
}
