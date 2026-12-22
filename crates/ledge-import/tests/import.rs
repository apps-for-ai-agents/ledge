use ledge_core::level::Severity;
use ledge_core::{check, Level};
use ledge_import::*;
use std::path::{Path, PathBuf};

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(name)
}

fn read(name: &str) -> String {
    std::fs::read_to_string(fixture(name)).unwrap()
}

fn no_loader(_: &str) -> Option<String> {
    None
}

fn parses(r: &Imported) -> Level {
    let lvl = Level::parse(&r.text);
    let errs: Vec<&str> = lvl
        .notes
        .iter()
        .filter(|n| n.severity == Severity::Error && !matches!(n.code, "no_start" | "no_goal"))
        .map(|n| n.message.as_str())
        .collect();
    assert!(errs.is_empty(), "parse errors {errs:?} in\n{}", r.text);
    lvl
}

fn beatable(r: &Imported) -> Level {
    let lvl = parses(r);
    let rep = check(&lvl);
    assert!(rep.beatable, "not beatable:\n{}\n{}\nnotes: {:#?}", r.text, rep.to_text("import"), r.notes);
    lvl
}

fn row(r: &Imported, y: usize) -> String {
    let lines: Vec<&str> = r.text.lines().collect();
    let m = lines.iter().position(|l| *l == "map:").unwrap();
    lines[m + 1 + y].to_string()
}

fn has_note(r: &Imported, needle: &str) -> bool {
    r.notes.iter().any(|n| n.contains(needle))
}

#[test]
fn ldtk_platformer_level() {
    let r = import_path(&fixture("caves.ldtk"), None).unwrap();
    let lvl = beatable(&r);
    assert_eq!(lvl.name, "Level_0");
    assert_eq!((lvl.w, lvl.h), (24, 10));
    assert_eq!(row(&r, 2), "#..................DG..#");
    assert_eq!(row(&r, 4), "#.............o........#");
    assert_eq!(row(&r, 7), "#........===...........#");
    assert_eq!(row(&r, 8), "#@..k.o.............^..#");
    assert!(r.text.contains("entities:\nenemy 13,8 to 19,8\n"), "{}", r.text);
    assert!(has_note(&r, "AutoLayer `Collisions_auto` skipped"));
    assert!(has_note(&r, "Tiles layer `Background` ignored: decorative"));
    assert!(has_note(&r, "entity `Torch` ignored"));
    assert!(has_note(&r, "`locked` = false skipped"));
    assert!(has_note(&r, "layer `Hazards` uses a 8 px grid"));
    assert!(has_note(&r, "value 4 (no identifier) (layer name, word `collision`) -> `#`"));
    assert!(has_note(&r, "entity `Chest` -> `o` (field `ledge` = `o`)"));
    assert!(has_note(&r, "mode: platformer (from the level field `mode`)"));
    assert_eq!(import_ldtk(&read("caves.ldtk"), None).unwrap(), r);
}

#[test]
fn ldtk_level_selection() {
    let json = read("caves.ldtk");
    assert_eq!(list_ldtk_levels(&json).unwrap(), vec!["Level_0", "Level_1"]);
    let by_name = import_ldtk(&json, Some("Level_1")).unwrap();
    let by_index = import_ldtk(&json, Some("1")).unwrap();
    let by_case = import_ldtk(&json, Some("level_1")).unwrap();
    assert_eq!(by_name, by_index);
    assert_eq!(by_name, by_case);
    let lvl = beatable(&by_name);
    assert_eq!(lvl.mode, ledge_core::Mode::TopDown);
    assert_eq!(row(&by_name, 1), "#@..#...G#");
    let err = import_ldtk(&json, Some("Boss")).unwrap_err();
    assert!(err.contains("`Boss` not found") && err.contains("1: Level_1"), "{err}");
}

#[test]
fn ldtk_external_levels_need_a_path() {
    let json = r#"{"jsonVersion":"1.5.3","defs":{"layers":[],"entities":[],"tilesets":[]},"worlds":[],
        "levels":[{"identifier":"World_Level_0","pxWid":64,"pxHei":64,"externalRelPath":"x/World_Level_0.ldtkl","layerInstances":null,"fieldInstances":[]}]}"#;
    assert_eq!(list_ldtk_levels(json).unwrap(), vec!["World_Level_0"]);
    let err = import_ldtk(json, None).unwrap_err();
    assert!(err.contains("separate file `x/World_Level_0.ldtkl`"), "{err}");
    assert!(import_ldtk("{\"layers\":[]}", None).unwrap_err().contains("not an LDtk project"));
}

