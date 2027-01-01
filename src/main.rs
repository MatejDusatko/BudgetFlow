use axum::{
    extract::{DefaultBodyLimit, Path, State},
    http::{header, StatusCode},
    response::{IntoResponse, Response},
    routing::get,
    Json, Router,
};
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::sync::{Arc, Mutex};
type Db = Arc<Mutex<Connection>>;

#[derive(Clone, Serialize, Deserialize)]
struct Entry {
    id: i64,
    kind: String,
    amount_cents: i64,
    category: String,
    date: String,
    note: String,
}
#[derive(Deserialize)]
struct Input {
    kind: String,
    amount_cents: i64,
    category: String,
    date: String,
    #[serde(default)]
    note: String,
}
fn date_ok(s: &str) -> bool {
    let b = s.as_bytes();
    if b.len() != 10
        || b[4] != b'-'
        || b[7] != b'-'
        || !b
            .iter()
            .enumerate()
            .all(|(i, c)| i == 4 || i == 7 || c.is_ascii_digit())
    {
        return false;
    }
    let y: u32 = s[..4].parse().unwrap_or(0);
    let m: u32 = s[5..7].parse().unwrap_or(0);
    let d: u32 = s[8..].parse().unwrap_or(0);
    let leap = y.is_multiple_of(4) && (!y.is_multiple_of(100) || y.is_multiple_of(400));
    let days = match m {
        2 => {
            if leap {
                29
            } else {
                28
            }
        }
        4 | 6 | 9 | 11 => 30,
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        _ => 0,
    };
    y > 0 && d > 0 && d <= days
}
impl Input {
    fn valid(&self) -> bool {
        matches!(self.kind.as_str(), "income" | "expense")
            && (1..=1_000_000_000_000).contains(&self.amount_cents)
            && !self.category.trim().is_empty()
            && self.category.chars().count() <= 80
            && self.note.chars().count() <= 500
            && date_ok(&self.date)
    }
}
fn row(r: &rusqlite::Row<'_>) -> rusqlite::Result<Entry> {
    Ok(Entry {
        id: r.get(0)?,
        kind: r.get(1)?,
        amount_cents: r.get(2)?,
        category: r.get(3)?,
        date: r.get(4)?,
        note: r.get(5)?,
    })
}
fn list(c: &Connection) -> rusqlite::Result<Vec<Entry>> {
    let mut s = c.prepare_cached(
        "SELECT id,kind,amount_cents,category,date,note FROM entries ORDER BY date DESC,id DESC",
    )?;
    let rows = s.query_map([], row)?;
    rows.collect()
}
fn save(c: &Connection, id: Option<i64>, i: Input) -> rusqlite::Result<Entry> {
    let id = if let Some(id) = id {
        if c.execute(
            "UPDATE entries SET kind=?1,amount_cents=?2,category=?3,date=?4,note=?5 WHERE id=?6",
            params![
                i.kind,
                i.amount_cents,
                i.category.trim(),
                i.date,
                i.note,
                id
            ],
        )? == 0
        {
            return Err(rusqlite::Error::QueryReturnedNoRows);
        }
        id
    } else {
        c.execute(
            "INSERT INTO entries(kind,amount_cents,category,date,note) VALUES (?1,?2,?3,?4,?5)",
            params![i.kind, i.amount_cents, i.category.trim(), i.date, i.note],
        )?;
        c.last_insert_rowid()
    };
    c.query_row(
        "SELECT id,kind,amount_cents,category,date,note FROM entries WHERE id=?1",
        [id],
        row,
    )
}
fn err(code: StatusCode, msg: &str) -> Response {
    (code, Json(json!({"error":msg}))).into_response()
}
async fn db_call<T, F>(db: Db, f: F) -> Response
where
    T: Serialize + Send + 'static,
    F: FnOnce(&Connection) -> rusqlite::Result<T> + Send + 'static,
{
    match tokio::task::spawn_blocking(move || {
        let c = db.lock().map_err(|_| rusqlite::Error::InvalidQuery)?;
        f(&c)
    })
    .await
    {
        Ok(Ok(v)) => Json(v).into_response(),
        Ok(Err(rusqlite::Error::QueryReturnedNoRows)) => {
            err(StatusCode::NOT_FOUND, "Entry not found.")
        }
        _ => err(StatusCode::INTERNAL_SERVER_ERROR, "Storage unavailable."),
    }
}
async fn all(State(db): State<Db>) -> Response {
    db_call(db, list).await
}
async fn create(State(db): State<Db>, Json(i): Json<Input>) -> Response {
    if !i.valid() {
        return err(
            StatusCode::BAD_REQUEST,
            "Check the amount, date and category.",
        );
    }
    db_call(db, move |c| save(c, None, i)).await
}
async fn update(State(db): State<Db>, Path(id): Path<i64>, Json(i): Json<Input>) -> Response {
    if !i.valid() {
        return err(
            StatusCode::BAD_REQUEST,
            "Check the amount, date and category.",
        );
    }
    db_call(db, move |c| save(c, Some(id), i)).await
}
async fn remove(State(db): State<Db>, Path(id): Path<i64>) -> Response {
    db_call(db, move |c| {
        if c.execute("DELETE FROM entries WHERE id=?1", [id])? == 0 {
            return Err(rusqlite::Error::QueryReturnedNoRows);
        }
        Ok(json!({"ok":true}))
    })
    .await
}
#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let c = Connection::open(
        std::env::var_os("BUDGETFLOW_DB").unwrap_or_else(|| "budgetflow.sqlite3".into()),
    )?;
    c.execute_batch("PRAGMA journal_mode=WAL; CREATE TABLE IF NOT EXISTS entries(id INTEGER PRIMARY KEY AUTOINCREMENT,
      kind TEXT NOT NULL,amount_cents INTEGER NOT NULL,category TEXT NOT NULL,date TEXT NOT NULL,note TEXT NOT NULL);")?;
    let app = Router::new()
        .route(
            "/",
            get(|| async { axum::response::Html(include_str!("../web/index.html")) }),
        )
        .route(
            "/app.css",
            get(|| async {
                (
                    [(header::CONTENT_TYPE, "text/css")],
                    include_str!("../web/app.css"),
                )
            }),
        )
        .route(
            "/app.js",
            get(|| async {
                (
                    [(header::CONTENT_TYPE, "text/javascript")],
                    include_str!("../web/app.js"),
                )
            }),
        )
        .route("/api/entries", get(all).post(create))
        .route(
            "/api/entries/{id}",
            axum::routing::put(update).delete(remove),
        )
        .layer(DefaultBodyLimit::max(4096))
        .with_state(Arc::new(Mutex::new(c)));
    let addr = std::env::var("BUDGETFLOW_ADDR").unwrap_or_else(|_| "127.0.0.1:8084".into());
    let l = tokio::net::TcpListener::bind(addr).await?;
    println!("BudgetFlow: http://{}", l.local_addr()?);
    axum::serve(l, app)
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await?;
    Ok(())
}
