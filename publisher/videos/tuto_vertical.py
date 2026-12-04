"""Tuto vertical 1080x1920 : face caméra (intro, conclusion) + enregistrements d'écran dans un téléphone.

Usage : python publisher/videos/tuto_vertical.py publisher/videos/projets/<tuto>.json

Le JSON décrit :
  face      : rush face caméra (mêmes réglages que face_edit : miroir, seuil_db, supprimer, corrections...)
  parties   : liste ordonnée ; {"face": [debut, fin], "evenements": [...]} en temps source du rush,
              ou {"ecran": "<clé media>", "de", "a", "vitesse", "etape", "flous", "gris", "anneaux", "image"}
              (anneaux et flous en pixels de l'enregistrement, temps en temps source de l'enregistrement)
  etapes    : {"1": {"titre", "sous"}, ...}
  fin       : carte de fin (durée, url, pastilles, mention)
Cache dans « travail » : supprimer clip_*.mp4 si une partie change.
"""
import hashlib
import os
import json
import re
import subprocess
import sys
from io import BytesIO
from pathlib import Path

from PIL import Image, ImageDraw, ImageFilter
from playwright.sync_api import sync_playwright

sys.path.insert(0, str(Path(__file__).resolve().parent))
import face_edit as fe

ROOT = Path(__file__).resolve().parent
W, H, FPS = 1080, 1920, 30
FM = 90  # marge du calque coque (ombre)
# voix améliorée : pré-gain fixe avant RNNoise léger (évite le pompage sur micros faibles), EQ douce, compression
# transparente et limiteur vers -14,5 LUFS sans loudnorm dynamique (« ça part et ça vient »).
def voix_pro_filtre(src):
    eq = 'highpass=f=80,equalizer=f=250:t=q:w=1.2:g=-2.0,equalizer=f=3500:t=q:w=1.4:g=2.0,deesser=i=0.35'
    p = subprocess.run(['ffmpeg', '-v', 'info', '-i', str(src), '-vn', '-af', f'{eq},ebur128=framelog=quiet',
                        '-f', 'null', '-'], capture_output=True, text=True).stderr
    vals = re.findall(r'I:\s*([-\d.]+)\s*LUFS', p)
    i_raw = float(vals[-1]) if vals else -24.0
    pre = max(-6.0, min(28.0, -22.0 - i_raw))
    post = max(-4.0, min(8.0, -15.5 - (i_raw + pre)))
    return (f'{eq},volume={pre:.1f}dB,arnndn=m=publisher/videos/assets/rnnoise_sh.rnnn:mix=0.25,'
            f'acompressor=threshold=-20dB:ratio=2.4:attack=15:release=250:makeup=1.5,'
            f'volume={post:.1f}dB,alimiter=limit=0.87:attack=5:release=60')
PHONE_TOP, PHONE_H = 520, 1180  # écran du téléphone : sous l'en-tête, au-dessus de la zone de description TikTok/Reels


def run(args):
    """ffmpeg plante parfois au hasard sous Windows (code 3221225477, violation d'accès) : on retente 2 fois."""
    for essai in range(3):
        r = subprocess.run(args)
        if r.returncode == 0:
            return
        if r.returncode not in (3221225477, -1073741819) or essai == 2:
            raise subprocess.CalledProcessError(r.returncode, args)
        print(f'  ffmpeg a planté (essai {essai + 1}), nouvelle tentative', flush=True)


def size(p):
    o = subprocess.run(['ffprobe', '-v', 'error', '-select_streams', 'v:0', '-show_entries', 'stream=width,height',
                        '-of', 'csv=p=0', str(p)], capture_output=True, text=True).stdout.strip().split(',')
    return int(o[0]), int(o[1])


def screen_rect(sw, sh):
    h = PHONE_H
    w = round(sw * h / sh / 2) * 2
    return (W - w) // 2, PHONE_TOP, w, h


