/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::display::{safe_display_text, valid_profile_name};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::error::Error;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use url::Url;

const FORMAT_VERSION: u32 = 1;
const MAX_RESTORE_BYTES: u64 = 100_000_000;

fn valid_profile_id(id: &str) -> bool {
    if id == "default" {
        return true;
    }
    let Some(number) = id.strip_prefix("profile-") else {
        return false;
    };
    number
        .parse::<u64>()
        .ok()
        .filter(|value| *value > 0)
        .is_some_and(|value| value.to_string() == number)
}

fn valid_bookmark_url(value: &str) -> bool {
    let Ok(url) = Url::parse(value) else {
        return false;
    };
    matches!(url.scheme(), "http" | "https")
        && url.host().is_some()
        && url.as_str() == value
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub(super) struct Bookmark {
    pub url: String,
    pub title: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub(super) struct LocalProfile {
    pub id: String,
    pub name: String,
    pub bookmarks: Vec<Bookmark>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub(super) struct BrowserData {
    version: u32,
    active_profile: String,
    profiles: Vec<LocalProfile>,
}

impl Default for BrowserData {
    fn default() -> Self {
        Self {
            version: FORMAT_VERSION,
            active_profile: "default".to_owned(),
            profiles: vec![LocalProfile {
                id: "default".to_owned(),
                name: "Padrão".to_owned(),
                bookmarks: Vec::new(),
            }],
        }
    }
}

impl BrowserData {
    pub(super) fn data_path() -> Result<PathBuf, Box<dyn Error>> {
        if let Some(path) = std::env::var_os("SERVO_BROWSER_DATA_DIR") {
            return Ok(PathBuf::from(path).join("browser-data.json"));
        }
        #[cfg(target_os = "windows")]
        let base = std::env::var_os("LOCALAPPDATA").ok_or("LOCALAPPDATA indisponível")?;
        #[cfg(not(target_os = "windows"))]
        let base = std::env::var_os("XDG_DATA_HOME")
            .or_else(|| {
                std::env::var_os("HOME")
                    .map(|home| PathBuf::from(home).join(".local/share").into_os_string())
            })
            .ok_or("diretório de dados indisponível")?;
        Ok(PathBuf::from(base)
            .join("ServoRustBrowser")
            .join("browser-data.json"))
    }

    pub(super) fn load(path: &Path) -> Result<Self, Box<dyn Error>> {
        if !path.exists() {
            let backup = path.with_extension("bak");
            if !backup.exists() {
                return Ok(Self::default());
            }
            return Self::parse(&fs::read(backup)?);
        }
        let primary = fs::read(path)?;
        Self::parse(&primary).or_else(|primary_error| {
            fs::read(path.with_extension("bak"))
                .ok()
                .and_then(|backup| Self::parse(&backup).ok())
                .ok_or(primary_error)
        })
    }

    fn parse(bytes: &[u8]) -> Result<Self, Box<dyn Error>> {
        let mut data: Self = serde_json::from_slice(bytes)?;
        if data.version != FORMAT_VERSION || data.profiles.is_empty() {
            return Err("arquivo de perfis inválido ou incompatível".into());
        }
        let mut ids = HashSet::new();
        for profile in &data.profiles {
            if !valid_profile_id(&profile.id)
                || !valid_profile_name(&profile.name)
                || !ids.insert(profile.id.clone())
                || profile
                    .bookmarks
                    .iter()
                    .any(|bookmark| !valid_bookmark_url(&bookmark.url))
            {
                return Err("perfil ou favorito inválido no arquivo de dados".into());
            }
        }
        if !ids.contains(&data.active_profile) {
            return Err("perfil ativo não encontrado no arquivo de dados".into());
        }
        for profile in &mut data.profiles {
            for bookmark in &mut profile.bookmarks {
                bookmark.title = safe_display_text(&bookmark.title, 200);
            }
        }
        Ok(data)
    }

    pub(super) fn load_backup_exact(path: &Path) -> Result<Self, Box<dyn Error>> {
        let mut bytes = Vec::new();
        fs::File::open(path)?
            .take(MAX_RESTORE_BYTES + 1)
            .read_to_end(&mut bytes)?;
        if bytes.len() as u64 > MAX_RESTORE_BYTES {
            return Err("backup maior que 100 MB".into());
        }
        Self::parse(&bytes)
    }

    pub(super) fn save(&self, path: &Path) -> Result<(), Box<dyn Error>> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let serialized = serde_json::to_vec_pretty(self)?;
        let temporary = path.with_extension("tmp");
        fs::write(&temporary, serialized)?;
        if path.exists() {
            if Self::parse(&fs::read(path)?).is_ok() {
                fs::copy(path, path.with_extension("bak"))?;
            }
            fs::remove_file(path)?;
        }
        if let Err(error) = fs::rename(temporary, path) {
            let backup = path.with_extension("bak");
            if backup.exists() && !path.exists() {
                let _ = fs::copy(backup, path);
            }
            return Err(error.into());
        }
        Ok(())
    }

    pub(super) fn active_profile(&self) -> &LocalProfile {
        self.profiles
            .iter()
            .find(|profile| profile.id == self.active_profile)
            .expect("perfil ativo validado")
    }

    fn active_profile_mut(&mut self) -> &mut LocalProfile {
        let active = self.active_profile.clone();
        self.profiles
            .iter_mut()
            .find(|profile| profile.id == active)
            .expect("perfil ativo validado")
    }

    pub(super) fn profiles(&self) -> &[LocalProfile] {
        &self.profiles
    }

    pub(super) fn create_profile(&mut self, name: &str) -> Result<String, Box<dyn Error>> {
        let name = name.trim();
        if !valid_profile_name(name) {
            return Err("nome do perfil inválido ou contém caracteres de controle".into());
        }
        let next = self
            .profiles
            .iter()
            .filter_map(|profile| profile.id.strip_prefix("profile-")?.parse::<u64>().ok())
            .max()
            .unwrap_or(0)
            .checked_add(1)
            .ok_or("limite de IDs de perfil atingido")?;
        let id = format!("profile-{next}");
        self.profiles.push(LocalProfile {
            id: id.clone(),
            name: name.to_owned(),
            bookmarks: Vec::new(),
        });
        self.active_profile = id.clone();
        Ok(id)
    }

    pub(super) fn switch_profile(&mut self, id: &str) -> Result<(), Box<dyn Error>> {
        if !self.profiles.iter().any(|profile| profile.id == id) {
            return Err("perfil não encontrado".into());
        }
        self.active_profile = id.to_owned();
        Ok(())
    }

    pub(super) fn add_bookmark(&mut self, url: &str, title: &str) -> Result<bool, Box<dyn Error>> {
        let parsed = Url::parse(url)?;
        if !matches!(parsed.scheme(), "http" | "https") || parsed.host().is_none() {
            return Err("somente páginas HTTP/HTTPS podem ser favoritas".into());
        }
        let url = parsed.to_string();
        let profile = self.active_profile_mut();
        if profile.bookmarks.iter().any(|bookmark| bookmark.url == url) {
            return Ok(false);
        }
        let title = safe_display_text(title.trim(), 200);
        profile.bookmarks.push(Bookmark {
            url,
            title: if title.is_empty() {
                parsed.host_str().unwrap_or("Página").to_owned()
            } else {
                title
            },
        });
        Ok(true)
    }

    pub(super) fn remove_bookmark(&mut self, url: &str) -> bool {
        let profile = self.active_profile_mut();
        let before = profile.bookmarks.len();
        profile.bookmarks.retain(|bookmark| bookmark.url != url);
        before != profile.bookmarks.len()
    }

    pub(super) fn import_html(&mut self, html: &str) -> usize {
        let lower = html.to_ascii_lowercase();
        let mut cursor = 0;
        let mut imported = 0;
        while let Some(offset) = lower[cursor..].find("<a ") {
            let start = cursor + offset;
            let Some(tag_end) = find_tag_end(html, start) else {
                break;
            };
            let tag = &html[start..=tag_end];
            let Some(href) = attribute_value(tag, "href") else {
                cursor = tag_end + 1;
                continue;
            };
            let Some(close_offset) = lower[tag_end + 1..].find("</a>") else {
                break;
            };
            let close = tag_end + 1 + close_offset;
            let title = strip_tags(&html[tag_end + 1..close]);
            if self
                .add_bookmark(&decode_html_entities(&href), &decode_html_entities(&title))
                .unwrap_or(false)
            {
                imported += 1;
            }
            cursor = close + 4;
        }
        imported
    }

    pub(super) fn export_html(&self) -> String {
        let mut html = String::from(
            "<!DOCTYPE NETSCAPE-Bookmark-file-1>\n<META HTTP-EQUIV=\"Content-Type\" CONTENT=\"text/html; charset=UTF-8\">\n<TITLE>Favoritos</TITLE>\n<H1>Favoritos</H1>\n<DL><p>\n",
        );
        for bookmark in &self.active_profile().bookmarks {
            html.push_str(&format!(
                "  <DT><A HREF=\"{}\">{}</A>\n",
                escape_html(&bookmark.url),
                escape_html(&bookmark.title)
            ));
        }
        html.push_str("</DL><p>\n");
        html
    }

    pub(super) fn bookmarks_page(&self) -> String {
        let profile = self.active_profile();
        let mut html = page_start("Favoritos", &profile.name);
        html.push_str(&format!(
            "<h1>Favoritos de {}</h1><p>{} páginas salvas. Ctrl+D salva a página atual.</p><div class=\"list\">",
            escape_html(&profile.name),
            profile.bookmarks.len()
        ));
        for bookmark in &profile.bookmarks {
            html.push_str(&format!(
                "<a href=\"{}\"><strong>{}</strong><small>{}</small></a>",
                escape_html(&bookmark.url),
                escape_html(&bookmark.title),
                escape_html(&bookmark.url)
            ));
        }
        if profile.bookmarks.is_empty() {
            html.push_str("<p>Você ainda não salvou nenhum favorito.</p>");
        }
        html.push_str("</div></main></body></html>");
        html
    }

    pub(super) fn profiles_page(&self) -> String {
        let mut html = page_start("Perfis locais", &self.active_profile().name);
        html.push_str("<h1>Perfis locais</h1><p>Os favoritos e dados dos sites ficam separados por perfil neste computador. Ctrl+Shift+N cria um perfil; Ctrl+Shift+P alterna para o próximo. Backup: use --backup-data.</p><div class=\"list\">");
        for profile in &self.profiles {
            let active = if profile.id == self.active_profile {
                " (ativo)"
            } else {
                ""
            };
            html.push_str(&format!(
                "<div><strong>{}{}</strong><small>{} favoritos</small></div>",
                escape_html(&profile.name),
                active,
                profile.bookmarks.len()
            ));
        }
        html.push_str("</div></main></body></html>");
        html
    }
}

fn page_start(title: &str, profile: &str) -> String {
    format!(
        "<!doctype html><html lang=\"pt-BR\"><meta charset=\"utf-8\"><title>{}</title><style>body{{margin:0;background:#edf2f7;color:#172541;font:15px system-ui}}main{{max-width:760px;margin:6vh auto;padding:32px}}h1{{font-size:32px}}p{{color:#607087}}.list{{display:grid;gap:10px;margin-top:24px}}.list a,.list div{{display:block;padding:16px 19px;border:1px solid #dce5ef;border-radius:12px;background:white;color:#172541;text-decoration:none}}small{{display:block;margin-top:4px;color:#718199;overflow-wrap:anywhere}}</style><body><main><small>Servo Rust Browser · {}</small>",
        escape_html(title),
        escape_html(profile)
    )
}

fn find_tag_end(html: &str, start: usize) -> Option<usize> {
    let mut quote = None;
    for (offset, ch) in html[start..].char_indices() {
        match (quote, ch) {
            (None, '\'' | '"') => quote = Some(ch),
            (Some(current), _) if ch == current => quote = None,
            (None, '>') => return Some(start + offset),
            _ => {}
        }
    }
    None
}

fn attribute_value(tag: &str, name: &str) -> Option<String> {
    let bytes = tag.as_bytes();
    let mut index = bytes.iter().position(|byte| *byte == b'<')? + 1;
    while index < bytes.len() && !bytes[index].is_ascii_whitespace() && bytes[index] != b'>' {
        index += 1;
    }
    while index < bytes.len() {
        while index < bytes.len() && bytes[index].is_ascii_whitespace() {
            index += 1;
        }
        if index == bytes.len() || bytes[index] == b'>' {
            break;
        }
        let start = index;
        while index < bytes.len()
            && !bytes[index].is_ascii_whitespace()
            && bytes[index] != b'='
            && bytes[index] != b'>'
        {
            index += 1;
        }
        if index == start {
            index += 1;
            continue;
        }
        let attribute = &tag[start..index];
        while index < bytes.len() && bytes[index].is_ascii_whitespace() {
            index += 1;
        }
        if index == bytes.len() || bytes[index] != b'=' {
            continue;
        }
        index += 1;
        while index < bytes.len() && bytes[index].is_ascii_whitespace() {
            index += 1;
        }
        if index == bytes.len() {
            break;
        }
        let value = if bytes[index] == b'"' || bytes[index] == b'\'' {
            let quote = bytes[index];
            index += 1;
            let value_start = index;
            while index < bytes.len() && bytes[index] != quote {
                index += 1;
            }
            if index == bytes.len() {
                break;
            }
            let value = &tag[value_start..index];
            index += 1;
            value
        } else {
            let value_start = index;
            while index < bytes.len()
                && !bytes[index].is_ascii_whitespace()
                && bytes[index] != b'>'
            {
                index += 1;
            }
            &tag[value_start..index]
        };
        if attribute.eq_ignore_ascii_case(name) {
            return Some(value.to_owned());
        }
    }
    None
}

fn strip_tags(value: &str) -> String {
    let mut output = String::new();
    let mut inside = false;
    for ch in value.chars() {
        match ch {
            '<' => inside = true,
            '>' => inside = false,
            _ if !inside => output.push(ch),
            _ => {}
        }
    }
    output
}

fn escape_html(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('"', "&quot;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn decode_html_entities(value: &str) -> String {
    let mut output = String::new();
    let mut remaining = value;
    while let Some(start) = remaining.find('&') {
        output.push_str(&remaining[..start]);
        remaining = &remaining[start..];
        if let Some(end) = remaining.find(';') {
            let entity = &remaining[1..end];
            let decoded = match entity {
                "amp" => Some('&'),
                "quot" => Some('"'),
                "apos" => Some('\''),
                "lt" => Some('<'),
                "gt" => Some('>'),
                _ if entity.starts_with("#x") => u32::from_str_radix(&entity[2..], 16)
                    .ok()
                    .and_then(char::from_u32),
                _ if entity.starts_with('#') => {
                    entity[1..].parse::<u32>().ok().and_then(char::from_u32)
                }
                _ => None,
            };
            if let Some(ch) = decoded {
                output.push(ch);
                remaining = &remaining[end + 1..];
                continue;
            }
        }
        output.push('&');
        remaining = &remaining[1..];
    }
    output.push_str(remaining);
    output
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profiles_keep_bookmarks_separate() {
        let mut data = BrowserData::default();
        data.add_bookmark("https://example.com/", "Exemplo")
            .unwrap();
        let second = data.create_profile("Vinicius").unwrap();
        assert!(data.active_profile().bookmarks.is_empty());
        data.add_bookmark("https://servo.org/", "Servo").unwrap();
        data.switch_profile("default").unwrap();
        assert_eq!(data.active_profile().bookmarks.len(), 1);
        data.switch_profile(&second).unwrap();
        assert_eq!(data.active_profile().bookmarks[0].url, "https://servo.org/");
    }

    #[test]
    fn import_export_chrome_html_round_trip() {
        let mut data = BrowserData::default();
        let input = "<DT><A HREF=\"https://example.com/?a=1&amp;b=2\">A &amp; B</A>";
        assert_eq!(data.import_html(input), 1);
        assert_eq!(data.import_html(input), 0);
        let exported = data.export_html();
        assert!(exported.contains("https://example.com/?a=1&amp;b=2"));
        let mut restored = BrowserData::default();
        assert_eq!(restored.import_html(&exported), 1);
        assert_eq!(restored.active_profile().bookmarks[0].title, "A & B");
    }

    #[test]
    fn invalid_urls_are_not_imported() {
        let mut data = BrowserData::default();
        assert_eq!(
            data.import_html("<A HREF=\"javascript:alert(1)\">bad</A>"),
            0
        );
    }

    #[test]
    fn save_and_load_profiles() {
        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "servo-browser-data-test-{}-{}.json",
            std::process::id(),
            unique
        ));
        let mut data = BrowserData::default();
        data.add_bookmark("https://example.com/", "Example")
            .unwrap();
        data.save(&path).unwrap();
        assert_eq!(BrowserData::load(&path).unwrap(), data);
        data.add_bookmark("https://servo.org/", "Servo").unwrap();
        data.save(&path).unwrap();
        fs::write(&path, b"corrupt").unwrap();
        assert_eq!(
            BrowserData::load(&path)
                .unwrap()
                .active_profile()
                .bookmarks
                .len(),
            1
        );
        fs::remove_file(&path).unwrap();
        fs::remove_file(path.with_extension("bak")).unwrap();
    }

    #[test]
    fn rejects_profile_ids_that_escape_or_share_storage() {
        for id in ["../outside", r"C:\outside", "profile-01"] {
            let backup = serde_json::json!({
                "version": 1,
                "active_profile": id,
                "profiles": [{"id": id, "name": "Teste", "bookmarks": []}]
            });
            assert!(BrowserData::parse(backup.to_string().as_bytes()).is_err());
        }
        let duplicate = serde_json::json!({
            "version": 1,
            "active_profile": "default",
            "profiles": [
                {"id": "default", "name": "Primeiro", "bookmarks": []},
                {"id": "default", "name": "Segundo", "bookmarks": []}
            ]
        });
        assert!(BrowserData::parse(duplicate.to_string().as_bytes()).is_err());
    }

    #[test]
    fn rejects_non_web_bookmarks_in_restored_json() {
        for url in [
            "javascript:alert(1)",
            "file:///private.txt",
            "https://example.com/\n",
        ] {
            let backup = serde_json::json!({
                "version": 1,
                "active_profile": "default",
                "profiles": [{
                    "id": "default",
                    "name": "Padrão",
                    "bookmarks": [{"url": url, "title": "Atalho"}]
                }]
            });
            assert!(BrowserData::parse(backup.to_string().as_bytes()).is_err());
        }
    }

    #[test]
    fn imports_the_href_attribute_not_data_href_or_quoted_text() {
        let mut data = BrowserData::default();
        let html = r#"<A DATA-HREF="https://evil.example/" TITLE="href=https://other.example/" HREF = "https://safe.example/">Seguro</A>"#;
        assert_eq!(data.import_html(html), 1);
        assert_eq!(data.active_profile().bookmarks[0].url, "https://safe.example/");
    }

    #[test]
    fn restoring_a_named_file_does_not_fall_back_to_its_sidecar() {
        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "servo-browser-restore-test-{}-{}.json",
            std::process::id(),
            unique
        ));
        fs::write(&path, b"invalid").unwrap();
        fs::write(
            path.with_extension("bak"),
            serde_json::to_vec(&BrowserData::default()).unwrap(),
        )
        .unwrap();
        assert!(BrowserData::load_backup_exact(&path).is_err());
        fs::remove_file(&path).unwrap();
        fs::remove_file(path.with_extension("bak")).unwrap();
    }

    #[test]
    fn removes_direction_controls_from_restored_bookmark_titles() {
        let backup = serde_json::json!({
            "version": 1,
            "active_profile": "default",
            "profiles": [{
                "id": "default",
                "name": "Padrão",
                "bookmarks": [{"url": "https://example.com/", "title": "Banco\u{202e} falso"}]
            }]
        });
        let data = BrowserData::parse(backup.to_string().as_bytes()).unwrap();
        assert_eq!(data.active_profile().bookmarks[0].title, "Banco falso");
    }

    #[test]
    fn exhausted_profile_ids_return_an_error() {
        let backup = serde_json::json!({
            "version": 1,
            "active_profile": "default",
            "profiles": [
                {"id": "default", "name": "Padrão", "bookmarks": []},
                {"id": "profile-18446744073709551615", "name": "Último", "bookmarks": []}
            ]
        });
        let mut data = BrowserData::parse(backup.to_string().as_bytes()).unwrap();
        assert!(data.create_profile("Novo").is_err());
    }

}
