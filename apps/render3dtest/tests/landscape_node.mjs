// render3dtest's WebAssembly build in Node (GAME2 wave 1c): the test landscapes' checksums without a GPU (lib/geom's
// Heightfield and Landscape, the same bits as on Windows, Linux and macOS: terraintest.rs LANDSCAPE_SUMS).  No browser, no
// npm packages.
//
//   python build_rs.py app render3dtest --target web
//   node apps/render3dtest/tests/landscape_node.mjs [BUILD_DIR]      (default: build)
//
// Runs every .wasm of BUILD_DIR/web/render3dtest (the plain, SIMD and threaded builds) with --landscape and prints its
// output; exit code 1 when a run fails or two builds print different lines.
import { readFileSync, readdirSync } from 'node:fs';
import { resolve } from 'node:path';

const dir = resolve(process.argv[2] || 'build', 'web', 'render3dtest');
const files = readdirSync(dir).filter(f => f.endsWith('.wasm')).sort();
if (!files.length) throw new Error(`no .wasm in ${dir}`);
let first = null;
let failed = false;
for (const file of files) {
  const module = await WebAssembly.compile(readFileSync(resolve(dir, file)));
  let instance;
  let stdout = '';
  let stderr = '';
  const known = {
    write(stream, ptr, len) {
      const text = new TextDecoder().decode(new Uint8Array(instance.exports.memory.buffer, ptr, len));
      if (stream === 1) stdout += text; else stderr += text;
    },
    exit(code) { throw new Error(`exit ${code}: ${stderr}`); },
    time_us() { return performance.now() * 1000; },
    thread_count() { return 1; },
  };
  // anything else the runtime imports (frames, services, threads, the GPU) is not used by this run
  const jfgui = new Proxy(known, { get: (t, k) => (k in t ? t[k] : () => 0) });
  const imports = {};
  for (const imp of WebAssembly.Module.imports(module)) {
    imports[imp.module] ??= {};
    if (imp.kind === 'function') imports[imp.module][imp.name] = imp.module === 'jfgui' ? jfgui[imp.name] : () => 0;
    else if (imp.kind === 'memory') imports[imp.module][imp.name] = new WebAssembly.Memory({ initial: 512, maximum: 65536, shared: true });
  }
  try {
    instance = await WebAssembly.instantiate(module, imports);
  } catch (e) {
    process.stdout.write(`== ${file}: not runnable here (${e.message})\n`);
    continue;
  }
  const data = new TextEncoder().encode('--landscape');
  const ptr = instance.exports.jfgui_buffer(data.length);
  new Uint8Array(instance.exports.memory.buffer, ptr, data.length).set(data);
  const t0 = performance.now();
  const code = instance.exports.jfgui_start(800, 600, 96, data.length);
  const ms = (performance.now() - t0).toFixed(0);
  process.stdout.write(`== ${file} (exit ${code}, ${ms} ms)\n${stdout}${stderr ? 'stderr: ' + stderr : ''}`);
  if (code !== 0) failed = true;
  if (first === null) first = stdout;
  else if (stdout !== first) {
    console.log('the builds differ');
    failed = true;
  }
}
process.exit(failed ? 1 : 0);
