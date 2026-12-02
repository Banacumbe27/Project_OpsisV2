#!/usr/bin/env python3
"""Store experiment scores in a separate SQLite database and rank photos."""
import argparse
import json
import sqlite3
from pathlib import Path

ROOT = Path(__file__).resolve().parent
DATABASE = ROOT / 'output' / 'scene-ranking.sqlite3'
RESULTS = ROOT / 'output' / 'results.json'
NATURE = ('nature', 'forest', 'sea', 'beach', 'mountains', 'desert')

def main():
    parser = argparse.ArgumentParser(description='Import scene experiment scores or rank saved photos.')
    commands = parser.add_subparsers(dest='action', required=True)
    commands.add_parser('import', help='Replace experiment scores using output/results.json')
    search = commands.add_parser('search', help='Rank saved photos by scene similarity')
    search.add_argument('scene')
    search.add_argument('--minimum', type=float, default=None, help='Optional experimental similarity cutoff')
    search.add_argument('--expand-nature', action='store_true', help='For nature, also rank using the best child-scene score')
    search.add_argument('--top-k', type=int, default=3, help='Only use a photo’s top K scene scores (default: 3)')
    args = parser.parse_args()
    DATABASE.parent.mkdir(exist_ok=True)
    with sqlite3.connect(DATABASE) as db:
        db.executescript('''
          CREATE TABLE IF NOT EXISTS scores (
            photo TEXT NOT NULL, scene TEXT NOT NULL, similarity REAL NOT NULL,
            model_sha256 TEXT NOT NULL, prompt TEXT NOT NULL,
            PRIMARY KEY(photo, scene)
          );
          CREATE INDEX IF NOT EXISTS scores_by_scene ON scores(scene, similarity DESC);
        ''')
        if args.action == 'import':
            if not RESULTS.exists(): parser.error('Run test_scenes.py first to create output/results.json')
            payload = json.loads(RESULTS.read_text())
            if any('error' in item for item in payload['results']):
                parser.error('Results contain errors; existing database was not replaced')
            rows = [(item['image'], score['label'], score['cosine_similarity'], payload['model_sha256'], payload['prompts'][score['label']]) for item in payload['results'] for score in item['scores']]
            with db:
                db.execute('DELETE FROM scores')
                db.executemany('INSERT INTO scores VALUES (?,?,?,?,?)', rows)
            print(f'Saved {len(rows)} scores for {len(payload["results"])} photos to {DATABASE}')
            return
        scenes = NATURE if args.scene.lower() == 'nature' and args.expand_nature else (args.scene.lower(),)
        if args.top_k < 1:
            parser.error('--top-k must be at least 1')
        available = {row[0] for row in db.execute('SELECT DISTINCT scene FROM scores')}
        if not available: parser.error('No scores saved; run test_scenes.py then rank_scenes.py import')
        if not set(scenes).issubset(available): parser.error('Unknown scene. Available: ' + ', '.join(sorted(available)))
        placeholders = ','.join('?' for _ in scenes)
        rows = db.execute(f'''WITH ranked AS (
            SELECT photo, scene, similarity,
              ROW_NUMBER() OVER (PARTITION BY photo ORDER BY similarity DESC, scene) AS rank
            FROM scores
          ) SELECT photo, MAX(similarity) AS score FROM ranked
            WHERE rank <= ? AND scene IN ({placeholders})
            GROUP BY photo ORDER BY score DESC, photo''', (args.top_k, *scenes))
        for path, score in rows:
            if args.minimum is None or score >= args.minimum:
                print(f'{score:.4f}  {Path(path).name}')
        print('Similarity scores are not probabilities; ranking does not imply every photo matches.')

if __name__ == '__main__':
    main()
