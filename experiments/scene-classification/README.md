# Scene classification experiment

This is a standalone test of the MIT-labeled ONNX export `onnx-community/TinyCLIP-ViT-8M-16-Text-3M-YFCC15M-ONNX` at revision `9463a9c508a344c837ffefe9d724f3827bf2dc79`. It is TinyCLIP, not Apple MobileCLIP. It reads photos and writes only to `output/`; it does not access the Opsis catalog or change original images.

Apple's MobileCLIP model license excludes product development; this experiment uses a different small model. Review all model and dataset terms independently before shipping.

## Run on this machine

From the `opsisv2` project folder:

```sh
cd experiments/scene-classification
PYTHONPATH=vendor python3 test_scenes.py
```

Pass one or more image paths to test your own files:

```sh
PYTHONPATH=vendor python3 test_scenes.py ../../src/assets/sample_photos/IMG_0175.jpg
```

## Setup on another machine

Requires Python 3.11 or newer, a network connection for setup, and about 100 MB for the full-precision model and tokenizer. From this folder:

```sh
python3 -m venv .venv
source .venv/bin/activate
python -m pip install -r requirements.txt
mkdir -p models
curl -fL -o models/model.onnx https://huggingface.co/onnx-community/TinyCLIP-ViT-8M-16-Text-3M-YFCC15M-ONNX/resolve/9463a9c508a344c837ffefe9d724f3827bf2dc79/onnx/model.onnx
curl -fL -o models/tokenizer.json https://huggingface.co/onnx-community/TinyCLIP-ViT-8M-16-Text-3M-YFCC15M-ONNX/resolve/9463a9c508a344c837ffefe9d724f3827bf2dc79/tokenizer.json
python test_scenes.py
```

The ONNX model checksum is validated before use. `test_scenes.py` uses CPU, applies EXIF orientation and CLIP image normalization, and prints the five highest-scoring descriptions. Full results, prompts, and timing are written to `output/results.json` and replaced each run. The model and output folders are ignored by Git.

Scores are cosine similarities, not calibrated probabilities. They depend on prompt wording and image content; this small, hand-picked sample does not establish a production tagging threshold. A whole-image center crop can omit content near the image edges. Times include both text and image model execution in the same ONNX graph; they are not an optimized indexing benchmark. No scene tags are saved by this experiment.

## Compare YOLO objects and TinyCLIP scenes

```sh
PYTHONPATH=vendor python3 compare_models.py
```

Pass image paths after the command to test other images. This runs both ONNX models independently and saves `output/combined-results.json`, with separate `object_tags` and `scene_candidates`. The three scene candidates are for review only; they are not accepted tags or probabilities. The object output uses a 0.25 threshold and the maximum score per class. This Python comparison uses its own image preprocessing and has not been verified as identical to the Rust production indexer.

## Experiment: save scores and rank by scene

```sh
PYTHONPATH=vendor python3 test_scenes.py
python3 rank_scenes.py import
python3 rank_scenes.py search forest
python3 rank_scenes.py search forest --minimum 0.33
python3 rank_scenes.py search forest --top-k 5
python3 rank_scenes.py search nature --expand-nature
```

The import replaces the contents of `output/scene-ranking.sqlite3` with the latest experiment results. It stores every scene score, the model hash, and the prompt; it does not touch the Opsis database. Search considers each photo’s top three scenes by default; `--top-k` changes this. The optional minimum is an experimental filter, not a validated threshold. Expanded nature ranks by the highest eligible score among nature, forest, sea, beach, mountains, and desert; it may miss or incorrectly include photos. Without a minimum, low-scoring matches in the top K are still returned.
