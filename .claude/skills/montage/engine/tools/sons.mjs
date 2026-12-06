#!/usr/bin/env node
// Short sound kit of the full-screen look, made with the engine's own synth (lib/dsp.js): no download, no rights to clear.
//   node engine/tools/sons.mjs [--out <dir>]      (default: <skill>/assets/sfx)
// punch.mp3: a soft low knock under an instant zoom-in (sfx.kit.punch)
// pop.mp3:   a short round blip when an emoji, an icon or a logo lands (sfx.kit.pop)
// Each file is peak-normalised to -1 dBFS: the mixer levels every kit hit on its own (sfx.kit.gain), so the file level does not matter.
import fs from 'node:fs'; import path from 'node:path'; import { spawn } from 'node:child_process';
import { studio, SR } from '../lib/dsp.js';
import { FFMPEG } from '../platform.mjs';

const args = process.argv.slice(2), oi = args.indexOf('--out');
const out = path.resolve(oi >= 0 ? args[oi + 1] : path.join(import.meta.dirname, '../../assets/sfx'));
fs.mkdirSync(out, { recursive: true });

const SOUNDS = {
  punch: { dur: .36, draw: X => { X.tom(0, .7, 60); X.thud(0, .6); X.tick(0, 1800, .04); } },
  pop: { dur: .22, draw: X => { X.pop(0, 640, .5); X.pop(.014, 980, .18); } },
};

const encode = (file, L, R) => new Promise((ok, ko) => {
  const p = spawn(FFMPEG, ['-v', 'error', '-y', '-f', 'f32le', '-ar', String(SR), '-ac', '2', '-i', 'pipe:0', '-c:a', 'libmp3lame', '-b:a', '192k', file], { stdio: ['pipe', 'inherit', 'inherit'] });
  p.on('close', c => c ? ko(new Error(`ffmpeg exited ${c}`)) : ok());
  const I = new Float32Array(L.length * 2); for (let i = 0; i < L.length; i++) { I[2 * i] = L[i]; I[2 * i + 1] = R[i]; }
  p.stdin.end(Buffer.from(I.buffer));
});

for (const [name, s] of Object.entries(SOUNDS)) {
  const X = studio(s.dur + .05, 3); s.draw(X);
  const [L, R] = X.SFX; let pk = 0;
  for (let i = 0; i < L.length; i++) pk = Math.max(pk, Math.abs(L[i]), Math.abs(R[i]));
  const k = pk ? Math.pow(10, -1 / 20) / pk : 1, n = Math.round(s.dur * SR), fade = Math.round(Math.min(.08, s.dur / 4) * SR);
  const l = new Float32Array(n), r = new Float32Array(n);
  for (let i = 0; i < n; i++) { const g = k * Math.min(1, (n - i) / fade); l[i] = L[i] * g; r[i] = R[i] * g; }
  const file = path.join(out, `${name}.mp3`); await encode(file, l, r);
  console.log(`[sons] ${file} (${s.dur}s)`);
}
