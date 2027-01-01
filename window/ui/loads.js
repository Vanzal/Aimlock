// The Downloads page and its queue. `src/mods.rs` fetches one file at a time and installs it, and everything else about the queue is decided here.
'use strict';
// Every download since Aimlock opened. `state` is wait, run, held (paused), ready (waiting to be installed), put (being installed), done or fail.
const loads = [];
// The download Rust is busy with. It can already be paused or cancelled here, as Rust takes a moment to stop.
let inbound = null, landing = false, loadNo = 0;
const one = l => ({ id: l.id, file: l.file, sound: l.sound }), pending = l => l.state !== 'done' && l.state !== 'fail';
const loadOf = (id, sound, file) => loads.find(l => pending(l) && l.id === id && l.sound === !!sound && (!file || l.file === file));
const showLoads = () => page === 'Downloads' ? render() : shell();

// Puts a file in the queue. `old` is a pack it replaces, and `d` what GameBanana says about the mod, if that's known.
function install(id, file, sound, old, d) {
  const was = loads.findIndex(l => l.file === file && l.sound === !!sound), mine = old && lib?.mods.find(m => m.parts.some(p => p.id === old));
  if (loads[was] && pending(loads[was])) return say(`${loads[was].name} is already on the Downloads page.`);
  if (was >= 0) loads.splice(was, 1);
  const f = d?._aFiles?.find(f => f._idRow === file), name = mine?.name || d?._sName || 'This mod', next = loads.some(l => l.state === 'run' || l.state === 'wait');
  loads.push({
    n: ++loadNo, id, file, sound: !!sound, old: old || null, name, what: f?._sFile || (old ? 'Update' : ''), size: f?._nFilesize || 0, got: 0, marks: [], state: 'wait', error: '',
    pic: picture(d?._aPreviewMedia?._aImages?.[0], '_sFile530') || mine && face(mine), hidden: !!d && d._sInitialVisibility !== 'show',
  });
  say(next ? `${name} downloads after the ones before it.` : `Downloading ${name}.`);
  render(); pull();
}
async function pull() {
  const l = !inbound && loads.find(l => l.state === 'wait');
  if (!l) return;
  inbound = l; Object.assign(l, { state: 'run', error: '', marks: [] }); showLoads();
  let came = false, no = '';
  try { came = await invoke('fetch', one(l)); } catch (e) { no = String(e); }
  if (!loads.includes(l)) await invoke('discard', one(l));
  else if (came) l.state = 'ready';
  else if (no && l.state === 'run') {
    Object.assign(l, { state: 'fail', error: no });
    if (page !== 'Downloads') warn(`${l.name} wasn’t downloaded. ${no}`);
  }
  // A pause or cancel meant for the one before it can arrive late and stop this one, so it goes again.
  else if (l.state === 'run') l.state = 'wait';
  inbound = null; render(); pull(); land();
}
// Installs what has arrived, one at a time, as soon as no other job, open menu or Deadlock is in the way.
async function land() {
  if (landing) return;
  landing = true;
  for (let l; (l = loads.find(l => l.state === 'ready'));) {
    const shut = !(l.blocked = await invoke('playing'));
    if (!loads.includes(l)) continue;
    if (shut && !st.busy && !opts) { l.state = 'put'; l.error = await settle(l) || ''; l.state = l.error ? 'fail' : 'done'; render(); continue; }
    showLoads();
    await new Promise(r => setTimeout(r, l.blocked ? 5000 : 500));
  }
  landing = false;
}
// Installs one download, and returns what went wrong, if anything.
async function settle({ id, file, sound, old }) {
  // The mod it's for may have been deleted meanwhile.
  const was = lib?.list.find(m => m.id === old)?.set, no = await mods({ Install: { id, file, sound, replace: was ? old : null, bare } });
  if (no) return no;
  const got = lib.list.filter(m => isOn(m) && m.from?.file === file && m.from.sound === sound);
  delete fresh[was];
  // A new skin is put on, or the player's own colours would cover it. Other parts of the same mod stay on with it.
  const heroes = st.heroes.map(h => h[0]).filter(h => skins(h).some(m => got.includes(m))), done = note;
  if (!was && heroes.length) {
    const parts = lib.list.filter(m => isOn(m) && m.from?.id === id && m.from.sound === sound);
    await wear(heroes, [...new Set([...got, ...parts].map(m => m.id))]);
    note ??= done;
  }
  else if (got.length) tell(lib.mods.filter(m => m.id === got[0].set));
  const m = landed({ file, sound });
  if (!was && m?.parts.length > 1 && note?.tone === 'ok') say(`${m.name} is installed. You can choose its options on the Downloads page.`, 'ok');
}
const landed = l => lib?.mods.find(m => m.parts.some(p => p.from?.file === l.file && p.from.sound === l.sound));

