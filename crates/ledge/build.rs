fn main() {
    let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../web/ledge.wasm");
    println!("cargo:rerun-if-changed={}", src.display());
    let raw = std::fs::read(&src).expect("web/ledge.wasm is missing; run scripts/build-web.sh");
    let packed = miniz_oxide::deflate::compress_to_vec(&raw, 10);
    let out = std::path::Path::new(&std::env::var("OUT_DIR").unwrap()).join("ledge.wasm.deflate");
    std::fs::write(out, packed).unwrap();
}
