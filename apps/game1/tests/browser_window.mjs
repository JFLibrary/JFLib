// game1 in real browser windows against game1-server --web, mixed with a desktop client in a real window (G7h part 2,
// wave 3; docs/GAME1.md "Messwerte"): NOT part of the suite (real windows for minutes; run it by hand, once per variant).
//
//   python build_rs.py app game1-server --release
//   python build_rs.py app game1 --release                  (the desktop client: --script with `gpu on fast`)
//   python build_rs.py app game1 --target web --release
//   node apps/game1/tests/browser_window.mjs [BUILD_DIR] [--secs=150] [--browsers=chrome,firefox] [--desktop=1]
//        [--phases=team:1,ffa:0] [--bots=16] [--at=X,Y] [--desktop-at=X,Y] [--lock=never|idle] [--shots=DIR]
//
// The server runs on 127.0.0.1 with --log and --bots (rooms full: a player takes a bot's place).  Each phase is a room:
// the first browser makes it with the phase's mode and map (the start menu through the page's agent interface,
// ?agent=1, with ?gpu=1: a page with ?agent=1 alone stays on the CPU path and draws no 3D view, docs/GPU.md), the
// other browser and the desktop client join it by its code (the first client's `game1 stats:` line names it).  The
// desktop client is the window of `game1 --agent --stats --mute` in its own loop (not a script: a script's real window
// draws only a few frames a second), driven by its agent endpoint (tools/jfgui-agent.py), with settings of its own
// (APPDATA and LOCALAPPDATA in the run's folder: the person's are never read or written) and its place from its
// windows.ini there (jfgui_STATE=1; --desktop-at, 960 x 540).  Every client runs with --stats (src/stats.rs): a line
// every 10 s.  The pages measure their own requestAnimationFrame intervals and the pointer lock; every 10 s the log
// names the window with the focus, the time since the last real input and the system's CPU load (other programs share
// the computer).  --shots=DIR: a picture of each page per phase.
//
// The pointer lock of a real window is the system's: the browser grants it only to the window with the focus, and then
// the real mouse is the game's until Esc.  So the pages cannot lock by themselves here (an init script turns
// requestPointerLock into nothing; Firefox starts without --foreground), the desktop window opens without activation.
// By default no page ever locks (--lock=never: on 2026-12-04 two trial runs with a lock held the person's mouse for
// 22 and 34 s).  With --lock=idle, only when nobody touched mouse or keyboard for two minutes (the system's last input)
// a page is brought to the front, asks once a phase and plays for at most 20 s with Playwright's own input (the automation protocol, not the
// system's): W held, A and D now and then, the mouse looks, the left button shoots, 1 to 4 switch, Space jumps; any
// real input lets go at once.  Without the lock a client stands in the pause menu while the round goes on around it
// (the view draws, the snapshots come).  A click of the person into the desktop window gives it
// the focus, and its lock (asked when it joined) takes the real mouse: then it is a hand test.
//
// Sound: Chrome with --mute-audio, Firefox with media.volume_scale 0.0, the desktop client with --mute.  No window
// opens under the real mouse pointer (it waits up to a minute).  --at: the top left corner of the browsers' row
// (default 1920,74: a second screen to the right of the primary one here), --desktop-at the desktop client's (default
// 2413,-966: a third screen above).  Chrome is the installed one (channel chrome), Firefox the installed one over
// WebDriver BiDi (channel moz-firefox, -no-remote: never the user's running Firefox).  Playwright through
// tools/tests/playwright.mjs (PLAYWRIGHT_MODULE).  Windows only for the desktop client and the checks of the pointer
// and the focus (elsewhere: --desktop=0, --lock=never).
import {spawn} from 'node:child_process';
import {cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {join, resolve} from 'node:path';
import {createInterface} from 'node:readline';
import {fileURLToPath} from 'node:url';
import {loadPlaywright} from '../../../tools/tests/playwright.mjs';

const build=resolve(process.argv[2]&&!process.argv[2].startsWith('--') ? process.argv[2] : 'build/release');
const options=Object.fromEntries(process.argv.slice(2).filter(v=>v.startsWith('--')).map(v=>{const [k,x]=v.slice(2).split('=');return [k,x??'1'];}));
const secs=Number(options.secs || 150);
const browsers=(options.browsers ?? 'chrome,firefox').split(',').filter(Boolean);
const desktop=options.desktop!=='0';
const phases=(options.phases || 'team:1,ffa:0').split(',').map(p=>{const [mode,map]=p.split(':');return {mode,map:Number(map||0)};});
const bots=Number(options.bots ?? 16);
const [atX,atY]=(options.at || '1920,74').split(',').map(Number);
const [deskX,deskY]=(options['desktop-at'] || '2413,-966').split(',').map(Number);
const repo=fileURLToPath(new URL('../../..',import.meta.url));
const lockPolicy=options.lock || 'never';
const shots=options.shots ? resolve(options.shots) : null;
const win=process.platform==='win32';
const server=join(build, win ? 'win/game1-server.exe' : process.platform==='darwin' ? 'mac/game1-server' : 'linux/game1-server');
const client=join(build, win ? 'win/game1.exe' : process.platform==='darwin' ? 'mac/game1' : 'linux/game1');
const web=join(build,'web','game1');
for(const [f,how] of [[server,'app game1-server'],[join(web,'loader.js'),'app game1 --target web'],...(desktop?[[client,'app game1']]:[])])
  if(!existsSync(f)) throw new Error(`no ${f}: python build_rs.py ${how} --release`);
const playwright=loadPlaywright();
const sleep=ms=>new Promise(r=>setTimeout(r,ms));
const log=s=>console.log(`${new Date().toISOString().slice(11,19)} ${s}`);

// the system (Windows): the foreground window's process and its command line, the time since the last input, the
// pointer; one PowerShell for the whole run
class System {
  constructor(folder) {
    this.p=null;
    if(!win) return;
    const ps=`Add-Type @"
using System; using System.Runtime.InteropServices;
public static class W {
  [DllImport("user32.dll")] static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  [StructLayout(LayoutKind.Sequential)] struct LII { public uint cbSize; public uint dwTime; }
  [DllImport("user32.dll")] static extern bool GetLastInputInfo(ref LII p);
  [StructLayout(LayoutKind.Sequential)] struct PT { public int X; public int Y; }
  [DllImport("user32.dll")] static extern bool GetCursorPos(out PT p);
  public static string Probe() {
    uint pid; GetWindowThreadProcessId(GetForegroundWindow(), out pid);
    var l=new LII(); l.cbSize=8; GetLastInputInfo(ref l); PT p; GetCursorPos(out p);
    return pid+" "+unchecked((uint)Environment.TickCount-l.dwTime)+" "+p.X+" "+p.Y;
  }
}
"@
while(($l=[Console]::In.ReadLine()) -ne $null) {
  $r=[W]::Probe(); $fg=$r.Split(' ')[0]
  $c=(Get-CimInstance Win32_Process -Filter "ProcessId=$fg" -ErrorAction SilentlyContinue).CommandLine
  $load=[int]((Get-CimInstance Win32_Processor | Measure-Object -Property LoadPercentage -Average).Average)
  [Console]::Out.WriteLine($r+" "+$load+" "+[Convert]::ToBase64String([Text.Encoding]::UTF8.GetBytes([string]$c)))
  [Console]::Out.Flush()
}`;
    const file=join(folder,'probe.ps1');
    writeFileSync(file,ps.replace(/\n/g,'\r\n'));
    this.p=spawn('powershell',['-NoProfile','-NonInteractive','-ExecutionPolicy','Bypass','-File',file],{stdio:['pipe','pipe','ignore']});
    this.lines=createInterface({input:this.p.stdout});
    this.waiting=[];
    this.lines.on('line',l=>{const w=this.waiting.shift();if(w)w(l);});
  }
  async probe() {
    if(!this.p) return null;
    const l=await Promise.race([new Promise(r=>{this.waiting.push(r);this.p.stdin.write('p\r\n');}),sleep(15000).then(()=>null)]);
    const m=/^(\d+) (\d+) (-?\d+) (-?\d+) (\d+) (\S*)$/.exec(l||'');
    if(!m) return null;
    return {fg:Number(m[1]),idle:Number(m[2]),cursor:[Number(m[3]),Number(m[4])],load:Number(m[5]),cmd:Buffer.from(m[6],'base64').toString('utf8')};
  }
  close() {if(this.p){this.p.stdin.end();this.p.kill();}}
}

// no window opens under the real mouse pointer: wait up to a minute until it is outside the rectangle
async function away([x0,y0,x1,y1],what) {
  for(let i=0;i<30;i++) {
    const s=await sys.probe();
    const p=s?.cursor;
    if(!p || p[0]<x0-40 || p[0]>x1+40 || p[1]<y0-40 || p[1]>y1+40) return true;
    if(i===0) log(`the pointer is at ${p} where ${what} would open: waiting`);
    await sleep(2000);
  }
  log(`the pointer stayed where ${what} would open: not opened`);
  return false;
}

// the page's copy: the loader passes --stats (the agent interface comes with ?agent=1)
const dir=mkdtempSync(join(tmpdir(),'game1-window-'));
cpSync(web,dir,{recursive:true});
const loader=join(dir,'loader.js');
const src=readFileSync(loader,'utf8');
const patched=src.replace('const args=[];','const args=["--stats"];');
if(patched===src) throw new Error('the loader has no "const args=[];" any more');
writeFileSync(loader,patched);
const sys=new System(dir);

// the server
const total=phases.length*(secs+60)+120;
const srv=spawn(server,['--port','0','--log','--web',dir,'--bots',String(bots),'--secs',String(total)],{stdio:['ignore','pipe','pipe']});
let serverOut='';
const base=await new Promise((done,fail)=>{
  const timer=setTimeout(()=>fail(new Error(`the server did not start: ${serverOut}`)),20000);
  srv.stdout.on('data',d=>{
    serverOut+=d;
    const m=/die Seite auf (http:\/\/[^\s/]+\/)/.exec(serverOut);
    if(m) {clearTimeout(timer);done(m[1]);}
  });
  srv.stderr.on('data',d=>serverOut+=d);
  srv.on('exit',code=>fail(new Error(`the server ended (${code}): ${serverOut}`)));
});
const port=Number(new URL(base).port);
log(`server ${base}`);

// what a page measures by itself: requestAnimationFrame intervals, visibility, the pointer lock
const instrument=()=>{
  const s=window.__g7h3={raf:[],hidden:0,lock:[],blocked:0,allow:false};
  // (the lock only when the script allows it: see the header)
  const ask=Element.prototype.requestPointerLock;
  Element.prototype.requestPointerLock=function(...a) {if(s.allow) return ask.apply(this,a);s.blocked++;return Promise.resolve();};
  let last=0;
  const f=t=>{if(last)s.raf.push(t-last);last=t;if(s.raf.length>100000)s.raf.splice(0,50000);requestAnimationFrame(f);};
  requestAnimationFrame(f);
  document.addEventListener('visibilitychange',()=>{if(document.hidden)s.hidden++;});
  document.addEventListener('pointerlockchange',()=>s.lock.push([Math.round(performance.now()),document.pointerLockElement?'locked':'off']));
  document.addEventListener('pointerlockerror',()=>s.lock.push([Math.round(performance.now()),'error']));
};
const pct=(v,q)=>v.length?v[Math.min(v.length-1,Math.floor(v.length*q))]:0;
async function rafStats(page) {
  const raf=await page.evaluate(()=>{const s=window.__g7h3;const r=s.raf;s.raf=[];return {r,hidden:s.hidden,blocked:s.blocked,lock:s.lock.splice(0)};});
  const v=raf.r.slice().sort((a,b)=>a-b);
  const sum=v.reduce((a,b)=>a+b,0);
  return {n:v.length,fps:v.length/Math.max(sum/1000,1e-3),p50:pct(v,0.5),p95:pct(v,0.95),p99:pct(v,0.99),max:v[v.length-1]||0,over33:v.filter(x=>x>33.4).length,hidden:raf.hidden,blocked:raf.blocked,lock:raf.lock};
}

// the page's agent interface (web/loader.js, docs/AGENT_WEB.md)
let rid=0;
const rpc=async(page,method,params={})=>{
  const r=await page.evaluate(q=>window.jfguiAgent.request(q),{jsonrpc:'2.0',id:++rid,method,params});
  if(!r || r.error) throw new Error(`${method}: ${JSON.stringify(r)}`);
  return r.result;
};
const state=page=>rpc(page,'state/inspect',{domain:'ui',limit:200});
const act=async(page,name,input)=>rpc(page,'actions/execute',{action:name,input,expectedRevision:(await state(page)).revision});
const VK_UP=0x26, VK_DOWN=0x28;
const labels=async page=>((await state(page)).widgets||[]).map(w=>w.label||'').filter(Boolean);

class Client {
  constructor(name) {this.name=name;this.stats=[];this.code=null;this.errors=[];this.raf=[];this.locks=0;this.presses=0;}
  line(t) {
    if(!t.startsWith('game1 stats:')) return;
    this.stats.push(t);
    log(`[${this.name}] ${t}`);
    const m=/ room ([A-Z0-9]{6}) /.exec(t);
    if(m) this.code=m[1];
  }
}

async function openBrowser(kind,k) {
  const c=new Client(kind);
  const [w,h]=[960,1000];
  const [x,y]=[atX+k*w,atY];
  if(!await away([x,y,x+w,y+h],kind)) throw new Error(`${kind}: the pointer stayed over its place`);
  let context;
  if(kind==='chrome') {
    const browser=await playwright.chromium.launch({channel:'chrome',headless:false,args:['--mute-audio',`--window-position=${x},${y}`,`--window-size=${w},${h}`]});
    context=await browser.newContext({viewport:null});
    c.browser=browser;
    c.version=`Chrome ${browser.version()}`;
    c.marker='playwright_chromiumdev_profile';
  } else {
    // (a profile of its own whose window store puts the window where it should be from the start)
    const profile=join(dir,`firefox-${k}`);
    mkdirSync(profile,{recursive:true});
    writeFileSync(join(profile,'xulstore.json'),JSON.stringify({'chrome://browser/content/browser.xhtml':{'main-window':{screenX:String(x),screenY:String(y),width:String(w),height:String(h),sizemode:'normal'}}}));
    context=await playwright.firefox.launchPersistentContext(profile,{channel:'moz-firefox',headless:false,viewport:null,args:['-no-remote'],ignoreDefaultArgs:['--foreground'],firefoxUserPrefs:{'media.volume_scale':'0.0'}});
    c.browser=context;
    c.version=`Firefox ${context.browser()?.version() || ''}`;
    c.marker=profile;
  }
  const page=context.pages()[0] || await context.newPage();
  await page.addInitScript(instrument);
  page.on('console',m=>{const t=m.text().trimEnd();if(t.startsWith('game1 stats:'))c.line(t);else if(m.type()==='error'){c.errors.push(t);log(`[${kind}] console error: ${t}`);}});
  page.on('pageerror',e=>{c.errors.push(e.message);log(`[${kind}] page error: ${e.message}`);});
  await page.goto(`${base}?agent=1&gpu=1`);
  // the app is up when its agent answers and the start menu is there
  const end=Date.now()+60000;
  for(;;) {
    try {if((await labels(page)).includes('Raum erstellen'))break;} catch {}
    if(Date.now()>end) throw new Error(`${kind}: the start menu did not come`);
    await sleep(250);
  }
  c.page=page;
  c.info=await page.evaluate(async()=>{
    let gpu='none';
    try {const a=navigator.gpu&&await navigator.gpu.requestAdapter();if(a)gpu=JSON.stringify({vendor:a.info?.vendor,architecture:a.info?.architecture});} catch(e) {gpu='error '+e.message;}
    return {isolated:self.crossOriginIsolated,gpu,dpr:devicePixelRatio,inner:[innerWidth,innerHeight]};
  });
  log(`[${kind}] ${c.version}: ${JSON.stringify(c.info)}`);
  return c;
}

// the start menu: a name of its own once, mode and map for a new room (the comboboxes by the keyboard), then create or
// join; true when the start menu went
async function enter(c,phase,code) {
  const {page}=c;
  if(!c.named) {await act(page,'ui.focus',{id:110});await act(page,'ui.key',{key:0x23});await act(page,'ui.type',{text:` ${c.name}`});c.named=true;}
  if(code) {
    await act(page,'ui.focus',{id:112});
    await act(page,'ui.key',{key:0x41,modifiers:2});
    await act(page,'ui.type',{text:code});
    await act(page,'ui.click',{id:121});
  } else {
    await act(page,'ui.focus',{id:113});
    for(let i=0;i<3;i++) await act(page,'ui.key',{key:VK_UP});
    for(let i=0;i<phase.map;i++) await act(page,'ui.key',{key:VK_DOWN});
    await act(page,'ui.focus',{id:114});
    await act(page,'ui.key',{key:VK_UP});
    if(phase.mode==='team') await act(page,'ui.key',{key:VK_DOWN});
    await act(page,'ui.click',{id:120});
  }
  const end=Date.now()+8000;
  let l=[];
  while(Date.now()<end) {
    l=await labels(page);
    if(!l.includes('Raum erstellen')) return true;
    await sleep(250);
  }
  log(`[${c.name}] still in the start menu: ${JSON.stringify(l.filter(s=>s.length>20))}`);
  return false;
}

// the lock (see the header): only when the window has the focus by itself and nobody touched the computer for 20 s
let lockBusy=false;
async function mayLock(c) {
  if(lockPolicy==='never' || c.lockAsked || lockBusy) return false;
  const s=await sys.probe();
  if(!s || s.idle<120000) return false;
  lockBusy=true;
  c.lockAsked=true;
  try {
    log(`[${c.name}] no input for ${(s.idle/1000).toFixed(0)} s: to the front, the lock`);
    await c.page.bringToFront().catch(()=>{});
    await sleep(500);
    const t=await sys.probe();
    if(!t || !t.cmd.includes(c.marker) || t.idle<120000) {log(`[${c.name}] its window did not get the focus${t && t.idle<120000 ? ' (input)' : ''}: no lock`);return false;}
    await c.page.evaluate(()=>{window.__g7h3.allow=true;});
    await act(c.page,'ui.click',{id:125}).catch(()=>{});
    const vp=await c.page.evaluate(()=>[innerWidth,innerHeight]);
    await c.page.mouse.click(Math.round(vp[0]*0.5),Math.round(vp[1]*0.9));
    await sleep(400);
    const on=await c.page.evaluate(()=>!!document.pointerLockElement);
    if(on) {c.locks++;c.lockedAt=Date.now();}
    else await c.page.evaluate(()=>{window.__g7h3.allow=false;});
    log(`[${c.name}] lock: ${on?'granted':'not granted'}`);
    return on;
  } finally {if(!c.lockedAt || Date.now()-c.lockedAt>1000) lockBusy=false;}
}

// play: while the lock is held, W, the mouse, shots, switches, jumps; let go after 20 s or at any real input
async function play(c,until,seed) {
  const {page}=c;
  let r=seed>>>0||1;
  const rnd=()=>{r^=r<<13;r>>>=0;r^=r>>>17;r^=r<<5;r>>>=0;return r/4294967296;};
  const vp=await page.evaluate(()=>[innerWidth,innerHeight]);
  let x=vp[0]/2, dir=1, locked=false, nextProbe=0, strafe=null;
  c.lockAsked=false;
  while(Date.now()<until) {
    if(Date.now()>=nextProbe) {
      nextProbe=Date.now()+2000;
      if(locked) {
        const s=await sys.probe();
        if(!await page.evaluate(()=>!!document.pointerLockElement) || (s && s.idle<1500) || Date.now()-c.lockedAt>20000) {
          if(strafe) {await page.keyboard.up(strafe);strafe=null;}
          await page.keyboard.up('KeyW');
          await page.keyboard.press('Escape');
          await page.evaluate(()=>{window.__g7h3.allow=false;});
          locked=false;
          lockBusy=false;
          log(`[${c.name}] the lock let go (${s && s.idle<1500 ? 'input' : 'time'})`);
        }
      } else if(await mayLock(c)) {
        locked=true;
        await page.keyboard.down('KeyW');
      }
    }
    if(!locked) {await sleep(200);continue;}
    const v=rnd();
    if(rnd()<0.1) dir=-dir;
    x=Math.max(20,Math.min(vp[0]-20,x+dir*(10+rnd()*50)));
    if(x<=20||x>=vp[0]-20) dir=-dir;
    await page.mouse.move(x,vp[1]/2+(rnd()-0.5)*20,{steps:3});
    if(v<0.25) {await page.mouse.down();await sleep(80+rnd()*400);await page.mouse.up();c.presses++;}
    else if(v<0.3) await page.keyboard.press(`Digit${1+Math.floor(rnd()*4)}`);
    else if(v<0.34) await page.keyboard.press('Space');
    else if(v<0.42) {
      if(strafe) {await page.keyboard.up(strafe);strafe=null;}
      else {strafe=rnd()<0.5?'KeyA':'KeyD';await page.keyboard.down(strafe);}
    }
    await sleep(60+rnd()*80);
  }
  if(locked) {if(strafe) await page.keyboard.up(strafe);await page.keyboard.up('KeyW');await page.keyboard.press('Escape');await page.evaluate(()=>{window.__g7h3.allow=false;});lockBusy=false;}
}

async function leave(c) {
  const {page}=c;
  // (the pause menu is there without the lock; with it Esc ends the lock first)
  if(!(await labels(page)).includes('Raum verlassen')) {await page.keyboard.press('Escape').catch(()=>{});await sleep(500);}
  await act(page,'ui.click',{id:126}).catch(e=>log(`[${c.name}] leave: ${e.message}`));
  await sleep(500);
}

// the desktop client: game1's window in its own loop, settings and placement of its own, driven by its agent endpoint
// (tools/jfgui-agent.py: list, call); it stands in the pause menu (its window never has the focus: no lock)
const agentPy=join(repo,'tools','jfgui-agent.py');
function agentCli(args) {
  return new Promise(done=>{
    const p=spawn('python',['-u',agentPy,...args],{stdio:['ignore','pipe','pipe']});
    let out='';p.stdout.on('data',d=>out+=d);p.stderr.on('data',d=>out+=d);
    p.on('exit',code=>done({code,out}));
  });
}
const parse=t=>{try {return JSON.parse(t);} catch {return null;}};
async function deskAct(c,action,input) {
  let last='';
  for(let tries=0;tries<4;tries++) {
    let rev;
    if(action!=='ui.focus') {
      const r=await agentCli(['inspect',c.endpoint,'--timeout','15','--input-json','{"limit":3}']);
      rev=parse(r.out)?.result?.revision;
      if(rev===undefined) {last=`inspect: ${r.out.trim().slice(0,200)}`;await sleep(500);continue;}
    }
    const r=await agentCli(['call',c.endpoint,'--timeout','15',action,'--input-json',JSON.stringify(input),...(rev!==undefined?['--expected-revision',String(rev)]:[])]);
    if(r.code===0) return true;
    last=r.out.trim().slice(0,300);
    await sleep(500);
  }
  log(`[desktop] ${action} ${JSON.stringify(input)}: ${last}`);
  return false;
}
async function deskLabels(c) {
  const r=await agentCli(['inspect',c.endpoint,'--timeout','15','--input-json','{"limit":200}']);
  return (parse(r.out)?.result?.widgets||[]).map(w=>w.label||'').filter(Boolean);
}

async function startDesktop(code,k) {
  const c=new Client('desktop');
  const home=join(dir,`desktop${k}`);
  for(const d of ['roaming','local']) mkdirSync(join(home,d),{recursive:true});
  // (config://windows.ini: the app may read nothing outside its own folders)
  mkdirSync(join(home,'roaming','game1'),{recursive:true});
  writeFileSync(join(home,'roaming','game1','windows.ini'),`[window]\nx=${deskX}\ny=${deskY}\nw=960\nh=540\nmax=0\n`);
  const p=spawn(client,['--agent','--stats','--mute'],{stdio:['ignore','pipe','pipe'],env:{...process.env,APPDATA:join(home,'roaming'),LOCALAPPDATA:join(home,'local'),jfgui_STATE:'1',jfgui_TEST_NOACTIVATE:'1'}});
  let out='';
  p.stdout.on('data',d=>{out+=d;let i;while((i=out.indexOf('\n'))>=0){const l=out.slice(0,i).trimEnd();out=out.slice(i+1);if(l.startsWith('game1 stats:'))c.line(l);else if(/FAIL|error|panic/i.test(l)){c.errors.push(l);log(`[desktop] ${l}`);}}});
  p.stderr.on('data',d=>{const t=String(d).trimEnd();if(t){c.errors.push(t);log(`[desktop] stderr: ${t}`);}});
  c.done=new Promise(r=>p.on('exit',code=>{c.exit=code;r();}));
  c.proc=p;
  c.version='Windows, game1 in its own window loop (--agent)';
  // its endpoint: the one with its process id
  const end=Date.now()+30000;
  while(!c.endpoint && Date.now()<end) {
    await sleep(500);
    const r=await agentCli(['list']);
    try {c.endpoint=(JSON.parse(r.out).instances||[]).map(i=>i.endpoint).find(e=>e.includes(`-${p.pid}-`));} catch {}
  }
  if(!c.endpoint) {log('[desktop] no agent endpoint');return c;}
  await deskAct(c,'ui.focus',{id:110});
  await deskAct(c,'ui.key',{key:0x23});
  await deskAct(c,'ui.type',{text:' desktop'});
  await deskAct(c,'ui.focus',{id:111});
  await deskAct(c,'ui.type',{text:`127.0.0.1:${port}`});
  await deskAct(c,'ui.focus',{id:112});
  await deskAct(c,'ui.type',{text:code});
  await deskAct(c,'ui.click',{id:121});
  await sleep(1500);
  const l=await deskLabels(c);
  c.joined=!l.includes('Raum erstellen');
  log(`[desktop] ${c.joined?'in the room':'still in the start menu: '+JSON.stringify(l.filter(s=>s.length>20))}`);
  return c;
}

async function stopDesktop(c) {
  if(c.endpoint && c.exit===undefined) {
    if((await deskLabels(c)).includes('Raum verlassen')) {await deskAct(c,'ui.click',{id:126});await sleep(700);}
    await deskAct(c,'ui.command',{id:1});
  }
  await Promise.race([c.done,sleep(15000)]);
  if(c.exit===undefined) {c.proc.kill();log('[desktop] killed (it did not quit)');}
}

const clients=[];
let failures=0;
try {
  const pages=[];
  for(const [k,kind] of browsers.entries()) pages.push(await openBrowser(kind,k));
  clients.push(...pages);
  for(const [k,phase] of phases.entries()) {
    log(`== phase ${k+1}: ${phase.mode} on map ${phase.map}, ${secs} s`);
    const [first,...rest]=pages;
    first.code=null;
    if(!await enter(first,phase,null)) {failures++;break;}
    const until=Date.now()+secs*1000;
    const playing=[play(first,until,7+k)];
    // the code: from the first client's stats line (every 10 s)
    const end=Date.now()+25000;
    while(!first.code && Date.now()<end) await sleep(200);
    if(!first.code) {failures++;log(`FAIL: no room code from ${first.name}`);break;}
    log(`room ${first.code}`);
    for(const [j,c] of rest.entries()) {
      if(await enter(c,phase,first.code)) playing.push(play(c,until,11+j+k));
      else failures++;
    }
    let d=null;
    if(desktop && await away([deskX,deskY,deskX+960,deskY+580],'the desktop client')) {d=await startDesktop(first.code,k);clients.push(d);if(!d.joined)failures++;}
    // every 10 s the pages' frames and who has the focus
    let shotTaken=false;
    if(shots) mkdirSync(shots,{recursive:true});
    const timer=setInterval(async()=>{
      const s=await sys.probe();
      const fg=s ? (pages.find(c=>s.cmd.includes(c.marker))?.name || (s.cmd.includes('game1.exe') ? 'desktop' : 'another program')) : '?';
      for(const c of pages) {
        try {const st=await rafStats(c.page);c.raf.push(st);log(`[${c.name}] rAF ${st.n} frames, ${st.fps.toFixed(1)}/s, p50 ${st.p50.toFixed(1)} p95 ${st.p95.toFixed(1)} p99 ${st.p99.toFixed(1)} max ${st.max.toFixed(1)} ms, over 33 ms ${st.over33}, hidden ${st.hidden}, lock requests held back ${st.blocked}, lock ${JSON.stringify(st.lock)}`);} catch(e) {log(`[${c.name}] rAF: ${e.message}`);}
      }
      log(`focus: ${fg}${s ? `, input ${(s.idle/1000).toFixed(0)} s ago, CPU ${s.load} %` : ''}`);
      if(shots && !shotTaken) {
        shotTaken=true;
        for(const c of pages) await c.page.screenshot({path:join(shots,`${c.name}-phase${k+1}.png`)}).catch(e=>log(`[${c.name}] screenshot: ${e.message}`));
      }
    },10000);
    await Promise.all(playing);
    clearInterval(timer);
    for(const c of pages) await leave(c);
    if(d) {await stopDesktop(d);if(d.exit!==0){failures++;log(`FAIL: the desktop client ended with ${d.exit}`);}}
    await sleep(1500);
  }
} catch(e) {failures++;log(`FAIL: ${e.stack||e.message}`);}
finally {
  for(const c of clients) {
    if(c.browser) await c.browser.close().catch(()=>{});
    if(c.proc && c.exit===undefined) await stopDesktop(c).catch(()=>c.proc.kill());
  }
  sys.close();
  srv.kill();
  await new Promise(r=>{const t=setTimeout(r,3000);srv.on('exit',()=>{clearTimeout(t);r();});});
  const tail=serverOut.split('\n').filter(l=>/ticks|game1-server:   /.test(l)).slice(-40).join('\n');
  if(tail) console.log(tail);
  rmSync(dir,{recursive:true,force:true});
}
for(const c of clients) {
  const all=c.raf.filter(s=>s.n>0);
  const fps=all.length ? all.map(s=>s.fps.toFixed(0)).join(' ') : '-';
  console.log(`== ${c.name} ${c.version||''}: ${c.stats.length} stats lines, errors ${c.errors.length}, locks ${c.locks}, presses ${c.presses}; rAF/s per 10 s: ${fps}`);
  if(c.stats.length) console.log(c.stats[c.stats.length-1]);
}
console.log(failures ? `FAIL: ${failures}` : 'game1 browser window: done');
process.exit(failures ? 1 : 0);
