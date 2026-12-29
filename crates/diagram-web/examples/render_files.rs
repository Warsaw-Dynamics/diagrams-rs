//! Renders files as the browser module does, for compare-native.mjs: `render_files <list> <out>` writes for line n of
//! the list `<out>/<n>.svg`, or `<out>/<n>.err` with the message.
use std::path::Path;

fn main() {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let [list, out] = arguments.as_slice() else {
        panic!("expected <list> <out>, got {arguments:?}")
    };
    let list =
        std::fs::read_to_string(list).unwrap_or_else(|error| panic!("cannot read {list}: {error}"));
    for (index, path) in list.lines().enumerate() {
        write_result(path, &Path::new(out).join(index.to_string()));
    }
}

fn write_result(path: &str, target: &Path) {
    let source = std::fs::read(path).unwrap_or_else(|error| panic!("cannot read {path}: {error}"));
    let request = serde_json::json!({ "source": String::from_utf8_lossy(&source) });
    let (name, bytes) = match diagram_web::render_natively(request.to_string().as_bytes()) {
        Ok(svg) => (target.with_extension("svg"), svg),
        Err(message) => (target.with_extension("err"), message.into_bytes()),
    };
    std::fs::write(&name, bytes)
        .unwrap_or_else(|error| panic!("cannot write {}: {error}", name.display()));
}
