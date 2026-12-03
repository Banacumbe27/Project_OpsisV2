# PP-OCRv6 isolated experiment

From the project root, set up an isolated environment and run:

```sh
python3 -m venv experiments/ocr/.venv
experiments/ocr/.venv/bin/pip install -r experiments/ocr/requirements.txt
experiments/ocr/.venv/bin/python experiments/ocr/test_ocr.py
```

Pass image paths as arguments to test your own images. With no arguments, the script creates a synthetic sample in `output/`. Results and bounding boxes are written to `output/results.json`. The default synthetic sample uses an Arial font at a macOS system path.

The detector postprocessing uses a simple threshold, rectangular contours, and padding; it is not the official PaddleOCR polygon and unclip implementation. Results, timing, and confidence scores are exploratory, not a production quality benchmark. All inference runs locally on the CPU. The input images are not modified.
