// Developer tool: writes the licences of everything built into the app, as Rust.html and THIRD-PARTY.txt in the given folder. Run it from the top of the repository.
use serde_json::Value;
use std::{collections::{BTreeMap, BTreeSet}, fs, path::Path, process::Command};

const TARGET: &str = "x86_64-pc-windows-gnu";
fn run(tool: &str, args: &[&str]) -> String {
    let o = Command::new(std::env::var(tool.to_uppercase()).unwrap_or_else(|_| tool.into())).args(args).output().unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    String::from_utf8(o.stdout).unwrap()
}
fn text(p: impl AsRef<Path>) -> String { String::from_utf8_lossy(&fs::read(p.as_ref()).unwrap_or_else(|e| panic!("{}: {e}", p.as_ref().display()))).replace("\r\n", "\n").trim().into() }

fn main() {
    let out = std::env::args().nth(1).expect("the folder to write to");
    let out = Path::new(&out);
    let rust = Path::new(run("rustc", &["--print", "sysroot"]).trim()).join("share/doc/rust");
    // What ends up in the app: no build tools, macros or other systems.
    let tree = run("cargo", &["tree", "--locked", "-p", "aimlock-window", "--target", TARGET, "-e", "normal,no-proc-macro", "--prefix", "none", "--format", "{p}"]);
    let used: BTreeSet<(&str, &str)> = tree.lines().filter_map(|l| { let mut w = l.split(' '); Some((w.next()?, w.next()?.strip_prefix('v')?)) }).filter(|p| !p.0.starts_with("aimlock")).collect();
    let all: Value = serde_json::from_str(&run("cargo", &["metadata", "--locked", "--format-version", "1", "--filter-platform", TARGET])).unwrap();
    let s = |p: &Value, k: &str| p[k].as_str().unwrap_or_default().to_string();
    let mut libs = vec![];
    for p in all["packages"].as_array().unwrap().iter().filter(|p| used.contains(&(p["name"].as_str().unwrap(), p["version"].as_str().unwrap()))) {
        let mut files: Vec<_> = fs::read_dir(Path::new(&s(p, "manifest_path")).parent().unwrap()).unwrap().map(|f| f.unwrap().path()).filter(|f| {
            let n = f.file_name().unwrap().to_string_lossy().to_lowercase();
            f.is_file() && ["license", "licence", "copying", "copyright", "notice", "unlicense"].iter().any(|w| n.starts_with(w))
        }).collect();
        files.sort();
        libs.push((p, files.iter().map(text).collect::<Vec<_>>()));
    }
    assert_eq!(libs.len(), used.len(), "some libraries are missing from cargo metadata");

    let mut list = String::new();
    let mut texts: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (p, own) in &libs {
        let (name, licence) = (format!("{} {}", s(p, "name"), s(p, "version")), s(p, "license"));
        list += &format!("{name}: {licence}. Source: https://crates.io/crates/{}/{}\n", s(p, "name"), s(p, "version"));
        // Some libraries leave their licence out. The same project's or, for the MPL, anyone's copy has the same words.
        let from = |f: &dyn Fn(&Value) -> bool| libs.iter().find(|(q, t)| !t.is_empty() && f(q)).map(|(_, t)| t.clone());
        let words = if !own.is_empty() { own.clone() }
            else if let Some(t) = from(&|q| q["repository"].is_string() && q["repository"] == p["repository"] && q["license"] == p["license"]) { t }
            else if let Some(t) = from(&|q| licence == "MPL-2.0" && q["license"] == p["license"]) { t }
            else if licence.contains("MIT") {
                let by = p["authors"].as_array().unwrap().iter().filter_map(|a| a.as_str()).collect::<Vec<_>>().join(", ");
                vec![text(rust.join("licenses/MIT.txt")).replace("<year> <copyright holders>", &if by.is_empty() { format!("the authors of {}", s(p, "name")) } else { by })]
            } else { panic!("{name} ({licence}) has no licence file. Find its text and add it.") };
        for w in words { let by = texts.entry(w).or_default(); if !by.contains(&name) { by.push(name.clone()); } }
    }

    let line = "=".repeat(78);
    let mut o = format!("Aimlock contains the work of others. This file lists it, with the licences.\n\nThe Rust standard library is covered by Rust.html. The libraries under the MPL-2.0 are used unchanged, and their source is at the addresses below.\n\n{list}");
    for (title, file) in [("Microsoft WebView2 loader", "assets/WebView2.txt"), ("MinGW-w64", "assets/MinGW-w64.txt")] { o += &format!("\n{line}\n{title}\n{line}\n\n{}\n", text(file)); }
    for (t, by) in &texts { o += &format!("\n{line}\n{}\n{line}\n\n{t}\n", by.join(", ")); }
    fs::create_dir_all(out).unwrap();
    fs::write(out.join("THIRD-PARTY.txt"), o.replace('\n', "\r\n")).unwrap();
    fs::copy(rust.join("COPYRIGHT-library.html"), out.join("Rust.html")).unwrap();
    println!("{} libraries, {} licence texts", libs.len(), texts.len());
}
