// The Store, Hero skins and Home's mods. They ask GameBanana directly, and only while they're open. `src/mods.rs` does the downloading.
'use strict';
const SKINS = '33295', OPENS = /\.(vpk|zip|7z|rar)$/i, AWAY = 'Couldn’t reach GameBanana. Check your internet connection and try again.';
const KINDS = [['', 'All categories'], [SKINS, 'Skins'], ['33154', 'Model replacements'], ['31713', 'HUD'], ['47611', 'Animations'], ['37225', 'Maps'], ['46154', 'Quality of life'], ['33331', 'Gameplay'], ['31710', 'Other']];
const SORTS = [['', 'Popular now'], ['Generic_MostLiked', 'Most liked'], ['Generic_MostDownloaded', 'Most downloaded'], ['Generic_Newest', 'Newest'], ['Generic_LatestUpdated', 'Recently updated']];
// Deadlock's update of 16 October 2026 moved every hero's camera, which broke the skins made before it.
const BROKE = Date.UTC(2026, 9, 16) / 1000;
// The Store's search and what it found. `not` hides what matches the picked hero and category instead of showing it, `nsfw` is 'hide' or 'only',
// and `fresh` hides outdated mods. `page` is the next one to ask GameBanana for, and `done` means there are no more.
// `mod` is the one whose page is open, and `from` is the page it was opened from.
// An open mod has its `set` if it's in the library, GameBanana's numbers if it has any, and in `data` what GameBanana says about it.
// `kept` is what was saved when it was downloaded. It shows until GameBanana answers, which makes the page `live`.
const shop = { q: '', hero: '', cat: '', sound: false, sort: '', not: false, nsfw: '', fresh: false, page: 1, list: null, done: false, busy: false, error: '', mod: null, from: 'Store' };
// The hero on the Hero skins page, that hero's skins in the Store, and GameBanana's number for each hero.
let wearer = '', rack = { list: null, error: '' }, tags = null, asked = 0, typing = 0;
// Whether pictures marked as sensitive show, here and in the library.
let bare = localStorage.bare === '1';
const bareSwitch = () => toggle('Show sensitive pictures', 'bare', bare);

