//! The street sketch that shows hero, map and sky colours together. Plain shapes, no game art.
use aimlock::{crosshair::Crosshair, pack::Comp, tex::{self, Rgb}};
use eframe::egui::*;

type C = [f32; 3];
/// Distance range, height and unpainted wall colours (left, right) of each pair of buildings, furthest first.
const BLOCKS: [(f32, f32, f32, C, C); 6] = [
    (34., 46., 9., [118., 68., 60.], [84., 66., 84.]), (24., 34., 12., [96., 74., 82.], [122., 66., 56.]), (16.5, 24., 8.5, [132., 80., 58.], [92., 70., 80.]),
    (10.5, 16.5, 11., [84., 66., 84.], [118., 68., 60.]), (6., 10.5, 8., [122., 66., 56.], [96., 74., 82.]), (1.2, 6., 12., [92., 70., 80.], [132., 80., 58.]),
];
/// Shade and outline of each part, back to front, on a figure 200 units tall. Left is lit, right is in shade.
const FIGURE: &[(f32, &[(f32, f32)])] = &[
    (0.22, &[(-10., 98.), (10., 98.), (22., 166.), (-22., 166.)]),
    (0.84, &[(-19., 140.), (-3., 140.), (-5., 190.), (-6., 199.), (-24., 199.), (-19., 188.)]), (0.42, &[(3., 140.), (19., 140.), (18., 188.), (25., 199.), (7., 199.), (5., 190.)]),
    (0.55, &[(-19., 179.), (-5., 179.), (-6., 199.), (-24., 199.), (-19., 190.)]), (0.27, &[(5., 179.), (18., 179.), (18., 190.), (25., 199.), (7., 199.)]),
    (1., &[(0., 58.), (-17., 53.), (-31., 61.), (-24., 99.), (-35., 166.), (-17., 172.), (-5., 158.), (0., 106.)]), (0.62, &[(0., 58.), (17., 53.), (31., 61.), (24., 99.), (36., 164.), (18., 172.), (6., 158.), (0., 106.)]),
    (0.86, &[(-24., 103.), (-15., 104.), (-24., 170.), (-35., 166.)]), (0.5, &[(24., 103.), (14., 104.), (24., 170.), (36., 164.)]),
    (0.5, &[(-24., 97.), (0., 101.), (0., 108.), (-25., 104.)]), (0.32, &[(24., 97.), (0., 101.), (0., 108.), (25., 104.)]), (0.9, &[(-4., 100.), (4., 100.), (4., 109.), (-4., 109.)]),
    (0.84, &[(-31., 61.), (-26., 66.), (-29., 94.), (-31., 122.), (-40., 121.), (-41., 92.)]), (0.6, &[(-41., 112.), (-30., 113.), (-31., 122.), (-40., 121.)]), (0.5, &[(-39., 121.), (-32., 122.), (-32., 131.), (-37., 131.)]),
    (0.2, &[(36., 120.), (43., 118.), (47., 127.), (40., 131.)]), (0.2, &[(40., 125.), (45., 120.), (67., 140.), (63., 145.)]),
    (0.42, &[(31., 61.), (26., 66.), (29., 94.), (33., 118.), (42., 116.), (41., 90.)]), (0.34, &[(33., 117.), (42., 115.), (43., 125.), (36., 127.)]),
    (0.24, &[(-10., 28.), (10., 28.), (10., 52.), (0., 72.), (-10., 52.)]),
    (0.8, &[(-10., 28.), (0., 28.), (0., 53.), (-7., 47.)]), (0.45, &[(10., 28.), (0., 28.), (0., 53.), (7., 47.)]), (0.28, &[(-10., 28.), (10., 28.), (9., 37.), (0., 39.), (-9., 37.)]),
    (0.92, &[(-15., 42.), (-5., 54.), (0., 63.), (0., 80.), (-19., 60.)]), (0.5, &[(15., 42.), (5., 54.), (0., 63.), (0., 80.), (19., 60.)]),
    (1., &[(-14., 25.), (-12., 3.), (-5., 0.), (0., 3.), (0., 27.)]), (0.62, &[(14., 25.), (12., 3.), (5., 0.), (0., 3.), (0., 27.)]),
    (0.45, &[(-14., 17.), (0., 19.), (0., 26.), (-14., 24.)]), (0.28, &[(14., 17.), (0., 19.), (0., 26.), (14., 24.)]),
    (0.9, &[(-30., 22.), (-13., 22.), (0., 24.), (0., 32.), (-15., 30.)]), (0.45, &[(30., 22.), (13., 22.), (0., 24.), (0., 32.), (15., 30.)]),
];
/// Edges that catch the street lamps, so even a black hero stands out.
const RIM: [&[(f32, f32)]; 4] = [&[(-14., 22.), (-12., 3.), (-5., 0.)], &[(-30., 22.), (-15., 30.)], &[(-17., 53.), (-31., 61.), (-41., 92.), (-40., 121.)], &[(-28., 122.), (-35., 166.)]];
const LAMP: C = [255., 206., 138.];

