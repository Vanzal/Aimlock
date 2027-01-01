// The Store and Hero skins. Both ask GameBanana directly, and only while they're open. `src/mods.rs` does the downloading.
'use strict';
const SKINS = '33295', OPENS = /\.(vpk|zip|7z|rar)$/i, AWAY = 'Couldn’t reach GameBanana. Check your internet connection and try again.';
const KINDS = [['', 'Everything'], [SKINS, 'Skins'], ['33154', 'Model replacements'], ['31713', 'HUD'], ['sound', 'Sounds'], ['47611', 'Animations'], ['37225', 'Maps'], ['46154', 'Quality of life'], ['33331', 'Gameplay'], ['31710', 'Other']];
const SORTS = [['', 'Popular now'], ['Generic_MostLiked', 'Most liked'], ['Generic_MostDownloaded', 'Most downloaded'], ['Generic_Newest', 'Newest'], ['Generic_LatestUpdated', 'Recently updated']];
// The Store's search and what it found, and the mod that's open: which page it was opened from, and the pack it would update.
const shop = { q: '', cat: '', sort: '', page: 1, n: 0, list: null, error: '', mod: null, from: '', y: 0, old: '' };
// The hero on the Hero skins page, that hero's skins in the Store, and GameBanana's number for each hero.
let wearer = '', rack = { list: null, error: '' }, tags = null, asked = 0, typing = 0;
// Whether pictures marked as sensitive show, here and in the library.
let bare = localStorage.bare === '1';
const bareSwitch = () => toggle('Show sensitive pictures', 'bare', bare);

async function gb(path, raw) {
  let r;
  try { r = await (await fetch(`https://gamebanana.com/apiv11/${path}`, { signal: AbortSignal.timeout(30000) })).json(); } catch { throw AWAY; }
  if (r._sErrorCode && !raw) throw r._sErrorCode === 'NO_SUCH_RECORD' ? 'That mod isn’t on GameBanana any more.' : 'GameBanana couldn’t answer that. Try again in a minute.';
  return r;
}
const model = sound => sound ? 'Sound' : 'Mod';
const picture = (i, s) => i && `${i._sBaseUrl}/${i[s] || i._sFile}`;
const brief = r => ({ id: r._idRow, sound: r._sModelName === 'Sound', name: r._sName, by: r._aSubmitter?._sName || '', kind: r._aRootCategory?._sName || '', likes: r._nLikeCount || 0, hidden: r._sInitialVisibility !== 'show', pic: r._sImageUrl || picture(r._aPreviewMedia?._aImages?.[0], '_sFile530') });
async function browse({ cat, q, sort, page }, per) {
  // A comma would split the search in two.
  q = q.replace(/,/g, ' ').trim();
  if (!cat && !q && !sort) {
    const seen = new Set(), list = (await gb('Game/20948/TopSubs')).filter(r => !seen.has(r._idRow) && seen.add(r._idRow)).map(brief);
    return { list, n: list.length };
  }
  const where = cat && cat !== 'sound' ? `_aFilters[Generic_Category]=${cat}` : '_aFilters[Generic_Game]=20948';
  const r = await gb(`${model(cat === 'sound')}/Index?_nPerpage=${per}&_nPage=${page}&${where}&_sSort=${sort || 'Generic_MostLiked'}${q ? `&_aFilters[Generic_Name]=contains,${encodeURIComponent(q)}` : ''}`);
  return { list: r._aRecords.map(brief), n: r._aMetadata._nRecordCount };
}
const PER = 24;
async function find(page = 1) {
  const me = ++asked;
  typing = clearTimeout(typing);
  Object.assign(shop, { page, list: null, error: '' });
  render(); $('#main').scrollTop = 0;
  let r;
  try { r = await browse(shop, PER); } catch (e) { r = { error: e }; }
  if (me !== asked) return;
  Object.assign(shop, r); render();
}
async function open(id, sound, old = '') {
  // A search still waiting to start runs when the user comes back.
  if (typing) { typing = clearTimeout(typing); shop.list = null; }
  if (!shop.mod) { shop.y = $('#main').scrollTop; shop.from = page; }
  shop.old = old; shop.mod = { id, sound }; page = 'Store';
  render(); $('#main').scrollTop = 0;
  let m;
  try { m = await gb(`${model(sound)}/${id}/ProfilePage`); } catch (e) { m = { error: e }; }
  if (shop.mod?.id !== id || shop.mod.sound !== sound) return;
  shop.mod = { id, sound, ...m }; render();
}
async function install(id, file, sound, old) {
  const was = old && lib?.list.find(m => m.id === old)?.set;
  await mods({ Download: { id, file, sound, replace: old || null, bare } });
  const got = lib?.list.filter(m => isOn(m) && m.from?.file === file && m.from.sound === sound) || [];
  if (lib?.list.some(m => m.from?.file === file)) delete fresh[was];
  // A new skin is put on, or the player's own colours would cover it. Other parts of the same mod stay on with it.
  const heroes = st.heroes.map(h => h[0]).filter(h => skins(h).some(m => got.includes(m)));
  if (!old && heroes.length) {
    const done = note, parts = lib.list.filter(m => isOn(m) && m.from?.id === id && m.from.sound === sound);
    await wear(heroes, [...new Set([...got, ...parts].map(m => m.id))]);
    note ??= done;
  }
  else if (got.length) tell(lib.mods.filter(m => m.id === got[0].set));
  render();
}
// Says so when something that was just turned on doesn't fully show.
function tell(l) {
  const m = l.find(m => m.loses.length), n = m?.loses.length;
  if (m) say(`${m.name} is on, but ${n === 1 ? `${modOf(m.loses[0][0]).name} replaces` : `${n} other mods replace`} part of it. Move it up in Mods library if it should win.`, 'warn');
}
async function updates() {
  const have = lib.list.filter(m => !m.owner && m.from);
  fresh = {};
  say('Checking GameBanana for updates…');
  for (const sound of [false, true]) {
    let ids = [...new Set(have.filter(m => m.from.sound === sound).map(m => m.from.id))];
    while (ids.length) {
      const r = await gb(`${model(sound)}/Multi?_csvRowIds=${ids.slice(0, 50)}&_csvProperties=_idRow,_aFiles`, true);
      // One mod that was taken down makes GameBanana refuse the whole list, so ask again without it.
      const gone = +/\.(\d+)/.exec(r._aErrorData?._csvRowIds?._sErrorMessage)?.[1];
      if (ids.includes(gone)) { ids = ids.filter(i => i !== gone); continue; }
      if (!Array.isArray(r)) throw 'GameBanana couldn’t answer that. Try again in a minute.';
      for (const x of r) {
        const now = (x._aFiles || []).filter(f => !f._bIsArchived && OPENS.test(f._sFile));
        // With several files, only the user knows which one they use.
        for (const m of have) if (m.from.id === x._idRow && m.from.sound === sound && now.some(f => f._tsDateAdded > m.from.date)) fresh[m.set] = now.length === 1 ? now[0]._idRow : 0;
      }
      ids = ids.slice(50);
    }
  }
  if (lib.list.some(m => m.from && !m.picture)) await mods({ Pictures: bare });
  const n = Object.keys(fresh).length;
  say(n ? `${n === 1 ? '1 mod has' : `${n} mods have`} an update.` : 'Your mods are up to date.', n ? 'plain' : 'ok');
  render();
}

