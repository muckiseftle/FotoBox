//! Key/value application settings, persisted in the database.
//!
//! Every user-facing configuration value goes through here so it can be edited
//! live from the web interface with no config files. Values are stored as text
//! (often JSON for structured settings).
//!
//! Two scopes share one interface: keys in [`EVENT_KEYS`] belong to the active
//! event (its design, countdown, sharing, printing, …) and are read from and
//! written to `event_settings`; everything else belongs to the box. Callers do
//! not need to know – switching the event switches all of its settings.

use crate::db::Db;
use crate::Result;

/// Well-known setting keys.
pub mod keys {
    pub const SETUP_COMPLETE: &str = "setup_complete";
    /// Name of the active event (kept in sync with the event for older code
    /// paths and the share pages).
    pub const EVENT_NAME: &str = "event_name";
    /// ULID of the event new photos go into.
    pub const ACTIVE_EVENT: &str = "active_event";
    /// Boot on which the admin last confirmed the event (see `events.rs`).
    pub const EVENT_CONFIRMED_BOOT: &str = "event_confirmed_boot";
    /// `"true"`: after every start the kiosk asks the admin which event to use.
    pub const EVENT_PROMPT: &str = "event_prompt";
    pub const LANGUAGE: &str = "language";
    /// JSON blob: `{ "primary": "#rrggbb", "logo_url": "...", ... }`
    pub const THEME: &str = "theme";
    /// JSON blob of the current chroma-key calibration ([`snap_imaging::ChromaKey`]).
    pub const CHROMA_CALIBRATION: &str = "chroma_calibration";
    /// ULID of the currently selected background (empty = none).
    pub const CHROMA_BACKGROUND: &str = "chroma_background";

    /// Selected printer name (empty = use system default / first available).
    pub const PRINTER: &str = "printer";
    /// Copies per print.
    pub const PRINT_COPIES: &str = "print_copies";
    /// CUPS media name (empty = printer default).
    pub const PRINT_MEDIA: &str = "print_media";
    /// Print brighter than on screen, in thirds of a stop.
    pub const PRINT_BRIGHTNESS: &str = "print_brightness";
    /// Steps against the blue tint of photo printers.
    pub const PRINT_WARMTH: &str = "print_warmth";
    /// `"true"` to print automatically after each capture.
    pub const AUTO_PRINT: &str = "auto_print";
    /// Maximum prints per photo (0 = unlimited).
    pub const PRINT_LIMIT: &str = "print_limit";

    // SMTP / e-mail sharing.
    pub const SMTP_HOST: &str = "smtp_host";
    pub const SMTP_PORT: &str = "smtp_port";
    pub const SMTP_USER: &str = "smtp_user";
    pub const SMTP_PASS: &str = "smtp_pass";
    pub const SMTP_FROM: &str = "smtp_from";
    pub const EMAIL_ENABLED: &str = "email_enabled";

    // Slideshow / screensaver.
    pub const SLIDESHOW_ENABLED: &str = "slideshow_enabled";
    /// Idle seconds before the slideshow starts (0 = disabled).
    pub const SLIDESHOW_IDLE: &str = "slideshow_idle";
    /// Seconds each slide is shown.
    pub const SLIDESHOW_INTERVAL: &str = "slideshow_interval";

    // Camera / capture.
    /// Countdown length in seconds before the shutter (0 = no countdown).
    pub const COUNTDOWN_SECONDS: &str = "countdown_seconds";
    /// Play a beep on each countdown tick.
    pub const COUNTDOWN_SOUND: &str = "countdown_sound";
    /// Mirror the live preview (selfie view); captured photo stays un-mirrored.
    pub const MIRROR_PREVIEW: &str = "mirror_preview";
    /// `auto` (a camera on USB first, else a webcam) or `webcam`.
    pub const CAMERA_SOURCE: &str = "camera_source";
    /// Which webcam index to use when several are present.
    pub const CAMERA_INDEX: &str = "camera_index";
    /// What the booth sets on a camera: `auto`, `camera` (nothing), `quiet`
    /// or `motion`.
    pub const CAMERA_LIGHT: &str = "camera_light";
    /// Brighter or darker photos, in thirds of a stop.
    pub const CAMERA_BRIGHTNESS: &str = "camera_brightness";
    /// Widest aperture in tenths (28 = f/2.8), or `open`.
    pub const CAMERA_APERTURE: &str = "camera_aperture";
    /// Brighten photos with dark faces.
    pub const BRIGHT_FACES: &str = "bright_faces";
    /// Live-preview mode: `live` (always), `on_demand` (only after pressing the
    /// shutter), or `off` (show the kiosk background image instead).
    pub const PREVIEW_MODE: &str = "preview_mode";