fn mix(a: C, b: C, t: f32) -> C { std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t) }
fn mul(c: C, f: f32) -> C { c.map(|v| v * f) }
fn col(c: C) -> Color32 { let [r, g, b] = c.map(|v| v.clamp(0., 255.) as u8); Color32::from_rgb(r, g, b) }

/// The plain colour comp mode gives a wall.
fn pale(c: C) -> C { tex::pale(c.map(|v| tex::linear(v as u8))).map(f32::from) }

/// Colours on show. `flat` and `cover` say how much of the map and sky is painted over, 0 to 1.
/// For comp mode, `pale` is how washed out the walls are, and `solid` and `unlit` how much shading heroes and the map have lost.
#[derive(Clone, Copy, Default)]
pub struct Look { hero: C, map: C, flat: f32, sky: C, cover: f32, pale: f32, solid: f32, unlit: f32 }
impl Look {
    pub fn new(map: Option<Rgb>, sky: Option<Rgb>, comp: Comp, hero: Rgb) -> Look { let mut l = Look::default(); l.ease(map, sky, comp, hero, 1.); l }
    /// Moves a fraction `k` of the way to new colours. True while there's further to go.
    pub fn ease(&mut self, map: Option<Rgb>, sky: Option<Rgb>, comp: Comp, hero: Rgb, k: f32) -> bool {
        let mut moving = false;
        let mut go = |v: &mut f32, to: f32, near: f32| { *v = if k >= 1. || (to - *v).abs() < near { to } else { moving = true; *v + (to - *v) * k } };
        for i in 0..3 { go(&mut self.hero[i], hero[i] as f32, 1.); }
        for (v, on) in [(&mut self.pale, comp != Comp::Off), (&mut self.solid, comp != Comp::Off), (&mut self.unlit, comp == Comp::Full)] { go(v, on as u8 as f32, 0.01); }
        for (c, t, to) in [(&mut self.map, &mut self.flat, map), (&mut self.sky, &mut self.cover, sky)] {
            if let Some(n) = to { for i in 0..3 { if *t == 0. { c[i] = n[i] as f32; } else { go(&mut c[i], n[i] as f32, 1.); } } }
            go(t, to.is_some() as u8 as f32, 0.01);
        }
        moving
    }
}

