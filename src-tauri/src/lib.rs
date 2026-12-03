mod search;
mod catalog;
mod detector;
mod indexer;
mod scene;
mod ocr;
mod models;
use tauri_plugin_opener::OpenerExt;
use tauri::Manager;

fn model_session(env: &ort::environment::Environment, path: &std::path::Path, mode: &str) -> Result<ort::session::Session, String> {
    let mut builder = ort::session::Session::builder(env).map_err(|e| e.to_string())?.with_intra_threads(2).map_err(|e| e.to_string())?;
    if mode == "cpu" { return builder.commit_from_file(path).map_err(|e| e.to_string()); }
    #[cfg(target_os = "macos")]
    let provider = ort::ep::CoreML::default().with_compute_units(if mode == "gpu" { ort::ep::coreml::ComputeUnits::CPUAndGPU } else { ort::ep::coreml::ComputeUnits::All }).build();
    #[cfg(target_os = "windows")]
    let provider = ort::ep::DirectML::default().build();
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    {
        let provider = if mode == "gpu" { provider.error_on_failure() } else { provider };
        return builder.with_execution_providers([provider]).map_err(|e| e.to_string())?.commit_from_file(path).map_err(|e| e.to_string());
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    { if mode == "gpu" { return Err("GPU acceleration is unavailable on this platform".into()); } builder.commit_from_file(path).map_err(|e| e.to_string()) }
}

fn ort_environment() -> Result<&'static ort::environment::Environment, String> {
    static ENVIRONMENT: std::sync::OnceLock<Result<ort::environment::Environment, String>> = std::sync::OnceLock::new();
    ENVIRONMENT.get_or_init(|| ort::init().build().map_err(|e| e.to_string())).as_ref().map_err(Clone::clone)
}

#[tauri::command]
fn open_full_disk_access_settings() -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        let status = std::process::Command::new("/usr/bin/open")
            .arg("x-apple.systempreferences:com.apple.preference.security?Privacy_AllFiles")
            .status().map_err(|e| e.to_string())?;
        if status.success() { Ok(()) } else { Err("Could not open System Settings".into()) }
    }
    #[cfg(not(target_os = "macos"))]
    { Err("Full Disk Access settings are only available on macOS.".into()) }
}

#[derive(serde::Serialize)]
struct TrashedPhoto { path: String, name: String, modified: Option<u64>, size: Option<u64> }

#[tauri::command]
async fn list_trashed_photos(app: tauri::AppHandle) -> Result<Vec<TrashedPhoto>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        #[cfg(target_os = "macos")]
        let paths: Vec<std::path::PathBuf> = {
            let home = app.path().home_dir().map_err(|e| e.to_string())?;
            let trash_dir = home.join(".Trash");
            let entries = std::fs::read_dir(&trash_dir).map_err(|e| {
                if e.kind() == std::io::ErrorKind::PermissionDenied || e.raw_os_error() == Some(1) {
                    "macOS denied access to Trash. Allow Opsis in System Settings → Privacy & Security → Full Disk Access, then restart the app.".to_owned()
                } else {
                    format!("Cannot read the system Trash: {e}")
                }
            })?;
            entries.filter_map(Result::ok).map(|entry| entry.path()).collect()
        };
        #[cfg(target_os = "windows")]
        let paths: Vec<std::path::PathBuf> = {
            let mut paths = Vec::new();
            for item in trash::os_limited::list().map_err(|e| e.to_string())? {
                let name = std::path::Path::new(&item.name);
                let is_photo = name.extension().and_then(|s| s.to_str()).is_some_and(|s| ["jpg", "jpeg", "png", "webp"].contains(&s.to_ascii_lowercase().as_str()));
                if !is_photo { continue; }
                let path = std::path::PathBuf::from(item.id);
                if !path.is_file() { return Err("Windows Recycle Bin items cannot yet be displayed in Opsis.".into()); }
                paths.push(path);
            }
            paths
        };
        #[cfg(not(any(target_os = "macos", target_os = "windows")))]
        return Err("Reading the system Trash is currently supported on macOS and Windows.".into());
        #[cfg(any(target_os = "macos", target_os = "windows"))]
        {
            let mut photos = Vec::new();
            for path in paths {
                let Some(extension) = path.extension().and_then(|s| s.to_str()) else { continue };
                if !["jpg", "jpeg", "png", "webp"].contains(&extension.to_ascii_lowercase().as_str()) { continue; }
                let Ok(metadata) = std::fs::symlink_metadata(&path) else { continue };
                if !metadata.file_type().is_file() { continue; }
                app.asset_protocol_scope().allow_file(&path).map_err(|e| e.to_string())?;
                photos.push(TrashedPhoto { name: path.file_name().unwrap_or_default().to_string_lossy().into_owned(), path: path.to_string_lossy().into_owned(), modified: metadata.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs()), size: Some(metadata.len()) });
            }
            Ok(photos)
        }
    }).await.map_err(|e| e.to_string())?
}

#[tauri::command]
fn open_system_trash() -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        let output = std::process::Command::new("/usr/bin/osascript")
            .args(["-e", "tell application \"Finder\" to open trash", "-e", "tell application \"Finder\" to activate"])
            .output().map_err(|e| e.to_string())?;
        if !output.status.success() { return Err(String::from_utf8_lossy(&output.stderr).trim().to_owned()); }
        Ok(())
    }
    #[cfg(not(target_os = "macos"))]
    { Err("Opening the system Trash is currently supported on macOS only.".into()) }
}

