mod search;
use tauri_plugin_opener::OpenerExt;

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
struct PhotoInfo { size: u64, modified: Option<u64>, created: Option<u64>, dimensions: Option<(u32, u32)> }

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
        Ok(PhotoInfo { size: m.len(), modified: timestamp(m.modified()), created: timestamp(m.created()), dimensions: image::image_dimensions(&path).ok() })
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
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![search::search, search::scan_photos, search::browse_folder, validate_folder, open_folder, reveal_photo, photo_info, copy_photo, trash_photos, open_system_trash])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
