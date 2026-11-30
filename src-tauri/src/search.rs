use std::collections::HashSet;
use walkdir::WalkDir;

#[derive(serde::Serialize)]
pub struct SearchResult {
    files: Vec<String>,
    skipped: Vec<String>,
}

#[derive(serde::Serialize)]
pub struct FolderItem { path: String, name: String, modified: u64 }

#[derive(serde::Serialize)]
pub struct FolderContents { folders: Vec<FolderItem>, photos: Vec<FolderItem>, skipped: usize }

#[tauri::command]
pub async fn browse_folder(path: String, recursive: bool) -> Result<FolderContents, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let mut contents = FolderContents { folders: Vec::new(), photos: Vec::new(), skipped: 0 };
        let mut walk = WalkDir::new(&path).follow_links(false).min_depth(1);
        if !recursive { walk = walk.max_depth(1); }
        for item in walk {
            let entry = match item {
                Ok(entry) => entry,
                Err(e) if e.depth() > 0 && e.io_error().is_some_and(|e| e.kind() == std::io::ErrorKind::PermissionDenied) => { contents.skipped += 1; continue; }
                Err(e) => return Err(e.to_string()),
            };
            let is_folder = entry.file_type().is_dir() && entry.depth() == 1;
            let is_photo = entry.file_type().is_file() && entry.path().extension().and_then(|s| s.to_str()).is_some_and(|s| ["jpg", "jpeg", "png", "webp"].contains(&s.to_ascii_lowercase().as_str()));
            if !is_folder && !is_photo { continue; }
            let item = FolderItem {
                path: entry.path().to_string_lossy().into_owned(),
                name: entry.file_name().to_string_lossy().into_owned(),
                modified: entry.metadata().ok().and_then(|m| m.modified().ok()).and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs()),
            };
            if is_folder { contents.folders.push(item); } else { contents.photos.push(item); }
        }
        Ok(contents)
    }).await.map_err(|e| e.to_string())?
}

/// Find matching files, optionally including subfolders.
#[tauri::command]
pub async fn search(folders: Vec<String>, filetypes: Vec<String>, recursive: Option<bool>) -> Result<SearchResult, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let extensions: HashSet<String> = filetypes
            .iter()
            .map(|extension| extension.trim().trim_start_matches('.').to_ascii_lowercase())
            .filter(|extension| !extension.is_empty())
            .collect();

        let mut files = Vec::new();
        let mut skipped = Vec::new();
        for folder in folders {
            let mut walk = WalkDir::new(&folder).follow_links(false);
            if !recursive.unwrap_or(true) {
                walk = walk.max_depth(1);
            }
            for entry in walk {
                let entry = match entry {
                    Ok(entry) => entry,
                    Err(error) if error.depth() > 0 && error.io_error().is_some_and(|e| e.kind() == std::io::ErrorKind::PermissionDenied) => {
                        skipped.push(error.to_string());
                        continue;
                    }
                    Err(error) => return Err(error.to_string()),
                };
                if !entry.file_type().is_file() {
                    continue;
                }
                let matches = entry.path().extension()
                    .and_then(|extension| extension.to_str())
                    .map(|extension| extensions.contains(&extension.to_ascii_lowercase()))
                    .unwrap_or(false);
                if matches {
                    files.push(entry.path().to_string_lossy().into_owned());
                }
            }
        }
        Ok(SearchResult { files, skipped })
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn scan_photos(path: String, recursive: bool, on_batch: tauri::ipc::Channel<Vec<String>>) -> Result<usize, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let mut walk = WalkDir::new(path).follow_links(false);
        if !recursive { walk = walk.max_depth(1); }
        let mut batch = Vec::with_capacity(64);
        let mut skipped = 0;
        for entry in walk {
            let entry = match entry {
                Ok(entry) => entry,
                Err(e) if e.depth() > 0 && e.io_error().is_some_and(|e| e.kind() == std::io::ErrorKind::PermissionDenied) => { skipped += 1; continue; }
                Err(e) => return Err(e.to_string()),
            };
            if entry.file_type().is_file() && entry.path().extension().and_then(|s| s.to_str()).is_some_and(|s| ["jpg", "jpeg", "png", "webp"].contains(&s.to_ascii_lowercase().as_str())) {
                batch.push(entry.path().to_string_lossy().into_owned());
                if batch.len() >= 64 { on_batch.send(std::mem::take(&mut batch)).map_err(|e| e.to_string())?; }
            }
        }
        if !batch.is_empty() { on_batch.send(batch).map_err(|e| e.to_string())?; }
        Ok(skipped)
    }).await.map_err(|e| e.to_string())?
}
