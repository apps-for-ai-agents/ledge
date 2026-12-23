const HTML: &str = include_str!("../../../web/index.html");
const JS: &str = include_str!("../../../web/app.js");
const WASM_DEFLATED: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/ledge.wasm.deflate"));

fn fill(html: &str, id: &str, kind: &str, attrs: &str, body: &str) -> Result<String, String> {
    let tag = format!("<script id=\"{id}\" type=\"{kind}\"></script>");
    if html.matches(&tag).count() != 1 {
        return Err(format!("web/index.html must contain `{tag}` exactly once"));
    }
    Ok(html.replacen(&tag, &format!("<script id=\"{id}\" type=\"{kind}\"{attrs}>{body}</script>"), 1))
}

pub fn page(level: &str, inputs: Option<&[u8]>) -> Result<String, String> {
    let mut html = fill(HTML, "ledge-wasm", "application/octet-stream", " data-deflate=\"raw\"", &crate::mcp::b64(WASM_DEFLATED))?;
    html = fill(&html, "ledge-level", "application/octet-stream", "", &crate::mcp::b64(level.as_bytes()))?;
    let tr = inputs.map(ledge_core::trace::encode).unwrap_or_default();
    html = fill(&html, "ledge-inputs", "text/plain", "", &tr)?;
    let src = "<script src=\"app.js\"></script>";
    if html.matches(src).count() != 1 {
        return Err("web/index.html must load app.js exactly once".into());
    }
    let js = JS.replace("</script", "<\\/script");
    Ok(html.replacen(src, &format!("<script>\n{js}\n</script>"), 1))
}

pub fn should_open(force: bool, never: bool) -> bool {
    use std::io::IsTerminal;
    if never {
        return false;
    }
    if force {
        return true;
    }
    let display = cfg!(any(target_os = "macos", target_os = "windows")) || std::env::var_os("DISPLAY").is_some() || std::env::var_os("WAYLAND_DISPLAY").is_some();
    display && std::io::stdout().is_terminal() && std::env::var_os("CI").is_none()
}

pub fn open(path: &str) -> bool {
    let cmd = if cfg!(target_os = "macos") {
        "open"
    } else if cfg!(target_os = "windows") {
        "explorer"
    } else {
        "xdg-open"
    };
    std::process::Command::new(cmd)
        .arg(path)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .is_ok()
}
