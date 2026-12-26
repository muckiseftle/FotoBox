//! Database models and the queries that operate on them.

use crate::db::Db;
use crate::{ids, Result};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

/// A captured photo (single shot, collage or animated GIF).
#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct Photo {
    pub id: i64,
    pub ulid: String,
    /// Unguessable share/download token.
    pub token: String,
    pub session_id: Option<i64>,
    pub original_path: String,
    pub thumb_path: Option<String>,
    pub width: Option<i64>,
    pub height: Option<i64>,
    /// `single` | `collage` | `gif`
    pub kind: String,
    pub created_at: String,
}

/// Fields required to record a freshly captured photo.
#[derive(Debug, Clone)]
pub struct NewPhoto {
    pub session_id: Option<i64>,
    pub original_path: String,
    pub thumb_path: Option<String>,
    pub width: Option<i64>,
    pub height: Option<i64>,
    pub kind: String,
}

impl Photo {
    /// Insert a new photo, assigning a fresh ULID and share token.
    pub async fn insert(db: &Db, new: NewPhoto) -> Result<Photo> {
        let ulid = ids::new_ulid();
        let token = ids::new_token();
        let photo: Photo = sqlx::query_as(
            "INSERT INTO photos
               (ulid, token, session_id, original_path, thumb_path, width, height, kind)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?)
             RETURNING *",
        )
        .bind(&ulid)
        .bind(&token)
        .bind(new.session_id)
        .bind(&new.original_path)
        .bind(&new.thumb_path)
        .bind(new.width)
        .bind(new.height)
        .bind(&new.kind)
        .fetch_one(db)
        .await?;
        Ok(photo)
    }

    /// Most recent photos first, paginated.
    pub async fn list(db: &Db, limit: i64, offset: i64) -> Result<Vec<Photo>> {
        let rows: Vec<Photo> = sqlx::query_as(
            "SELECT * FROM photos ORDER BY created_at DESC, id DESC LIMIT ? OFFSET ?",
        )
        .bind(limit)
        .bind(offset)
        .fetch_all(db)
        .await?;
        Ok(rows)
    }

    /// Look up a photo by its public share token.
    pub async fn by_token(db: &Db, token: &str) -> Result<Photo> {
        let row: Option<Photo> = sqlx::query_as("SELECT * FROM photos WHERE token = ?")
            .bind(token)
            .fetch_optional(db)
            .await?;
        row.ok_or(crate::Error::NotFound)
    }

    /// Photos of one event, most recent first, paginated.
    pub async fn list_event(db: &Db, event_id: i64, limit: i64, offset: i64) -> Result<Vec<Photo>> {
        Ok(sqlx::query_as(
            "SELECT * FROM photos WHERE session_id = ?
             ORDER BY created_at DESC, id DESC LIMIT ? OFFSET ?",
        )
        .bind(event_id)
        .bind(limit)
        .bind(offset)
        .fetch_all(db)
        .await?)
    }

    /// All photos of one event in the order they were taken (for exports).
    pub async fn all_of_event(db: &Db, event_id: i64) -> Result<Vec<Photo>> {
        Ok(
            sqlx::query_as("SELECT * FROM photos WHERE session_id = ? ORDER BY created_at, id")
                .bind(event_id)
                .fetch_all(db)
                .await?,
        )
    }

    /// Number of photos in one event.
    pub async fn count_event(db: &Db, event_id: i64) -> Result<i64> {
        let (n,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM photos WHERE session_id = ?")
            .bind(event_id)
            .fetch_one(db)
            .await?;
        Ok(n)
    }

    /// Total number of photos.
    pub async fn count(db: &Db) -> Result<i64> {
        let (n,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM photos")
            .fetch_one(db)
            .await?;
        Ok(n)
    }

    /// Delete a photo row by token, returning the removed photo (so the caller
    /// can unlink its files). Errors with `NotFound` if the token is unknown.
    pub async fn delete_by_token(db: &Db, token: &str) -> Result<Photo> {
        let photo = Self::by_token(db, token).await?;
        sqlx::query("DELETE FROM photos WHERE id = ?")
            .bind(photo.id)
            .execute(db)
            .await?;
        Ok(photo)
    }
}

/// An event (wedding, party, …): every photo belongs to exactly one. Stored in
/// the `sessions` table of the original schema.
#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct Event {
    #[serde(skip)]
    pub id: i64,
    pub ulid: String,
    pub name: String,
    pub created_at: String,
}

