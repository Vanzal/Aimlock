// FPS settings, which go in Deadlock's gameinfo.gi, and the player's startup commands in autoexec.cfg.
'use strict';
{
const PRESETS = [['Game default', 0, 'Nothing from Aimlock is in Deadlock’s settings.'], ['Balanced', 1, 'Drops small things you’ll rarely miss in a match.'], ['Most FPS', 2, 'Every setting Aimlock can change is on. Deadlock looks plainer.']];
// Only commands Deadlock takes from autoexec.cfg.
const LIMITS = [['fps_max', 'FPS limit in matches'], ['fps_max_ui', 'FPS limit in menus']], RATES = ['60', '120', '144', '165', '240', '360', '0'];
const COMMANDS = [['cl_hud_telemetry_frametime_show', '2', 'Always show FPS'], ['cl_hud_telemetry_ping_show', '2', 'Always show ping'], ['engine_no_focus_sleep', '0', 'Full speed in the background'], ['snd_mute_losefocus', '0', 'Keep sound on in the background']];

// The settings as they are in the game.
let list = null, broken = '';
// `saved` is what's in the file, `bad` the lines that do nothing, found in the text `seen`.
let text = '', saved = null, old = null, failed = '', bad = [], seen = null, doubt = '';

// What the player picked, even if a game update has wiped it since.
const picks = () => new Set([...cfg.fps, ...list.filter(s => s.on).map(s => s.id)]);
const upTo = level => list.filter(s => s.level <= level).map(s => s.id);
async function choose(ids) { list = await invoke('fps', { ids }); cfg.fps = ids; changed(); }
async function load() {
  if (!st.game) return;
  try { list = await invoke('fps'); broken = ''; } catch (e) { list = null; broken = String(e); }
  if (text === (saved ?? '')) try { take(await invoke('autoexec')); } catch (e) { failed = String(e); }
  if (page === 'Performance') render();
}
function take(a) { failed = ''; old = a.old?.replace(/\r\n?/g, '\n') ?? null; saved = a.text.replace(/\r\n?/g, '\n'); write(saved); }
// Once the player has typed, the box no longer follows the page.
function write(t) { text = t; const b = $('#autoexec'); if (b) b.value = t; check(); }
let timer = 0;
function check() {
  clearTimeout(timer);
  timer = setTimeout(async () => {
    const t = text;
    let b = [], d = '';
    if (t.trim()) try { b = await invoke('unknown', { text: t }); } catch (e) { d = String(e); }
    if (t !== text) return;
    [bad, seen, doubt] = [b, t, d];
    if (page === 'Performance') render();
  }, 250);
}

// The value a command has on a line of its own.
const valueOn = (line, name) => new RegExp(`^\\s*"?${name}"?\\s+"?([^"\\s;]+)"?\\s*(//.*)?$`, 'i').exec(line)?.[1];
const valueOf = name => text.split('\n').map(l => valueOn(l, name)).filter(v => v !== undefined).pop() ?? '';
function put1(name, value) {
  const lines = text.split('\n'), at = lines.findIndex(l => valueOn(l, name) !== undefined), rest = lines.filter(l => valueOn(l, name) === undefined);
  if (value !== '') { if (at >= 0) rest.splice(at, 0, `${name} ${value}`); else { while (rest.length && !rest.at(-1).trim()) rest.pop(); rest.push(`${name} ${value}`, ''); } }
  write(rest.join('\n')); render();
}

function fpsBox() {
  if (!list) return `<div class="box"><h3>FPS settings</h3><p class="${broken ? 'warn' : ''}">${esc(broken || 'Reading Deadlock’s settings…')}</p></div>`;
  const on = picks(), free = list.filter(s => !s.owner), lock = st.busy ? 'disabled' : '', gone = free.filter(s => on.has(s.id) && !s.on);
  const now = PRESETS.find(p => free.every(s => on.has(s.id) === s.level <= p[1])), tools = [...new Set(list.map(s => s.owner).filter(Boolean))];
  return `<div class="box"><div class="ends"><h3>Looks best</h3><p>${now ? '' : 'Your own mix. '}Changes show the next time Deadlock starts.</p><h3>Runs fastest</h3></div>
<div class="tiers">${PRESETS.map(p => `<button data-do="fpspreset" data-v="${p[1]}" aria-pressed="${p === now}" ${lock}><b>${p[0]}</b><small>${p[2]}</small></button>`).join('')}</div></div>
<div class="box"><h3>FPS settings</h3>
${gone.length ? `<div class="gone"><p class="warn">${gone.length === 1 ? 'One of your settings is' : `${gone.length} of your settings are`} missing from Deadlock. Game updates remove them.</p><button class="btn" data-do="fpsagain" ${lock}>Put ${gone.length === 1 ? 'it' : 'them'} back</button></div>` : ''}
<div class="tune">${list.map(s => `<button class="tog ${s.owner ? 'owned' : ''}" role="switch" data-do="fps" data-v="${s.id}" aria-checked="${!s.owner && on.has(s.id)}" ${s.owner ? 'disabled' : lock}><i></i><span><b>${esc(s.name)}</b><small>${s.owner ? `Already set by ${esc(s.owner)}` : esc(s.words)}</small></span></button>`).join('')}</div>
${tools.length ? `<p>Aimlock leaves settings from ${esc(tools.join(' and '))} alone.</p>` : ''}</div>`;
}
function autoBox() {
  if (saved === null) return `<div class="box"><h3>Startup commands</h3><p class="${failed ? 'warn' : ''}">${esc(failed || 'Reading autoexec.cfg…')}</p></div>`;
  const lines = seen?.split('\n') || [], fresh = seen === text, limit = ([name, words]) => {
    const v = valueOf(name), all = !v || RATES.includes(v) ? RATES : [v, ...RATES];
    return `<label>${words}<select data-in="limit-${name}"><option value="" ${v ? '' : 'selected'}>Not set here</option>${all.map(r => `<option value="${esc(r)}" ${r === v ? 'selected' : ''}>${r === '0' ? 'No limit' : esc(r)}</option>`).join('')}</select></label>`;
  };
  return `<div class="box"><h3>Startup commands</h3><p>Deadlock runs autoexec.cfg every time it starts, and these win over its own menus. It ignores most graphics settings here, so use the switches above for those.</p>
<div class="limits">${LIMITS.map(limit).join('')}</div><div class="tune">${COMMANDS.map(([n, v, words]) => toggle(words, 'autoset', valueOf(n) === v, `data-v="${n}"`)).join('')}</div>
<textarea id="autoexec" data-in="autoexec" spellcheck="false" aria-label="autoexec.cfg" placeholder="One command on each line">\n${esc(text)}</textarea>
${doubt ? `<p class="warn">${esc(doubt)}</p>` : bad.length ? `<p class="warn">${bad.length === 1 ? 'Deadlock doesn’t know the command on this line, so it does nothing.' : `Deadlock doesn’t know the commands on these ${bad.length} lines, so they do nothing.`}</p><ol class="bad">${bad.map(i => `<li value="${i + 1}">${esc(lines[i])}</li>`).join('')}</ol>` : ''}
<div class="btns"><button class="btn main" data-do="autosave" ${text === saved ? 'disabled' : ''}>${text === saved ? 'Saved' : 'Save'}</button><button class="btn" data-do="autoundo" ${text === saved ? 'disabled' : ''}>Undo changes</button>${bad.length ? `<button class="btn" data-do="autoclean" ${fresh ? '' : 'disabled'}>Remove unknown lines</button>` : ''}${old === null ? '' : `<button class="btn" data-do="autoold" ${old === text ? 'disabled' : ''}>Bring back the original</button>`}</div>
<p>${old === null ? 'Before the first save, Aimlock keeps a copy of the file you have now.' : 'The original is the file from before Aimlock first changed it.'}</p></div>`;
}

Object.assign(modPages, {
  Performance: () => `${head('Performance', 'Trades looks for speed. The gain depends on your PC, so compare your FPS in a match before and after.')}${st.game ? fpsBox() + autoBox() : '<div class="box"><p>Choose the Deadlock folder first.</p></div>'}`,
});
Object.assign(enter, { Performance: load });
Object.assign(typed, { autoexec: v => { text = v; check(); render(); }, ...Object.fromEntries(LIMITS.map(([n]) => [`limit-${n}`, v => put1(n, v)])) });
Object.assign(modActs, {
  fps: id => { const p = picks(); p.delete(id) || p.add(id); return choose([...p]); },
  fpspreset: v => choose(upTo(+v)), fpsagain: () => choose([...picks()]),
  autoset: n => put1(n, valueOf(n) === COMMANDS.find(c => c[0] === n)[1] ? '' : COMMANDS.find(c => c[0] === n)[1]),
  autosave: async () => { take(await invoke('autoexec', { text })); say('Startup commands saved. Deadlock runs them the next time it starts.', 'ok'); render(); },
  autoundo: () => { write(saved); render(); }, autoold: () => { write(old); render(); },
  autoclean: () => { const gone = new Set(bad); bad = []; write(text.split('\n').filter((_, i) => !gone.has(i)).join('\n')); render(); },
});
}