#[test]
fn tiled_json_platformer() {
    let r = import_path(&fixture("castle.tmj"), None).unwrap();
    let lvl = beatable(&r);
    assert_eq!(lvl.name, "Castle climb");
    assert_eq!(lvl.params.time, 90.0);
    assert_eq!(row(&r, 2), "#.............G....#");
    assert_eq!(row(&r, 3), "##########H#########");
    assert_eq!(row(&r, 4), "#......o..H........#");
    assert_eq!(row(&r, 6), "#..===....H........#");
    assert_eq!(row(&r, 8), "#@...o....H.......^#");
    assert!(r.text.contains("enemy 13,8 to 17,8"), "{}", r.text);
    assert!(has_note(&r, "tile layer `Sky` ignored: decorative"));
    assert!(has_note(&r, "object layer `Decor` ignored: decorative"));
    assert!(has_note(&r, "`lamp` ignored"));
    assert!(has_note(&r, "tiles of class `spike`"));
    assert!(has_note(&r, "tile `ledge` = `=`"));
    let direct = import_tiled_json(&read("castle.tmj"), &no_loader).unwrap();
    assert_eq!(direct, r);
}

#[test]
fn tmx_csv_topdown_with_external_tileset() {
    let r = import_path(&fixture("dungeon.tmx"), None).unwrap();
    let lvl = beatable(&r);
    assert_eq!(lvl.mode, ledge_core::Mode::TopDown);
    assert_eq!(lvl.name, "Dungeon & key");
    assert_eq!(row(&r, 3), "#.#...#o.#.#");
    assert_eq!(row(&r, 4), "#.#####..#D#");
    assert_eq!(row(&r, 5), "#k......##.#");
    assert_eq!(row(&r, 6), "######...#G#");
    assert!(has_note(&r, "tileset `dungeon.tsx` read"));
    assert!(has_note(&r, "tile layer `Floor`: 36 tiles ignored"));
    let rep = check(&lvl);
    assert_eq!(rep.coins_total, 1);

    let without = import_tmx(&read("dungeon.tmx"), &no_loader).unwrap();
    assert!(has_note(&without, "tileset `dungeon.tsx` could not be read"));
    let lvl = parses(&without);
    assert_eq!(lvl.doors.len(), 0);
    let loader = |p: &str| if p == "dungeon.tsx" { Some(read("dungeon.tsx")) } else { None };
    assert_eq!(import_tmx(&read("dungeon.tmx"), &loader).unwrap().text, r.text);
}

#[test]
fn tmx_base64_zlib_with_group() {
    let r = import_path(&fixture("cliffs.tmx"), None).unwrap();
    let lvl = beatable(&r);
    assert_eq!(lvl.name, "cliffs");
    assert_eq!(lvl.coins.len(), 3);
    assert_eq!(row(&r, 3), "#.................o.......G..#");
    assert_eq!(row(&r, 8), format!("#@{}^^..######", ".".repeat(18)));
    assert!(has_note(
        &r,
        "tile layer `Level/Hazards`: tiles (layer name `Hazards`, word `hazard`) -> `^`: 2 tiles"
    ));
    assert!(has_note(&r, "no map property `mode`; using platformer"));
}

#[test]
fn tiled_infinite_gzip_json_detected_by_keys() {
    let r = import_path(&fixture("infinite.json"), None).unwrap();
    let lvl = beatable(&r);
    assert_eq!((lvl.w, lvl.h), (16, 8));
    assert_eq!(lvl.name, "infinite");
    assert_eq!(row(&r, 6), "#@...........G.#");
    assert_eq!(row(&r, 7), "#####^^#########");
    assert!(has_note(&r, "infinite map: the used chunks span tiles -8,0 to 7,7"));
}

fn b64(data: &[u8]) -> String {
    const A: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::new();
    for c in data.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for k in 0..4 {
            if k <= c.len() {
                s.push(A[(n >> (18 - 6 * k) & 63) as usize] as char);
            } else {
                s.push('=');
            }
        }
    }
    s
}

fn le(gids: &[u32]) -> Vec<u8> {
    gids.iter().flat_map(|g| g.to_le_bytes()).collect()
}