/// An event with its photo statistics, for the admin list.
#[derive(Debug, Clone, Serialize, FromRow)]
pub struct EventSummary {
    #[serde(skip)]
    pub id: i64,
    pub ulid: String,
    pub name: String,
    pub created_at: String,
    pub photo_count: i64,
    /// When the newest photo was taken (`None` = no photos yet).
    pub last_photo_at: Option<String>,
}

impl Event {
    pub async fn create(db: &Db, name: &str) -> Result<Event> {
        Ok(
            sqlx::query_as("INSERT INTO sessions (ulid, name) VALUES (?, ?) RETURNING *")
                .bind(ids::new_ulid())
                .bind(name)
                .fetch_one(db)
                .await?,
        )
    }

    pub async fn by_ulid(db: &Db, ulid: &str) -> Result<Event> {
        let row: Option<Event> = sqlx::query_as("SELECT * FROM sessions WHERE ulid = ?")
            .bind(ulid)
            .fetch_optional(db)
            .await?;
        row.ok_or(crate::Error::NotFound)
    }

    /// The most recently created event, if any.
    pub async fn newest(db: &Db) -> Result<Option<Event>> {
        Ok(
            sqlx::query_as("SELECT * FROM sessions ORDER BY created_at DESC, id DESC LIMIT 1")
                .fetch_optional(db)
                .await?,
        )
    }

    /// All events, newest first, with photo statistics.
    pub async fn list(db: &Db) -> Result<Vec<EventSummary>> {
        Ok(sqlx::query_as(
            "SELECT s.id, s.ulid, s.name, s.created_at,
                    COUNT(p.id) AS photo_count, MAX(p.created_at) AS last_photo_at
             FROM sessions s LEFT JOIN photos p ON p.session_id = s.id
             GROUP BY s.id
             ORDER BY s.created_at DESC, s.id DESC",
        )
        .fetch_all(db)
        .await?)
    }

    pub async fn rename(db: &Db, id: i64, name: &str) -> Result<()> {
        sqlx::query("UPDATE sessions SET name = ? WHERE id = ?")
            .bind(name)
            .bind(id)
            .execute(db)
            .await?;
        Ok(())
    }

    /// Give photos without an event (taken before events existed) to `id`.
    pub async fn adopt_orphans(db: &Db, id: i64) -> Result<u64> {
        Ok(
            sqlx::query("UPDATE photos SET session_id = ? WHERE session_id IS NULL")
                .bind(id)
                .execute(db)
                .await?
                .rows_affected(),
        )
    }

    /// Delete the event and its photo rows; returns the removed photos so the
    /// caller can delete their files.
    pub async fn delete(db: &Db, id: i64) -> Result<Vec<Photo>> {
        let mut tx = db.begin().await?;
        let photos: Vec<Photo> = sqlx::query_as("SELECT * FROM photos WHERE session_id = ?")
            .bind(id)
            .fetch_all(&mut *tx)
            .await?;
        sqlx::query("DELETE FROM photos WHERE session_id = ?")
            .bind(id)
            .execute(&mut *tx)
            .await?;
        sqlx::query("DELETE FROM sessions WHERE id = ?")
            .bind(id)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(photos)
    }
}

/// A background image available for chroma-key compositing.
#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct Background {
    pub id: i64,
    pub ulid: String,
    pub name: String,
    /// Path relative to the data directory.
    pub path: String,
    pub created_at: String,
}

