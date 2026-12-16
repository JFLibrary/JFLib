// game1's game pads in the browser, headless (wave 4): a fake navigator.getGamepads as tools/tests/web_pad.mjs has it (no
// real pad, no system input), the page's requestPointerLock blocked and counted (a pad plays without the lock), muted.
//
//   the start menu      the hint while a pad is there; the D-pad walks the focus (round), A on "Üben gegen Bots" plays
//                       with the pad: no start menu, no pause menu, the lock never asked, no pointer locked
//   playing             the left stick walks and RT fires (whatever the view shows: the agent's page draws no 3D view),
//                       Menu pauses ("Weiterspielen" has the focus), B plays on, Menu and the D-pad to "Raum verlassen",
//                       A leaves
//   the settings        A on "Einstellungen", RB to the page of the pad: the pad's name and its buttons; LB to the
//                       picture: a click on "Vollbild" (a gesture) puts the page into full screen, the browser's own
//                       leaving unchecks it, A on it (no gesture; Chromium only) is refused and leaves it unchecked; B back
//   no error of the page in all that
//
//   python build_rs.py app game1 --target web
//   node apps/game1/tests/pad_web.mjs [BUILD_DIR] [--engine=chromium,firefox]
//
// Playwright through tools/tests/playwright.mjs (PLAYWRIGHT_MODULE, PLAYWRIGHT_BROWSERS_PATH); exit code 1 when a check
// fails.  What a real pad does in a real browser (it appears after a press of one of its buttons) the user checks by hand.
import assert from 'node:assert/strict';
import {createServer} from 'node:http';
import {readFile} from 'node:fs/promises';
import {resolve, extname, sep} from 'node:path';
import {loadPlaywright, chromiumOptions, launchWasm} from '../../../tools/tests/playwright.mjs';

const args=process.argv.slice(2), build=resolve(args.find(a=>!a.startsWith('--')) || 'build');
const options=Object.fromEntries(args.filter(v=>v.startsWith('--')).map(v=>v.slice(2).split('=')));
const engines=(options.engine || 'chromium,firefox').split(',');
process.env.PLAYWRIGHT_BROWSERS_PATH ||= resolve('build/browser-engines');
const dir=resolve(build,'web','game1');
const server=createServer(async (request,response)=>{
  try {
    const path=decodeURIComponent(new URL(request.url,'http://localhost').pathname).split('/').filter(Boolean);
    if(path.join('/')==='favicon.ico') {response.writeHead(204).end();return;}
    const file=resolve(dir,...(path.length ? path : ['index.html']));
    if(!file.startsWith(dir+sep)) throw new Error('outside');
    const type={'.js':'text/javascript','.css':'text/css','.html':'text/html','.wasm':'application/wasm','.json':'application/json'}[extname(file)] || 'application/octet-stream';
    response.writeHead(200,{'content-type':type,'cache-control':'no-store'}).end(await readFile(file));
  } catch(error) {response.writeHead(404).end(String(error));}
});
await new Promise(r=>server.listen(0,'127.0.0.1',r));
const base=`http://127.0.0.1:${server.address().port}/index.html?agent=1`;

