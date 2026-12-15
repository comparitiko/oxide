mod analyzer;
mod chat;
mod linux;
mod runner;
use runner::*;
use rusqlite::{Connection, OptionalExtension, params};
use serde_json::{Value, json};
use std::sync::{
    Mutex,
    atomic::{AtomicBool, Ordering},
};
use tauri::{Emitter, Manager, RunEvent, State};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;

struct Db(Mutex<Connection>);
fn init_db(conn: Connection) -> rusqlite::Result<Db> {
    conn.execute_batch("PRAGMA journal_mode=WAL;
      CREATE TABLE IF NOT EXISTS items (id TEXT PRIMARY KEY, data TEXT NOT NULL);
      CREATE TABLE IF NOT EXISTS attempts (id INTEGER PRIMARY KEY, project TEXT NOT NULL, data TEXT NOT NULL);
      CREATE INDEX IF NOT EXISTS by_project ON attempts(project,id);")?;
    chat::init(&conn)?;
    Ok(Db(Mutex::new(conn)))
}
#[tauri::command]
fn load_item(db: State<Db>, id: String) -> Result<Option<String>> {
    db.0.lock()
        .unwrap()
        .query_row("SELECT data FROM items WHERE id=?1", [id], |r| r.get(0))
        .optional()
        .map_err(err)
}
#[tauri::command]
fn save(
    db: State<Db>,
    session: String,
    project: String,
    draft: String,
    attempt: Option<String>,
) -> Result<()> {
    save_to(&db, &session, &project, &draft, attempt.as_deref())
}
fn save_to(
    db: &Db,
    session: &str,
    project: &str,
    draft: &str,
    attempt: Option<&str>,
) -> Result<()> {
    let mut conn = db.0.lock().unwrap();
    let tx = conn.transaction().map_err(err)?;
    for (id, value) in [("session", session), (project, draft)] {
        tx.execute(
            "INSERT OR REPLACE INTO items(id,data) VALUES (?1,?2)",
            params![id, value],
        )
        .map_err(err)?;
    }
    if let Some(value) = attempt {
        tx.execute(
            "INSERT INTO attempts(project,data) VALUES (?1,?2)",
            params![project, value],
        )
        .map_err(err)?;
    }
    tx.commit().map_err(err)
}
#[tauri::command]
fn attempts(db: State<Db>, project: String, offset: u32) -> Result<Vec<Value>> {
    let conn = db.0.lock().unwrap();
    let mut st=conn.prepare("SELECT id,json_extract(data,'$.title'),json_extract(data,'$.time') FROM attempts WHERE project=?1 ORDER BY id DESC LIMIT 50 OFFSET ?2").map_err(err)?;
    let rows=st.query_map(params![project,offset],|r|Ok(json!({"id":r.get::<_,i64>(0)?,"title":r.get::<_,String>(1)?,"time":r.get::<_,i64>(2)?}))).map_err(err)?;
    rows.collect::<rusqlite::Result<_>>().map_err(err)
}
#[tauri::command]
fn snapshot(db: State<Db>, id: i64) -> Result<String> {
    db.0.lock()
        .unwrap()
        .query_row("SELECT data FROM attempts WHERE id=?1", [id], |r| r.get(0))
        .map_err(err)
}
#[tauri::command]
async fn export_project(app: tauri::AppHandle, files: Files) -> Result<Option<String>> {
    let Some(folder) = app
        .dialog()
        .file()
        .set_title("Choose a folder for a new project copy")
        .blocking_pick_folder()
    else {
        return Ok(None);
    };
    let base = folder.into_path().map_err(err)?;
    let dir = tempfile::Builder::new()
        .prefix("oxide-project-")
        .tempdir_in(base)
        .map_err(err)?;
    write_project(dir.path(), &files)?;
    let path = dir.keep();
    let _ = app.opener().open_path(path.to_string_lossy(), None::<&str>);
    Ok(Some(path.display().to_string()))
}
#[tauri::command]
fn external(app: tauri::AppHandle, url: String) -> Result<()> {
    let parsed = tauri::Url::parse(&url).map_err(err)?;
    if !matches!(parsed.scheme(), "http" | "https") {
        return Err("Only web links can be opened".into());
    }
    app.opener().open_url(url, None::<&str>).map_err(err)
}
static QUITTING: AtomicBool = AtomicBool::new(false);
static READY: AtomicBool = AtomicBool::new(false);
#[tauri::command]
fn ready() {
    READY.store(true, Ordering::SeqCst)
}
#[tauri::command]
async fn finish_quit(
    app: tauri::AppHandle,
    job: State<'_, Job>,
    vm: State<'_, linux::Linux>,
) -> Result<()> {
    vm.shutdown(false).await?;
    QUITTING.store(true, Ordering::SeqCst);
    job.stop();
    tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    app.exit(0);
    Ok(())
}
fn guard_close() -> bool {
    READY.load(Ordering::SeqCst) && !QUITTING.load(Ordering::SeqCst)
}
fn main() {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .manage(Job::default())
        .manage(BackgroundCheck::default())
        .manage(linux::Linux::default())
        .manage(analyzer::Analyzer::default())
        .manage(chat::ChatJob::default())
        .setup(|app| {
            let base = app.path().app_data_dir()?;
            std::fs::create_dir_all(&base)?;
            app.manage(init_db(Connection::open(base.join("oxide.db"))?)?);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            analyzer::analyzer_open,
            analyzer::analyzer_send,
            analyzer::analyzer_close,
            linux::linux_open,
            linux::linux_files,
            linux::linux_input,
            linux::linux_resize,
            linux::linux_stop,
            chat::set_chat_key,
            chat::chat_models,
            chat::chat_index,
            chat::chat_messages,
            chat::chat_context,
            chat::ask_oxide,
            chat::stop_chat,
            chat::delete_chat,
            load_item,
            save,
            attempts,
            snapshot,
            export_project,
            external,
            control,
            execute_project,
            check_on_save,
            cancel_check,
            tool_info,
            rust_help,
            format_source,
            ready,
            finish_quit
        ])
        .on_window_event(|w, e| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = e
                && guard_close()
            {
                api.prevent_close();
                let _ = w.emit("before-quit", ());
            }
        })
        .build(tauri::generate_context!())
        .expect("Could not start Oxide");
    app.run(|app, event| {
        if let RunEvent::ExitRequested { api, .. } = event
            && guard_close()
        {
            api.prevent_exit();
            let _ = app.emit("before-quit", ());
        }
    });
}

