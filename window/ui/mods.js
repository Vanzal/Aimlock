// The mods pages. `src/mods.rs` reads the real files each time, so nothing here has to be kept in step.
'use strict';
// What `library` last returned, the mod waiting for a second click on Delete, and the name typed for a new profile.
let lib = null, doomed = '', called = '';
// Mods with something newer on GameBanana, by pack: the file to get, or 0 if there are several to pick from.
let fresh = {};
const isOn = m => m.slot !== null, onIds = () => lib.list.filter(isOn).map(m => m.id);
// The nearest mod above or below that Aimlock may move. Packs of other programs keep their numbers, so mods trade places around them.
const beside = (id, by) => { const l = lib.list.filter(m => isOn(m) && !m.owner).map(m => m.id); return l[l.indexOf(id) + by]; };
const size = n => n >= 1e9 ? `${(n / 1e9).toFixed(1)} GB` : n >= 1e6 ? `${Math.round(n / 1e6)} MB` : `${Math.max(1, Math.round(n / 1e3))} KB`;
const heroName = id => (st.heroes.find(h => h[0] === id) || [0, id])[1];

// What a pack is called, by its number. Until the mods are read, only the number is known.
const packName = n => lib?.list.find(m => m.slot === n)?.name || `pak${pad(n)}`;
const listed = l => new Intl.ListFormat('en-GB').format(l);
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
function modRow(m) {
  const on = isOn(m), lost = m.loses.map(([id, n]) => `${lib.list.find(x => x.id === id).name} (${files(n)})`), v = `data-v="${esc(m.id)}"`;
  const about = [on && `pak${pad(m.slot)}`, m.heroes.length > 3 ? `${m.heroes.length} heroes` : m.heroes.map(heroName).join(', '), m.kinds.join(', '), size(m.size), m.owner && (/Aimlock|CompLock|Manager/.test(m.owner) ? `Looked after by ${m.owner}` : m.owner)].filter(Boolean).map(esc).join(' · ');
  return `<div class="mod">${toggle('', 'modon', on, `${v} ${m.owner ? 'disabled' : ''} aria-label="${esc(m.name)}"`)}
<div>${m.owner || m.id === 'look' ? `<b>${esc(m.name)}</b>` : `<input type="text" class="name" data-name="${esc(m.id)}" value="${esc(m.name)}" maxlength="120" spellcheck="false" aria-label="Name">`}<small>${about}</small>
${lost.length ? `<small class="warn" title="${esc(lost.join('\n'))}">Partly replaced by ${esc(listed(lost.length > 3 ? [...lost.slice(0, 2), `${lost.length - 2} more mods`] : lost))}.</small>` : ''}</div>
${m.owner ? '' : `<div class="b">${m.id in fresh ? `<button class="btn main" data-do="update" ${v}>Update</button>` : ''}${on ? `<button class="btn sq" data-do="modup" ${v} ${beside(m.id, -1) ? '' : 'disabled'} aria-label="Move ${esc(m.name)} up" title="Move up">${icon('up')}</button><button class="btn sq" data-do="moddown" ${v} ${beside(m.id, 1) ? '' : 'disabled'} aria-label="Move ${esc(m.name)} down" title="Move down">${icon('down')}</button>` : ''}
<button class="btn ${doomed === m.id ? 'bad' : ''}" data-do="moddelete" ${v}>${doomed === m.id ? 'Really delete?' : 'Delete'}</button></div>`}</div>`;
}
const modPages = {
  'Mods library'() {
    const top = `<div class="row"><h1>Mods library</h1><span class="sp"></span>${lib?.list.some(m => !m.owner && m.from) ? `<button class="btn" data-do="updates" ${st.busy ? 'disabled' : ''}>Check for updates</button>` : ''}<button class="btn" data-do="plain" ${st.game && !st.busy ? '' : 'disabled'}>Start without mods</button><button class="btn main" data-do="modadd" ${st.game && !st.busy ? '' : 'disabled'}>Add mods…</button></div>`;
    if (!st.game) return `${top}<p class="sub">Your mods appear here once Deadlock is found.</p>`;
    if (!lib) return `${top}<p class="sub">Looking at your mods…</p>`;
    const on = lib.list.filter(isOn), off = lib.list.filter(m => !isOn(m)), theirs = lib.list.filter(m => m.owner === 'Deadlock Mod Manager').length;
    const now = JSON.stringify(on.filter(m => !m.owner).map(m => m.id));
    return `${top}<p class="sub">Drop .vpk, .zip, .7z or .rar files anywhere in this window to add them. Close Deadlock before you change anything.</p>
${st.hidden ? '<div class="box"><p class="warn">Deadlock was last started without mods. “Start Deadlock” turns them all on again.</p></div>' : ''}
${theirs ? `<div class="box"><h3>Bring over your mods</h3><p>Deadlock Mod Manager looks after ${theirs === 1 ? '1 pack here. Bring it over to turn it' : `${theirs} packs here. Bring them over to turn them`} on and off in Aimlock. Its own files stay where they are.</p><div class="btns"><button class="btn" data-do="modbring" ${st.busy ? 'disabled' : ''}>${theirs === 1 ? 'Bring it over' : 'Bring them over'}</button></div></div>` : ''}
<div class="${st.busy ? 'off' : ''}" ${st.busy ? 'inert' : ''}><div class="box"><h3>On</h3><p>When two mods change the same thing, the higher one in this list wins.</p>${on.map(modRow).join('') || '<p>No mods are on.</p>'}</div>
${off.length ? `<div class="box"><h3>Off</h3>${off.map(modRow).join('')}</div>` : ''}
<div class="box"><h3>Profiles</h3><p>A profile remembers which mods are on and their order. Click one to switch to it.</p>
<div class="saved">${lib.profiles.map((p, i) => `<span><button data-do="profile" data-v="${i}" aria-pressed="${JSON.stringify(p.on) === now}">${esc(p.name)}</button><button data-do="unprofile" data-v="${i}" aria-label="Delete ${esc(p.name)}" title="Delete">${icon('shut')}</button></span>`).join('')}</div>
<div class="row"><input type="text" id="profile" data-in="profile" value="${esc(called)}" placeholder="Profile name" aria-label="Profile name" maxlength="40"><button class="btn" data-do="keep" ${called.trim() ? '' : 'disabled'}>Save profile</button></div></div></div>`;
  },
};
const enter = { 'Mods library': () => mods() };
// Scrolls along with the mod, so its button stays under the mouse and a second click moves the same mod again.
async function shift(id, by) {
  const l = onIds(), i = l.indexOf(id), j = l.indexOf(beside(id, by)), top = () => button('moddelete', id)?.getBoundingClientRect().top, y = top();
  [l[i], l[j]] = [l[j], l[i]];
  await mods({ Arrange: l });
  $('#main').scrollTop += top() - y || 0;
}
// What to do with text typed or picked in the mods pages, by the box's `data-in`.
const typed = { profile: v => { called = v; render(); } };
const modActs = {
  plain: () => invoke('start_deadlock', { plain: true }),
  modadd: () => mods({ Add: [] }), modbring: () => mods('BringOver'),
  modon: id => { const l = onIds(); return mods({ Arrange: l.includes(id) ? l.filter(x => x !== id) : [...l, id] }); },
  modup: id => shift(id, -1), moddown: id => shift(id, 1),
  moddelete: id => { if (doomed === id) return mods({ Delete: id }); doomed = id; render(); },
  profile: v => mods({ Arrange: lib.profiles[v].on }), unprofile: v => mods({ Profile: [lib.profiles[v].name, false] }),
  keep: () => { const n = called.trim(); if (!n) return; $('#profile').value = called = ''; return mods({ Profile: [n, true] }); },
};
document.addEventListener('change', e => { const id = e.target.dataset.name, n = e.target.value.trim(); if (id && n) mods({ Rename: [id, n] }); else if (id) e.target.value = lib.list.find(m => m.id === id).name; });