impl Background {
    pub async fn insert(db: &Db, name: &str, path: &str) -> Result<Background> {
        let ulid = ids::new_ulid();
        let bg: Background = sqlx::query_as(
            "INSERT INTO backgrounds (ulid, name, path) VALUES (?, ?, ?) RETURNING *",
        )
        .bind(&ulid)
        .bind(name)
        .bind(path)
        .fetch_one(db)
        .await?;
        Ok(bg)
    }

    pub async fn list(db: &Db) -> Result<Vec<Background>> {
        Ok(
            sqlx::query_as("SELECT * FROM backgrounds ORDER BY created_at DESC, id DESC")
                .fetch_all(db)
                .await?,
        )
    }

    pub async fn by_ulid(db: &Db, ulid: &str) -> Result<Background> {
        let row: Option<Background> = sqlx::query_as("SELECT * FROM backgrounds WHERE ulid = ?")
            .bind(ulid)
            .fetch_optional(db)
            .await?;
        row.ok_or(crate::Error::NotFound)
    }

    /// Delete the row and return its stored path (so the caller can remove the file).
    pub async fn delete(db: &Db, ulid: &str) -> Result<String> {
        let bg = Self::by_ulid(db, ulid).await?;
        sqlx::query("DELETE FROM backgrounds WHERE ulid = ?")
            .bind(ulid)
            .execute(db)
            .await?;
        Ok(bg.path)
    }
}

/// A print job and its current status, joined with the photo's share token so
/// the admin queue can show a thumbnail.
#[derive(Debug, Clone, Serialize, FromRow)]
pub struct PrintJobView {
    pub id: i64,
    pub printer: String,
    pub job_ref: Option<String>,
    pub status: String,
    pub message: Option<String>,
    pub created_at: String,
    pub token: Option<String>,
}

/// Print-job persistence.
pub mod print_jobs {
    use super::*;

    /// Record a new print job; returns its id.
    pub async fn insert(
        db: &Db,
        photo_id: i64,
        printer: &str,
        job_ref: Option<&str>,
        status: &str,
        message: Option<&str>,
    ) -> Result<i64> {
        let (id,): (i64,) = sqlx::query_as(
            "INSERT INTO print_jobs (photo_id, printer, job_ref, status, message)
             VALUES (?, ?, ?, ?, ?) RETURNING id",
        )
        .bind(photo_id)
        .bind(printer)
        .bind(job_ref)
        .bind(status)
        .bind(message)
        .fetch_one(db)
        .await?;
        Ok(id)
    }

    pub async fn update_status(
        db: &Db,
        id: i64,
        status: &str,
        message: Option<&str>,
    ) -> Result<()> {
        sqlx::query("UPDATE print_jobs SET status = ?, message = ? WHERE id = ?")
            .bind(status)
            .bind(message)
            .bind(id)
            .execute(db)
            .await?;
        Ok(())
    }

    /// Set the outcome of a job that has none yet.
    pub async fn finish(db: &Db, id: i64, status: &str, message: Option<&str>) -> Result<()> {
        sqlx::query(
            "UPDATE print_jobs SET status = ?, message = ?
             WHERE id = ? AND status IN ('queued', 'printing')",
        )
        .bind(status)
        .bind(message)
        .bind(id)
        .execute(db)
        .await?;
        Ok(())
    }

    /// None of the open jobs will be printed any more. Returns their references.
    pub async fn give_up(db: &Db, message: &str) -> Result<Vec<String>> {
        let rows: Vec<(Option<String>,)> = sqlx::query_as(
            "UPDATE print_jobs SET status = 'error', message = ?
             WHERE status IN ('queued', 'printing') RETURNING job_ref",
        )
        .bind(message)
        .fetch_all(db)
        .await?;
        Ok(rows.into_iter().filter_map(|(r,)| r).collect())
    }

    /// Status and message of one job.
    pub async fn outcome(db: &Db, id: i64) -> Result<(String, Option<String>)> {
        let row = sqlx::query_as("SELECT status, message FROM print_jobs WHERE id = ?")
            .bind(id)
            .fetch_optional(db)
            .await?;
        row.ok_or(crate::Error::NotFound)
    }

