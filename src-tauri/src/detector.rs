use std::{collections::HashMap, path::Path};
use image::{ImageDecoder, imageops::FilterType};
use ndarray::Array4;
use ort::{session::Session, value::TensorRef};
use sha2::{Digest, Sha256};

pub const MODEL_VERSION: &str = "yolo11n-objects365-ed5cf646-v1-c025";
const SIZE: u32 = 640;
const THRESHOLD: f32 = 0.25;

pub struct Detector { session: Session, labels: Vec<String>, _environment: ort::environment::Environment }

impl Detector {
    pub fn load(path: &Path, mode: &str) -> Result<Self, String> {
        let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
        if format!("{:x}", Sha256::digest(&bytes)) != "ed5cf646abcd8ac1ca28d4c5c2e0f07977c3493969758c05a0f666263cbaf579" { return Err("The YOLO model does not match the supported model file.".into()); }
        let environment = crate::ort_environment()?.clone();
        let session = crate::model_session(&environment, path, mode)?;
        let names = session.metadata().map_err(|e| e.to_string())?.custom("names");
        if names.as_deref() != Some(include_str!("../models/model-names.txt")) { return Err("Model label mapping does not match the supported YOLO model.".into()); }
        let labels: Vec<String> = serde_json::from_str(include_str!("../models/labels.json")).map_err(|e| e.to_string())?;
        if labels.len() != 365 { return Err("Unexpected number of model labels.".into()); }
        Ok(Self { session, labels, _environment: environment })
    }
    pub fn detect(&mut self, path: &Path) -> Result<Vec<(String, f32)>, String> {
        let reader = image::ImageReader::open(path).map_err(|e| e.to_string())?.with_guessed_format().map_err(|e| e.to_string())?;
        let mut decoder = reader.into_decoder().map_err(|e| e.to_string())?;
        let (image_width, image_height) = decoder.dimensions();
        if u64::from(image_width) * u64::from(image_height) > 80_000_000 { return Err("Image exceeds the 80-megapixel indexing limit.".into()); }
        let orientation = decoder.orientation().map_err(|e| e.to_string())?;
        let mut image = image::DynamicImage::from_decoder(decoder).map_err(|e| e.to_string())?;
        image.apply_orientation(orientation);
        let source = image.to_rgb8();
        let (width, height) = source.dimensions();
        if width == 0 || height == 0 { return Err("Image is empty".into()); }
        let scale = (SIZE as f32 / width as f32).min(SIZE as f32 / height as f32);
        let nw = ((width as f32 * scale).round() as u32).max(1);
        let nh = ((height as f32 * scale).round() as u32).max(1);
        let left = (SIZE - nw) / 2; let top = (SIZE - nh) / 2;
        let resized = image::imageops::resize(&source, nw, nh, FilterType::Triangle);
        let mut input = Array4::<f32>::from_elem((1, 3, SIZE as usize, SIZE as usize), 114.0 / 255.0);
        for (x,y,pixel) in resized.enumerate_pixels() { for c in 0..3 { input[[0,c,(y+top) as usize,(x+left) as usize]] = pixel[c] as f32 / 255.0; } }
        let outputs = self.session.run(ort::inputs![TensorRef::from_array_view(&input).map_err(|e| e.to_string())?]).map_err(|e| e.to_string())?;
        let (shape, values) = outputs[0].try_extract_tensor::<f32>().map_err(|e| e.to_string())?;
        if shape.as_ref() != [1, 369, 8400] { return Err(format!("Unexpected model output shape: {shape:?}")); }
        let mut best: HashMap<usize, f32> = HashMap::new();
        for i in 0..8400 {
            let Some((class, score)) = (0..self.labels.len()).map(|class| (class, values[(4+class)*8400+i])).max_by(|a,b| a.1.total_cmp(&b.1)) else { continue };
            if score.is_finite() && (THRESHOLD..=1.0).contains(&score) { best.entry(class).and_modify(|v| *v = v.max(score)).or_insert(score); }
        }
        let mut tags: Vec<_> = best.into_iter().map(|(class, score)| (self.labels[class].clone(), score)).collect();
        tags.sort_by(|a,b| a.0.cmp(&b.0));
        Ok(tags)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn identifies_person_in_sample() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let mut detector = Detector::load(&root.join("models/yolo11n_object365.onnx"), "cpu").unwrap();
        let tags = detector.detect(&root.join("../src/assets/sample_photos/IMG_0025.jpg")).unwrap();
        assert!(tags.iter().any(|(label, score)| label == "Person" && *score >= 0.25), "tags: {tags:?}");
    }
}