    // Kiosk (guest screen) behaviour.
    pub const KIOSK_SHOW_GALLERY: &str = "kiosk_show_gallery";
    pub const KIOSK_SHOW_PRINT: &str = "kiosk_show_print";
    pub const KIOSK_SHOW_QR: &str = "kiosk_show_qr";
    /// Auto-return to the live view after a capture, in seconds (0 = manual).
    pub const KIOSK_RESULT_SECONDS: &str = "kiosk_result_seconds";
    /// Embed the event logo in the centre of generated QR codes.
    pub const QR_LOGO: &str = "qr_logo";
    /// Allow guests to delete a photo from the gallery.
    pub const ALLOW_DELETE_GALLERY: &str = "allow_delete_gallery";
    /// Allow guests to delete the photo they just took, on the result screen.
    pub const ALLOW_DELETE_AFTER_CAPTURE: &str = "allow_delete_after_capture";
    /// Auto-return from the gallery to the kiosk after N idle seconds (0 = off).
    pub const GALLERY_IDLE_SECONDS: &str = "gallery_idle_seconds";
    /// Host/IP used to build QR/download links (empty = use the kiosk's own host).
    pub const PUBLIC_HOST: &str = "public_host";

    // Guest WiFi (hotspot + captive portal).
    /// `"true"` when the guest WiFi is switched on.
    pub const HOTSPOT_ENABLED: &str = "hotspot_enabled";
    /// Network name (SSID) of the guest WiFi.
    pub const HOTSPOT_SSID: &str = "hotspot_ssid";
    /// WPA2 password of the guest WiFi (empty = open network).
    pub const HOTSPOT_PASSWORD: &str = "hotspot_password";
    /// WiFi card for the guest WiFi (empty = the helper picks one).
    pub const HOTSPOT_IFACE: &str = "hotspot_iface";

    // AirDrop (SnapStation-OS with the snapstation-airdrop package).
    /// `"true"` when a WiFi card does AirDrop (with one card: instead of the guest WiFi).
    pub const AIRDROP_ENABLED: &str = "airdrop_enabled";
    /// Sender name the iPhones show.
    pub const AIRDROP_NAME: &str = "airdrop_name";
    /// WiFi card for AirDrop (empty = the helper picks one).
    pub const AIRDROP_IFACE: &str = "airdrop_iface";

    // Collage / multi-shot.
    /// Allow guests to take a multi-shot collage.
    pub const COLLAGE_ENABLED: &str = "collage_enabled";
    /// Layout id: `grid2x2`, `strip1x3`, `strip1x4`, `duo1x2`, `grid2x3`.
    pub const COLLAGE_LAYOUT: &str = "collage_layout";
    /// Countdown seconds before each shot of a collage.
    pub const COLLAGE_COUNTDOWN: &str = "collage_countdown";
    /// Seconds each captured shot is shown before the next countdown begins.
    pub const COLLAGE_REVIEW: &str = "collage_review";
    /// Paper colour between the shots: `white`, `black` or `brand`.
    pub const COLLAGE_PAPER: &str = "collage_paper";

    // Extras (all per event).
    /// Click sound when the photo is taken.
    pub const SHUTTER_SOUND: &str = "shutter_sound";
    /// Light the whole screen up while the photo is taken.
    pub const SCREEN_FLASH: &str = "screen_flash";
    /// Guests pick the countdown (3 / 5 / 10 s) themselves.
    pub const TIMER_CHOICE: &str = "timer_choice";
    /// Guests pick a photo look themselves.
    pub const FILTER_CHOICE: &str = "filter_choice";
    /// Look of every photo: `none`, `bw`, `sepia`, `warm`, `cool`.
    pub const PHOTO_FILTER: &str = "photo_filter";
    /// Put the event's frame on every photo.
    pub const FRAME_ENABLED: &str = "frame_enabled";
    /// Line under the shutter (empty = built-in text).
    pub const START_TEXT: &str = "start_text";
    /// Guests may print up to this many copies at once.
    pub const PRINT_MAX_COPIES: &str = "print_max_copies";
    pub const SLIDESHOW_RANDOM: &str = "slideshow_random";
    pub const SLIDESHOW_TITLE: &str = "slideshow_title";
    /// The AirDrop window closes itself after N idle seconds.
    pub const AIRDROP_SECONDS: &str = "airdrop_seconds";