// ---- Hero skins ----
const bareName = s => s.toLowerCase().replace(/^the /, '').replace(/[^a-z]/g, '');
const tagOf = id => tags?.find(t => bareName(t[1]) === bareName(heroName(id)))?.[0];
// A pack that touches many heroes is an overhaul, and CompLock's are performance tweaks. Neither is a skin.
const skins = h => (lib?.list || []).filter(m => m.id !== 'look' && m.owner !== 'CompLock' && m.kinds.includes('Skins') && m.heroes.length < 4 && m.heroes.includes(h));
// The heroes' portraits by hero, from deadlock-api.com: null until asked, {} while waiting or if it failed. They're only decoration, so a failure leaves the names alone.
let portraits = null;
async function getPortraits() {
  if (portraits) return;
  portraits = {};
  try {
    const r = await fetch('https://api.deadlock-api.com/v1/assets/heroes?only_active=true', { signal: AbortSignal.timeout(30000) });
    if (!r.ok) throw r.status;
    portraits = Object.fromEntries((await r.json()).map(h => [h.class_name, h.images?.icon_image_small_webp]));
  } catch { portraits = null; }
  if (page === 'Hero skins') render();
}
// Skins cover the player's own colours on purpose, so that needs no warning.
const wear = (heroes, picks) => { seen = true; return mods({ Arrange: dress(heroes, picks) }); };
// A mod's packs that belong to a hero's skin. Its sounds and shared files may not name any hero.
const partsFor = (set, h) => lib.list.filter(m => m.set === set && m.heroes.length < 4 && (m.heroes.includes(h) || !m.heroes.length));
// What a hero puts on from a mod: the options picked for them, with the biggest if none of those is a skin.
function outfit(set, h) {
  const own = skins(h).filter(m => m.set === set), l = partsFor(set, h).filter(m => m.pick);
  return stack(own.some(m => m.pick) ? l : [...l, stack(own).at(-1)]).map(m => m.id);
}
// The mods to have on when these heroes wear these skins. Skins go first, so nothing covers them, and the others only make room.
function dress(heroes, picks) {
  const on = lib.list.filter(m => isOn(m) && !m.owner && !picks.includes(m.id)), off = new Set(heroes.flatMap(h => skins(h).flatMap(m => partsFor(m.set, h))));
  // Files without a hero stay while another hero still wears something from the same mod.
  const stays = m => !off.has(m) || !m.heroes.length && on.some(x => x.set === m.set && x.heroes.length && !off.has(x));
  return inOrder([...picks.map(id => ({ id, slot: 0 })), ...on.filter(stays)]);
}
async function loadTags() { tags ||= (await gb(`Mod/Categories?_idCategoryRow=${SKINS}&_sSort=a_to_z&_bShowEmpty=true`)).map(c => [String(c._idRow), c._sName]); }
async function hang() {
  const h = wearer;
  rack = { list: null, error: '' }; render();
  let r;
  try {
    await loadTags();
    const cat = tagOf(h);
    r = await browse({ cat: cat || SKINS, q: cat ? '' : heroName(h), sort: 'Generic_MostLiked', page: 1 }, 12);
  } catch (e) { r = { error: e }; }
  if (h === wearer) { rack = { list: null, error: '', ...r }; render(); }
}