#[test]
fn restores_session_draft_and_attempt_after_reopening() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("oxide.db");
    let session = r#"{"page":"ch03-01-variables-and-mutability","ratio":47,"scroll":{"index":2,"offset":16}}"#;
    let attempt = r#"{"time":2,"title":"Run · E0384","draft":{"files":{"src/main.rs":"fn main(){ let x=5; x=6; }"}}}"#;
    let edit = r#"{"files":{"src/main.rs":"fn main(){ let mut x=5; x=6; }"},"positions":{"src/main.rs":{"head":18}}}"#;
    {
        let db = init_db(Connection::open(&path).unwrap()).unwrap();
        save_to(&db, session, "variables", "{}", Some(attempt)).unwrap();
        save_to(&db, session, "variables", edit, None).unwrap();
    }
    let db = init_db(Connection::open(&path).unwrap()).unwrap();
    let conn = db.0.lock().unwrap();
    for (id, expected) in [("session", session), ("variables", edit)] {
        let text: String = conn
            .query_row("SELECT data FROM items WHERE id=?1", [id], |row| row.get(0))
            .unwrap();
        assert_eq!(text, expected)
    }
    let original: String = conn
        .query_row(
            "SELECT data FROM attempts WHERE project='variables' AND json_extract(data,'$.time')=2",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(original, attempt);
}
