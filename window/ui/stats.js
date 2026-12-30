// Player statistics from deadlock-api.com, a community site. Asked only while the page is open, and only after a click.
'use strict';
// In a block, so none of these names can clash with another page's.
{
const API = 'https://api.deadlock-api.com/v1/', SITE = 'deadlock-api.com';
const OFFLINE = `Couldn’t reach ${SITE}. Check your internet connection and try again.`, CONFUSED = `${SITE} couldn’t answer that. Try again in a minute.`;
const GONE = `${SITE} doesn’t have the details of this match. It only gets them for some matches, and a new one can take a while to appear.`;
const TABS = [['Overview'], ['Heroes'], ['Squad'], ['All heroes'], ['Leaderboard']], MINE = ['Overview', 'Heroes', 'Squad'];
const REGIONS = [['Europe', 'Europe'], ['NAmerica', 'North America'], ['SAmerica', 'South America'], ['Asia', 'Asia'], ['Oceania', 'Oceania']];
const ORDERS = [['matches', 'Most matches'], ['rate', 'Best win rate']];
const MODES = { 2: 'Private lobby', 3: 'Against bots', 4: 'Ranked', 6: 'Tutorial', 7: 'Hero Labs' };
const PAGE = 20, ROWS = 100, MATES = 30;

// Everything fetched sits in a slot: {} while waiting, then { data } or { error }. A slot belongs to the player, search or match that asked for it, so a late answer can't show up under another one.
const lists = {}, boards = {}, games = {}, names = {};
const seek = { q: '', now: null };
let home = recall(), me = home, choosing = false, tab = 'Overview', order = 'matches', region = 'Europe', shownRows = ROWS, game = null;

function recall() {
  try { const p = JSON.parse(localStorage.stats); if (Number.isSafeInteger(p.id) && p.id > 0) return { id: p.id, name: String(p.name) }; } catch { }
  return null;
}
const n0 = v => +v || 0;
async function ask(path, none) {
  let r;
  try { r = await fetch(API + path, { cache: 'no-store', signal: AbortSignal.timeout(30000) }); } catch { throw OFFLINE; }
  if (r.status === 404 && none !== undefined) return none;
  if (r.status === 429) throw `${SITE} is busy right now. Try again in a minute.`;
  if (r.status === 403) throw `This player’s statistics are private, so ${SITE} doesn’t show them.`;
  if (!r.ok) throw CONFUSED;
  try { return await r.json(); } catch { throw OFFLINE; }
}
function load(o, k, job) {
  if (o[k]) return;
  const s = o[k] = {};
  job().then(d => { s.data = d; }, e => { s.error = typeof e === 'string' ? e : CONFUSED; }).then(() => { need(); draw(); });
}
const draw = () => { if (page === 'Stats') render(); };
const asksWho = () => MINE.includes(tab) && (choosing || !me);
// Asks for whatever the page in view still lacks. Runs again after every answer, so nothing more is fetched once the user has left.
function need() {
  if (page !== 'Stats') return;
  if (!game && asksWho()) { const s = seek.now; if (s) load(s, 'found', () => search(s.q)); return; }
  if (game || tab !== 'Squad') load(lists, 'heroes', async () => index(await ask('assets/heroes?only_active=true'), h => ({ name: h.name, pic: h.images?.icon_image_small_webp })));
  if (game) {
    load(lists, 'items', async () => index(await ask('assets/items/by-type/upgrade'), i => ({ name: itemName(i.name), pic: i.shop_image_webp || i.image_webp })));
    load(games, game.id, () => fetchGame(game.id));
    const g = games[game.id].data;
    if (g) lookUp(g, g.players.map(p => p.id));
  } else if (tab === 'Squad') {
    const p = me;
    load(p, 'mates', async () => (await ask(`players/${p.id}/mate-stats`)).filter(m => m.mate_id && m.matches_played > 1).sort((a, b) => b.matches_played - a.matches_played).slice(0, MATES).map(m => ({ id: n0(m.mate_id), n: n0(m.matches_played), won: n0(m.wins) })));
    if (p.mates.data) lookUp(p.mates, p.mates.data.map(m => m.id));
  } else if (tab === 'All heroes') load(lists, 'all', fetchAll);
  else if (tab === 'Leaderboard') { const r = region; load(boards, r, async () => (await ask(`leaderboard/${r}`)).entries.map(e => ({ rank: n0(e.rank), name: e.account_name, heroes: (e.top_hero_ids || []).map(n0) }))); }
  else {
    const p = me;
    load(p, 'history', async () => (await ask(`players/${p.id}/match-history`)).map(brief).sort((a, b) => b.at - a.at));
    if (tab !== 'Overview') return;
    load(p, 'rank', async () => { const r = (await ask(`players/rank?account_ids=${p.id}`))[0]; return { tier: n0(r?.rank), sub: n0(r?.subrank) }; });
    if (p.rank.data?.tier) load(lists, 'ranks', async () => Object.fromEntries((await ask('assets/ranks')).map(r => [n0(r.tier), { name: r.name, pics: [1, 2, 3, 4, 5, 6].map(i => r.images?.[`large_subrank${i}_webp`]) }])));
  }
}
// Names missing from the answer stay numbers. Everyone is asked for in one go.
function lookUp(o, ids) {
  const l = [...new Set(ids)].filter(id => id && !(id in names));
  if (l.length) load(o, 'names', async () => { for (const p of await ask(`players/steam?account_ids=${l}`)) names[p.account_id] = p.personaname; return true; });
}
function retry() {
  for (const o of [lists, boards, games, me, me?.mates, seek.now, game && games[game.id]?.data]) for (const k in o) if (o[k]?.error) delete o[k];
  need(); draw();
}
// The site has no proper name for some items, mostly seasonal ones, only the likes of upgrade_christmas_cracker.
const itemName = n => /^upgrade_/.test(n) ? n.slice(8).replaceAll('_', ' ').replace(/^./, c => c.toUpperCase()) : n;
const index = (l, keep) => Object.fromEntries(l.map(x => [n0(x.id), keep(x)]));
// Without the 0, people who haven't played this month can't be found.
const search = async q => (await ask(`players/steam-search?search_query=${encodeURIComponent(q)}&limit=20&min_matches_played_last_30d=0`, [])).map(p => ({ id: n0(p.account_id), name: p.personaname || '', land: p.countrycode, month: n0(p.matches_played_last_30d) }));
const brief = m => ({
  id: n0(m.match_id), hero: n0(m.hero_id), at: n0(m.start_time), secs: n0(m.match_duration_s), team: n0(m.player_team), k: n0(m.player_kills), d: n0(m.player_deaths), a: n0(m.player_assists), souls: n0(m.net_worth),
  // match_result is the team that won. Outcome 5 is a match the game didn't score.
  won: m.match_result === m.player_team, scored: m.player_match_outcome !== 5, brawl: m.game_mode === 4,
  usual: m.game_mode === 1 && (m.match_mode === 1 || m.match_mode === 4), mode: m.game_mode === 4 ? 'Street Brawl' : MODES[m.match_mode] || '',
});
async function fetchGame(id) {
  const m = (await ask(`matches/${id}/metadata?disable_steam=true`, {})).match_info;
  if (!m) throw GONE;
  return {
    won: n0(m.winning_team), secs: n0(m.duration_s),
    players: m.players.map(p => {
      const s = p.stats?.at(-1);
      return { id: n0(p.account_id), hero: n0(p.hero_id), team: n0(p.team), k: n0(p.kills), d: n0(p.deaths), a: n0(p.assists), souls: n0(p.net_worth), damage: s?.player_damage, healing: s?.player_healing,
        buys: (p.items || []).map(i => ({ id: n0(i.item_id), at: n0(i.game_time_s), end: n0(i.sold_time_s), merged: !!(i.flags & 1) })).sort((a, b) => a.at - b.at) };
    }).sort((a, b) => b.souls - a.souls),
  };
}
async function fetchAll() {
  const l = await ask('analytics/hero-stats'), all = l.reduce((s, h) => s + n0(h.matches), 0) / 12;
  return l.filter(h => h.matches).map(h => ({ hero: n0(h.hero_id), n: n0(h.matches), won: n0(h.wins), scored: n0(h.matches), pick: h.matches / all, k: n0(h.total_kills), d: n0(h.total_deaths), a: n0(h.total_assists) }));
}
const total = l => l.reduce((s, m) => ({ n: s.n + 1, won: s.won + (m.scored && m.won), scored: s.scored + m.scored, k: s.k + m.k, d: s.d + m.d, a: s.a + m.a, souls: s.souls + m.souls, secs: s.secs + m.secs }), { n: 0, won: 0, scored: 0, k: 0, d: 0, a: 0, souls: 0, secs: 0 });
const ranked = l => l.sort(order === 'rate' ? (a, b) => b.won / (b.scored || 1) - a.won / (a.scored || 1) || b.n - a.n : (a, b) => b.n - a.n);

// ---- Drawing ----
const share = (a, b) => b ? `${Math.round(a / b * 100)}%` : '–', fine = v => `${(v * 100).toFixed(1)}%`;
const avg = (t, k) => (t[k] / t.n).toFixed(1), clock = s => `${Math.floor(s / 60)}:${pad(Math.floor(s % 60))}`;
const when = t => `${day(t)}, ${new Date(t * 1000).toLocaleTimeString('en-GB', { hour: '2-digit', minute: '2-digit' })}`;
const nameOf = id => id ? names[id] || `Player ${id}` : 'Hidden player';
const heroIs = id => lists.heroes?.data?.[id]?.name || `Hero ${id}`;
const small = (url, name = '') => url ? `<img class="face" src="${esc(url)}" alt="${esc(name)}" title="${esc(name)}" loading="lazy">` : '<span class="face"></span>';
const face = (id, named) => small(lists.heroes?.data?.[id]?.pic, named ? heroIs(id) : '');
const wait = w => `<p class="sub">${w}</p>`;
// What to show for a slot: its error, a waiting line, or the page itself.
const slotted = (s, words, f) => s?.error ? failedBox(s.error, 'stats-retry') : s?.data ? f(s.data) : wait(words);
const result = m => !m.scored ? ['Not scored', ''] : m.won ? ['Win', 'good'] : ['Loss', 'poor'];
const table = (heads, rows) => `<table class="stats"><thead><tr>${heads.map(h => `<th scope="col">${h}</th>`).join('')}</tr></thead><tbody>${rows.map(r => `<tr class="${r.on ? 'on' : ''}">${r.cells.map(c => `<td>${c}</td>`).join('')}</tr>`).join('')}</tbody></table>`;
const more = (n, all) => n < all ? `<div class="row pages"><button class="btn" data-do="stats-more">Show more</button><span class="quiet">${num(n)} of ${num(all)}</span></div>` : '';
const who = (name, hero) => `<span class="who">${face(hero)}<span><b title="${esc(name)}">${esc(name)}</b><small>${esc(heroIs(hero))}</small></span></span>`;
const heroCell = id => `<span class="who">${face(id)}<b>${esc(heroIs(id))}</b></span>`;
const heroTable = l => table(['Hero', 'Matches', 'Win rate', 'Kills', 'Deaths', 'Assists'], ranked(l).map(h => ({ cells: [heroCell(h.hero), num(h.n), share(h.won, h.scored), avg(h, 'k'), avg(h, 'd'), avg(h, 'a')] })));

function form(l) {
  const last = l.slice(0, 20).reverse(), pace = m => m.souls / (m.secs || 1), top = Math.max(...last.map(pace)) || 1, won = last.filter(m => m.scored && m.won).length;
  const words = last.map(m => result(m)[0].toLowerCase()).join(', ');
  return `<div class="box"><h3>Recent form</h3><svg class="form" viewBox="0 0 400 100" preserveAspectRatio="none" role="img" aria-label="Oldest to newest: ${words}"><path d="M0 50h400"/>${last.map((m, i) => { const h = 8 + 38 * pace(m) / top; return `<rect x="${i * 20 + 4}" y="${m.won ? 50 - h : 50}" width="12" height="${h.toFixed(1)}" rx="2" class="${result(m)[1]}"/>`; }).join('')}</svg>
<p>${last.length === 1 ? (won ? 'Won the last match.' : 'Didn’t win the last match.') : `Won ${won} of the last ${last.length}. Bars point up for a win and down for a loss, with the newest on the right.`} A taller bar means more souls a minute.${last.every(m => m.scored) ? '' : ' Grey bars are matches the game didn’t score.'}</p></div>`;
}
const matchRow = m => { const [w, c] = result(m); return `<button class="match" data-do="stats-match" data-v="${m.id}">${face(m.hero)}<span><b>${esc(heroIs(m.hero))}</b><small>${when(m.at)}</small></span><span><b class="${c}">${w}</b><small>${m.mode || 'Standard'}</small></span><span><b>${m.k} / ${m.d} / ${m.a}</b><small>kills, deaths, assists</small></span><span><b>${num(m.souls)}</b><small>souls</small></span><span><b>${clock(m.secs)}</b><small>length</small></span></button>`; };

function chooser() {
  const s = seek.now, f = s?.found;
  return `<div class="box"><h3>${me ? 'Choose another player' : 'Choose a player'}</h3><div class="row look"><input type="text" id="stats-q" data-in="stats-q" value="${esc(seek.q)}" placeholder="Steam name or account number" aria-label="Steam name or account number" maxlength="80" spellcheck="false"><button class="btn main" data-do="stats-find">Search</button>${me ? '<button class="btn" data-do="stats-keep">Cancel</button>' : ''}</div>
<p>Your search goes to ${SITE}, a site run by the community. It doesn’t know every player, and some matches may be missing.</p></div>
${seek.empty ? '<p class="warn">Type a Steam name or an account number first.</p>' : ''}${s ? slotted(f, `Searching ${SITE}…`, l => l.length ? `<div class="found">${l.map(p => `<button class="match" data-do="stats-pick" data-v="${p.id}"><span><b>${esc(p.name || 'No name')}</b><small>Account ${p.id}${/^[A-Z]{2}$/i.test(p.land) ? ` · ${esc(p.land)}` : ''}</small></span><span><b>${num(p.month)}</b><small>matches in the last month</small></span></button>`).join('')}</div>` : `<p class="sub">Nobody found for “${esc(s.q)}”. Check the spelling or the number, then search again.</p>`) : ''}`;
}
function strip() {
  const r = me.rank?.data, k = r?.tier ? lists.ranks?.data?.[r.tier] : null;
  return `<div class="row player">${k?.pics[r.sub - 1] ? `<img src="${esc(k.pics[r.sub - 1])}" alt="">` : ''}<div><h3 title="${esc(me.name)}">${esc(me.name || 'No name')}</h3><small>${k ? `${esc(k.name)} ${r.sub} · ` : ''}Account ${me.id}</small></div><span class="sp"></span>${me.id !== home.id ? `<button class="btn" data-do="stats-home"><span class="cut">Back to ${esc(home.name || home.id)}</span></button>` : ''}<button class="btn" data-do="stats-change">Change player</button></div>`;
}
const NONE = `<p class="sub">${SITE} has no matches for this player. They may be new, or their matches haven’t reached the site.</p>`;
const tabs = {
  Overview: () => {
    const s = me.rank?.error || lists.ranks?.error;
    return (s ? `<p class="warn">The rank didn’t load. ${esc(s)} <button class="btn" data-do="stats-retry">Try again</button></p>` : '') + slotted(me.history, 'Getting the matches…', l => {
      if (!l.length) return NONE;
      const usual = l.filter(m => m.usual), t = total(usual), tile = (n, v) => `<div><b>${v}</b><span>${n}</span></div>`, n = me.shown || PAGE;
      return `${t.n ? `<div class="tiles">${tile('Matches', num(t.n))}${tile('Win rate', share(t.won, t.scored))}${tile('Kills', avg(t, 'k'))}${tile('Deaths', avg(t, 'd'))}${tile('Assists', avg(t, 'a'))}${tile('Souls/min', num(Math.round(t.souls / (t.secs || 1) * 60)))}</div>
<p class="sub">Kills, deaths and assists are averages for a match.${t.n < l.length ? ' Street Brawl, private and practice matches are listed below but not counted.' : ''}</p>${form(usual)}` : '<p class="sub">No standard matches yet, only other modes.</p>'}
<div class="row above"><h3>Latest matches</h3></div><div class="found">${l.slice(0, n).map(matchRow).join('')}</div>${more(Math.min(n, l.length), l.length)}`;
    });
  },
  Heroes: () => slotted(me.history, 'Getting the matches…', l => {
    const by = {};
    for (const m of l) if (m.usual) (by[m.hero] ||= []).push(m);
    const rows = Object.entries(by).map(([h, x]) => ({ hero: +h, ...total(x) }));
    return !l.length ? NONE : !rows.length ? '<p class="sub">No standard matches yet, only other modes.</p>' : `<div class="row"><p class="sub">Standard matches only. Kills, deaths and assists are averages for a match.</p><span class="sp"></span>${choice('stats-order', 'Order', ORDERS, order)}</div>${heroTable(rows)}`;
  }),
  Squad: () => slotted(me.mates, 'Finding team-mates…', l => !l.length ? `<p class="sub">${SITE} doesn’t know of anyone this player has teamed up with more than once.</p>` : me.mates.names && !me.mates.names.data && !me.mates.names.error ? wait('Getting their names…')
    : `<p class="sub">The people ${esc(me.name || 'this player')} has been on a team with most. Pick one to see their statistics.</p>${namesTrouble(me.mates)}
<div class="found">${l.map(m => `<button class="match" data-do="stats-visit" data-v="${m.id}"><span><b>${esc(nameOf(m.id))}</b><small>Account ${m.id}</small></span><span><b>${num(m.n)}</b><small>matches together</small></span><span><b>${share(m.won, m.n)}</b><small>won</small></span></button>`).join('')}</div>`),
  'All heroes': () => slotted(lists.all, 'Getting everyone’s matches…', l => `<div class="row"><p class="sub">Everyone’s matches from the last 30 days. Pick rate is how many matches have the hero in them.</p><span class="sp"></span>${choice('stats-order', 'Order', ORDERS, order)}</div>
${table(['Hero', 'Win rate', 'Pick rate', 'Matches', 'Kills', 'Deaths', 'Assists'], ranked([...l]).map(h => ({ cells: [heroCell(h.hero), fine(h.won / h.n), fine(h.pick), num(h.n), avg(h, 'k'), avg(h, 'd'), avg(h, 'a')] })))}`),
  Leaderboard: () => `<div class="row"><p class="sub">Deadlock’s own ranking, with each player’s best heroes.</p><span class="sp"></span>${choice('stats-region', 'Region', REGIONS, region)}</div>
${slotted(boards[region], 'Getting the leaderboard…', l => l.length ? table(['Rank', 'Player', 'Heroes'], l.slice(0, shownRows).map(e => ({ cells: [num(e.rank), `<b>${esc(e.name || 'No name')}</b>`, `<span class="faces">${e.heroes.map(h => face(h, true)).join('')}</span>`] }))) + more(Math.min(shownRows, l.length), l.length) : '<p class="sub">Nobody is on this leaderboard yet.</p>')}`,
};
function details() {
  const m = game.row, s = games[game.id], [w] = result(m);
  return `<div class="row"><button class="btn" data-do="stats-back">Back</button></div><h1>${w} as ${esc(heroIs(m.hero))}</h1><p class="sub">${esc(me.name || `Player ${me.id}`)} · ${when(m.at)} · ${clock(m.secs)}${m.mode ? ` · ${m.mode}` : ''}</p>${heroTrouble()}
${slotted(s, 'Opening the match…', g => {
    // Someone who left the site's records has no number in the match, but their team and hero still give them away to themselves.
    const self = g.players.find(p => p.id === me.id) || g.players.find(p => !p.id && p.team === m.team && p.hero === m.hero), some = k => g.players.some(p => p[k] != null);
    const cols = [['Kills, deaths, assists', p => `${p.k} / ${p.d} / ${p.a}`], ['Souls', p => num(p.souls)], ...some('damage') ? [['Damage', p => p.damage == null ? '' : num(+p.damage)]] : [], ...some('healing') ? [['Healing', p => p.healing == null ? '' : num(+p.healing)]] : []];
    const side = t => `<div class="box"><h3>${t === m.team ? 'Their team' : 'Other team'}<em class="${t === g.won ? 'good' : 'poor'}">${t === g.won ? 'Won' : 'Lost'}</em></h3>${table(['Player', ...cols.map(c => c[0])], g.players.filter(p => p.team === t).map(p => ({ on: p === self, cells: [who(p === self && me.name || nameOf(p.id), p.hero), ...cols.map(c => c[1](p))] })))}</div>`;
    return namesTrouble(g) + side(m.team) + side(1 - m.team) + (self ? bought(self) : '');
  })}`;
}
function bought(p) {
  const l = lists.items, own = l?.data ? p.buys.filter(b => l.data[b.id]) : [];
  if (l?.data && !own.length) return '';
  return `<div class="box"><h3>Items bought</h3>${slotted(l, 'Getting item names…', d => `<ol class="buys">${own.map(b => `<li><time>${clock(b.at)}</time>${small(d[b.id].pic)}<span><b>${esc(d[b.id].name)}</b>${b.end ? `<small>${b.merged ? 'Upgraded' : 'Sold'} at ${clock(b.end)}</small>` : ''}</span></li>`).join('')}</ol>`)}</div>`;
}
const namesTrouble = o => o.names?.error ? `<p class="warn">Some names didn’t load. ${esc(o.names.error)} <button class="btn" data-do="stats-retry">Try again</button></p>` : '';
const heroTrouble = () => lists.heroes?.error ? `<p class="warn">Hero names didn’t load. ${esc(lists.heroes.error)} <button class="btn" data-do="stats-retry">Try again</button></p>` : '';
// Whether the tab in view is still waiting, so Refresh can't pile up requests.
const slotsOf = () => tab === 'All heroes' ? [lists.all] : tab === 'Leaderboard' ? [boards[region]] : tab === 'Squad' ? [me.mates] : [me.history, me.rank];
const waits = () => slotsOf().some(s => s && !s.data && !s.error);

modPages.Stats = () => {
  if (game) return details();
  const ask = asksWho();
  return `<div class="row"><h1>Stats</h1><span class="sp"></span>${ask ? '' : `<button class="btn" data-do="stats-refresh" ${waits() ? 'disabled' : ''}>Refresh</button>`}</div><p class="sub">Matches, heroes and rankings, from ${SITE}.</p>
<div class="chips tight tabs" role="group" aria-label="Statistics">${TABS.map(([t]) => `<button class="chip" data-do="stats-tab" data-v="${t}" aria-pressed="${t === tab}">${t}</button>`).join('')}</div>
${ask ? chooser() : `${MINE.includes(tab) ? strip() : ''}${tab === 'Squad' ? '' : heroTrouble()}${tabs[tab]()}`}`;
};
enter.Stats = clicked => { if (clicked) { game = null; retry(); } else render(); };

// ---- Input ----
function visit(p) { me = p; choosing = false; need(); render(); $('#main').scrollTop = 0; }
function find() {
  const q = seek.q.trim();
  seek.empty = !q; seek.now = q ? { q } : null;
  need(); render();
  if (!q) $('#stats-q')?.focus();
}
Object.assign(typed, {
  'stats-q': v => { seek.q = v; }, 'stats-order': v => { order = v; render(); },
  'stats-region': v => { region = v; shownRows = ROWS; need(); render(); },
});
Object.assign(modActs, {
  'stats-find': find, 'stats-retry': retry,
  'stats-pick': v => {
    const { id, name } = seek.now.found.data.find(p => p.id === +v);
    home = me?.id === id ? me : { id, name }; home.name = name;
    localStorage.stats = JSON.stringify({ id, name });
    Object.assign(seek, { q: '', now: null, empty: false });
    visit(home);
  },
  // Looking at a team-mate doesn't change whose page opens next time.
  'stats-visit': v => visit(+v === home.id ? home : { id: +v, name: nameOf(+v) }), 'stats-home': () => visit(home),
  'stats-change': () => { choosing = true; render(); $('#stats-q').focus(); },
  'stats-keep': () => { choosing = false; Object.assign(seek, { q: '', now: null, empty: false }); need(); render(); },
  'stats-tab': v => { tab = v; need(); render(); },
  'stats-refresh': () => {
    if (tab === 'All heroes') delete lists.all;
    else if (tab === 'Leaderboard') delete boards[region];
    else { const p = { id: me.id, name: me.name }; if (home === me) home = p; me = p; }
    retry();
  },
  'stats-more': () => { if (tab === 'Leaderboard') shownRows += ROWS; else me.shown = (me.shown || PAGE) + PAGE; render(); },
  'stats-match': v => {
    game = { id: +v, row: me.history.data.find(m => m.id === +v), y: $('#main').scrollTop };
    if (games[v]?.error) delete games[v];
    need(); render(); $('#main').scrollTop = 0; $('[data-do=stats-back]').focus({ preventScroll: true });
  },
  'stats-back': () => { const { id, y } = game; game = null; need(); render(); $(`[data-do=stats-match][data-v="${id}"]`)?.focus({ preventScroll: true }); $('#main').scrollTop = y; },
});
document.addEventListener('keydown', e => { if (e.key === 'Enter' && e.target.id === 'stats-q') find(); });
}
