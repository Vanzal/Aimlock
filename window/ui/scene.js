// The street sketch that shows hero, map and sky colours together. Plain shapes, no game art.
'use strict';
// Distance range, height and unpainted wall colours (left, right) of each pair of buildings, furthest first.
const BLOCKS = [
  [34, 46, 9, [118, 68, 60], [84, 66, 84]], [24, 34, 12, [96, 74, 82], [122, 66, 56]], [16.5, 24, 8.5, [132, 80, 58], [92, 70, 80]],
  [10.5, 16.5, 11, [84, 66, 84], [118, 68, 60]], [6, 10.5, 8, [122, 66, 56], [96, 74, 82]], [1.2, 6, 12, [92, 70, 80], [132, 80, 58]],
];
// Shade and outline of each part, back to front, on a figure 200 units tall. Left is lit, right is in shade.
const FIGURE = [
  [0.22, [[-10, 98], [10, 98], [22, 166], [-22, 166]]],
  [0.84, [[-19, 140], [-3, 140], [-5, 190], [-6, 199], [-24, 199], [-19, 188]]], [0.42, [[3, 140], [19, 140], [18, 188], [25, 199], [7, 199], [5, 190]]],
  [0.55, [[-19, 179], [-5, 179], [-6, 199], [-24, 199], [-19, 190]]], [0.27, [[5, 179], [18, 179], [18, 190], [25, 199], [7, 199]]],
  [1, [[0, 58], [-17, 53], [-31, 61], [-24, 99], [-35, 166], [-17, 172], [-5, 158], [0, 106]]], [0.62, [[0, 58], [17, 53], [31, 61], [24, 99], [36, 164], [18, 172], [6, 158], [0, 106]]],
  [0.86, [[-24, 103], [-15, 104], [-24, 170], [-35, 166]]], [0.5, [[24, 103], [14, 104], [24, 170], [36, 164]]],
  [0.5, [[-24, 97], [0, 101], [0, 108], [-25, 104]]], [0.32, [[24, 97], [0, 101], [0, 108], [25, 104]]], [0.9, [[-4, 100], [4, 100], [4, 109], [-4, 109]]],
  [0.84, [[-31, 61], [-26, 66], [-29, 94], [-31, 122], [-40, 121], [-41, 92]]], [0.6, [[-41, 112], [-30, 113], [-31, 122], [-40, 121]]], [0.5, [[-39, 121], [-32, 122], [-32, 131], [-37, 131]]],
  [0.2, [[36, 120], [43, 118], [47, 127], [40, 131]]], [0.2, [[40, 125], [45, 120], [67, 140], [63, 145]]],
  [0.42, [[31, 61], [26, 66], [29, 94], [33, 118], [42, 116], [41, 90]]], [0.34, [[33, 117], [42, 115], [43, 125], [36, 127]]],
  [0.24, [[-10, 28], [10, 28], [10, 52], [0, 72], [-10, 52]]],
  [0.8, [[-10, 28], [0, 28], [0, 53], [-7, 47]]], [0.45, [[10, 28], [0, 28], [0, 53], [7, 47]]], [0.28, [[-10, 28], [10, 28], [9, 37], [0, 39], [-9, 37]]],
  [0.92, [[-15, 42], [-5, 54], [0, 63], [0, 80], [-19, 60]]], [0.5, [[15, 42], [5, 54], [0, 63], [0, 80], [19, 60]]],
  [1, [[-14, 25], [-12, 3], [-5, 0], [0, 3], [0, 27]]], [0.62, [[14, 25], [12, 3], [5, 0], [0, 3], [0, 27]]],
  [0.45, [[-14, 17], [0, 19], [0, 26], [-14, 24]]], [0.28, [[14, 17], [0, 19], [0, 26], [14, 24]]],
  [0.9, [[-30, 22], [-13, 22], [0, 24], [0, 32], [-15, 30]]], [0.45, [[30, 22], [13, 22], [0, 24], [0, 32], [15, 30]]],
];
// Edges that catch the street lamps, so even a black hero stands out.
const RIM = [[[-14, 22], [-12, 3], [-5, 0]], [[-30, 22], [-15, 30]], [[-17, 53], [-31, 61], [-41, 92], [-40, 121]], [[-28, 122], [-35, 166]]];
const LAMP = [255, 206, 138];

