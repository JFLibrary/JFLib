// The microphone in the browser (lib/plat/web_capture.rs, web/audio.js) with the real host and the
// browser's fake device, never a real microphone: the user's yes (the app shows "Hört zu" and a
// level, through posted samples in a page with and without cross-origin isolation; the track ends
// when the app stops listening) and the user's no (State Denied, "Nicht erlaubt"). Playwright as in
// audio_web.mjs. Chromium's fake device beeps, Firefox's hums; a browser that runs no AudioContext
// headless is reported, not failed.
//   python build_rs.py app audiotest --target web
//   node apps/audiotest/tests/audio_capture_web.mjs [build] [--engines=chromium,firefox]
import assert from 'node:assert/strict';
import {createServer} from 'node:http';
import {readFile} from 'node:fs/promises';
import {resolve, extname, sep} from 'node:path';
import {loadPlaywright, chromiumOptions, launchWasm} from '../../../tools/tests/playwright.mjs';

const args=process.argv.slice(2), build=resolve(args.find(a=>!a.startsWith('--')) || 'build');
const engines=(args.find(a=>a.startsWith('--engines='))?.split('=')[1] ?? 'chromium').split(',');
const pw=loadPlaywright();
const dir=resolve(build,'web','audiotest');
let isolated=false;
const server=createServer(async (request,response)=>{
  try {
    const path=decodeURIComponent(new URL(request.url,'http://localhost').pathname).split('/').filter(Boolean);
    const file=resolve(dir,...(path.length ? path : ['index.html']));
    if(!file.startsWith(dir+sep)) throw new Error('outside');
    const type={'.js':'text/javascript','.css':'text/css','.html':'text/html','.wasm':'application/wasm','.json':'application/json'}[extname(file)] || 'application/octet-stream';
    const bytes=await readFile(file);
    const headers=isolated ? {'cross-origin-opener-policy':'same-origin','cross-origin-embedder-policy':'require-corp'} : {};
    response.writeHead(200,{'content-type':type,'cache-control':'no-store',...headers}).end(bytes);
  } catch(error) {response.writeHead(404).end(String(error));}
});
await new Promise(r=>server.listen(0,'127.0.0.1',r));
const base=`http://127.0.0.1:${server.address().port}/index.html?agent=1`; // (localhost is secure enough for a microphone)

let id=0;
const rpc=(page,method,params)=>page.evaluate(request=>window.jfguiAgent.request(request),{jsonrpc:'2.0',id:++id,method,params});
const widgets=async page=>(await rpc(page,'state/inspect',{domain:'ui',limit:300})).result;
// the status line changes the revision while the app listens: a conflict is tried again
async function click(page,label) {
  for(let attempt=0;;attempt++) {
    const ui=await widgets(page), w=ui.widgets.find(x=>x.label===label);
    assert.ok(w,`a widget "${label}"`);
    const r=await rpc(page,'actions/execute',{action:'ui.click',input:{id:w.id},expectedRevision:ui.revision});
    if(!r?.error) return;
    assert.ok(r.error.data?.code==='revision_conflict' && attempt<20,`click ${label}: ${JSON.stringify(r)}`);
  }
}
const status=async page=>(await widgets(page)).widgets.map(w=>w.label||'').find(l=>l.includes('Pegel:') || l==='Mikrofon aus') || '';
async function until(page,ok,what,ms=10000) {
  let s='';
  for(const end=Date.now()+ms;Date.now()<end;await new Promise(r=>setTimeout(r,60))) if(ok(s=await status(page))) return s;
  throw new Error(`timed out: ${what}; last "${s}"`);
}
const level=s=>Number(/Pegel: (\d+)/.exec(s)?.[1] ?? 0);

for(const engine of engines) {
  for(const mode of ['granted','granted, isolated','refused']) {
    isolated=mode.endsWith('isolated');
    const yes=mode!=='refused', tag=`${engine}/${mode}`;
    const launch=engine==='firefox'
      ? {firefoxUserPrefs:{'media.navigator.streams.fake':true,'media.navigator.permission.disabled':yes,'permissions.default.microphone':yes ? 0 : 2,'media.autoplay.default':0,'media.autoplay.block-webaudio':false}}
      : {args:['--use-fake-device-for-media-stream','--autoplay-policy=no-user-gesture-required',...(yes ? ['--use-fake-ui-for-media-stream'] : [])],...chromiumOptions()};
    const browser=await launchWasm(pw[engine],{headless:true,...launch});
    const page=await (await browser.newContext({locale:'de-DE',viewport:{width:900,height:820}})).newPage();
    const errors=[];
    page.on('pageerror',e=>errors.push(String(e)));
    try {
      await page.addInitScript(()=>{window.__ready=false;addEventListener('jfgui-ready',()=>{window.__ready=true;});});
      await page.goto(base);
      await page.waitForFunction(()=>window.__ready,null,{timeout:45000});
      assert.equal(await page.evaluate(()=>crossOriginIsolated),isolated);
      await click(page,'Zuhören');
      if(!yes) {
        const s=await until(page,s=>s.startsWith('Nicht erlaubt'),'the refusal');
        assert.equal(level(s),0);
        console.log(`PASS ${tag}: ${s}`);
        continue;
      }
      await until(page,s=>s.startsWith('Hört zu') || s.startsWith('Startet'),'the capture starts');
      const running=await page.waitForFunction(()=>window.jfguiAudio.context?.state==='running',null,{timeout:5000}).then(()=>true,()=>false);
      if(!running) {console.log(`SKIP ${tag}: the AudioContext does not run headless here`);continue;}
      const loud=await until(page,s=>s.startsWith('Hört zu') && level(s)>3,'a level');
      await page.evaluate(()=>{window.__track=[...window.jfguiAudio.mics.values()][0].stream.getAudioTracks()[0];});
      assert.equal(await page.evaluate(()=>window.__track.readyState),'live');
      await click(page,'Nicht mehr zuhören');
      await until(page,s=>s==='Mikrofon aus','the capture ends');
      await page.waitForFunction(()=>window.__track.readyState==='ended' && window.jfguiAudio.mics.size===0,null,{timeout:5000});
      console.log(`PASS ${tag}: ${loud}; then the track has ended`);
    } finally {
      await browser.close();
    }
    assert.deepEqual(errors,[],`${tag}: no page errors`);
  }
}
server.close();