    // Image files of the design (names inside `branding/`).
    pub const LOGO_FILE: &str = "logo_file";
    pub const KIOSK_BG_FILE: &str = "kiosk_bg_file";
    pub const FRAME_FILE: &str = "frame_file";

    // Network export of one event (never copied to other events).
    pub const EXPORT_TOKEN: &str = "export_token";
    /// Unix time the export link ends (0 = until switched off).
    pub const EXPORT_UNTIL: &str = "export_until";

    // Operating the box.
    /// On-screen keyboard: `auto` (after touch), `on`, `off`.
    pub const KEYBOARD_MODE: &str = "keyboard_mode";
    /// Size of texts and buttons on the box: `normal`, `large`, `xlarge`.
    pub const UI_SCALE: &str = "ui_scale";
    /// Hide the mouse pointer on the box after N seconds at rest (0 = never).
    pub const POINTER_HIDE_SECONDS: &str = "pointer_hide_seconds";
    /// Lock the admin after N idle minutes (0 = never).
    pub const ADMIN_LOCK_MINUTES: &str = "admin_lock_minutes";
}

/// Settings that belong to the active event.
pub const EVENT_KEYS: &[&str] = &[
    keys::LANGUAGE,
    keys::THEME,
    keys::CHROMA_CALIBRATION,
    keys::CHROMA_BACKGROUND,
    keys::PRINT_COPIES,
    keys::AUTO_PRINT,
    keys::PRINT_LIMIT,
    keys::PRINT_MAX_COPIES,
    keys::EMAIL_ENABLED,
    keys::SLIDESHOW_ENABLED,
    keys::SLIDESHOW_IDLE,
    keys::SLIDESHOW_INTERVAL,
    keys::SLIDESHOW_RANDOM,
    keys::SLIDESHOW_TITLE,
    keys::COUNTDOWN_SECONDS,
    keys::COUNTDOWN_SOUND,
    keys::SHUTTER_SOUND,
    keys::SCREEN_FLASH,
    keys::TIMER_CHOICE,
    keys::FILTER_CHOICE,
    keys::PHOTO_FILTER,
    keys::FRAME_ENABLED,
    keys::START_TEXT,
    keys::MIRROR_PREVIEW,
    keys::PREVIEW_MODE,
    keys::KIOSK_SHOW_GALLERY,
    keys::KIOSK_SHOW_PRINT,
    keys::KIOSK_SHOW_QR,
    keys::KIOSK_RESULT_SECONDS,
    keys::QR_LOGO,
    keys::ALLOW_DELETE_GALLERY,
    keys::ALLOW_DELETE_AFTER_CAPTURE,
    keys::GALLERY_IDLE_SECONDS,
    keys::HOTSPOT_ENABLED,
    keys::HOTSPOT_SSID,
    keys::HOTSPOT_PASSWORD,
    keys::AIRDROP_ENABLED,
    keys::AIRDROP_NAME,
    keys::AIRDROP_SECONDS,
    keys::COLLAGE_ENABLED,
    keys::COLLAGE_LAYOUT,
    keys::COLLAGE_COUNTDOWN,
    keys::COLLAGE_REVIEW,
    keys::COLLAGE_PAPER,
    keys::LOGO_FILE,
    keys::KIOSK_BG_FILE,
    keys::FRAME_FILE,
];

fn is_event_key(key: &str) -> bool {
    EVENT_KEYS.contains(&key)
}

