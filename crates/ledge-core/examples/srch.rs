use ledge_core::*;
use ledge_core::solve::*;
fn main() {
    let text = std::fs::read_to_string(std::env::args().nth(1).unwrap()).unwrap();
    let lvl = Level::parse(&text);
    let w = World::new(&lvl);
    let sr = Searcher::new(&w);
    let t0 = std::time::Instant::now();
    let g = sr.search(w.spawn(), &Opts::full(7200));
    println!("phaseA {:.1} ms", t0.elapsed().as_secs_f64()*1000.0);
    let mut maxx = 0; let mut miny = i32::MAX; let mut maxt = 0;
    for n in &g.nodes { maxx = maxx.max(n.st.x); miny = miny.min(n.st.y); maxt = maxt.max(n.st.t); }
    println!("nodes {} edges {} won {} maxx {:.2} miny {:.2} maxt {} capped {} horizon {}", g.nodes.len(), g.edges.len(), g.won.len(), maxx as f64/4096.0, miny as f64/4096.0, maxt, g.capped, g.horizon_hit);
    let mut hist = std::collections::BTreeMap::new();
    for n in &g.nodes { *hist.entry(n.st.t / 30).or_insert(0) += 1; }
    println!("{:?}", hist.iter().take(20).collect::<Vec<_>>());
    println!("coins first {:?}", g.coin_first);
    let riding = g.nodes.iter().filter(|n| n.st.riding >= 0).count();
    let maxt_x = g.nodes.iter().map(|n| n.st.x).max().unwrap();
    println!("riding {} maxx {}", riding, maxt_x as f64 / 4096.0);
    let mut ph = std::collections::BTreeMap::new();
    for n in &g.nodes { if n.st.x > 3*4096 && n.st.x < 4*4096 && n.st.grounded() { *ph.entry(n.st.t % 360).or_insert(0) += 1; } }
    let mut far: Vec<_> = g.nodes.iter().enumerate().filter(|(_, n)| n.st.x > 4*4096 + 1300).collect();
    far.sort_by_key(|(_, n)| -n.st.x);
    for (i, n) in far.iter().take(5) { println!("far node {} t={} x={:.3} y={:.3} vy={} fl={} act={} parent={}", i, n.st.t, n.st.x as f64/4096.0, n.st.y as f64/4096.0, n.st.vy, n.st.flags, n.act, n.parent); }
    if let Some((i, n)) = far.first() { let mut s = n.st; let mut acts=[0u8;12]; let k = sr.actions(&s, &mut acts); println!("actions {:?}", &acts[..k]); for &a in &acts[..k] { let mut s2 = s; w.step(&mut s2, a); println!(" a={} -> x={:.3} y={:.3} vy={} fl={} dead={} ev={}", a, s2.x as f64/4096.0, s2.y as f64/4096.0, s2.vy, s2.flags, s2.dead(), s2.event); } let _ = i; s.t += 0; }
    println!("edge-standing phases {:?}", ph.keys().take(50).collect::<Vec<_>>());
}
