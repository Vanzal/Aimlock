// The skin editor. It keeps what the user changed until they save; `src/skin.rs` reads the files and makes the new mod.
'use strict';
const ASIS = () => ({ hue: 0, strength: 1, brightness: 1 });
// The hero, the mod it starts from ('' is the game's own look), and what can be changed there.
const skin = { hero: '', from: '', parts: null, error: '', name: '', group: '', q: '', page: 1, tab: 'Colours' };
let edits = noEdits();
// Pictures for the canvases by file or portrait, a switch that waits for a yes, and the id of the mod just saved, or 'file'.
let shots = new Map(), leaving = null, saved = '', opened = 0;
const SOUNDS = 12;

function noEdits() { return { body: ASIS(), weapon: ASIS(), pictures: {}, sounds: {} }; }
const still0 = a => a.hue === 0 && a.strength === 1 && a.brightness === 1;
const edited = () => !still0(edits.body) || !still0(edits.weapon) || Object.keys(edits.pictures).length + Object.keys(edits.sounds).length > 0;
const unsaved = () => !saved && edited();
const place0 = () => ({ hero: skin.hero, source: skin.from || null });
// Your own look isn't a skin, and Apply makes it anew each time.
const bases = h => (lib?.list || []).filter(m => m.id !== 'look' && m.heroes.includes(h));

async function openSkin(hero, from) {
  const me = ++opened;
  Object.assign(skin, { hero, from, parts: null, error: '', q: '', page: 1 });
  edits = noEdits(); shots = new Map(); leaving = null; saved = '';
  render();
  let p;
  try { p = await invoke('skin_open', { hero, source: from || null }); } catch (e) { if (me === opened) { skin.error = String(e); render(); } return; }
  if (me !== opened) return;
  skin.parts = p; render();
  for (const what of [...flats('Body'), ...flats('Weapon')].map(t => t.file).concat(p.pictures.map(x => x.id))) {
    try { const s = shot(await invoke('skin_picture', { ...place0(), what, png: null })); if (me !== opened) return; if (!shots.has(what)) shots.set(what, s); } catch { if (me !== opened) return; }
    drawSkin();
  }
}
// Asks first if there's something to lose.
function switchSkin(hero, from) {
  if (hero === skin.hero && from === skin.from) { leaving = null; return render(); }
  if (!unsaved()) return openSkin(hero, from);
  leaving = [hero, from]; render(); $('[data-do=skinleave]')?.focus();
}
const shot = b => { const v = new DataView(b); return { w: v.getUint16(0, true), h: v.getUint16(2, true), px: new Uint8ClampedArray(b, 4) }; };
// The first few textures of a side. The hero's own come before those that only abilities show.
const flats = side => { const l = skin.parts.paints.filter(t => t.side === side), own = l.filter(t => t.main); return (own.length ? own : l).slice(0, side === 'Body' ? 6 : 3); };