/// Vertical gradient through the given stops.
pub fn gradient(p: &Painter, r: Rect, stops: &[(f32, Color32)]) {
    let mut m = Mesh::default();
    for (i, (t, c)) in stops.iter().enumerate() {
        let y = r.top() + t * r.height();
        m.colored_vertex(pos2(r.left(), y), *c); m.colored_vertex(pos2(r.right(), y), *c);
        if i > 0 { let n = i as u32 * 2; m.add_triangle(n - 2, n - 1, n); m.add_triangle(n - 1, n, n + 1); }
    }
    p.add(Shape::mesh(m));
}
fn glow(p: &Painter, at: Pos2, size: Vec2, c: C, a: f32) {
    if a <= 0. { return; }
    let (mut m, n) = (Mesh::default(), 28);
    m.colored_vertex(at, col(c).gamma_multiply(a));
    for (k, f) in [(0.3, 0.52), (0.62, 0.16), (1., 0.)] { for i in 0..n { let (s, o) = (i as f32 / n as f32 * std::f32::consts::TAU).sin_cos(); m.colored_vertex(at + vec2(o * size.x, s * size.y) * k, col(c).gamma_multiply(a * f)); } }
    for i in 0..n { let j = (i + 1) % n; m.add_triangle(0, 1 + i, 1 + j); for q in [1, 1 + n] { m.add_triangle(q + i, q + j, q + n + i); m.add_triangle(q + j, q + n + i, q + n + j); } }
    p.add(Shape::mesh(m));
}
/// The stroke in the fill colour closes the hairline gaps egui leaves between touching shapes.
fn poly(p: &Painter, mut pts: Vec<Pos2>, c: C) {
    // egui fans from the first point and flips shapes that wind the wrong way, so wind them here and keep that point first.
    let area: f32 = (0..pts.len()).map(|i| { let (a, b) = (pts[i], pts[(i + 1) % pts.len()]); a.x * b.y - b.x * a.y }).sum();
    if area < 0. { pts[1..].reverse(); }
    p.add(Shape::convex_polygon(pts, col(c), Stroke::new(1.0_f32, col(c))));
}