let id=0;
const wait=ms=>new Promise(r=>setTimeout(r,ms));
async function inspect(page) {
  const r=await page.evaluate(request=>window.jfguiAgent.request(request),{jsonrpc:'2.0',id:++id,method:'state/inspect',params:{domain:'ui',limit:300}});
  assert.ok(r && !r.error,JSON.stringify(r));
  return r.result;
}
async function until(page,ok,what,ms=10000) {
  let last;
  for(const end=Date.now()+ms;Date.now()<end;) {
    last=await inspect(page);
    if(ok(last.widgets.map(w=>w.label||''),last)) return last;
    await wait(80);
  }
  throw new Error(`timed out: ${what}; focus ${last?.focus}, last ${JSON.stringify(last?.widgets.map(w=>w.label).filter(Boolean))}`);
}
const has=s=>labels=>labels.includes(s);
const lacks=s=>labels=>!labels.includes(s);
const focusOn=n=>(_,r)=>r.focus===n;
// the fake (as tools/tests/web_pad.mjs): window.__padSet(index, state|null); the lock blocked and counted
function fake() {
  const pads=[];
  window.__padSet=(i,state)=>{
    const came=state && !pads[i];
    pads[i]=state ? {index:i,connected:true,timestamp:performance.now(),mapping:'standard',...state} : null;
    if(came || !state) window.dispatchEvent(new Event(state ? 'gamepadconnected' : 'gamepaddisconnected'));
  };
  Object.defineProperty(Navigator.prototype,'getGamepads',{value:function() {return pads.slice();},configurable:true});
  window.__lockAsked=0;
  Element.prototype.requestPointerLock=function() {window.__lockAsked++;return Promise.reject(new DOMException('blocked by the test','NotAllowedError'));};
}
// the menu's ids (apps/game1/src/app.rs)
const ID={practice:122,settings:123,quit:124,cont:125,leave:126,full:214};
const pad=({held=[],axes=[0,0,0,0]}={})=>({id:'Xbox 360 Controller (XInput STANDARD GAMEPAD)',mapping:'standard',
  buttons:Array.from({length:17},(_,i)=>({value:held.includes(i)?1:0,pressed:held.includes(i)})),axes});
const A=0,B=1,LB=4,RB=5,RT=7,START=9,UP=12,DOWN=13;