async function gb(path, raw) {
  let r;
  try { r = await (await fetch(`https://gamebanana.com/apiv11/${path}`, { signal: AbortSignal.timeout(30000) })).json(); } catch { throw AWAY; }
  if (r._sErrorCode && !raw) throw r._sErrorCode === 'NO_SUCH_RECORD' ? 'That mod isn’t on GameBanana any more.' : r._sErrorCode === 'COMMENT_MODE_HIDDEN' ? 'The author has hidden the comments on this mod.' : 'GameBanana couldn’t answer that. Try again in a minute.';
  return r;
}
const model = sound => sound ? 'Sound' : 'Mod';
const picture = (i, s) => i && `${i._sBaseUrl}/${i[s] || i._sFile}`;
const catOf = c => c?._sProfileUrl?.split('/').pop();
const brief = r => ({ id: r._idRow, sound: r._sModelName === 'Sound', root: catOf(r._aRootCategory), sub: catOf(r._aSubCategory), old: !!r._bIsObsolete, name: r._sName, by: r._aSubmitter?._sName || '', kind: r._aRootCategory?._sName || '', likes: r._nLikeCount || 0, got: r._nDownloadCount, at: r._tsDateModified || r._tsDateAdded, hidden: r._sInitialVisibility !== 'show', pic: r._sImageUrl || picture(r._aPreviewMedia?._aImages?.[0], '_sFile530'), big: r._sImageUrl?.replace(/\/[\d-]+_([^/]*)$/, '/$1') || picture(r._aPreviewMedia?._aImages?.[0], '_sFile') });
async function browse({ sound, cat, q, sort, page }, per) {
  // Without an order it's GameBanana's short list of what's popular now, and the most liked ones after that.
  if (!sort && page === 1) return { list: (await gb('Game/20948/TopSubs')).map(brief), done: false };
  // A comma would split the search in two.
  q = q.replace(/,/g, ' ').trim();
  const where = cat ? `_aFilters[Generic_Category]=${cat}` : '_aFilters[Generic_Game]=20948';
  const r = await gb(`${model(sound)}/Index?_nPerpage=${per}&_nPage=${sort ? page : page - 1}&${where}&_sSort=${sort || 'Generic_MostLiked'}${q ? `&_aFilters[Generic_Name]=contains,${encodeURIComponent(q)}` : ''}`);
  return { list: r._aRecords.map(brief), done: r._aMetadata._bIsComplete };
}
// "Popular now" only covers mods, and GameBanana can't narrow it down.
const narrow = () => !!(shop.sound || shop.hero || shop.cat || shop.q.trim());
const sorting = () => shop.sort || (narrow() ? 'Generic_MostLiked' : '');
// GameBanana can't leave these out itself, so it's done here. `kin` is the picked hero's category and the ones inside it.
let kin = [];
const wanted = m => !(shop.nsfw && m.hidden !== (shop.nsfw === 'only')) && !(shop.fresh && (m.old || !m.sound && m.at < BROKE)) && !(shop.not && !shop.sound && (kin.includes(m.sub) || m.root === shop.cat));
// Starts the Store's list again, or adds to it with `more`. Only about one mod in sixteen is sensitive, so looking for just those takes bigger steps.
async function find(more) {
  if (more && (!shop.list || shop.busy || shop.done || shop.error || typing)) return;
  const me = ++asked, step = shop.nsfw === 'only' ? 4 : 1;
  typing = clearTimeout(typing);
  if (!more) Object.assign(shop, { page: 1, list: null, done: false });
  Object.assign(shop, { busy: true, error: '' });
  if (!more) { render(); $('#main').scrollTop = 0; }
  const ask = { sound: shop.sound, cat: shop.not || shop.sound ? '' : shop.hero || shop.cat, q: shop.q, sort: sorting() };
  try {
    const inside = !shop.not || !shop.hero ? [] : kin[0] === shop.hero ? kin : [shop.hero, ...(await gb(`Mod/Categories?_idCategoryRow=${shop.hero}&_sSort=a_to_z&_bShowEmpty=true`)).map(c => String(c._idRow))];
    const got = await Promise.all(Array.from({ length: step }, (_, i) => browse({ ...ask, page: shop.page + i }, 50)));
    if (me !== asked) return;
    kin = inside;
    // GameBanana repeats mods from one page to the next.
    const key = m => `${m.sound} ${m.id}`, seen = new Set(shop.list?.map(key)), l = got.flatMap(r => r.list).filter(m => !seen.has(key(m)) && seen.add(key(m)));
    if (shop.fresh) { await count(l); if (me !== asked) return; }
    const add = l.filter(wanted);
    Object.assign(shop, { list: [...shop.list || [], ...add], page: shop.page + step, done: got.some(r => r.done) });
    if (!shop.fresh) count(add);
  } catch (e) { if (me !== asked) return; shop.error = e; }
  shop.busy = false; render(); near();
}
// Gets more before the user reaches the end of the list.
function near() { const m = $('#main'); if (page === 'Store' && m.scrollHeight - m.scrollTop < 3 * m.clientHeight) find(true); }
document.addEventListener('scroll', near, true);
addEventListener('resize', near);
// Lists come without downloads and some dates, which take one more request. They're only extra, so a failure leaves them out.
async function count(l) {
  for (const sound of [false, true]) {
    const ids = l.filter(m => m.sound === sound).map(m => m.id);
    if (ids.length) try { for (const x of await gb(`${model(sound)}/Multi?_csvRowIds=${ids}&_csvProperties=_idRow,_nDownloadCount,_nLikeCount,_tsDateUpdated,_tsDateAdded,_bIsObsolete`)) Object.assign(l.find(m => m.id === x._idRow && m.sound === sound) || {}, { got: x._nDownloadCount, likes: x._nLikeCount, at: x._tsDateUpdated || x._tsDateAdded, old: !!x._bIsObsolete }); } catch { /* The list stays as it is. */ }
  }
  render();
}
async function open(id, sound, set = '', tab = 'Overview') {
  if (page !== 'Mod') { leave(); shop.from = page; }
  const m = shop.mod = { id, sound, set, tab, data: null, error: '', kept: null, live: false };
  doomed = ''; page = 'Mod'; render(); $('#main').scrollTop = 0;
  if (!id) return;
  const asked = gb(`${model(sound)}/${id}/ProfilePage`).then(d => { m.data = d; m.live = true; }, e => { m.error = e; });
  if (owned(m)) { m.kept = await invoke('details', { id, sound }); m.data ||= m.kept?.about; if (shop.mod === m) render(); }
  await asked;
  if (shop.mod === m) render();
}
// The changelog and the comments are only asked for when someone looks at them. The changelog is saved with the mod, and comments aren't.
const LEAVES = { Changelog: 'Updates', Comments: 'Posts' }, leafOf = r => r?._aRecords && { list: r._aRecords, n: r._aMetadata._nRecordCount };
async function leaf(tab) {
  const m = shop.mod;
  m.tab = tab; render();
  if (!LEAVES[tab] || m[tab] && !m[tab].error) return;
  const kept = tab === 'Changelog' && leafOf(m.kept?.log);
  m[tab] = kept || {}; render();
  try { m[tab] = leafOf(await gb(`${model(m.sound)}/${m.id}/${LEAVES[tab]}?_nPage=1&_nPerpage=15`)) || { list: [], n: 0 }; } catch (e) { m[tab] = kept || { error: e }; }
  if (shop.mod === m) render();
}
// The files Aimlock can install, and the library's version of an open mod.
const usable = d => (d?._aFiles || []).filter(f => !f._bIsArchived && OPENS.test(f._sFile) && f._sAvResult === 'clean');
function owned(m) {
  const l = (lib?.mods || []).filter(x => x.id === m.set || m.id && x.from?.id === m.id && x.from.sound === m.sound);
  return l.find(x => x.id === m.set) || l.find(isOn) || l[0];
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
  fresh = {}; checked = false;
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
  checked = true;
  if (lib.list.some(m => m.from && (!m.picture || !by(m) || !m.kept))) await mods({ Pictures: bare });
  const n = Object.keys(fresh).length;
  say(n ? `${n === 1 ? '1 mod has' : `${n} mods have`} an update.` : 'Your mods are up to date.', n ? 'plain' : 'ok');
  render();
}

