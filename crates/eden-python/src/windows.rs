//! The scripts' own windows: the input they get and what they draw.
//!
//! `imgui/host.cpp` writes the drawing; [`Drawing::parse`] reads it.

use std::fmt::Write as _;

use crate::Error;
use crate::json::{number, string};

/// One input, positions in the window's pixels.
#[derive(Clone, Debug, PartialEq)]
pub enum Input {
    /// The pointer is here.
    Pointer([f32; 2]),
    /// The pointer left the window.
    PointerGone,
    /// A mouse button (0 left, 1 right, 2 middle) went down or up.
    Button(u8, bool),
    /// The wheel, in steps.
    Wheel([f32; 2]),
    /// Ctrl, Shift and Alt are now down or up.
    Held([bool; 3]),
    /// A key went down or up; `egui`'s name for it.
    Key(String, bool),
    /// Typed text.
    Text(String),
    /// The window got or lost the focus.
    Focus(bool),
}

/// The window and the input since the last frame.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Screen {
    /// Its size in pixels.
    pub size: [f32; 2],
    /// Seconds since the last frame.
    pub seconds: f32,
    /// The input, in order.
    pub input: Vec<Input>,
}

impl Input {
    fn json(&self) -> String {
        match self {
            Self::Pointer([x, y]) => format!("[\"pointer\",{},{}]", number(*x), number(*y)),
            Self::PointerGone => "[\"gone\"]".to_owned(),
            Self::Button(button, down) => format!("[\"button\",{button},{down}]"),
            Self::Wheel([x, y]) => format!("[\"wheel\",{},{}]", number(*x), number(*y)),
            Self::Held([ctrl, shift, alt]) => format!("[\"held\",{ctrl},{shift},{alt}]"),
            Self::Key(key, down) => format!("[\"key\",{},{down}]", string(key)),
            Self::Text(text) => format!("[\"text\",{}]", string(text)),
            Self::Focus(focused) => format!("[\"focus\",{focused}]"),
        }
    }
}

impl Screen {
    pub(crate) fn json(&self) -> String {
        let [width, height] = self.size.map(number);
        let mut out = format!(
            "{{\"size\":[{width},{height}],\"seconds\":{},\"input\":[",
            number(self.seconds)
        );
        for (at, input) in self.input.iter().enumerate() {
            let comma = if at == 0 { "" } else { "," };
            let _infallible = write!(out, "{comma}{}", input.json());
        }
        out.push_str("]}");
        out
    }
}

/// A texture's new pixels.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Texture {
    /// Its id, never used again for another one.
    pub id: u32,
    /// The whole texture's size; `[0, 0]`: it is gone.
    pub size: [u32; 2],
    /// Where the pixels go.
    pub at: [u32; 2],
    /// How many there are.
    pub part: [u32; 2],
    /// RGBA, the colour not multiplied by the alpha.
    pub pixels: Vec<u8>,
}

/// A corner of a triangle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vertex {
    /// In pixels.
    pub at: [f32; 2],
    /// In the texture, 0 to 1.
    pub uv: [f32; 2],
    /// RGBA, the colour not multiplied by the alpha.
    pub colour: [u8; 4],
}

/// Triangles of one texture.
#[derive(Clone, Debug, PartialEq)]
pub struct Mesh {
    /// Nothing shows outside: left, top, right, bottom.
    pub clip: [f32; 4],
    /// The texture's id, 0 for one that did not load.
    pub texture: u32,
    /// The corners.
    pub vertices: Vec<Vertex>,
    /// Three a triangle, each below the number of corners.
    pub indices: Vec<u32>,
}

/// What the scripts' windows show in one frame.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Drawing {
    /// The mouse is theirs, not the game's.
    pub takes_mouse: bool,
    /// So are the keys: text is being typed.
    pub takes_keys: bool,
    /// The windows' places in pixels: left, top, right, bottom.
    pub areas: Vec<[f32; 4]>,
    /// Textures that changed.
    pub textures: Vec<Texture>,
    /// Back to front.
    pub meshes: Vec<Mesh>,
}

