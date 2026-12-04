"""Montage automatique d'une vidéo face caméra, style « Roger » (modèles du 10/11/2026).

Étapes, toutes mises en cache dans le dossier de travail :
  1. transcription mot par mot (Groq Whisper, consigne verbatim pour garder les « euh ») ;
  2. découpe : silences raccourcis, plages supprimées (hésitations), début et fin rognés ;
  3. base vidéo : étalonnage doux (blancs conservés), coupes franches, zoom alterné aux fins de phrase ;
  4. plans d'appoint vidéo (cartes flottantes sur fond flouté) ;
  5. calque HTML rendu image par image (sous-titres, photos, cartes), composé par ffmpeg.

Usage : python publisher/videos/face_edit.py publisher/videos/projets/<projet>.json [--etape transcription|tout]
Le temps de chaque évènement du JSON est donné en temps SOURCE (celui de la transcription) :
le moteur le convertit en temps de sortie.
"""
import json
import math
import re
import subprocess
import sys
from pathlib import Path

import httpx
from PIL import Image
from playwright.sync_api import sync_playwright

ROOT = Path(__file__).resolve().parent
FONTS = (ROOT / 'assets' / 'fonts').as_uri()
W, H, FPS = 1920, 1080, 30
# Filtre couleur par défaut (style "doux") — conservé comme constante pour la compatibilité
GRADE = "curves=all='0/0 0.18/0.15 0.5/0.5 0.82/0.85 1/1',eq=saturation=1.1,colorbalance=rm=0.015:bm=-0.015,vignette=PI/6"

_GRADES = {
    "doux":    GRADE,
    "marque":  "curves=all='0/0 0.12/0.08 0.5/0.5 0.88/0.92 1/1',eq=saturation=1.3,colorbalance=rm=0.03:gm=-0.01:bm=-0.02,vignette=PI/5",
    "nb":      "hue=s=0,curves=all='0/0 0.18/0.15 0.5/0.5 0.82/0.85 1/1',vignette=PI/6",
    "aucun":   "",
}


def grade(cfg: dict) -> str:
    """Retourne le filtre FFmpeg d'étalonnage selon cfg['etalonnage'] (défaut : 'doux')."""
    return _GRADES.get(cfg.get("etalonnage", "doux"), GRADE)


def run(args):
    """ffmpeg plante parfois au hasard sous Windows (code 3221225477, violation d'accès) : on retente 2 fois."""
    for essai in range(3):
        r = subprocess.run(args)
        if r.returncode == 0:
            return
        if r.returncode not in (3221225477, -1073741819) or essai == 2:
            raise subprocess.CalledProcessError(r.returncode, args)
        print(f'  ffmpeg a planté (essai {essai + 1}), nouvelle tentative', flush=True)


def probe(p):
    return float(subprocess.run(['ffprobe', '-v', 'error', '-show_entries', 'format=duration', '-of', 'csv=p=0', str(p)],
                                capture_output=True, text=True).stdout)


# ---------------------------------------------------------------- 1. transcription
def transcribe(cfg, work):
    out = work / 'transcript.json'
    if out.exists():
        return json.loads(out.read_text(encoding='utf-8'))
    mp3 = work / 'voix.mp3'
    run(['ffmpeg', '-v', 'error', '-y', '-i', cfg['source'], '-vn', '-ac', '1', '-ar', '16000', '-b:a', '64k', str(mp3)])
    import stt as _stt
    key = _stt.cle_groq()  # sans clé : transcription locale
    if cfg.get('transcription') == 'local' or not key:
        import stt
        res = stt.transcrire(mp3, 'Euh, hmm, bah... ' + cfg.get('vocabulaire', ''))
        out.write_text(json.dumps(res, ensure_ascii=False), encoding='utf-8')
        return res
    r = httpx.post('https://api.groq.com/openai/v1/audio/transcriptions', headers={'Authorization': 'Bearer ' + key},
                   files={'file': ('voix.mp3', mp3.read_bytes(), 'audio/mpeg')},
                   data={'model': 'whisper-large-v3', 'language': 'fr', 'response_format': 'verbose_json',
                         'timestamp_granularities[]': 'word',
                         'prompt': 'Euh, hmm, bah... je, je participe, euh, à la... ' + cfg.get('vocabulaire', '')}, timeout=180)
    r.raise_for_status()
    out.write_text(json.dumps(r.json(), ensure_ascii=False), encoding='utf-8')
    return r.json()