/// Fetch a raw setting value, if present (event settings: of the active event).
pub async fn get(db: &Db, key: &str) -> Result<Option<String>> {
    if is_event_key(key) {
        let row: Option<(String,)> = sqlx::query_as(
            "SELECT value FROM event_settings
             WHERE key = ? AND event_ulid = (SELECT value FROM settings WHERE key = 'active_event')",
        )
        .bind(key)
        .fetch_optional(db)
        .await?;
        if let Some((value,)) = row {
            return Ok(Some(value));
        }
    }
    let row: Option<(String,)> = sqlx::query_as("SELECT value FROM settings WHERE key = ?")
        .bind(key)
        .fetch_optional(db)
        .await?;
    Ok(row.map(|r| r.0))
}

/// Fetch a setting value or a provided default.
pub async fn get_or(db: &Db, key: &str, default: &str) -> Result<String> {
    Ok(get(db, key).await?.unwrap_or_else(|| default.to_string()))
}

/// Insert or update a setting value (event settings: of the active event).
pub async fn set(db: &Db, key: &str, value: &str) -> Result<()> {
    if is_event_key(key) {
        if let Some(event) = get(db, keys::ACTIVE_EVENT).await? {
            return event_set(db, &event, key, value).await;
        }
    }
    sqlx::query(
        "INSERT INTO settings (key, value, updated_at) VALUES (?, ?, datetime('now'))
         ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = datetime('now')",
    )
    .bind(key)
    .bind(value)
    .execute(db)
    .await?;
    Ok(())
}

/// Read a value stored for one particular event.
pub async fn event_get(db: &Db, event_ulid: &str, key: &str) -> Result<Option<String>> {
    let row: Option<(String,)> =
        sqlx::query_as("SELECT value FROM event_settings WHERE event_ulid = ? AND key = ?")
            .bind(event_ulid)
            .bind(key)
            .fetch_optional(db)
            .await?;
    Ok(row.map(|r| r.0))
}

/// Store a value for one particular event.
pub async fn event_set(db: &Db, event_ulid: &str, key: &str, value: &str) -> Result<()> {
    sqlx::query(
        "INSERT INTO event_settings (event_ulid, key, value, updated_at)
         VALUES (?, ?, ?, datetime('now'))
         ON CONFLICT(event_ulid, key)
         DO UPDATE SET value = excluded.value, updated_at = datetime('now')",
    )
    .bind(event_ulid)
    .bind(key)
    .bind(value)
    .execute(db)
    .await?;
    Ok(())
}

/// The event whose value for `key` is `value` (e.g. an export token).
pub async fn event_with(db: &Db, key: &str, value: &str) -> Result<Option<String>> {
    let row: Option<(String,)> =
        sqlx::query_as("SELECT event_ulid FROM event_settings WHERE key = ? AND value = ?")
            .bind(key)
            .bind(value)
            .fetch_optional(db)
            .await?;
    Ok(row.map(|r| r.0))
}

/// Give a new event the design and settings of another one. The export link
/// stays with the original.
pub async fn event_copy(db: &Db, from_ulid: &str, to_ulid: &str) -> Result<()> {
    sqlx::query(
        "INSERT OR REPLACE INTO event_settings (event_ulid, key, value)
         SELECT ?, key, value FROM event_settings
         WHERE event_ulid = ? AND key NOT IN ('export_token', 'export_until')",
    )
    .bind(to_ulid)
    .bind(from_ulid)
    .execute(db)
    .await?;
    Ok(())
}

/// Move event settings from before the first event existed into that event.
pub async fn adopt_global(db: &Db, event_ulid: &str) -> Result<()> {
    for key in EVENT_KEYS {
        let row: Option<(String,)> =
            sqlx::query_as("DELETE FROM settings WHERE key = ? RETURNING value")
                .bind(key)
                .fetch_optional(db)
                .await?;
        if let Some((value,)) = row {
            event_set(db, event_ulid, key, &value).await?;
        }
    }
    Ok(())
}

/// Whether any event uses `value` for `key` (e.g. a design file).
pub async fn event_uses(db: &Db, key: &str, value: &str) -> Result<bool> {
    Ok(event_with(db, key, value).await?.is_some())
}

/// Whether the first-run setup wizard has been completed.
pub async fn is_setup_complete(db: &Db) -> Result<bool> {
    Ok(get(db, keys::SETUP_COMPLETE).await?.as_deref() == Some("true"))
}