/// Reads the bytes in order.
struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn bytes(&mut self, count: usize) -> Option<&'a [u8]> {
        let (taken, rest) = self.0.split_at_checked(count)?;
        self.0 = rest;
        Some(taken)
    }

    fn word(&mut self) -> Option<[u8; 4]> {
        self.bytes(4)?.try_into().ok()
    }

    fn count(&mut self) -> Option<u32> {
        self.word().map(u32::from_le_bytes)
    }

    fn pair(&mut self) -> Option<[u32; 2]> {
        Some([self.count()?, self.count()?])
    }

    fn number(&mut self) -> Option<f32> {
        self.word().map(f32::from_le_bytes)
    }

    fn point(&mut self) -> Option<[f32; 2]> {
        Some([self.number()?, self.number()?])
    }

    fn texture(&mut self) -> Option<Texture> {
        let (id, size, at, part) = (self.count()?, self.pair()?, self.pair()?, self.pair()?);
        let inside = at
            .iter()
            .zip(part)
            .zip(size)
            .all(|((&at, part), size)| at.checked_add(part).is_some_and(|end| end <= size));
        let [width, height] = part.map(|side| usize::try_from(side).ok());
        let length = width?.checked_mul(height?)?.checked_mul(4)?;
        let pixels = self.bytes(length)?.to_vec();
        inside.then_some(Texture {
            id,
            size,
            at,
            part,
            pixels,
        })
    }

    fn area(&mut self) -> Option<[f32; 4]> {
        let [left, top] = self.point()?;
        let [right, bottom] = self.point()?;
        Some([left, top, right, bottom])
    }

    fn mesh(&mut self) -> Option<Mesh> {
        let clip = self.area()?;
        let texture = self.count()?;
        let [corners, indices] = self.pair()?;
        // One read each: a made-up count ends at the end of the bytes.
        let vertices = (0..corners)
            .map(|_| {
                Some(Vertex {
                    at: self.point()?,
                    uv: self.point()?,
                    colour: self.word()?,
                })
            })
            .collect::<Option<Vec<_>>>()?;
        let indices = (0..indices)
            .map(|_| self.count().filter(|&index| index < corners))
            .collect::<Option<Vec<_>>>()?;
        Some(Mesh {
            clip,
            texture,
            vertices,
            indices,
        })
    }

    fn drawing(&mut self) -> Option<Drawing> {
        let takes = self.count()?;
        let areas = self.count()?;
        let areas = (0..areas).map(|_| self.area()).collect::<Option<_>>()?;
        let textures = self.count()?;
        let textures = (0..textures)
            .map(|_| self.texture())
            .collect::<Option<_>>()?;
        let meshes = self.count()?;
        let meshes = (0..meshes).map(|_| self.mesh()).collect::<Option<_>>()?;
        self.0.is_empty().then_some(Drawing {
            takes_mouse: takes & 1 != 0,
            takes_keys: takes & 2 != 0,
            areas,
            textures,
            meshes,
        })
    }
}

impl Drawing {
    /// Reads `host.cpp`'s `Render`; nothing is an empty drawing.
    #[cfg_attr(not(windows), allow(dead_code, reason = "scripts run on Windows only"))]
    pub(crate) fn parse(bytes: &[u8]) -> Result<Self, Error> {
        if bytes.is_empty() {
            return Ok(Self::default());
        }
        Reader(bytes)
            .drawing()
            .ok_or_else(|| Error::Adapter("the drawing is not readable".to_owned()))
    }
}

#[cfg(test)]
mod tests {
    use super::{Drawing, Input, Screen};

    fn words(words: &[u32]) -> Vec<u8> {
        words.iter().flat_map(|w| w.to_le_bytes()).collect()
    }

    #[test]
    fn input_as_the_adapter_reads_it() {
        let screen = Screen {
            size: [800.0, 600.0],
            seconds: 0.5,
            input: vec![
                Input::Pointer([1.0, 2.5]),
                Input::Button(0, true),
                Input::Held([true, false, false]),
                Input::Key("A".to_owned(), false),
                Input::Text("\"".to_owned()),
            ],
        };
        assert_eq!(
            screen.json(),
            "{\"size\":[800,600],\"seconds\":0.5,\"input\":\
             [[\"pointer\",1,2.5],[\"button\",0,true],[\"held\",true,false,false],\
              [\"key\",\"A\",false],[\"text\",\"\\\"\"]]}"
        );
    }

    #[test]
    fn a_drawing_with_a_texture_and_a_triangle() {
        let one = 1.0_f32.to_bits();
        let mut bytes = words(&[3, 1, 0, 0, one, one, 1, 7, 2, 2, 1, 1, 1, 1, 0xff00_00ff, 1]);
        bytes.extend(words(&[0, 0, one, one, 7, 1, 3]));
        bytes.extend(words(&[one, one, 0, 0, 0x0102_0304, 0, 0, 0]));
        let drawing = Drawing::parse(&bytes).expect("whole");
        assert!(drawing.takes_mouse && drawing.takes_keys);
        assert_eq!(drawing.areas, [[0.0, 0.0, 1.0, 1.0]]);
        assert_eq!(drawing.textures[0].pixels, [255, 0, 0, 255]);
        assert_eq!(drawing.meshes[0].vertices[0].colour, [4, 3, 2, 1]);
        assert_eq!(drawing.meshes[0].indices, [0, 0, 0]);
        assert!(Drawing::parse(&bytes[..bytes.len() - 1]).is_err());
    }

    #[test]
    fn a_corner_or_pixel_outside_is_refused() {
        // Index 1 of one corner.
        let mut bytes = words(&[0, 0, 0, 1, 0, 0, 0, 0, 0, 1, 1]);
        bytes.extend(words(&[0; 5]));
        bytes.extend(words(&[1]));
        assert!(Drawing::parse(&bytes).is_err());
        // A pixel at 2 of a texture 2 wide.
        assert!(Drawing::parse(&words(&[0, 0, 1, 1, 2, 2, 2, 0, 1, 1, 0, 0])).is_err());
        assert_eq!(Drawing::parse(&[]).expect("none"), Drawing::default());
    }
}