// ---- Drawing ----
const pic = (url, hidden) => hidden && !bare ? '<span class="pic none">Sensitive picture</span>' : url ? `<img class="pic" src="${esc(url)}" alt="" loading="lazy">` : `<span class="pic none">${icon('Mods library')}</span>`;
const had = m => lib?.list.some(x => x.from?.id === m.id && x.from.sound === m.sound);
const goods = l => `<div class="cards shop">${l.map(m => `<button class="card" data-do="look" data-v="${m.id}" data-sound="${m.sound ? 1 : ''}">${pic(m.pic, m.hidden)}<div><b title="${esc(m.name)}">${esc(m.name)}</b><span>${[had(m) ? '<em>In your library</em>' : '', esc(m.by), m.likes ? `${num(m.likes)} likes` : ''].filter(Boolean).join(' · ')}</span></div></button>`).join('')}</div>`;
const failedBox = (e, act) => `<div class="box"><p class="warn">${esc(e)}</p><div class="btns"><button class="btn" data-do="${act}">Try again</button></div></div>`;
const choice = (id, name, list, v) => `<select data-in="${id}" aria-label="${name}">${list.map(([k, n]) => `<option value="${esc(k)}" ${k === v ? 'selected' : ''}>${esc(n)}</option>`).join('')}</select>`;
// Descriptions are someone else's HTML. Only their words are used.
const wordsOf = html => new DOMParser().parseFromString(html.replace(/<li[^>]*>/gi, '$&• ').replace(/<br[^>]*>|<\/(p|div|li|h\d)>/gi, '$&\n'), 'text/html').body.textContent.replace(/[ \t]+\n/g, '\n').replace(/\n{3,}/g, '\n\n').trim();
const num = n => (n || 0).toLocaleString('en-GB');
const day = t => new Date(t * 1000).toLocaleDateString('en-GB', { day: 'numeric', month: 'short', year: 'numeric' });

