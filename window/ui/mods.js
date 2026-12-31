// The mods pages. `src/mods.rs` reads the real files each time, so nothing here has to be kept in step.
'use strict';
// What `library` last returned, the mod waiting for a second click on Delete, and the name typed for a new profile.
let lib = null, doomed = '', called = '';
// Mods with something newer on GameBanana, by pack: the file to get, or 0 if there are several to pick from.
let fresh = {};
// What the library page shows: words to look for, a hero, a kind, a tab, and whether it's a list instead of cards.
const sift = { q: '', hero: '', kind: '', tab: '', list: localStorage.modlist === '1' };
const TABS = [['', 'All'], ['on', 'On'], ['off', 'Off'], ['clash', 'Conflicts']];
const isOn = m => m.slot !== null, onIds = () => lib.list.filter(isOn).map(m => m.id);
const kindsOf = m => m.kinds.length ? m.kinds : ['Other'];
const covers = m => lib.list.filter(x => x.loses.some(l => l[0] === m.id));
const inTab = (m, t) => !t || (t === 'on' ? isOn(m) : t === 'off' ? !isOn(m) : m.loses.length > 0 || covers(m).length > 0);
function fits(m) {
  const all = [m.name, ...m.heroes.map(heroName), ...kindsOf(m)].join(' ').toLowerCase();
  return inTab(m, sift.tab) && (!sift.hero || m.heroes.includes(sift.hero)) && (!sift.kind || kindsOf(m).includes(sift.kind)) && sift.q.toLowerCase().split(/\s+/).every(w => all.includes(w));
}
// The mod shown before or after this one that Aimlock may move. Packs of other programs keep their numbers.
const beside = (id, by) => { const l = lib.list.filter(m => isOn(m) && !m.owner && fits(m)).map(m => m.id); return l[l.indexOf(id) + by]; };
const size = n => n >= 1e9 ? `${(n / 1e9).toFixed(1)}\u00a0GB` : n >= 1e6 ? `${Math.round(n / 1e6)}\u00a0MB` : `${Math.max(1, Math.round(n / 1e3))}\u00a0KB`;
const heroName = id => (st.heroes.find(h => h[0] === id) || [0, id])[1];

// What a pack is called, by its number. Until the mods are read, only the number is known.
const packName = n => lib?.list.find(m => m.slot === n)?.name || `pak${pad(n)}`;
const listed = l => new Intl.ListFormat('en-GB').format(l);
const few = l => listed(l.length > 3 ? [...l.slice(0, 2), `${l.length - 2} more mods`] : l);
const button = (act, v) => $(`#main [data-do=${act}][data-v="${CSS.escape(v)}"]`);

