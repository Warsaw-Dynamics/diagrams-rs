//! The libraries of PlantUML, unpacked to a folder, for sources that include them.
use diagram_scene::{IncludeRequest, IncludeResolver, IncludedSource};
use std::{fs, path::PathBuf};

/// A folder for each library, with `path.puml`, `_sprite/name.txt` and `_svg/name.svg`. A file `_link` names the
/// library that another name stands for.
pub struct Libraries {
    pub root: PathBuf,
}

impl IncludeResolver for Libraries {
    fn resolve(&self, request: &IncludeRequest<'_>) -> Result<IncludedSource, String> {
        let refuse = |reason: &str| format!("cannot include {:?}: {reason}", request.path);
        let path = request
            .path
            .trim()
            .strip_prefix('<')
            .and_then(|path| path.strip_suffix('>'));
        let path = path
            .ok_or_else(|| refuse("it is no library"))?
            .to_ascii_lowercase();
        let (library, path) = path
            .split_once('/')
            .ok_or_else(|| refuse("it names no file"))?;
        let path = path.trim_end_matches(".puml");
        let text = self
            .read(library, &format!("{path}.puml"))
            .ok_or_else(|| refuse("there is no such file"))?;
        Ok(IncludedSource {
            name: format!("<{library}/{path}>"),
            text: text
                .lines()
                .map(|line| self.fill_sprite(line) + "\n")
                .collect(),
        })
    }
}

impl Libraries {
    fn read(&self, library: &str, path: &str) -> Option<String> {
        let home = self.root.join(library);
        let target = fs::read_to_string(home.join("_link"));
        let home = target.map_or(home, |target| self.root.join(target.trim()));
        let file = home.join(path).canonicalize().ok()?;
        let is_inside = file.starts_with(self.root.canonicalize().ok()?);
        let bytes = fs::read(file).ok().filter(|_| is_inside)?;
        Some(String::from_utf8_lossy(&bytes).into_owned())
    }

    /// Writes the picture itself in place of a reference to it: `sprite $name #library#picture`, with colons for SVG.
    fn fill_sprite(&self, line: &str) -> String {
        self.find_sprite(line).unwrap_or_else(|| line.to_owned())
    }

    fn find_sprite(&self, line: &str) -> Option<String> {
        let (name, reference) = line
            .trim()
            .strip_prefix("sprite ")?
            .trim()
            .split_once(char::is_whitespace)?;
        let reference = reference.trim();
        if let Some(reference) = reference.strip_prefix('#') {
            let (library, picture) = reference.split_once('#')?;
            let text = self.read(library, &format!("_sprite/{picture}.txt"))?;
            let (size, rows) = text.split_once('\n')?;
            return Some(format!("sprite {name} [{size}/16] {{\n{rows}}}"));
        }
        let (library, picture) = reference.strip_prefix(':')?.split_once(':')?;
        let svg = self.read(library, &format!("_svg/{picture}.svg"))?;
        Some(format!(
            "sprite {name} {}",
            svg.lines().collect::<Vec<_>>().join(" ")
        ))
    }
}
