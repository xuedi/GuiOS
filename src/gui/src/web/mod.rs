//! Web pages. Another program draws them, so that a page that crashes, hangs or is evil
//! cannot do that to GuiOS. This is the interface to it.

#[allow(dead_code)] // Each side only reads what the other one writes.
pub mod protocol;

use protocol::{News, Order};

/// Which page, and which of its pictures.
pub type PictureId = (u32, u32);

pub trait Web {
    /// Starts the browser program with an empty page, or tells why that is not possible.
    fn open(&self) -> Result<Box<dyn Page>, String>;
}

/// Dropping it ends the program.
pub trait Page {
    /// Different for every page there ever was.
    fn number(&self) -> u32;
    /// Never waits for the page to do it.
    fn order(&mut self, order: Order);
    /// The next one, if there is any. Fails if the program has ended.
    fn news(&mut self) -> Result<Option<News>, String>;
}

/// What the text in an address field means: an address, or something to search for.
pub fn address(text: &str) -> Option<String> {
    let text = text.trim();
    if text.is_empty() {
        return None;
    }
    if text.contains("://") || text.starts_with("about:") || text.starts_with("data:") {
        return Some(text.into());
    }
    let host = text.split(['/', ':', '?', '#']).next().unwrap_or_default();
    // Machines nearby usually have no certificate.
    let is_near = host == "localhost" || host.split('.').all(|part| part.parse::<u8>().is_ok());
    if is_near && !text.contains(' ') && host.len() > 3 {
        return Some(format!("http://{text}"));
    }
    if host.trim_matches('.').contains('.') && !text.contains(' ') {
        return Some(format!("https://{text}"));
    }
    let mut query = String::new();
    for byte in text.bytes() {
        match byte {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'.' | b'_' => {
                query.push(byte.into());
            }
            b' ' => query.push('+'),
            _ => query.push_str(&format!("%{byte:02X}")),
        }
    }
    Some(format!("https://html.duckduckgo.com/html/?q={query}"))
}

#[cfg(test)]
pub mod tests;
