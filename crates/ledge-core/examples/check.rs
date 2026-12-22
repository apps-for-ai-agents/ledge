fn main() {
    for p in std::env::args().skip(1) {
        let text = std::fs::read_to_string(&p).unwrap();
        let r = ledge_core::check_text(&text);
        print!("{}", r.to_text(&p));
        if r.beatable {
            println!("  inputs  {}", ledge_core::trace::encode(&r.solution));
        }
    }
}
