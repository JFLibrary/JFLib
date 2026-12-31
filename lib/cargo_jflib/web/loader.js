// One browser adapter for every jfguiLib app. All application UI is rendered in Rust.
import {openFilesStorage} from "./storage.js";
import {openSecrets, encodeSecrets} from "./secrets.js";
import * as handles from "./handles.js";
import {Shadow, decode as decodeA11y} from "./a11y.js";
import {SystemHost} from "./system.js";
import {SensorHost} from "./sensors.js";
const canvas=document.querySelector("#screen"), input=document.querySelector("#input"), status=document.querySelector("#status");
const fileInput=document.querySelector("#files"), controlButton=document.querySelector("#control");
const viewport=document.querySelector("#viewport"), a11yRoot=document.querySelector("#a11y");
const app=document.body.dataset.app, params=new URLSearchParams(location.search), worker=new Worker("worker.js",{type:"module"});
const ctx=canvas.getContext("2d",{alpha:false}), text=new TextDecoder();
// the host's own texts: German in a German browser, English elsewhere (the app's come from its catalogue)
const german=/^de\b/i.test(navigator.languages?.[0]||navigator.language||"");
const HOST_EN={
  "Browserdienste":"Browser services","Datei öffnen":"Open file","Wird geladen …":"Loading …","Anwendungsfläche":"Application area","Texteingabe":"Text input",
  "Agentensteuerung aktivieren":"Turn on agent control","Agentensteuerung abschalten":"Turn off agent control","Agentensteuerung aktiv":"Agent control on",
  "Agentensteuerung aus":"Agent control off","Agent verbunden":"Agent connected","Agenten-Bridge verbunden":"Agent bridge connected",
  "In die Datei geschrieben: ":"Written to the file: ","Im Browserspeicher gesichert":"Saved in browser storage","Geheimnis nicht gespeichert: ":"Secret not saved: ",
  "Anwendung beendet":"App ended","Gespeicherte Dateien sind lesbar; dauerhafte Datenübernahme derzeit nicht verfügbar.":"Saved files are readable; keeping them permanently is not available right now.",
  "Browserspeicher nicht verfügbar; Dateien bleiben temporär.":"Browser storage is not available; files stay temporary.",
  "Download angefordert":"Download requested",
  "Kein passendes WASM-Bundle vorhanden.":"No suitable WASM bundle is available.","Paralleles WASM benötigt Cross-Origin-Isolation und SharedArrayBuffer.":"Parallel WASM needs cross-origin isolation and SharedArrayBuffer.",
  "Rechen-Worker konnte nicht starten.":"The compute worker could not start.","Zwischenablage zu groß.":"The clipboard is too large.","Zwischenablage nicht importiert.":"The clipboard was not imported.",
};
const L=s=>german?s:(HOST_EN[s]||s);
document.documentElement.lang=german?"de":"en";
for(const el of [document.querySelector("#open"),controlButton,status])el.textContent=L(el.textContent);
for(const el of [document.querySelector("#hostbar"),canvas,input])el.setAttribute("aria-label",L(el.getAttribute("aria-label")));
let started=false, enabled=params.get("agent")==="1", nextId=1, composing=false, openRequest=0, database=null, pasteModifiers=2;
let bridgeDisconnect=null, bridgeAttempt=0, secretStore=null, handleStore=null, unsaved=false, gpuCanvas=null;
window.addEventListener("beforeunload",e=>{ if(unsaved) {e.preventDefault();e.returnValue="";} });
// sound (audio.js, lib/plat/web_audio.rs): loaded with the first stream
let audio=null;
const audioHost=()=>audio||=import("./audio.js").then(x=>new x.AudioHost(worker));
// the system's settings, notifications, the screen kept on, the lifecycle (system.js, notify.js)
const system=new SystemHost(m=>send(m));
// the motion sensors and the location (sensors.js)
const sensors=new SensorHost(m=>send(m),canvas);
const pending=new Map(), ports=new Set();
// One acknowledged batch at a time: a busy worker must not accumulate old frames
// or hover positions. Input edges and every pressed-pointer sample stay ordered.
const outgoing=[];
let inFlight=false, pumpFrame=0, pumpTimer=0;
// the batches the worker has answered, and when the last one came (the GPU output's watcher)
let turns=0, turnedAt=0;
function schedule() {
  if(!started || inFlight || pumpFrame || pumpTimer || !outgoing.length) return;
  if(document.hidden) pumpTimer=setTimeout(flush,33);
  else pumpFrame=requestAnimationFrame(flush);
}
function flush() {
  pumpFrame=0; pumpTimer=0;
  if(!started || inFlight || !outgoing.length) return;
  inFlight=true;
  worker.postMessage({type:"batch",messages:outgoing.splice(0,128)});
}
// The next tick the app asks for, by its deadline after a batch (the worker's jfgui_frame_delay; none: an older bundle,
// the idle ticks alone).  0: at once, with the next animation frame (a finger is down, something moves).  A timer due
// before the next idle tick: a tick at its time, with the frame after it, in place of the next idle tick -- so a view that
// draws through ui.timer(id, 1) runs at the display's rate, while a caret that blinks or a clock wakes the app no more
// often than the idle ticks did (one tick replaced by one).  Later deadlines wait for the idle ticks, as before.
const IDLE_MS=33;
let dueTimer=0, idleSkip=false;
function due(delay) {
  if(typeof delay!=="number" || delay>=IDLE_MS) return;
  if(delay<=0) {if(!outgoing.length)send({type:"tick"});return;}
  idleSkip=true;
  clearTimeout(dueTimer);dueTimer=0;
  const tick=()=>{dueTimer=0;if(started && !inFlight && !outgoing.length)send({type:"tick"});};
  // (a timer of 1 ms, an animation's: the animation frame is the wait)
  if(delay<=2) tick(); else dueTimer=setTimeout(tick,delay);
}
function send(message) {
  if(message.type==="start") {worker.postMessage(message);return;}
  const last=outgoing[outgoing.length-1];
  if(message.type==="motion" && last?.type==="motion") {last.dx+=message.dx;last.dy+=message.dy;schedule();return;}
  // (G7a) a pad's newer state replaces one that waits, unless a button changed in between (its edge stays)
  if(message.type==="pad" && last?.type==="pad" && last.index===message.index && last.connected && message.connected && last.pressed===message.pressed) {outgoing[outgoing.length-1]=message;schedule();return;}
  if(message.hover && last?.hover && last.event[2]===message.event[2]) outgoing[outgoing.length-1]=message;
  else outgoing.push(message);
  schedule();
}
document.addEventListener("visibilitychange",()=>{
  if(pumpFrame) cancelAnimationFrame(pumpFrame);
  if(pumpTimer) clearTimeout(pumpTimer);
  pumpFrame=0; pumpTimer=0; schedule();
});
const complete=(id,status)=>id && send({type:"complete",id,status});
const errorCode=error=>error?.name==="QuotaExceededError" ? -2 : error?.name==="NotAllowedError" || error?.name==="SecurityError" ? -1 : -5;
// The canvas lies on whole device pixels at any scale, or the browser resamples the picture: the host bar
// ends on one (38 px at 125 % are 47.5), and the size comes from the edges as the browser snaps them
// (clientWidth is whole CSS pixels: 1001 of 1000.67 at 150 % would be a pixel too many).
const hostbar=document.querySelector("#hostbar");
function snapHostbar() {hostbar.style.height=`${Math.round(38*devicePixelRatio)/devicePixelRatio}px`;}
snapHostbar();
function sizes() { const r=canvas.getBoundingClientRect(), d=devicePixelRatio; return {width:Math.max(1,Math.round(r.right*d)-Math.round(r.left*d)), height:Math.max(1,Math.round(r.bottom*d)-Math.round(r.top*d)), dpi:Math.round(96*d)}; }
function report(message) { status.textContent=L(message); }
// the GPU output's watcher (docs/GPU.md "Ausgabe im Browser"): a canvas whose frames never arrive leaves the app on a
// still picture, #screen seen through it, while everything computes right, and nothing else would notice.  So a grid of
// samples of what reached the canvas: one colour (nothing there reads clear in Chrome, black in Firefox) while #screen
// shows something else, through 1.5 s of animation frames (a hidden page has none), and the old path takes over.
// What the compositor makes of a canvas that holds the right picture, a page cannot see.
// A frame reaches the canvas only after the worker's task that presented it has ended (the browser hands an
// OffscreenCanvas's frame on between the worker's tasks) and the GPU process has done the work queued before it.  A worker
// in a long task, or one held up by a GPU process that compiles render pipelines for seconds (the worker waits there for
// room in its command buffer), keeps the frame back with nothing wrong with the canvas.  So the time counts only while
// the worker answers: from its second answered batch after the switch on (the first may end the very task that presented),
// and on each animation frame only while its last answer is at most 100 ms old (the idle ticks bring one every 33 ms).
// Nothing is read before either: a sample waits for the GPU process, and the page would stand still with it.
function watchGpuCanvas(shown) {
  const grid=document.createElement("canvas");grid.width=32;grid.height=18;
  const g=grid.getContext("2d",{willReadFrequently:true});g.imageSmoothingEnabled=false;
  const samples=source=>{g.clearRect(0,0,32,18);g.drawImage(source,0,0,32,18);return new Uint32Array(g.getImageData(0,0,32,18).data.buffer);};
  const plain=a=>a.every(v=>v===a[0]);
  const fine=()=>{
    try {
      const a=samples(shown);
      if(!plain(a)) return true;
      const b=samples(canvas);
      return plain(b)&&b[0]===a[0];
    } catch(error) {console.warn("GPU output:",error);return false;} // (a browser that cannot say: nobody vouches for that canvas)
  };
  const from=turns;
  let seen=0, last=0, next=50;
  const look=now=>{
    if(gpuCanvas!==shown) return;
    const answers=turns-from>=2 && performance.now()-turnedAt<=100;
    if(last && answers) seen+=Math.min(now-last,100); // (a page that hangs is not the canvas's fault, nor a worker that does)
    last=now;
    if(answers && seen>=next) {
      next=seen+100;
      if(fine()) return;
      if(seen>=1500) {worker.postMessage({type:"gpu-blank"});return;}
    }
    requestAnimationFrame(look);
  };
  requestAnimationFrame(look);
}
async function storage() {
  return openFilesStorage();
}
async function persist(path, bytes) {
  if(!database) throw new DOMException("Browserspeicher nicht verfügbar","NotAllowedError");
  await new Promise((resolve,reject)=>{
    const t=database.transaction("files","readwrite");
    t.objectStore("files").put({key:app+":"+path,app,path,bytes});
    t.oncomplete=resolve; t.onabort=t.onerror=()=>reject(t.error || new Error("Speichern abgebrochen"));
  });
}
function controlRequest(message) {
  if(!enabled || !started) return Promise.reject(new Error("Agentensteuerung ist deaktiviert oder startet noch."));
  if(pending.size>=64) return Promise.reject(new Error("Zu viele gleichzeitige Anfragen."));
  const id=nextId++;
  return new Promise((resolve,reject)=>{
    const timer=setTimeout(()=>{ pending.delete(id); reject(new Error("Agentenanfrage: Zeitüberschreitung")); },30000);
    pending.set(id,{resolve,reject,timer}); send({...message,id});
  });
}
const rpc=(request,{session="page"}={})=>controlRequest({type:"rpc",request,session});
const closeSession=session=>controlRequest({type:"closeSession",session});
function activate(on) {
  enabled=on; controlButton.setAttribute("aria-pressed",String(on));
  controlButton.textContent=L(on ? "Agentensteuerung abschalten" : "Agentensteuerung aktivieren");
  if(started) send({type:"agent",enabled:on});
  if(on) {
    window.jfguiAgent=Object.freeze({
      request:rpc,
      gpuTest:op=>controlRequest({type:"gpu-test",op}),
      closeSession,
      connect(port) {
        if(!(port instanceof MessagePort) || !enabled) throw new Error("Eine explizite MessagePort-Verbindung ist erforderlich.");
        const session="port-"+nextId++;
        ports.add(port); port.onmessage=async({data})=>{
          try { port.postMessage(await rpc(data,{session})); }
          catch(error) { port.postMessage({jsonrpc:"2.0",id:data?.id??null,error:{code:-32000,message:error.message}}); }
        }; port.start(); report("Agent verbunden");
        return ()=>{port.close();ports.delete(port);if(enabled&&started)closeSession(session).catch(()=>{});};
      },
      disconnect:()=>activate(false),
      async connectBridge(options) {
        if(!enabled || !started) throw new Error("Agentensteuerung ist deaktiviert oder startet noch.");
        const attempt=++bridgeAttempt;
        if(bridgeDisconnect) {const stop=bridgeDisconnect;bridgeDisconnect=null;await stop();}
        const {connectBridge}=await import("./bridge.js");
        if(!enabled || attempt!==bridgeAttempt) throw new Error("Agentenverbindung wurde widerrufen.");
        const stop=await connectBridge(window.jfguiAgent,options,message=>{if(enabled)report(message);});
        if(!enabled || attempt!==bridgeAttempt) {await stop();throw new Error("Agentenverbindung wurde widerrufen.");}
        bridgeDisconnect=stop;
        return async()=>{if(bridgeDisconnect===stop)bridgeDisconnect=null;await stop();};
      },
    }); report("Agentensteuerung aktiv");
  } else {
    ++bridgeAttempt;
    if(bridgeDisconnect) {const stop=bridgeDisconnect;bridgeDisconnect=null;stop().catch(()=>{});}
    delete window.jfguiAgent; for(const port of ports) port.close(); ports.clear();
    for(const p of pending.values()) { clearTimeout(p.timer); p.reject(new Error("Agentensteuerung abgeschaltet")); } pending.clear();
    report("Agentensteuerung aus");
  }
}
controlButton.onclick=()=>activate(!enabled);
function event(type,button=0,x=0,y=0,data=0,mods=0,hover=false) { if(started) send({type:"event",event:[type,button,mods,0,Math.round(x),Math.round(y),data>>>0],hover}); }
const mods=e=>(e.shiftKey?1:0)|(e.ctrlKey||e.metaKey?2:0)|(e.altKey?4:0)|(e.getModifierState?.("AltGraph")?16:0);
const pos=e=>{const r=canvas.getBoundingClientRect();return [(e.clientX-r.left)*devicePixelRatio,(e.clientY-r.top)*devicePixelRatio];};
const button=e=>[1,3,2,4,5][e.button]||1;
// (G7a) where a key sits: KeyboardEvent.code as its USB HID usage (lib/plat/keycode.rs, the same rows: build_rs.py checks
// them), the key event's x
const CODES={KeyA:4,KeyB:5,KeyC:6,KeyD:7,KeyE:8,KeyF:9,KeyG:10,KeyH:11,KeyI:12,KeyJ:13,KeyK:14,KeyL:15,KeyM:16,KeyN:17,KeyO:18,KeyP:19,KeyQ:20,KeyR:21,KeyS:22,KeyT:23,KeyU:24,KeyV:25,KeyW:26,KeyX:27,KeyY:28,KeyZ:29,Digit1:30,Digit2:31,Digit3:32,Digit4:33,Digit5:34,Digit6:35,Digit7:36,Digit8:37,Digit9:38,Digit0:39,Enter:40,Escape:41,Backspace:42,Tab:43,Space:44,Minus:45,Equal:46,BracketLeft:47,BracketRight:48,Backslash:49,Semicolon:51,Quote:52,Backquote:53,Comma:54,Period:55,Slash:56,CapsLock:57,F1:58,F2:59,F3:60,F4:61,F5:62,F6:63,F7:64,F8:65,F9:66,F10:67,F11:68,F12:69,PrintScreen:70,ScrollLock:71,Pause:72,Insert:73,Home:74,PageUp:75,Delete:76,End:77,PageDown:78,ArrowRight:79,ArrowLeft:80,ArrowDown:81,ArrowUp:82,NumLock:83,NumpadDivide:84,NumpadMultiply:85,NumpadSubtract:86,NumpadAdd:87,NumpadEnter:88,Numpad1:89,Numpad2:90,Numpad3:91,Numpad4:92,Numpad5:93,Numpad6:94,Numpad7:95,Numpad8:96,Numpad9:97,Numpad0:98,NumpadDecimal:99,IntlBackslash:100,ContextMenu:101,Power:102,NumpadEqual:103,F13:104,F14:105,F15:106,F16:107,F17:108,F18:109,F19:110,F20:111,F21:112,F22:113,F23:114,F24:115,AudioVolumeMute:127,AudioVolumeUp:128,AudioVolumeDown:129,NumpadComma:133,IntlRo:135,KanaMode:136,IntlYen:137,Convert:138,NonConvert:139,Lang1:144,Lang2:145,ControlLeft:224,ShiftLeft:225,AltLeft:226,MetaLeft:227,ControlRight:228,ShiftRight:229,AltRight:230,MetaRight:231,OSLeft:227,OSRight:231,VolumeMute:127,VolumeUp:128,VolumeDown:129};
// (G7a) the pointer lock of the canvas (lib/plat/web_windows.rs): the app asks (service 31); the page asks the browser from
// the user's gesture -- at once while the page still has the activation of the press that made the app ask, else with the
// next press in the canvas -- with unadjustedMovement (raw motion) where the browser has it; movementX / movementY go to
// the app summed per batch.  The browser lets go with Esc and when the page loses the focus.
let lockWanted=false, lockTried=false, lockEsc=false;
function lockNow(press) {
  if(!lockWanted || document.pointerLockElement===canvas) return;
  lockTried=press;
  const plain=()=>{try {canvas.requestPointerLock()?.catch?.(()=>{});} catch {}};
  let p=null;
  try {p=canvas.requestPointerLock({unadjustedMovement:true});} catch {plain();return;}
  p?.catch?.(e=>{if(e?.name==="NotSupportedError")plain();});
}
function lockCancel() {
  lockWanted=false;
  if(document.pointerLockElement===canvas) document.exitPointerLock();
  else if(started) send({type:"pointerlock",state:0});
}
document.addEventListener("pointerlockchange",()=>{
  const on=document.pointerLockElement===canvas;
  if(!on) {lockWanted=false;lockEsc=true;} // (the browser's own Esc: its up is the lock's too)
  if(started) send({type:"pointerlock",state:on?1:0});
});
document.addEventListener("pointerlockerror",()=>{
  // (a browser that does not know unadjustedMovement may try again without it first)
  const press=lockTried;
  setTimeout(()=>{if(document.pointerLockElement!==canvas && lockWanted && press) {lockWanted=false;if(started)send({type:"pointerlock",state:2});}},100);
});
// (G7a part 2) game pads (lib/plat/pad.rs): while the app watches (service 33) and a pad is connected, the page reads
// navigator.getGamepads() every animation frame and hands each change to the worker: the first 17 buttons (value,
// pressed) and 4 axes, the "standard" mapping or not, the id; nothing held while the page has no focus (as the keyboard).
// A pad appears only after one of its buttons was pressed in the page (the browser's rule); indices beyond 7 are left out.
let padWanted=false, padFrame=0;
const padSent=new Map();
function padPoll() {
  padFrame=0;
  if(!padWanted) return;
  let list=[];
  try {list=navigator.getGamepads?.()||[];} catch {}
  const focused=document.hasFocus() && !document.hidden, seen=new Set();
  for(const g of list) {
    if(!g || !g.connected || g.index>7) continue;
    seen.add(g.index);
    const buttons=new Array(17).fill(0), axes=[0,0,0,0];
    let pressed=0;
    for(let i=0;focused && i<17 && i<g.buttons.length;i++) {
      const b=g.buttons[i], value=typeof b==="number"?b:Number(b?.value)||0;
      buttons[i]=value;
      if(typeof b==="number"?b>0.5:b?.pressed) pressed|=1<<i;
    }
    for(let i=0;focused && i<4 && i<g.axes.length;i++) axes[i]=Number(g.axes[i])||0;
    const key=`${g.id}|${pressed}|${buttons.join(",")}|${axes.join(",")}`;
    if(padSent.get(g.index)===key) continue;
    padSent.set(g.index,key);
    send({type:"pad",index:g.index,connected:true,mapped:g.mapping==="standard",pressed,buttons,axes,name:String(g.id||"")});
  }
  for(const index of [...padSent.keys()]) if(!seen.has(index)) {padSent.delete(index);send({type:"pad",index,connected:false});}
  if(seen.size) padFrame=requestAnimationFrame(padPoll);
}
const padWake=()=>{if(padWanted && !padFrame) padFrame=requestAnimationFrame(padPoll);};
window.addEventListener("gamepadconnected",padWake);
window.addEventListener("gamepaddisconnected",padWake);
window.addEventListener("focus",padWake);
window.addEventListener("blur",padWake);
document.addEventListener("visibilitychange",padWake);
const pen=e=>{
  const type=e.pointerType==="pen"?(e.button===5||e.buttons&32?2:1):e.pointerType==="touch"?3:0;
  if(!type)return 0;
  const pressure=Math.max(1,Math.min(65535,Math.round((e.pressure??1)*65535)));
  const tilt=value=>Math.max(-63,Math.min(63,Math.round(value||0)))&127;
  return pressure|(type<<16)|(tilt(e.tiltX)<<18)|(tilt(e.tiltY)<<25);
};
// The accessibility tree as an ARIA shadow tree over the canvas (a11y.js; ?a11y=0: none).
const shadow=params.get("a11y")!=="0" && a11yRoot ? new Shadow(a11yRoot,{input,act:m=>send({type:"a11y-act",...m})}) : null;
if(shadow) Object.defineProperty(window,"jfguiA11y",{value:shadow}); // read-only handle for tests
// a phone: #input keeps the keys, but the system's keyboard only opens for the app's text fields
const coarse=matchMedia("(pointer: coarse)").matches;
if(coarse) input.inputMode="none";
// Fingers: every touch pointer as it is, with a small id and the time of its sample (phase 0 down, 1
// move, 2 up, 3 cancel): pan, fling and tap are decided in lib/ui/touch.rs
const fingers=new Map();
function finger(phase,e) {
  if(!started) return;
  let id=fingers.get(e.pointerId);
  if(phase===0) {
    // (a new first finger: what never lifted is cancelled)
    if(e.isPrimary) for(const [k,v] of fingers) {send({type:"finger",finger:[3,v,0,0],at:performance.timeOrigin+e.timeStamp});fingers.delete(k);}
    const used=new Set(fingers.values());
    for(id=0;used.has(id);id++);
    fingers.set(e.pointerId,id);
  }
  if(id===undefined) return;
  const [x,y]=pos(e);
  send({type:"finger",finger:[phase,id,Math.round(x),Math.round(y)],at:performance.timeOrigin+e.timeStamp});
  if(phase>=2) fingers.delete(e.pointerId);
}
canvas.onpointerdown=e=>{
  const touch=e.pointerType==="touch";
  if(!e.isPrimary && !touch)return;
  if(lockWanted && !touch && document.pointerLockElement!==canvas) lockNow(true); // (G7a) the user's gesture
  e.preventDefault();if(shadow)shadow.follow=false;input.focus({preventScroll:true});
  // (throws while the pointer is locked, and in Chrome while a lock asked for is on its way: the press goes on all the same)
  if(!document.pointerLockElement) try {canvas.setPointerCapture(e.pointerId);} catch {}
  if(touch) finger(0,e); else event(2,button(e),...pos(e),pen(e),mods(e));
};
canvas.onpointermove=e=>{
  const touch=e.pointerType==="touch";
  if(!e.isPrimary && !touch)return;
  // a second button beside the first, and the first one up: the browser tells it as a move
  if(e.pointerType==="mouse" && e.button>=0) event(e.buttons&([1,4,2,8,16][e.button]||0)?2:3,button(e),...pos(e),0,mods(e));
  if(document.pointerLockElement===canvas) {if(e.movementX||e.movementY)send({type:"motion",dx:e.movementX,dy:e.movementY});return;} // (G7a)
  const samples=e.buttons ? e.getCoalescedEvents?.() : null;
  for(const sample of samples?.length ? samples : [e]) {if(touch) finger(1,sample); else event(1,0,...pos(sample),pen(sample),mods(e),!e.buttons);}
};
canvas.onpointerup=e=>{
  const touch=e.pointerType==="touch";
  if(!e.isPrimary && !touch)return;
  if(touch) finger(2,e); else event(3,button(e),...pos(e),pen(e),mods(e));
  if(canvas.hasPointerCapture(e.pointerId))canvas.releasePointerCapture(e.pointerId);
};
canvas.onpointercancel=e=>{if(e.pointerType==="touch") finger(3,e); else event(3,1,...pos(e),0,mods(e));};
canvas.onpointerleave=e=>{if(e.pointerType!=="touch")event(12);};
canvas.oncontextmenu=e=>e.preventDefault();
canvas.onwheel=e=>{e.preventDefault();const factor=e.deltaMode===1?30:e.deltaMode===2?canvas.clientHeight:1;const dy=Math.max(-32768,Math.min(32767,Math.round(-e.deltaY*factor))),dx=Math.max(-32768,Math.min(32767,Math.round(e.deltaX*factor)));event(4,0,...pos(e),(dy&65535)|((dx&65535)<<16),mods(e));};
const keys={Backspace:8,Tab:9,Enter:13,Shift:16,Control:17,Alt:18,Pause:19,CapsLock:20,Escape:27,' ':32,PageUp:33,PageDown:34,End:35,Home:36,ArrowLeft:37,ArrowUp:38,ArrowRight:39,ArrowDown:40,Insert:45,Delete:46,Meta:91};
// the virtual key of a key that writes a character, as the native hosts give it (linux_xkb.rs):
// a letter or a digit by itself (the layout's letter: Ctrl+Z), + , - . as VK_OEM_PLUS / COMMA /
// MINUS / PERIOD, the keypad's keys as VK_NUMPAD*, any other by the key's place (e.code, US
// names).  Never the character's own code: "$" (36) was Home, "." (46) Delete, "%" Left ...
const numpad={Numpad0:96,Numpad1:97,Numpad2:98,Numpad3:99,Numpad4:100,Numpad5:101,Numpad6:102,Numpad7:103,Numpad8:104,Numpad9:105,
  NumpadMultiply:106,NumpadAdd:107,NumpadSubtract:109,NumpadDecimal:110,NumpadDivide:111};