    /// Whether this photo waits or prints right now.
    pub async fn is_open(db: &Db, photo_id: i64) -> Result<bool> {
        let (n,): (i64,) = sqlx::query_as(
            "SELECT COUNT(*) FROM print_jobs
             WHERE photo_id = ? AND status IN ('queued', 'printing')",
        )
        .bind(photo_id)
        .fetch_one(db)
        .await?;
        Ok(n > 0)
    }

    /// Number of non-errored prints already made for a photo (for print limits).
    pub async fn count_for_photo(db: &Db, photo_id: i64) -> Result<i64> {
        let (n,): (i64,) = sqlx::query_as(
            "SELECT COUNT(*) FROM print_jobs WHERE photo_id = ? AND status != 'error'",
        )
        .bind(photo_id)
        .fetch_one(db)
        .await?;
        Ok(n)
    }

    /// Recent jobs (newest first) for the admin queue.
    pub async fn recent(db: &Db, limit: i64) -> Result<Vec<PrintJobView>> {
        Ok(sqlx::query_as(
            "SELECT j.id, j.printer, j.job_ref, j.status, j.message, j.created_at, p.token
             FROM print_jobs j
             LEFT JOIN photos p ON p.id = j.photo_id
             ORDER BY j.created_at DESC, j.id DESC
             LIMIT ?",
        )
        .bind(limit)
        .fetch_all(db)
        .await?)
    }
}

/// Offline-friendly queue of outgoing share e-mails.
pub mod email_queue {
    use super::*;

    /// Add a failed/pending send to the queue.
    pub async fn enqueue(db: &Db, token: &str, to_addr: &str, error: &str) -> Result<()> {
        sqlx::query(
            "INSERT INTO email_queue (token, to_addr, status, error) VALUES (?, ?, 'pending', ?)",
        )
        .bind(token)
        .bind(to_addr)
        .bind(error)
        .execute(db)
        .await?;
        Ok(())
    }

    /// Up to `limit` pending entries as `(id, token, to_addr)`.
    pub async fn pending(db: &Db, limit: i64) -> Result<Vec<(i64, String, String)>> {
        Ok(sqlx::query_as(
            "SELECT id, token, to_addr FROM email_queue WHERE status = 'pending' LIMIT ?",
        )
        .bind(limit)
        .fetch_all(db)
        .await?)
    }

    pub async fn mark_sent(db: &Db, id: i64) -> Result<()> {
        sqlx::query("UPDATE email_queue SET status = 'sent', error = NULL WHERE id = ?")
            .bind(id)
            .execute(db)
            .await?;
        Ok(())
    }

    pub async fn mark_attempt(db: &Db, id: i64, error: &str) -> Result<()> {
        sqlx::query("UPDATE email_queue SET attempts = attempts + 1, error = ? WHERE id = ?")
            .bind(error)
            .bind(id)
            .execute(db)
            .await?;
        Ok(())
    }
}

/// Admin credential storage (single administrator). Hashing/verification is
/// performed by the web layer; this module only persists the hash.
pub mod admin {
    use super::*;

    /// The stored Argon2 password hash, if an admin password has been set.
    pub async fn password_hash(db: &Db) -> Result<Option<String>> {
        let row: Option<(String,)> = sqlx::query_as("SELECT password_hash FROM admin WHERE id = 1")
            .fetch_optional(db)
            .await?;
        Ok(row.map(|r| r.0))
    }

    /// Store (or replace) the admin password hash.
    pub async fn set_password_hash(db: &Db, hash: &str) -> Result<()> {
        sqlx::query(
            "INSERT INTO admin (id, password_hash) VALUES (1, ?)
             ON CONFLICT(id) DO UPDATE SET password_hash = excluded.password_hash",
        )
        .bind(hash)
        .execute(db)
        .await?;
        Ok(())
    }
}
