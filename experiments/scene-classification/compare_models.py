#!/usr/bin/env python3
"""Compare object detections and scene candidates without writing to the catalog."""
import argparse
import json
from pathlib import Path
import time
from test_scenes import ROOT, LABELS, preprocess, Tokenizer, ort, np, Image, ImageOps

PROJECT = ROOT.parent.parent

def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('images', nargs='*', type=Path)
    args = parser.parse_args()
    images = args.images or [PROJECT / 'src/assets/sample_photos' / f'IMG_{n}.jpg' for n in ('0175', '0262', '0082', '0025', '0320', '0225')]
    yolo = ort.InferenceSession(str(PROJECT / 'src-tauri/models/yolo11n_object365.onnx'), providers=['CPUExecutionProvider'])
    clip = ort.InferenceSession(str(ROOT / 'models/model.onnx'), providers=['CPUExecutionProvider'])
    labels = json.loads((ROOT.parent / 'object-detection/labels.json').read_text())
    tokenizer = Tokenizer.from_file(str(ROOT / 'models/tokenizer.json'))
    tokenizer.enable_padding(pad_id=49407, pad_token='<|endoftext|>')
    tokens = tokenizer.encode_batch(list(LABELS.values()))
    ids = np.asarray([token.ids for token in tokens], dtype=np.int64)
    mask = np.asarray([token.attention_mask for token in tokens], dtype=np.int64)
    results = []
    for path in images:
        with Image.open(path) as image:
            image = ImageOps.exif_transpose(image).convert('RGB')
            w, h = image.size
            scale = min(640 / w, 640 / h)
            nw, nh = max(1, round(w * scale)), max(1, round(h * scale))
            resized = image.resize((nw, nh), Image.Resampling.BILINEAR)
            padded = Image.new('RGB', (640, 640), (114, 114, 114))
            padded.paste(resized, ((640 - nw) // 2, (640 - nh) // 2))
            yolo_input = np.asarray(padded, dtype=np.float32).transpose(2, 0, 1)[None] / 255
        start = time.perf_counter()
        raw = yolo.run(None, {'images': yolo_input})[0][0]
        scores = raw[4:]
        best_classes = scores.argmax(axis=0)
        best_scores = scores.max(axis=0)
        object_tags = []
        for class_id in np.unique(best_classes[best_scores >= 0.25]):
            confidence = float(best_scores[(best_classes == class_id)].max())
            object_tags.append({'tag': labels[int(class_id)], 'confidence': round(confidence, 4)})
        object_tags.sort(key=lambda tag: -tag['confidence'])
        _, _, text, image = clip.run(None, {'input_ids': ids, 'attention_mask': mask, 'pixel_values': preprocess(path)})
        scene_scores = (image[0] / np.linalg.norm(image[0])) @ (text / np.linalg.norm(text, axis=1, keepdims=True)).T
        ranked = sorted(zip(LABELS, scene_scores.tolist()), key=lambda x: -x[1])
        # Top three are candidates for manual review, not automatically accepted tags.
        scene_candidates = [{'tag': name, 'similarity': round(score, 4)} for name, score in ranked[:3]]
        results.append({'image': str(path), 'object_tags': object_tags, 'scene_candidates': scene_candidates, 'seconds': round(time.perf_counter() - start, 3)})
        print(f'{path.name}: objects={[x["tag"] for x in object_tags]}; scene candidates={[x["tag"] for x in scene_candidates]}')
    output = ROOT / 'output' / 'combined-results.json'
    output.parent.mkdir(exist_ok=True)
    output.write_text(json.dumps({'note': 'Scene results are top-three candidates, not validated tags. Scores are not probabilities.', 'results': results}, indent=2))
    print(f'Results: {output}')

if __name__ == '__main__':
    main()
