# Object detection experiment

Runs the project's Objects365 ONNX model with Rust and ONNX Runtime on CPU. It does not access the Opsis database or change the original image.

From the `opsisv2` project directory:

```sh
cd experiments/object-detection
cargo run --release -- ../../src/assets/sample_photos/IMG_0025.jpg
```

Or put your own JPEG, PNG, or WebP in `samples/` and run:

```sh
cargo run --release -- samples/my-photo.jpg
```

The first build downloads Rust dependencies and the ONNX Runtime binary. The program reads `../../src-tauri/models/yolo11n_object365.onnx` and checks its embedded labels against `model-names.txt` and `labels.json`.

Every run replaces the files in `output/`:

- `annotated.png`: the original image with green detection boxes. Boxes are not labeled; match their coordinates to the JSON report.
- `detections.json`: detected labels, confidence scores (0–1), and boxes in original image pixels, as `[left, top, right, bottom]`. The inference time excludes image decoding and preprocessing.

The terminal also prints each label and confidence. If no detections reach the threshold, the program still produces an unmarked image and a report with an empty list.

The current test uses 640×640 letterboxing, a confidence threshold of 0.25, and per-class non-maximum suppression at IoU 0.45. These are experimental values, not accuracy guarantees. The image is decoded without applying EXIF orientation. It does not yet compare its results with an Ultralytics reference, so preprocessing and outputs still need independent validation before app integration.

`output/`, `samples/`, and `target/` are ignored by Git. Delete their contents to clean up; keep the model and experiment source if you want to run it again.
