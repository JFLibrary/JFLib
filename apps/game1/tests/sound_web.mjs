// game1's window in headless Chromium and its sound (nothing can be heard: the browser is muted, the
// page's signal is measured with an AnalyserNode on the stream's worklet node before it leaves the page):
//
//   before the first press   no audio context: the start menu is silent by itself
//   the first click          a running context and a signal (the menu's click)
//   the practice             a signal (steps, shots, impacts of the bots), still there after a context that was
//                            suspended (as before a gesture) is resumed by the next click
//   the volume at 0          the signal is exactly zero while the practice goes on
//
// The page is asked for its widgets through the agent bridge (?agent=1); with it the view draws nothing (the pictures of
// --save show the menus and the HUD over an empty view).
//
//   python build_rs.py app game1 --target web
//   node apps/game1/tests/sound_web.mjs [BUILD_DIR] [--save=DIR]
//
// Playwright through tools/tests/playwright.mjs (PLAYWRIGHT_MODULE); Chromium only (its headless mode never reaches the
// speakers: --mute-audio); exit code 1 when a check fails.
import assert from 'node:assert/strict';
import {createServer} from 'node:http';
import {readFile} from 'node:fs/promises';
import {resolve, extname, sep} from 'node:path';
import {loadPlaywright, chromiumOptions} from '../../../tools/tests/playwright.mjs';

const args=process.argv.slice(2), build=resolve(args.find(a=>!a.startsWith('--')) || 'build');
const save=args.find(a=>a.startsWith('--save='))?.slice(7);
const dir=resolve(build,'web','game1');
const server=createServer(async (request,response)=>{
  try {
    const path=decodeURIComponent(new URL(request.url,'http://localhost').pathname).split('/').filter(Boolean);
    if(path.join('/')==='favicon.ico') {response.writeHead(204).end();return;}
    const file=resolve(dir,...(path.length ? path : ['index.html']));
    if(!file.startsWith(dir+sep)) throw new Error('outside');
    const type={'.js':'text/javascript','.css':'text/css','.html':'text/html','.wasm':'application/wasm','.json':'application/json'}[extname(file)] || 'application/octet-stream';
    response.writeHead(200,{'content-type':type,'cache-control':'no-store','cross-origin-opener-policy':'same-origin','cross-origin-embedder-policy':'require-corp'}).end(await readFile(file));
  } catch(error) {response.writeHead(404).end(String(error));}
});
await new Promise(r=>server.listen(0,'127.0.0.1',r));
const base=`http://127.0.0.1:${server.address().port}/index.html?agent=1`;

let id=0;
const wait=ms=>new Promise(r=>setTimeout(r,ms));
async function widgets(page) {
  const r=await page.evaluate(request=>window.jfguiAgent.request(request),{jsonrpc:'2.0',id:++id,method:'state/inspect',params:{domain:'ui',limit:300}});
  assert.ok(r && !r.error,JSON.stringify(r));
  return r.result.widgets;
}
async function find(page,ok,what,ms=10000) {
  for(const end=Date.now()+ms;Date.now()<end;) {
    const w=(await widgets(page)).find(ok);
    if(w) return w;
    await wait(100);
  }
  throw new Error(`no ${what}: ${JSON.stringify((await widgets(page)).map(w=>w.label).filter(Boolean))}`);
}
// a real press of the pointer on the widget with this label (a user gesture)
async function press(page,w) {
  const [x,y,ww,hh]=w.rect;
  // (the window's canvas below the page's own bar)
  const at=await page.evaluate(()=>{const r=document.querySelector('canvas').getBoundingClientRect();return [r.left,r.top];});
  await page.mouse.click(at[0]+x+ww/2,at[1]+y+hh/2);
}
async function pressLabel(page,label) {
  await press(page,await find(page,w=>w.label===label,label));
  await wait(400);
}
// the loudest sample of every stream of the page during ms
async function peak(page,ms) {
  return page.evaluate(async ms=>{
    const {context:ctx,nodes}=window.jfguiAudio ?? {}; // (made with the first stream)
    if(!ctx) return {state:'none',peak:0};
    const a=ctx.createAnalyser();a.fftSize=8192;
    const mute=ctx.createGain();mute.gain.value=0;a.connect(mute).connect(ctx.destination);
    const tapped=new Set(),x=new Float32Array(a.fftSize);
    let top=0;
    for(const end=performance.now()+ms;performance.now()<end;) {
      for(const n of nodes.values())if(!tapped.has(n)){n.connect(a);tapped.add(n);}
      await new Promise(r=>setTimeout(r,40));
      a.getFloatTimeDomainData(x);
      for(const v of x)top=Math.max(top,Math.abs(v));
    }
    for(const n of tapped)try{n.disconnect(a);}catch{}
    a.disconnect();
    return {state:ctx.state,peak:top,mode:window.jfguiAudio.mode,nodes:nodes.size};
  },ms);
}