const mix = (a, b, t) => a.map((v, i) => v + (b[i] - v) * t);
const mul = (c, f) => c.map(v => v * f);
const css = (c, a = 1) => `rgba(${c.map(v => Math.max(0, Math.min(255, Math.round(v)))).join()},${a})`;
// The plain colour comp mode gives a wall. Same sum as `tex::pale`.
function pale(c) {
  const s = c.map(v => v / 255), l = s[0] * 0.2125 + s[1] * 0.7154 + s[2] * 0.0721;
  return s.map(x => (Math.min(0.25 + 0.87 * l, 0.9) + 0.35 * (x - l)) * 255);
}

// Colours on show. `flat` and `cover` say how much of the map and sky is painted over, 0 to 1.
// For comp mode, `pale` is how washed out the walls are, and `solid` and `unlit` how much shading heroes and the map have lost.
function makeLook({ map, sky, comp = 'Off', hero }) {
  const on = comp === 'Off' ? 0 : 1;
  return { hero: hero || [0, 0, 0], map: map || [0, 0, 0], flat: map ? 1 : 0, sky: sky || [0, 0, 0], cover: sky ? 1 : 0, pale: on, solid: on, unlit: comp === 'Full' ? 1 : 0 };
}
// Moves `l` a fraction `k` of the way to `to`. True while there's further to go.
function easeLook(l, to, k) {
  let moving = false;
  const go = (v, t, near) => { if (k >= 1 || Math.abs(t - v) < near) return t; moving = true; return v + (t - v) * k; };
  const colour = (c, t) => c.map((v, i) => go(v, t[i], 1));
  l.hero = colour(l.hero, to.hero);
  // A colour that isn't showing yet starts at its goal, and one on its way out keeps its last value.
  for (const [c, t] of [['map', 'flat'], ['sky', 'cover']]) { if (to[t]) l[c] = l[t] ? colour(l[c], to[c]) : to[c]; l[t] = go(l[t], to[t], 0.01); }
  for (const t of ['pale', 'solid', 'unlit']) l[t] = go(l[t], to[t], 0.01);
  return moving;
}

// Sizes a canvas for the screen's scaling and returns something to draw on, or null while it's hidden.
function brush(cv) {
  const d = devicePixelRatio || 1, w = cv.clientWidth, h = cv.clientHeight;
  if (!w || !h) return null;
  cv.width = Math.round(w * d); cv.height = Math.round(h * d);
  const g = cv.getContext('2d');
  g.scale(d, d);
  return { g, w, h };
}
function poly(g, pts, c) {
  g.beginPath();
  for (const [x, y] of pts) g.lineTo(x, y);
  g.closePath();
  g.fillStyle = g.strokeStyle = css(c); g.lineWidth = 1; g.lineJoin = 'round';
  g.fill(); g.stroke(); // The stroke closes hairline gaps between touching shapes.
}
function glow(g, x, y, rx, ry, c, a) {
  if (a <= 0) return;
  g.save(); g.translate(x, y); g.scale(rx, ry);
  const q = g.createRadialGradient(0, 0, 0, 0, 0, 1);
  for (const [t, k] of [[0, 1], [0.3, 0.52], [0.62, 0.16], [1, 0]]) q.addColorStop(t, css(c, a * k));
  g.fillStyle = q; g.beginPath(); g.arc(0, 0, 1, 0, 7); g.fill(); g.restore();
}
function line(g, pts, c, w) { g.beginPath(); for (const [x, y] of pts) g.lineTo(x, y); g.strokeStyle = c; g.lineWidth = w; g.stroke(); }

