use std::{collections::{HashMap, HashSet}, path::Path, sync::Mutex};
use rusqlite::{params, Connection};
use tauri::Manager;
use crate::search::FolderItem;

pub struct Catalog {
    pub(crate) db: Mutex<Connection>,
    generations: Mutex<HashMap<String, u64>>,
}

impl Catalog {
    #[cfg(test)]
    pub(crate) fn in_memory() -> Self {
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch("PRAGMA foreign_keys=ON;
            CREATE TABLE photos (id INTEGER PRIMARY KEY, path TEXT UNIQUE NOT NULL, name TEXT NOT NULL, modified INTEGER, size INTEGER, indexing_status TEXT NOT NULL DEFAULT 'pending', model_version TEXT);
            CREATE TABLE folder_photos (folder TEXT NOT NULL, photo_id INTEGER NOT NULL REFERENCES photos(id), PRIMARY KEY(folder,photo_id));
            CREATE TABLE photo_tags (photo_id INTEGER NOT NULL REFERENCES photos(id), label TEXT NOT NULL, confidence REAL, model_version TEXT NOT NULL, PRIMARY KEY(photo_id,label,model_version));
            CREATE TABLE index_errors (photo_id INTEGER PRIMARY KEY REFERENCES photos(id), message TEXT NOT NULL);
            CREATE TABLE scene_scores (photo_id INTEGER NOT NULL REFERENCES photos(id), label TEXT NOT NULL, similarity REAL NOT NULL, model_version TEXT NOT NULL, PRIMARY KEY(photo_id,label,model_version));
            CREATE TABLE scene_index (photo_id INTEGER PRIMARY KEY REFERENCES photos(id), status TEXT NOT NULL, model_version TEXT NOT NULL, error TEXT);
            CREATE TABLE custom_scene_classes (id INTEGER PRIMARY KEY, label TEXT NOT NULL COLLATE NOCASE UNIQUE, description TEXT NOT NULL);
            CREATE TABLE scene_config (id INTEGER PRIMARY KEY, revision INTEGER NOT NULL);
            CREATE TABLE scene_builtin_overrides (builtin TEXT PRIMARY KEY, label TEXT NOT NULL, description TEXT NOT NULL);
            INSERT INTO scene_config VALUES(1,0);").unwrap();
        Self { db: Mutex::new(db), generations: Mutex::new(HashMap::new()) }
    }
    pub fn open(app: &tauri::AppHandle) -> Result<Self, Box<dyn std::error::Error>> {
        let directory = app.path().app_data_dir()?;
        std::fs::create_dir_all(&directory)?;
        let db = Connection::open(directory.join("catalog.sqlite3"))?;
        db.busy_timeout(std::time::Duration::from_secs(5))?;
        db.execute_batch("PRAGMA foreign_keys = ON; PRAGMA journal_mode = WAL;
            CREATE TABLE IF NOT EXISTS photos (
                id INTEGER PRIMARY KEY, path TEXT NOT NULL UNIQUE, name TEXT NOT NULL,
                modified INTEGER, size INTEGER, first_seen INTEGER NOT NULL DEFAULT (unixepoch()),
                indexing_status TEXT NOT NULL DEFAULT 'pending', model_version TEXT
            );
            CREATE TABLE IF NOT EXISTS folder_photos (
                folder TEXT NOT NULL, photo_id INTEGER NOT NULL REFERENCES photos(id) ON DELETE CASCADE,
                PRIMARY KEY(folder, photo_id)
            );
            CREATE TABLE IF NOT EXISTS photo_tags (
                photo_id INTEGER NOT NULL REFERENCES photos(id) ON DELETE CASCADE,
                label TEXT NOT NULL, confidence REAL, model_version TEXT NOT NULL,
                PRIMARY KEY(photo_id, label, model_version)
            );
            CREATE TABLE IF NOT EXISTS index_errors (photo_id INTEGER PRIMARY KEY REFERENCES photos(id) ON DELETE CASCADE, message TEXT NOT NULL);
            CREATE TABLE IF NOT EXISTS scene_scores (
                photo_id INTEGER NOT NULL REFERENCES photos(id) ON DELETE CASCADE,
                label TEXT NOT NULL,
                similarity REAL NOT NULL CHECK(similarity >= -1.0 AND similarity <= 1.0),
                model_version TEXT NOT NULL,
                PRIMARY KEY(photo_id, label, model_version)
            );
            CREATE INDEX IF NOT EXISTS scene_scores_by_label ON scene_scores(label, similarity DESC);
            CREATE TABLE IF NOT EXISTS scene_index (photo_id INTEGER PRIMARY KEY REFERENCES photos(id) ON DELETE CASCADE, status TEXT NOT NULL, model_version TEXT NOT NULL, error TEXT);
            CREATE TABLE IF NOT EXISTS custom_scene_classes (
                id INTEGER PRIMARY KEY,
                label TEXT NOT NULL COLLATE NOCASE UNIQUE,
                description TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS scene_config (id INTEGER PRIMARY KEY CHECK(id=1), revision INTEGER NOT NULL);
            INSERT OR IGNORE INTO scene_config(id,revision) VALUES(1,0);
            CREATE TRIGGER IF NOT EXISTS invalidate_scene_on_change AFTER UPDATE OF modified, size ON photos
            WHEN OLD.modified IS NOT NEW.modified OR OLD.size IS NOT NEW.size BEGIN
                DELETE FROM scene_scores WHERE photo_id = NEW.id;
                DELETE FROM scene_index WHERE photo_id = NEW.id;
            END;
            CREATE TABLE IF NOT EXISTS ocr_index (photo_id INTEGER PRIMARY KEY REFERENCES photos(id) ON DELETE CASCADE, status TEXT NOT NULL, text TEXT NOT NULL, error TEXT, model_version TEXT NOT NULL);
            CREATE VIRTUAL TABLE IF NOT EXISTS ocr_fts USING fts5(text, tokenize='unicode61 remove_diacritics 2');
            CREATE TRIGGER IF NOT EXISTS ocr_insert AFTER INSERT ON ocr_index BEGIN INSERT INTO ocr_fts(rowid,text) VALUES(new.photo_id,new.text); END;
            CREATE TRIGGER IF NOT EXISTS ocr_update AFTER UPDATE ON ocr_index BEGIN DELETE FROM ocr_fts WHERE rowid=old.photo_id; INSERT INTO ocr_fts(rowid,text) VALUES(new.photo_id,new.text); END;
            CREATE TRIGGER IF NOT EXISTS ocr_delete AFTER DELETE ON ocr_index BEGIN DELETE FROM ocr_fts WHERE rowid=old.photo_id; END;
            CREATE TRIGGER IF NOT EXISTS invalidate_ocr_on_change AFTER UPDATE OF modified,size ON photos WHEN OLD.modified IS NOT NEW.modified OR OLD.size IS NOT NEW.size BEGIN DELETE FROM ocr_index WHERE photo_id=NEW.id; END;
            CREATE TABLE IF NOT EXISTS scene_builtin_overrides (builtin TEXT PRIMARY KEY, label TEXT NOT NULL, description TEXT NOT NULL);
            PRAGMA user_version = 1;")?;
        Ok(Self { db: Mutex::new(db), generations: Mutex::new(HashMap::new()) })
    }

    pub fn begin_scan(&self, folder: &str) -> Result<u64, String> {
        let mut generations = self.generations.lock().map_err(|e| e.to_string())?;
        let generation = generations.entry(folder.to_owned()).or_default();
        *generation += 1;
        Ok(*generation)
    }

    pub fn save_scan(&self, folder: &str, generation: u64, photos: &[FolderItem], complete: bool) -> Result<(), String> {
        let generations = self.generations.lock().map_err(|e| e.to_string())?;
        if generations.get(folder) != Some(&generation) { return Ok(()); }
        let mut db = self.db.lock().map_err(|e| e.to_string())?;
        let tx = db.transaction().map_err(|e| e.to_string())?;
        if complete { tx.execute("DELETE FROM folder_photos WHERE folder = ?1", params![folder]).map_err(|e| e.to_string())?; }
        {
            let mut upsert = tx.prepare_cached("INSERT INTO photos(path, name, modified, size) VALUES (?1, ?2, ?3, ?4)
                ON CONFLICT(path) DO UPDATE SET name=excluded.name, indexing_status=CASE WHEN photos.modified IS NOT excluded.modified OR photos.size IS NOT excluded.size THEN 'pending' ELSE photos.indexing_status END, modified=excluded.modified, size=excluded.size").map_err(|e| e.to_string())?;
            let mut link = tx.prepare_cached("INSERT OR IGNORE INTO folder_photos(folder, photo_id) SELECT ?1, id FROM photos WHERE path = ?2").map_err(|e| e.to_string())?;
            for photo in photos {
                upsert.execute(params![photo.path, photo.name, photo.modified, photo.size]).map_err(|e| e.to_string())?;
                link.execute(params![folder, photo.path]).map_err(|e| e.to_string())?;
            }
        }
        tx.commit().map_err(|e| e.to_string())
    }
}

#[derive(Clone, serde::Deserialize)]
pub struct FolderRequest { pub path: String, pub recursive: bool }

#[derive(Default, serde::Serialize)]
pub struct IndexCounts { indexed: u64, pending: u64, failed: u64 }

#[tauri::command]
pub async fn indexing_counts(app: tauri::AppHandle, folders: Vec<FolderRequest>) -> Result<IndexCounts, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let catalog = app.state::<Catalog>();
        let db = catalog.db.lock().map_err(|e| e.to_string())?;
        let mut query = db.prepare("SELECT p.path, p.indexing_status FROM photos p JOIN folder_photos fp ON fp.photo_id = p.id WHERE fp.folder = ?1").map_err(|e| e.to_string())?;
        let mut seen = HashSet::new();
        let mut counts = IndexCounts::default();
        for folder in folders {
            let rows = query.query_map(params![folder.path], |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))).map_err(|e| e.to_string())?;
            for row in rows {
                let (path, status) = row.map_err(|e| e.to_string())?;
                if !folder.recursive && Path::new(&path).parent() != Some(Path::new(&folder.path)) { continue; }
                if !seen.insert(path) { continue; }
                match status.as_str() { "indexed" => counts.indexed += 1, "failed" => counts.failed += 1, "pending" | "processing" => counts.pending += 1, _ => {} }
            }
        }
        Ok(counts)
    }).await.map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn cached_photos(app: tauri::AppHandle, folders: Vec<FolderRequest>) -> Result<Vec<FolderItem>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let catalog = app.state::<Catalog>();
        let db = catalog.db.lock().map_err(|e| e.to_string())?;
        let mut query = db.prepare("SELECT p.path, p.name, p.modified, p.size FROM photos p JOIN folder_photos fp ON fp.photo_id = p.id WHERE fp.folder = ?1").map_err(|e| e.to_string())?;
        let mut seen = HashSet::new();
        let mut result = Vec::new();
        for folder in folders {
            if std::fs::read_dir(&folder.path).is_err() { continue; }
            app.asset_protocol_scope().allow_directory(&folder.path, folder.recursive).map_err(|e| e.to_string())?;
            let rows = query.query_map(params![folder.path], |row| Ok(FolderItem { path: row.get(0)?, name: row.get(1)?, modified: row.get(2)?, size: row.get(3)? })).map_err(|e| e.to_string())?;
            for row in rows {
                let photo = row.map_err(|e| e.to_string())?;
                if !folder.recursive && Path::new(&photo.path).parent() != Some(Path::new(&folder.path)) { continue; }
                if Path::new(&photo.path).is_file() && seen.insert(photo.path.clone()) { result.push(photo); }
            }
        }
        Ok(result)
    }).await.map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;
    fn test_catalog() -> Catalog {
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch("PRAGMA foreign_keys = ON;
            CREATE TABLE photos (id INTEGER PRIMARY KEY, path TEXT UNIQUE NOT NULL, name TEXT NOT NULL, modified INTEGER, size INTEGER, first_seen INTEGER NOT NULL DEFAULT (unixepoch()), indexing_status TEXT NOT NULL DEFAULT 'pending', model_version TEXT);
            CREATE TABLE folder_photos (folder TEXT NOT NULL, photo_id INTEGER NOT NULL REFERENCES photos(id) ON DELETE CASCADE, PRIMARY KEY(folder, photo_id));").unwrap();
        Catalog { db: Mutex::new(db), generations: Mutex::new(HashMap::new()) }
    }
    fn photo(path: &str, size: u64) -> FolderItem { FolderItem { path: path.into(), name: path.into(), modified: Some(1), size: Some(size) } }
    #[test]
    fn scans_reconcile_safely_and_requeue_changed_photos() {
        let catalog = test_catalog();
        let g = catalog.begin_scan("a").unwrap();
        catalog.save_scan("a", g, &[photo("x.jpg", 1), photo("y.jpg", 1)], true).unwrap();
        let g = catalog.begin_scan("b").unwrap();
        catalog.save_scan("b", g, &[photo("x.jpg", 1)], true).unwrap();
        catalog.db.lock().unwrap().execute("UPDATE photos SET indexing_status='indexed' WHERE path='x.jpg'", []).unwrap();
        let g = catalog.begin_scan("a").unwrap();
        catalog.save_scan("a", g, &[photo("x.jpg", 2)], false).unwrap();
        let db = catalog.db.lock().unwrap();
        assert_eq!(db.query_row("SELECT count(*) FROM folder_photos WHERE folder='a'", [], |r| r.get::<_, i64>(0)).unwrap(), 2);
        assert_eq!(db.query_row("SELECT indexing_status FROM photos WHERE path='x.jpg'", [], |r| r.get::<_, String>(0)).unwrap(), "pending");
        drop(db);
        let old = catalog.begin_scan("a").unwrap();
        let new = catalog.begin_scan("a").unwrap();
        catalog.save_scan("a", new, &[photo("x.jpg", 2)], true).unwrap();
        catalog.save_scan("a", old, &[], true).unwrap();
        let db = catalog.db.lock().unwrap();
        assert_eq!(db.query_row("SELECT count(*) FROM folder_photos WHERE folder='a'", [], |r| r.get::<_, i64>(0)).unwrap(), 1);
        assert_eq!(db.query_row("SELECT count(*) FROM folder_photos WHERE folder='b'", [], |r| r.get::<_, i64>(0)).unwrap(), 1);
    }
}