const pw=loadPlaywright(), own=chromiumOptions();
const browser=await pw.chromium.launch({headless:true,...own,args:[...(own.args??[]),'--mute-audio']});
let failures=0;
const check=(ok,what)=>{console.log(`${ok?'ok  ':'FAIL'} ${what}`);if(!ok)failures++;};
try {
  const page=await browser.newPage({viewport:{width:1000,height:700}});
  // known (reported 2026-12-03, web/loader.js): a press while the pointer is locked throws in setPointerCapture
  page.on('pageerror',e=>{const known=/setPointerCapture/.test(e.message);console.log(`${known?'known':'FAIL'} page error: ${e.message}`);if(!known)failures++;});
  await page.goto(base);
  await page.waitForFunction(()=>window.jfguiAgent,null,{timeout:60000});
  await find(page,w=>w.label==='Üben gegen Bots','start menu',60000);
  await wait(500);
  const before=await peak(page,300);
  check(before.state==='none',`before the first press: context ${before.state}`);
  // the first press: the menu's click (listened to while it sounds)
  await press(page,await find(page,w=>w.label==='Einstellungen','settings'));
  await page.waitForFunction(()=>window.jfguiAudio?.context,null,{timeout:5000});
  const first=await peak(page,600);
  check(first.state==='running' && first.nodes===1,`the first click: context ${first.state}, ${first.nodes} stream, ${first.mode}`);
  await pressLabel(page,'Zurück');
  await pressLabel(page,'Üben gegen Bots');
  const play=await peak(page,5000);
  check(play.state==='running' && play.peak>0.01 && play.peak<=0.96,`the practice: context ${play.state}, the loudest sample ${play.peak.toFixed(3)}`);
  if(save) await page.screenshot({path:`${save}/browser_spiel.png`});
  // as before a gesture: suspended, sounds go on being asked for; the next press brings the sound back
  await page.evaluate(()=>window.jfguiAudio.context.suspend());
  await wait(2500);
  const asleep=await page.evaluate(()=>window.jfguiAudio.context.state);
  await page.mouse.click(500,350);
  const again=await peak(page,4000);
  if(save) {await page.mouse.down();await wait(600);await page.mouse.up();await wait(100);await page.screenshot({path:`${save}/browser_gehalten.png`});}
  check(asleep==='suspended' && again.state==='running' && again.peak>0.01 && again.peak<=0.96,`suspended (${asleep}), then a press: context ${again.state}, the loudest sample ${again.peak.toFixed(3)}`);
  // the volume at 0: Esc (the pause), settings, the sound page, Home on the first slider
  await page.keyboard.press('Escape');
  await page.evaluate(()=>document.exitPointerLock?.());
  await wait(500);
  await pressLabel(page,'Einstellungen');
  await pressLabel(page,'Ton');
  await press(page,await find(page,w=>w.id===220,'the volume'));
  await page.keyboard.press('Home');
  await find(page,w=>w.label==='Gesamt: stumm','muted');
  await wait(300);
  const muted=await peak(page,3000);
  check(muted.peak===0,`the volume at 0: the loudest sample ${muted.peak}`);
  console.log(`browser ${await browser.version()}`);
} finally {await browser.close();server.close();}
console.log(failures ? `sound_web: ${failures} failed` : 'sound_web: passed');
process.exit(failures ? 1 : 0);
