// The mods pages. `src/mods.rs` reads the real files each time, so nothing here has to be kept in step.
'use strict';
// What `library` last returned, the mod waiting for a second click on Delete, and the name typed for a new profile.
let lib = null, doomed = '', called = '';
// The mod whose options menu is open, the options switched on in it so far, and why their names couldn't be had. Nothing moves until they're saved.
let opts = null;
// Mods with something newer on GameBanana, by `set`: the file to get, or 0 if there are several to pick from. And whether anyone asked yet.
let fresh = {}, checked = false;
// What the library page shows: words to look for, a hero, a kind, a tab, and whether it's a list instead of cards.
const sift = { q: '', hero: '', kind: '', tab: '', list: localStorage.modlist === '1' };
const TABS = [['', 'All'], ['on', 'On'], ['off', 'Off'], ['clash', 'Conflicts', 'Copies']];
const isOn = m => m.slot !== null, onIds = () => lib.list.filter(isOn).map(m => m.id);
// `lib.list` has every pack. `lib.mods` has one entry for all packs of a download, which are its options, in `parts`.
function grouped(list) {
  const sets = new Map(), all = (parts, k) => [...new Set(parts.flatMap(m => m[k]))];
  for (const m of list) sets.set(m.set, [...(sets.get(m.set) || []), m]);
  return [...sets].map(([id, parts]) => {
    // Options covering each other is how they work, so only other mods count. Two options can lose the same file, so then there's no number.
    const lost = new Map();
    for (const [by, n] of parts.flatMap(m => m.loses)) { const s = list.find(m => m.id === by).set; if (s !== id) lost.set(s, lost.has(s) ? 0 : n); }
    return { ...parts[0], id, parts, name: parts[0].title, size: parts.reduce((n, m) => n + m.size, 0), picture: parts.find(m => m.picture)?.picture, heroes: all(parts, 'heroes'), kinds: all(parts, 'kinds'), loses: [...lost] };
  });
}
const modOf = set => lib.mods.find(m => m.id === set);
const chosen = m => m.parts.filter(p => p.pick);
// Small options go on top of big ones, or the main part would cover them.
const stack = l => [...l].sort((a, b) => a.size - b.size);
// The order for these packs of ours, by the number each should have at least. Locked packs keep theirs.
function inOrder(l) {
  const out = lib.list.filter(m => isOn(m) && m.owner).map(m => [m.slot, m.id]), taken = new Set(out.map(x => x[0]));
  let n = 0;
  for (const m of l) {
    n = Math.max(n + 1, m.slot);
    while (taken.has(n)) n++;
    out.push([n, m.id]);
  }
  return out.sort((a, b) => a[0] - b[0]).map(x => x[1]);
}
const kindsOf = m => m.kinds.length ? m.kinds : ['Other'];
const by = m => m.from?.by || '';
const covers = m => lib.mods.filter(x => x.loses.some(l => l[0] === m.id));
const inTab = (m, t) => !t || (t === 'on' ? isOn(m) : t === 'off' ? !isOn(m) : m.loses.length > 0 || covers(m).length > 0);
function fits(m) {
  const all = [m.name, by(m), ...m.parts.map(p => p.name), ...m.heroes.map(heroName), ...kindsOf(m)].join(' ').toLowerCase();
  return inTab(m, sift.tab) && (!sift.hero || m.heroes.includes(sift.hero)) && (!sift.kind || kindsOf(m).includes(sift.kind)) && sift.q.toLowerCase().split(/\s+/).every(w => all.includes(w));
}
// The mod shown before or after this one that Aimlock may move. Packs of other programs keep their numbers.
const beside = (id, by) => { const l = lib.mods.filter(m => isOn(m) && !m.owner && fits(m)).map(m => m.id); return l[l.indexOf(id) + by]; };
const size = n => n >= 1e9 ? `${(n / 1e9).toFixed(1)}\u00a0GB` : n >= 1e6 ? `${Math.round(n / 1e6)}\u00a0MB` : `${Math.max(1, Math.round(n / 1e3))}\u00a0KB`;
const heroName = id => (st.heroes.find(h => h[0] === id) || [0, id])[1];

