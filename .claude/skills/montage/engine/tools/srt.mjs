#!/usr/bin/env node
// Subtitle file of an edit: node engine/tools/srt.mjs <project> [--max 7]  ->  <project>/output/<name>.srt
// Reads files/words.md (SHORT times, written by `short.mjs prepare`) and the spec's captions.replace, so the .srt says
// what the burnt-in captions say. A cue holds up to --max words (7) and closes after each sentence (or a comma after 4
// words); it ends where the next cue starts, at most 3 s after its last word started. Run it after the last `prepare`.
import fs from 'node:fs'; import path from 'node:path'; import vm from 'node:vm';

const args = process.argv.slice(2), mi = args.indexOf('--max');
const MAX = mi >= 0 ? +args.splice(mi, 2)[1] : 7, PROJ = path.resolve(args[0] || '.');
const md = path.join(PROJ, 'files/words.md');
if (!fs.existsSync(md)) throw new Error(`${md} missing: run short.mjs prepare first`);

// spec captions.replace: [[from, to], ...], applied to the spoken text like the live captions
let replace = [];
try { const ctx = { window: {} }; vm.runInNewContext(fs.readFileSync(path.join(PROJ, 'source/spec.js'), 'utf8'), ctx); replace = ctx.window.SPEC?.captions?.replace || []; } catch {}

const rows = fs.readFileSync(md, 'utf8').split('\n').map(l => l.match(/^\|\s*([\d.]+)\s*\|\s*([\d.]+)\s*\|\s*(.+?)\s*\|\s*$/)).filter(Boolean)
  .map(m => ({ t: +m[2], text: m[3] }));
if (!rows.length) throw new Error(`no words in ${md}`);
const total = +(fs.readFileSync(md, 'utf8').match(/Short duration: ([\d.]+)s/)?.[1] || rows.at(-1).t + 2);

const cues = []; let cur = null;
for (const r of rows) {
  const n = r.text.split(/\s+/).length;
  if (!cur || cur.n + n > MAX) { cur = { t: r.t, words: [], n: 0 }; cues.push(cur); }
  cur.words.push(r.text); cur.n += n; cur.last = r.t;
  if (/[.!?…]["»)]?$/.test(r.text) || (/,$/.test(r.text) && cur.n >= 4)) cur = null;   // a sentence ends (or a comma after 4 words): next word opens a new cue
}
const fix = s => replace.reduce((a, [f, to]) => a.split(f).join(to), s).replace(/\s+/g, ' ').trim();
const stamp = x => { const ms = Math.max(0, Math.round(x * 1000)), h = Math.floor(ms / 3600000), m = Math.floor(ms / 60000) % 60, s = Math.floor(ms / 1000) % 60;
  return `${String(h).padStart(2, '0')}:${String(m).padStart(2, '0')}:${String(s).padStart(2, '0')},${String(ms % 1000).padStart(3, '0')}`; };
const out = cues.map((c, i) => {
  const end = Math.min(cues[i + 1]?.t ?? total, c.last + 3, total);
  return `${i + 1}\n${stamp(c.t)} --> ${stamp(Math.max(end, c.t + .3))}\n${fix(c.words.join(' '))}\n`;
}).join('\n');
fs.mkdirSync(path.join(PROJ, 'output'), { recursive: true });
const file = path.join(PROJ, 'output', `${path.basename(PROJ)}.srt`);
fs.writeFileSync(file, out);
console.log(`[srt] ${cues.length} cues -> ${file}`);