// ---- Hero skins ----
const bareName = s => s.toLowerCase().replace(/^the /, '').replace(/[^a-z]/g, '');
const tagOf = id => tags?.find(t => bareName(t[1]) === bareName(heroName(id)))?.[0];
// A pack that touches many heroes is an overhaul, and CompLock's are performance tweaks. Neither is a skin.
const skins = h => (lib?.list || []).filter(m => m.id !== 'look' && m.owner !== 'CompLock' && m.kinds.includes('Skins') && m.heroes.length < 4 && m.heroes.includes(h));
// The heroes' portraits by hero and by name, from deadlock-api.com: null until asked, {} while waiting or if it failed. They're only decoration, so a failure leaves the names alone.
let portraits = null;
async function getPortraits() {
  if (portraits) return;
  portraits = {};
  try {
    const r = await fetch('https://api.deadlock-api.com/v1/assets/heroes?only_active=true', { signal: AbortSignal.timeout(30000) });
    if (!r.ok) throw r.status;
    portraits = Object.fromEntries((await r.json()).flatMap(h => [h.class_name, bareName(h.name)].map(k => [k, h.images?.icon_image_small_webp])));
  } catch { portraits = null; }
  render();
}
const faceOf = name => portraits?.[bareName(name)];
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
  if (h === wearer) { rack = { list: null, error: '', ...r }; render(); if (rack.list) count(rack.list); }
}

// ---- Home's mods ----
// The kinds of mod on Home. `rows` holds the popular ones of each, asked for once: null until then, {} while waiting.
// `star` is what the banner shows: a kind, 'look' for the player's own look, or '' for the week's featured mod.
const SHELVES = [[SKINS, 'Skins'], ['33331', 'Gameplay'], ['31713', 'HUD'], ['33154', 'Models'], ['37225', 'Maps'], ['47611', 'Animations'], ['46154', 'Quality of life']];
const ERAS = { today: 'Featured today', week: 'Featured this week', month: 'Featured this month' };
const front = { rows: null, top: [], error: '', star: '' };
const popular = () => localStorage.popular !== '0', stocked = () => popular() && front.rows?.[SKINS];
// The featured mod of a kind, or its most popular one. One with a covered picture only if there's no other.
function starOf(c) { const l = [...front.top.filter(m => m.cat === c), ...front.rows[c]]; return l.find(m => !m.hidden || bare) || l[0]; }
async function restock() {
  if (!popular() || front.rows) return;
  Object.assign(front, { rows: {}, error: '' }); render(); getPortraits();
  try {
    const [top, ...rows] = await Promise.all([gb('Game/20948/TopSubs'), ...SHELVES.map(([cat]) => browse({ cat, q: '', sort: 'Generic_MostDownloaded', page: 1 }, 12))]), all = rows.flatMap(r => r.list);
    front.top = top.sort((a, b) => (b._sPeriod === 'week') - (a._sPeriod === 'week')).map(r => Object.assign(all.find(m => m.id === r._idRow) || brief(r), { era: ERAS[r._sPeriod] || 'Featured', cat: /\d+$/.exec(r._aRootCategory?._sProfileUrl)?.[0] }));
    front.rows = Object.fromEntries(SHELVES.map(([c], i) => [c, rows[i].list]));
    render();
    const stars = SHELVES.map(([c]) => starOf(c)).filter(Boolean);
    // The words on the banner are only extra, so a failure leaves them out.
    try { for (const x of await gb(`Mod/Multi?_csvRowIds=${stars.map(m => m.id)}&_csvProperties=_idRow,_sDescription,_sText`)) stars.find(m => m.id === x._idRow).about = (x._sDescription || wordsOf(x._sText || '')).replace(/\s+/g, ' ').slice(0, 240); } catch { /* The banner has its name and picture. */ }
    count([...new Set([...stars, ...all])]);
  } catch (e) { Object.assign(front, { rows: null, error: typeof e === 'string' ? e : AWAY }); render(); }
}
// The Store, looking for one thing.
function shopFor(cat, sort = '', q = '', hero = '') { Object.assign(shop, { cat, sort, q, hero, sound: false, not: false, list: null }); go('Store'); }