// ---- Drawing ----
// The same sums as `Adjust::apply` in `src/tex.rs`. Change both together, or the preview lies.
function recolour(px, out, { hue, strength, brightness }) {
  for (let i = 0; i < px.length; i += 4) {
    let r = px[i] / 255, g = px[i + 1] / 255, b = px[i + 2] / 255;
    const hi = Math.max(r, g, b), d = hi - Math.min(r, g, b);
    if (d > 0 && hue) {
      const h = ((hi === r ? (g - b) / d : hi === g ? (b - r) / d + 2 : (r - g) / d + 4) + hue / 60 + 12) % 6;
      const f = n => { const k = (n + h) % 6; return hi - d * Math.max(0, Math.min(k, 4 - k, 1)); };
      r = f(5); g = f(3); b = f(1);
    }
    const l = r * 0.2125 + g * 0.7154 + b * 0.0721, end = x => (l + (x - l) * strength) * brightness * 255;
    out[i] = end(r); out[i + 1] = end(g); out[i + 2] = end(b); out[i + 3] = 255;
  }
}
function drawSkin() {
  for (const cv of document.querySelectorAll('canvas[data-shot]')) {
    const s = shots.get(cv.dataset.shot), side = cv.dataset.side, a = side && edits[side], key = a ? Object.values(a).join() : '';
    if (cv.shot === s && cv.how === key) continue;
    cv.shot = s; cv.how = key;
    if (!s) { cv.width = cv.width; continue; }
    if (cv.width !== s.w || cv.height !== s.h) { cv.width = s.w; cv.height = s.h; }
    const img = new ImageData(s.w, s.h);
    // Alpha isn't about seeing through on most surfaces, so the flat ones are drawn solid.
    if (a) recolour(s.px, img.data, a); else img.data.set(s.px);
    cv.getContext('2d').putImageData(img, 0, 0);
  }
}
const percent = v => Math.round(v * 100);
function paintBox(side, name) {
  const k = side.toLowerCase(), a = edits[k];
  if (!skin.parts.paints.some(t => t.side === side)) return `<div class="box"><h3>${name}</h3><p>${side === 'Weapon' ? `${esc(heroName(skin.hero))} has no separate weapon texture here. If the weapon is painted together with the body, it follows the body’s colours.` : 'Nothing here can be recoloured.'}</p></div>`;
  return `<div class="box"><div class="row"><h3>${name}</h3><button class="btn" data-do="skinreset" data-v="${k}" aria-label="Reset ${name.toLowerCase()}" ${still0(a) ? 'disabled' : ''}>Reset</button></div>${slider('Hue', `skin-${k}-hue`, a.hue, -180, 180, '°')}${slider('Strength', `skin-${k}-strength`, percent(a.strength), 0, 200, '%')}${slider('Brightness', `skin-${k}-brightness`, percent(a.brightness), 0, 200, '%')}</div>`;
}
const flatView = (side, name) => { const l = flats(side); return l.length ? `<h4>${name}</h4><div class="flats">${l.map((t, i) => `<canvas data-shot="${esc(t.file)}" data-side="${side.toLowerCase()}" role="img" aria-label="${name} surface ${i + 1}"></canvas>`).join('')}</div>` : ''; };
function pictureBox() {
  const l = skin.parts.pictures;
  return l.length ? `<div class="box"><h3>Pictures</h3><p>Pick a PNG for any of them. It’s cut to fit, and see-through parts stay see-through.</p><div class="cardpics">${l.map(p => { const own = edits.pictures[p.id]; return `<div><canvas data-shot="${p.id}${own ? ' own' : ''}" role="img" aria-label="${p.name}"></canvas><b>${p.name}</b><small title="${esc(own || '')}">${own ? esc(own.split(/[\\/]/).pop()) : `${+p.width} × ${+p.height}`}</small><div class="b"><button class="btn" data-do="skinpic" data-v="${p.id}" aria-label="Choose ${p.name.toLowerCase()}">Choose…</button>${own ? `<button class="btn sq" data-do="skinunpic" data-v="${p.id}" aria-label="Clear ${p.name.toLowerCase()}" title="Clear">${icon('shut')}</button>` : ''}</div></div>`; }).join('')}</div></div>` : '';
}
function soundList() {
  const q = skin.q.trim().toLowerCase();
  return skin.parts.sounds.filter(([id, name, gun]) => (skin.group === 'own' ? id in edits.sounds : !skin.group || (skin.group === 'gun') === gun) && (!q || q.split(/\s+/).every(w => name.toLowerCase().includes(w))));
}
function soundRow([id, name, gun, n]) {
  const h = edits.sounds[id], v = `data-v="${esc(id)}"`, i = skin.parts.sounds.findIndex(s => s[0] === id);
  return `<div class="mod file sound"><div><b title="${esc(name)}">${esc(name)}</b><small>${[gun ? 'Weapon' : 'Ability', n > 1 && `${+n} versions, replaced together`, h && `now ${esc(fileOf(h))}`].filter(Boolean).join(' · ')}</small></div>
<div class="b"><button class="btn" data-do="skinlisten" ${v} aria-label="Listen to ${esc(name)}">Listen</button><button class="btn" data-do="skinsound" ${v} aria-label="Choose a sound for ${esc(name)}">Choose…</button>${h ? `<button class="btn sq" data-do="skinunsound" ${v} aria-label="Clear ${esc(name)}" title="Clear">${icon('shut')}</button>` : ''}</div>
${h ? `<div class="more">${pct('Volume', `skinhit-${i}-volume`, h.volume, 200)}${slider('Pitch', `skinhit-${i}-pitch`, h.pitch, -12, 12, ' st')}${toggle('Trim silence', 'skintrim', h.trim, `${v} title="Cuts quiet time at the start"`)}</div>` : ''}</div>`;
}
function soundBox() {
  const all = skin.parts.sounds, l = soundList(), pages = Math.max(1, Math.ceil(l.length / SOUNDS)), at = Math.min(skin.page, pages), n = Object.keys(edits.sounds).length;
  if (!all.length) return '';
  return `<div class="box"><h3>Sounds</h3><p>Weapon and ability sounds. Use your own OGG, WAV or MP3 files, up to 10 seconds. Sounds the game repeats without a break aren’t listed.</p>
<div class="row above2"><input type="text" id="skinfind" data-in="skinfind" value="${esc(skin.q)}" placeholder="Search sounds" aria-label="Search sounds" maxlength="60" spellcheck="false">${choice('skingroup', 'Kind of sound', [['', 'All sounds'], ['gun', 'Weapon'], ['power', 'Abilities'], ['own', `Changed (${n})`]], skin.group)}</div>
${l.slice((at - 1) * SOUNDS, at * SOUNDS).map(soundRow).join('') || `<p>${skin.group === 'own' && !n ? 'You haven’t changed any sounds yet.' : 'Nothing found. Try fewer or other words.'}</p>`}
${pages > 1 ? `<div class="row pages"><button class="btn" data-do="skinturn" data-v="${at - 1}" ${at > 1 ? '' : 'disabled'}>Previous</button><span class="quiet">Page ${at} of ${pages}</span><button class="btn" data-do="skinturn" data-v="${at + 1}" ${at < pages ? '' : 'disabled'}>Next</button></div>` : ''}</div>`;
}
function savePane() {
  const ready = edited() && !st.busy, m = saved && lib?.list.find(m => m.id === saved), own = m ? skins(skin.hero) : [];
  // What loads before it and can be moved. Locked packs can't, so "Wear it" wouldn't help there.
  const over = m ? m.loses.map(([id]) => lib.list.find(x => x.id === id)).filter(x => !x.owner) : [], worn = !over.length && own.every(x => isOn(x) === (x === m));
  return `<div class="keep"><input type="text" id="skinname" data-in="skinname" value="${esc(skin.name)}" placeholder="Name of the new skin" aria-label="Name of the new skin" maxlength="80" spellcheck="false">
<button class="btn main" data-do="skinsave" ${ready && skin.name.trim() ? '' : 'disabled'}>Save as a new mod</button><button class="btn" data-do="skinfile" ${ready ? '' : 'disabled'}>Save to a file…</button>
${m ? `<p class="ok">Saved as ${esc(m.name)}.${own.includes(m) && worn ? ` ${esc(heroName(skin.hero))} wears it now.` : ''}</p>${own.includes(m) && over.length ? `<p class="warn">${esc(listed(over.map(x => x.name)))} still ${over.length > 1 ? 'cover' : 'covers'} part of it. “Wear it” puts it in front.</p>` : ''}${own.includes(m) && !worn ? `<button class="btn" data-do="skinwear" ${st.busy ? 'disabled' : ''}>Wear it</button>` : ''}<button class="btn" data-do="go" data-v="Mods library">Open Mods library</button>` : `<p>${edited() ? 'The skin you started from stays as it is.' : 'Change something to save it.'}</p>`}</div>`;
}
modPages['Skin editor'] = () => {
  requestAnimationFrame(drawSkin);
  const top = head('Skin editor', 'Make your own version of a hero’s look and save it as a new mod. Only you see it.');
  if (!st.heroes.length) return `${top}<p class="sub">Heroes appear here once Deadlock is found.</p>`;
  const name = heroName(skin.hero), p = skin.parts, from = [['', 'The game’s own look'], ...bases(skin.hero).map(m => [m.id, m.name])];
  const start = `<div class="box from"><label><span>Hero</span>${heroPick('skinhero', st.heroes, skin.hero)}</label><label><span>Start from</span>${withIcon('Mods library', choice('skinfrom', 'Start from', from, skin.from))}</label>
${leaving ? `<div class="ask"><p class="warn">You haven’t saved your changes to ${esc(name)}. Switching drops them.</p><div class="b"><button class="btn bad" data-do="skinleave">Drop changes</button><button class="btn" data-do="skinstay">Keep editing</button></div></div>` : ''}</div>`;
  if (skin.error) return top + start + failedBox(skin.error, 'skinagain');
  if (!p) return `${top}${start}<p class="sub">Reading ${esc(name)}’s files…</p>`;
  const benches = [['Colours', 'Colours', 'Heroes'], ...p.pictures.length ? [['Pictures', 'Pictures', 'Picture']] : [], ...p.sounds.length ? [['Sounds', 'Sounds', 'Sounds']] : []], tab = benches.some(b => b[0] === skin.tab) ? skin.tab : 'Colours';
  const notes = [p.shared.length && `Some parts are shared with ${esc(listed(p.shared))} and keep their colours.`, p.moulded && 'Some parts have their colours in the model itself. Only their brightness changes.'].filter(Boolean);
  return `${top}${start}<div class="bench"><div class="${st.busy ? 'off' : ''}" ${st.busy ? 'inert' : ''}>${segs('skintab', benches, tab, 'What to change')}${tab === 'Pictures' ? pictureBox() : tab === 'Sounds' ? soundBox() : `${paintBox('Body', 'Body colours')}${paintBox('Weapon', 'Weapon colours')}${notes.length ? `<p class="sub">${notes.join(' ')}</p>` : ''}`}</div>
<div class="stage skinview">${flatView('Body', 'Body')}${flatView('Weapon', 'Weapon')}<p>The painted surfaces laid flat, not the hero as seen in the game.</p></div>
<div class="box props"><h3>Your skin</h3>${savePane()}</div></div>`;
};

