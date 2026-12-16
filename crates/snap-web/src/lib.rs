//! Axum web layer for SnapStation: REST API, MJPEG live-view stream and the
//! embedded PWA frontend, all served from a single process.

mod airdrop;
mod api;
mod assets;
mod auth;
mod branding;
mod camera;
mod chroma;
mod collage;
mod comfort;
mod drives;
mod error;
mod events;
mod hotspot;
mod kiosk;
mod network;
mod print;
mod share;
mod state;
mod stream;
mod update;
mod wifi;
mod zipstore;

pub use state::AppState;

use axum::extract::Request;
use axum::http::HeaderValue;
use axum::middleware::Next;
use axum::response::Response;
use axum::routing::{get, post};
use axum::Router;
use snap_camera::CameraHandle;
use snap_core::{Config, Db};
use snap_print::PrintService;
use std::net::SocketAddr;
use std::sync::Arc;
use tower_http::compression::predicate::{DefaultPredicate, NotForContentType, Predicate};
use tower_http::compression::CompressionLayer;
use tower_http::trace::TraceLayer;

/// Add hardening headers to every response. No `Strict-Transport-Security`
/// (the booth runs over plain HTTP on the LAN). The CSP keeps `'unsafe-inline'`
/// because the share/download page renders a small inline script; all app DOM
/// is built without `innerHTML`, so the residual XSS surface is minimal.
async fn security_headers(req: Request, next: Next) -> Response {
    let mut res = next.run(req).await;
    let h = res.headers_mut();
    h.insert(
        "X-Content-Type-Options",
        HeaderValue::from_static("nosniff"),
    );
    h.insert("X-Frame-Options", HeaderValue::from_static("DENY"));
    h.insert("Referrer-Policy", HeaderValue::from_static("no-referrer"));
    h.insert(
        "Permissions-Policy",
        HeaderValue::from_static("camera=(), microphone=(), geolocation=()"),
    );
    h.insert(
        "Content-Security-Policy",
        HeaderValue::from_static(
            "default-src 'self'; img-src 'self' data: blob:; \
             style-src 'self' 'unsafe-inline'; script-src 'self' 'unsafe-inline'; \
             connect-src 'self'; object-src 'none'; base-uri 'self'; frame-ancestors 'none'",
        ),
    );
    res
}

/// Returns the running SnapStation version (re-exported from `snap-core`).
pub fn version() -> &'static str {
    snap_core::VERSION
}