async function mods(job = null) {
  if (!st.game) return;
  const { do: act, v } = document.activeElement?.dataset || {};
  try { lib = await invoke('library', { job }); } catch (e) { warn(e); if (job) try { lib = await invoke('library', { job: null }); } catch { /* The same message again. */ } }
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
const lostTo = m => m.loses.map(([id, n]) => `${lib.list.find(x => x.id === id).name} (${files(n)})`);
const lostWords = m => m.loses.length ? `<small class="warn" title="${esc(lostTo(m).join('\n'))}">Partly replaced by ${esc(few(lostTo(m)))}.</small>` : '';
const keeper = m => !m.owner ? '' : /Aimlock|CompLock|Manager/.test(m.owner) ? `Looked after by ${m.owner}` : m.owner;
const facts = m => [isOn(m) && `pak${pad(m.slot)}`, m.heroes.length > 3 ? `${m.heroes.length} heroes` : m.heroes.map(heroName).join(', '), m.kinds.join(', '), size(m.size)];
const small = l => `<small>${l.filter(Boolean).map(esc).join(' · ')}</small>`;
const nameBox = m => m.owner || m.id === 'look' ? `<b title="${esc(m.name)}">${esc(m.name)}</b>` : `<input type="text" class="name" data-name="${esc(m.id)}" value="${esc(m.name)}" title="${esc(m.name)}" maxlength="120" spellcheck="false" aria-label="Name">`;
const onOff = m => toggle('', 'modon', isOn(m), `data-v="${esc(m.id)}" ${m.owner ? 'disabled' : ''} aria-label="${esc(m.name)}"`);
// Asking twice takes the room of the arrows.
function modButtons(m) {
  const v = `data-v="${esc(m.id)}"`, sure = doomed === m.id, move = (act, by, i, way) => `<button class="btn sq" data-do="${act}" ${v} ${beside(m.id, by) ? '' : 'disabled'} aria-label="Move ${esc(m.name)} ${way}" title="Move ${way}">${icon(i)}</button>`;
  return `<button class="btn ${sure ? 'bad' : 'sq'}" data-do="moddelete" ${v} ${sure ? '' : `aria-label="Delete ${esc(m.name)}" title="Delete"`}>${sure ? 'Really delete?' : icon('bin')}</button>${isOn(m) && !sure ? move('modup', -1, 'up', 'up') + move('moddown', 1, 'down', 'down') : ''}`;
}
function modCard(m) {
  const over = covers(m).map(x => x.name);
  return `<div class="modcard ${isOn(m) ? '' : 'rest'}"><div class="top">${modPic(m)}${m.id in fresh && !m.owner ? `<button class="badge new" data-do="update" data-v="${esc(m.id)}">Update</button>` : ''}${m.loses.length ? `<span class="badge" title="${esc(lostTo(m).join('\n'))}">Partly replaced</span>` : ''}</div>
<div class="words">${nameBox(m)}${small(facts(m))}${sift.tab === 'clash' ? lostWords(m) + (over.length ? `<small>Replaces part of ${esc(few(over))}.</small>` : '') : ''}</div>
<div class="b">${m.owner ? `<small>${esc(keeper(m))}</small>` : modButtons(m)}<span class="sp"></span>${onOff(m)}</div></div>`;
}
const modRow = m => `<div class="mod lib ${isOn(m) ? '' : 'rest'}">${onOff(m)}<div class="top">${modPic(m)}</div><div>${nameBox(m)}${small([...facts(m), keeper(m)])}${lostWords(m)}</div>
${m.owner ? '' : `<div class="b">${m.id in fresh ? `<button class="btn main" data-do="update" data-v="${esc(m.id)}">Update</button>` : ''}${modButtons(m)}</div>`}</div>`;
const modPages = {
  'Mods library'() {
    const top = `<div class="row"><h1>Mods library</h1>${lib ? `<span class="count">${onIds().length} on</span>` : ''}<span class="sp"></span><button class="btn" data-do="plain" ${st.game && !st.busy ? '' : 'disabled'}>Start without mods</button><button class="btn main" data-do="modadd" ${st.game && !st.busy ? '' : 'disabled'}>Add mods…</button></div>`;
    if (!st.game) return `${top}<p class="sub">Your mods appear here once Deadlock is found.</p>`;
    if (!lib) return `${top}<p class="sub">Looking at your mods…</p>`;
    const theirs = lib.list.filter(m => m.owner === 'Deadlock Mod Manager').length, now = JSON.stringify(lib.list.filter(m => isOn(m) && !m.owner).map(m => m.id));
    const heroes = st.heroes.filter(([h]) => h === sift.hero || lib.list.some(m => m.heroes.includes(h))), kinds = ['Skins', 'Sounds', 'HUD', 'Map', 'Other'].filter(k => k === sift.kind || lib.list.some(m => kindsOf(m).includes(k)));
    const seen = lib.list.filter(fits), view = (v, n) => `<button data-do="modview" data-v="${v}" aria-pressed="${sift.list === !!v}" aria-label="${n}" title="${n}">${icon(n)}</button>`;
    return `${top}<p class="sub">Drop .vpk, .zip, .7z or .rar files anywhere in this window to add them. When two mods change the same thing, the one that comes first wins. Close Deadlock before you change anything.</p>
${st.hidden ? '<div class="box"><p class="warn">Deadlock was last started without mods. “Start Deadlock” turns them all on again.</p></div>' : ''}
${theirs ? `<div class="box strip"><div><b>Bring over your mods</b><p>Deadlock Mod Manager looks after ${theirs === 1 ? '1 pack here. Bring it over to turn it' : `${theirs} packs here. Bring them over to turn them`} on and off in Aimlock. Its own files stay where they are, and the pictures come from GameBanana.</p></div><button class="btn main" data-do="modbring" ${st.busy ? 'disabled' : ''}>${theirs === 1 ? 'Bring it over' : 'Bring them over'}</button></div>` : ''}
<div class="row"><input type="text" id="modq" data-in="modq" value="${esc(sift.q)}" placeholder="Search your mods" aria-label="Search your mods" maxlength="60" spellcheck="false">${choice('modhero', 'Hero', [['', 'All heroes'], ...heroes], sift.hero)}${choice('modkind', 'Kind', [['', 'All kinds'], ...kinds.map(k => [k, k])], sift.kind)}</div>
<div class="row"><div class="seg" role="group" aria-label="Which mods">${TABS.map(([t, n]) => { const c = lib.list.filter(m => inTab(m, t)).length; return `<button data-do="modtab" data-v="${t}" aria-pressed="${sift.tab === t}">${t === 'clash' && c ? icon('warn') : ''}${n} <small>${c}</small></button>`; }).join('')}</div><span class="sp"></span>${lib.list.some(m => m.from) ? `<button class="btn" data-do="updates" title="Also gets the pictures that are missing" ${st.busy ? 'disabled' : ''}>Check for updates</button>` : ''}<div class="seg" role="group" aria-label="View">${view('', 'Cards')}${view('1', 'List')}</div></div>
<div class="${st.busy ? 'off' : ''}" ${st.busy ? 'inert' : ''}>${!seen.length ? `<div class="box"><p>${lib.list.length ? 'No mods here. Try another tab, or clear the search.' : 'You have no mods yet. Add one, or look in the Store.'}</p></div>` : sift.list ? `<div class="box rows">${seen.map(modRow).join('')}</div>` : `<div class="library">${seen.map(modCard).join('')}</div>`}
<div class="box"><h3>Profiles</h3><p>A profile remembers which mods are on and their order. Click one to switch to it.</p>
<div class="saved">${lib.profiles.map((p, i) => `<span><button data-do="profile" data-v="${i}" aria-pressed="${JSON.stringify(p.on) === now}">${esc(p.name)}</button><button data-do="unprofile" data-v="${i}" aria-label="Delete ${esc(p.name)}" title="Delete">${icon('shut')}</button></span>`).join('')}</div>
<div class="row"><input type="text" id="profile" data-in="profile" value="${esc(called)}" placeholder="Profile name" aria-label="Profile name" maxlength="40"><button class="btn" data-do="keep" ${called.trim() ? '' : 'disabled'}>Save profile</button></div></div></div>`;
  },
};
const enter = { 'Mods library': () => mods() };
// Moves a mod past the next one shown, and the other packs of ours close up around the locked ones.
// Scrolls along with the mod, so its button stays in reach and a second click moves the same mod again.
async function shift(id, by) {
  const on = lib.list.filter(isOn), own = on.filter(m => !m.owner).map(m => m.id), to = own.indexOf(beside(id, by)), top = () => button('moddelete', id)?.getBoundingClientRect().top, y = top();
  own.splice(own.indexOf(id), 1);
  own.splice(to, 0, id);
  await mods({ Arrange: on.map(m => m.owner ? m.id : own.shift()) });
  $('#main').scrollTop += top() - y || 0;
}
// What to do with text typed or picked in the mods pages, by the box's `data-in`.
const typed = { profile: v => { called = v; render(); }, modq: v => { sift.q = v; render(); }, modhero: v => { sift.hero = v; render(); }, modkind: v => { sift.kind = v; render(); } };
const modActs = {
  plain: () => invoke('start_deadlock', { plain: true }),
  modadd: () => mods({ Add: [] }), modbring: () => mods({ BringOver: bare }),
  modon: id => { const l = onIds(); return mods({ Arrange: l.includes(id) ? l.filter(x => x !== id) : [...l, id] }); },
  modup: id => shift(id, -1), moddown: id => shift(id, 1),
  modtab: v => { sift.tab = v; render(); }, modview: v => { sift.list = !!v; localStorage.modlist = v ? '1' : '0'; render(); },
  moddelete: id => { if (doomed === id) return mods({ Delete: id }); doomed = id; render(); },
  profile: v => mods({ Arrange: lib.profiles[v].on }), unprofile: v => mods({ Profile: [lib.profiles[v].name, false] }),
  keep: () => { const n = called.trim(); if (!n) return; $('#profile').value = called = ''; return mods({ Profile: [n, true] }); },
};
document.addEventListener('change', e => { const id = e.target.dataset.name, n = e.target.value.trim(); if (id && n) mods({ Rename: [id, n] }); else if (id) e.target.value = lib.list.find(m => m.id === id).name; });