fn street(p: &Painter, r: Rect, l: &Look, eye: Pos2, f: f32) {
    let at = |x: f32, y: f32, z: f32| eye + vec2(x * f / z, (1.7 - y) * f / z);
    let quad = |a: (f32, f32, f32), b: (f32, f32, f32), c: C| poly(p, vec![at(a.0, a.1, a.2), at(a.0, b.1, a.2), at(b.0, b.1, b.2), at(b.0, a.1, b.2)], c);
    let sky = |c: C| mix(c, l.sky, l.cover);
    let fog = mix([150., 82., 78.], l.sky, l.cover * 0.6);
    let far = |c: C, z: f32, k: f32| mix(c, fog, ((z - 4.).max(0.) / 46.).powf(0.75).min(0.86) * k * (1. - 0.85 * l.unlit));
    // Light and shade, which fade away with the lighting.
    let lit = |c: C, k: f32| mul(c, k + (1. - k) * l.unlit);
    let road = pale([87., 85., 84.]);

    gradient(p, Rect::from_min_max(r.min, pos2(r.right(), eye.y + 2.)), &[(0., [25., 23., 53.]), (0.45, [81., 54., 92.]), (0.8, [180., 90., 77.]), (1., [242., 154., 94.])].map(|(t, c)| (t, col(sky(c)))));
    for i in 0..18 { let (x, y) = ((i * 37 % 97) as f32 / 97., (i * 53 % 89) as f32 / 89.); p.circle_filled(r.min + vec2(x * r.width(), y * (eye.y - r.top()) * 0.55), 0.6 + (i % 3) as f32 * 0.25, col([255., 226., 214.]).gamma_multiply(0.55 * (1. - y) * (1. - l.cover))); }
    glow(p, eye - vec2(0., f * 0.02), vec2(f * 0.7, f * 0.4), [255., 194., 122.], 0.8 * (1. - l.cover));
    for (x, h) in [(-9., 9.), (-5., 14.), (-1.5, 8.), (2., 17.), (6., 11.), (10., 14.)] {
        let (a, b, tip) = (at(x - 2., 0., 62.), at(x + 2., h, 62.), at(x, h + 1.4, 62.));
        poly(p, vec![a, pos2(a.x, b.y), tip, b, pos2(b.x, a.y)], sky([112., 66., 74.]));
    }

    let ground = |c: C, k: f32| mix(mix(c, mul(l.map, k), l.flat), lit(road, k), l.pale);
    gradient(p, Rect::from_min_max(pos2(r.left(), eye.y), r.max), &[(0., col(mix(ground([148., 83., 78.], 0.8), fog, 0.45 * (1. - 0.85 * l.unlit)))), (0.22, col(ground([75., 56., 67.], 0.66))), (1., col(ground([34., 29., 41.], 0.4)))]);
    let joint = |a: f32| col(mul(mix([44., 34., 50.], l.map, l.flat), 0.45)).gamma_multiply(a * (1. - 0.55 * l.flat) * (1. - l.pale));
    let mut z = 1.6;
    while z < 40. { p.line_segment([at(-5.2, 0., z), at(5.2, 0., z)], Stroke::new((4. / z).max(0.7), joint(0.6 * (1. - z / 42.)))); z *= 1.17; }
    for x in [-3.6, -1.8, 0., 1.8, 3.6] { p.line_segment([at(x, 0., 1.5), at(x, 0., 40.)], Stroke::new(1.0_f32, joint(0.35))); }

    for (i, &(z0, z1, h, left, right)) in BLOCKS.iter().enumerate() { for (s, side, base) in [(0, -1., left), (1, 1., right)] {
        let (x, h) = (side * 5.2, h + s as f32 * ((i * 7 % 5) as f32 - 2.));
        let c = lit(mix(mix(base, l.map, l.flat), pale(base), l.pale), if s == 0 { 0.62 + 0.12 * l.flat } else { 0.98 });
        let wall = far(c, (z0 + z1) * 0.5, 0.8);
        if i < 5 { quad((x, 0., z0), (x * 4., h, z0), far(lit(c, 0.58), z0, 0.8)); }
        quad((x, 0., z0), (x, h, z1), wall);
        quad((x, h - 0.45, z0), (x, h, z1), mix(wall, [255., 190., 140.], 0.18 * (1. - 0.6 * l.flat) * (1. - l.unlit)));
        quad((x, 0., z0), (x, 0.7, z1), lit(wall, 0.74));
        let n = ((z1 - z0) / 1.7).round().max(2.) as usize;
        let d = (z1 - z0) / n as f32;
        for a in 0..n { for j in 0..((h - 1.6) / 2.5) as usize {
            let (za, zb, y) = (z0 + d * (a as f32 + 0.27), z0 + d * (a as f32 + 0.73), 1.7 + j as f32 * 2.5);
            let plain = |c: C| mix(c, far(lit(pale([60., 62., 70.]), 0.8), za, 0.5), l.pale);
            let pane = |c: C| plain(mix(far(c, za, 0.5), mul(wall, 0.84), l.flat));
            if (a * 5 + j * 3 + i * 7 + s * 2) % 7 < 2 { quad((x, y, za), (x, y + 1.5, zb), pane([232., 150., 72.])); quad((x, y, za), (x, y + 1.5, (za + zb) * 0.5), pane([255., 196., 112.])); }
            else { quad((x, y, za), (x, y + 1.5, zb), plain(mix(mul(wall, 0.55), mul(wall, 0.84), l.flat))); }
        } }
    } }
    for (x, z) in [(-3.9, 15.), (3.9, 12.5), (-3.9, 8.2), (3.9, 6.6)] {
        let (foot, top, m) = (at(x, 0., z), at(x, 4.1, z), f / z);
        glow(p, foot, vec2(2. * m, 0.4 * m), LAMP, 0.4 * (1. - l.unlit));
        p.line_segment([foot, top], Stroke::new((0.13 * m).max(1.), Color32::from_rgb(23, 19, 28)));
        glow(p, top, Vec2::splat(2.2 * m), LAMP, 0.7);
        p.rect_filled(Rect::from_center_size(top, vec2(0.36, 0.52) * m), 1., Color32::from_rgb(255, 228, 178));
    }
}

