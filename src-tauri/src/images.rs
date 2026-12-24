//! Lets the pages show images from outside the app, and only the ones meant for them: files in the
//! images folder and the background of the current break.

use crate::settings::Settings;
use crate::shuffled::Shuffled;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use tauri::http::{Request, Response, StatusCode};

pub const SCHEME: &str = "local";
const TYPES: [&str; 5] = ["png", "jpg", "jpeg", "webp", "gif"];
static BACKGROUND: Mutex<Option<PathBuf>> = Mutex::new(None);

pub fn is_file_name(name: &str, types: &[&str]) -> bool {
    let is_safe = |byte: u8| byte.is_ascii_alphanumeric() || b"._-".contains(&byte);
    name.bytes().all(is_safe)
        && name.rsplit_once('.').is_some_and(|(start, end)| {
            !start.is_empty() && types.contains(&end.to_ascii_lowercase().as_str())
        })
}

fn url(path: &str) -> String {
    if cfg!(windows) {
        format!("http://{SCHEME}.localhost/{path}")
    } else {
        format!("{SCHEME}://localhost/{path}")
    }
}

fn own_image(name: &str) -> Option<PathBuf> {
    let path = is_file_name(name, &TYPES).then(|| crate::paths::user_data().join("images").join(name))?;
    path.is_file().then_some(path)
}

pub fn own_image_url(name: &str) -> Option<String> {
    own_image(name).map(|_| url(&format!("images/{name}")))
}

pub fn answer(request: Request<Vec<u8>>) -> Response<Vec<u8>> {
    let path = request.uri().path().trim_start_matches('/');
    let file = match path.strip_prefix("images/") {
        Some(name) => own_image(name),
        None if path.starts_with("background") => BACKGROUND.lock().unwrap().clone(),
        None => None,
    };
    let content = file.and_then(|file| Some((std::fs::read(&file).ok()?, extension(&file))));
    let (bytes, kind) = match content {
        Some((bytes, kind)) => (bytes, if kind == "jpg" { "jpeg".into() } else { kind }),
        None => {
            return Response::builder().status(StatusCode::NOT_FOUND).body(vec![]).unwrap();
        }
    };
    Response::builder().header("Content-Type", format!("image/{kind}")).body(bytes).unwrap()
}

fn extension(path: &Path) -> String {
    path.extension().unwrap_or_default().to_string_lossy().to_ascii_lowercase()
}

pub struct Backgrounds(Shuffled<PathBuf>);

impl Backgrounds {
    pub fn read(settings: &Settings) -> Self {
        let folder = PathBuf::from(settings.text("breakImageFolder"));
        if !settings.flag("breakBackgroundImage") {
            return Self(Shuffled::new(vec![]));
        }
        if !folder.is_absolute() {
            crate::error!("invalid background image folder '{}'", folder.display());
            return Self(Shuffled::new(vec![]));
        }
        let files: Vec<PathBuf> = std::fs::read_dir(&folder)
            .into_iter()
            .flatten()
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| path.is_file() && TYPES[..4].contains(&extension(path).as_str()))
            .collect();
        if files.is_empty() {
            crate::error!("no background images found in folder '{}'", folder.display());
        }
        Self(Shuffled::new(files))
    }

    /// Picks the image of the next break and returns its address.
    pub fn next(&mut self) -> Option<String> {
        let image = self.0.next();
        *BACKGROUND.lock().unwrap() = image.clone();
        // A new address each time, so that no page shows the image of an earlier break.
        image.map(|_| url(&format!("background/{}", crate::app::now())))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_only_plain_image_names() {
        for name in ["cat.png", "Cat-2.JPG", "a_b.c.webp"] {
            assert!(is_file_name(name, &TYPES), "{name}");
        }
        for name in ["../cat.png", "a/b.png", "a\\b.png", "cat.svg", ".png", "cat", "c at.png", ""] {
            assert!(!is_file_name(name, &TYPES), "{name}");
        }
    }

    #[test]
    fn answers_only_for_known_images() {
        let ask = |path: &str| {
            answer(Request::builder().uri(format!("local://localhost{path}")).body(vec![]).unwrap()).status()
        };
        assert_eq!(ask("/etc/passwd"), StatusCode::NOT_FOUND);
        assert_eq!(ask("/images/..%2Fconfig.json"), StatusCode::NOT_FOUND);
        assert_eq!(ask("/background/1"), StatusCode::NOT_FOUND);
    }
}