const BOX: [u32; 24] = [1, 1, 1, 1, 1, 1, 1, 0, 0, 0, 0, 1, 1, 0, 0, 0, 0, 1, 1, 1, 1, 1, 1, 1];

fn tmx_with(data: &str, extra: &str) -> String {
    format!(
        r#"<?xml version="1.0"?><map orientation="orthogonal" width="6" height="4" tilewidth="8" tileheight="8"><tileset firstgid="1" name="t" tilewidth="8" tileheight="8"/>
<layer name="Walls" width="6" height="4">{data}</layer>
<objectgroup name="Spawns"><object name="player" x="8" y="16" width="8" height="8"/><object name="goal" x="32" y="16" width="8" height="8"/></objectgroup>{extra}</map>"#
    )
}

#[test]
fn tmx_encodings_and_flip_flags() {
    let mut flipped = BOX;
    flipped[0] |= 0x8000_0000;
    flipped[5] |= 0x4000_0000 | 0x2000_0000;
    let plain = tmx_with(&format!("<data encoding=\"base64\">{}</data>", b64(&le(&flipped))), "");
    let zlib = tmx_with(
        &format!(
            "<data encoding=\"base64\" compression=\"zlib\">{}</data>",
            b64(&miniz_oxide::deflate::compress_to_vec_zlib(&le(&BOX), 6))
        ),
        "",
    );
    let mut gz = vec![0x1f, 0x8b, 8, 0, 0, 0, 0, 0, 0, 255];
    gz.extend(miniz_oxide::deflate::compress_to_vec(&le(&BOX), 6));
    gz.extend([0u8; 8]);
    let gzip = tmx_with(&format!("<data encoding=\"base64\" compression=\"gzip\">\n  {}\n</data>", b64(&gz)), "");
    let xml_tiles: String = BOX
        .iter()
        .map(|g| if *g == 0 { "<tile/>".to_string() } else { format!("<tile gid=\"{g}\"/>") })
        .collect();
    let xml = tmx_with(&format!("<data>{xml_tiles}</data>"), "");
    let csv = tmx_with(&format!("<data encoding=\"csv\">{}</data>", BOX.map(|g| g.to_string()).join(",")), "");
    let want = "mode: platformer\nmap:\n######\n#....#\n#@..G#\n######\n";
    for t in [plain, zlib, gzip, xml, csv] {
        let r = import_tmx(&t, &no_loader).unwrap();
        assert_eq!(r.text, want, "{t}");
        beatable(&r);
    }
    let zstd = tmx_with("<data encoding=\"base64\" compression=\"zstd\">KLUv/WAAAA==</data>", "");
    assert!(import_tmx(&zstd, &no_loader).unwrap_err().contains("zstd"));
    let short = tmx_with("<data encoding=\"csv\">1,1,1</data>", "");
    assert!(import_tmx(&short, &no_loader).unwrap_err().contains("expected 24"));
}

#[test]
fn non_orthogonal_and_non_maps_fail_clearly() {
    let iso = r#"<map orientation="isometric" width="2" height="2" tilewidth="64" tileheight="32"></map>"#;
    assert!(import_tmx(iso, &no_loader).unwrap_err().contains("orthogonal"));
    let hex = r#"{"type":"map","orientation":"hexagonal","width":2,"height":2,"tilewidth":16,"tileheight":16,"layers":[],"tilesets":[]}"#;
    assert!(import_tiled_json(hex, &no_loader).unwrap_err().contains("orthogonal"));
    assert!(import_tmx("<tileset name=\"x\"/>", &no_loader).unwrap_err().contains("tileset"));
    assert!(import_tmx("<map><layer></map>", &no_loader).unwrap_err().contains("XML"));
    assert!(import_path(&fixture("dungeon.tsx"), None).unwrap_err().contains("tileset"));
    assert!(import_path(&fixture("missing.tmx"), None).is_err());
    let big = r#"<map orientation="orthogonal" width="600" height="20" tilewidth="16" tileheight="16"></map>"#;
    assert!(import_tmx(big, &no_loader).unwrap_err().contains("512x512"));
}

