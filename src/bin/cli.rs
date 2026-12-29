// Developer check: `cli <citadel> <config.json> <out.vpk>` builds a pack without the window.
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let g = std::path::Path::new(&a[1]);
    let c = serde_json::from_str(&std::fs::read_to_string(&a[2]).unwrap()).unwrap();
    let t = std::time::Instant::now();
    let game = aimlock::pack::Game::open(g).unwrap();
    for h in game.heroes(g).unwrap() { print!("{}, ", h.name); }
    println!();
    match game.build(&c, g, &|_, _| {}) { Ok(f) => { println!("{} files, {:?}", f.len(), t.elapsed()); aimlock::vpk::write(std::path::Path::new(&a[3]), &f).unwrap(); } Err(e) => { eprintln!("ERROR {e}"); std::process::exit(1) } }
}