# ---------------------------------------------------------------- 2. découpe
def silences(cfg, work):
    out = work / 'silences.json'
    if out.exists():
        return json.loads(out.read_text())
    wav = work / 'voix.wav'
    run(['ffmpeg', '-v', 'error', '-y', '-i', cfg['source'], '-vn', '-ac', '2', '-ar', '48000', str(wav)])
    seuil = cfg.get('seuil_db', -38)
    if seuil == 'auto':  # bruit de fond réel du rush + 14 dB (même calcul que phrases.py)
        import wave
        import numpy as np
        w = wave.open(str(wav))
        x = np.frombuffer(w.readframes(w.getnframes()), np.int16).reshape(-1, w.getnchannels()).mean(1) / 32768
        hop = int(0.02 * w.getframerate())
        db = [20 * np.log10(np.sqrt((x[i:i + hop] ** 2).mean()) + 1e-9) for i in range(0, len(x) - hop, hop)]
        seuil = round(float(min(-45.0, max(-70.0, np.percentile(db, 10) + 14))), 1)
    log = subprocess.run(['ffmpeg', '-i', str(wav), '-af', f"silencedetect=noise={seuil}dB:d=0.22",
                          '-f', 'null', '-'], capture_output=True, text=True).stderr
    st = [float(x) for x in re.findall(r'silence_start: ([\d.]+)', log)]
    en = [float(x) for x in re.findall(r'silence_end: ([\d.]+)', log)]
    sil = list(zip(st, en))
    out.write_text(json.dumps(sil))
    return sil


def keep_segments(cfg, sil, total):
    """Zones parlées, silences raccourcis : < 0,3 s gardé, sinon ramené à 0,16 s (0,26 s en fin de phrase)."""
    a0, a1 = cfg.get('debut', 0), cfg.get('fin', total)
    cuts = []  # (début_silence_retiré, fin_silence_retiré, fin_de_phrase)
    pmin = cfg.get('pause_min', 0.3)  # pauses plus courtes : gardées telles quelles
    g_in, g_fin = cfg.get('garde', [0.16, 0.26])  # ce qu'on garde d'une pause, dans une phrase / en fin de phrase
    for s, e in sil:
        if s >= cfg.get('fin_silence', 1e9):  # silence final gardé (carte de fin)
            continue
        g = e - s
        if g < pmin:
            continue
        keep = g_fin if g >= 0.55 else g_in
        cuts.append((s + keep / 2, e - keep / 2, g >= 0.45))
    for s, e in cfg.get('supprimer', []):
        cuts.append((s, e, False))
    cuts.sort()
    segs, cur = [], a0
    for s, e, phrase in cuts:
        if e <= cur or s >= a1:
            continue
        if s > cur + 0.05:
            segs.append([round(cur, 3), round(s, 3), phrase])
        cur = max(cur, e)
    if a1 > cur:
        segs.append([round(cur, 3), round(a1, 3), True])
    return segs


class Map:
    """Conversion temps source -> temps de sortie."""

    def __init__(self, segs):
        self.segs, self.starts, t = segs, [], 0.0
        for a, b, _ in segs:
            self.starts.append(t)
            t += b - a
        self.total = t

    def __call__(self, ts):
        for (a, b, _), o in zip(self.segs, self.starts):
            if ts < a:
                return o
            if ts <= b:
                return o + ts - a
        return self.total

    def inside(self, ts):
        return any(a <= ts <= b for a, b, _ in self.segs)


# ---------------------------------------------------------------- 3. base vidéo
def base_video(cfg, work, segs):
    out = work / 'base.mp4'
    if out.exists():
        return out
    proxy = work / 'proxy.mp4'
    if not proxy.exists():
        flip = 'hflip,' if cfg.get('miroir') else ''  # caméra frontale : image inversée (texte à l'envers)
        g = grade(cfg)
        vf_proxy = f'{flip}scale={W}:{H}:flags=lanczos,fps={FPS},{g}' if g else f'{flip}scale={W}:{H}:flags=lanczos,fps={FPS}'
        run(['ffmpeg', '-v', 'error', '-y', '-i', cfg['source'], '-vf', vf_proxy,
             '-an', '-c:v', 'libx264', '-crf', '14', '-preset', 'fast', '-g', '15', str(proxy)])
    fx, fy = cfg['visage']  # centre du visage, coordonnées 1920x1080
    zooms, z, parts = [], 1.0, []
    for i, (a, b, phrase) in enumerate(segs):
        if i and segs[i - 1][2]:
            z = cfg.get('zoom', 1.14) if z == 1.0 else 1.0
        zooms.append(z)
        cw, ch = W / z, H / z
        x = min(max(fx - cw / 2, 0), W - cw)
        y = min(max(fy - ch * 0.42, 0), H - ch)
        p = work / f'seg_{i:03d}.mp4'
        vf = f'crop={cw:.0f}:{ch:.0f}:{x:.0f}:{y:.0f},scale={W}:{H}:flags=lanczos,setsar=1'
        run(['ffmpeg', '-v', 'error', '-y', '-ss', f'{a:.3f}', '-i', str(proxy), '-ss', f'{a:.3f}', '-i', str(work / 'voix.wav'),
             '-t', f'{b - a:.3f}', '-map', '0:v', '-map', '1:a', '-vf', vf,
             '-af', f'afade=t=in:d=0.012,afade=t=out:st={max(0, b - a - 0.015):.3f}:d=0.015',
             '-c:v', 'libx264', '-crf', '15', '-preset', 'fast', '-r', str(FPS), '-c:a', 'pcm_s16le', str(p)])
        parts.append(p)
    lst = work / 'segs.txt'
    lst.write_text(''.join(f"file '{p.name}'\n" for p in parts))
    run(['ffmpeg', '-v', 'error', '-y', '-f', 'concat', '-safe', '0', '-i', str(lst), '-c:v', 'copy', '-c:a', 'pcm_s16le', str(out)])
    (work / 'zooms.json').write_text(json.dumps(zooms))
    return out