#[test]
fn overrides_priorities_and_fixes() {
    let json = r##"{"type":"map","orientation":"orthogonal","width":8,"height":4,"tilewidth":16,"tileheight":16,"infinite":false,"tilesets":[],
      "layers":[
        {"type":"tilelayer","name":"Stuff","width":8,"height":4,"properties":[{"name":"ledge","type":"string","value":"#"}],
         "data":[1,1,1,1,1,1,1,1, 1,0,0,0,0,0,0,1, 1,0,0,0,0,0,0,1, 1,1,1,1,1,1,1,1]},
        {"type":"objectgroup","name":"Objects","objects":[
          {"id":1,"name":"Player","x":16,"y":32,"width":16,"height":16},
          {"id":2,"name":"Player","x":48,"y":32,"width":16,"height":16},
          {"id":3,"name":"thing","x":96,"y":32,"width":16,"height":16,"properties":[{"name":"ledge","type":"string","value":"G"}]},
          {"id":4,"name":"Coin","x":0,"y":0,"width":16,"height":16},
          {"id":5,"name":"Spikes","x":64,"y":16,"width":32,"height":16,"properties":[{"name":"ledge","type":"string","value":"lava pit"}]},
          {"id":6,"name":"Platform","x":16,"y":16,"width":16,"height":16,"properties":[{"name":"ledge","type":"string","value":"."}]},
          {"id":7,"name":"Exit","x":96,"y":32,"width":16,"height":16}
        ]}]}"##;
    let r = import_tiled_json(json, &no_loader).unwrap();
    parses(&r);
    assert_eq!(row(&r, 0), "o#######");
    assert_eq!(row(&r, 1), "#...^^.#");
    assert_eq!(row(&r, 2), "#@....G#");
    assert!(has_note(&r, "kept `o` over `#` at 0,0"));
    assert!(has_note(&r, "2 player starts found; kept the first one placed, at 1,2, and removed 3,2"));
    assert!(has_note(&r, "object `ledge` = `lava pit`, word `lava`"));
    assert!(has_note(&r, "`Platform` left out"));
    assert!(has_note(&r, "tiles (layer `ledge` = `#`)") || has_note(&r, "layer `ledge` = `#`"));
}

#[test]
fn missing_start_and_goal_are_notes_not_errors() {
    let json = r#"{"type":"map","orientation":"orthogonal","width":3,"height":2,"tilewidth":16,"tileheight":16,"tilesets":[],
      "layers":[{"type":"tilelayer","name":"Main","width":3,"height":2,"data":[0,0,0,5,5,5]}]}"#;
    let r = import_tiled_json(json, &no_loader).unwrap();
    assert_eq!(r.text, "mode: platformer\nmap:\n...\n###\n");
    assert!(has_note(&r, "guess: nothing else is solid"));
    assert!(has_note(&r, "no player start"));
    assert!(has_note(&r, "no goal"));
}

#[test]
fn movers_paths_and_shapes() {
    let json = r#"{"type":"map","orientation":"orthogonal","width":12,"height":8,"tilewidth":16,"tileheight":16,"tilesets":[],
      "layers":[
        {"type":"objectgroup","name":"Collision","objects":[
          {"id":1,"x":0,"y":112,"width":192,"height":16},
          {"id":2,"x":0,"y":0,"width":16,"height":112},
          {"id":3,"x":176,"y":0,"width":16,"height":112},
          {"id":4,"x":0,"y":0,"width":192,"height":0,"polyline":[{"x":0,"y":0},{"x":191,"y":0}]}
        ]},
        {"type":"objectgroup","name":"Actors","objects":[
          {"id":5,"name":"Player","x":16,"y":96,"width":16,"height":16},
          {"id":6,"name":"Goal","x":160,"y":96,"width":16,"height":16},
          {"id":7,"name":"Elevator","x":64,"y":48,"width":48,"height":8},
          {"id":8,"name":"Bat","type":"enemy","x":40,"y":24,"polyline":[{"x":0,"y":0},{"x":0,"y":48}]},
          {"id":9,"name":"Ghost","type":"enemy","x":136,"y":24,"polyline":[{"x":0,"y":0},{"x":16,"y":32}]},
          {"id":10,"name":"Walker","type":"enemy","x":72,"y":112,"polyline":[{"x":0,"y":0},{"x":48,"y":0}]},
          {"id":11,"name":"Pit","type":"hazard","x":104,"y":96,"width":20,"height":20,"ellipse":true},
          {"id":12,"name":"Wedge","type":"solid","x":16,"y":16,"polygon":[{"x":0,"y":0},{"x":40,"y":0},{"x":0,"y":40}]}
        ]}]}"#;
    let r = import_tiled_json(json, &no_loader).unwrap();
    let lvl = parses(&r);
    assert_eq!(row(&r, 0), "############");
    assert_eq!(row(&r, 1), "###........#");
    assert_eq!(row(&r, 2), "##.......E.#");
    assert_eq!(row(&r, 3), "#...MMM....#");
    assert_eq!(row(&r, 6), "#@.....^..G#");
    assert!(r.text.contains("enemy 2,1 to 2,4\n"), "{}", r.text);
    assert!(r.text.contains("enemy 4,6 to 7,6\n"), "{}", r.text);
    assert!(has_note(&r, "polyline not used as a path"));
    assert!(has_note(&r, "ran inside solid tiles"));
    assert_eq!(lvl.movers.len(), 4);
}

