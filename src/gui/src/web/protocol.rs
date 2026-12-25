//! What GuiOS and the browser program tell each other. Every message is one line of text:
//! a word, and what belongs to it. The browser program in `src/browser/` uses this file too.

/// From GuiOS to the browser. Positions are in screen pixels, from the top left corner of
/// the page.
#[derive(Clone, Debug, PartialEq)]
pub enum Order {
    /// Width, height and scale of the page. Has to come first.
    Size(u32, u32, f32),
    Load(String),
    Back,
    Forward,
    Reload,
    Move(i32, i32),
    Press(i32, i32),
    Release(i32, i32),
    /// The mouse is somewhere else now.
    Leave,
    /// Steps of the mouse wheel at this position; up is positive.
    Scroll(i32, i32, f32),
    /// A letter, or the name of a key as in web pages, such as "Enter".
    Key(String),
    /// Whether anybody can see the page.
    Visible(bool),
    /// The picture with this number is not shown any more, so it can be drawn on again.
    Free(u32),
}

/// From the browser to GuiOS.
#[derive(Clone, Debug, PartialEq)]
pub enum News {
    Address(String),
    Title(String),
    /// Whether the page is still loading.
    Loading(bool),
    /// Whether it is possible to go back and forward.
    History(bool, bool),
    /// Where the link under the mouse leads, or nothing.
    Link(String),
    /// There is a new picture to draw on. Comes together with the memory it is in.
    Picture(Picture),
    /// This picture shows the page now.
    Frame(u32),
    /// This picture is not needed any more.
    Gone(u32),
}

/// A picture in the memory of the graphics card, and how it is stored there. The first row
/// is the lowest one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Picture {
    pub number: u32,
    pub width: u32,
    pub height: u32,
    /// Bytes from one row to the next.
    pub stride: u32,
    pub offset: u32,
    /// The order of the pixels, one of the numbers that Linux has for this.
    pub modifier: u64,
}

impl Order {
    pub fn to_text(&self) -> String {
        match self {
            Self::Size(width, height, scale) => format!("size {width} {height} {scale}"),
            Self::Load(address) => format!("load {address}"),
            Self::Back => "back".into(),
            Self::Forward => "forward".into(),
            Self::Reload => "reload".into(),
            Self::Move(x, y) => format!("move {x} {y}"),
            Self::Press(x, y) => format!("press {x} {y}"),
            Self::Release(x, y) => format!("release {x} {y}"),
            Self::Leave => "leave".into(),
            Self::Scroll(x, y, steps) => format!("scroll {x} {y} {steps}"),
            Self::Key(key) => format!("key {key}"),
            Self::Visible(yes) => format!("visible {yes}"),
            Self::Free(number) => format!("free {number}"),
        }
    }

    /// Returns nothing if it does not make sense.
    pub fn parse(text: &str) -> Option<Self> {
        let (word, rest) = text.split_once(' ').unwrap_or((text, ""));
        let mut numbers = rest.split(' ');
        Some(match word {
            "size" => Self::Size(next(&mut numbers)?, next(&mut numbers)?, next(&mut numbers)?),
            "load" => Self::Load(rest.into()),
            "back" => Self::Back,
            "forward" => Self::Forward,
            "reload" => Self::Reload,
            "move" => Self::Move(next(&mut numbers)?, next(&mut numbers)?),
            "press" => Self::Press(next(&mut numbers)?, next(&mut numbers)?),
            "release" => Self::Release(next(&mut numbers)?, next(&mut numbers)?),
            "leave" => Self::Leave,
            "scroll" => Self::Scroll(next(&mut numbers)?, next(&mut numbers)?, next(&mut numbers)?),
            "key" => Self::Key(rest.into()),
            "visible" => Self::Visible(next(&mut numbers)?),
            "free" => Self::Free(next(&mut numbers)?),
            _ => return None,
        })
    }
}

impl News {
    pub fn to_text(&self) -> String {
        match self {
            Self::Address(address) => format!("address {address}"),
            Self::Title(title) => format!("title {title}"),
            Self::Loading(yes) => format!("loading {yes}"),
            Self::History(back, forward) => format!("history {back} {forward}"),
            Self::Link(address) => format!("link {address}"),
            Self::Picture(picture) => {
                let Picture { number, width, height, stride, offset, modifier } = picture;
                format!("picture {number} {width} {height} {stride} {offset} {modifier}")
            }
            Self::Frame(number) => format!("frame {number}"),
            Self::Gone(number) => format!("gone {number}"),
        }
    }

    /// Returns nothing if it does not make sense.
    pub fn parse(text: &str) -> Option<Self> {
        let (word, rest) = text.split_once(' ').unwrap_or((text, ""));
        let mut numbers = rest.split(' ');
        Some(match word {
            "address" => Self::Address(rest.into()),
            "title" => Self::Title(rest.into()),
            "loading" => Self::Loading(next(&mut numbers)?),
            "history" => Self::History(next(&mut numbers)?, next(&mut numbers)?),
            "link" => Self::Link(rest.into()),
            "picture" => Self::Picture(Picture {
                number: next(&mut numbers)?,
                width: next(&mut numbers)?,
                height: next(&mut numbers)?,
                stride: next(&mut numbers)?,
                offset: next(&mut numbers)?,
                modifier: next(&mut numbers)?,
            }),
            "frame" => Self::Frame(next(&mut numbers)?),
            "gone" => Self::Gone(next(&mut numbers)?),
            _ => return None,
        })
    }
}

fn next<'a, T: std::str::FromStr>(parts: &mut impl Iterator<Item = &'a str>) -> Option<T> {
    parts.next()?.parse().ok()
}