function modPage(m) {
  const back = `<div class="row"><button class="btn" data-do="shopback">Back</button><span class="sp"></span>${m._sName ? `<button class="btn" data-do="page">Open on GameBanana</button>` : ''}</div>`;
  if (m.error) return `${back}${failedBox(m.error, 'again')}`;
  if (!m._sName) return `${back}<p class="sub">Opening the mod…</p>`;
  const hide = m._sInitialVisibility !== 'show' && !bare, shots = m._aPreviewMedia?._aImages || [], song = m._aPreviewMedia?._aMetadata?._sAudioUrl, text = wordsOf(m._sText || '');
  const all = (m._aFiles || []).filter(f => !f._bIsArchived), mine = (lib?.list || []).filter(x => !x.owner && x.from?.id === m.id && x.from.sound === m.sound);
  const old = mine.find(x => x.id === shop.old) || mine.find(isOn) || mine[0];
  const row = f => {
    const no = !OPENS.test(f._sFile) ? 'Aimlock can’t open this kind of file' : f._sAvResult !== 'clean' ? 'Not cleared by GameBanana’s virus scan' : '';
    const get = (words, cls, id) => `<button class="btn ${cls}" data-do="get" data-v="${f._idRow}" data-old="${esc(id)}" ${st.game && !st.busy ? '' : 'disabled'}>${words}</button>`;
    return `<div class="mod file"><div><b>${esc(f._sFile)}</b><small>${[f._sDescription && esc(f._sDescription), size(f._nFilesize), day(f._tsDateAdded)].filter(Boolean).join(' · ')}</small>${no ? `<small class="warn">${no}.</small>` : ''}</div>
<div class="b">${no ? '' : mine.some(x => x.from.file === f._idRow) ? '<span class="quiet">In your library</span>' : old ? get('Add as well', '', '') + get('Use instead', 'main', old.id) : get('Install', 'main', '')}</div></div>`;
  };
  return `${back}<h1>${esc(m._sName)}</h1><p class="sub">By ${esc(m._aSubmitter?._sName || 'unknown')} · ${num(m._nLikeCount)} likes · ${num(m._nDownloadCount)} downloads · updated ${day(m._tsDateUpdated || m._tsDateAdded)}</p>
${hide && shots.length ? '<div class="box"><p>The author marked this mod’s pictures as sensitive.</p><div class="btns"><button class="btn" data-do="bare">Show sensitive pictures</button></div></div>' : shots.length ? `<div class="shots">${shots.map(i => `<img src="${esc(picture(i, '_sFile530'))}" alt="" loading="lazy">`).join('')}</div>` : ''}
${song ? `<audio controls preload="none" src="${esc(song)}"></audio>` : ''}
<div class="box"><h3>Files</h3>${old ? `<p>You have ${esc(old.title)}. “Use instead” swaps it for the file you pick.</p>` : all.length > 1 ? '<p>Often these are versions of the same mod, so read what each one is for.</p>' : ''}${all.map(row).join('') || '<p>There’s nothing to download.</p>'}${st.game ? '' : '<p class="warn">Deadlock has to be found before you can install mods.</p>'}</div>
${text ? `<div class="box"><h3>About this mod</h3><p class="long">${esc(text)}</p></div>` : ''}`;
}
Object.assign(modPages, {
  Store() {
    if (shop.mod) return modPage(shop.mod);
    const narrow = shop.cat || shop.q.trim(), pages = Math.ceil(shop.n / PER);
    const kinds = [...KINDS, ...(tags || []).map(([id, n]) => [id, `Skins: ${n}`])], sorts = narrow ? SORTS.slice(1) : SORTS;
    return `<div class="row"><h1>Store</h1><span class="sp"></span>${bareSwitch()}</div><p class="sub">Mods made by the community, from gamebanana.com. Aimlock only goes online here, in Hero skins, in Stats and when you check for updates, get missing pictures, bring mods over or switch on sensitive pictures.</p>
<div class="row"><input type="text" id="search" data-in="search" value="${esc(shop.q)}" placeholder="Search by name" aria-label="Search by name" maxlength="60" spellcheck="false">${choice('kind', 'Kind', kinds, shop.cat)}${choice('sort', 'Order', sorts, shop.sort || (narrow ? 'Generic_MostLiked' : ''))}</div>
${shop.error ? failedBox(shop.error, 'retry') : !shop.list ? '<p class="sub">Asking GameBanana…</p>' : shop.list.length ? goods(shop.list) : '<p class="sub">Nothing found. Try fewer or other words.</p>'}
${shop.list && (narrow || shop.sort) && pages > 1 ? `<div class="row pages"><button class="btn" data-do="turn" data-v="-1" ${shop.page > 1 ? '' : 'disabled'}>Previous</button><span class="quiet">Page ${shop.page} of ${pages}</span><button class="btn" data-do="turn" data-v="1" ${shop.page < pages ? '' : 'disabled'}>Next</button></div>` : ''}`;
  },
  'Hero skins'() {
    const own = skins(wearer), racks = (lib?.mods || []).filter(m => m.parts.some(p => own.includes(p))), worn = m => m.parts.some(p => own.includes(p) && isOn(p)), on = own.some(isOn), busy = st.busy ? 'disabled' : '', any = st.heroes.some(([h]) => skins(h).some(m => !m.owner));
    const top = `<div class="row"><h1>Hero skins</h1><span class="sp"></span><button class="btn" data-do="shuffle" ${any && !st.busy ? '' : 'disabled'}>Shuffle all heroes</button></div>`;
    if (!st.heroes.length) return `${top}<p class="sub">Heroes appear here once Deadlock is found.</p>`;
    return `${top}<p class="sub">Pick a hero, then the skin to wear. Only you see it, and it covers your own colours on that hero. Close Deadlock before you change anything.</p>
<div class="chips tight">${st.heroes.map(([id, n]) => { const w = skins(id).filter(isOn).length; return `<button class="chip" data-do="wearer" data-v="${esc(id)}" aria-pressed="${id === wearer}">${portraits ? `<img class="face" ${portraits[id] ? `src="${esc(portraits[id])}"` : ''} alt="">` : ''}${esc(n)}${w ? '<i class="dot" title="Wears a skin"></i>' : ''}</button>`; }).join('')}</div>
<div class="row above"><h3>${esc(heroName(wearer))} in your library</h3><span class="sp"></span>${racks.filter(worn).map(options).join('')}</div>
${!lib ? '<p class="sub">Looking at your mods…</p>' : `<div class="cards shop"><button class="card" data-do="wear" data-v="" aria-pressed="${!on}" ${busy}><span class="pic none">${icon('Heroes')}</span><div><b>Default</b><span>The game’s own look</span></div></button>${racks.map(m => `<button class="card" data-do="wear" data-v="${esc(m.id)}" aria-pressed="${worn(m)}" ${m.owner ? 'disabled' : busy}>${pic(face(m) || bare && m.from?.image)}<div><b title="${esc(m.name)}">${esc(m.name)}</b><span>${m.owner ? esc(m.owner) : [worn(m) ? 'Wearing' : size(m.size), m.parts.length > 1 && `${m.parts.length} options`].filter(Boolean).join(' · ')}</span></div></button>`).join('')}</div>`}
<div class="row"><h3>More for ${esc(heroName(wearer))}</h3><button class="btn" data-do="more">See all in the Store</button></div>
${rack.error ? failedBox(rack.error, 'rehang') : !rack.list ? '<p class="sub">Asking GameBanana…</p>' : rack.list.length ? goods(rack.list) : '<p class="sub">Nobody has made one yet.</p>'}`;
  },
});
Object.assign(enter, {
  Store: clicked => { if (clicked) shop.mod = null; render(); if (!lib) mods(); if (!shop.list && !shop.mod) find(); loadTags().then(render, () => {}); },
  'Hero skins': clicked => { getPortraits(); wearer ||= slot || st.heroes[0]?.[0] || ''; mods(); if (wearer && (clicked ? !rack.list : !rack.list && !rack.error)) hang(); },
});
Object.assign(typed, {
  search: v => { shop.q = v; clearTimeout(typing); typing = setTimeout(find, 500); },
  kind: v => { shop.cat = v; find(); }, sort: v => { shop.sort = v; find(); },
});
Object.assign(modActs, {
  look: (v, d) => open(+v, !!d.sound), again: () => open(shop.mod.id, shop.mod.sound, shop.old), page: () => invoke('open_page', { id: shop.mod.id, sound: shop.mod.sound }),
  shopback: () => { shop.mod = null; page = shop.from; render(); $('#main').scrollTop = shop.y; if (page === 'Store' && !shop.list) return find(); },
  get: (v, d) => install(shop.mod.id, +v, shop.mod.sound, d.old), retry: () => find(shop.page), turn: v => find(shop.page + +v), rehang: hang,
  bare: () => { bare = !bare; localStorage.bare = bare ? '1' : '0'; render(); if (bare && !st.busy && (!lib || lib.list.some(m => m.from && !m.picture))) return mods({ Pictures: true }); },
  updates, update: id => { const { from: f, parts: [m] } = modOf(id); return fresh[id] ? install(f.id, fresh[id], f.sound, m.id) : open(f.id, f.sound, m.id); },
  wearer: v => { wearer = v; return hang(); }, more: () => { shop.cat = tagOf(wearer) || SKINS; shop.q = tagOf(wearer) ? '' : heroName(wearer); shop.sort = ''; shop.list = null; go('Store'); },
  wear: v => wear([wearer], v ? outfit(v, wearer) : []),
  shuffle: () => {
    const own = st.heroes.map(([h]) => [h, skins(h).filter(m => !m.owner)]).filter(x => x[1].length);
    return wear(own.map(x => x[0]), [...new Set(own.flatMap(([h, s]) => { const sets = [...new Set(s.map(m => m.set))]; return outfit(sets[Math.floor(Math.random() * sets.length)], h); }))]);
  },
});
