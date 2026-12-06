use std::{collections::{HashMap, HashSet}, path::{Path, PathBuf}, sync::mpsc::{self, Sender}, thread};
use rusqlite::params;
use tauri::{Emitter, Manager};
use crate::{catalog::{Catalog, FolderRequest}, detector::{Detector, MODEL_VERSION}};

pub struct Indexer { sender: Sender<Command> }
enum Command { Stop(mpsc::Sender<()>), Configure(Vec<FolderRequest>, bool, String, f32), Reindex(Vec<FolderRequest>), Retry(Vec<FolderRequest>) }
#[derive(Clone, serde::Serialize)]
struct State { running: bool, paused: bool, error: Option<String> }
struct Job { id: i64, path: String, modified: Option<i64>, size: Option<i64> }

fn eligible(catalog: &Catalog, folders: &[FolderRequest], statuses: &[&str]) -> Result<Vec<Job>, String> {
    let db = catalog.db.lock().map_err(|e| e.to_string())?;
    let mut statement = db.prepare("SELECT p.id,p.path,p.modified,p.size,p.indexing_status FROM photos p JOIN folder_photos f ON f.photo_id=p.id WHERE f.folder=?1 ORDER BY p.id").map_err(|e| e.to_string())?;
    let mut seen = HashSet::new(); let mut jobs = Vec::new();
    for folder in folders {
        if !Path::new(&folder.path).is_dir() { continue; }
        let rows = statement.query_map(params![folder.path], |r| Ok((Job { id:r.get(0)?, path:r.get(1)?, modified:r.get(2)?, size:r.get(3)? }, r.get::<_,String>(4)?))).map_err(|e| e.to_string())?;
        for row in rows { let (job,status)=row.map_err(|e| e.to_string())?;
            if !folder.recursive && Path::new(&job.path).parent()!=Some(Path::new(&folder.path)) {continue}
            if statuses.contains(&status.as_str()) && seen.insert(job.id) { jobs.push(job); }
        }
    }
    Ok(jobs)
}
fn reset(catalog: &Catalog, folders: &[FolderRequest], statuses: &[&str]) -> Result<(), String> {
    let jobs=eligible(catalog,folders,statuses)?; let mut db=catalog.db.lock().map_err(|e|e.to_string())?;
    let tx=db.transaction().map_err(|e|e.to_string())?;
    for job in jobs { tx.execute("UPDATE photos SET indexing_status='pending' WHERE id=?1",params![job.id]).map_err(|e|e.to_string())?; tx.execute("DELETE FROM index_errors WHERE photo_id=?1",params![job.id]).map_err(|e|e.to_string())?; }
    tx.commit().map_err(|e|e.to_string())
}
fn fingerprint(path:&Path)->Result<(Option<i64>,Option<i64>),String> {
    let m=std::fs::symlink_metadata(path).map_err(|e|e.to_string())?;
    if !m.file_type().is_file(){return Err("File is not a regular image".into())}
    let modified=m.modified().ok().and_then(|v|v.duration_since(std::time::UNIX_EPOCH).ok()).and_then(|v|i64::try_from(v.as_secs()).ok());
    Ok((modified,i64::try_from(m.len()).ok()))
}
fn process(catalog:&Catalog, detector:&mut Detector,job:&Job,threshold:f32)->Result<(),String>{
    let path=Path::new(&job.path); let before=fingerprint(path)?;
    if before != (job.modified,job.size) { return Err("Photo changed since the last scan; rescan the folder.".into()) }
    let tags=detector.detect(path, threshold)?;
    if fingerprint(path)? != before { return Err("Photo changed during indexing; rescan the folder.".into()) }
    let mut db=catalog.db.lock().map_err(|e|e.to_string())?; let tx=db.transaction().map_err(|e|e.to_string())?;
    let updated=tx.execute("UPDATE photos SET indexing_status='indexed',model_version=?1 WHERE id=?2 AND indexing_status='pending' AND modified IS ?3 AND size IS ?4",params![MODEL_VERSION,job.id,job.modified,job.size]).map_err(|e|e.to_string())?;
    if updated==1 {
        tx.execute("DELETE FROM photo_tags WHERE photo_id=?1",params![job.id]).map_err(|e|e.to_string())?;
        for (label,confidence) in tags { tx.execute("INSERT INTO photo_tags(photo_id,label,confidence,model_version) VALUES(?1,?2,?3,?4)",params![job.id,label,confidence,MODEL_VERSION]).map_err(|e|e.to_string())?; }
        tx.execute("DELETE FROM index_errors WHERE photo_id=?1",params![job.id]).map_err(|e|e.to_string())?;
    }
    tx.commit().map_err(|e|e.to_string())
}
fn mark_failed(catalog:&Catalog,job:&Job,error:&str)->Result<(),String>{
    let mut db=catalog.db.lock().map_err(|e|e.to_string())?; let tx=db.transaction().map_err(|e|e.to_string())?;
    let updated=tx.execute("UPDATE photos SET indexing_status='failed' WHERE id=?1 AND indexing_status='pending' AND modified IS ?2 AND size IS ?3",params![job.id,job.modified,job.size]).map_err(|e|e.to_string())?;
    if updated==1 { tx.execute("INSERT INTO index_errors(photo_id,message) VALUES(?1,?2) ON CONFLICT(photo_id) DO UPDATE SET message=excluded.message",params![job.id,error]).map_err(|e|e.to_string())?; }
    tx.commit().map_err(|e|e.to_string())
}
fn model_path(app:&tauri::AppHandle)->Result<PathBuf,String>{crate::models::file_path(app,"object","yolo11n_object365.onnx")}
impl Indexer {
    pub fn stop(&self)->Result<(),String>{let(tx,rx)=mpsc::channel();self.sender.send(Command::Stop(tx)).map_err(|e|e.to_string())?;rx.recv().map_err(|e|e.to_string())}
    pub fn new(app:tauri::AppHandle)->Self {
        let (sender,receiver)=mpsc::channel();
        thread::spawn(move || {
            let mut folders=Vec::new(); let mut paused=false; let mut detector:Option<Detector>=None; let mut mode=String::from("cpu"); let mut threshold=0.25_f32; let mut error:Option<String>;
            loop {
                let mut command=match receiver.recv(){Ok(c)=>c,Err(_)=>break};
                'handle: loop {
                    match command {
                        Command::Stop(done)=>{detector=None; paused=true; let _=done.send(()); error=None;},
                        Command::Configure(new_folders,new_paused,new_mode,new_threshold)=>{folders=new_folders;paused=new_paused;threshold=new_threshold;if mode != new_mode { detector=None; mode=new_mode; } error=None;},
                        Command::Reindex(selected)=>{error=reset(&app.state::<Catalog>(),&selected,&["pending","indexed","failed"]).err();},
                        Command::Retry(selected)=>{error=reset(&app.state::<Catalog>(),&selected,&["failed"]).err();},
                    }
                    let _=app.emit("index-progress",State{running:false,paused,error:error.clone()});
                    let mut next_command = None;
                    let mut jobs = match eligible(&app.state::<Catalog>(), &folders, &["pending"]) { Ok(jobs) => std::collections::VecDeque::from(jobs), Err(e) => { error = Some(e); std::collections::VecDeque::new() } };
                    loop {
                        if let Ok(next)=receiver.try_recv(){next_command=Some(next);break}
                        if paused || error.is_some(){break}
                        let Some(job)=jobs.pop_front() else {break};
                        if detector.is_none(){match model_path(&app).and_then(|p| Detector::load(&p, &mode)){Ok(d)=>detector=Some(d),Err(e)=>{error=Some(e);break}}}
                        let _=app.emit("index-progress",State{running:true,paused:false,error:None});
                        if let Err(e)=process(&app.state::<Catalog>(),detector.as_mut().unwrap(),&job,threshold){if let Err(db_error)=mark_failed(&app.state::<Catalog>(),&job,&e){error=Some(db_error);break}}
                        let _=app.emit("index-progress",State{running:true,paused:false,error:None});
                    }
                    if let Some(e)=&error{let _=app.emit("index-progress",State{running:false,paused,error:Some(e.clone())});}
                    if let Some(next) = next_command { command = next; continue 'handle; }
                    detector = None;
                    let _=app.emit("index-progress",State{running:false,paused,error:error.clone()});
                    break;
                }
            }
        });
        Self{sender}
    }
}
#[tauri::command]
pub fn configure_indexer(state:tauri::State<'_,Indexer>,folders:Vec<FolderRequest>,paused:bool,device:String,confidence:f32)->Result<(),String>{if !confidence.is_finite() || !(0.0..=1.0).contains(&confidence) { return Err("Invalid confidence threshold".into()); } if !["auto", "cpu", "gpu"].contains(&device.as_str()) { return Err("Invalid processing device".into()); } state.sender.send(Command::Configure(folders,paused,device,confidence)).map_err(|e|e.to_string())}
#[tauri::command]
pub fn reindex_photos(state:tauri::State<'_,Indexer>,folders:Vec<FolderRequest>)->Result<(),String>{state.sender.send(Command::Reindex(folders)).map_err(|e|e.to_string())}
#[tauri::command]
pub fn retry_indexing(state:tauri::State<'_,Indexer>,folders:Vec<FolderRequest>)->Result<(),String>{state.sender.send(Command::Retry(folders)).map_err(|e|e.to_string())}
#[derive(serde::Serialize)]
pub struct FailedPhoto { path: String, message: String }
#[tauri::command]
pub async fn failed_indexing(app:tauri::AppHandle,folders:Vec<FolderRequest>)->Result<Vec<FailedPhoto>,String>{
    tauri::async_runtime::spawn_blocking(move||{
        let catalog=app.state::<Catalog>(); let jobs=eligible(&catalog,&folders,&["failed"])?;
        let db=catalog.db.lock().map_err(|e|e.to_string())?;
        let mut query=db.prepare_cached("SELECT message FROM index_errors WHERE photo_id=?1").map_err(|e|e.to_string())?;
        let mut failures=Vec::new();
        for job in jobs.into_iter().take(50) {
            let message=query.query_row(params![job.id],|r|r.get(0)).unwrap_or_else(|_|"Unknown error".into());
            failures.push(FailedPhoto{path:job.path,message});
        }
        Ok(failures)
    }).await.map_err(|e|e.to_string())?
}
#[tauri::command]
pub async fn indexed_tags(app:tauri::AppHandle)->Result<HashMap<String,Vec<String>>,String>{
    tauri::async_runtime::spawn_blocking(move||{let catalog=app.state::<Catalog>();let db=catalog.db.lock().map_err(|e|e.to_string())?;let mut q=db.prepare("SELECT p.path,t.label FROM photo_tags t JOIN photos p ON p.id=t.photo_id WHERE p.indexing_status='indexed'").map_err(|e|e.to_string())?;let rows=q.query_map([],|r|Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?))).map_err(|e|e.to_string())?;let mut out:HashMap<String,Vec<String>>=HashMap::new();for row in rows{let(path,label)=row.map_err(|e|e.to_string())?;out.entry(path).or_default().push(label);}Ok(out)}).await.map_err(|e|e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn detector_indexes_catalog_photo_and_detects_file_changes() {
        let temp=std::env::temp_dir().join(format!("opsis-yolo-test-{}",std::process::id()));
        std::fs::create_dir_all(&temp).unwrap();
        let image_path=temp.join("photo.png");
        image::RgbImage::from_pixel(48,32,image::Rgb([60,120,80])).save(&image_path).unwrap();
        let path=image_path.to_str().unwrap().to_owned();
        let folder=temp.to_str().unwrap().to_owned();
        let (modified,size)=fingerprint(&image_path).unwrap();
        let catalog=Catalog::in_memory();
        {
            let db=catalog.db.lock().unwrap();
            db.execute("INSERT INTO photos(path,name,modified,size) VALUES(?1,'photo.png',?2,?3)",params![path,modified,size]).unwrap();
            db.execute("INSERT INTO folder_photos(folder,photo_id) VALUES(?1,1)",params![folder]).unwrap();
            db.execute("INSERT INTO photo_tags(photo_id,label,confidence,model_version) VALUES(1,'__stale_test__',0.9,'old')",[]).unwrap();
        }
        let folders=vec![FolderRequest{path:folder,recursive:false}];
        let job=eligible(&catalog,&folders,&["pending"]).unwrap().pop().unwrap();
        let mut detector=Detector::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("models/yolo11n_object365.onnx"), "cpu").unwrap();
        process(&catalog,&mut detector,&job,0.25).unwrap();
        assert_eq!(catalog.db.lock().unwrap().query_row("SELECT indexing_status FROM photos WHERE id=1",[],|r|r.get::<_,String>(0)).unwrap(),"indexed");
        assert_eq!(catalog.db.lock().unwrap().query_row("SELECT count(*) FROM photo_tags WHERE label='__stale_test__'",[],|r|r.get::<_,i64>(0)).unwrap(),0);
        reset(&catalog,&folders,&["indexed"]).unwrap();
        std::fs::write(&image_path,b"changed").unwrap();
        assert!(process(&catalog,&mut detector,&job,0.25).unwrap_err().contains("changed"));
        mark_failed(&catalog,&job,"changed").unwrap();
        assert_eq!(catalog.db.lock().unwrap().query_row("SELECT indexing_status FROM photos WHERE id=1",[],|r|r.get::<_,String>(0)).unwrap(),"failed");
        std::fs::remove_dir_all(temp).unwrap();
    }
}