#[test]
fn templates_and_tileset_classes() {
    let tmx = r#"<?xml version="1.0" encoding="UTF-8"?>
<map version="1.8" orientation="orthogonal" width="6" height="4" tilewidth="16" tileheight="16" infinite="0">
 <tileset firstgid="1" source="objs.tsx"/>
 <layer name="Ground" width="6" height="4"><data encoding="csv">1,1,1,1,1,1,1,0,0,0,0,1,1,0,0,0,0,1,1,1,1,1,1,1</data></layer>
 <objectgroup name="game">
  <object id="1" template="templates/hero.tx" x="16" y="48"/>
  <object id="2" template="templates/gem.tx" x="48" y="48"/>
  <object id="3" template="templates/missing.tx" x="48" y="48"/>
  <object id="4" name="FinishLine" x="64" y="32" width="16" height="16"/>
 </objectgroup>
</map>"#;
    let tsx = r#"<tileset name="objs" tilewidth="16" tileheight="16" tilecount="4" columns="4"><tile id="1" type="coin"/></tileset>"#;
    let seen = std::cell::RefCell::new(Vec::new());
    let loader = |p: &str| {
        seen.borrow_mut().push(p.to_string());
        match p {
            "objs.tsx" => Some(tsx.to_string()),
            "templates/hero.tx" => Some(
                r#"<template><tileset firstgid="1" source="../objs.tsx"/><object name="hero" type="hero" gid="4" width="16" height="16"/></template>"#
                    .to_string(),
            ),
            "templates/gem.tx" => {
                Some(r#"<template><tileset firstgid="1" source="../objs.tsx"/><object gid="2" width="16" height="16"/></template>"#.to_string())
            }
            _ => None,
        }
    };
    let r = import_tmx(tmx, &loader).unwrap();
    beatable(&r);
    assert_eq!(row(&r, 2), "#@.oG#");
    assert!(has_note(&r, "template `templates/missing.tx` could not be read"));
    assert!(!seen.borrow().iter().any(|p| p.contains("..")), "{:?}", seen.borrow());
}

#[test]
fn full_ground_layer_reads_as_floor() {
    let json = r#"{"type":"map","orientation":"orthogonal","width":4,"height":3,"tilewidth":16,"tileheight":16,"tilesets":[],
      "properties":[{"name":"mode","type":"string","value":"top-down"}],
      "layers":[
        {"type":"tilelayer","name":"Ground","width":4,"height":3,"data":[1,1,1,1,1,1,1,1,1,1,1,1]},
        {"type":"tilelayer","name":"Walls","width":4,"height":3,"data":[2,2,2,2,2,0,0,2,2,2,2,2]},
        {"type":"objectgroup","name":"Objects","objects":[
          {"id":1,"name":"Start","point":true,"x":24,"y":24},
          {"id":2,"name":"Goal","point":true,"x":40,"y":24}]}]}"#;
    let r = import_tiled_json(json, &no_loader).unwrap();
    assert_eq!(r.text, "mode: topdown\nmap:\n####\n#@G#\n####\n");
    beatable(&r);
    assert!(has_note(&r, "the layer reads as floor"));
    let single = r#"{"type":"map","orientation":"orthogonal","width":2,"height":2,"tilewidth":16,"tileheight":16,"tilesets":[],
      "layers":[{"type":"tilelayer","name":"Tile Layer 1","width":2,"height":2,"data":[3,3,3,3]}]}"#;
    let r = import_tiled_json(single, &no_loader).unwrap();
    assert_eq!(r.text, "mode: platformer\nmap:\n..\n..\n");
    assert!(has_note(&r, "covers nearly the whole map, so it reads as floor"));
}
