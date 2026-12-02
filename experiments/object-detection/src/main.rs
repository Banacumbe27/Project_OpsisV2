use std::{env,error::Error,fs,path::{Path,PathBuf},time::Instant};
use image::{imageops::FilterType,Rgb};
use ndarray::Array4;
use ort::{session::Session,value::TensorRef};
use serde::Serialize;
const N: u32=640;
#[derive(Clone,Serialize)] struct Detection { label:String, confidence:f32, box_xyxy:[f32;4] }
#[derive(Serialize)] struct Report { image:String, model:String, original_size:[u32;2], input_size:[u32;2], confidence_threshold:f32, nms_iou:f32, inference_ms:u128, detections:Vec<Detection> }
fn iou(a:&[f32;4],b:&[f32;4])->f32 { let i=(a[2].min(b[2])-a[0].max(b[0])).max(0.)*(a[3].min(b[3])-a[1].max(b[1])).max(0.); let u=(a[2]-a[0])*(a[3]-a[1])+(b[2]-b[0])*(b[3]-b[1])-i; if u>0. {i/u} else {0.} }
fn main()->Result<(),Box<dyn Error>> {
 let image_path=env::args_os().nth(1).map(PathBuf::from).ok_or("Usage: cargo run --release -- <image-path>")?;
 let root=Path::new(env!("CARGO_MANIFEST_DIR")); let model=root.join("../../src-tauri/models/yolo11n_object365.onnx");
 let labels:Vec<String>=serde_json::from_str(include_str!("../labels.json"))?;
 let env=ort::init().build()?; let mut session=Session::builder(&env)?.commit_from_file(&model)?;
 if session.metadata()?.custom("names").as_deref()!=Some(include_str!("../model-names.txt")) || labels.len()!=365 {return Err("Model labels do not match the verified label mapping".into())}
 println!("Inputs: {:?}\nOutputs: {:?}\nLabels: {}",session.inputs(),session.outputs(),labels.len());
 let source=image::open(&image_path)?.to_rgb8(); let (w,h)=source.dimensions(); if w==0||h==0{return Err("Empty image".into())}
 let scale=(N as f32/w as f32).min(N as f32/h as f32); let nw=((w as f32*scale).round() as u32).max(1); let nh=((h as f32*scale).round() as u32).max(1); let left=(N-nw)/2; let top=(N-nh)/2;
 let resized=image::imageops::resize(&source,nw,nh,FilterType::Triangle); let mut input=Array4::<f32>::from_elem((1,3,N as usize,N as usize),114./255.);
 for (x,y,p) in resized.enumerate_pixels(){for c in 0..3{input[[0,c,(y+top)as usize,(x+left)as usize]]=p[c]as f32/255.;}}
 let start=Instant::now(); let outputs=session.run(ort::inputs![TensorRef::from_array_view(&input)?])?; let elapsed=start.elapsed().as_millis();
 let (shape,v)=outputs[0].try_extract_tensor::<f32>()?; if shape.as_ref()!=[1,369,8400]{return Err(format!("Unexpected output shape: {shape:?}").into())}
 let n=8400; let mut candidates=Vec::new();
 for i in 0..n {let (class,score)=(0..labels.len()).map(|c|(c,v[(4+c)*n+i])).max_by(|a,b|a.1.total_cmp(&b.1)).unwrap(); if !score.is_finite()||score<0.25{continue} let cx=v[i];let cy=v[n+i];let bw=v[2*n+i];let bh=v[3*n+i];
 let b=[((cx-bw/2.-left as f32)/scale).clamp(0.,w as f32),((cy-bh/2.-top as f32)/scale).clamp(0.,h as f32),((cx+bw/2.-left as f32)/scale).clamp(0.,w as f32),((cy+bh/2.-top as f32)/scale).clamp(0.,h as f32)]; if b.iter().any(|x|!x.is_finite())||b[2]<=b[0]||b[3]<=b[1]{continue} candidates.push(Detection{label:labels[class].clone(),confidence:score,box_xyxy:b});}
 candidates.sort_by(|a,b|b.confidence.total_cmp(&a.confidence));let mut kept:Vec<Detection>=Vec::new(); for d in candidates{if !kept.iter().any(|k|k.label==d.label&&iou(&k.box_xyxy,&d.box_xyxy)>0.45){kept.push(d);if kept.len()==300{break}}}
 let mut annotated=source; for d in &kept {let b=d.box_xyxy;let x1=(b[0] as u32).min(w-1);let x2=(b[2] as u32).min(w-1);let y1=(b[1] as u32).min(h-1);let y2=(b[3] as u32).min(h-1);for o in 0..3{for x in x1..=x2{annotated.put_pixel(x,(y1+o).min(h-1),Rgb([74,255,148]));annotated.put_pixel(x,y2.saturating_sub(o),Rgb([74,255,148]));}for y in y1..=y2{annotated.put_pixel((x1+o).min(w-1),y,Rgb([74,255,148]));annotated.put_pixel(x2.saturating_sub(o),y,Rgb([74,255,148]));}}}
 let out=root.join("output");fs::create_dir_all(&out)?; let annotated_path = out.join("annotated.png"); if annotated_path.exists() && fs::canonicalize(&image_path)? == fs::canonicalize(&annotated_path)? { return Err("Input image cannot be the experiment output file".into()); } annotated.save(annotated_path)?;
 let report=Report{image:image_path.display().to_string(),model:model.display().to_string(),original_size:[w,h],input_size:[N,N],confidence_threshold:0.25,nms_iou:0.45,inference_ms:elapsed,detections:kept};
 fs::write(out.join("detections.json"),serde_json::to_string_pretty(&report)?)?;println!("Inference: {elapsed} ms; {} detections",report.detections.len());for d in &report.detections{println!("  {:<24} {:.1}% {:?}",d.label,d.confidence*100.,d.box_xyxy)}println!("Results: {}",out.display());Ok(())
}
