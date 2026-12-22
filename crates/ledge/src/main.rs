fn main() {
    let args: Vec<String> = std::env::args().collect();
    let text = std::fs::read_to_string(&args[1]).unwrap();
    let lvl = ledge_core::Level::parse(&text);
    let t = std::time::Instant::now();
    let r = ledge_core::check(&lvl);
    let ms = t.elapsed().as_secs_f64() * 1000.0;
    if args.get(2).map(|s| s == "--json").unwrap_or(false) {
        println!("{}", r.to_json());
    } else {
        print!("{}", r.to_text(&args[1]));
        println!("  ({} states, {} searches, {:.1} ms)", r.states, r.searches, ms);
        println!("  solution: {}", ledge_core::trace::encode(&r.solution));
    }
}