#[derive(serde::Serialize)]
struct PhotoInfo { size: u64, modified: Option<u64>, created: Option<u64>, dimensions: Option<(u32, u32)>, exif: Vec<ExifEntry> }
#[derive(serde::Serialize)]
struct ExifEntry { name: String, value: String }
fn photo_exif(path: &str) -> Vec<ExifEntry> {
    let Ok(file) = std::fs::File::open(path) else { return Vec::new() };
    let Ok(data) = exif::Reader::new().read_from_container(&mut std::io::BufReader::new(file)) else { return Vec::new() };
    data.fields().filter(|field| field.ifd_num == exif::In::PRIMARY).filter_map(|field| {
        let value = field.display_value().with_unit(&data).to_string();
        if value.is_empty() || value.len() > 512 { return None }
        Some(ExifEntry { name: field.tag.to_string(), value })
    }).collect()
}

fn validate_photo(path: &str) -> Result<(), String> {
    let p = std::path::Path::new(path);
    let ext = p.extension().and_then(|s| s.to_str()).unwrap_or("").to_ascii_lowercase();
    if !["jpg", "jpeg", "png", "webp"].contains(&ext.as_str()) || !std::fs::symlink_metadata(p).map_err(|e| e.to_string())?.file_type().is_file() {
        return Err("Expected a supported photo file".into());
    }
    Ok(())
}

#[tauri::command]
async fn photo_info(path: String) -> Result<PhotoInfo, String> {
    tauri::async_runtime::spawn_blocking(move || {
        validate_photo(&path)?;
        let m = std::fs::metadata(&path).map_err(|e| e.to_string())?;
        let timestamp = |t: std::io::Result<std::time::SystemTime>| t.ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs());
        Ok(PhotoInfo { size: m.len(), modified: timestamp(m.modified()), created: timestamp(m.created()), dimensions: image::image_dimensions(&path).ok(), exif: photo_exif(&path) })
    }).await.map_err(|e| e.to_string())?
}

#[tauri::command]
async fn export_edited_png(path: String, bytes: Vec<u8>) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        use std::io::Write;
        let target = std::path::Path::new(&path);
        if !target.extension().and_then(|s| s.to_str()).is_some_and(|s| s.eq_ignore_ascii_case("png")) || !bytes.starts_with(b"\x89PNG\r\n\x1a\n") { return Err("Expected a PNG file".into()); }
        let mut file = std::fs::OpenOptions::new().write(true).create_new(true).open(target).map_err(|e| format!("Could not create export (choose a new filename): {e}"))?;
        if let Err(e) = file.write_all(&bytes) { drop(file); let _ = std::fs::remove_file(target); return Err(e.to_string()); }
        Ok(())
    }).await.map_err(|e| e.to_string())?
}

#[tauri::command]
async fn copy_photo(path: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        validate_photo(&path)?;
        let image = image::open(&path).map_err(|e| e.to_string())?.to_rgba8();
        let (width, height) = image.dimensions();
        let data = arboard::ImageData { width: width as usize, height: height as usize, bytes: std::borrow::Cow::Owned(image.into_raw()) };
        arboard::Clipboard::new().and_then(|mut clipboard| clipboard.set_image(data)).map_err(|e| e.to_string())
    }).await.map_err(|e| e.to_string())?
}

#[tauri::command]
async fn trash_photos(paths: Vec<String>) -> Result<Vec<String>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let mut failures = Vec::new();
        for path in paths {
            if let Err(error) = validate_photo(&path).and_then(|_| trash::delete(&path).map_err(|e| e.to_string())) { failures.push(format!("{path}: {error}")); }
        }
        Ok(failures)
    }).await.map_err(|e| e.to_string())?
}

#[tauri::command]
fn reveal_photo(app: tauri::AppHandle, path: String) -> Result<(), String> {
    app.opener().reveal_item_in_dir(path).map_err(|e| e.to_string())
}

#[tauri::command]
fn open_folder(app: tauri::AppHandle, path: String) -> Result<(), String> {
    validate_folder(path.clone())?;
    app.opener().open_path(path, None::<&str>).map_err(|e| e.to_string())
}
#[tauri::command]
fn validate_folder(path: String) -> Result<(), String> {
    let metadata = std::fs::metadata(&path).map_err(|e| format!("Cannot access folder: {e}"))?;
    if !metadata.is_dir() { return Err("Path is not a directory".into()); }
    std::fs::read_dir(&path).map_err(|e| format!("Cannot read folder: {e}"))?;
    Ok(())
}
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .setup(|app| { app.manage(models::ModelManager::default()); app.manage(catalog::Catalog::open(app.handle())?); app.manage(indexer::Indexer::new(app.handle().clone())); app.manage(scene::SceneWorker::new(app.handle().clone())); app.manage(ocr::OcrWorker::new(app.handle().clone())); Ok(()) })
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![models::model_status, models::install_model, models::remove_model, ocr::configure_ocr, ocr::ocr_search, ocr::ocr_counts, ocr::reindex_ocr, search::search, search::scan_photos, search::browse_folder, catalog::cached_photos, catalog::indexing_counts, indexer::configure_indexer, indexer::reindex_photos, indexer::retry_indexing, indexer::failed_indexing, indexer::indexed_tags, scene::configure_scenes, scene::scene_scores, scene::scene_counts, scene::failed_scenes, scene::reset_scenes, scene::custom_scenes, scene::save_custom_scenes, scene::scene_definitions, scene::save_builtin_scene, validate_folder, open_folder, reveal_photo, photo_info, export_edited_png, copy_photo, trash_photos, open_system_trash, list_trashed_photos, open_full_disk_access_settings])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
