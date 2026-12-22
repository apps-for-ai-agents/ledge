use ledge_core::level::{Level, Severity};
use ledge_core::physics::World;
use ledge_render::{draw, encode_gif, encode_png, render_run, scale, Mark, MarkKind, Overlay};
use std::process::exit;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    if a.len() < 2 {
        eprintln!("usage: shot <level.lvl> <out.png|out.gif> [solution]");
        exit(2);
    }
    let text = std::fs::read_to_string(&a[0]).unwrap_or_else(|e| {
        eprintln!("{}: {e}", a[0]);
        exit(1)
    });
    let lvl = Level::parse(&text);
    let gif = a[1].to_ascii_lowercase().ends_with(".gif");
    let report = ledge_core::check(&lvl);
    let inputs = match a.get(2) {
        Some(s) => ledge_core::trace::decode(s).unwrap_or_else(|e| {
            eprintln!("solution: {e}");
            exit(1)
        }),
        None if gif => report.solution.clone(),
        None => Vec::new(),
    };
    let mut ov = Overlay {
        banner: Some(if lvl.name.is_empty() { a[0].clone() } else { lvl.name.clone() }),
        ..Default::default()
    };
    ov.status = Some(if inputs.is_empty() {
        report.headline()
    } else {
        let r = ledge_core::replay(&lvl, &inputs);
        format!("{} after {:.1} s", r.cause, r.frames as f64 / 60.0)
    });
    for d in &report.diags {
        if let Some(tile) = d.at {
            let kind = match d.severity {
                Severity::Error => MarkKind::Error,
                Severity::Warning => MarkKind::Warning,
                Severity::Info => MarkKind::Ok,
            };
            ov.marks.push(Mark {
                tile,
                kind,
                label: Some(d.code.replace('_', " ")),
            });
        }
    }
    let bytes = if gif {
        let frames: Vec<_> = render_run(&lvl, &inputs, 3, &ov).iter().map(|f| scale(f, 2)).collect();
        encode_gif(&frames, 5)
    } else {
        let world = World::new(&lvl);
        let mut st = world.spawn();
        let centre = |s: &ledge_core::State| (s.x + world.phys.pw / 2, s.y + world.phys.ph / 2);
        if !inputs.is_empty() {
            ov.trail.push(centre(&st));
        }
        for (i, &b) in inputs.iter().enumerate() {
            world.step(&mut st, b);
            if (i + 1) % 3 == 0 || st.over() || i + 1 == inputs.len() {
                ov.trail.push(centre(&st));
            }
            if st.over() {
                break;
            }
        }
        encode_png(&scale(&draw(&lvl, &st, &world.phys, &ov), 2))
    };
    if let Err(e) = std::fs::write(&a[1], &bytes) {
        eprintln!("{}: {e}", a[1]);
        exit(1);
    }
    println!("{} {} bytes", a[1], bytes.len());
}