const placed={Backquote:192,Minus:189,Equal:187,BracketLeft:219,BracketRight:221,Backslash:220,Semicolon:186,Quote:222,Comma:188,
  Period:190,Slash:191,IntlBackslash:226};
function charKey(e) {
  if(numpad[e.code]) return numpad[e.code];
  const c=e.key.toUpperCase();
  if(/^[A-Z0-9]$/.test(c)) return c.charCodeAt(0);
  const oem={"+":187,",":188,"-":189,".":190}[e.key];
  if(oem) return oem;
  const m=/^(?:Key([A-Z])|Digit([0-9]))$/.exec(e.code||"");
  if(m) return m[1] ? m[1].charCodeAt(0) : 48+Number(m[2]);
  return placed[e.code] || 0;
}
function key(e,down) {
  if(e.isComposing || composing) return;
  // (G7a) Esc while the canvas holds the pointer lock or waits for it: the lock's, down and up (the browser lets go itself)
  if(e.key==="Escape") {
    if(down && (lockWanted || document.pointerLockElement===canvas)) {lockEsc=true;lockCancel();e.preventDefault();return;}
    if(down) lockEsc=false;
    else if(lockEsc) {lockEsc=false;e.preventDefault();return;}
  }
  // Ordinary paste belongs to the DOM clipboard event; Alt-modified app shortcuts do not.
  if((e.ctrlKey||e.metaKey) && !e.altKey && e.key.toLowerCase()==="v") {pasteModifiers=down?2|(e.shiftKey?1:0):2;return;}
  const k=keys[e.key] || (/^F\d+$/.test(e.key)?111+Number(e.key.slice(1)):e.key.length===1?charKey(e):0);
  if(k) event(down?5:6,0,CODES[e.code]||0,0,k | (e.repeat?0x80000000:0),mods(e));
  // Printable characters, Enter and paste use beforeinput, avoiding duplicated text.
  const clipboardKey=["v","c","x"].includes(e.key.toLowerCase()) && !e.altKey && (!e.shiftKey || e.key.toLowerCase()==="v");
  if(e.key==="Tab" || e.key.startsWith("Arrow") || ["Backspace","Delete","Escape"].includes(e.key) || ((e.ctrlKey||e.metaKey)&&!clipboardKey)) e.preventDefault();
}
// The keyboard reaches the app through the hidden #input and, while the DOM focus follows the
// app's focus, through the elements of the shadow tree: the same handlers for both.
const editable=el=>el===input || el.tagName==="TEXTAREA" || (el.tagName==="INPUT" && el.type!=="range");
function keydown(e) {
  if(shadow) shadow.follow=true;
  if(e.target!==input) shadow?.claim(e.target);
  key(e,true);
  if(e.target===input || e.isComposing || composing) return;
  // shadow elements: the app moves carets, values and pages, not the browser
  const field=editable(e.target);
  if(["PageUp","PageDown","Home","End"].includes(e.key) || (!field && e.key===" ")) e.preventDefault();
  if(!field && e.key.length===1 && !e.ctrlKey && !e.metaKey && !e.altKey) send({type:"text",text:e.key});
}
for(const target of [input,a11yRoot].filter(Boolean)) {
  target.addEventListener("keydown",keydown); target.addEventListener("keyup",e=>key(e,false));
  target.addEventListener("compositionstart",()=>{composing=true;});
  target.addEventListener("compositionend",e=>{composing=false;if(e.data)send({type:"text",text:e.data});if(e.target===input)input.value="";else shadow?.restore(e.target);});
  target.addEventListener("beforeinput",e=>{
    if(e.target!==input) shadow?.claim(e.target);
    if(e.isComposing || composing) return;
    if(e.inputType==="insertText" && e.data) {e.preventDefault();send({type:"text",text:e.data});}
    else if(e.inputType==="insertLineBreak" || e.inputType==="insertParagraph") e.preventDefault();
  });
  // #input stays empty; a shadow field or range edited otherwise tells the app (a11y.js)
  target.addEventListener("input",e=>{if(composing)return;if(e.target===input)input.value="";else shadow?.edited(e.target,e.inputType);});
  target.addEventListener("paste",e=>{
    e.preventDefault(); const value=e.clipboardData?.getData("text/plain")||"";
    send({type:"clipboard",text:value,html:e.clipboardData?.getData("text/html")||"",rtf:e.clipboardData?.getData("text/rtf")||e.clipboardData?.getData("application/rtf")||""});
    // The browser clipboard event arrives after keydown; dispatch paste after importing it.
    event(5,0,0,0,86,pasteModifiers);event(6,0,0,0,86,pasteModifiers);pasteModifiers=2;
  });
}
// The app has the keyboard while the DOM focus is anywhere in the viewport.
viewport.addEventListener("focusin",e=>{if(!viewport.contains(e.relatedTarget))event(10);});
viewport.addEventListener("focusout",e=>{if(!viewport.contains(e.relatedTarget))event(11);});
let lastSize="";
function resize() {if(started){const s=sizes(),key=`${s.width},${s.height},${s.dpi}`;if(key!==lastSize){lastSize=key;event(9,0,0,0,s.dpi);event(8,0,s.width,s.height);shadow?.resized();screens();}}}
// the monitors (lib/plat/web_screen.rs): window.screen in CSS pixels, or every screen where the
// page may already ask (getScreenDetails with "window-management" granted; never a prompt);
// one line each: x y w h, the work area x y w h, dpi, refresh (mHz, unknown: 0), primary, name
let lastScreens="", screenDetails=null;
function screenLine(s,primary) {
  const n=v=>Math.round(Number(v)||0);
  return [n(s.left),n(s.top),n(s.width),n(s.height),n(s.availLeft),n(s.availTop),n(s.availWidth||s.width),n(s.availHeight||s.height),
    Math.round(96*(s.devicePixelRatio||devicePixelRatio)),0,primary?1:0,String(s.label||"").replace(/[\r\n]/g," ")].join(" ");
}
async function screens() {
  if(!started) return;
  let text=screenLine(screen,true);
  try {
    if(!screenDetails && window.getScreenDetails && (await navigator.permissions.query({name:"window-management"})).state==="granted") {
      screenDetails=await getScreenDetails();
      screenDetails.addEventListener("screenschange",screens);
    }
    if(screenDetails?.screens?.length) text=screenDetails.screens.map(s=>screenLine(s,s.isPrimary)).join("\n");
  } catch {}
  if(text!==lastScreens) {lastScreens=text;send({type:"screens",text});}
}
screen.addEventListener?.("change",screens);
new ResizeObserver(resize).observe(canvas);
window.addEventListener("resize",()=>{snapHostbar();resize();});
// (L7) full screen entered or left (Esc, the browser's own controls): the app's state follows
document.addEventListener("fullscreenchange",()=>{if(started)send({type:"fullscreen",on:!!document.fullscreenElement});});
async function importFiles(files) {
  for(const file of files) {
    const path="/imports/"+file.name.replace(/[\\/\0]/g,"_");
    send({type:"import",path,bytes:await file.arrayBuffer(),dropped:true,durable:false});
  }
}
// The user's own files (handles.js): the picker's handle bound to a /handles/ path, an opened
// file imported there (its bytes count as stored: they are the file's).
async function pickHandles(kind, {name="", start="", exts=[]}) {
  const r=start && handleStore.byPath.get(start);
  const options={types:handles.types(exts),...(r?{startIn:r.handle}:{}),id:("jfgui-"+app).replace(/[^A-Za-z0-9_-]/g,"_").slice(0,32)};
  if(kind==="save") return [await showSaveFilePicker({...options,suggestedName:name || undefined})];
  return showOpenFilePicker({...options,multiple:kind==="many"});
}
async function importHandle(handle, path, dropped) {
  send({type:"import",path,bytes:await handles.readHandle(handle,true),dropped,durable:true});
}
// file_dialog's payload: u32 flags, name, start, u32 count, extensions (strings: u32 length + UTF-8)
function dialogPayload(data) {
  const v=new DataView(data.buffer,data.byteOffset,data.byteLength);let at=0;
  const u32=()=>{const x=v.getUint32(at,true);at+=4;return x;};
  const str=()=>{const n=u32();const t=text.decode(data.subarray(at,at+n));at+=n;return t;};
  const flags=u32(),name=str(),start=str(),exts=[];
  for(let n=u32();n>0;n--) exts.push(str());
  return {flags,name,start,exts};
}
// the share sheet's request (lib/plat/web_share.rs): title, text, link, then the files (name, bytes)
function sharePayload(data) {
  const v=new DataView(data.buffer,data.byteOffset,data.byteLength);let at=0;
  const u32=()=>{const x=v.getUint32(at,true);at+=4;return x;};
  const raw=()=>{const n=u32();const b=data.slice(at,at+n);at+=n;return b;};
  const str=()=>text.decode(raw());
  const s={},title=str(),body=str(),url=str();
  if(title)s.title=title;if(body)s.text=body;if(url)s.url=url;
  const files=[];for(let n=u32();n>0;n--){const name=str();files.push(new File([raw()],name||"Datei"));}
  if(files.length)s.files=files;
  return s;
}
document.querySelector("#open").onclick=()=>{fileInput.value="";fileInput.click();};
fileInput.onchange=async()=>{try{await importFiles(fileInput.files);complete(openRequest,2);}catch(e){complete(openRequest,errorCode(e));report(e.message);}openRequest=0;};
fileInput.oncancel=()=>{complete(openRequest,-4);openRequest=0;};
canvas.ondragover=e=>e.preventDefault();canvas.ondrop=e=>{e.preventDefault();importFiles(e.dataTransfer.files).catch(e=>report(e.message));};
async function service(m) {
  const data=new Uint8Array(m.data), value=()=>text.decode(data);
  try {
    if(m.kind===1 || m.kind===2) {
      const len=new DataView(m.data).getUint32(0,true);
      if(len>data.length-4) throw new Error("Ungültiger Dateiauftrag");
      const path=text.decode(data.subarray(4,4+len)), bytes=data.slice(4+len).buffer;
      // a file of the user's own: written back into it
      if(m.kind===1 && path.startsWith("/handles/")) {
        if(!handleStore) {complete(m.id,-3);return;}
        await handles.writeBack(handleStore,path,bytes);complete(m.id,0);report(L("In die Datei geschrieben: ")+path.split("/").pop());
      }
      else if(m.kind===1) {await persist(path,bytes);complete(m.id,0);report("Im Browserspeicher gesichert");}
      else {const url=URL.createObjectURL(new Blob([bytes]));const link=document.createElement("a");link.href=url;link.download=path.split("/").pop()||"document";link.click();setTimeout(()=>URL.revokeObjectURL(url),1000);complete(m.id,1);report("Download angefordert");}
    } else if(m.kind===3 && handleStore) {
      // pick_file with handles: the files imported as drops, each bound to its file
      const accept=value().split(/[,;\s]+/).filter(Boolean);
      let chosen;
      try {chosen=await pickHandles("many",{exts:accept});} catch(error) {complete(m.id,error?.name==="AbortError"?-4:errorCode(error));return;}
      for(const h of chosen) await importHandle(h,await handles.bind(handleStore,h),true);
      complete(m.id,2);
    }
    else if(m.kind===3) {openRequest=m.id;fileInput.accept=value();fileInput.value="";fileInput.click();}
    // file_dialog: the system's open / save picker; the answer is the bound path
    else if(m.kind===12) {
      if(!handleStore) {complete(m.id,-3);return;}
      const d=dialogPayload(data), save=(d.flags&1)!==0;
      let handle;
      try {[handle]=await pickHandles(save?"save":"one",d);} catch(error) {send({type:"file",id:m.id,status:error?.name==="AbortError"?-4:errorCode(error)});return;}
      const path=await handles.bind(handleStore,handle);
      if(!save) await importHandle(handle,path,false);
      send({type:"file",id:m.id,status:2,path});
    }
    // reopen: a remembered file read again (the permission asked for from the user's gesture)
    else if(m.kind===20) {
      const r=handleStore?.byPath.get(value());
      if(!r) {complete(m.id,-3);return;}
      await importHandle(r.handle,r.path,false);complete(m.id,2);
    }
    else if(m.kind===4) {if(!navigator.clipboard?.readText){complete(m.id,-3);return;}send({type:"clipboard",text:await navigator.clipboard.readText()});complete(m.id,2);}
    else if(m.kind===5) {if(!navigator.clipboard?.writeText){complete(m.id,-3);return;}await navigator.clipboard.writeText(value());complete(m.id,2);}
    else if(m.kind===6) {const v=new DataView(m.data);
      if(coarse) {const want=v.getInt32(8,true)>0?"text":"none";if(input.inputMode!==want) {input.inputMode=want;if(want==="text"&&document.activeElement===input) {input.blur();input.focus({preventScroll:true});}}}
      input.style.left=Math.max(0,Math.min(canvas.clientWidth-2,v.getInt32(0,true)/devicePixelRatio))+"px";input.style.top=Math.max(0,Math.min(canvas.clientHeight-20,v.getInt32(4,true)/devicePixelRatio))+"px";input.style.height=Math.max(16,v.getInt32(8,true)/devicePixelRatio)+"px";}
    else if(m.kind===7){const c=new DataView(m.data).getUint32(0,true);canvas.style.cursor=(c>=64?["not-allowed","no-drop","grab","grabbing","help","progress","zoom-in","zoom-out","cell","vertical-text","alias","copy","context-menu","all-scroll","col-resize","row-resize","n-resize","s-resize","e-resize","w-resize","ne-resize","nw-resize","se-resize","sw-resize"][c-64]:["default","text","pointer","crosshair","move","wait","ns-resize","ew-resize","nwse-resize","nesw-resize","none"][c])||"default";}
    else if(m.kind===8) document.title=value();
    // (G7a) the pointer lock: 1 lock (at once with the user's activation, else with the next press), 0 let go
    else if(m.kind===31) {
      if(data[0]===1) {lockWanted=true;if(navigator.userActivation?.isActive!==false)lockNow(false);}
      else {lockWanted=false;if(document.pointerLockElement===canvas)document.exitPointerLock();}
    }
    // (G7a part 2) game pads: 1 watch (the pads already connected come at once), 0 stop
    else if(m.kind===33) {
      padWanted=data[0]===1;
      if(padWanted) {if(padFrame)cancelAnimationFrame(padFrame);padFrame=0;padPoll();}
      else {if(padFrame)cancelAnimationFrame(padFrame);padFrame=0;padSent.clear();}
    }
    // unsaved work (plat::set_unsaved): leaving the page asks first
    else if(m.kind===22) unsaved=data[0]===1;
    // (L7) full screen of the page (lib/plat/web_windows.rs): the answer comes with fullscreenchange / -error
    else if(m.kind===23) {
      if(data[0]===1 && !document.fullscreenElement) {if(!viewport.requestFullscreen) send({type:"fullscreen",on:false}); else viewport.requestFullscreen().catch(()=>send({type:"fullscreen",on:!!document.fullscreenElement}));}
      else if(data[0]!==1 && document.fullscreenElement) document.exitFullscreen?.().catch(()=>{});
    }
    // the GPU output's canvas (lib/plat/web_gpu.rs): above #screen, shows nothing before its first frame;
    // each period on the GPU has a new one, so none can show an old frame.  It goes after the frame that replaces it
    else if(m.kind===28) {
      gpuCanvas?.remove();
      gpuCanvas=document.createElement("canvas");gpuCanvas.id="gpu";gpuCanvas.setAttribute("aria-hidden","true");
      canvas.after(gpuCanvas);
      const offscreen=gpuCanvas.transferControlToOffscreen();
      worker.postMessage({type:"gpu-canvas",canvas:offscreen},[offscreen]);
    }
    else if(m.kind===29) {gpuCanvas?.remove();gpuCanvas=null;}
    else if(m.kind===30) watchGpuCanvas(gpuCanvas);
    else if(m.kind===9) {const url=new URL(value());if(!["https:","http:","mailto:"].includes(url.protocol))throw new Error("URL nicht unterstützt");if(!window.open(url.href,"_blank","noopener,noreferrer"))complete(m.id,-1);else complete(m.id,2);}
    else if(m.kind===10) {const on=data[0]===1;if(on!==enabled)activate(on);}
    // the share sheet (lib/plat/web_share.rs): navigator.share, from the user's gesture; 2 shared, -4 closed
    else if(m.kind===34) {
      if(!navigator.share) {complete(m.id,-3);return;}
      const s=sharePayload(data);
      if(s.files && !navigator.canShare?.({files:s.files})) {complete(m.id,-3);return;}
      try {await navigator.share(s);complete(m.id,2);}
      catch(error) {complete(m.id,error?.name==="AbortError"?-4:error?.name==="NotAllowedError"?-1:-5);}
    }
    // a change of the secret store (secrets.js): encrypted and committed in order
    else if(m.kind===13) {
      if(!secretStore) {data.fill(0);complete(m.id,-3);return;}
      secretStore.change(data).then(()=>complete(m.id,2),error=>{complete(m.id,errorCode(error));report(L("Geheimnis nicht gespeichert: ")+error.message);});
    }
    else if(m.kind===11) {
      // the differences of the accessibility tree; a mirror that went wrong asks for all anew
      if(shadow) try {shadow.apply(decodeA11y(m.data));} catch(error) {console.error(error);send({type:"a11y",on:2});}
    }
    else if(m.kind===14) audioHost().then(h=>h.request(m.data)).catch(error=>console.warn("Audio:",error));
    // the colour pick (lib/plat/web_screen.rs): the EyeDropper, opened from the user's gesture
    else if(m.kind===21) {
      if(!window.EyeDropper) {send({type:"color",id:m.id,status:-3,rgb:0});return;}
      try {const r=await new EyeDropper().open();send({type:"color",id:m.id,status:2,rgb:parseInt(String(r.sRGBHex).slice(1),16)&0xFFFFFF});}
      catch(error) {send({type:"color",id:m.id,status:error?.name==="AbortError"?-4:errorCode(error),rgb:0});}
    }
    else if(!system.service(m) && !sensors.service(m)) complete(m.id,-3);
  } catch(error) {complete(m.id,errorCode(error));report(error.message);}
}
worker.onmessage=({data:m})=>{
  if(m.type==="frame") {
    // Assigning even an unchanged dimension clears the backing store and context.
    if(canvas.width!==m.width) canvas.width=m.width;
    if(canvas.height!==m.height) canvas.height=m.height;
    // the patches lie in one buffer (m.buffer, at their offsets), which goes back to the pool
    const patches=m.patches || [{x:0,y:0,width:m.width,height:m.height,pixels:m.pixels}];
    for(const p of patches) {
      const data=m.buffer ? new Uint8ClampedArray(m.buffer,p.offset,p.width*p.height*4) : new Uint8ClampedArray(p.pixels);
      ctx.putImageData(new ImageData(data,p.width,p.height),p.x,p.y);
    }
    const buffers=m.buffer ? [m.buffer] : patches.map(p=>p.pixels);
    worker.postMessage({type:"recycle",buffers},buffers);
  }
  // (while a finger is down or something moves the next frame comes with the display's)
  else if(m.type==="batch-complete") {turns++;turnedAt=performance.now();inFlight=false;due(m.delay);schedule();}
  else if(m.type==="ready") {window.__jfguiCompute=m.compute;document.body.dataset.compute=m.compute?.mode || "scalar";document.body.dataset.computeWorkers=String(m.compute?.workers || 0);started=true;activate(enabled);screens();system.ready();if(shadow)send({type:"a11y",on:2});input.focus({preventScroll:true});window.dispatchEvent(new Event("jfgui-ready"));}
  else if(m.type==="service") service(m);
  // (a test) the GPU output's counters
  else if(m.type==="gpu-test") {const p=pending.get(m.id);if(p){clearTimeout(p.timer);pending.delete(m.id);p.resolve(m.text);}}
  else if(m.type==="rpc" || (m.type==="error" && m.id)) {const p=pending.get(m.id);if(p){clearTimeout(p.timer);pending.delete(m.id);m.type==="error"?p.reject(new Error(m.message)):p.resolve(m.result);}}
  else if(m.type==="error") {report(m.message);console.error(m.message);}
  else if(m.type==="log") { (m.stream===2?console.error:console.log)(m.text); }
  else if(m.type==="exit") report(`${L("Anwendung beendet")} (${m.code})`);
};
worker.onerror=e=>report(e.message);
// Idle ticks drive caret blink, animations and cooperative jobs without building a queue; one that an early tick (due)
// stands in for is left out.
setInterval(()=>{
  if(idleSkip) {idleSkip=false;return;}
  if(started && !inFlight && !outgoing.length && !dueTimer)send({type:"tick"});
},IDLE_MS);
let initialFiles=[];
try {
  const restored=await storage();database=restored.database;initialFiles=restored.entries.filter(f=>f.app===app);
  if(restored.error)report("Gespeicherte Dateien sind lesbar; dauerhafte Datenübernahme derzeit nicht verfügbar.");
}catch(error){report("Browserspeicher nicht verfügbar; Dateien bleiben temporär.");}
// the user's files remembered from earlier visits: read again where the browser still lets the
// page read them (at most 64 MiB in all; the others through reopen, from a gesture)
if(handles.supported()) try {
  handleStore=await handles.openHandles(app);
  let budget=64<<20;
  for(const r of [...handleStore.records].sort((a,b)=>b.at-a.at)) {
    try {
      if(!await handles.permitted(r.handle,"read",false)) continue;
      const file=await r.handle.getFile();
      if(file.size>budget) continue;
      budget-=file.size;
      initialFiles.push({path:r.path,bytes:await file.arrayBuffer()});
    } catch {}
  }
}catch(error){handleStore=null;console.warn("Dateizugriff (File System Access) nicht verfügbar:",error);}
// the secret store: the app's values decrypted for the worker (none: plat::secret is Unavailable)
let initialSecrets=null;
try {
  const store=await openSecrets(app);
  if(store) {secretStore=store;initialSecrets=encodeSecrets(store.entries);for(const e of store.entries)e.value?.fill(0);store.entries=null;}
}catch(error){console.warn("Geheimnisspeicher nicht verfügbar:",error);}
// ?theme=, ?page= and ?style= are the options of these names: --theme is every app's, the others an app reads itself (plat::arg_value)
const args=[];if(enabled)args.push("--agent");
for(const name of ["theme","page","style"]) {const value=params.get(name);if(value&&/^[A-Za-z0-9][\w-]{0,31}$/.test(value))args.push(`--${name}`,value);}
// the GPU output's switches from the address (docs/GPU.md "Ausgabe im Browser"): ?gpu=0|1, ?gpuenv=NAME=value,..
// phones and tablets stay on the old path until one has been tested (an iPad calls itself a Mac)
const handheld=navigator.userAgentData?.mobile||/Android|iPhone|iPad|iPod|Mobile/.test(navigator.userAgent)||(/Mac/.test(navigator.platform)&&navigator.maxTouchPoints>1);
const env=[];if(params.get("gpu"))env.push(`jfgui_GPU=${params.get("gpu")}`);else if(handheld)env.push("jfgui_GPU=0");
for(const pair of (params.get("gpuenv")||"").split(",")) if(/^jfgui_GPU_[A-Z_]+=[\w.]*$/.test(pair)) env.push(pair);
lastScreens=screenLine(screen,true); // the first frame knows the monitor already
send({type:"start",env,languages:[...(navigator.languages||[])],url:`${app}.wasm`,mode:params.get("compute") || "auto",workers:Number(params.get("workers")) || undefined,...sizes(),args,files:initialFiles,screens:lastScreens,system:system.snapshot(),secrets:initialSecrets,capabilities:(database?4:0)|(navigator.clipboard?8:0)|(handleStore?65536:0)|(window.EyeDropper?131072:0)|(navigator.share?8192:0)|(matchMedia("(pointer: coarse)").matches?262144:0)});
initialSecrets?.fill(0); // postMessage copied them