# ---------------------------------------------------------------- fonds et masques
def phone_assets(work, w, h, brand):
    bg, mask, frame = work / 'bg_plain.png', work / f'mask_{w}x{h}.png', work / f'frame_{w}x{h}.png'
    if not frame.exists():  # coque du téléphone + ombre, en calque RGBA (elle bouge avec l'écran à l'entrée)
        fr = Image.new('RGBA', (w + FM * 2, h + FM * 2), (0, 0, 0, 0))
        sh = Image.new('L', fr.size, 0)
        ImageDraw.Draw(sh).rounded_rectangle((FM - 16, FM + 10, FM + w + 16, FM + h + 50), 70, fill=180)
        fr.paste((0, 0, 0, 255), (0, 0), sh.filter(ImageFilter.GaussianBlur(40)))
        ImageDraw.Draw(fr).rounded_rectangle((FM - 14, FM - 14, FM + w + 14, FM + h + 14), 64, fill=(5, 7, 13, 255),
                                             outline=(60, 64, 76, 255), width=2)
        fr.save(frame)
    if not bg.exists():
        im = Image.new('RGB', (W, H), (11, 15, 26))
        glow = Image.new('RGB', (W, H), (11, 15, 26))
        d = ImageDraw.Draw(glow)
        r, g, b = int(brand[1:3], 16), int(brand[3:5], 16), int(brand[5:7], 16)
        d.ellipse((W - 700, -350, W + 350, 700), fill=(r // 3, g // 4, b // 4))
        d.ellipse((-500, H - 700, 500, H + 300), fill=(r // 5, g // 6, b // 6))
        im = Image.blend(im, glow.filter(ImageFilter.GaussianBlur(160)), 1.0)
        im.save(bg)
    if not mask.exists():
        m = Image.new('L', (w, h), 0)
        ImageDraw.Draw(m).rounded_rectangle((0, 0, w - 1, h - 1), 52, fill=255)
        m.save(mask)
    return bg, mask, frame


def endcard_bg(work, brand):
    p = work / 'bg_fin.png'
    if not p.exists():
        base = Image.new('RGB', (W, H), (11, 15, 26))
        glow = Image.new('RGB', (W, H), (11, 15, 26))
        r, g, b = int(brand[1:3], 16), int(brand[3:5], 16), int(brand[5:7], 16)
        ImageDraw.Draw(glow).ellipse((W // 2 - 700, H // 2 - 900, W // 2 + 700, H // 2 + 300), fill=(r // 3, g // 4, b // 4))
        Image.blend(base, glow.filter(ImageFilter.GaussianBlur(200)), 1.0).save(p)
    return p


# ---------------------------------------------------------------- face caméra
def face_clip(cfg, work, k, rng):
    c = dict(cfg['face'], debut=rng[0], fin=rng[1])
    sig = hashlib.md5(json.dumps(['son-une-passe', c.get('vitesse'), c.get('punchs_src'), c.get('supprimer'), c.get('zoom'), c.get('visage')],
                                 sort_keys=True).encode(), usedforsecurity=False).hexdigest()[:6]
    out = work / f'clip_{k:02d}_face_{rng[0]}-{rng[1]}_{sig}.mp4'  # nom lié au contenu : pas de collision de cache
    v = c.get('vitesse', 1.0)
    segs = []
    for a, b, ph in fe.keep_segments(c, fe.silences(c, work), fe.probe(c['source'])):
        n_img = max(1, round((b - a) / v * FPS))  # durée de sortie = nombre entier d'images
        segs.append((a, a + n_img / FPS * v, ph))
    if out.exists():
        return out, segs
    proxy = work / 'proxy.mp4'
    if not proxy.exists():
        flip = 'hflip,' if c.get('miroir') else ''
        g = fe.grade(c)
        vf_proxy = f'{flip}scale={W}:{H}:flags=lanczos,fps={FPS},{g}' if g else f'{flip}scale={W}:{H}:flags=lanczos,fps={FPS}'
        run(['ffmpeg', '-v', 'error', '-y', '-i', c['source'], '-vf', vf_proxy,
             '-an', '-c:v', 'libx264', '-crf', '14', '-preset', 'fast', '-g', '15', str(proxy)])
    fx, fy = c['visage']
    z0, z1 = c.get('zoom', [1.12, 1.26])
    punchs = c.get('punchs_src', [])
    pieces = []  # (a, b, fin_de_phrase, dans_un_punch)
    for a, b, phrase in segs:
        cuts = sorted({a, b, *[x for pa, pb in punchs for x in (pa, pb) if a < x < b]})
        for j, (x, y) in enumerate(zip(cuts, cuts[1:])):
            inside = any(pa <= (x + y) / 2 <= pb for pa, pb in punchs)
            pieces.append((x, y, phrase and j == len(cuts) - 2, inside))
    z, parts = z0, []
    for i, (a, b, phrase, inside) in enumerate(pieces):
        if i and pieces[i - 1][2]:
            z = z1 if z == z0 else z0
        z_seg = z
        if inside:  # zoom rapproché sur la punchline
            z = min(z * c.get('punch_zoom', 1.22), 1.6)
        cw, ch = W / z, H / z
        x = min(max(fx - cw / 2, 0), W - cw)
        y = min(max(fy - ch * 0.40, 0), H - ch)
        z = z_seg
        p = work / f'fseg_{k:02d}_{i:03d}.mp4'
        run(['ffmpeg', '-v', 'error', '-y', '-ss', f'{a:.3f}', '-i', str(proxy),
             '-frames:v', str(round((b - a) / v * FPS)), '-an',  # image seule, nombre d'images exact
             '-vf', f'crop={cw:.0f}:{ch:.0f}:{x:.0f}:{y:.0f},scale={W}:{H}:flags=lanczos,setsar=1,setpts=PTS/{v}',
             '-c:v', 'libx264', '-crf', '15', '-preset', 'fast', '-r', str(FPS), str(p)])
        parts.append(p)
    lst = work / f'fsegs_{k:02d}.txt'
    lst.write_text(''.join(f"file '{p.name}'\n" for p in parts))
    vid = work / f'fvid_{k:02d}.mp4'
    run(['ffmpeg', '-v', 'error', '-y', '-f', 'concat', '-safe', '0', '-i', str(lst), '-c', 'copy', str(vid)])
    # son de toute la face caméra en une passe, sur les mêmes coupes : sa durée = somme exacte des images
    n_tot = sum(round((b - a) / v * FPS) for a, b, _, _ in pieces)
    fc = ''.join(f"[0:a]atrim={a:.4f}:{b:.4f},asetpts=PTS-STARTPTS,afade=t=in:d=0.008,"
                 f"afade=t=out:st={max(0, b - a - 0.012):.4f}:d=0.012[s{i}];" for i, (a, b, _, _) in enumerate(pieces))
    fc += ''.join(f'[s{i}]' for i in range(len(pieces))) + f'concat=n={len(pieces)}:v=0:a=1,atempo={v},apad,atrim=0:{n_tot / FPS:.4f}[o]'
    aud = work / f'faud_{k:02d}.wav'
    run(['ffmpeg', '-v', 'error', '-y', '-i', str(work / 'voix.wav'), '-filter_complex', fc, '-map', '[o]',
         '-ar', '48000', '-ac', '2', str(aud)])
    run(['ffmpeg', '-v', 'error', '-y', '-i', str(vid), '-i', str(aud), '-map', '0:v', '-map', '1:a', '-c:v', 'copy',
         '-c:a', 'pcm_s16le', str(out)])
    return out, segs


# ---------------------------------------------------------------- écrans
def screen_clip(cfg, work, k, part):
    sig = hashlib.md5(json.dumps(part, sort_keys=True).encode(), usedforsecurity=False).hexdigest()[:8]
    out = work / f'clip_{k}_{sig}.mp4'
    src = cfg['medias'][part['ecran']]
    sw, sh = size(src) if not part.get('image') else Image.open(src).size
    x0, y0, w, h = screen_rect(sw, sh)
    sp = part.get('vitesse', 1.0)
    dur = part.get('duree') or (part['a'] - part['de']) / sp
    if out.exists():
        return out, dur, (x0, y0, w / sw)
    bg, mask, frame = phone_assets(work, w, h, cfg.get('couleur', '#FF5A1F'))
    chain = [f'setpts=(PTS-STARTPTS)/{sp}', f'fps={FPS}'] if not part.get('image') else [f'fps={FPS}']
    fc = f"[1:v]{','.join(chain)},format=yuv420p[s0];"
    last = 's0'
    for j, (bx, by, bw, bh) in enumerate(part.get('flous', [])):
        fc += (f"[{last}]split[f{j}a][f{j}b];[f{j}b]crop={bw}:{bh}:{bx}:{by},boxblur=28:3[f{j}c];"
               f"[f{j}a][f{j}c]overlay={bx}:{by}[f{j}];")
        last = f'f{j}'
    gray = ',hue=s=0' if part.get('gris') else ''
    fc += (f"[{last}]scale={w}:{h}:flags=lanczos{gray},format=rgba[s];[2:v]format=gray,scale={w}:{h}[m];"
           f"[s][m]alphamerge[sm];[3:v]format=rgba[fr];[fr][sm]overlay={FM}:{FM}:format=auto[ph];")
    if part.get('entree'):  # maquette animée : le téléphone monte et apparaît en fondu (droit, sans inclinaison)
        fc += (f"[ph]fade=t=in:st=0:d=0.3:alpha=1[ph2];[0:v][ph2]overlay={x0 - FM}:{y0 - FM}+180*pow(1-min(t/0.45\\,1)\\,3)"
               f":eval=frame:format=auto,format=yuv420p[v]")
    else:
        fc += f"[0:v][ph]overlay={x0 - FM}:{y0 - FM}:format=auto,format=yuv420p[v]"
    ins = ['-loop', '1', '-t', f'{dur:.3f}', '-i', str(bg)]
    if part.get('image'):
        ins += ['-loop', '1', '-t', f'{dur:.3f}', '-i', src]
    else:
        ins += ['-ss', str(part['de']), '-t', f"{part['a'] - part['de']:.3f}", '-i', src]
    ins += ['-loop', '1', '-t', f'{dur:.3f}', '-i', str(mask), '-loop', '1', '-t', f'{dur:.3f}', '-i', str(frame)]
    run(['ffmpeg', '-v', 'error', '-y', *ins, '-f', 'lavfi', '-t', f'{dur:.3f}', '-i', 'anullsrc=r=48000:cl=stereo',
         '-filter_complex', fc, '-map', '[v]', '-map', '4:a', '-t', f'{dur:.3f}', '-r', str(FPS),
         '-c:v', 'libx264', '-crf', '16', '-preset', 'fast', '-c:a', 'pcm_s16le', str(out)])
    return out, dur, (x0, y0, w / sw)


def still_clip(work, k, img, dur):
    out = work / f'clip_{k:02d}_fin_{dur}.mp4'
    if not out.exists():
        run(['ffmpeg', '-v', 'error', '-y', '-loop', '1', '-t', f'{dur:.3f}', '-i', str(img), '-f', 'lavfi', '-t', f'{dur:.3f}',
             '-i', 'anullsrc=r=48000:cl=stereo', '-vf', f'fps={FPS},format=yuv420p', '-map', '0:v', '-map', '1:a',
             '-c:v', 'libx264', '-crf', '16', '-preset', 'fast', '-c:a', 'pcm_s16le', str(out)])
    return out


# ---------------------------------------------------------------- parole face caméra : outils
class VMap:
    """Temps source -> temps de sortie, avec l'accélération de la parole."""

    def __init__(self, mp, v):
        self.mp, self.v, self.total = mp, v, mp.total / v

    def __call__(self, ts):
        return self.mp(ts) / self.v

    def inside(self, ts):
        return self.mp.inside(ts)


def norm_mot(w):
    import unicodedata
    w = unicodedata.normalize('NFD', w.lower())
    return re.sub(r'[^a-z0-9]', '', ''.join(ch for ch in w if unicodedata.category(ch) != 'Mn'))


class Finder:
    """Repère un mot ou une expression dans la transcription : « de »: "propagande" au lieu d'un temps."""

    def __init__(self, words):
        self.words, self.pos = words, 0

    def find(self, txt, end=False):
        toks = [norm_mot(x) for x in txt.split() if norm_mot(x)]
        ws = self.words
        for i in range(self.pos, len(ws) - len(toks) + 1):
            if all(norm_mot(ws[i + j]['word']).startswith(toks[j]) for j in range(len(toks))):
                if not end:
                    self.pos = i
                return ws[i + len(toks) - 1]['end'] if end else ws[i]['start']
        raise ValueError(f'mot introuvable après #{self.pos} : {txt}')


STOP = set('pour dans avec mais donc alors cette votre vous nous elles leur leurs comme cest quil quelle sont '
           'parce ensuite toutes toute aussi encore même plus moins tout'.split())


def caps_accent(cfg, words, mp, off):
    """Sous-titres du modèle 4 : 2 à 4 mots, un mot-clé géant en couleur, apparition mot par mot."""
    fixes, acc = cfg.get('corrections', {}), [norm_mot(a) for a in cfg.get('accents', [])]
    ws, soudes = [], []
    for w in words:  # « L » + « 'entreprise » soudés AVANT la coupe : sinon l'élision orpheline colle au mot d'avant
        if soudes and w['word'].strip()[:1] in "'’" and not w['word'].startswith(' '):
            soudes[-1] = dict(w, word=soudes[-1]['word'] + w['word'].strip())  # timing du corps du mot
        else:
            soudes.append(w)
    for w in soudes:
        if not mp.inside((w['start'] + w['end']) / 2):
            continue
        t = w['word'].strip()
        if re.fullmatch(r'(euh|hmm|bah)[,.]?', t, re.I):
            continue
        for a, b in fixes.items():
            if '@' in a:
                m, at = a.split('@')
                if abs(w['start'] - float(at)) < 0.06:
                    t = t.replace(m, b)
            else:
                t = t.replace(a, b)
        if t and ws and t[0] in "'’-":
            ws[-1]['w'] += t  # « qu » + « 'il » -> « qu'il »
        elif t:
            ws.append(dict(w=t, t=mp(w['start']) + off))
    groups, cur = [], []
    n = cfg.get('mots_par_groupe', 3)
    max_c = cfg.get('max_chars_cote', 22 if cfg.get('_cou') else 14)  # « cou » : une seule ligne, sinon elle touche le micro
    for i, w in enumerate(ws):
        cur_txt = ' '.join(x['w'] for x in cur)
        if cur and (len(cur_txt) + 1 + len(w['w']) > max_c):
            groups.append(cur)
            cur = []
        cur.append(w)
        nxt = ws[i + 1]['t'] if i + 1 < len(ws) else 1e9
        if len(cur) >= n or re.search(r'[.,?!:;]$', w['w']) or nxt - w['t'] > 0.8:
            groups.append(cur)
            cur = []
    if cur:
        groups.append(cur)
    out = []
    for i, g in enumerate(groups):
        end = groups[i + 1][0]['t'] if i + 1 < len(groups) else g[-1]['t'] + 1.0
        end = min(end, g[-1]['t'] + 1.6)
        clean = [dict(w=x['w'].rstrip(',.;:'), t=x['t']) for x in g]
        k = next((j for j, x in enumerate(clean) if norm_mot(x['w']) in acc), None)
        if k is None and len(clean) >= 2:
            cand = [(len(norm_mot(x['w'])), j) for j, x in enumerate(clean)
                    if len(norm_mot(x['w'])) >= 6 and norm_mot(x['w']) not in STOP]
            k = max(cand)[1] if cand else None
        out.append(dict(ws=clean, acc=-1 if k is None else k, t0=g[0]['t'], end=end, cote='gauche' if i % 2 == 0 else 'droite'))
    return out


# ---------------------------------------------------------------- étape pilotée par la voix off
LEAD = 0.2  # la voix démarre 0,2 s après le début de l'étape


def snap(x):
    return round(x * FPS) / FPS


def piece_geom(cfg, piece):
    src = cfg['medias'][piece['ecran']]
    sw, sh = Image.open(src).size if piece.get('image') else size(src)
    x0, y0, w, _ = screen_rect(sw, sh)
    return x0, y0, w / sw


def refine_tap(work, src, t, avant=1.1, apres=0.7):
    """Instant exact de l'appui : la plus forte variation d'image autour du temps estimé (planche à 1 image/s)."""
    import numpy as np
    cache = work / 'appuis.json'
    data = json.loads(cache.read_text()) if cache.exists() else {}
    key = f'{src}|{t}'
    if key in data:
        return data[key]
    t0 = max(0, t - avant)
    raw = subprocess.run(['ffmpeg', '-v', 'error', '-ss', f'{t0:.3f}', '-t', f'{avant + apres:.3f}', '-i', src,
                          '-vf', f'fps={FPS},scale=96:208,format=gray', '-f', 'rawvideo', '-'], capture_output=True).stdout
    fr = np.frombuffer(raw, np.uint8).reshape(-1, 208, 96).astype(np.int16)
    d = np.abs(np.diff(fr, axis=0)).mean(axis=(1, 2))
    # premier changement net (un appui ferme souvent un menu avant d'ouvrir l'écran suivant : le plus grand
    # changement n'est pas toujours l'appui)
    res = round(t0 + (int(np.argmax(d > 0.25 * d.max())) + 1) / FPS - 0.03, 3) if len(d) and d.max() > 2 else t
    data[key] = res
    cache.write_text(json.dumps(data))
    return res


def etape_vo(cfg, work, k, step, t, vo):
    """Une étape = une phrase de voix off + un ou plusieurs morceaux d'écran.
    Chaque appui (taps) est calé sur le mot qui le nomme : l'écran est accéléré ou ralenti entre deux repères."""
    vcfg, vwork, vwords, vsil, vtotal = vo
    a, b = step['voix']
    segs = fe.keep_segments(dict(vcfg, debut=a, fin=b), vsil, vtotal)
    mv = fe.Map(segs)

    def o(ts):
        return LEAD + mv(ts)

    def wend(ts):
        return min(vwords, key=lambda w: abs(w['start'] - ts))['end']

    wav = work / f'vo_{k:02d}.wav'
    fc = ''.join(f"[0:a]atrim={x:.3f}:{y:.3f},asetpts=PTS-STARTPTS,afade=t=in:d=0.012,"
                 f"afade=t=out:st={max(0, y - x - 0.015):.3f}:d=0.015[s{i}];" for i, (x, y, _) in enumerate(segs))
    fc += ''.join(f'[s{i}]' for i in range(len(segs))) + f'concat=n={len(segs)}:v=0:a=1[o]'
    run(['ffmpeg', '-v', 'error', '-y', '-i', str(vwork / 'voix.wav'), '-filter_complex', fc, '-map', '[o]',
         '-ar', '48000', '-ac', '2', str(wav)])
    pieces = step['ecrans']
    lens = [p.get('duree', 1.5) if p.get('image') else p['a'] - p['de'] for p in pieces]
    starts = [sum(lens[:i]) for i in range(len(pieces))]
    vtot = sum(lens)
    anchors, rings = [(0.0, 0.0)], []
    for tp in step.get('taps', []):
        i = tp.get('piece', 0)
        if tp.get('tap', True) and tp.get('affiner', True) and not pieces[i].get('image'):
            tp = dict(tp, src=min(max(refine_tap(work, cfg['medias'][pieces[i]['ecran']], tp['src']), pieces[i]['de']), pieces[i]['a']))
        v = starts[i] + (tp['src'] - (0 if pieces[i].get('image') else pieces[i]['de']))
        d0, d1 = tp['dit']
        if tp.get('tap', True):  # appui juste après le mot
            ot, r0, r1 = o(wend(d1)) + 0.3, o(d0) - 0.25, None
        else:  # simple mise en avant pendant la phrase
            ot, r0, r1 = o(d0), o(d0) - 0.1, o(wend(d1)) + 0.4
        ot = snap(max(ot, anchors[-1][1] + 0.5))  # au moins 0,5 s entre deux appuis
        if not tp.get('tap', True):
            r0 = ot  # mise en avant : dès que l'écran visé est affiché, pas avant
            r1 = max(r1, ot + 1.0)
        if v > anchors[-1][0]:
            anchors.append((v, ot))
        rings.append(dict(tp, t0=max(0, r0), t1=r1 if r1 else ot - 0.12, piece=i))  # le cercle part juste avant l'appui
    dout = snap(max(LEAD + mv.total + 0.45, anchors[-1][1] + 1.0))
    anchors.append((vtot, dout))

    def omap(v):
        for (va, oa), (vb, ob) in zip(anchors, anchors[1:]):
            if va <= v <= vb:
                return oa + (ob - oa) * (v - va) / (vb - va) if vb > va else oa
        return dout
    clips, first = [], True
    for i, p in enumerate(pieces):
        inner = [va for va, _ in anchors if starts[i] < va < starts[i] + lens[i]]
        cuts = sorted({starts[i], starts[i] + lens[i], *inner})
        for j, (va, vb) in enumerate(zip(cuts, cuts[1:])):
            oa, ob = snap(omap(va)), snap(omap(vb))
            if ob - oa < 1 / FPS:
                continue
            q = dict(p, entree=first)
            q.pop('duree', None)
            if p.get('image'):
                q['duree'] = round(ob - oa, 4)
            else:
                q.update(de=round(p['de'] + va - starts[i], 3), a=round(p['de'] + vb - starts[i], 3),
                         vitesse=round((vb - va) / (ob - oa), 5))
            clip, _, _ = screen_clip(cfg, work, f'{k:02d}_{i}{j}', q)
            clips.append(clip)
            first = False
    events = [dict(type='etape', t0=t, t1=t + dout, num=step['etape'],
                   **cfg['etapes'][str(step.get('cle', step['etape']))])]
    for r, nxt in zip(rings, rings[1:]):  # un seul cercle à la fois
        r['t1'] = min(r['t1'], nxt['t0'])
    for r in rings:
        i = r['piece']
        r['t0'] = max(r['t0'], omap(starts[i]) + 0.05)
        r['t1'] = min(r['t1'], omap(starts[i] + lens[i]))
        if r['t1'] - r['t0'] < 0.2:
            continue
        x0, y0, sc = piece_geom(cfg, pieces[i])
        ax, ay = r['xy']
        events.append(dict(type='anneau', t0=t + r['t0'], t1=t + min(r['t1'], dout), x=x0 + ax * sc, y=y0 + ay * sc,
                           w=r.get('w', 0) * sc, h=r.get('h', 0) * sc, texte=r.get('texte', '')))
    for ch in step.get('pastilles', []):
        t0, t1 = (o(ch['dit'][0]), o(wend(ch['dit'][1])) + 0.6) if 'dit' in ch else (0, dout)
        events.append(dict(type='pastille', t0=t + t0, t1=t + min(t1, dout), texte=ch['texte']))
    return clips, events, (t, wav), dout


# ---------------------------------------------------------------- assemblage
def hauteur_cou(base, n=5, rapport=1.45):
    """Haut des sous-titres « cou » : juste sous le menton de le créateur, estimé depuis le haut et la largeur de sa tête
    (silhouette rembg, médiane sur n images)."""
    import numpy as np
    from rembg import new_session, remove
    ses, duree, cous = new_session('u2net_human_seg'), fe.probe(base), []
    for k in range(n):
        raw = subprocess.run(['ffmpeg', '-v', 'error', '-ss', f'{duree * (k + 1) / (n + 1):.2f}', '-i', str(base), '-frames:v', '1',
                              '-vf', 'scale=540:960', '-f', 'rawvideo', '-pix_fmt', 'rgb24', '-'], capture_output=True).stdout
        if len(raw) < 540 * 960 * 3:
            continue
        m = np.array(remove(Image.fromarray(np.frombuffer(raw, np.uint8).reshape(960, 540, 3)), session=ses, only_mask=True)) > 128
        larg = m.sum(1)
        lignes = np.nonzero(larg > 20)[0]
        if not len(lignes):
            continue
        haut = int(lignes[0])
        largeur = float(np.percentile(larg[haut:haut + 150], 90))  # largeur de la tête (avant le col)
        cous.append((haut + rapport * largeur) * 2)  # menton : tête ≈ rapport x sa largeur
    y = float(np.median(cous)) if cous else 1150
    return int(min(1240, max(1040, y)))


def fond_net(base, n=3):
    """Le décor est-il net ? Rapport entre les contours les plus nets du décor (cadres, affiches) et ceux de le créateur
    (99,5e centile du laplacien). Un mur uni ne fausse plus la mesure. > 0,55 = décor net, le créateur ne l'a pas flouté."""
    import cv2
    import numpy as np
    from rembg import new_session, remove
    ses, vals = new_session('u2net_human_seg'), []
    duree = fe.probe(base)
    for k in range(n):
        raw = subprocess.run(['ffmpeg', '-v', 'error', '-ss', f'{duree * (k + 1) / (n + 1):.2f}', '-i', str(base), '-frames:v', '1',
                              '-vf', 'scale=540:960', '-f', 'rawvideo', '-pix_fmt', 'rgb24', '-'], capture_output=True).stdout
        if len(raw) < 540 * 960 * 3:
            continue
        im = np.frombuffer(raw, np.uint8).reshape(960, 540, 3)
        m = (np.array(remove(Image.fromarray(im), session=ses, only_mask=True)) > 128).astype(np.uint8)
        lap = np.abs(cv2.Laplacian(cv2.cvtColor(im, cv2.COLOR_RGB2GRAY), cv2.CV_64F))
        fond, perso = ~(cv2.dilate(m, np.ones((25, 25))) > 0), cv2.erode(m, np.ones((15, 15))) > 0
        if fond.any() and perso.any():
            vals.append(float(np.percentile(lap[fond], 99.5) / max(np.percentile(lap[perso], 99.5), 1)))
    return sum(vals) / len(vals) if vals else 0.0

def flou_fond(work, base, force, pas=10):
    """Flou d'arrière-plan « portrait » : le créateur ET son micro restent nets, seul le décor est flouté.
    Masque calculé une image sur `pas` (u2netp, basse résolution) puis lissé ; le mélange flou/net est fait
    par ffmpeg (rapide). force = sigma du flou (9 = léger). Cache par taille de base.mp4."""
    import numpy as np
    from rembg import new_session, remove
    out = work / f'base_flou_{force}_{base.stat().st_size}.mp4'
    if out.exists():
        return out
    mw, mh = 288, 512
    dec = subprocess.Popen(['ffmpeg', '-v', 'error', '-i', str(base), '-vf', f'scale={mw}:{mh}', '-f', 'rawvideo',
                            '-pix_fmt', 'rgb24', '-'], stdout=subprocess.PIPE)
    masques = work / '_masques.mkv'
    enc = subprocess.Popen(['ffmpeg', '-v', 'error', '-y', '-f', 'rawvideo', '-pix_fmt', 'gray', '-s', f'{mw}x{mh}',
                            '-r', str(FPS), '-i', '-', '-c:v', 'ffv1', str(masques)], stdin=subprocess.PIPE)
    ses, k, prec, cible = new_session('u2netp'), 0, None, None
    while True:
        raw = dec.stdout.read(mw * mh * 3)
        if len(raw) < mw * mh * 3:
            break
        if k % pas == 0:
            im = Image.fromarray(np.frombuffer(raw, np.uint8).reshape(mh, mw, 3))
            prec = cible
            cible = np.array(remove(im, session=ses, only_mask=True), np.float32)
            if prec is None:
                prec = cible
        a = (k % pas) / pas  # fondu entre deux masques calculés
        m = prec * (1 - a) + cible * a if pas > 1 else cible
        enc.stdin.write(np.clip(m, 0, 255).astype(np.uint8).tobytes())
        k += 1
        if k % 600 == 0:
            print(f'  flou du décor : image {k}', flush=True)
    enc.stdin.close()
    enc.wait()
    dec.wait()
    fc = (f"[0:v]split[a][b];[b]scale=540:960,gblur=sigma={force / 2},scale=1080:1920[fond];"
          f"[1:v]scale=1080:1920,gblur=sigma=4,format=gray[m];[a][m]alphamerge[net];"
          f"[fond][net]overlay=format=auto,format=yuv420p[v]")
    run(['ffmpeg', '-v', 'error', '-y', '-i', str(base), '-i', str(masques), '-filter_complex', fc, '-map', '[v]',
         '-map', '0:a', '-c:v', 'libx264', '-crf', '16', '-preset', 'fast', '-c:a', 'copy', str(out)])
    masques.unlink(missing_ok=True)
    return out

def enveloppe_voix(base, t0, t1):
    """Volume de la voix, 30 valeurs/s entre 0 et 1 : la bouche de l'avatar suit la voix."""
    import numpy as np
    raw = subprocess.run(['ffmpeg', '-v', 'error', '-ss', f'{t0:.3f}', '-t', f'{t1 - t0:.3f}', '-i', str(base), '-vn', '-ac', '1',
                          '-ar', '16000', '-f', 's16le', '-'], capture_output=True).stdout
    x = np.frombuffer(raw, np.int16).astype(np.float32) / 32768
    hop = 16000 // FPS
    rms = np.array([np.sqrt((x[i:i + hop] ** 2).mean()) for i in range(0, max(len(x) - hop, 0), hop)] or [0.0])
    return [round(float(v), 3) for v in np.clip(rms / (np.percentile(rms, 95) + 1e-6), 0, 1)]


def detoure_personne(work, base, e):
    """Créateur détouré image par image (mots « derrière la tête ») : PNG transparents, en cache."""
    from rembg import new_session, remove
    n0, n1 = round(e['t0'] * FPS), round(e['t1'] * FPS)
    d = work / f"derr_{n0}_{n1}_{base.stat().st_size}"
    if not (d / 'ok').exists():
        d.mkdir(exist_ok=True)
        run(['ffmpeg', '-v', 'error', '-y', '-i', str(base), '-ss', f'{n0 / FPS:.4f}', '-frames:v', str(n1 - n0),
             str(d / 'f%04d.png')])
        ses = new_session('u2net_human_seg')
        for f in sorted(d.glob('f*.png')):
            im = Image.open(f).convert('RGB')
            m = remove(im.resize((540, 960)), session=ses, only_mask=True).resize(im.size, Image.BILINEAR)
            im.putalpha(m)
            im.save(d / ('c' + f.name[1:]))
            f.unlink()
        (d / 'ok').write_text('1')
    return [x.resolve().as_uri() for x in sorted(d.glob('c*.png'))]


def icone(nom):
    """Icône Lucide (licence ISC) en SVG, téléchargée une fois dans assets/icones."""
    f = ROOT / 'assets' / 'icones' / f'{nom}.svg'
    if not f.exists():
        f.parent.mkdir(parents=True, exist_ok=True)
        import urllib.request
        f.write_bytes(urllib.request.urlopen(f'https://unpkg.com/lucide-static@0.460.0/icons/{nom}.svg', timeout=30).read())
    return f.read_text(encoding='utf-8')


def logo(nom):
    """Logo d'outil (Simple Icons, CC0) en SVG monochrome, téléchargé une fois dans assets/logos."""
    f = ROOT / 'assets' / 'logos' / f'{nom}.svg'
    if not f.exists():
        f.parent.mkdir(parents=True, exist_ok=True)
        import urllib.request
        f.write_bytes(urllib.request.urlopen(f'https://cdn.jsdelivr.net/npm/simple-icons@13/icons/{nom}.svg', timeout=30).read())
    return f.read_text(encoding='utf-8').replace('<svg ', '<svg fill="currentColor" ')


def emoji_png(code):
    """Emoji Noto (Google, licence Apache 2.0) en PNG 512, téléchargé une fois dans assets/emojis."""
    f = ROOT / 'assets' / 'emojis' / f'{code}.png'
    if not f.exists():
        f.parent.mkdir(parents=True, exist_ok=True)
        import urllib.request
        f.write_bytes(urllib.request.urlopen(f'https://fonts.gstatic.com/s/e/notoemoji/latest/{code}/512.png', timeout=30).read())
    return f.resolve().as_uri()


def icone3d(nom):
    """Icône 3D Fluent Emoji (Microsoft, licence MIT), PNG transparent mis en cache : nom anglais, ex. "prohibited",
    "light bulb", "laptop" (liste : github.com/microsoft/fluentui-emoji/tree/main/assets)."""
    import urllib.parse
    import urllib.request
    n = nom.strip().lower().replace('_', ' ')
    f = ROOT / 'assets' / 'icones3d' / f"{n.replace(' ', '_')}.png"
    if not f.exists():
        f.parent.mkdir(parents=True, exist_ok=True)
        dossier = urllib.parse.quote(n[:1].upper() + n[1:])
        url = f"https://raw.githubusercontent.com/microsoft/fluentui-emoji/main/assets/{dossier}/3D/{n.replace(' ', '_')}_3d.png"
        try:
            f.write_bytes(urllib.request.urlopen(url, timeout=30).read())
        except Exception as exc:
            sys.exit(f'icône 3D introuvable : « {nom} » ({exc}). Voir github.com/microsoft/fluentui-emoji/tree/main/assets')
    return f.resolve().as_uri()


def deplier_emojis(evs):
    """Groupe d'emojis animés : {"type": "emoji", "a": "...", "emojis": [{"emoji": "1f3e0", "mot": "remote"}, ...]}
    -> un emoji par mot, apparition au mot près, positions alternées autour de la tête (compte pour 1 animation)."""
    POS = [[790, 330], [70, 520], [790, 700], [70, 300]]
    out = []
    for ev in evs:
        if ev.get('type') == 'emoji' and ev.get('emojis'):
            for k, it in enumerate(ev['emojis']):
                out.append(dict(type='emoji', de=it.get('mot') or ev.get('de'), a=ev['a'], emoji=it['emoji'],
                                position=it.get('position') or POS[k % len(POS)], son=ev.get('son', 'pop')))
        else:
            out.append(ev)
    return out


def emoji_anime(code):
    """Emoji animé Noto en Lottie (None s'il n'existe pas en version animée)."""
    f = ROOT / 'assets' / 'emojis' / f'{code}.json'
    if not f.exists():
        import urllib.request
        try:
            f.write_bytes(urllib.request.urlopen(f'https://fonts.gstatic.com/s/e/notoemoji/latest/{code}/lottie.json', timeout=30).read())
        except Exception:
            return None
    return json.loads(f.read_text(encoding='utf-8'))


def main():
    cfg = json.loads(Path(sys.argv[1]).read_text(encoding='utf-8'))
    # règles du profil vérifiées AVANT tout rendu (un agent ne peut pas les contourner)
    if subprocess.run([sys.executable, str(ROOT / 'controle_regles.py'), sys.argv[1]]).returncode:
        sys.exit('Rendu refusé : corrige les règles signalées ci-dessus.')
    import profil as _profil
    prof = _profil.charger(cfg.get('profil'))  # style du créateur (profils/<nom>/profil.json)
    pal = {'nb': dict(couleur='#111111', accent='#ffffff', fond='#ffffff', sombre='#0a0a0a', halo='rgba(255,255,255,.06)')}.get(
        cfg.get('palette'), _profil.palette(prof))  # « nb » : noir et blanc strict ; sinon les couleurs du profil
    cfg = dict(cfg, **{k: v for k, v in pal.items() if k not in cfg})  # palette appliquée partout (fonds compris)
    cfg.setdefault('sous_titres', prof['sous_titres']['style'])
    cfg.setdefault('sous_titres_y', prof['sous_titres'].get('y'))
    cfg.setdefault('sons', prof['sons'])
    cfg['face'].setdefault('flou_fond', prof['flou_fond'])
    try:  # mode léger (machine modeste) : ~/.motivy/config.toml « leger = true »
        import tomllib
        _conf = Path(os.environ.get('MOTIVY_HOME') or Path.home() / '.motivy') / 'config.toml'
        if _conf.exists() and tomllib.loads(_conf.read_text(encoding='utf-8')).get('leger'):
            cfg['face']['flou_fond'] = 0
            print('mode léger : pas de flou du décor', flush=True)
    except Exception:
        pass
    work = Path(cfg['travail'])
    work.mkdir(parents=True, exist_ok=True)
    fcfg = dict(cfg['face'], travail=str(work))
    cfg['face'] = fcfg
    tr = fe.transcribe(fcfg, work)
    words = tr['words']
    clips, events, caps, t = [], [], [], 0.0
    caps2, sfx = [], []  # sous-titres à mot-clé, effets sonores (t, nom, gain dB)
    ecrans = []  # (début, fin) des parties écran : là où va la musique
    vos = []  # (début, wav) des phrases de voix off
    vo = None
    if cfg.get('voix_off'):
        vcfg = dict(cfg['voix_off'])
        vwork = Path(vcfg['travail'])
        vwork.mkdir(parents=True, exist_ok=True)
        vo = (vcfg, vwork, fe.transcribe(vcfg, vwork)['words'], fe.silences(vcfg, vwork), fe.probe(vcfg['source']))
    prev = None
    for k, part in enumerate(cfg['parties']):
        if 'ecran' in part:
            part.setdefault('entree', prev != part['etape'])
        prev = part.get('etape')
        if 'face' in part:
            fd = Finder(words)
            tsrc = lambda x, end=False: fd.find(x, end) if isinstance(x, str) else x
            pr = []
            for pc in part.get('punchs', []):  # zooms rapprochés, donnés par le texte
                pr.append([tsrc(pc[0]), tsrc(pc[1], True)])
            fd.pos = 0
            cfg['face']['punchs_src'] = pr
            clip, segs = face_clip(cfg, work, k, part['face'])
            mp = VMap(fe.Map(segs), cfg['face'].get('vitesse', 1.0))
            off = t
            pw = [w for w in words if part['face'][0] <= w['start'] <= part['face'][1]]
            if cfg.get('sous_titres', 'cote') in ('accent', 'cote', 'cou'):  # « cou » = style par défaut depuis le 01/12/2026
                caps2 += caps_accent(dict(fcfg, _cou=cfg.get('sous_titres') == 'cou',
                                          mots_par_groupe=fcfg.get('mots_par_groupe', 5 if cfg.get('sous_titres') == 'cou' else 3)),
                                     pw, mp, off)
            else:
                for c in fe.captions(dict(fcfg, mots_par_ligne=cfg.get('mots_par_ligne', 5)), pw, mp):
                    caps.append(dict(l=c['l'], r=c['r'], lt=c['lt'] + off, rt=None if c['rt'] is None else c['rt'] + off,
                                     end=min(c['end'], mp.total) + off))
            for pa, pb in pr:
                sfx.append((mp(pa) + off, 'impact', -9))
            for ev in deplier_emojis(part.get('evenements', [])):
                de, a = tsrc(ev['de']), tsrc(ev['a'], True)
                e = dict(ev, t0=mp(de) + off, t1=mp(a) + off)
                if ev['type'] == 'kinetic' and 'mots' not in ev:  # mots tels que prononcés
                    def fixw(w):  # mêmes corrections que les sous-titres
                        t_ = w['word'].strip()
                        for x, y in fcfg.get('corrections', {}).items():
                            if '@' in x:
                                m_, at = x.split('@')
                                if abs(w['start'] - float(at)) < 0.06:
                                    t_ = t_.replace(m_, y)
                            else:
                                t_ = t_.replace(x, y)
                        return t_.rstrip(',.;:')
                    e['mots'] = [dict(w=fixw(w), t=mp(w['start']) + off)
                                 for w in words if de - 0.05 <= w['start'] <= a and mp.inside(w['start'] + 0.02)]
                    # Removed systematic tick per word to avoid audio fatigue
                    pass
                if 'reperes_mots' in ev:  # repères donnés par le texte (apparitions au mot près)
                    e['reperes'] = [mp(tsrc(x)) + off for x in ev['reperes_mots']]
                    for x in e['reperes']:
                        sfx.append((x, ev.get('son_repere', 'clic' if ev.get('scene') == 'verre' else 'pop'), -15))  # interrupteurs de la liste en verre : vrai clic
                son = ev.get('son', {'avatar': 'pop', 'kinetic': 'whoosh_court', 'maquette': 'swoosh', 'illus': 'swoosh', 'sujet': 'swipe',
                                     'cta': 'pop', 'titre': 'whoosh_court', 'commentaire': 'pop', 'plan': 'whoosh_court',
                                     'derriere': 'whoosh_court', 'emoji': 'pop'}.get(ev['type']))
                if son:  # effets discrets (discrets : « pas agressifs »)
                    sfx.append((e['t0'], son, -16 if ev['type'] == 'emoji' else -13))
                if 'reperes' in ev:
                    e['reperes'] = [mp(x) + off for x in ev['reperes']]
                if 'media' in ev:
                    e['src'] = Path(cfg['medias'][ev['media']]).resolve().as_uri()
                if 'lottie' in ev:  # animation Lottie embarquée (pas de chargement asynchrone)
                    e['lottie_data'] = json.loads(Path(cfg['medias'][ev['lottie']]).read_text(encoding='utf-8'))
                if ev['type'] == 'derriere' and 'y' not in ev:  # haut de la tête, déduit de la position du visage
                    e['tete'] = ev.get('tete', fcfg.get('visage', [540, 700])[1] - 240)
                if 'emoji' in ev:
                    e['src'] = emoji_png(ev['emoji'])
                    if ev.get('anime', True):  # emoji animé Noto (Google, CC BY 4.0 : créditer dans la description)
                        e['lottie_data'] = emoji_anime(ev['emoji'])
                if 'icone3d' in ev:
                    e['src3d'] = icone3d(ev['icone3d'])
                for it in e.get('items', []):
                    if isinstance(it, dict) and 'icone3d' in it:
                        it['src'] = icone3d(it['icone3d'])
                    if isinstance(it, dict) and 'icone' in it:
                        it['svg'] = icone(it['icone'])
                    if isinstance(it, dict) and 'logo' in it:
                        it['svg'] = logo(it['logo'])
                    if isinstance(it, dict) and 'media' in it:
                        it['src'] = Path(cfg['medias'][it['media']]).resolve().as_uri()
                if 'medias' in ev:
                    e['srcs'] = [Path(cfg['medias'][m]).resolve().as_uri() for m in ev['medias']]
                events.append(e)
            dur = mp.total
            events.append(dict(type='visage', t0=t, t1=t + dur))
            for c in caps2:  # « pop » seulement avec les sous-titres à mot-clé (sinon trop chargé)
                if cfg.get('sous_titres', 'cote') == 'accent' and c['acc'] >= 0 and off <= c['t0'] < off + dur:
                    sfx.append((c['ws'][c['acc']]['t'], 'pop', -18))
        elif 'ecrans' in part:  # étape avec voix off
            cl, evs, v, dur = etape_vo(cfg, work, k, part, t, vo)
            clips += cl[:-1]
            clip = cl[-1]
            events += evs
            vos.append(v)
            ecrans.append((t, t + dur))
        elif 'ecran' in part:
            clip, dur, (x0, y0, sc) = screen_clip(cfg, work, f'{k:02d}', part)
            ecrans.append((t, t + dur))
            sp, de = part.get('vitesse', 1.0), part.get('de', 0)
            conv = lambda ts: t + (ts - de) / sp
            events.append(dict(type='etape', t0=t, t1=t + dur, num=part['etape'], **cfg['etapes'][str(part.get('cle', part['etape']))]))
            for an in part.get('anneaux', []):
                ax, ay = an['xy']
                events.append(dict(type='anneau', t0=conv(an['de']), t1=min(conv(an['a']), t + dur),
                                   x=x0 + ax * sc, y=y0 + ay * sc, w=an.get('w', 0) * sc, h=an.get('h', 0) * sc,
                                   texte=an.get('texte', '')))
            for ch in part.get('pastilles', []):
                events.append(dict(type='pastille', t0=conv(ch['de']) if 'de' in ch else t,
                                   t1=min(conv(ch['a']), t + dur) if 'a' in ch else t + dur, texte=ch['texte']))
        else:  # carte de fin
            dur = part['duree']
            sfx.append((t + 0.1, 'ding', -10))
            clip = still_clip(work, k, endcard_bg(work, cfg.get('couleur', '#FF5A1F')), dur)
            events.append(dict(part, type='fin', t0=t, t1=t + dur))
        clips.append(clip)
        t += dur
    total = t
    print(f'{len(clips)} parties, {total:.1f} s')

    base = work / 'base.mp4'
    lst = work / 'clips.txt'
    lst.write_text(''.join(f"file '{c.name}'\n" for c in clips))
    run(['ffmpeg', '-v', 'error', '-y', '-f', 'concat', '-safe', '0', '-i', str(lst), '-c:v', 'copy', '-c:a', 'pcm_s16le', str(base)])

    ff = fcfg.get('flou_fond', 0)
    if ff == 'auto':  # décor pas flouté au tournage le décor ? on mesure, et on floute légèrement s'il est net
        net = fond_net(base)
        ff = 9 if net > 0.55 else 0
        print(f'netteté du décor : {net:.2f} (décor/créateur) -> ' + ('flou léger appliqué' if ff else 'décor déjà flou, on garde'), flush=True)
    if ff:
        base = flou_fond(work, base, int(ff))
    cou_y = cfg.get('sous_titres_y')
    if cfg.get('sous_titres', 'cote') == 'cou' and not cou_y:
        cou_y = hauteur_cou(base, rapport=prof['visage']['rapport_tete'])
        print(f'sous-titres au niveau du cou : y = {cou_y} px', flush=True)
    av = _profil.avatar(prof)
    for e in events:
        if e.get('type') == 'avatar':  # avatar 3D du créateur : profils/<nom>/avatar/{closed,ah,oh,ee,shock}.png
            if not av:
                sys.exit('Évènement avatar : le profil n’a pas de dossier avatar/ (closed, ah, oh, ee, shock en .png).')
            e['sprites'] = {k: (av / f'{k}.png').as_uri() for k in ('closed', 'ah', 'oh', 'ee', 'shock')}
            if e.get('expression', 'parle') == 'parle':
                e['env'] = enveloppe_voix(base, e['t0'], e['t1'])
    for e in events:
        if e.get('type') == 'derriere':
            print('détourage pour les mots derrière la tête', round(e['t0'], 1), 's')
            e['cut'] = detoure_personne(work, base, e)
            if 'y' not in e and 'tete_fixe' not in e:  # haut RÉEL de la tête pendant l'évènement (le créateur bouge)
                hauts = []
                for u in e['cut'][::max(1, len(e['cut']) // 6)]:
                    al = Image.open(Path(__import__('urllib.parse').parse.unquote(u.replace('file:///', '')))).getchannel('A').crop((340, 0, 740, 1920))
                    bb = al.point(lambda v: 255 if v > 128 else 0).getbbox()
                    if bb:
                        hauts.append(bb[1])
                if hauts:
                    e['tete'] = min(hauts)
    (work / 'evenements.json').write_text(json.dumps(  # pour verif_livrable.py : une image au milieu de chaque évènement
        [dict(type=e.get('type'), nom=e.get('scene') or e.get('texte') or e.get('emoji') or '', t0=e['t0'], t1=e['t1'])
         for e in events], ensure_ascii=False), encoding='utf-8')
    page = (ROOT / cfg.get('calque', 'tuto_overlay.html')).read_text(encoding='utf-8')
    data = dict(events=events, caps=caps, caps2=caps2, brand=cfg.get('couleur', '#FF5A1F'), accent=cfg.get('accent', '#f3a48e'),
                fond=cfg.get('fond'), sombre=cfg.get('sombre'), halo=cfg.get('halo'),
                style=cfg.get('sous_titres', 'cote'), cou_y=cou_y)
    html = work / 'overlay.html'
    html.write_text(page.replace('__FONTS__', fe.FONTS).replace('__LOTTIE__', (ROOT / 'assets' / 'lottie.min.js').resolve().as_uri()).replace('__DATA__', json.dumps(data, ensure_ascii=False)), encoding='utf-8')

    n = int(total * FPS)
    out = Path(cfg['sortie'])
    out.parent.mkdir(parents=True, exist_ok=True)
    # son traité à part : dans la commande combinée, ~3 s du long silence numérique du milieu disparaissaient
    # (la conclusion arrivait 4 s trop tôt). En passe seule, la durée est exacte.
    audio = work / 'audio.m4a'
    if vos:  # voix off posée sur la base (silencieuse sous les écrans), puis même traitement que la voix face caméra
        vin = work / 'base_vo.wav'
        ins, fc = ['-i', str(base)], ''
        for i, (t0, w) in enumerate(vos):
            ins += ['-i', str(w)]
            fc += f'[{i + 1}:a]adelay={int(t0 * 1000)}|{int(t0 * 1000)}[d{i}];'
        fc += '[0:a]' + ''.join(f'[d{i}]' for i in range(len(vos))) + f'amix=inputs={len(vos) + 1}:duration=first:normalize=0[a]'
        run(['ffmpeg', '-v', 'error', '-y', *ins, '-filter_complex', fc, '-map', '[a]', '-c:a', 'pcm_s16le', str(vin)])
    else:
        vin = base
    # traitement de la voix : réglable par projet (« voix_filtre »)
    voix = (voix_pro_filtre(vin) if cfg.get('voix_filtre') == 'pro' else cfg.get('voix_filtre')) if cfg.get('voix_filtre') else None
    voix = voix or cfg.get('voix_filtre_defaut', 'highpass=f=70,acompressor=threshold=0.08:ratio=3:attack=5:release=120,loudnorm=I=-15:TP=-1.5')
    voix += ',aresample=48000:async=1'
    if cfg.get('sons') == 'externe':  # vrais sons posés ensuite par real-sfx (earshot, Openverse, bibliothèque) : pas de synthèse ici
        TYPES = {'whoosh': 'whoosh', 'whoosh_court': 'whoosh', 'swoosh': 'whoosh', 'swipe': 'wipe', 'pop': 'pop', 'bubble': 'pop',
                 'impact': 'hit', 'ding': 'chime', 'tick': 'tick', 'clic': 'click', 'shutter': 'click', 'cash': 'coin'}
        cues = [dict(t=round(tt, 3), type=TYPES.get(nm, 'pop'), g=round(10 ** ((gg + 13) / 20), 2)) for tt, nm, gg in sfx]
        for e in events:  # fermeture du cercle des maquettes (l'ouverture a déjà son swoosh)
            if e.get('type') == 'maquette':
                cues.append(dict(t=round(e['t1'] - 0.4, 3), type='whoosh', len=0.38, g=0.5))
            if e.get('type') == 'plan' and e.get('barre'):  # la croix qui se dessine
                cues.append(dict(t=round(e['t0'] + e.get('barre_t', min(1.2, (e['t1'] - e['t0']) * .4)), 3), type='hit', g=0.6))
        (work / 'cues_sons.json').write_text(json.dumps(sorted(cues, key=lambda c: c['t']), ensure_ascii=False, indent=1), encoding='utf-8')
        print(f'{len(cues)} repères de sons écrits pour real-sfx : {work / "cues_sons.json"}', flush=True)
        sfx = []
    mu = cfg.get('musique')
    if mu and ecrans:  # musique sous les parties sans voix (écrans), avec fondus
        m0, m1 = ecrans[0][0], ecrans[-1][1]
        d, (fi, fo) = m1 - m0, mu.get('fondus', [0.4, 1.2])
        fc = (f"[0:a]{voix}[v];[1:a]atrim=0:{d:.3f},asetpts=PTS-STARTPTS,aresample=48000,loudnorm=I={mu.get('lufs', -17)}:TP=-2,"
              f"afade=t=in:d={fi},afade=t=out:st={d - fo:.3f}:d={fo},adelay={int(m0 * 1000)}|{int(m0 * 1000)},apad[m];"
              f"[v][m]amix=inputs=2:duration=first:normalize=0,alimiter=limit=0.95[a]")
        run(['ffmpeg', '-v', 'error', '-y', '-i', str(vin), '-ss', str(mu.get('depuis', 0)), '-i', mu['fichier'],
             '-filter_complex', fc, '-map', '[a]', '-c:a', 'aac', '-b:a', '192k', str(audio)])
    else:
        if sfx:
            lib = Path(__file__).resolve().parent / 'assets' / 'sfx'
            names = sorted({nm for _, nm, _ in sfx})
            ins = ['-i', str(vin)] + sum((['-i', str(lib / f'{nm}.wav')] for nm in names), [])
            fc = f'[0:a]{voix}[v];'
            labels = []
            for j, nm in enumerate(names):
                uses = [(tt, g) for tt, nn, g in sfx if nn == nm]
                fc += f'[{j + 1}:a]asplit={len(uses)}' + ''.join(f'[{nm}{q}]' for q in range(len(uses))) + ';' if len(uses) > 1 else f'[{j + 1}:a]anull[{nm}0];'
                for q, (tt, g) in enumerate(uses):
                    ms = max(0, int(tt * 1000))
                    fc += f'[{nm}{q}]volume={g}dB,adelay={ms}|{ms}[s{nm}{q}];'
                    labels.append(f'[s{nm}{q}]')
            fc += '[v]' + ''.join(labels) + f'amix=inputs={len(labels) + 1}:duration=first:normalize=0,alimiter=limit=0.95[a]'
            run(['ffmpeg', '-v', 'error', '-y', *ins, '-filter_complex', fc, '-map', '[a]', '-c:a', 'aac', '-b:a', '192k', str(audio)])
        else:
            run(['ffmpeg', '-v', 'error', '-y', '-i', str(vin), '-vn', '-af', voix, '-c:a', 'aac', '-b:a', '192k', str(audio)])
    ff = subprocess.Popen(['ffmpeg', '-v', 'error', '-y', '-i', str(base), '-f', 'rawvideo', '-pix_fmt', 'rgba', '-s', f'{W}x{H}',
                           '-r', str(FPS), '-i', '-', '-i', str(audio), '-filter_complex',
                           '[0:v][1:v]overlay=0:0:format=auto,format=yuv420p[v]',
                           '-map', '[v]', '-map', '2:a', '-c:v', 'libx264', '-crf', '17', '-preset', 'medium', '-c:a', 'copy',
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
                buf = Image.open(BytesIO(pg.screenshot(omit_background=True))).convert('RGBA').tobytes()
            prev_key, prev_buf = key, buf
            ff.stdin.write(buf)
            if f % 300 == 0:
                print(f'  image {f}/{n}', flush=True)
        b.close()
    ff.stdin.close()
    ff.wait()
    print('ok', out, round(total, 1), 's')


if __name__ == '__main__':
    main()