function street(g, W, H, l, ex, ey, f) {
  const at = (x, y, z) => [ex + x * f / z, ey + (1.7 - y) * f / z];
  const quad = (a, b, c) => poly(g, [at(a[0], a[1], a[2]), at(a[0], b[1], a[2]), at(b[0], b[1], b[2]), at(b[0], a[1], b[2])], c);
  const fade = (y0, y1, stops) => { const q = g.createLinearGradient(0, y0, 0, y1); for (const [t, c] of stops) q.addColorStop(t, css(c)); g.fillStyle = q; g.fillRect(0, y0, W, y1 - y0); };
  const sky = c => mix(c, l.sky, l.cover);
  const fog = mix([150, 82, 78], l.sky, l.cover * 0.6);
  const far = (c, z, k) => mix(c, fog, Math.min((Math.max(z - 4, 0) / 46) ** 0.75, 0.86) * k * (1 - 0.85 * l.unlit));
  // Light and shade, which fade away with the lighting.
  const lit = (c, k) => mul(c, k + (1 - k) * l.unlit);
  const road = pale([87, 85, 84]);

  fade(0, ey + 2, [[0, [25, 23, 53]], [0.45, [81, 54, 92]], [0.8, [180, 90, 77]], [1, [242, 154, 94]]].map(([t, c]) => [t, sky(c)]));
  for (let i = 0; i < 18; i++) {
    const x = i * 37 % 97 / 97, y = i * 53 % 89 / 89;
    g.fillStyle = css([255, 226, 214], 0.55 * (1 - y) * (1 - l.cover)); g.beginPath(); g.arc(x * W, y * ey * 0.55, 0.6 + i % 3 * 0.25, 0, 7); g.fill();
  }
  glow(g, ex, ey - f * 0.02, f * 0.7, f * 0.4, [255, 194, 122], 0.8 * (1 - l.cover));
  for (const [x, h] of [[-9, 9], [-5, 14], [-1.5, 8], [2, 17], [6, 11], [10, 14]]) {
    const a = at(x - 2, 0, 62), b = at(x + 2, h, 62), tip = at(x, h + 1.4, 62);
    poly(g, [a, [a[0], b[1]], tip, b, [b[0], a[1]]], sky([112, 66, 74]));
  }

  const ground = (c, k) => mix(mix(c, mul(l.map, k), l.flat), lit(road, k), l.pale);
  fade(ey, H, [[0, mix(ground([148, 83, 78], 0.8), fog, 0.45 * (1 - 0.85 * l.unlit))], [0.22, ground([75, 56, 67], 0.66)], [1, ground([34, 29, 41], 0.4)]]);
  const joint = a => css(mul(mix([44, 34, 50], l.map, l.flat), 0.45), a * (1 - 0.55 * l.flat) * (1 - l.pale));
  if (l.pale < 1) {
    for (let z = 1.6; z < 40; z *= 1.17) line(g, [at(-5.2, 0, z), at(5.2, 0, z)], joint(0.6 * (1 - z / 42)), Math.max(4 / z, 0.7));
    for (const x of [-3.6, -1.8, 0, 1.8, 3.6]) line(g, [at(x, 0, 1.5), at(x, 0, 40)], joint(0.35), 1);
  }

  BLOCKS.forEach(([z0, z1, high, left, right], i) => [[-1, left], [1, right]].forEach(([side, base], s) => {
    const x = side * 5.2, h = high + s * (i * 7 % 5 - 2);
    const c = lit(mix(mix(base, l.map, l.flat), pale(base), l.pale), s ? 0.98 : 0.62 + 0.12 * l.flat);
    const wall = far(c, (z0 + z1) / 2, 0.8);
    if (i < 5) quad([x, 0, z0], [x * 4, h, z0], far(lit(c, 0.58), z0, 0.8));
    quad([x, 0, z0], [x, h, z1], wall);
    quad([x, h - 0.45, z0], [x, h, z1], mix(wall, [255, 190, 140], 0.18 * (1 - 0.6 * l.flat) * (1 - l.unlit)));
    quad([x, 0, z0], [x, 0.7, z1], lit(wall, 0.74));
    const n = Math.max(2, Math.round((z1 - z0) / 1.7)), d = (z1 - z0) / n;
    for (let a = 0; a < n; a++) for (let j = 0; j < Math.floor((h - 1.6) / 2.5); j++) {
      const za = z0 + d * (a + 0.27), zb = z0 + d * (a + 0.73), y = 1.7 + j * 2.5;
      const plain = c => mix(c, far(lit(pale([60, 62, 70]), 0.8), za, 0.5), l.pale);
      const pane = c => plain(mix(far(c, za, 0.5), mul(wall, 0.84), l.flat));
      if ((a * 5 + j * 3 + i * 7 + s * 2) % 7 < 2) { quad([x, y, za], [x, y + 1.5, zb], pane([232, 150, 72])); quad([x, y, za], [x, y + 1.5, (za + zb) / 2], pane([255, 196, 112])); }
      else quad([x, y, za], [x, y + 1.5, zb], plain(mix(mul(wall, 0.55), mul(wall, 0.84), l.flat)));
    }
  }));
  for (const [x, z] of [[-3.9, 15], [3.9, 12.5], [-3.9, 8.2], [3.9, 6.6]]) {
    const foot = at(x, 0, z), top = at(x, 4.1, z), m = f / z;
    glow(g, foot[0], foot[1], 2 * m, 0.4 * m, LAMP, 0.4 * (1 - l.unlit));
    line(g, [foot, top], '#17131c', Math.max(0.13 * m, 1));
    glow(g, top[0], top[1], 2.2 * m, 2.2 * m, LAMP, 0.7);
    g.fillStyle = '#ffe4b2'; g.fillRect(top[0] - 0.18 * m, top[1] - 0.26 * m, 0.36 * m, 0.52 * m);
  }
}
function figure(g, x, y, h, l) {
  glow(g, x, y, 0.62 * h, 0.12 * h, l.hero, 0.6 * (1 - l.solid));
  g.fillStyle = `rgba(0,0,0,${0.51 * (1 - l.unlit)})`; g.beginPath();
  for (const [a, b] of [[-0.1, 0], [0.12, 0], [0.62, 0.12], [0.28, 0.14]]) g.lineTo(x + a * h, y + b * h);
  g.fill();
  const at = p => [x + p[0] * h / 200, y + (p[1] - 199) * h / 200];
  for (const [k, pts] of FIGURE) poly(g, pts.map(at), mul(l.hero, k + (1 - k) * l.solid));
  if (l.solid < 1) for (const pts of RIM) line(g, pts.map(at), css(mix(l.hero, LAMP, 0.55), 1 - l.solid), h / 220);
}
// Draws a crosshair's parts around x, y with `unit` pixels for each 1/1080 of the screen's height.
function drawAim(g, x, y, parts, unit) {
  for (const [centre, size, border, round, colour, opacity] of parts) {
    const w = size[0] * unit, h = size[1] * unit, b = border * unit, cx = x + centre[0] * unit, cy = y + centre[1] * unit, hollow = b > 0 && Math.min(w, h) > 2 * b;
    g.fillStyle = g.strokeStyle = css(colour, opacity); g.lineWidth = b; g.lineJoin = 'miter';
    if (round) { g.beginPath(); g.arc(cx, cy, hollow ? (w - b) / 2 : w / 2, 0, 7); hollow ? g.stroke() : g.fill(); }
    else if (hollow) g.strokeRect(cx - w / 2 + b / 2, cy - h / 2 + b / 2, w - b, h - b);
    else g.fillRect(cx - w / 2, cy - h / 2, w, h);
  }
}