// ---- Drawing ----
const pic = (url, hidden, sound) => hidden && !bare ? '<span class="pic none">Sensitive picture</span>' : url ? `<img class="pic" src="${esc(url)}" alt="" loading="lazy">` : `<span class="pic none">${icon(sound ? 'Sounds' : 'Mods library')}</span>`;
const had = m => lib?.list.some(x => x.from?.id === m.id && x.from.sound === m.sound);
const ware = m => {
  const v = `data-v="${m.id}" data-sound="${m.sound ? 1 : ''}"`, mine = had(m);
  return `<div class="ware"><button class="open" data-do="look" ${v}>${pic(m.pic, m.hidden, m.sound)}<b title="${esc(m.name)}">${esc(m.name)}</b><small>By ${esc(m.by || 'unknown')}</small></button>${Date.now() / 1000 - m.at < 604800 ? `<span class="badge">${icon('Again')}Updated this week</span>` : ''}
<div class="foot"><small>${m.got === undefined ? '' : `<span title="Downloads">${icon('Get')}${num(m.got)}</span>`}<span title="Likes">${icon('Heart')}${num(m.likes)}</span>${m.at ? `<span class="at" title="Last updated">${icon('Date')}${day(m.at)}</span>` : ''}</small>${mine ? `<span class="mine" title="In your library">${icon('ok')}</span>` : `<button class="btn sq" data-do="grab" ${v} aria-label="Install ${esc(m.name)}" title="Install" ${st.game && !st.busy ? '' : 'disabled'}>${icon('Get')}</button>`}</div></div>`;
};
const goods = l => `<div class="goods">${l.map(ware).join('')}</div>`;
// A heading with arrows, over a row that scrolls sideways.
const rail = (id, i, title, html, more = '') => `<div class="row title"><h2>${icon(i)}<span>${title}</span></h2><span class="sp"></span><button class="btn sq bare" data-do="slide" data-v="-1" data-k="${id}" aria-label="Scroll back">${icon('Back')}</button><button class="btn sq bare" data-do="slide" data-v="1" data-k="${id}" aria-label="Scroll on">${icon('Next')}</button>${more}</div>
<div class="reel" id="${id}">${html}</div>`;
const shelf = ([c, n]) => rail(`reel-${c}`, 'Stats', `Popular in <b>${n}</b>`, stocked() ? front.rows[c].map(ware).join('') : '<p class="sub wait">Asking GameBanana…</p>', `<button class="link" data-do="seeall" data-v="${c}">See all ${icon('Next')}</button>`);
const mugs = () => rail('reel-heroes', 'People', 'Browse by <b>hero</b>', st.heroes.map(([id, n]) => `<button class="mug" title="${esc(n)}" data-do="herostore" data-v="${esc(id)}">${portraits?.[id] ? `<img src="${esc(portraits[id])}" alt="" loading="lazy">` : `<span class="none">${icon('Heroes')}</span>`}<b>${esc(n)}</b></button>`).join(''), `<button class="btn" data-do="anyhero">${icon('Again')}Random</button>`);
// Home's banner: a featured mod of the chosen kind, with the kinds below it. `sketch` is the player's own look.
function banner(sketch) {
  if (!popular() || !front.rows) return sketch;
  const c = front.star || stocked() && SHELVES.find(x => x[0] === front.top[0]?.cat)?.[0] || SKINS, m = stocked() && c !== 'look' && starOf(c), hide = m && m.hidden && !bare;
  return `${c === 'look' ? sketch : !m ? `<div class="hero star"><div class="t"><p>${stocked() ? 'Nothing here yet.' : 'Asking GameBanana…'}</p></div></div>`
    : `<div class="hero star">${hide || !m.big ? '' : `<img src="${esc(m.big)}" alt="">`}<div class="t"><em>${m.cat === c ? m.era : 'Most downloaded'}</em><h2 title="${esc(m.name)}">${esc(m.name)}</h2><p class="by">By <b>${esc(m.by || 'unknown')}</b></p>${m.about ? `<p class="about">${esc(m.about)}</p>` : ''}<div class="meta"><span>${SHELVES.find(x => x[0] === c)[1]}</span>${m.got === undefined ? '' : `<span title="Downloads">${icon('Get')}${num(m.got)}</span>`}<span title="Likes">${icon('Heart')}${num(m.likes)}</span>${hide ? '<span>Sensitive picture</span>' : ''}<button data-do="look" data-v="${m.id}" data-sound="">View mod ${icon('Next')}</button></div></div></div>`}
<div class="kinds" role="group" aria-label="Banner">${[...SHELVES, ['look', 'Your look']].map(([k, n]) => `<button data-do="star" data-v="${k}" aria-pressed="${k === c}">${n}</button>`).join('')}</div>`;
}
const failedBox = (e, act) => `<div class="box"><p class="warn">${esc(e)}</p><div class="btns"><button class="btn" data-do="${act}">Try again</button></div></div>`;
const choice = (id, name, list, v) => `<select data-in="${id}" aria-label="${name}">${list.map(([k, n]) => `<option value="${esc(k)}" ${k === v ? 'selected' : ''}>${esc(n)}</option>`).join('')}</select>`;
// The same with the heroes' faces, and in front of it the hero picked. WebView2 from before menus could hold pictures shows only the names in the list.
const heroPick = (id, list, v) => { const f = v && faceOf(list.find(h => h[0] === v)?.[1] || ''); return `<span class="pick">${f ? `<img class="face" src="${esc(f)}" alt="">` : icon('Person')}<select class="facemenu" data-in="${id}" aria-label="Hero">${list.map(([k, n]) => `<option value="${esc(k)}" ${k === v ? 'selected' : ''}>${!portraits ? '' : faceOf(n) ? `<img class="face" src="${esc(faceOf(n))}" alt="" loading="lazy">` : `<span class="face">${icon('Person')}</span>`}${esc(n)}</option>`).join('')}</select></span>`; };
// Descriptions are someone else's HTML. Only their words are used.
const wordsOf = html => new DOMParser().parseFromString(html.replace(/<li[^>]*>/gi, '$&• ').replace(/<br[^>]*>|<\/(p|div|li|h\d)>/gi, '$&\n'), 'text/html').body.textContent.replace(/[ \t]+\n/g, '\n').replace(/\n{3,}/g, '\n\n').trim();
const num = n => (n || 0).toLocaleString('en-GB');
const day = t => new Date(t * 1000).toLocaleDateString('en-GB', { day: 'numeric', month: 'short', year: 'numeric' });
const SPANS = [['year', 31557600], ['month', 2629800], ['week', 604800], ['day', 86400], ['hour', 3600], ['minute', 60]];
function ago(t) {
  const s = Math.max(0, Date.now() / 1000 - t), [unit, n] = SPANS.find(x => s >= x[1]) || ['minute', 60];
  return s < 60 ? 'just now' : new Intl.RelativeTimeFormat('en-GB').format(-Math.floor(s / n), unit);
}
const site = m => `data-do="page" data-v="${m.id}" data-kind="${m.sound ? 'sounds' : 'mods'}"`;