/// Build the full application router from a constructed [`AppState`].
pub fn router(state: AppState) -> Router {
    let api = Router::new()
        .route("/health", get(api::health))
        .route("/login", post(auth::login))
        .route("/logout", post(auth::logout))
        .route("/auth", get(auth::auth_status))
        .route("/status", get(api::status))
        .route("/camera", get(camera::get_camera).post(camera::set_camera))
        .route("/camera/detect", post(camera::detect_camera))
        .route("/kiosk", get(kiosk::get_kiosk).post(kiosk::set_kiosk))
        .route(
            "/network",
            get(network::get_network).post(network::set_network),
        )
        .route(
            "/collage",
            get(collage::get_collage).post(collage::set_collage),
        )
        .route("/collage/compose", post(collage::compose))
        .route("/photos", get(api::list_photos))
        .route("/photos/{token}", axum::routing::delete(api::delete_photo))
        .route("/capture", post(api::capture))
        .route("/preview/stream", get(stream::preview_stream))
        .route("/setup", get(api::setup_status).post(api::setup_submit))
        .route("/chroma", get(chroma::get_chroma).put(chroma::put_chroma))
        .route("/chroma/calibrate", post(chroma::calibrate))
        .route("/chroma/preview", post(chroma::preview))
        .route("/chroma/background", post(chroma::select_background))
        .route("/printers", get(print::printers))
        .route("/print", post(print::print_photo))
        .route("/print/jobs", get(print::jobs))
        .route(
            "/print/settings",
            get(print::get_settings).post(print::set_settings),
        )
        .route(
            "/backgrounds",
            get(chroma::list_backgrounds).post(chroma::upload_background),
        )
        .route(
            "/backgrounds/{ulid}",
            axum::routing::delete(chroma::delete_background),
        )
        .route("/qr", get(share::qr))
        .route(
            "/hotspot",
            get(hotspot::get_hotspot).post(hotspot::set_hotspot),
        )
        .route("/hotspot/settings", get(hotspot::get_settings))
        .route("/hotspot/qr", get(hotspot::qr))
        .route("/hotspot/pairing", get(hotspot::pairing_status))
        .route("/hotspot/arrivals", get(hotspot::arrival_log))
        .route("/airdrop", get(airdrop::status))
        .route("/airdrop/look", post(airdrop::look))
        .route("/airdrop/send", post(airdrop::send))
        .route("/airdrop/cancel", post(airdrop::cancel))
        .route("/airdrop/diagnose", get(airdrop::diagnose))
        .route("/share/email", post(share::share_email))
        .route(
            "/email/settings",
            get(share::get_email_settings).post(share::set_email_settings),
        )
        .route("/theme", get(branding::get_theme).put(branding::put_theme))
        .route("/branding/logo", post(branding::upload_logo))
        .route("/branding/kiosk-bg", post(branding::upload_kiosk_bg))
        .route(
            "/comfort",
            get(comfort::get_comfort).post(comfort::set_comfort),
        )
        .route("/events", get(events::list).post(events::create))
        .route("/events/current", get(events::current))
        .route("/events/confirm", post(events::confirm_current))
        .route("/events/prompt", post(events::set_prompt))
        .route("/events/export", get(events::export_status))
        .route(
            "/events/{ulid}",
            axum::routing::put(events::rename).delete(events::delete),
        )
        .route("/events/{ulid}/activate", post(events::activate))
        .route("/events/{ulid}/export", post(events::export_to_drive))
        .route("/events/{ulid}/export.zip", get(events::download))
        .route("/drives", get(events::list_drives))
        .route("/drives/eject", post(events::eject_drive))
        .route("/admin/password", post(api::change_password))
        .route("/network/wifi", get(wifi::overview))
        .route("/network/wifi/scan", get(wifi::scan))
        .route("/network/wifi/connect", post(wifi::connect))
        .route("/network/wifi/disconnect", post(wifi::disconnect))
        .route("/network/roles", post(wifi::set_roles))
        .route("/update/check", get(update::check))
        .route("/update/apply", post(update::apply))
        // Allow image uploads (backgrounds, logos) larger than the 2 MB default.
        .layer(axum::extract::DefaultBodyLimit::max(25 * 1024 * 1024));

    Router::new()
        .nest("/api", api)
        .route("/p/{token}", get(api::photo_file))
        .route("/p/{token}/thumb", get(api::thumb_file))
        .route("/bg/{ulid}", get(chroma::background_file))
        .route("/branding/logo", get(branding::logo_file))
        .route("/branding/kiosk-bg", get(branding::kiosk_bg_file))
        .route("/d/{token}", get(share::download_page))
        .route("/portal", get(hotspot::portal_page))
        .route("/portal/latest", get(hotspot::portal_latest))
        .route("/portal/claim", post(hotspot::portal_claim))
        .route("/portal/download/{token}", get(hotspot::portal_download))
        .with_state(state.clone())
        .fallback(assets::static_handler)
        // Guest-WiFi captive portal: phones' connectivity checks → /portal.
        .layer(axum::middleware::from_fn_with_state(
            state,
            hotspot::captive_portal,
        ))
        .layer(axum::middleware::from_fn(security_headers))
        // Never compress the live view (the encoder would hold frames back
        // until its buffer fills) or archives that are already compressed.
        .layer(
            CompressionLayer::new().compress_when(
                DefaultPredicate::new()
                    .and(NotForContentType::const_new("multipart/"))
                    .and(NotForContentType::const_new("application/zip")),
            ),
        )
        .layer(TraceLayer::new_for_http())
}

/// Bind and serve the application until shutdown.
pub async fn serve(
    db: Db,
    camera: CameraHandle,
    printer: Arc<PrintService>,
    config: Arc<Config>,
) -> std::io::Result<()> {
    let bind = config.bind;
    let state = AppState {
        db,
        camera,
        printer,
        config,
        sessions: std::sync::Arc::new(std::sync::Mutex::new(state::SessionStore::default())),
    };

    // Make sure there is an active event and that photos from before events
    // existed belong to it.
    if let Err(e) = events::active(&state).await {
        tracing::warn!("could not prepare the active event: {}", e.message);
    }
    // Background retry of any queued e-mails.
    tokio::spawn(share::process_queue(state.clone()));
    // AirDrop engine (only on SnapStation-OS with the snapstation-airdrop package).
    tokio::spawn(airdrop::supervise(state.clone()));

    let app = router(state);
    let listener = tokio::net::TcpListener::bind(bind).await?;
    tracing::info!("SnapStation listening on http://{bind}");
    // `into_make_service_with_connect_info` exposes the peer address to handlers
    // (needed by the login brute-force limiter via `ConnectInfo<SocketAddr>`).
    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .await
}