// ---- Input ----
async function pickPicture(id) {
  note = null; shell();
  const me = opened, png = await invoke('choose_picture');
  if (!png || me !== opened) return;
  const s = shot(await invoke('skin_picture', { ...place0(), what: id, png }));
  if (me !== opened) return;
  edits.pictures[id] = png; shots.set(`${id} own`, s); saved = ''; render();
}
async function pickSound(id) {
  note = null; shell();
  const me = opened, path = await invoke('choose_sound');
  if (!path || me !== opened) return;
  const hit = { volume: 1, pitch: 0, trim: true, ...edits.sounds[id], path };
  await invoke('check_sound', { hit });
  if (me !== opened) return;
  edits.sounds[id] = hit; saved = ''; render();
}
async function saveSkin(file) {
  const me = opened, hero = skin.hero, id = await invoke('skin_save', { ...place0(), edits, name: skin.name, file });
  // Nothing comes back when the user closed the file window.
  if (id === null) return;
  if (!id) { if (me === opened) saved = 'file'; return render(); }
  const done = note;
  await mods();
  // Put on at once, like one from the Store, or the skin it was made from would cover it.
  if (skins(hero).some(m => m.id === id)) await wear([hero], [id]);
  note ??= done;
  if (me === opened) saved = id;
  render();
}
Object.assign(enter, {
  'Skin editor': () => {
    if (!st.heroes.length) return;
    if (!lib) mods();
    const hero = st.heroes.some(h => h[0] === skin.hero) ? skin.hero : slot || st.heroes[0][0];
    if (hero !== skin.hero) return openSkin(hero, '');
    // The mod it started from may have been deleted on another page.
    if (skin.from && lib && !bases(hero).some(m => m.id === skin.from)) { say('The skin you started from isn’t in your library any more.', 'warn'); return openSkin(hero, ''); }
    if (!skin.parts && !skin.error) return openSkin(hero, skin.from);
  },
});
Object.assign(typed, {
  skinhero: v => switchSkin(v, ''), skinfrom: v => switchSkin(skin.hero, v),
  skinname: v => { skin.name = v; render(); }, skinfind: v => { skin.q = v; skin.page = 1; render(); }, skingroup: v => { skin.group = v; skin.page = 1; render(); },
});
for (const side of ['body', 'weapon']) for (const k of ['hue', 'strength', 'brightness']) typed[`skin-${side}-${k}`] = v => { edits[side][k] = k === 'hue' ? +v : v / 100; saved = ''; render(); };
document.addEventListener('input', e => {
  const m = /^skinhit-(\d+)-(volume|pitch)$/.exec(e.target.dataset?.in), h = m && edits.sounds[skin.parts.sounds[m[1]][0]];
  if (!h) return;
  // The page's own handler comes next and would take this for one of its settings.
  e.stopImmediatePropagation();
  h[m[2]] = m[2] === 'volume' ? e.target.value / 100 : +e.target.value; saved = ''; render();
});
Object.assign(modActs, {
  skintab: v => { skin.tab = v; render(); },
  skinleave: () => openSkin(...leaving), skinstay: () => { leaving = null; render(); }, skinagain: () => openSkin(skin.hero, skin.from),
  skinreset: v => { edits[v] = ASIS(); saved = ''; render(); }, skinturn: v => { skin.page = +v; render(); },
  skinpic: pickPicture, skinunpic: v => { delete edits.pictures[v]; saved = ''; render(); },
  skinsound: pickSound, skinunsound: v => { delete edits.sounds[v]; saved = ''; render(); }, skintrim: v => { edits.sounds[v].trim = !edits.sounds[v].trim; saved = ''; render(); },
  skinlisten: v => edits.sounds[v] ? invoke('play', { hit: edits.sounds[v] }) : invoke('skin_listen', { ...place0(), what: v }),
  skinsave: () => saveSkin(false), skinfile: () => saveSkin(true), skinwear: () => wear([skin.hero], [saved]),
});