fn figure(p: &Painter, foot: Pos2, h: f32, l: &Look) {
    glow(p, foot, vec2(0.62, 0.12) * h, l.hero, 0.6 * (1. - l.solid));
    p.add(Shape::convex_polygon([(-0.1, 0.), (0.12, 0.), (0.62, 0.12), (0.28, 0.14)].map(|(x, y)| foot + vec2(x, y) * h).to_vec(), Color32::from_black_alpha((130. * (1. - l.unlit)) as u8), Stroke::NONE));
    let at = |q: &(f32, f32)| foot + vec2(q.0, q.1 - 199.) * h / 200.;
    for (k, pts) in FIGURE { poly(p, pts.iter().map(at).collect(), mul(l.hero, k + (1. - k) * l.solid)); }
    if l.solid < 1. { for pts in RIM { p.add(Shape::line(pts.iter().map(at).collect(), Stroke::new(h / 220., col(mix(l.hero, LAMP, 0.55)).gamma_multiply(1. - l.solid)))); } }
}
/// Large view with a hero, leaving `floor` pixels free under the feet.
pub fn stage(p: &Painter, r: Rect, l: &Look, floor: f32) -> Pos2 {
    let foot = pos2(r.center().x, r.bottom() - floor);
    street(p, r, l, pos2(foot.x + 4., r.top() + r.height() * 0.44), r.width() * 0.73);
    let h = (r.height() * 0.6).min(r.width() * 1.05);
    figure(p, foot, h, l);
    foot - vec2(0., h * 0.61)
}
/// Draws `c` around `at`, with `unit` points for each 1/1080 of a screen `height` pixels high.
pub fn crosshair(p: &Painter, at: Pos2, c: &Crosshair, height: f32, unit: f32) {
    for q in c.parts(height) {
        let (size, b) = (Vec2::from(q.size) * unit, q.border * unit);
        if q.opacity <= 0. || size.min_elem() <= 0. { continue; }
        let col = Color32::from_rgba_unmultiplied(q.colour[0], q.colour[1], q.colour[2], (q.opacity * 255.).round() as u8);
        let (at, hollow) = (at + Vec2::from(q.centre) * unit, b > 0. && size.min_elem() > 2. * b);
        match (q.round, hollow) {
            (true, true) => { p.circle_stroke(at, (size.x - b) * 0.5, Stroke::new(b, col)); }
            (true, false) => { p.circle_filled(at, size.x * 0.5, col); }
            (false, true) => { p.rect_stroke(Rect::from_center_size(at, size), 0., Stroke::new(b, col), StrokeKind::Inside); }
            (false, false) => { p.rect_filled(Rect::from_center_size(at, size), 0., col); }
        }
    }
}
/// A patch of brick wall, blurred into squares `cell` points wide.
pub fn bricks(p: &Painter, r: Rect, cell: f32) {
    let at = |x: f32, y: f32| -> C {
        let row = (y / 14.).floor();
        let x = x + row.rem_euclid(2.) * 15.;
        if y.rem_euclid(14.) < 2. || x.rem_euclid(30.) < 2. { return [70., 60., 66.]; }
        mix([134., 82., 62.], [104., 66., 62.], ((x / 30.).floor() * 0.37 + row * 0.61).rem_euclid(1.))
    };
    let mut m = Mesh::default();
    let (nx, ny) = ((r.width() / cell).ceil() as u32, (r.height() / cell).ceil() as u32);
    for j in 0..ny { for i in 0..nx {
        let o = vec2(i as f32, j as f32) * cell;
        let mut c = [0.; 3];
        for k in 0..16 { let q = at(o.x + ((k % 4) as f32 + 0.5) * cell / 4., o.y + ((k / 4) as f32 + 0.5) * cell / 4.); for n in 0..3 { c[n] += q[n] / 16.; } }
        m.add_colored_rect(Rect::from_min_size(r.min + o, Vec2::splat(cell)), col(c));
    } }
    p.add(m);
}
/// Small view of the street, with or without a hero.
pub fn card(p: &Painter, r: Rect, l: &Look, hero: bool) {
    street(p, r, l, r.center() + vec2(0., r.height() * 0.06), r.width() * 0.5);
    if hero { figure(p, r.center_bottom() - vec2(0., r.height() * 0.07), r.height() * 0.74, l); }
}
