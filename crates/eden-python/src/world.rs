//! What a script asks the map at once, in the middle of its frame.
//!
//! The built half (`native/shim/game.h`, `eden::World`) calls these through a
//! table of functions. They answer only on Eden's thread and only while
//! [`during`] runs: from anywhere else there is no answer.

use std::cell::{Cell, RefCell};
use std::ffi::c_char;

/// The map and what is on it, as Eden knows it.
pub trait World {
    /// How many planes the map has, the ground being the first.
    fn planes(&self) -> u32;
    /// The height at a point of a plane; `None` where there is none.
    fn ground(&self, at: [f32; 2], plane: u32) -> Option<f32>;
    /// Where a ray first meets the map.
    fn ray(&self, from: [f32; 3], direction: [f32; 3]) -> Option<[f32; 3]>;
    /// A plane's cells: top left x, top right x, top y, bottom left x, bottom
    /// right x, bottom y.
    fn cells(&self, plane: u32) -> Vec<[f32; 6]>;
    /// The answer to a question of `adapter/eden_state.py`'s `ask`, as JSON.
    fn ask(&self, question: &str) -> Option<String>;
    /// The same for an answer that is no text: a file of the game.
    fn bytes(&self, question: &str) -> Option<Vec<u8>>;
}

thread_local! {
    /// The world of the frame that runs.
    static NOW: Cell<Option<*const dyn World>> = const { Cell::new(None) };
    /// The last answer, until it is fetched.
    static ANSWER: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

/// Takes the world away when the frame ends, however it ends.
struct Ends;

impl Drop for Ends {
    fn drop(&mut self) {
        NOW.set(None);
    }
}

/// Runs `frame` with `world` there to be asked.
pub(crate) fn during<R>(world: &dyn World, frame: impl FnOnce() -> R) -> R {
    // SAFETY: only the lifetime changes. `Ends` takes the pointer away before
    // this function returns or unwinds, while `world` is still borrowed.
    let kept = unsafe { std::mem::transmute::<&dyn World, &'static dyn World>(world) };
    NOW.set(Some(kept));
    let _ends = Ends;
    frame()
}

/// `question` of the frame's world.
fn asked<R>(question: impl FnOnce(&dyn World) -> Option<R>) -> Option<R> {
    let world = NOW.get()?;
    // SAFETY: `during` keeps it only while the world is borrowed.
    question(unsafe { &*world })
}

/// `eden::World`.
#[repr(C)]
struct Table {
    planes: extern "C" fn() -> u32,
    ground: unsafe extern "C" fn(f32, f32, u32, *mut f32) -> i32,
    ray: unsafe extern "C" fn(*const [f32; 3], *const [f32; 3], *mut [f32; 3]) -> i32,
    cells: unsafe extern "C" fn(u32, *mut [f32; 6], u32) -> u32,
    ask: unsafe extern "C" fn(*const c_char, u32) -> u32,
    bytes: unsafe extern "C" fn(*const c_char, u32) -> u32,
    answer: unsafe extern "C" fn(*mut c_char, u32),
}

static TABLE: Table = Table {
    planes,
    ground,
    ray,
    cells,
    ask,
    bytes,
    answer,
};

/// The table's address, for the built half.
pub(crate) fn table() -> usize {
    (&raw const TABLE).addr()
}

extern "C" fn planes() -> u32 {
    asked(|world| Some(world.planes())).unwrap_or_default()
}

/// Puts `value` at `out`; whether there was one.
///
/// # Safety
///
/// `out` is where a `T` may be written.
unsafe fn put<T>(value: Option<T>, out: *mut T) -> i32 {
    match value {
        Some(value) => {
            // SAFETY: the caller's.
            unsafe { out.write_unaligned(value) };
            1
        }
        None => 0,
    }
}

unsafe extern "C" fn ground(x: f32, y: f32, plane: u32, z: *mut f32) -> i32 {
    let found = asked(|world| world.ground([x, y], plane));
    // SAFETY: `game.cpp` gives the address of a float.
    unsafe { put(found, z) }
}

unsafe extern "C" fn ray(
    from: *const [f32; 3],
    direction: *const [f32; 3],
    hit: *mut [f32; 3],
) -> i32 {
    // SAFETY: `game.cpp` gives three floats each.
    let (from, direction) = unsafe { (from.read_unaligned(), direction.read_unaligned()) };
    let found = asked(|world| world.ray(from, direction));
    // SAFETY: as above.
    unsafe { put(found, hit) }
}

/// The plane's cells into `out`, at most `room`; how many there are.
unsafe extern "C" fn cells(plane: u32, out: *mut [f32; 6], room: u32) -> u32 {
    let cells = asked(|world| Some(world.cells(plane))).unwrap_or_default();
    let count = u32::try_from(cells.len()).unwrap_or(u32::MAX);
    let written = cells.len().min(usize::try_from(room).unwrap_or(0));
    if written > 0 {
        // SAFETY: `game.cpp` has room for `room` cells at `out`.
        unsafe { std::ptr::copy_nonoverlapping(cells.as_ptr(), out, written) };
    }
    count
}

/// Asks; the answer's length, 0 for none. [`answer`] fetches it.
unsafe extern "C" fn ask(question: *const c_char, length: u32) -> u32 {
    // SAFETY: the caller's.
    unsafe {
        keep(question, length, |world, question| {
            world.ask(question).map(String::into_bytes)
        })
    }
}

/// [`ask`] for [`World::bytes`].
unsafe extern "C" fn bytes(question: *const c_char, length: u32) -> u32 {
    // SAFETY: the caller's.
    unsafe { keep(question, length, |world, question| world.bytes(question)) }
}

/// Keeps `reply`'s answer to a question of `length` letters; its length.
///
/// # Safety
///
/// `question` is a text of that length.
unsafe fn keep(
    question: *const c_char,
    length: u32,
    reply: impl FnOnce(&dyn World, &str) -> Option<Vec<u8>>,
) -> u32 {
    let length = usize::try_from(length).unwrap_or(0);
    // SAFETY: `host.cpp` gives a text of that length.
    let question = unsafe { std::slice::from_raw_parts(question.cast::<u8>(), length) };
    let text = std::str::from_utf8(question)
        .ok()
        .and_then(|question| asked(|world| reply(world, question)))
        .unwrap_or_default();
    let length = u32::try_from(text.len()).unwrap_or(0);
    ANSWER.set(text);
    length
}

/// The last answer into `out`, which has room for its length.
unsafe extern "C" fn answer(out: *mut c_char, room: u32) {
    let text = ANSWER.take();
    let length = text.len().min(usize::try_from(room).unwrap_or(0));
    // SAFETY: `host.cpp` made that much room.
    unsafe { std::ptr::copy_nonoverlapping(text.as_ptr(), out.cast::<u8>(), length) };
}

#[cfg(test)]
mod tests {
    use super::{World, answer, ask, bytes, during, ground, planes};

    struct Flat;

    impl World for Flat {
        fn planes(&self) -> u32 {
            2
        }
        fn ground(&self, at: [f32; 2], plane: u32) -> Option<f32> {
            (plane == 0).then_some(at[0])
        }
        fn ray(&self, _: [f32; 3], _: [f32; 3]) -> Option<[f32; 3]> {
            None
        }
        fn cells(&self, _: u32) -> Vec<[f32; 6]> {
            Vec::new()
        }
        fn ask(&self, question: &str) -> Option<String> {
            (question == "party").then(|| "{}".to_owned())
        }
        fn bytes(&self, question: &str) -> Option<Vec<u8>> {
            (question == "file").then(|| vec![0, 1, 2])
        }
    }

    #[test]
    fn it_answers_only_while_the_frame_runs() {
        assert_eq!(planes(), 0);
        let mut z = 0.0;
        during(&Flat, || {
            assert_eq!(planes(), 2);
            // SAFETY: `z` is a float, and the text is five letters long.
            unsafe {
                assert_eq!(ground(3.0, 0.0, 0, &raw mut z), 1);
                assert_eq!(ground(9.0, 0.0, 1, &raw mut z), 0);
                assert_eq!(ask(c"party".as_ptr(), 5), 2);
                let mut file = [9_u8; 3];
                assert_eq!(bytes(c"file".as_ptr(), 4), 3);
                answer(file.as_mut_ptr().cast(), 3);
                assert_eq!(file, [0, 1, 2]);
            }
        });
        assert!((z - 3.0).abs() < f32::EPSILON);
        assert_eq!(planes(), 0);
    }
}