# ---------------------------------------------------------------- 4. plans d'appoint vidéo
def broll_clip(cfg, work, k, ev, dur):
    out = work / f'broll_{k}.mp4'
    if out.exists():
        return out
    src = cfg['medias'][ev['media']]
    g = grade(cfg)
    fg_grade = f',{g}' if g else ''
    fc = (f"[0:v]fps={FPS},split[a][b];[a]scale={W}:{H}:force_original_aspect_ratio=increase,crop={W}:{H},gblur=sigma=45,"
          f"eq=brightness=-0.18:saturation=0.8[bg];[b]scale=-2:{H - 120}:flags=lanczos{fg_grade},pad=iw+10:ih+10:5:5:white[fg];"
          f"[bg][fg]overlay=(W-w)/2:(H-h)/2,setsar=1[v]")
    if ev.get('plein'):
        fc = f"[0:v]fps={FPS},scale={W}:{H}:force_original_aspect_ratio=increase,crop={W}:{H}{fg_grade},setsar=1[v]"
    run(['ffmpeg', '-v', 'error', '-y', '-ss', str(ev.get('depuis', 0)), '-i', src, '-t', f'{dur:.3f}', '-filter_complex', fc,
         '-map', '[v]', '-an', '-c:v', 'libx264', '-crf', '16', '-preset', 'fast', str(out)])
    return out


# ---------------------------------------------------------------- 5. calque HTML
def captions(cfg, words, mp):
    fixes = cfg.get('corrections', {})
    ws = []
    for w in words:
        if not mp.inside((w['start'] + w['end']) / 2):
            continue
        t = w['word'].strip()
        if cfg.get('couper_euh', True) and re.fullmatch(r'(euh|hmm|bah)[,.]?', t, re.I):
            continue
        for a, b in fixes.items():
            if '@' in a:  # correction ciblée : « mot@temps_source »
                m, at = a.split('@')
                if abs(w['start'] - float(at)) < 0.06:
                    t = t.replace(m, b)
            else:
                t = t.replace(a, b)
        ws.append(dict(w=t, t=mp(w['start'])))
    groups, cur = [], []
    for i, w in enumerate(ws):
        cur.append(w)
        nxt = ws[i + 1]['t'] if i + 1 < len(ws) else 1e9
        if len(cur) >= cfg.get('mots_par_ligne', 6) or re.search(r'[.,?!:]$', w['w']) or nxt - w['t'] > 0.9:
            groups.append(cur)
            cur = []
    if cur:
        groups.append(cur)
    out = []
    for i, g in enumerate(groups):
        end = groups[i + 1][0]['t'] if i + 1 < len(groups) else g[-1]['t'] + 1.2
        n = math.ceil(len(g) / 2)
        clean = lambda xs: ' '.join(x['w'] for x in xs).rstrip(',.')
        out.append(dict(l=clean(g[:n]), lt=g[0]['t'], r=clean(g[n:]), rt=g[n]['t'] if len(g) > n else None, end=end))
    return out


def overlay_html(cfg, events, caps, zoom_track):
    page = (ROOT / 'face_overlay.html').read_text(encoding='utf-8')
    data = dict(events=events, caps=caps, zooms=zoom_track, face=cfg['visage'], brand=cfg.get('couleur', '#D0202E'))
    return page.replace('__FONTS__', FONTS).replace('__DATA__', json.dumps(data, ensure_ascii=False))


