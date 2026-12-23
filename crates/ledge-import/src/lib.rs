mod codec;
mod godot;
mod grid;
mod ldtk;
mod names;
mod tiled;
mod xml;

use std::path::Path;

pub use godot::{GodotLevel, GodotOptions, GodotUnits};

pub const FORMATS: &str = "Ledge reads .lvl levels and imports Godot 4 scenes (.tscn), LDtk projects (.ldtk) and Tiled maps (.tmj, .json, .tmx)";

pub fn is_godot_scene(path: &Path) -> bool {
    path.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("tscn"))
}

pub fn import_godot(path: &Path, opts: &GodotOptions) -> Result<GodotLevel, String> {
    godot::import(path, opts).map_err(|e| format!("{}: {e}", path.display()))
}

pub fn export_godot(level: &GodotLevel, fixed: &str, keep_uid: bool) -> Result<(String, Vec<String>), String> {
    godot::export(level, fixed, keep_uid)
}

pub fn godot_report_text(text: &str, r: &ledge_core::Report, u: &GodotUnits) -> String {
    godot::report_text(text, r, u)
}

pub fn godot_report_json(json: &str, r: &ledge_core::Report, u: &GodotUnits) -> String {
    godot::report_json(json, r, u)
}

pub fn godot_label(d: &ledge_core::check::Diag, u: &GodotUnits) -> Option<String> {
    godot::label(d, u)
}

pub fn godot_status(d: &ledge_core::check::Diag, u: &GodotUnits) -> Option<String> {
    godot::status(d, u)
}

pub fn godot_units_line(u: &GodotUnits) -> String {
    godot::units_line(u)
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Imported {
    pub text: String,
    pub notes: Vec<String>,
}

pub fn import_ldtk(json: &str, level: Option<&str>) -> Result<Imported, String> {
    ldtk::import(json, level, &|_| None)
}

pub fn list_ldtk_levels(json: &str) -> Result<Vec<String>, String> {
    ldtk::list(json)
}

pub fn import_tiled_json(json: &str, tileset_loader: &dyn Fn(&str) -> Option<String>) -> Result<Imported, String> {
    tiled::import_json(json, tileset_loader, None)
}

pub fn import_tmx(xml: &str, tileset_loader: &dyn Fn(&str) -> Option<String>) -> Result<Imported, String> {
    tiled::import_tmx(xml, tileset_loader, None)
}

#[derive(PartialEq)]
enum Format {
    Ldtk,
    TiledJson,
    Tmx,
}

fn sniff(text: &str) -> Result<Format, String> {
    if text.trim_start_matches('\u{feff}').trim_start().starts_with('<') {
        return Ok(Format::Tmx);
    }
    if text.trim_start().starts_with("[gd_resource") {
        return Err("this is a Godot resource, not a scene; import the .tscn scene that uses it".into());
    }
    let v: serde_json::Value = serde_json::from_str(text).map_err(|_| "not a map Ledge can import".to_string())?;
    let has = |k: &str| v.get(k).is_some();
    let ty = v.get("type").and_then(|t| t.as_str());
    if has("jsonVersion") || (has("defs") && (has("levels") || has("worlds"))) {
        Ok(Format::Ldtk)
    } else if ty == Some("map") || (has("layers") && has("tilewidth")) {
        Ok(Format::TiledJson)
    } else if ty == Some("tileset") {
        Err("this is a Tiled tileset, not a map; import the map that uses it".into())
    } else {
        Err("the JSON is neither an LDtk project (no `jsonVersion`/`defs`/`levels`) nor a Tiled map (no `layers`/`tilewidth`)".into())
    }
}

pub fn import_path(path: &Path, level: Option<&str>) -> Result<Imported, String> {
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    match ext.as_str() {
        "ldtkl" => return Err("a .ldtkl file is one level of an LDtk project saved separately; import the project's .ldtk file and pick the level".into()),
        "tsx" | "tsj" => return Err("this is a Tiled tileset, not a map; import the .tmx or .tmj map that uses it".into()),
        "tx" | "tj" => return Err("this is a Tiled object template, not a map".into()),
        "tscn" => return import_godot(path, &GodotOptions::default()).map(|g| g.imported),
        "tres" | "res" => return Err(format!("{}: this is a Godot resource, not a scene; import the .tscn scene that uses it", path.display())),
        "scn" => return Err(format!("{}: this is a binary Godot scene; save it as a text scene (.tscn) in Godot, then import that", path.display())),
        "godot" => return Err(format!("{}: this is a Godot project file; import one of its scenes (.tscn)", path.display())),
        "gd" => return Err(format!("{}: this is a GDScript file; import the .tscn scene of the level", path.display())),
        "lvl" => return Err(format!("{}: this is already a Ledge level; run `ledge check` on it directly", path.display())),
        _ => {}
    }
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
    if text.trim_start().starts_with("[gd_scene") {
        return import_godot(path, &GodotOptions::default()).map(|g| g.imported);
    }
    let dir = path.parent().map(Path::to_path_buf).unwrap_or_default();
    let loader = move |rel: &str| -> Option<String> {
        let p = dir.join(rel.replace('\\', "/"));
        std::fs::read_to_string(p)
            .ok()
            .map(|t| t.strip_prefix('\u{feff}').map(String::from).unwrap_or(t))
    };
    let stem = path.file_stem().and_then(|s| s.to_str());
    let format = match ext.as_str() {
        "ldtk" => Format::Ldtk,
        "tmj" => Format::TiledJson,
        "tmx" => Format::Tmx,
        _ => sniff(text).map_err(|e| format!("{}: {e}. {FORMATS}", path.display()))?,
    };
    let mut r = match format {
        Format::Ldtk => ldtk::import(text, level, &loader),
        Format::TiledJson => tiled::import_json(text, &loader, stem),
        Format::Tmx => tiled::import_tmx(text, &loader, stem),
    }
    .map_err(|e| format!("{}: {e}", path.display()))?;
    if level.is_some() && format != Format::Ldtk {
        r.notes
            .insert(0, "a level was named, but only LDtk projects have several levels; ignored".into());
    }
    Ok(r)
}
