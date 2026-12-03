import argparse, json, time
from pathlib import Path
import cv2
import numpy as np
import onnxruntime as ort
from PIL import Image, ImageDraw, ImageFont

ROOT = Path(__file__).resolve().parents[2]
MODELS = ROOT / 'src-tauri/models'
OUT = Path(__file__).resolve().parent / 'output'

def synthetic():
    OUT.mkdir(exist_ok=True)
    image = Image.new('RGB', (1000, 500), 'white')
    draw = ImageDraw.Draw(image)
    font = ImageFont.truetype('/System/Library/Fonts/Supplemental/Arial.ttf', 50)
    for y, text in [(45, 'COFFEE SHOP'), (145, 'Receipt 12345'), (245, 'Hello world'), (345, 'Xin chào Việt Nam')]: draw.text((45, y), text, fill='black', font=font)
    path = OUT / 'sample.png'; image.save(path); return path

def recognize(session, crop, keys):
    h, w = crop.shape[:2]; neww = min(640, max(1, int(np.ceil(48*w/h))))
    resized = cv2.resize(crop, (neww, 48)).astype(np.float32) / 255
    resized = (resized - .5) / .5
    tensor = np.zeros((1, 3, 48, max(320, neww)), dtype=np.float32)
    tensor[0, :, :, :neww] = resized.transpose(2, 0, 1)
    scores = session.run(None, {session.get_inputs()[0].name: tensor})[0][0]
    ids = scores.argmax(axis=-1); confidence = scores.max(axis=-1)
    chars, probs, previous = [], [], -1
    for i, score in zip(ids, confidence):
        i = int(i)
        if i != 0 and i != previous and i < len(keys): chars.append(keys[i]); probs.append(float(score))
        previous = i
    return ''.join(chars), round(float(np.mean(probs)), 3) if probs else 0

def run(path):
    opts = ort.SessionOptions(); opts.intra_op_num_threads = 2
    det = ort.InferenceSession(str(MODELS/'ppocrv6-det-s.onnx'), opts, providers=['CPUExecutionProvider'])
    rec = ort.InferenceSession(str(MODELS/'ppocrv6-rec-s.onnx'), opts, providers=['CPUExecutionProvider'])
    keys = [''] + (MODELS/'ppocrv6-keys.txt').read_text(encoding='utf-8').splitlines() + [' ']
    image = cv2.imread(str(path)); h,w = image.shape[:2]
    scale = min(1., 960/max(h,w)); rh=max(32,round(h*scale/32)*32); rw=max(32,round(w*scale/32)*32)
    rgb = cv2.cvtColor(cv2.resize(image,(rw,rh)),cv2.COLOR_BGR2RGB).astype(np.float32)/255
    tensor = ((rgb - np.array([.485,.456,.406],np.float32)) / np.array([.229,.224,.225],np.float32)).transpose(2,0,1)[None].astype(np.float32)
    start=time.perf_counter(); mask=det.run(None,{det.get_inputs()[0].name:tensor})[0][0,0]; dettime=time.perf_counter()-start
    contours,_=cv2.findContours((mask > .3).astype(np.uint8),cv2.RETR_LIST,cv2.CHAIN_APPROX_SIMPLE)
    results=[]
    for contour in contours:
        x,y,bw,bh=cv2.boundingRect(contour)
        if bw < 5 or bh < 4: continue
        if float(mask[y:y+bh,x:x+bw].mean()) < .35: continue
        pad=max(3,round(bh*.6)); x0=max(0,int((x-pad)*w/rw)); y0=max(0,int((y-pad)*h/rh)); x1=min(w,int((x+bw+pad)*w/rw)); y1=min(h,int((y+bh+pad)*h/rh))
        crop=image[y0:y1,x0:x1]
        if crop.size == 0: continue
        text,conf=recognize(rec,crop,keys)
        if text: results.append({'text':text,'confidence':conf,'box':[x0,y0,x1,y1]})
    results.sort(key=lambda r:(r['box'][1]//20,r['box'][0]))
    return {'image':str(path),'detection_seconds':round(dettime,3),'total_seconds':round(time.perf_counter()-start,3),'results':results}

if __name__=='__main__':
    parser=argparse.ArgumentParser();parser.add_argument('images',nargs='*');args=parser.parse_args(); paths=[Path(p) for p in args.images] or [synthetic()]; result=[run(p) for p in paths]; OUT.mkdir(exist_ok=True); (OUT/'results.json').write_text(json.dumps(result,ensure_ascii=False,indent=2)); print(json.dumps(result,ensure_ascii=False,indent=2))