let failures=0;
for(const engine of engines) {
  const type=loadPlaywright()[engine];
  const own=engine==='chromium' ? chromiumOptions() : {};
  const browser=await launchWasm(type,{headless:true,...own,
    ...(engine==='chromium' ? {args:[...(own.args??[]),'--mute-audio']} : {firefoxUserPrefs:{'media.volume_scale':'0.0'}})});
  try {
    const page=await browser.newPage({viewport:{width:1000,height:700}});
    const errors=[];
    page.on('pageerror',e=>errors.push(e.message));
    await page.addInitScript(fake);
    await page.goto(base);
    await page.waitForFunction(()=>window.jfguiAgent,null,{timeout:60000});
    await until(page,has('Üben gegen Bots'),'the start menu',60000);
    const set=state=>page.evaluate(state=>window.__padSet(0,state),state);
    // a press of a button: held for a few of the page's frames, then let go
    const press=async b=>{await set(pad({held:[b]}));await wait(150);await set(pad());await wait(150);};
    await set(pad());
    await until(page,has('Gamepad: Steuerkreuz wählt, A bestätigt.'),'the start menu sees the pad');
    await until(page,focusOn(ID.practice),'the practice has the focus');
    await press(DOWN);
    await until(page,focusOn(ID.settings),'down: the settings');
    await press(UP);
    await until(page,focusOn(ID.practice),'up: the practice again');
    // A: the practice, played with the pad
    await press(A);
    await until(page,lacks('Üben gegen Bots'),'A: into the practice');
    await wait(1500);
    let r=await inspect(page);
    assert.ok(!r.widgets.some(w=>w.label==='Weiterspielen'),'playing with the pad: no pause menu');
    await set(pad({axes:[0,-1,0,0]}));
    await wait(500);
    await set(pad({held:[RT]}));
    await wait(300);
    await set(pad());
    await wait(200);
    r=await inspect(page);
    assert.ok(!r.widgets.some(w=>w.label==='Weiterspielen'),'still playing after walking and firing');
    const lock=await page.evaluate(()=>({asked:window.__lockAsked,locked:document.pointerLockElement!==null}));
    assert.deepEqual(lock,{asked:0,locked:false},'the lock never asked for, nothing locked');
    // Menu pauses, B plays on
    await press(START);
    await until(page,has('Weiterspielen'),'Menu: the pause');
    await until(page,focusOn(ID.cont),'"Weiterspielen" has the focus');
    await press(B);
    await until(page,lacks('Weiterspielen'),'B: playing again');
    // Menu, down twice, A: the room left
    await press(START);
    await until(page,has('Weiterspielen'),'Menu: the pause again');
    await press(DOWN);
    await press(DOWN);
    await until(page,focusOn(ID.leave),'down twice: "Raum verlassen"');
    await press(A);
    await until(page,has('Üben gegen Bots'),'A: back to the start menu');
    // the settings: the page of the pad by RB
    await until(page,focusOn(ID.practice),'the start menu gives the practice the focus');
    await press(DOWN);
    await until(page,focusOn(ID.settings),'down: the settings');
    await press(A);
    await until(page,has('Zurück'),'A: the settings');
    for(let k=0;k<4;k++) await press(RB);
    await until(page,has('Gamepad: Xbox 360 Controller (XInput STANDARD GAMEPAD)'),'RB: the page of the pad names it');
    await until(page,has('Springen: A'),'... and its buttons');
    // the full screen in the browser: a click on "Vollbild" (a gesture) asks the page's Fullscreen API, the browser's own
    // leaving unchecks it; A on it is no gesture: the browser refuses and it stays unchecked
    await press(LB);
    await press(LB);
    await until(page,has('Vollbild'),'LB twice: the picture');
    const full=async()=>(await inspect(page)).widgets.find(w=>w.id===ID.full)?.value;
    const w=(await inspect(page)).widgets.find(x=>x.id===ID.full);
    const box=await page.locator('canvas').first().boundingBox(), dpr=await page.evaluate(()=>devicePixelRatio);
    await page.mouse.click(box.x+(w.rect[0]+w.rect[2]/2)/dpr,box.y+(w.rect[1]+w.rect[3]/2)/dpr);
    await page.waitForFunction(()=>document.fullscreenElement!==null,null,{timeout:5000});
    for(const end=Date.now()+5000;Date.now()<end && await full()!==1;) await wait(80);
    assert.equal(await full(),1,'"Vollbild" checked with the page in full screen');
    await page.evaluate(()=>document.exitFullscreen());
    for(const end=Date.now()+5000;Date.now()<end && await full()!==0;) await wait(80);
    assert.equal(await full(),0,'the browser left full screen: "Vollbild" unchecked');
    // A on it is no gesture (Chromium only: every evaluate of Playwright is one, so the page is asked through the DevTools
    // protocol without one, after the last gesture expired, as apps/desktest/tests/fullscreen_web.mjs does; Playwright's
    // Firefox grants full screen without a gesture)
    let refused='(Chromium only)';
    if(engine==='chromium') {
      const cdp=await page.context().newCDPSession(page);
      const quiet=async expression=>{
        const r=await cdp.send('Runtime.evaluate',{expression,awaitPromise:true,returnByValue:true,userGesture:false});
        assert.ok(!r.exceptionDetails,`evaluate: ${JSON.stringify(r)}`);
        return r.result.value;
      };
      const qset=state=>quiet(`window.__padSet(0,${JSON.stringify(state)})`);
      const qpress=async b=>{await qset(pad({held:[b]}));await wait(150);await qset(pad());await wait(150);};
      const qinspect=async()=>(await quiet(`window.jfguiAgent.request(${JSON.stringify({jsonrpc:'2.0',id:++id,method:'state/inspect',params:{domain:'ui',limit:300}})})`)).result;
      await wait(6000);
      for(let k=0;k<8 && (await qinspect()).focus!==ID.full;k++) await qpress(DOWN);
      assert.equal((await qinspect()).focus,ID.full,'the D-pad to "Vollbild"');
      await qpress(A);
      await wait(800);
      assert.equal(await quiet('!!document.fullscreenElement'),false,'A is no gesture: the browser refuses');
      for(const end=Date.now()+5000;Date.now()<end && (await qinspect()).widgets.find(w=>w.id===ID.full)?.value!==0;) await wait(80);
      assert.equal((await qinspect()).widgets.find(w=>w.id===ID.full)?.value,0,'A: "Vollbild" unchecked again');
      refused='refused';
    }
    await press(B);
    await until(page,lacks('Zurück'),'B: back');
    assert.equal(await page.evaluate(()=>window.__lockAsked),0,'the lock never asked for');
    assert.deepEqual(errors,[],'errors of the page');
    console.log(`[${engine}] ok (${await browser.version()}; the pad's A on "Vollbild": ${refused})`);
  } catch(error) {
    failures++;
    console.log(`[${engine}] FAIL ${error.message}`);
  } finally {
    await browser.close();
  }
}
server.close();
process.exit(failures ? 1 : 0);