def main():
    cfg_path = Path(sys.argv[1])
    cfg = json.loads(cfg_path.read_text(encoding='utf-8'))
    work = Path(cfg['travail'])
    work.mkdir(parents=True, exist_ok=True)
    tr = transcribe(cfg, work)
    words = tr['words']
    if cfg.get('transcription_complement'):  # 2e transcription quand la 1re s'arrête trop tôt
        extra = json.loads(Path(cfg['transcription_complement']).read_text(encoding='utf-8'))['words']
        for i in range(len(words) - 1):  # la 1re s'arrête là où un trou de plus de 3 s apparaît
            if words[i + 1]['start'] - words[i]['end'] > 3:
                words = words[:i + 1]
                break
        last = words[-1]['end']
        words = words + [w for w in extra if w['start'] > last]
    if '--etape' in sys.argv and sys.argv[sys.argv.index('--etape') + 1] == 'transcription':
        for w in words:
            print(f"{w['start']:6.2f} {w['word']}")
        return
    total = probe(cfg['source'])
    segs = keep_segments(cfg, silences(cfg, work), total)
    mp = Map(segs)
    print(f'{len(segs)} segments, {total:.1f} s -> {mp.total:.1f} s')
    base = base_video(cfg, work, segs)
    zooms = json.loads((work / 'zooms.json').read_text())
    zoom_track = [[s, z] for s, z in zip(mp.starts, zooms)]

    events, brolls = [], []
    for k, ev in enumerate(cfg['evenements']):
        e = dict(ev)
        e['t0'], e['t1'] = mp(ev['de']), mp(ev['a'])
        for key in ('reperes',):  # temps intermédiaires (apparitions au mot près)
            if key in ev:
                e[key] = [mp(x) for x in ev[key]]
        if ev['type'] == 'video':
            brolls.append((broll_clip(cfg, work, k, ev, e['t1'] - e['t0']), e['t0'], e['t1']))
        if 'media' in ev and ev['type'] != 'video':
            e['src'] = Path(cfg['medias'][ev['media']]).resolve().as_uri()
        if 'medias' in ev:
            e['srcs'] = [Path(cfg['medias'][m]).resolve().as_uri() for m in ev['medias']]
        events.append(e)
    caps = captions(cfg, words, mp)
    html = work / 'overlay.html'
    html.write_text(overlay_html(cfg, events, caps, zoom_track), encoding='utf-8')

    n = int(mp.total * FPS)
    inputs = ['-i', str(base)]
    fc, last = [], '[0:v]'
    for i, (clip, t0, t1) in enumerate(brolls):
        inputs += ['-i', str(clip)]
        fc.append(f'[{i + 1}:v]setpts=PTS-STARTPTS+{t0:.3f}/TB[b{i}];{last}[b{i}]overlay=enable=\'between(t,{t0:.3f},{t1:.3f})\':eof_action=pass[v{i}]')
        last = f'[v{i}]'
    k = len(brolls) + 1
    inputs += ['-f', 'rawvideo', '-pix_fmt', 'rgba', '-s', f'{W}x{H}', '-r', str(FPS), '-i', '-']
    fc.append(f'{last}[{k}:v]overlay=0:0:format=auto,format=yuv420p[v]')
    fc.append("[0:a]highpass=f=70,acompressor=threshold=0.08:ratio=3:attack=5:release=120,loudnorm=I=-15:TP=-1.5[a]")
    out = Path(cfg['sortie'])
    out.parent.mkdir(parents=True, exist_ok=True)
    ff = subprocess.Popen(['ffmpeg', '-v', 'error', '-y', *inputs, '-filter_complex', ';'.join(fc), '-map', '[v]', '-map', '[a]',
                           '-c:v', 'libx264', '-crf', '17', '-preset', 'medium', '-c:a', 'aac', '-b:a', '192k',
                           '-movflags', '+faststart', '-frames:v', str(n), str(out)], stdin=subprocess.PIPE)
    blank = bytes(W * H * 4)
    with sync_playwright() as p:
        b = p.chromium.launch()
        pg = b.new_page(viewport={'width': W, 'height': H})
        pg.goto(html.resolve().as_uri())
        pg.wait_for_timeout(1500)
        prev_key, prev_buf = None, blank
        for f in range(n):
            key = pg.evaluate(f'seek({f / FPS})')
            if key == '':
                buf = blank
            elif key == prev_key and not key.startswith('~'):
                buf = prev_buf
            else:
                png = pg.screenshot(omit_background=True)
                from io import BytesIO
                buf = Image.open(BytesIO(png)).convert('RGBA').tobytes()
            prev_key, prev_buf = key, buf
            ff.stdin.write(buf)
            if f % 300 == 0:
                print(f'  image {f}/{n}', flush=True)
        b.close()
    ff.stdin.close()
    ff.wait()
    print('ok', out, round(mp.total, 1), 's')


if __name__ == '__main__':
    main()
