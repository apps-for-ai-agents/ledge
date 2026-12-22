mod codec;
mod grid;
mod ldtk;
mod names;
mod tiled;
mod xml;

use std::path::Path;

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
    let v: serde_json::Value = serde_json::from_str(text).map_err(|e| format!("neither XML nor valid JSON: {e}"))?;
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
        _ => {}
    }
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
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
        _ => sniff(text)?,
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