// What a pack is called, by its number. Until the mods are read, only the number is known.
const packName = n => lib?.list.find(m => m.slot === n)?.name || `pak${pad(n)}`;
// Packs that win over the look, as words, with the options of one mod as one.
function winners(l) {
  const all = new Map();
  for (const c of l) { const m = lib?.list.find(m => m.slot === c.pack), k = m ? m.set : c.pack; all.set(k, all.has(k) ? m.title : `${m ? m.title : packName(c.pack)} (${files(c.files)})`); }
  return [...all.values()];
}
const listed = l => new Intl.ListFormat('en-GB').format(l);
const few = l => listed(l.length > 3 ? [...l.slice(0, 2), `${l.length - 2} more mods`] : l);
const button = (act, v) => $(`#main [data-do=${act}][data-v="${CSS.escape(v)}"]`);

async function mods(job = null) {
  if (!st.game) return;
  const { do: act, v } = document.activeElement?.dataset || {}, get = job?.Download, load = async job => { const l = await invoke('library', { job }); lib = { ...l, mods: grouped(l.list) }; };
  let had = null;
  try {
    if (job?.Add && !lib) await load(null);
    had = new Set(lib?.list.map(m => m.id));
    await load(job);
    // Something new with options asks which ones to use. An update keeps the ones picked before.
    const now = get ? p => !get.replace && p.from?.file === get.file && p.from.sound === get.sound : p => job?.Add && !had.has(p.id);
    const m = lib.mods.find(m => m.parts.length > 1 && m.parts.some(now));
    if (m) pickOptions(m);
  } catch (e) { warn(e); if (job) try { await load(null); } catch { /* The same message again. */ } }
  doomed = '';
  render();
  // The list can't be used during a job, which drops the focus, and the mod may have moved since.
  if (!job || !act || v === undefined || document.activeElement?.type === 'text') return;
  const b = button(act, v);
  (b?.disabled ? b.parentElement.querySelector('button:enabled') : b)?.focus({ preventScroll: true });
}
// ---- Drawing ----
const face = m => m.picture && (bare || !m.picture.endsWith('-covered')) ? `http://picture.localhost/${m.picture}` : '';
const TILE = { Skins: 'Hero skins', Sounds: 'Sounds', HUD: 'Crosshair', Map: 'Map and sky' };
const modPic = m => face(m) ? `<img src="${esc(face(m))}" alt="" loading="lazy">` : `<span class="none">${icon(m.id === 'look' ? 'Heroes' : TILE[m.kinds[0]] || 'Mods library')}</span>`;
const lostTo = m => m.loses.map(([id, n]) => modOf(id).name + (n ? ` (${files(n)})` : ''));
const lostWords = m => m.loses.length ? `<small class="warn" title="${esc(lostTo(m).join('\n'))}">Partly replaced by ${esc(few(lostTo(m)))}.</small>` : '';
// Sounds have no pictures on GameBanana.
const faceless = () => lib.mods.filter(m => m.from && !m.from.sound && !m.picture).length, nameless = () => lib.mods.some(m => m.from && (!by(m) || !m.kept));
const keeper = m => !m.owner ? '' : /Aimlock|CompLock|Manager/.test(m.owner) ? `Looked after by ${m.owner}` : m.owner;
const facts = m => [isOn(m) && m.parts.filter(isOn).map(p => `pak${pad(p.slot)}`).slice(0, 2).join(', ') + (m.parts.filter(isOn).length > 2 ? '…' : ''), m.heroes.length > 3 ? `${m.heroes.length} heroes` : m.heroes.map(heroName).join(', '), m.kinds.join(', '), size(m.size)];
const small = l => `<small>${l.filter(Boolean).map(esc).join(' · ')}</small>`;
const openName = m => `<button class="name" data-do="modopen" data-v="${esc(m.id)}" title="${esc(m.name)}">${esc(m.name)}</button>`;
const onOff = m => toggle('', 'modon', isOn(m), `data-v="${esc(m.id)}" ${m.owner ? 'disabled' : ''} aria-label="${esc(m.name)}"`);
const options = (m, words = 'Options ') => m.parts.length > 1 ? `<button class="btn options" data-do="options" data-v="${esc(m.id)}" aria-label="Options of ${esc(m.name)}, ${chosen(m).length} of ${m.parts.length} picked" title="Options">${icon('Settings')}${words}<small>${chosen(m).length}${words ? ' of ' : '/'}${m.parts.length}</small></button>` : '';
// Asking twice takes the room of the arrows.
function modButtons(m) {
  const v = `data-v="${esc(m.id)}"`, sure = doomed === m.id, move = (act, by, i, way) => `<button class="btn sq" data-do="${act}" ${v} ${beside(m.id, by) ? '' : 'disabled'} aria-label="Move ${esc(m.name)} ${way}" title="Move ${way}">${icon(i)}</button>`;
  return `<button class="btn ${sure ? 'bad' : 'sq'}" data-do="moddelete" ${v} ${sure ? '' : `aria-label="Delete ${esc(m.name)}" title="Delete"`}>${sure ? 'Really delete?' : icon('bin')}</button>${isOn(m) && !sure ? move('modup', -1, 'up', 'up') + move('moddown', 1, 'down', 'down') : ''}`;
}
function modCard(m) {
  const over = covers(m).map(x => x.name);
  return `<div class="modcard ${isOn(m) ? '' : 'rest'}"><div class="top"><button data-do="modopen" data-v="${esc(m.id)}" tabindex="-1" aria-hidden="true">${modPic(m)}</button>${m.id in fresh ? `<button class="badge new" data-do="update" data-v="${esc(m.id)}">${icon('Again')}Update</button>` : ''}${m.loses.length ? `<span class="badge" title="${esc(lostTo(m).join('\n'))}">${icon('Copies')}Partly replaced</span>` : ''}</div>
<div class="words">${openName(m)}<small title="${esc(facts(m).filter(Boolean).join(' · '))}">${by(m) ? `By ${esc(by(m))}` : esc(facts(m).slice(1).filter(Boolean).join(' · '))}</small>${sift.tab === 'clash' ? lostWords(m) + (over.length ? `<small>Replaces part of ${esc(few(over))}.</small>` : '') : ''}</div>
<div class="b">${m.owner ? `<small>${esc(keeper(m))}</small>` : (doomed === m.id ? '' : options(m, '')) + modButtons(m)}<span class="sp"></span>${onOff(m)}</div></div>`;
}
// A mod as a picture with its name, for the Home page.
const modTile = m => `<button class="tile ${isOn(m) ? '' : 'rest'}" data-do="modopen" data-v="${esc(m.id)}"><span class="top">${modPic(m)}</span><b title="${esc(m.name)}">${esc(m.name)}</b><small>${isOn(m) ? '<i></i>On' : 'Off'}${by(m) ? ` · By ${esc(by(m))}` : ''}</small></button>`;
const modRow = m => `<div class="mod lib ${isOn(m) ? '' : 'rest'}">${onOff(m)}<div class="top">${modPic(m)}</div><div>${openName(m)}${small([by(m) && `By ${by(m)}`, ...facts(m), keeper(m)])}${lostWords(m)}</div>
${m.owner ? '' : `<div class="b">${m.id in fresh ? `<button class="btn main" data-do="update" data-v="${esc(m.id)}">Update</button>` : ''}${options(m)}${modButtons(m)}</div>`}</div>`;
// ---- Options ----
function pickOptions(m) { opts = { set: m.id, on: new Set(chosen(m).map(p => p.id)) }; }
function profileSheet() {
  const now = JSON.stringify(lib.list.filter(m => isOn(m) && !m.owner).map(m => m.id)), busy = st.busy ? 'disabled' : '';
  return `<h3 id="optname">${icon('People')}Manage profiles</h3><p>A profile remembers which mods are on and their order.</p>
<div class="list">${lib.profiles.map((p, i) => {
    const on = JSON.stringify(p.on) === now, n = new Set(p.on.filter(x => x !== 'look').map(x => lib.list.find(m => m.id === x)?.set).filter(Boolean)).size;
    return `<div class="prof"><span><b>${esc(p.name)}</b>${on ? '<em>In use</em>' : ''}<small>${n === 1 ? '1 mod' : `${n} mods`}</small></span>${on ? '' : `<button class="btn" data-do="profile" data-v="${i}" ${busy}>Switch to it</button>`}<button class="btn sq" data-do="unprofile" data-v="${i}" aria-label="Delete ${esc(p.name)}" title="Delete" ${busy}>${icon('bin')}</button></div>`;
  }).join('') || '<p>None yet. Name the mods you have on now to keep them as a profile.</p>'}</div>
<div class="row"><input type="text" id="profile" data-in="profile" value="${esc(called)}" placeholder="Name for the mods that are on now" aria-label="Profile name" maxlength="40"><button class="btn main" data-do="keep" ${called.trim() && !st.busy ? '' : 'disabled'}>${icon('Plus')}Save profile</button></div>
<div class="btns"><span class="sp"></span><button class="btn" data-do="optclose">Close</button></div>`;
}
// The options menu or the profiles, drawn over whichever page is open.
function sheet() {
  const d = $('#options'), m = opts && lib?.mods.find(m => m.id === opts.set);
  if (opts?.profiles && lib) { put(d, profileSheet()); if (!d.open) d.showModal(); return; }
  if (!m) { opts = null; if (d.open) d.close(); return; }
  const { on } = opts, base = p => m.parts.some(x => x.over.includes(p.id)), name = p => p.part || p.name;
  const list = [...m.parts].sort((a, b) => base(b) - base(a) || name(a).localeCompare(name(b), 'en', { numeric: true }));
  const bare = list.find(p => on.has(p.id) && p.over.length && !p.over.some(id => on.has(id))), under = bare && stack(m.parts.filter(p => bare.over.includes(p.id))).at(-1);
  const row = p => {
    const not = list.filter(x => p.rivals.includes(x.id)).map(name);
    return toggle(`<span><b>${esc(name(p))}</b><small>${esc([size(p.size), not.length && `Instead of ${few(not)}`].filter(Boolean).join(' · '))}</small></span>`, 'option', on.has(p.id), `data-v="${esc(p.id)}"`);
  };
  put(d, `<h3 id="optname">Options of ${esc(m.name)}</h3><p>Switch on the ones you want. Some replace each other, so switching one on switches the other off.</p>
<div class="list">${list.map(row).join('')}</div>${under ? `<p class="warn">“${esc(name(bare))}” goes on top of “${esc(name(under))}”, which is off. It may look wrong on its own.</p>` : ''}
${opts.said ? `<p class="warn">${esc(opts.said)}</p>` : ''}
<div class="btns">${m.parts.some(p => p.from?.file && /^pak\d+$/i.test(p.part)) ? `<button class="btn" data-do="optnames" title="From GameBanana" ${st.busy ? 'disabled' : ''}>Get names</button>` : ''}<span class="sp"></span><button class="btn" data-do="optclose">Cancel</button><button class="btn main" data-do="optsave" ${st.busy || !on.size && !isOn(m) ? 'disabled' : ''}>${!isOn(m) ? 'Turn on' : on.size ? 'Save' : 'Turn off'}</button></div>`);
  if (!d.open) d.showModal();
}
const modPages = {
  'Mods library'() {
    const free = st.game && !st.busy ? '' : 'disabled';
    const top = head('Mods library', 'Mods you have downloaded or added. When two change the same thing, the first one wins.', `<button class="btn sq" data-do="modlook" aria-label="Look again" title="Look for changes in the folder" ${free}>${icon('Again')}</button><button class="btn" data-do="modadd" title="Or drop .vpk, .zip, .7z or .rar files anywhere in this window" ${free}>${icon('Plus')}Add mods…</button>`,
      `<button class="bare" data-do="addons" aria-label="Open the addons folder" title="Open the addons folder" ${st.game ? '' : 'disabled'}>${icon('Folder')}</button>${lib ? `<span class="count"><b>${lib.mods.filter(isOn).length}</b> on</span>` : ''}`);
    if (!st.game) return `${top}<p class="sub">Your mods appear here once Deadlock is found.</p>`;
    if (!lib) return `${top}<p class="sub">Looking at your mods…</p>`;
    const theirs = lib.list.filter(m => m.owner === 'Deadlock Mod Manager').length, n = faceless();
    const heroes = st.heroes.filter(([h]) => h === sift.hero || lib.list.some(m => m.heroes.includes(h))), kinds = ['Skins', 'Sounds', 'HUD', 'Map', 'Other'].filter(k => k === sift.kind || lib.list.some(m => kindsOf(m).includes(k)));
    const list = lib.mods.filter(fits), view = (v, n) => `<button data-do="modview" data-v="${v}" aria-pressed="${sift.list === !!v}" aria-label="${n}" title="${n}">${icon(n)}</button>`;
    return `${top}<div class="row tools">${searchBox('modq', sift.q, 'Search mods or authors')}${withIcon('Person', choice('modhero', 'Hero', [['', 'All heroes'], ...heroes], sift.hero))}${withIcon('Tag', choice('modkind', 'Category', [['', 'All categories'], ...kinds.map(k => [k, k])], sift.kind))}${n || nameless() ? `<button class="btn" data-do="modpics" title="From GameBanana" ${st.busy ? 'disabled' : ''}>${icon('Get')}Get ${n === 1 ? '1 missing picture' : n ? `${n} missing pictures` : 'missing details'}</button>` : ''}</div>
<div class="row tools">${segs('modtab', TABS.map(([t, n, i]) => [t, n, i, lib.mods.filter(m => inTab(m, t)).length]), sift.tab, 'Which mods')}<span class="sp"></span><div class="seg" role="group" aria-label="View">${view('', 'Cards')}${view('1', 'List')}</div></div>
${st.hidden ? `<div class="box strip"><span class="warn">${icon('warn')}</span><div><b>Deadlock was last started without mods</b><p>“Start Deadlock” turns them all on again.</p></div></div>` : ''}
${theirs ? `<div class="box strip"><span class="warn">${icon('warn')}</span><div><b>Bring over your mods</b><p>Deadlock Mod Manager looks after ${theirs === 1 ? '1 pack here. Bring it over to turn it' : `${theirs} packs here. Bring them over to turn them`} on and off in Aimlock. Its own files stay where they are, and the pictures come from GameBanana.</p></div><button class="btn main" data-do="modbring" ${st.busy ? 'disabled' : ''}>${theirs === 1 ? 'Bring it over' : 'Bring them over'}</button></div>` : ''}
<div class="${st.busy ? 'off' : ''}" ${st.busy ? 'inert' : ''}>${!list.length ? `<div class="box"><p>${lib.list.length ? 'No mods here. Try another tab, or clear the search.' : 'You have no mods yet. Add one, or look in the Store.'}</p></div>` : sift.list ? `<div class="box rows">${list.map(modRow).join('')}</div>` : `<div class="library">${list.map(modCard).join('')}</div>`}</div>`;
  },
};
const enter = { 'Mods library': () => mods() };
// Moves a mod with its options past the next one shown, and the other packs of ours close up around the locked ones.
// Scrolls along with the mod, so its button stays in reach and a second click moves the same mod again.
async function shift(id, by) {
  const on = lib.list.filter(isOn), own = on.filter(m => !m.owner && m.set !== id), past = own.filter(m => m.set === beside(id, by)), top = () => button('moddelete', id)?.getBoundingClientRect().top, y = top();
  own.splice(by < 0 ? own.indexOf(past[0]) : own.indexOf(past.at(-1)) + 1, 0, ...on.filter(m => m.set === id));
  await mods({ Arrange: on.map(m => m.owner ? m.id : own.shift().id) });
  $('#main').scrollTop += top() - y || 0;
}
// What to do with text typed or picked in the mods pages, by the box's `data-in`.
const typed = {
  setup: v => { if (v === 'all') { opts = { profiles: true }; render(); } else if (v) { note = null; mods({ Arrange: lib.profiles[v].on }); } },
  profile: v => { called = v; render(); }, modq: v => { sift.q = v; render(); }, modhero: v => { sift.hero = v; render(); }, modkind: v => { sift.kind = v; render(); },
};
const modActs = {
  plain: () => invoke('start_deadlock', { plain: true }),
  profiles: () => { opts = { profiles: true }; render(); }, modlook: () => mods(),
  modopen: id => { if (id === 'look') return go('Home'); const { from: f } = modOf(id); return open(f?.id || 0, !!f?.sound, id); },
  modadd: () => mods({ Add: [] }), modbring: () => mods({ BringOver: bare }),
  modpics: async () => {
    note = null;
    await mods({ Pictures: bare });
    const n = faceless();
    if (!note) say(!n ? nameless() ? 'GameBanana didn’t have the details of every mod, or you may be offline.' : 'Your mods have their pictures and details now.' : `${n === 1 ? '1 mod' : `${n} mods`} still without a picture. ${bare ? 'GameBanana may not have one, or you may be offline.' : 'Authors can mark pictures as sensitive. You can switch those on in Settings.'}`, n ? 'plain' : 'ok');
  },
  modon: id => { const m = modOf(id); return mods({ Arrange: isOn(m) ? lib.list.filter(p => isOn(p) && p.set !== id).map(p => p.id) : [...onIds(), ...stack(chosen(m)).map(p => p.id)] }); },
  options: id => { pickOptions(modOf(id)); render(); }, optclose: () => { opts = null; render(); },
  option: id => { const { on, set } = opts; if (!on.delete(id)) { on.add(id); for (const r of modOf(set).parts.find(p => p.id === id).rivals) on.delete(r); } render(); },
  optnames: async () => {
    const menu = opts;
    menu.said = ''; note = null;
    await mods({ Names: menu.set });
    // The bar for messages is behind the menu.
    if (note && opts === menu) { menu.said = note.text; note = null; render(); }
  },
  optsave: () => {
    const { on, set } = opts, m = modOf(set), picks = stack(m.parts.filter(p => on.has(p.id))), rest = lib.list.filter(p => isOn(p) && !p.owner && p.set !== set);
    opts = null; render();
    if (!isOn(m)) return mods({ Arrange: [...onIds(), ...picks.map(p => p.id)] });
    // Saving the same options again changes nothing, so Deadlock may stay open.
    if (m.parts.every(p => isOn(p) === on.has(p.id))) return;
    return mods({ Arrange: inOrder([...rest.filter(p => p.slot < m.slot), ...picks.map(p => ({ id: p.id, slot: m.slot })), ...rest.filter(p => p.slot > m.slot)]) });
  },
  modup: id => shift(id, -1), moddown: id => shift(id, 1),
  modtab: v => { sift.tab = v; render(); }, modview: v => { sift.list = !!v; localStorage.modlist = v ? '1' : '0'; render(); },
  moddelete: async id => {
    if (doomed !== id) { doomed = id; return render(); }
    await mods({ Delete: modOf(id).parts.map(p => p.id) });
    // A mod that isn't on GameBanana has nothing left to show.
    if (page === 'Mod' && !shop.mod.id && !lib.mods.some(m => m.id === id)) return modActs.shopback();
  },
  // The bar for messages is behind the menu, so it closes.
  profile: v => { opts = null; note = null; render(); return mods({ Arrange: lib.profiles[v].on }); }, unprofile: v => mods({ Profile: [lib.profiles[v].name, false] }),
  keep: () => { const n = called.trim(); if (!n) return; $('#profile').value = called = ''; return mods({ Profile: [n, true] }); },
};
// Escape closes the menu by itself, so the picks have to go too, or the next redraw would open it again.
document.addEventListener('cancel', e => { if (e.target.id === 'options') opts = null; }, true);
document.addEventListener('change', e => { const id = e.target.dataset.name, n = e.target.value.trim(); if (id && n && n !== modOf(id).name) mods({ Rename: [modOf(id).parts.map(p => p.id), n] }); });
// Done with the name: the box turns back into the title.
document.addEventListener('focusout', e => { if (e.target.dataset?.name && shop.mod?.naming) { shop.mod.naming = false; setTimeout(render); } });