// ---- A mod's page ----
function filesTab(m, mod) {
  const all = (m.data._aFiles || []).filter(f => !f._bIsArchived), mine = (lib?.list || []).filter(x => !x.owner && x.from?.id === m.id && x.from.sound === m.sound), old = mod && !mod.owner ? mod.parts[0] : null;
  const row = f => {
    const no = !OPENS.test(f._sFile) ? 'Aimlock can’t open this kind of file' : f._sAvResult !== 'clean' ? 'Not cleared by GameBanana’s virus scan' : '';
    const get = (words, cls, id) => `<button class="btn ${cls}" data-do="get" data-v="${f._idRow}" data-old="${esc(id)}" ${st.game && !st.busy ? '' : 'disabled'}>${words}</button>`;
    return `<div class="mod file"><div><b>${esc(f._sFile)}</b><small>${[f._sDescription && esc(f._sDescription), size(f._nFilesize), day(f._tsDateAdded), `${num(f._nDownloadCount)} downloads`].filter(Boolean).join(' · ')}</small>${no ? `<small class="warn">${no}.</small>` : ''}</div>
<div class="b">${no ? '' : mine.some(x => x.from.file === f._idRow) ? '<span class="quiet">In your library</span>' : old ? get('Add as well', '', '') + get('Use instead', 'main', old.id) : get('Install', 'main', '')}</div></div>`;
  };
  return `<div class="box"><h3>Files</h3>${old ? `<p>You have ${esc(old.title)}. “Use instead” swaps it for the file you pick.</p>` : all.length > 1 ? '<p>Often these are versions of the same mod, so read what each one is for.</p>' : ''}${all.map(row).join('') || '<p>There’s nothing to download.</p>'}${st.game ? '' : '<p class="warn">Deadlock has to be found before you can install mods.</p>'}</div>`;
}
const SHEETS = {
  Overview(m, mod) {
    const d = m.data, all = d?._aPreviewMedia?._aImages || [], song = m.live && d._aPreviewMedia?._aMetadata?._sAudioUrl, text = wordsOf(d?._sText || ''), hide = d?._sInitialVisibility !== 'show' && !bare;
    if (!d) return `<div class="box"><h3>Description</h3><p>${m.id ? 'Asking GameBanana…' : 'You added this mod from a file, so there’s nothing more to show.'}</p>${mod ? `<dl><dt>Packs</dt><dd>${esc(mod.parts.map(p => p.part || p.name).join(', '))}</dd></dl>` : ''}</div>`;
    const shots = hide || m.live ? all.map(i => [picture(i, '_sFile530'), picture(i, '_sFile')]) : m.kept.shots.map(n => Array(2).fill(`http://picture.localhost/${n}`));
    return `${song ? `<div class="box"><h3>Listen</h3><audio controls preload="none" src="${esc(song)}"></audio></div>` : ''}<div class="box"><h3>Description</h3><p class="long">${esc(text) || 'The author didn’t write one.'}</p></div>
${shots.length ? `<div class="box"><h3>Gallery</h3>${hide ? '<p>The author marked these pictures as sensitive.</p><div class="btns"><button class="btn" data-do="bare">Show sensitive pictures</button></div>' : `<div class="shots">${shots.map(([small, big], n) => `<button data-do="enlarge" data-v="${esc(big)}" aria-label="Picture ${n + 1} of ${shots.length}"><img src="${esc(small)}" alt="" loading="lazy"></button>`).join('')}</div>`}</div>` : ''}`;
  },
  Changelog: m => posts(m, 'Changelog', 'The author hasn’t written about any updates.', r => `<div class="post"><div><b>${esc(r._sName || 'Update')}</b>${r._sVersion ? `<em>${esc(r._sVersion)}</em>` : ''}<small title="${day(r._tsDateAdded)}">${ago(r._tsDateAdded)}</small><p class="long">${esc([...(r._aChangeLog || []).map(c => `• ${c.cat}: ${c.text}`), wordsOf(r._sText || '')].filter(Boolean).join('\n'))}</p></div></div>`),
  Comments: m => posts(m, 'Comments', 'Nobody has commented yet.', r => `<div class="post">${r._aPoster?._sAvatarUrl ? `<img src="${esc(r._aPoster._sAvatarUrl)}" alt="" loading="lazy">` : ''}<div><b>${esc(r._aPoster?._sName || 'Someone')}</b><small title="${day(r._tsDateAdded)}">${ago(r._tsDateAdded)}${r._nReplyCount ? ` · ${r._nReplyCount === 1 ? '1 reply' : `${r._nReplyCount} replies`}` : ''}</small><p class="long">${esc(wordsOf(r._sText || ''))}</p></div></div>`),
  Files: filesTab,
};
function posts(m, tab, none, row) {
  const p = m[tab];
  if (p?.error) return failedBox(p.error, 'leafagain');
  return `<div class="box"><h3>${tab}</h3>${!p?.list ? '<p>Asking GameBanana…</p>' : p.list.length ? p.list.map(row).join('') : `<p>${none}</p>`}${p?.n > p?.list?.length ? `<div class="btns"><button class="btn" ${site(m)}>See all ${num(p.n)} on GameBanana</button></div>` : ''}</div>`;
}
function modPage(m) {
  const d = m.data, mod = owned(m), busy = st.game && !st.busy ? '' : 'disabled';
  if (!d && !mod) return m.error ? failedBox(m.error, 'again') : `<p class="sub">${m.id ? 'Opening the mod…' : 'That mod isn’t there any more.'}</p>`;
  const shots = d?._aPreviewMedia?._aImages || [], cover = m.live && shots.length && (bare || d._sInitialVisibility === 'show') ? picture(shots[0], '_sFile800') : mod && face(mod), name = mod?.name || d._sName;
  const skin = +d?._aSuperCategory?._idRow === +SKINS, kind = d ? d._aSuperCategory?._sName || d._aCategory?._sName || model(m.sound) : kindsOf(mod).join(', '), heroes = mod?.heroes.length ? mod.heroes.length > 3 ? `${mod.heroes.length} heroes` : mod.heroes.map(heroName).join(', ') : skin ? d._aCategory._sName : '';
  const author = d?._aSubmitter?._sName || mod && by(mod), on = mod && isOn(mod), list = (lib?.mods || []).filter(isOn);
  const fact = (i, k, v, more = '') => `<div class="fact">${i.startsWith('http') ? `<img src="${esc(i)}" alt="">` : `<span>${icon(i)}</span>`}<div><small>${k}</small><b title="${esc(v)}">${esc(v)}</b></div>${more}</div>`, when = (i, k, t) => fact(i, k, t ? ago(t) : 'Not recorded');
  const top = [heroes ? fact(m.live && skin && d._aCategory._sIconUrl || 'Heroes', 'Hero', heroes) : fact('Tag', 'Category', d?._aCategory?._sName || kind),
    author && fact(m.live && d._aSubmitter?._sAvatarUrl || 'Person', 'Author', author, d?._aSubmitter?._idRow ? `<button class="link" data-do="page" data-v="${d._aSubmitter._idRow}" data-kind="members">View profile</button>` : ''),
    d && fact('Get', 'Downloads', num(d._nDownloadCount)), d && fact('Heart', 'Likes', num(d._nLikeCount))];
  const low = [d && when('Date', 'Published', d._tsDateAdded), d && when('Date', 'Last updated', d._tsDateUpdated || d._tsDateAdded), mod && when('Get', 'Installed', Math.max(...mod.parts.map(p => p.added))), mod && fact('Folder', 'Size', size(mod.size)), mod && fact('List', 'Load order', on ? `${list.indexOf(mod) + 1} of ${list.length}` : 'Off')];
  const can = usable(d), newer = mod?.from && can.filter(f => f._tsDateAdded > mod.from.date), again = mod?.from?.file && can.some(f => f._idRow === mod.from.file), id = mod && esc(mod.id);
  const get = (f, i, words, cls = '') => `<button class="btn ${cls}" data-do="get" data-v="${f}" data-old="${mod ? esc(mod.parts[0].id) : ''}" ${busy}>${icon(i)}${words}</button>`, pick = (i, words, cls) => `<button class="btn ${cls}" data-do="leaf" data-v="Files">${icon(i)}${words}</button>`;
  const acts = !mod ? (can.length === 1 ? get(can[0]._idRow, 'Get', 'Install', 'main') : can.length ? pick('Get', 'Choose a file', 'main') : '')
    : mod.owner ? `<small>${esc(keeper(mod))}</small>`
    : (newer?.length === 1 ? get(newer[0]._idRow, 'Again', 'Update', 'main') : newer?.length ? pick('Again', 'Update', 'main') : '') + (again ? get(mod.from.file, 'Get', 'Reinstall') : '') + options(mod)
      + `<button class="btn" data-do="naming">${icon('Skin editor')}Rename</button>${toggle(on ? 'Mod on' : 'Mod off', 'modon', on, `data-v="${id}" ${busy}`)}<button class="btn bad" data-do="moddelete" data-v="${id}" ${busy}>${icon('bin')}${doomed === mod.id ? 'Really delete?' : 'Delete mod'}</button>`;
  const leaves = [['Overview', 'Overview', 'plain'], ...d ? [['Changelog', 'Changelog', 'Clock', d._nUpdatesCount || undefined], ['Comments', 'Comments', 'Chat', d._nPostCount || undefined], ['Files', 'Files', 'Copies', (d._aFiles || []).filter(f => !f._bIsArchived).length]] : []], tab = d ? m.tab : 'Overview';
  return `<div class="sheet"><div class="cover ${cover ? '' : 'blank'}">${cover ? `<img src="${esc(cover)}" alt="">` : icon(TILE[kind] || 'Mods library')}<div>${m.naming && mod ? `<input type="text" class="name" id="modname" data-name="${id}" value="${esc(name)}" maxlength="120" spellcheck="false" aria-label="Name">` : `<h1>${esc(name)}</h1>`}<p>${esc(kind)}</p></div></div>
<div class="facts">${top.filter(Boolean).join('')}</div><div class="facts low">${low.filter(Boolean).join('')}</div>
${mod?.loses.length ? `<p class="warn">Partly replaced by ${esc(few(lostTo(mod)))}.</p>` : ''}
<div class="acts">${m.id ? `<button class="link" ${site(m)}>View on GameBanana</button>` : ''}<span class="sp"></span>${acts}</div></div>
${!m.error ? '' : d ? `<p class="sub">${esc(m.error)} These details were saved on ${day(m.kept.at)}.</p>` : failedBox(m.error, 'again')}${leaves.length > 1 ? segs('leaf', leaves, tab, 'About this mod') : ''}
${m.error && !d ? '' : SHEETS[tab](m, mod)}`;
}
// The filter menu. It comes first in its row, so redrawing the row never replaces it while it's open.
const filters = () => `<div id="filters" popover aria-label="Filters"><div class="row"><h3>Filters</h3><button class="link" data-do="unfilter" ${shop.not || shop.nsfw || shop.fresh || shop.sound ? '' : 'disabled'}>Reset</button></div>
<div class="aimed" ${shop.sound ? 'inert' : ''}><div class="row"><span>Match</span>${segs('match', [['', 'Include'], ['not', 'Exclude']], shop.not ? 'not' : '', 'Match')}</div><p class="sub">${shop.sound ? 'Sounds aren’t sorted by hero, so this is only for mods.' : shop.not ? 'Hides the hero and category you picked.' : 'Shows only the hero or category you picked.'}</p></div>
${toggle('Hide NSFW', 'nsfw', shop.nsfw === 'hide', 'data-v="hide"')}${toggle('NSFW only', 'nsfw', shop.nsfw === 'only', 'data-v="only"')}${toggle('Hide outdated', 'fresh', shop.fresh, 'title="Mods from before Deadlock’s update of 16 October 2026, and ones their author marked as outdated"')}${toggle('Audio mods only', 'aisle', shop.sound, `data-v="${shop.sound ? '' : 'sound'}"`)}</div>`;
Object.assign(modPages, {
  Mod: () => modPage(shop.mod),
  Store() {
    const { sound, list } = shop, n = [shop.not && !sound && (shop.hero || shop.cat), shop.nsfw, shop.fresh].filter(Boolean).length;
    const side = (v, n, i, on) => `<button data-do="aisle" data-v="${v}" aria-pressed="${on}">${icon(i)}${n}</button>`;
    return `<div class="head lined"><div><h1>Store</h1><p class="sub">Mods made by the community, from GameBanana</p></div><div class="aisles" role="group" aria-label="What to look for">${side('', 'Mods', 'Mods library', !sound)}${side('sound', 'Sounds', 'Sounds', sound)}</div></div>
<div class="row tools">${filters()}${searchBox('search', shop.q, sound ? 'Search sounds' : 'Search mods')}${sound ? '' : heroPick('shophero', [['', 'All heroes'], ...(tags || [])], shop.hero) + withIcon('Tag', choice('kind', 'Category', KINDS, shop.cat || (shop.hero && !shop.not ? SKINS : '')))}<button class="btn filter" popovertarget="filters">${icon('Filter')}Filters${n ? `<em>${n}</em>` : ''}</button><span class="sp"></span>${bareSwitch()}${withIcon('List', choice('sort', 'Order', narrow() ? SORTS.slice(1) : SORTS, sorting()))}</div>
${list?.length ? goods(list) : ''}
${shop.error ? failedBox(shop.error, 'retry') : !list || !shop.done ? '<p class="sub">Asking GameBanana…</p>' : `<p class="sub">${list.length ? 'That’s everything.' : 'Nothing found. Try other words or fewer filters.'}</p>`}`;
  },
  'Hero skins'() {
    const own = skins(wearer), racks = (lib?.mods || []).filter(m => m.parts.some(p => own.includes(p))), worn = m => m.parts.some(p => own.includes(p) && isOn(p)), on = own.some(isOn), busy = st.busy ? 'disabled' : '', any = st.heroes.some(([h]) => skins(h).some(m => !m.owner));
    const top = head('Hero skins', 'Pick a hero, then the skin to wear. Only you see it, and it covers your own colours on that hero.', `<button class="btn" data-do="shuffle" ${any && !st.busy ? '' : 'disabled'}>${icon('Again')}Shuffle all heroes</button>`);
    if (!st.heroes.length) return `${top}<p class="sub">Heroes appear here once Deadlock is found.</p>`;
    return `${top}<div class="chips tight">${st.heroes.map(([id, n]) => { const w = skins(id).filter(isOn).length; return `<button class="chip" data-do="wearer" data-v="${esc(id)}" aria-pressed="${id === wearer}">${portraits ? `<img class="face" ${portraits[id] ? `src="${esc(portraits[id])}"` : ''} alt="">` : ''}${esc(n)}${w ? '<i class="dot" title="Wears a skin"></i>' : ''}</button>`; }).join('')}</div>
<div class="row above"><h3>${esc(heroName(wearer))} in your library</h3><span class="sp"></span>${racks.filter(worn).map(m => options(m)).join('')}</div>
${!lib ? '<p class="sub">Looking at your mods…</p>' : `<div class="cards shop"><button class="card" data-do="wear" data-v="" aria-pressed="${!on}" ${busy}><span class="pic none">${icon('Heroes')}</span><div><b>Default</b><span>The game’s own look</span></div></button>${racks.map(m => `<button class="card" data-do="wear" data-v="${esc(m.id)}" aria-pressed="${worn(m)}" ${m.owner ? 'disabled' : busy}>${pic(face(m) || bare && m.from?.image)}<div><b title="${esc(m.name)}">${esc(m.name)}</b><span>${m.owner ? esc(m.owner) : [worn(m) ? 'Wearing' : size(m.size), m.parts.length > 1 && `${m.parts.length} options`].filter(Boolean).join(' · ')}</span></div></button>`).join('')}</div>`}
<div class="row"><h3>More for ${esc(heroName(wearer))}</h3><button class="btn" data-do="more">See all in the Store</button></div>
${rack.error ? failedBox(rack.error, 'rehang') : !rack.list ? '<p class="sub">Asking GameBanana…</p>' : rack.list.length ? goods(rack.list) : '<p class="sub">Nobody has made one yet.</p>'}`;
  },
});
Object.assign(enter, {
  Home: restock,
  Store: () => { getPortraits(); if (!lib) mods(); if (!shop.list) find(); else near(); loadTags().then(render, () => {}); },
  'Hero skins': clicked => { getPortraits(); wearer ||= slot || st.heroes[0]?.[0] || ''; mods(); if (wearer && (clicked ? !rack.list : !rack.list && !rack.error)) hang(); },
});
Object.assign(typed, {
  search: v => { shop.q = v; clearTimeout(typing); typing = setTimeout(find, 500); },
  // Skins are the only category with heroes, so showing both at once works for no other.
  kind: v => { shop.cat = v; if (!shop.not) shop.hero = ''; find(); }, shophero: v => { shop.hero = v; if (!shop.not) shop.cat = ''; find(); }, sort: v => { shop.sort = v; find(); },
});
Object.assign(modActs, {
  look: (v, d) => open(+v, !!d.sound), again: () => open(shop.mod.id, shop.mod.sound, shop.mod.set), page: (v, d) => invoke('open_page', { kind: d.kind, id: +v }),
  leaf, leafagain: () => leaf(shop.mod.tab), aisle: v => { shop.sound = !!v; return find(); },
  match: v => { shop.not = !!v; if (!v && shop.hero) shop.cat = ''; return shop.hero || shop.cat ? find() : render(); },
  nsfw: v => { shop.nsfw = shop.nsfw === v ? '' : v; return find(); }, fresh: () => { shop.fresh = !shop.fresh; return find(); },
  unfilter: () => { Object.assign(shop, { not: false, nsfw: '', fresh: false, sound: false }); if (shop.hero) shop.cat = ''; return find(); },
  // One file can be installed right away. With several, the user picks on the mod's page.
  grab: async (v, d) => {
    say('Asking GameBanana…');
    const l = usable(await gb(`${model(d.sound)}/${v}/ProfilePage`));
    note = null;
    return l.length === 1 ? install(+v, l[0]._idRow, !!d.sound) : open(+v, !!d.sound, '', 'Files');
  },
  naming: () => { shop.mod.naming = true; render(); $('#modname').select(); },
  enlarge: v => { const z = $('#zoom'); z.innerHTML = `<img src="${esc(v)}" alt=""><button aria-label="Close picture" title="Close">${icon('shut')}</button>`; z.showModal(); }, shrink: () => $('#zoom').close(),
  shopback: () => travel(past, ahead),
  get: (v, d) => install(shop.mod.id, +v, shop.mod.sound, d.old), retry: () => { shop.error = ''; render(); return find(!!shop.list); }, rehang: hang,
  bare: () => { bare = !bare; localStorage.bare = bare ? '1' : '0'; render(); if (bare && !st.busy && (!lib || lib.list.some(m => m.from && !m.picture))) return mods({ Pictures: true }); },
  updates, update: id => { const { from: f, parts: [m] } = modOf(id); return fresh[id] ? install(f.id, fresh[id], f.sound, m.id) : open(f.id, f.sound, id, 'Files'); },
  wearer: v => { wearer = v; return hang(); }, more: () => modActs.herostore(wearer),
  restock, seeall: v => shopFor(v, 'Generic_MostDownloaded'), herostore: async v => { await loadTags(); const hero = tagOf(v); shopFor(hero ? '' : SKINS, '', hero ? '' : heroName(v), hero); },
  anyhero: () => modActs.herostore(st.heroes[Math.floor(Math.random() * st.heroes.length)][0]),
  // Without this, the last mod's picture stays under the new name until the new one loads.
  star: v => { front.star = v; $('.star > img')?.remove(); render(); },
  slide: (v, d) => { const r = $('#' + d.k); r.scrollBy({ left: v * r.clientWidth * 0.85, behavior: still.matches ? 'auto' : 'smooth' }); },
  popular: () => { localStorage.popular = popular() ? '0' : '1'; render(); },
  wear: v => wear([wearer], v ? outfit(v, wearer) : []),
  shuffle: () => {
    const own = st.heroes.map(([h]) => [h, skins(h).filter(m => !m.owner)]).filter(x => x[1].length);
    return wear(own.map(x => x[0]), [...new Set(own.flatMap(([h, s]) => { const sets = [...new Set(s.map(m => m.set))]; return outfit(sets[Math.floor(Math.random() * sets.length)], h); }))]);
  },
});
