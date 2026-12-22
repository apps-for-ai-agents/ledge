use ledge_core::*;
use ledge_core::physics::*;
fn main() {
    let text = std::fs::read_to_string(std::env::args().nth(1).unwrap()).unwrap();
    let lvl = Level::parse(&text);
    let w = World::new(&lvl);
    println!("{:?}", w.phys);
    let mut s = w.spawn();
    println!("spawn {:?}", s);
    let seq: Vec<u8> = ledge_core::trace::decode(&std::env::args().nth(2).unwrap()).unwrap();
    for (i, b) in seq.iter().enumerate() {
        w.step(&mut s, *b);
        println!("{i:3} in={:2} x={:.3} y={:.3} vy={} fl={:b} coy={} ev={}", b, s.x as f64/4096.0, s.y as f64/4096.0, s.vy, s.flags, s.coyote, s.event);
    }
}