// Large view with a hero. `wide` puts the hero on the right, leaving room for words.
function drawStage(cv, l, wide, parts, unit) {
  const b = brush(cv);
  if (!b) return;
  const { g, w, h } = b, x = Math.round(w * (wide ? 0.73 : 0.5)), y = h * 0.94, tall = wide ? h * 0.84 : Math.min(h * 0.74, w * 1.05);
  street(g, w, h, l, x + 4, h * (wide ? 0.46 : 0.44), wide ? h * 1.15 : w * 0.9);
  figure(g, x, y, tall, l);
  if (parts) drawAim(g, x, Math.round(y - tall * 0.61), parts, unit);
}
// Small view of the street, with or without a hero.
function drawCard(cv, o) {
  const b = brush(cv);
  if (!b) return;
  const { g, w, h } = b, l = makeLook(o);
  street(g, w, h, l, w / 2, h * 0.56, w * 0.5);
  if (o.hero) figure(g, w / 2, h * 0.93, h * 0.76, l);
}
// A patch of brick wall, blurred into squares `cell` pixels wide.
function drawBricks(cv, cell) {
  const b = brush(cv);
  if (!b) return;
  const { g, w, h } = b, at = (x, y) => {
    const row = Math.floor(y / 14); x += row % 2 * 15;
    if (y % 14 < 2 || x % 30 < 2) return [70, 60, 66];
    return mix([134, 82, 62], [104, 66, 62], (Math.floor(x / 30) * 0.37 + row * 0.61) % 1);
  };
  for (let y = 0; y < h; y += cell) for (let x = 0; x < w; x += cell) {
    let c = [0, 0, 0];
    for (let k = 0; k < 16; k++) { const q = at(x + (k % 4 + 0.5) * cell / 4, y + (Math.floor(k / 4) + 0.5) * cell / 4); c = c.map((v, i) => v + q[i] / 16); }
    g.fillStyle = css(c); g.fillRect(x, y, cell + 0.5, cell + 0.5);
  }
}
// The crosshair on a plain ground, as large as fits. Whole steps keep the edges sharp. Returns the enlargement.
function drawZoom(cv, parts, unit, most) {
  const b = brush(cv);
  if (!b) return 1;
  const reach = parts.reduce((m, p) => Math.max(m, Math.abs(p[0][0]) + p[1][0] / 2), 0) * unit;
  if (!reach) return 0;
  const fit = (Math.min(b.w, b.h) / 2 - 10) / reach, zoom = fit < 1 ? fit : Math.min(Math.floor(fit), most);
  drawAim(b.g, Math.round(b.w / 2), Math.round(b.h / 2), parts, unit * zoom);
  return zoom;
}