// Rust says how much of the running download has come in, five times a second.
function arrived({ payload: [got, size] }) {
  const l = inbound;
  if (!l) return;
  // Pausing right as a download starts can get lost, so ask again.
  if (l.state !== 'run' || !loads.includes(l)) return invoke('halt');
  const t = Date.now(), more = got > l.got;
  l.marks = l.marks.filter(m => t - m[0] < 20000);
  if (more) l.marks.push([t, got]);
  Object.assign(l, { got, size });
  if (page === 'Downloads') put($('#main'), view.Downloads());
}

// ---- Drawing ----
// How fast it came in lately, in bytes a second. GameBanana sends about a megabyte at a time with pauses between, so this looks at the moments more arrived.
function pace({ marks: m }) { const a = m[0], b = m.at(-1); return m.length > 2 ? (b[1] - a[1]) / (b[0] - a[0]) * 1000 : 0; }
const timeLeft = s => s < 60 ? `${s < 2 ? '1 second' : `${Math.ceil(s)} seconds`} left` : `${s < 90 ? '1 minute' : `${Math.round(s / 60)} minutes`} left`;
const part = l => l.size ? Math.min(1, l.got / l.size) : 0, sofar = l => `${Math.floor(part(l) * 100)}%`;
const WORDS = {
  wait: l => l.got ? `Waiting at ${sofar(l)}` : 'Waiting',
  run: l => { const v = pace(l); return !l.got ? 'Starting…' : [sofar(l), `${size(l.got)} of ${size(l.size)}`, v && `${size(v)}/s`, v && timeLeft((l.size - l.got) / v)].filter(Boolean).join(' · '); },
  held: l => `Paused at ${sofar(l)}`, ready: l => l.blocked ? 'Downloaded. It’s installed once you close Deadlock.' : 'Downloaded. Waiting to be installed.', put: () => 'Installing…',
  done: l => landed(l) ? 'Installed' : 'Installed, and deleted since', fail: l => l.error,
};
function loadRow(l) {
  const m = l.state === 'done' && landed(l), b = (act, words, cls = '') => `<button class="btn ${cls}" data-do="${act}" data-v="${l.n}" aria-label="${words} ${esc(l.name)}">${words}</button>`;
  const acts = { wait: b('loaddrop', 'Cancel'), run: b('loadhold', 'Pause') + b('loaddrop', 'Cancel'), held: b('loadgo', 'Resume', 'main') + b('loaddrop', 'Cancel'), ready: b('loaddrop', 'Cancel'), fail: b('loadgo', 'Retry', 'main') + b('loaddrop', 'Remove') }[l.state]
    || (m ? `${options(m, 'Choose options ')}<button class="btn" data-do="modopen" data-v="${esc(m.id)}" aria-label="Open ${esc(m.name)}">Open mod</button>` : '');
  return `<div class="mod load ${l.state}">${pic(l.pic, l.hidden, l.sound)}<div><b title="${esc(l.name)}">${esc(l.name)}</b>${l.what ? `<small>${esc(l.what)}</small>` : ''}${l.state === 'run' || l.state === 'held' || l.state === 'wait' && l.got ? `<progress max="1" value="${part(l)}" aria-label="${esc(l.name)}"></progress>` : ''}<small class="${l.state === 'fail' ? 'warn' : ''}">${esc(WORDS[l.state](l))}</small></div><div class="b">${acts}</div></div>`;
}
modPages.Downloads = () => head('Downloads', `Mods on their way from GameBanana.${loads.some(pending) ? ' Closing Aimlock stops them.' : ''}`, `<button class="btn" data-do="loadclear" ${loads.some(l => l.state === 'done') ? '' : 'disabled'}>Clear finished</button>`)
  + (loads.length ? `<div class="box rows">${loads.map(loadRow).join('')}</div>` : '<div class="box"><p>Nothing here yet. Mods you install from the Store show up here.</p><div class="btns"><button class="btn" data-do="go" data-v="Store">Open the Store</button></div></div>');
// The button for a mod with something newer on GameBanana.
const updateButton = (m, cls, i = '') => !(m.id in fresh) ? '' : loads.some(l => pending(l) && m.parts.some(p => p.id === l.old)) ? `<button class="${cls}" data-do="go" data-v="Downloads">${i}Downloading</button>` : `<button class="${cls}" data-do="update" data-v="${esc(m.id)}">${i}Update</button>`;

const loadAt = n => loads.find(l => l.n === +n);
Object.assign(modActs, {
  loadhold: n => { const l = loadAt(n); if (l.state !== 'run') return; l.state = 'held'; note = null; render(); return invoke('halt'); },
  loadgo: n => { loadAt(n).state = 'wait'; note = null; render(); return pull(); },
  loaddrop: n => { const [l] = loads.splice(loads.indexOf(loadAt(n)), 1); note = null; render(); return invoke(l === inbound ? 'halt' : 'discard', one(l)); },
  loadclear: () => { for (let i = loads.length; i--;) if (loads[i].state === 'done') loads.splice(i, 1); render(); },
});
