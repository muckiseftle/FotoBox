-- Every event has its own design and settings. `settings` keeps what belongs to
-- the box itself (printer, WiFi cards, mail account, …) and stays the fallback.
CREATE TABLE IF NOT EXISTS event_settings (
    event_ulid TEXT NOT NULL REFERENCES sessions(ulid) ON DELETE CASCADE,
    key        TEXT NOT NULL,
    value      TEXT NOT NULL,
    updated_at TEXT NOT NULL DEFAULT (datetime('now')),
    PRIMARY KEY (event_ulid, key)
);

-- Boxes that never picked their own colours get the new house colours.
UPDATE settings
   SET value = replace(replace(value, '"primary":"#0ea5e9"', '"primary":"#ffd447"'),
                       '"background":"#0b0f17"', '"background":"#17131f"')
 WHERE key = 'theme'
   AND value LIKE '%"primary":"#0ea5e9"%' AND value LIKE '%"background":"#0b0f17"%';

-- The settings so far applied to all events: hand each event its own copy.
INSERT OR IGNORE INTO event_settings (event_ulid, key, value)
SELECT s.ulid, k.key, k.value
  FROM sessions s, settings k
 WHERE k.key IN (
    'language', 'theme', 'chroma_calibration', 'chroma_background',
    'print_copies', 'auto_print', 'print_limit', 'email_enabled',
    'slideshow_enabled', 'slideshow_idle', 'slideshow_interval',
    'countdown_seconds', 'countdown_sound', 'mirror_preview', 'preview_mode',
    'kiosk_show_gallery', 'kiosk_show_print', 'kiosk_show_qr', 'kiosk_result_seconds',
    'qr_logo', 'allow_delete_gallery', 'allow_delete_after_capture', 'gallery_idle_seconds',
    'hotspot_enabled', 'hotspot_ssid', 'hotspot_password', 'airdrop_enabled', 'airdrop_name',
    'collage_enabled', 'collage_layout', 'collage_countdown', 'collage_review');

DELETE FROM settings
 WHERE EXISTS (SELECT 1 FROM sessions)
   AND key IN (
    'language', 'theme', 'chroma_calibration', 'chroma_background',
    'print_copies', 'auto_print', 'print_limit', 'email_enabled',
    'slideshow_enabled', 'slideshow_idle', 'slideshow_interval',
    'countdown_seconds', 'countdown_sound', 'mirror_preview', 'preview_mode',
    'kiosk_show_gallery', 'kiosk_show_print', 'kiosk_show_qr', 'kiosk_result_seconds',
    'qr_logo', 'allow_delete_gallery', 'allow_delete_after_capture', 'gallery_idle_seconds',
    'hotspot_enabled', 'hotspot_ssid', 'hotspot_password', 'airdrop_enabled', 'airdrop_name',
    'collage_enabled', 'collage_layout', 'collage_countdown', 'collage_review');
