// The pages. They hold the settings and send every change to `src/main.rs`, which saves them and does the real work.
'use strict';
const { invoke } = window.__TAURI__.core, { listen } = window.__TAURI__.event;
const $ = q => document.querySelector(q);
const esc = s => String(s).replace(/[&<>"']/g, c => `&#${c.charCodeAt(0)};`);

// The window's own colours. They live in style.css and only this PC remembers the choice.
const THEMES = ['Midnight', 'Ember', 'Jade', 'Rose', 'Graphite'];
const dye = t => { document.documentElement.dataset.theme = THEMES.includes(t) ? t : THEMES[0]; };
dye(localStorage.theme);

// Hero colour in the sketch when heroes aren't recoloured.
const PLAIN = [142, 112, 92];
const SWATCHES = [[0, 255, 0], [255, 0, 0], [0, 140, 255], [255, 255, 0], [255, 0, 255], [0, 255, 255], [255, 128, 0], [255, 255, 255], [128, 255, 0], [255, 0, 110], [120, 60, 255], [0, 255, 150], [255, 200, 120], [160, 160, 170], [90, 20, 30], [15, 15, 18]];
const SKIES = [['Game', 'Game default'], ['PitchBlack', 'Pitch black'], ['Custom', 'Custom']];
const HITS = [['head', 'Headshot'], ['body', 'Body shot'], ['kill', 'Killing blow']];
const PAGES = [['General', ['Home', 'Settings']], ['Mods', ['Hero skins', 'Skin editor', 'Store', 'Mods library']], ['Looks', ['Heroes', 'Comp mode', 'Map and sky', 'Texture detail']], ['Aim and sound', ['Crosshair', 'Sounds']], ['Play', ['Performance', 'Stats']], ['Pack', ['Pack and game folder']]];
const ICONS = {
  Home: 'M3 8.5L9 3l6 5.5V15H3zM7.5 15v-4h3v4', Heroes: 'M9 2c3 5 5 7 5 9.5a5 5 0 0 1-10 0C4 9 6 7 9 2z', 'Comp mode': 'M9 2v14M9 2a7 7 0 0 1 0 14M9 2a7 7 0 0 0 0 14',
  'Map and sky': 'M2 15V8l4-2v9M6 15V3l5 2v10M11 15V8l5 2v5zM1 15h16', 'Texture detail': 'M2 3h14v12H2zM2 7h14M2 11h14M7 3v4M11 7v4M6 11v4', Crosshair: 'M9 2v4M9 12v4M2 9h4M12 9h4M9 8.9v.2',
  Sounds: 'M3 7v4h3l4 3V4L6 7zM13 6.5a4 4 0 0 1 0 5M15 4.5a7 7 0 0 1 0 9', 'Pack and game folder': 'M2 5h5l2 2h7v8H2z', Settings: 'M2 5h7M13 5h3M11 3v4M2 13h3M9 13h7M7 11v4',
  'Mods library': 'M9 2l6 3.5v7L9 16l-6-3.500v-7zM3 5.500L9 9l6-3.500M9 9v7', up: 'M4 11l5-5 5 5', Store: 'M3 7l1.500-4h9L15 7M3 7h12v8H3zM7 15v-4h4v4', 'Hero skins': 'M6 3l3 2 3-2 4 3-2 3-1.500-1v7h-7V8L4 9 2 6z', down: 'M4 7l5 5 5-5',
  Performance: 'M3.700 14.500a7.500 7.500 0 1 1 10.600 0M9 9.500L12 6', Stats: 'M2 15.500h14M4 13V9M9 13V3M14 13V6',
  bin: 'M3 5h12M7 5V3h4v2M4.500 5l.7 10h7.600l.7-10M7.500 8v4M10.500 8v4', Cards: 'M3 3h5v5H3zM10 3h5v5h-5zM3 10h5v5H3zM10 10h5v5h-5z', List: 'M3 3.500h3v3H3zM3 11.500h3v3H3zM9 5h6M9 13h6',
  'Skin editor': 'M3 15l1-4 8-8 3 3-8 8zM10 5l3 3',
  warn: 'M9 2l7.5 13.5h-15zM9 7v4M9 13.4v.1', ok: 'M3.5 9.5l3.5 3.500 7.500-8', plain: 'M9 8v5M9 5v.1M9 1.500a7.500 7.500 0 1 0 .01 0', shut: 'M4 4l10 10M14 4L4 14',
};
const icon = n => `<svg class="i" viewBox="0 0 18 18" aria-hidden="true"><path d="${ICONS[n]}"/></svg>`;

let cfg, info, aim;
let st = { count: 0, game: null, heroes: [], installed: null, clashes: [], busy: null, same: false, empty: true, hidden: false };
let page = 'Home', shown = null, slot = null, note = null, seen = false, preset = '';
// The crosshair's last visible outline strength, for when a hidden part comes back.
let edge = 0.8;
// The colour field's position for each picker. Greys and black would lose it otherwise.
const hsv = {};

// ---- Colours ----
const hex = c => '#' + c.map(v => v.toString(16).padStart(2, '0')).join('').toUpperCase();
function parseHex(s) {
  s = s.trim().replace(/^#/, '');
  if (/^[0-9a-f]{3}$/i.test(s)) s = s.replace(/./g, '$&$&');
  return /^[0-9a-f]{6}$/i.test(s) ? [0, 2, 4].map(i => parseInt(s.slice(i, i + 2), 16)) : null;
}
const same = (a, b) => a.every((v, i) => v === b[i]);
function toRgb([h, s, v]) { const f = n => { const k = (n + h / 60) % 6; return Math.round(255 * (v - v * s * Math.max(0, Math.min(k, 4 - k, 1)))); }; return [f(5), f(3), f(1)]; }
function toHsv(c) {
  const [r, g, b] = c.map(v => v / 255), v = Math.max(r, g, b), d = v - Math.min(r, g, b);
  const h = d === 0 ? 0 : v === r ? ((g - b) / d + 6) % 6 : v === g ? (b - r) / d + 2 : (r - g) / d + 4;
  return [h * 60, v && d / v, v];
}
function place(k) {
  const c = colourOf(k), old = hsv[k];
  if (old && same(toRgb(old), c)) return old;
  const n = toHsv(c);
  if (old && (n[1] === 0 || n[2] === 0)) n[0] = old[0];
  return hsv[k] = n;
}
const paints = () => cfg.recolour || cfg.comp !== 'Off';
const heroColour = () => slot && cfg.heroes[slot] || cfg.colour;
const isPlain = id => cfg.plain.includes(id);
// Puts a hero back in step with the others.
const follow = id => { delete cfg.heroes[id]; cfg.plain = cfg.plain.filter(p => p !== id); };
const mapOf = id => id === 'Custom' ? cfg.map_custom : info.maps.find(m => m[0] === id)[2];
const skyOf = id => ({ Game: null, PitchBlack: [0, 0, 0], Custom: cfg.sky_custom })[id];
const colourOf = k => ({ hero: heroColour(), map: cfg.map_custom, sky: cfg.sky_custom, aim: cfg.crosshair.colour })[k];
function setColour(k, c) {
  if (k === 'aim') return editAim('colour', { Colour: c });
  if (k === 'map') cfg.map_custom = c;
  else if (k === 'sky') cfg.sky_custom = c;
  else { cfg.recolour = true; if (slot) { follow(slot); cfg.heroes[slot] = c; } else cfg.colour = c; }
  changed();
}

// ---- Talking to the app ----
let sending = null, unsent = false;
function send() {
  unsent = true;
  return sending ||= (async () => { try { while (unsent) { unsent = false; await invoke('set', { cfg }); } } finally { sending = null; } })();
}
function changed() { send(); render(); }
function say(text, tone = 'plain') { note = { text, tone }; shell(); }
const warn = e => say(String(e), 'warn');

const height = () => Math.round(screen.height * devicePixelRatio), unit = () => screen.height / 1080;
// Crosshair changes go one at a time, and a newer change to the same control replaces one still waiting.
const waiting = new Map();
let aiming = false;
async function editAim(key, edit) {
  if (key) waiting.set(key, edit);
  if (aiming) return;
  aiming = true;
  do {
    const [k, e] = waiting.entries().next().value || [null, null];
    waiting.delete(k);
    const plain = typeof e === 'function';
    const c = { ...cfg.crosshair };
    if (plain) e(c);
    try {
      const r = await invoke('aim', { c, height: height(), edit: plain ? null : e });
      const moved = JSON.stringify(r.c) !== JSON.stringify(cfg.crosshair);
      aim = r; cfg.crosshair = r.c;
      if (r.c.pip_opacity > 0 || r.c.dot_opacity > 0) edge = r.outline;
      if (moved) send();
      if (k === 'paste') say('Crosshair loaded from the code.', 'ok');
    } catch (x) { warn(x); }
  } while (waiting.size);
  aiming = false;
  render();
}
const paste = text => editAim('paste', { Paste: text });

// ---- Pieces ----
const attr = o => esc(JSON.stringify(o));
const card = (draw, name, act, v, on) => `<button data-do="${act}" data-v="${v}" aria-pressed="${on}"><canvas data-draw="${attr(draw)}"></canvas>${esc(name)}</button>`;
// A hero that keeps the game's look.
const NODROP = '<svg class="drop" viewBox="0 0 13 19" aria-hidden="true"><path d="M6.5 1C10 7 12 9 12 12.5a5.5 5.5 0 0 1-11 0C1 9 3 7 6.5 1zM1 18 12 3" fill="none" stroke="var(--muted)" stroke-width="1.4"/></svg>';
const drop = (c, own) => `<svg class="drop" viewBox="0 0 13 19" aria-hidden="true"><path d="M6.5 1C10 7 12 9 12 12.5a5.5 5.5 0 0 1-11 0C1 9 3 7 6.5 1z" fill="${own ? hex(c) : 'none'}" stroke="${own && Math.max(...c) < 70 ? 'var(--muted)' : hex(c)}" stroke-width="1.4"/></svg>`;
const swatches = (k, list) => `<div class="sw ${list.length > 8 ? '' : 'few'}">${list.map(c => `<button data-do="swatch" data-k="${k}" data-v="${hex(c)}" data-bg="${hex(c)}" aria-label="${hex(c)}" title="${hex(c)}" aria-pressed="${same(c, colourOf(k))}"></button>`).join('')}</div>`;
const hexBox = k => `<input type="text" class="hex" id="hex-${k}" data-in="hex" data-k="${k}" value="${hex(colourOf(k))}" maxlength="9" spellcheck="false" aria-label="Colour code">`;
function picker(k) {
  const [h, s, v] = place(k);
  return `<div class="field" data-field="${k}" data-hue="${h}" data-x="${s}" data-y="${1 - v}" tabindex="0" role="slider" aria-label="Strength and brightness" aria-valuenow="${Math.round(v * 100)}" aria-valuetext="${Math.round(s * 100)}% strong, ${Math.round(v * 100)}% bright"><i></i></div>
<input type="range" class="hue" data-in="hue" data-k="${k}" min="0" max="359" value="${Math.round(h) % 360}" aria-label="Hue">`;
}
const customBox = k => `${picker(k)}${swatches(k, SWATCHES)}${hexBox(k)}`;
const slider = (n, id, v, lo, hi, suffix = '') => `<label class="sl"><span>${n}</span><input type="range" data-in="${id}" min="${lo}" max="${hi}" value="${v}"><output>${v}${suffix}</output></label>`;
const pct = (n, id, v, hi = 100) => slider(n, id, Math.round(v * 100), 0, hi, '%');
const toggle = (n, act, on, more = '') => `<button class="tog" role="switch" data-do="${act}" aria-checked="${on}" ${more}><i></i>${n}</button>`;
const chips = () => st.heroes.map(([id, name]) => `<button class="chip" data-do="hero" data-v="${esc(id)}" aria-pressed="${slot === id && page === 'Heroes'}" ${isPlain(id) ? `title="Keeps the game's look" aria-label="${esc(name)}, keeps the game's look"` : ''}>${isPlain(id) ? NODROP : drop(cfg.heroes[id] || cfg.colour, id in cfg.heroes)}${esc(name)}</button>`).join('');
const stage = (words = 'Sketch of your colours, not a game screenshot') => `<div class="stage"><canvas class="live"></canvas><p>${words}</p></div>`;
const fileOf = h => h.path.split(/[\\/]/).pop();
const heroWords = () => { const n = Object.keys(cfg.heroes).length, p = cfg.plain.length; return !paints() ? 'Game default' : n || p ? [hex(cfg.colour), n && `${n} with their own`, p && `${p} left as the game made ${p > 1 ? 'them' : 'it'}`].filter(Boolean).join(', ') : `${hex(cfg.colour)} for everyone`; };
const mapWords = () => cfg.comp !== 'Off' ? 'Picked by comp mode' : cfg.map === 'Custom' ? hex(cfg.map_custom) : info.maps.find(m => m[0] === cfg.map)[1];

// ---- Pages ----
const SET_ASIDE = 'Comp mode picks this. Your own choice comes back when it’s off.';
const view = {
  ...modPages,
  Home() {
    const mine = HITS.filter(([k]) => cfg[k].path).length;
    const words = { Heroes: 'Solid heroes on a plain, pale map.', Full: 'Solid heroes on a plain, pale map with almost no light or shadow.' }[cfg.comp] || (st.empty ? 'Everything looks the way the game made it.' : 'Your own colours, map and sounds.');
    return `<div class="hero"><canvas class="live" data-wide="1"></canvas><div class="t"><h1>Your look</h1><p>${words}</p><button class="btn main" data-do="go" data-v="${cfg.comp === 'Off' ? 'Heroes' : 'Comp mode'}">Change look</button></div><small>Sketch, not a game screenshot</small></div>
<div class="cards">
<button class="card" data-do="go" data-v="Heroes"><canvas class="pic" data-draw="${attr({ ...looks(), hero: paints() ? cfg.colour : PLAIN })}"></canvas><div><b>Heroes</b><span>${heroWords()}</span></div></button>
<button class="card" data-do="go" data-v="Map and sky"><canvas class="pic" data-draw="${attr({ ...looks(), hero: null })}"></canvas><div><b>Map</b><span>${mapWords()}</span></div></button>
<button class="card" data-do="go" data-v="Crosshair"><canvas class="pic" data-draw="${attr({ aim: aim?.parts || [], most: 3 })}"></canvas><div><b>Crosshair</b><span>Copy its code into Deadlock</span></div></button>
<button class="card" data-do="go" data-v="Sounds"><svg class="pic" viewBox="0 0 160 92" aria-hidden="true"><path d="${Array.from({ length: 27 }, (_, i) => { const h = 4 + 30 * Math.exp(-i / 8) * Math.abs(Math.sin(i * 1.7 + 1)); return `M${15 + i * 5} ${46 - h}v${2 * h}`; }).join('')}" stroke="${mine ? 'var(--lav)' : 'color-mix(in srgb, var(--line), var(--muted) 20%)'}" stroke-width="2.5" stroke-linecap="round"/></svg><div><b>Hit sounds</b><span>${mine ? `${mine} of your own` : 'Game default'}</span></div></button>
</div>
${st.heroes.length ? `<div class="row"><h3>Colour by hero</h3><button class="btn" data-do="hero" data-v="">All heroes</button></div><div class="chips">${chips()}</div>` : ''}`;
  },
  Heroes() {
    const name = slot ? (st.heroes.find(h => h[0] === slot) || [0, slot])[1] : 'All heroes', off = paints() ? '' : 'inert';
    return `<div class="row"><h1>Heroes</h1><span class="sp"></span>${toggle('Recolour heroes', 'recolour', paints(), cfg.comp === 'Off' ? '' : 'disabled title="Comp mode colours heroes, except ones you reset."')}</div>
<div class="split"><div class="${off && 'off'}" ${off}><div class="box"><div class="row"><h3>${esc(name)}</h3>${hexBox('hero')}<button class="btn" data-do="random">Random</button></div>
${picker('hero')}${swatches('hero', SWATCHES)}
<b>Your saved colours</b><div class="saved">${cfg.presets.length ? cfg.presets.map(([n, c], i) => `<span><button data-do="preset" data-v="${i}">${drop(c, true)}${esc(n)}</button><button data-do="unsave" data-v="${i}" aria-label="Delete ${esc(n)}" title="Delete">${icon('shut')}</button></span>`).join('') : '<p>None yet. Name the current colour below to keep it.</p>'}</div>
<div class="row"><input type="text" id="preset" data-in="preset" value="${esc(preset)}" placeholder="Colour name" aria-label="Colour name" maxlength="40"><button class="btn" data-do="save" ${preset.trim() ? '' : 'disabled'}>Save colour</button></div></div>
<div class="pin"><h3>Change one hero</h3><p class="sub">${!slot ? 'Pick a hero to give it its own colour, or to reset it to the game\'s look.' : isPlain(slot) ? `${esc(name)} keeps the game's look. Pick a colour to change that.` : slot in cfg.heroes ? `${esc(name)} has its own colour.` : `${esc(name)} has the same colour as everyone.`}</p><div class="btns"><button class="btn" data-do="hero" data-v="" ${slot ? '' : 'disabled'}>Pick for all heroes</button><button class="btn" data-do="reset" title="Back to the game's look" ${slot && !isPlain(slot) ? '' : 'disabled'}>Reset ${slot ? esc(name) : 'hero'}</button><button class="btn" data-do="follow" ${slot && (isPlain(slot) || slot in cfg.heroes) ? '' : 'disabled'}>Same as everyone</button><button class="btn" data-do="followall" ${cfg.plain.length || Object.keys(cfg.heroes).length ? '' : 'disabled'}>One colour for all</button></div></div>
<div class="chips below">${chips() || '<p class="quiet">Heroes appear here once Deadlock is found.</p>'}</div></div>${stage()}</div>`;
  },
  'Comp mode'() {
    const own = { map: mapOf(cfg.map), sky: skyOf(cfg.sky), comp: 'Off', hero: cfg.recolour ? cfg.colour : PLAIN };
    return `<h1>Comp mode</h1><p class="sub">Solid heroes on a plain, pale map, with a black sky and no snow.</p><div class="split"><div class="box"><div class="themes three">${info.comps.map(([id, n]) => card(id === 'Off' ? own : { map: null, sky: [0, 0, 0], comp: id, hero: cfg.colour }, n, 'comp', id, cfg.comp === id)).join('')}</div>
<p>${{ Off: 'Heroes and the map follow your own choices.', Heroes: 'Heroes lose all light and shadow. The map keeps them.', Full: 'Heroes and map lose all light and shadow. Objectives keep theirs.' }[cfg.comp]}</p><div class="btns"><button class="btn" data-do="go" data-v="Heroes">Choose hero colours</button></div></div>${stage()}</div>`;
  },
  'Map and sky'() {
    const own = cfg.comp === 'Off', off = own ? '' : 'inert', box = own ? 'box' : 'box off', map = mapOf(cfg.map), sky = skyOf(cfg.sky);
    return `<h1>Map and sky</h1><p class="sub">${own ? 'Plain colours make heroes easier to see.' : SET_ASIDE}</p><div class="split"><div>
<div class="${box}" ${off}><h3>Map</h3><p>Replaces walls, floors and props with one smooth colour and hides decals.</p><div class="themes">${info.maps.map(([id, n]) => card({ map: mapOf(id), sky }, n, 'map', id, cfg.map === id)).join('')}</div>${own && cfg.map === 'Custom' ? customBox('map') : ''}</div>
<div class="${box}" ${off}><h3>Sky</h3><p>One flat colour. Clouds and distant scenery take the sky colour or disappear.</p><div class="themes three">${SKIES.map(([id, n]) => card({ map, sky: skyOf(id) }, n, 'sky', id, cfg.sky === id)).join('')}</div>${own && cfg.sky === 'Custom' ? customBox('sky') : ''}</div></div>${stage()}</div>`;
  },
  'Texture detail'() {
    const cell = { Game: 1, Light: 2, Medium: 4, Potato: 8, Flat: 64 };
    return `<h1>Texture detail</h1><p class="sub">Smaller textures use less graphics memory. Gains vary by PC.</p><div class="box"><div class="themes five">${info.details.map(([id, n]) => card({ bricks: cell[id] }, n, 'detail', id, cfg.detail === id)).join('')}</div>
<p>${{ Game: 'Textures stay as the game made them.', Light: 'Close to the original. With heroes too, the pack can reach 1.8 GB.', Medium: 'A little blurry up close. With heroes too, the pack can reach 600 MB.', Potato: 'Clearly blurry up close. With heroes too, the pack can reach 200 MB.', Flat: 'Walls and floors become soft plain colours. Signs, fences and heroes keep a blurry picture.' }[cfg.detail]}</p>
<div class="btns">${toggle('Heroes too', 'detailheroes', cfg.detail_heroes, cfg.detail === 'Game' ? 'disabled' : '')}</div></div>`;
  },
  Crosshair() {
    if (!aim) return '<h1>Crosshair</h1>';
    const c = cfg.crosshair;
    return `<h1>Crosshair</h1><p class="sub">Design it here, then copy its code into Deadlock. Apply doesn’t change your crosshair.</p><div class="split"><div>
<div class="box"><div class="zoom"><canvas data-draw="${attr({ aim: aim.parts, most: 6, zoom: 1 })}"></canvas><span></span></div>
<div class="btns"><button class="btn main" data-do="copy">Copy code</button><button class="btn" data-do="paste">Paste a code</button></div><p>In Deadlock, open Settings, Game, Reticle, then “Paste &amp; apply code”.</p></div>
<div class="box"><h3>Start from</h3><div class="themes three">${aim.starters.map(([n, , parts, on], i) => card({ aim: parts, most: 1 }, n, 'starter', i, on)).join('')}</div></div>
<div class="box"><h3>Colour</h3>${swatches('aim', SWATCHES.slice(0, 8))}${hexBox('aim')}</div>
<div class="box"><h3>Lines</h3>${slider('Length', 'pip_height', c.pip_height, 1, 40)}${slider('Thickness', 'pip_width', c.pip_width, 1, 12)}${slider('Gap', 'pip_gap', c.pip_gap, -14, 30)}${pct('Opacity', 'Lines', c.pip_opacity)}</div>
<div class="box"><h3>Dot</h3>${slider('Size', 'dot_size', c.dot_size, 1, 30)}${pct('Opacity', 'Dot', c.dot_opacity)}</div>
<div class="box"><h3>Outline</h3>${pct('Opacity', 'Outline', aim.outline)}</div>
<div class="box">${toggle('Spread when firing', 'spread', !c.pip_gap_static)}<br>${toggle('Keep heroes’ special crosshairs', 'themed', c.themed)}</div></div>${stage('The crosshair here is as large as in the game')}</div>`;
  },
  Sounds() {
    const g = Math.round(cfg.gun * 100);
    return `<h1>Sounds</h1><p class="sub">Use your own OGG, WAV or MP3 files, and turn guns down.</p>
<div class="box"><h3>Gun volume</h3>${slider(g === 0 ? 'Silent' : g === 100 ? 'Unchanged' : 'Quieter', 'gun', g, 0, 100, '%')}<p>Firing sounds for every hero, yours and everyone else’s. Reloads stay as they are.</p></div>
${HITS.map(([k, n]) => { const h = cfg[k], has = !!h.path; return `<div class="box hit"><b>${n}</b><span class="${has ? '' : 'quiet'}" title="${esc(h.path)}">${has ? esc(fileOf(h)) : 'Game default'}</span><div class="b"><button class="btn" data-do="choose" data-v="${k}">Choose…</button><button class="btn" data-do="listen" data-v="${k}" ${has ? '' : 'disabled'}>Play</button><button class="btn" data-do="clear" data-v="${k}" ${has ? '' : 'disabled'}>Clear</button></div>
${has ? `<div class="more">${pct('Volume', `volume-${k}`, h.volume, 200)}${slider('Pitch', `pitch-${k}`, h.pitch, -12, 12, ' st')}${toggle('Trim silence', 'trim', h.trim, `data-v="${k}" title="Cuts quiet time at the start so the sound plays right on the hit"`)}</div>` : ''}</div>`; }).join('')}
<p class="quiet">Sounds longer than 10 seconds are cut.</p>`;
  },
  'Pack and game folder'() {
    const file = h => h.path ? `${fileOf(h)} (${Math.round(h.volume * 100)}%${h.pitch ? `, ${h.pitch > 0 ? '+' : ''}${h.pitch} st` : ''})` : 'Game default', g = Math.round(cfg.gun * 100), free = st.game && !st.busy;
    const rows = [['Comp mode', info.comps.find(c => c[0] === cfg.comp)[1]], ['Heroes', heroWords()], ['Map', mapWords()], ['Sky', cfg.comp !== 'Off' ? 'Picked by comp mode' : cfg.sky === 'Custom' ? hex(cfg.sky_custom) : SKIES.find(s => s[0] === cfg.sky)[1]],
      ['Texture detail', info.details.find(d => d[0] === cfg.detail)[1] + (cfg.detail !== 'Game' && cfg.detail_heroes ? ', heroes too' : '')], ['Guns', g === 0 ? 'Silent' : g === 100 ? 'Unchanged' : `${g}%`], ...HITS.map(([k, n]) => [n, file(cfg[k])]), ['Installed as', st.installed || 'Not installed']];
    return `<h1>Pack and game folder</h1><p class="sub">Aimlock puts everything into one pack in Deadlock’s addons folder.</p>
<div class="box"><h3>Your setup</h3><dl>${rows.map(([k, v]) => `<dt>${k}</dt><dd title="${esc(v)}">${esc(v)}</dd>`).join('')}</dl><div class="btns"><button class="btn" data-do="saveas" ${free && !st.empty ? '' : 'disabled'}>Save pack as…</button><button class="btn" data-do="remove" ${free && st.installed ? '' : 'disabled'}>Remove pack</button></div></div>
<div class="box"><h3>Other mods</h3>${!st.installed ? '<p>Checked after you apply.</p>' : !st.clashes.length ? '<p>No other pack changes the same files.</p>' : st.clashes.map(c => `<p class="${c.wins ? 'warn' : ''}">${esc(packName(c.pack))} also changes ${files(c.files)}${c.heroes ? ` (${c.heroes} for heroes)` : ''}. ${c.wins ? 'It loads first, so its version shows.' : 'Aimlock loads first, so your look shows.'}</p>`).join('') + (st.clashes.some(c => c.wins) ? '<p>To see your look instead, move it above the other mod in Mods library, or turn that mod off.</p>' : '') + (st.clashes.some(c => c.wins && c.heroes) ? '<p>If heroes show the wrong colours, turn off hero skins and any option that removes cloth, like the one in CompLock.</p>' : '') + '<div class="btns"><button class="btn" data-do="go" data-v="Mods library">Open Mods library</button></div>'}</div>
<div class="box"><h3>Deadlock folder</h3><p class="path">${esc(st.game || 'Not found')}</p><div class="btns"><button class="btn" data-do="choosegame" ${st.busy ? 'disabled' : ''}>Choose folder…</button><button class="btn" data-do="findgame" ${st.busy ? 'disabled' : ''}>Find automatically</button><button class="btn" data-do="addons" ${st.game ? '' : 'disabled'}>Open addons</button></div></div>`;
  },
  Settings() {
    return `<h1>Settings</h1><p class="sub">These only change Aimlock’s window, not Deadlock.</p>
<div class="box"><h3>Window colours</h3><div class="chips below">${THEMES.map(t => `<button class="chip" data-do="theme" data-v="${t}" data-theme="${t}" aria-pressed="${document.documentElement.dataset.theme === t}"><i></i>${t}</button>`).join('')}</div></div>
<div class="box"><h3>Sensitive pictures</h3><p>Some authors mark their mod’s pictures as sensitive, often for nudity. Turning this on shows them in the Store, Hero skins and Mods library, and gets the missing ones from GameBanana.</p>${bareSwitch()}</div>
<div class="box"><h3>About</h3><p>Aimlock ${info.version}. Not affiliated with Valve. Valve doesn’t officially support Deadlock mods, so use them at your own risk.</p><p>This window’s style was inspired by Deadlock Mod Manager. None of its code or artwork is used here.</p></div>`;
  },
};
const pad = n => String(n).padStart(2, '0'), files = n => n === 1 ? '1 file' : `${n} files`;

// ---- Drawing ----
// Makes `a`'s contents match `b`'s while keeping the elements, so focus, scrolling and a slider being dragged survive.
function morph(a, b) {
  const x = [...a.childNodes], y = [...b.childNodes];
  y.forEach((n, i) => {
    const o = x[i];
    if (!o) return a.append(n);
    if (o.nodeName !== n.nodeName) return o.replaceWith(n);
    if (n.nodeType !== 1) { if (o.data !== n.data) o.data = n.data; return; }
    const kept = n.nodeName === 'CANVAS' ? ['style', 'width', 'height'] : ['style', 'open'];
    for (const { name } of [...o.attributes]) if (!n.hasAttribute(name) && !kept.includes(name)) o.removeAttribute(name);
    for (const { name, value } of n.attributes) if (o.getAttribute(name) !== value) o.setAttribute(name, value);
    if (n.nodeName === 'INPUT' && (n.type === 'range' || o !== document.activeElement) && o.value !== n.value) o.value = n.value;
    morph(o, n);
    if (n.nodeName === 'SELECT' && o.value !== n.value) o.value = n.value;
  });
  x.slice(y.length).forEach(n => n.remove());
}
function put(el, html) { const t = document.createElement('div'); t.innerHTML = html; morph(el, t); }

const looks = () => cfg.comp === 'Off' ? { map: mapOf(cfg.map), sky: skyOf(cfg.sky), comp: 'Off' } : { map: null, sky: [0, 0, 0], comp: cfg.comp };
let look = null, last = 0, running = false;
const still = matchMedia('(prefers-reduced-motion: reduce)');
function tick(now) {
  const to = makeLook({ ...looks(), hero: !paints() ? PLAIN : page !== 'Heroes' ? cfg.colour : slot && isPlain(slot) ? PLAIN : heroColour() });
  look ||= structuredClone(to);
  running = easeLook(look, to, still.matches ? 1 : 1 - Math.exp(-14 * Math.min((now - last) / 1000, 0.05)));
  last = now;
  // The game's own crosshair is only worth showing on its own page.
  const own = aim && (page === 'Crosshair' || !aim.starters.at(-1)[3]);
  for (const cv of document.querySelectorAll('canvas.live')) drawStage(cv, look, !!cv.dataset.wide, own ? aim.parts : null, unit());
  if (running) requestAnimationFrame(tick);
}
function paint() {
  for (const e of document.querySelectorAll('[data-bg]')) e.style.background = e.dataset.bg;
  for (const e of document.querySelectorAll('input[type=range]:not(.hue)')) e.style.setProperty('--at', `${(e.value - e.min) / (e.max - e.min) * 100}%`);
  for (const e of document.querySelectorAll('.field')) {
    const d = e.dataset, dot = e.firstElementChild;
    e.style.setProperty('--hue', hex(toRgb([+d.hue, 1, 1])));
    dot.style.left = `${d.x * 100}%`; dot.style.top = `${d.y * 100}%`; dot.style.background = hex(colourOf(d.field));
  }
  for (const cv of document.querySelectorAll('canvas[data-draw]')) {
    const key = `${cv.dataset.draw} ${cv.clientWidth} ${cv.clientHeight} ${devicePixelRatio}`;
    if (cv.drawn === key) continue;
    cv.drawn = key;
    const o = JSON.parse(cv.dataset.draw);
    if (o.bricks) drawBricks(cv, o.bricks);
    else if (o.aim) {
      const z = drawZoom(cv, o.aim, unit(), o.most), s = o.zoom && cv.nextElementSibling;
      if (s) { s.textContent = z === 0 ? 'Everything is hidden' : z > 1 ? `${z}× size` : ''; s.className = z === 0 ? 'none' : ''; }
    } else drawCard(cv, o);
  }
  if (!running) { running = true; last = performance.now(); requestAnimationFrame(tick); }
}
function shell() {
  put($('#nav'), PAGES.map(([h, l]) => `<h2>${h}</h2>` + l.map(n => `<button data-do="go" data-v="${n}" ${page === n ? 'aria-current="page"' : ''}>${icon(n)}${n}${n === 'Comp mode' && cfg.comp !== 'Off' ? `<em>${cfg.comp}</em>` : ''}</button>`).join('')).join(''));
  const a = $('#apply'), done = st.same && !st.busy;
  a.textContent = done ? 'Applied' : st.installed ? 'Apply changes' : 'Apply';
  a.disabled = !st.game || !!st.busy || st.same || st.empty;
  a.title = st.game && st.empty ? 'Change something first.' : '';
  $('#play').disabled = !st.game || !!st.busy;
  const wins = winners(st.clashes.filter(c => c.wins)), m = $('#msg');
  const shut = `<button class="shut" data-do="shut" aria-label="Close message">${icon('shut')}</button>`;
  const lost = wins.length && !seen ? `<span class="warn">${icon('warn')}</span><p><b>${wins.length === 1 ? 'Another mod replaces' : `${wins.length} other mods replace`} part of your look.</b> ${esc(listed(wins))} ${wins.length === 1 ? 'loads' : 'load'} first.</p>${page === 'Mods library' ? '' : '<button class="btn" data-do="go" data-v="Mods library">See which</button>'}${shut}` : '';
  const html = st.busy ? `<p>${esc(st.busy[1])}</p><progress max="1" value="${st.busy[0]}" aria-label="Progress"></progress>`
    : note ? `<span class="${note.tone}">${icon(note.tone)}</span><p>${esc(note.text)}</p>${!st.game && page !== 'Pack and game folder' ? '<button class="btn" data-do="go" data-v="Pack and game folder">Choose folder</button>' : ''}${shut}` : lost;
  const was = m.hidden;
  m.hidden = !html; put(m, html);
  const mark = (c, t) => `<span class="${c}"><i></i>${t}</span>`;
  put($('#foot'), mark(st.game ? '' : 'w', !st.game ? 'Deadlock not found' : st.heroes.length ? `Deadlock found, ${st.heroes.length} heroes` : 'Deadlock found') + mark(st.installed ? '' : 'n', st.installed ? `Installed as ${st.installed.slice(0, 5)}` : 'Not installed')
    + (wins.length ? `<button class="w" data-do="go" data-v="Mods library"><i></i>${wins.length === 1 ? '1 conflict' : `${wins.length} conflicts`}</button>` : '') + `<span class="sp"></span><span>Aimlock ${info.version}</span>`);
  if (was !== m.hidden) paint();
}
function render() {
  if (!cfg) return;
  const main = $('#main'), html = view[page]();
  if (shown === page) put(main, html); else { main.innerHTML = html; main.scrollTop = 0; shown = page; }
  main.className = ['Mods library', 'Hero skins'].includes(page) || page === 'Store' && !shop.mod ? 'wide' : '';
  shell(); paint(); sheet();
}
function go(p) { page = p; render(); enter[p]?.(true); }

// ---- Input ----
const act = {
  ...modActs, go, minimise: () => invoke('minimise'), maximise: () => invoke('maximise'), close: async () => { await send(); invoke('close'); },
  shut: () => { if (note) note = null; else seen = true; shell(); },
  apply: async () => { note = null; seen = false; await send(); await invoke('apply'); }, deadlock: () => invoke('start_deadlock', { plain: false }),
  hero: v => { slot = v || null; go('Heroes'); }, swatch: (v, d) => setColour(d.k, parseHex(v)), random: () => setColour('hero', toRgb([Math.random() * 360, 0.75 + Math.random() * 0.25, 1])),
  recolour: () => { cfg.recolour = !cfg.recolour; changed(); },
  preset: v => setColour('hero', cfg.presets[v][1]), unsave: v => { cfg.presets.splice(v, 1); changed(); },
  save: () => { const n = preset.trim(); if (!n) return; cfg.presets = [...cfg.presets.filter(p => p[0] !== n), [n, heroColour()]]; $('#preset').value = preset = ''; changed(); },
  reset: () => { follow(slot); cfg.plain.push(slot); changed(); }, follow: () => { follow(slot); changed(); }, followall: () => { cfg.heroes = {}; cfg.plain = []; slot = null; changed(); },
  comp: v => { cfg.comp = v; changed(); }, map: v => { cfg.map = v; changed(); }, sky: v => { cfg.sky = v; changed(); }, detail: v => { cfg.detail = v; changed(); }, detailheroes: () => { cfg.detail_heroes = !cfg.detail_heroes; changed(); },
  starter: v => editAim('starter', c => Object.assign(c, aim.starters[v][1])), spread: () => editAim('spread', c => { c.pip_gap_static = !c.pip_gap_static; }), themed: () => editAim('themed', c => { c.themed = !c.themed; }),
  copy: async () => { await navigator.clipboard.writeText(aim.code); say('Crosshair code copied. Now paste it in Deadlock.', 'ok'); }, paste: async () => paste(await navigator.clipboard.readText()),
  choose: async v => { const p = await invoke('choose_sound'); if (p) { cfg[v].path = p; changed(); } }, listen: async v => { if (note) { note = null; shell(); } await invoke('play', { hit: cfg[v] }); },
  clear: v => { cfg[v].path = ''; changed(); }, trim: v => { cfg[v].trim = !cfg[v].trim; changed(); },
  saveas: async () => { await send(); await invoke('save_as'); }, remove: () => invoke('remove'), choosegame: () => invoke('choose_game'), findgame: () => invoke('find_game'), addons: () => invoke('open_addons'),
  theme: t => { dye(localStorage.theme = t); render(); },
};
document.addEventListener('click', async e => {
  const b = e.target.closest('[data-do]');
  if (!b) return;
  try { await act[b.dataset.do](b.dataset.v, b.dataset); } catch (x) { warn(x); }
});
document.addEventListener('input', e => {
  const t = e.target, k = t.dataset.in, n = +t.value;
  if (!k) return;
  if (k === 'hex') { const c = parseHex(t.value); if (c) setColour(t.dataset.k, c); return; }
  if (k === 'hue') { const h = place(t.dataset.k); hsv[t.dataset.k] = [n, h[1], h[2]]; return setColour(t.dataset.k, toRgb(hsv[t.dataset.k])); }
  if (k === 'preset') { preset = t.value; return render(); }
  if (typed[k]) return typed[k](t.value);
  if (k in cfg.crosshair) return editAim(k, c => { c[k] = n; });
  if (k === 'Outline') return editAim(k, { Outline: n / 100 });
  if (k === 'Lines' || k === 'Dot') return editAim(k, { [k]: [n / 100, edge] });
  if (k === 'gun') cfg.gun = n / 100;
  else { const [what, hit] = k.split('-'); cfg[hit][what] = what === 'volume' ? n / 100 : n; }
  changed();
});
document.addEventListener('focusout', e => { if (e.target.dataset?.in === 'hex') e.target.value = hex(colourOf(e.target.dataset.k)); });
document.addEventListener('keydown', e => {
  if (e.key === 'Enter' && e.target.id === 'preset') return act.save();
  if (e.key === 'Enter' && e.target.id === 'profile') return act.keep();
  if (e.key === 'Enter' && e.target.dataset?.name) return e.target.blur();
  const f = e.target.dataset?.field, step = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, 1], ArrowDown: [0, -1] }[e.key];
  if (!f || !step) return;
  e.preventDefault();
  const h = place(f), by = e.shiftKey ? 0.1 : 0.02, move = (v, d) => Math.max(0, Math.min(1, v + d * by));
  hsv[f] = [h[0], move(h[1], step[0]), move(h[2], step[1])];
  setColour(f, toRgb(hsv[f]));
});
function drag(e) {
  const f = e.target.closest?.('.field');
  if (!f || !(e.buttons & 1)) return;
  if (e.type === 'pointerdown') f.setPointerCapture(e.pointerId);
  const r = f.getBoundingClientRect(), k = f.dataset.field, at = v => Math.max(0, Math.min(1, v));
  hsv[k] = [place(k)[0], at((e.clientX - r.left) / r.width), 1 - at((e.clientY - r.top) / r.height)];
  setColour(k, toRgb(hsv[k]));
}
document.addEventListener('pointerdown', drag);
document.addEventListener('pointermove', drag);
// Ctrl+V while typing in a box belongs to that box.
document.addEventListener('paste', e => { if (page === 'Crosshair' && e.target.type !== 'text') paste(e.clipboardData.getData('text')); });
document.addEventListener('contextmenu', e => { if (!/^text/.test(e.target.type)) e.preventDefault(); });
addEventListener('resize', () => { if (cfg) paint(); });

(async () => {
  await listen('state', ({ payload: v }) => {
    if (v.count <= st.count) return;
    const part = s => JSON.stringify([s.game, s.heroes, s.installed, s.clashes, !!s.busy, s.empty, s.hidden]), fresh = part(v) !== part(st);
    if (v.busy && !st.busy) note = null;
    const moved = v.game !== st.game || v.installed !== st.installed || v.heroes.length !== st.heroes.length;
    st = v;
    if (!cfg) return;
    if (fresh) render(); else shell();
    if (moved) { mods(); if (page !== 'Mods library') enter[page]?.(); }
  });
  await listen('tauri://drag-drop', ({ payload }) => { if (!payload.paths.length) return; if (!st.game) return say('Choose the Deadlock folder first.', 'warn'); go('Mods library'); mods({ Add: payload.paths }); });
  await listen('note', ({ payload }) => { note = payload; if (cfg) shell(); });
  info = await invoke('start');
  ({ cfg, note } = info);
  if (!st.game && note) page = 'Pack and game folder';
  render();
  mods();
  editAim();
})();
