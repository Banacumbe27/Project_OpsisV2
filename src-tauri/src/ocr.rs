use std::{path::Path, collections::{HashSet, VecDeque}, sync::mpsc, thread};
use image::{DynamicImage, GenericImageView, ImageDecoder, imageops::FilterType};
use ndarray::Array4;
use ort::{session::Session, value::TensorRef};
use rusqlite::params;
use tauri::{Emitter, Manager};
use crate::catalog::{Catalog, FolderRequest};

const VERSION: &str = "ppocrv6-small-1";
struct Model { detection: Session, recognition: Session, keys: Vec<String> }
impl Model {
 fn load(app: &tauri::AppHandle) -> Result<Self,String> {
  let model_dir=crate::models::module_dir(app,"text")?;
  let env=crate::ort_environment()?;
  let mut keys=vec![String::new()]; keys.extend(std::fs::read_to_string(model_dir.join("ppocrv6-keys.txt")).map_err(|e|e.to_string())?.lines().map(str::to_string)); keys.push(" ".into());
  Ok(Self{detection:crate::model_session(env,&model_dir.join("ppocrv6-det-s.onnx"),"cpu")?,recognition:crate::model_session(env,&model_dir.join("ppocrv6-rec-s.onnx"),"cpu")?,keys})
 }
 fn recognize(&mut self, image: &DynamicImage) -> Result<String,String> {
  let (w,h)=image.dimensions(); if w==0 || h==0 { return Ok(String::new()); }
  let nw=((48.0*w as f32/h as f32).ceil() as u32).clamp(1,640); let resized=image.resize_exact(nw,48,FilterType::Triangle).to_rgb8();
  let mut tensor=Array4::<f32>::zeros((1,3,48,nw.max(320) as usize));
  for (x,y,p) in resized.enumerate_pixels(){for c in 0..3{tensor[[0,c,y as usize,x as usize]]=(p[2-c] as f32/255.0-0.5)/0.5;}}
  let out=self.recognition.run(ort::inputs![TensorRef::from_array_view(&tensor).map_err(|e|e.to_string())?]).map_err(|e|e.to_string())?;
  let (shape,data)=out[0].try_extract_tensor::<f32>().map_err(|e|e.to_string())?; let dims=shape.as_ref(); if dims.len()!=3 || dims[2] as usize!=self.keys.len(){return Err("OCR dictionary does not match recognition model".into());}
  let classes=dims[2] as usize; let mut last=usize::MAX; let mut text=String::new(); let mut sum=0.0; let mut count=0;
  for row in data.chunks_exact(classes){let (index,score)=row.iter().copied().enumerate().max_by(|a,b|a.1.total_cmp(&b.1)).unwrap();if index!=0 && index!=last {text.push_str(&self.keys[index]);sum+=score;count+=1}last=index;}
  if count==0 || sum/(count as f32) < 0.5 {Ok(String::new())} else {Ok(text)}
 }
 fn detect(&mut self,path:&Path)->Result<String,String>{
  let mut decoder=image::ImageReader::open(path).map_err(|e|e.to_string())?.with_guessed_format().map_err(|e|e.to_string())?.into_decoder().map_err(|e|e.to_string())?;
  let (width,height)=decoder.dimensions(); if width==0 || height==0 || u64::from(width)*u64::from(height)>80_000_000 {return Err("Image dimensions exceed OCR limit".into())}
  let orientation=decoder.orientation().map_err(|e|e.to_string())?; let mut image=DynamicImage::from_decoder(decoder).map_err(|e|e.to_string())?; image.apply_orientation(orientation);
  let(w,h)=image.dimensions();let scale=(960.0/(w.max(h) as f32)).min(1.0);let rw=(((w as f32*scale/32.0).round() as u32)*32).max(32);let rh=(((h as f32*scale/32.0).round() as u32)*32).max(32);
  let resized=image.resize_exact(rw,rh,FilterType::Triangle).to_rgb8();let mut input=Array4::<f32>::zeros((1,3,rh as usize,rw as usize)); let mean=[0.485,0.456,0.406];let std=[0.229,0.224,0.225];
  for(x,y,p)in resized.enumerate_pixels(){for c in 0..3{input[[0,c,y as usize,x as usize]]=(p[c] as f32/255.0-mean[c])/std[c];}}
  let boxes={let out=self.detection.run(ort::inputs![TensorRef::from_array_view(&input).map_err(|e|e.to_string())?]).map_err(|e|e.to_string())?; let(shape,data)=out[0].try_extract_tensor::<f32>().map_err(|e|e.to_string())?;let dims=shape.as_ref();if dims.len()!=4{return Err("Unexpected OCR detection output".into())} let mh=dims[2] as usize;let mw=dims[3] as usize;let mut visited=vec![false;mw*mh];let mut boxes=Vec::new();
  for start in 0..mw*mh{if visited[start]||data[start]<=0.3{continue}visited[start]=true;let mut queue=VecDeque::from([start]);let(mut x0,mut x1,mut y0,mut y1)=(mw,0,mh,0);let mut sum=0.0;let mut n=0;while let Some(i)=queue.pop_front(){let x=i%mw;let y=i/mw;x0=x0.min(x);x1=x1.max(x);y0=y0.min(y);y1=y1.max(y);sum+=data[i];n+=1;for(dx,dy)in [(-1,0),(1,0),(0,-1),(0,1)]{let nx=x as isize+dx;let ny=y as isize+dy;if nx>=0&&ny>=0&&(nx as usize)<mw&&(ny as usize)<mh{let k=ny as usize*mw+nx as usize;if !visited[k]&&data[k]>0.3{visited[k]=true;queue.push_back(k)}}}}let bw=x1-x0+1;let bh=y1-y0+1;if bw<5||bh<4||sum/(n as f32)<0.35 {continue}let pad=(bh as f32*0.6) as usize;boxes.push(((x0.saturating_sub(pad)*w as usize/mw) as u32,(y0.saturating_sub(pad)*h as usize/mh) as u32,((x1+pad).min(mw-1)*w as usize/mw) as u32,((y1+pad).min(mh-1)*h as usize/mh) as u32));if boxes.len()>=200 {break}}
  boxes};let mut lines=Vec::new();for(x0,y0,x1,y1)in boxes{if x1<=x0||y1<=y0{continue}let text=self.recognize(&image.crop_imm(x0,y0,x1-x0,y1-y0))?;if !text.is_empty(){lines.push((y0,x0,text));}}lines.sort_by_key(|x|(x.0,x.1));Ok(lines.into_iter().map(|x|x.2).collect::<Vec<_>>().join("\n"))
 }
}
#[derive(Clone,serde::Serialize)] struct Progress{running:bool,error:Option<String>}
enum Message { Configure((Vec<FolderRequest>,bool)), Stop(mpsc::Sender<()>) }
pub struct OcrWorker(mpsc::Sender<Message>);
impl OcrWorker{pub fn stop(&self)->Result<(),String>{let(tx,rx)=mpsc::channel();self.0.send(Message::Stop(tx)).map_err(|e|e.to_string())?;rx.recv().map_err(|e|e.to_string())}pub fn new(app:tauri::AppHandle)->Self{let(tx,rx)=mpsc::channel::<Message>();thread::spawn(move||{let mut model=None;while let Ok(message)=rx.recv(){let(mut folders,mut enabled)=match message{Message::Stop(done)=>{model=None;let _=done.send(());continue},Message::Configure(c)=>c};'again:loop{while let Ok(message)=rx.try_recv(){match message{Message::Stop(done)=>{model=None;let _=done.send(());enabled=false},Message::Configure(v)=>{folders=v.0;enabled=v.1}}}if !enabled{let _=app.emit("ocr-progress",Progress{running:false,error:None});break}let jobs=match pending(&app.state::<Catalog>(),&folders){Ok(v)=>v,Err(e)=>{let _=app.emit("ocr-progress",Progress{running:false,error:Some(e)});break}};let _=app.emit("ocr-progress",Progress{running:!jobs.is_empty(),error:None});for (id,path,modified,size) in jobs{if let Ok(message)=rx.try_recv(){match message{Message::Stop(done)=>{model=None;let _=done.send(());enabled=false},Message::Configure(v)=>{folders=v.0;enabled=v.1}}continue 'again}if model.is_none(){match Model::load(&app){Ok(m)=>model=Some(m),Err(e)=>{let _=app.emit("ocr-progress",Progress{running:false,error:Some(e)});break 'again}}}let result=model.as_mut().unwrap().detect(Path::new(&path));let db=app.state::<Catalog>();if let Ok(db)=db.db.lock(){let (status,text,error)=match result{Ok(t)=>("indexed",t,None),Err(e)=>("failed",String::new(),Some(e))};let _=db.execute("INSERT INTO ocr_index(photo_id,status,text,error,model_version) SELECT id,?1,?2,?3,?4 FROM photos WHERE id=?5 AND modified IS ?6 AND size IS ?7 ON CONFLICT(photo_id) DO UPDATE SET status=excluded.status,text=excluded.text,error=excluded.error,model_version=excluded.model_version",params![status,text,error,VERSION,id,modified,size]);}let _=app.emit("ocr-progress",Progress{running:true,error:None});}let _=app.emit("ocr-progress",Progress{running:false,error:None});break}model=None;}});Self(tx)}}
fn pending(c:&Catalog,folders:&[FolderRequest])->Result<Vec<(i64,String,Option<i64>,Option<i64>)>,String>{let db=c.db.lock().map_err(|e|e.to_string())?;let mut q=db.prepare("SELECT p.id,p.path,p.modified,p.size FROM photos p JOIN folder_photos f ON f.photo_id=p.id LEFT JOIN ocr_index o ON o.photo_id=p.id WHERE f.folder=?1 AND (o.photo_id IS NULL OR (o.status='indexed' AND o.model_version != ?2))").map_err(|e|e.to_string())?;let mut seen=HashSet::new();let mut out=Vec::new();for f in folders{for item in q.query_map(params![f.path,VERSION],|r|Ok((r.get::<_,i64>(0)?,r.get::<_,String>(1)?,r.get::<_,Option<i64>>(2)?,r.get::<_,Option<i64>>(3)?))).map_err(|e|e.to_string())?{let item=item.map_err(|e|e.to_string())?;if !f.recursive&&Path::new(&item.1).parent()!=Some(Path::new(&f.path)){continue}if seen.insert(item.0){out.push(item)}}}Ok(out)}
#[tauri::command]pub fn configure_ocr(worker:tauri::State<'_,OcrWorker>,folders:Vec<FolderRequest>,enabled:bool)->Result<(),String>{worker.0.send(Message::Configure((folders,enabled))).map_err(|e|e.to_string())}
#[tauri::command]pub async fn ocr_search(app:tauri::AppHandle,query:String)->Result<Vec<String>,String>{tauri::async_runtime::spawn_blocking(move||{let words:Vec<String>=query.split_whitespace().filter(|w|!w.is_empty()).map(|w|format!("\"{}\"",w.replace('"',"\"\""))).collect();if words.is_empty(){return Ok(Vec::new())}let c=app.state::<Catalog>();let db=c.db.lock().map_err(|e|e.to_string())?;let mut q=db.prepare("SELECT p.path FROM ocr_fts f JOIN photos p ON p.id=f.rowid WHERE ocr_fts MATCH ?1").map_err(|e|e.to_string())?;let rows=q.query_map([words.join(" AND ")],|r|r.get(0)).map_err(|e|e.to_string())?;rows.collect::<Result<Vec<String>,_>>().map_err(|e|e.to_string())}).await.map_err(|e|e.to_string())?}

#[cfg(test)]
mod tests {
 use super::*;
 #[test] fn reads_sample_with_real_models() {
  let root=std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")); let path=root.join("../experiments/ocr/output/sample.png");
  if !path.exists(){return}
  let env=crate::ort_environment().unwrap();let dir=root.join("models");let mut keys=vec![String::new()];keys.extend(std::fs::read_to_string(dir.join("ppocrv6-keys.txt")).unwrap().lines().map(str::to_string));keys.push(" ".into());
  let mut model=Model{detection:crate::model_session(env,&dir.join("ppocrv6-det-s.onnx"),"cpu").unwrap(),recognition:crate::model_session(env,&dir.join("ppocrv6-rec-s.onnx"),"cpu").unwrap(),keys};
  let text=model.detect(&path).unwrap();assert!(text.contains("COFFEE"),"{text}");
 }
}

#[derive(Default,serde::Serialize)]
pub struct OcrCounts { indexed:u64, pending:u64, failed:u64 }
fn scoped_ids(c:&Catalog,folders:&[FolderRequest])->Result<Vec<(i64,String)>,String>{let db=c.db.lock().map_err(|e|e.to_string())?;let mut q=db.prepare("SELECT p.id,p.path,COALESCE(CASE WHEN o.status='indexed' AND o.model_version != ?2 THEN 'pending' ELSE o.status END,'pending') FROM photos p JOIN folder_photos f ON f.photo_id=p.id LEFT JOIN ocr_index o ON o.photo_id=p.id WHERE f.folder=?1").map_err(|e|e.to_string())?;let mut seen=HashSet::new();let mut out=Vec::new();for f in folders {for row in q.query_map(params![f.path,VERSION],|r|Ok((r.get::<_,i64>(0)?,r.get::<_,String>(1)?,r.get::<_,String>(2)?))).map_err(|e|e.to_string())?{let(id,path,status)=row.map_err(|e|e.to_string())?;if !f.recursive && Path::new(&path).parent()!=Some(Path::new(&f.path)){continue}if seen.insert(id){out.push((id,status))}}}Ok(out)}
#[tauri::command]pub async fn ocr_counts(app:tauri::AppHandle,folders:Vec<FolderRequest>)->Result<OcrCounts,String>{tauri::async_runtime::spawn_blocking(move||{let c=app.state::<Catalog>();let mut counts=OcrCounts::default();for(_,status) in scoped_ids(&c,&folders)?{match status.as_str(){"indexed"=>counts.indexed+=1,"failed"=>counts.failed+=1,_=>counts.pending+=1}}Ok(counts)}).await.map_err(|e|e.to_string())?}
#[tauri::command]pub async fn reindex_ocr(app:tauri::AppHandle,folders:Vec<FolderRequest>)->Result<(),String>{tauri::async_runtime::spawn_blocking(move||{let c=app.state::<Catalog>();let ids=scoped_ids(&c,&folders)?;let mut db=c.db.lock().map_err(|e|e.to_string())?;let tx=db.transaction().map_err(|e|e.to_string())?;for(id,_) in ids {tx.execute("DELETE FROM ocr_index WHERE photo_id=?1",[id]).map_err(|e|e.to_string())?;}tx.commit().map_err(|e|e.to_string())}).await.map_err(|e|e.to_string())?}
