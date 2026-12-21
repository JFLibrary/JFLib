// The microphone's samples from the worklet into WASM (web/audio.js WorkerAudio, lib/plat/web_capture.rs) without a
// browser: a host like web_capture.rs's, whose buffer holds 65536 samples, and a guard behind it.  A chunk of 200 ms
// at 48 kHz with 8 channels (76800 samples) has to arrive whole, in whole frames, and nothing may be written past
// the buffer.  Another device in the middle: only its port is heard.  Both copies of audio.js (web/ and lib/cargo_jflib/web/) are tried.
//   node apps/audiotest/tests/audio_input_pieces.mjs
import assert from 'node:assert/strict';
import {resolve, dirname} from 'node:path';
import {fileURLToPath, pathToFileURL} from 'node:url';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..', '..', '..');
const CAP = 1 << 16, AT = 4096, GUARD = 4096;

for (const copy of ['web/audio.js', 'lib/cargo_jflib/web/audio.js']) {
  const {WorkerAudio} = await import(pathToFileURL(resolve(root, copy)).href);
  for (const channels of [1, 3, 7, 8]) {
    const memory = {buffer: new ArrayBuffer((AT + CAP + GUARD) * 4)};
    const heap = new Float32Array(memory.buffer);
    heap.fill(-7); // the guard's value
    const got = [];
    let asked = 0;
    // web_capture.rs's host: 0 the buffer for min(v, 65536) samples, 1 they are in it (whole frames only)
    const exports = {jfgui_audio_input(id, what, v) {
      if (id !== 5) return 0;
      if (what === 0) { asked = Math.min(v, CAP); heap.fill(0, AT, AT + asked); return AT * 4; }
      if (what === 1) { const n = Math.min(asked, v); assert.equal(n % channels, 0, `${copy}: whole frames of ${channels}`); got.push(...heap.subarray(AT, AT + n)); }
      return 1;
    }};
    const audio = new WorkerAudio(() => exports, () => memory);
    const port = {onmessage: null, close() {}};
    audio.message({type: 'audio-in', id: 5, state: 2, rate: 48000, port});
    const chunk = Float32Array.from({length: 9600 * channels}, (_, i) => (i % 1000) / 1000);
    port.onmessage({data: chunk});
    assert.ok(heap.subarray(AT + CAP).every(x => x === -7), `${copy}, ${channels} channel(s): nothing written past the host's buffer`);
    assert.equal(got.length, chunk.length, `${copy}, ${channels} channel(s): every sample arrives`);
    assert.ok(got.every((x, i) => x === chunk[i]), `${copy}, ${channels} channel(s): in order`);
    console.log(`PASS ${copy}: ${chunk.length} samples of ${channels} channel(s) in ${Math.ceil(chunk.length / 65520)} piece(s)`);
  }
  // the device goes away and another one comes: samples of the old one that still wait are not heard as the new one's
  const memory = {buffer: new ArrayBuffer((AT + CAP) * 4)}, heap = new Float32Array(memory.buffer), got = [], states = [];
  let open = 5;
  const exports = {jfgui_audio_input(id, what, v) {
    if (id !== open) return 0;
    if (what === 0) return AT * 4;
    if (what === 1) got.push(...heap.subarray(AT, AT + v)); else states.push(v);
    return 1;
  }};
  const audio = new WorkerAudio(() => exports, () => memory);
  const port = () => ({onmessage: null, closed: false, close() { this.closed = true; }});
  const say = (p, value) => p.onmessage?.({data: new Float32Array(4).fill(value)});
  const old = port(), next = port();
  audio.message({type: 'audio-in', id: 5, state: 2, rate: 48000, port: old});
  say(old, 0.25);
  audio.message({type: 'audio-in', id: 5, state: 4}); // unplugged
  say(old, 0.5);
  audio.message({type: 'audio-in', id: 5, state: 2, rate: 44100, port: next});
  say(old, 0.5);
  say(next, 0.75);
  assert.deepEqual(got, [0.25, 0.25, 0.25, 0.25, 0.75, 0.75, 0.75, 0.75], `${copy}: only the new device's samples after the change`);
  assert.ok(old.closed && !next.closed, `${copy}: the old port is closed`);
  assert.deepEqual(states, [2 | 48000 << 8, 4, 2 | 44100 << 8], `${copy}: the states reach the app`);
  // the capture ends: its port goes, the app is told nothing
  audio.message({type: 'audio-in', id: 5, state: 0});
  say(next, 0.5);
  assert.ok(next.closed && got.length === 8 && states.length === 3 && audio.inputs.size === 0, `${copy}: nothing comes after the end`);
  // ... also when the end is still under way: the app knows the capture no more
  const last = port();
  audio.message({type: 'audio-in', id: 5, state: 2, rate: 48000, port: last});
  open = 6;
  say(last, 0.5);
  assert.ok(last.closed && got.length === 8 && audio.inputs.size === 0, `${copy}: a chunk after the end closes the port`);
  console.log(`PASS ${copy}: one port a capture: another device, the end`);
}
