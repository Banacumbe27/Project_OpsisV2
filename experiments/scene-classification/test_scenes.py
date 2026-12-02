#!/usr/bin/env python3
"""Compare scene descriptions with local images; this does not modify Opsis data."""
import argparse
import hashlib
import json
from pathlib import Path
import sys
import time

ROOT = Path(__file__).resolve().parent
sys.path.insert(0, str(ROOT / 'vendor'))
import numpy as np
import onnxruntime as ort
from PIL import Image, ImageOps
from tokenizers import Tokenizer

MODEL_SHA256 = '31d28cb07209533d10fc4fef73ac324ce17de6741a2372e7e1531a4ac8fdaeb2'
LABELS = {
    'forest': 'a photo of a forest with trees',
    'sea': 'a photo of the sea or ocean',
    'beach': 'a photo of a beach by the sea',
    'mountains': 'a photo of mountains',
    'nature': 'a photo of a natural landscape',
    'buildings': 'a photo of buildings and architecture',
    'city': 'a photo of a city street',
    'indoors': 'a photo taken indoors inside a room',
    'desert': 'a photo of a desert with sand dunes',
    'road': 'a photo of a road',
    'person': 'a photo of a person',
    'food': 'a photo of food',
    'abstract': 'an abstract photo without a clear subject',
    'night': 'a photo taken at night',
}
SAMPLES = [
    'IMG_0175.jpg', 'IMG_0388.jpg', 'IMG_0262.jpg', 'IMG_0198.jpg',
    'IMG_0082.jpg', 'IMG_0421.jpg', 'IMG_0342.jpg', 'IMG_0320.jpg',
    'IMG_0225.jpg', 'IMG_0025.jpg', 'IMG_0152.jpg', 'IMG_0522.jpg',
]
MEAN = np.array([0.48145466, 0.4578275, 0.40821073], dtype=np.float32)
STD = np.array([0.26862954, 0.26130258, 0.27577711], dtype=np.float32)

def preprocess(path):
    with Image.open(path) as image:
        image = ImageOps.exif_transpose(image).convert('RGB')
        w, h = image.size
        scale = 224 / min(w, h)
        image = image.resize((int(w * scale), int(h * scale)), Image.Resampling.BICUBIC)
        w, h = image.size
        left, top = (w - 224) // 2, (h - 224) // 2
        image = image.crop((left, top, left + 224, top + 224))
        pixels = np.asarray(image, dtype=np.float32) / 255.0
        return ((pixels - MEAN) / STD).transpose(2, 0, 1)[None]

def main():
    parser = argparse.ArgumentParser(description='Test scene similarities with TinyCLIP.')
    parser.add_argument('images', nargs='*', type=Path, help='Image paths; defaults to the selected project samples')
    args = parser.parse_args()
    images = args.images or [ROOT / '../../src/assets/sample_photos' / name for name in SAMPLES]
    model = ROOT / 'models/model.onnx'
    if not model.is_file():
        raise SystemExit('Missing models/model.onnx; see README.md for setup.')
    if hashlib.file_digest(model.open('rb'), 'sha256').hexdigest() != MODEL_SHA256:
        raise SystemExit('Model checksum does not match the pinned TinyCLIP export.')
    tokenizer = Tokenizer.from_file(str(ROOT / 'models/tokenizer.json'))
    tokenizer.enable_padding(pad_id=49407, pad_token='<|endoftext|>')
    tokens = tokenizer.encode_batch(list(LABELS.values()))
    ids = np.asarray([token.ids for token in tokens], dtype=np.int64)
    mask = np.asarray([token.attention_mask for token in tokens], dtype=np.int64)
    options = ort.SessionOptions()
    options.intra_op_num_threads = 2
    session = ort.InferenceSession(str(model), sess_options=options, providers=['CPUExecutionProvider'])
    results = []
    for image_path in images:
        try:
            pixels = preprocess(image_path)
            start = time.perf_counter()
            _, _, text_vectors, image_vectors = session.run(None, {'input_ids': ids, 'attention_mask': mask, 'pixel_values': pixels})
            elapsed = (time.perf_counter() - start) * 1000
            image_vector = image_vectors[0] / np.linalg.norm(image_vectors[0])
            text_vectors = text_vectors / np.linalg.norm(text_vectors, axis=1, keepdims=True)
            scores = image_vector @ text_vectors.T
            ranked = sorted(zip(LABELS, scores.tolist()), key=lambda item: item[1], reverse=True)
            print(f'{image_path.name}: ' + ', '.join(f'{label} {score:.3f}' for label, score in ranked[:5]) + f' ({elapsed:.0f} ms)')
            results.append({'image': str(image_path), 'inference_ms': round(elapsed, 2), 'scores': [{'label': label, 'cosine_similarity': round(score, 5)} for label, score in ranked]})
        except (OSError, ValueError, RuntimeError) as error:
            print(f'{image_path}: ERROR {error}', file=sys.stderr)
            results.append({'image': str(image_path), 'error': str(error)})
    output = ROOT / 'output'
    output.mkdir(exist_ok=True)
    (output / 'results.json').write_text(json.dumps({'model': 'onnx-community/TinyCLIP-ViT-8M-16-Text-3M-YFCC15M-ONNX', 'model_sha256': MODEL_SHA256, 'provider': 'CPUExecutionProvider', 'prompts': LABELS, 'results': results}, indent=2))
    if any('error' in result for result in results):
        raise SystemExit(1)

if __name__ == '__main__':
    main()
