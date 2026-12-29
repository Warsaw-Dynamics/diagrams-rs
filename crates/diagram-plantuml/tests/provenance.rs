use serde_json::Value;
use std::path::Path;

#[test]
fn should_name_the_credits_and_the_translation_of_every_file() {
    // given
    let crate_folder = Path::new(env!("CARGO_MANIFEST_DIR"));
    let manifest: Value =
        serde_json::from_str(include_str!("../provenance/plantuml-mit-1.2026.9.json")).unwrap();
    // when
    let files = manifest["sourceFiles"].as_array().unwrap();
    // then
    assert_eq!(files.len(), 1270);
    for file in files {
        let credits = file["credits"].as_array().unwrap();
        assert!(
            credits
                .iter()
                .any(|credit| credit.as_str().unwrap().contains("Copyright")),
            "{file}"
        );
        for path in file["rust"].as_array().unwrap() {
            let path = crate_folder.join(path.as_str().unwrap());
            assert!(path.is_file(), "{} is missing", path.display());
        }
    }
}
