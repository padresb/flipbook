mod engine;
mod library;
mod view;
mod help;

pub const SUBTITLE: &str = "Animate frame by frame";
pub const GUIDE: &[(&str, &str)] = &[
    ("Make a bouncing ball",
     "Tap New flipbook and draw a ball. Tap + Frame, then draw the ball a little higher. Add a third frame moving down. Tap the center of the ring to play."),
    ("Trace the motion",
     "A faint copy of the last frame helps you line up your next drawing. Drag Trace left or right to change its strength. It disappears during playback."),
    ("Find a frame",
     "Tap a thumbnail or slide around the ring. Flick the ring to coast and tap to stop."),
    ("Edit a drawing",
     "Tap the brush size to change it. Copy duplicates a frame. Undo reverses strokes and frame edits."),
    ("Set the pace",
     "Use + and − beside fps to adjust frames per second. Higher numbers make the loop faster."),
    ("Keep your work",
     "Edits save automatically. Tap Gallery to open another book."),
];

use std::{io, path::{Path, PathBuf}, sync::mpsc::RecvTimeoutError, time::{Duration, Instant}};
use violet::{device::{FOCUS_LOST, LIFECYCLE, QUIT, TOUCH_DOWN, TOUCH_MOVE, TOUCH_UP}, faceplate as fp, Screen};
use engine::{Book, Scrubber};
use library::{Cover, PAGE};

const ROOT: &str = "/data/flipbook";
const RADII: [usize; 4] = [0, 1, 3, 5];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Action {
    New, Open(u16), Manage, Page(i32), Back, Edge, Undo, Paper, Pen, Erase, Width, Trace,
    Frame(usize), Wheel, Play, Insert, Copy, Delete, Fps(i8),
}

struct App {
    dir: PathBuf,
    ids: Vec<u16>,
    covers: Vec<Cover>,
    page: usize,
    manage: bool,
    armed: Option<u16>,
    id: Option<u16>,
    book: Book,
    erasing: bool,
    width: usize,
    down: Option<Action>,
    start: (i32, i32),
    last: Option<(usize, usize)>,
    original_trace: u8,
    edge: i32,
    wheel: Scrubber,
    playing: Option<(usize, u64)>,
    unsaved: bool,
    message: &'static str,
}

impl App {
    fn new(dir: &Path) -> Self {
        let mut app = Self {
            dir: dir.to_owned(), ids: Vec::new(), covers: Vec::new(), page: 0,
            manage: false, armed: None, id: None, book: Book::new(), erasing: false, width: 1,
            down: None, start: (0, 0), last: None, original_trace: 0, edge: 0,
            wheel: Scrubber::default(), playing: None, unsaved: false, message: "",
        };
        app.refresh();
        app
    }

    fn refresh(&mut self) {
        match library::list(&self.dir) {
            Ok(ids) => {
                self.ids = ids;
                self.page = self.page.min(self.ids.len().saturating_sub(1) / PAGE);
                self.covers = self.ids.iter().skip(self.page * PAGE).take(PAGE)
                    .map(|&id| library::cover(&self.dir, id)).collect();
                if self.ids.is_empty() { self.manage = false; }
            }
            Err(_) => self.message = "Can’t read the gallery.",
        }
    }

    fn save(&mut self) -> bool {
        let Some(id) = self.id else { return false };
        if self.unsaved && library::save(&self.dir, id, &self.book).is_err() {
            self.message = "Unsaved. Free space and try again.";
            return false;
        }
        self.unsaved = false;
        self.message = "";
        true
    }

    fn open(&mut self, id: u16, book: Book) {
        self.id = Some(id);
        self.book = book;
        self.manage = false;
        self.erasing = false;
        self.unsaved = false;
        self.message = "";
    }

    fn back(&mut self) {
        self.playing = None;
        self.wheel.stop();
        if self.save() {
            self.id = None;
            self.book = Book::new();
            self.refresh();
        }
    }

    fn activate(&mut self, action: Action, now: u64) {
        use Action::*;
        let armed = self.armed.take();
        if !self.unsaved { self.message = ""; }
        let changed = match action {
            New => {
                // Re-read before allocating a number so a stale page cannot overwrite a book.
                let Ok(ids) = library::list(&self.dir) else {
                    self.message = "Can’t read the gallery.";
                    return;
                };
                let Some(id) = ids.first().copied().unwrap_or(0).checked_add(1) else {
                    self.message = "Gallery full.";
                    return;
                };
                self.page = 0;
                self.open(id, Book::new());
                true
            }
            Open(id) if self.manage => {
                if armed != Some(id) {
                    self.armed = Some(id);
                } else if library::remove(&self.dir, id).is_ok() {
                    self.refresh();
                } else { self.message = "Couldn’t remove the book."; }
                false
            }
            Open(id) => {
                match library::load(&self.dir, id) {
                    Ok(book) => self.open(id, book),
                    Err(_) => self.message = "Couldn’t read this book. File kept.",
                }
                false
            }
            Manage => { self.manage = !self.manage; false }
            Page(delta) => {
                self.page = self.page.saturating_add_signed(delta as isize);
                self.refresh();
                false
            }
            Back => { self.back(); false }
            Pen | Erase => { self.erasing = action == Erase; false }
            Width => { self.width = (self.width + 1) % RADII.len(); false }
            Undo => self.book.undo(),
            Frame(i) => { self.book.select(i); false }
            Insert => self.book.insert(),
            Copy => self.book.duplicate(),
            Delete => self.book.delete(),
            Play => {
                self.playing = if self.playing.is_some() { None } else { Some((self.book.index(), now)) };
                false
            }
            Fps(delta) => {
                let fps = (self.book.fps as i16 + i16::from(delta)).clamp(4, 24) as u8;
                let changed = self.book.fps != fps;
                self.book.fps = fps;
                if self.playing.is_some() {
                    self.playing = Some((self.book.index(), now));
                }
                changed
            }
            Edge | Paper | Trace | Wheel => false,
        };
        if changed {
            self.unsaved = true;
            self.save();
        }
    }

    fn cancel(&mut self) {
        self.book.cancel_stroke();
        if self.down == Some(Action::Trace) { self.book.onion = self.original_trace; }
        self.down = None;
        self.last = None;
        self.edge = 0;
        self.wheel.stop();
    }

    fn press(&mut self, x: i32, y: i32, now: u64) {
        self.cancel();
        self.start = (x, y);
        self.down = view::hit(self, x, y);
        if self.playing.is_some() && !matches!(self.down, Some(Action::Play | Action::Fps(_))) {
            self.playing = None;
            if self.down == Some(Action::Paper) { self.down = None; }
        }
        match self.down {
            Some(Action::Paper) => {
                self.book.begin_stroke();
                self.draw(x, y);
            }
            Some(Action::Wheel) => self.wheel.start(view::angle(x, y), now),
            Some(Action::Trace) => self.original_trace = self.book.onion,
            _ => {}
        }
    }

    fn draw(&mut self, x: i32, y: i32) {
        let Some((u, v)) = view::cell(x, y) else {
            self.last = None; // never connect across an excursion off the paper
            return;
        };
        let radius = RADII[self.width];
        let ink = if self.erasing { 0 } else { 255 };
        if let Some((px, py)) = self.last {
            self.book.line(px, py, u, v, radius, ink);
        } else {
            self.book.paint(u, v, radius, ink);
        }
        self.last = Some((u, v));
    }

    fn advance(&mut self, steps: i32) -> bool {
        if steps == 0 || self.book.count() == 1 { return false; }
        #[cfg(not(test))]
        for _ in 0..steps.unsigned_abs() { violet::haptic("tick"); }
        self.book.step(steps)
    }

    fn drag(&mut self, x: i32, y: i32, now: u64) {
        match self.down {
            Some(Action::Paper) => self.draw(x, y),
            Some(Action::Trace) => {
                let delta = x - self.start.0;
                if delta.abs() >= 5 {
                    self.book.onion = (i32::from(self.original_trace) + delta).clamp(0, 255) as u8;
                }
            }
            Some(Action::Wheel) => {
                let steps = self.wheel.drag(view::angle(x, y), now);
                self.advance(steps);
            }
            Some(Action::Edge) => self.edge = (x - self.start.0).max(0),
            _ => {}
        }
    }

    fn release(&mut self, x: i32, y: i32, now: u64) {
        let Some(key) = self.down else { return };
        if !matches!(key, Action::Wheel) { self.drag(x, y, now); }
        self.down = None;
        match key {
            Action::Paper => {
                self.last = None;
                if self.book.end_stroke() { self.unsaved = true; self.save(); }
            }
            Action::Wheel => self.wheel.release(now),
            Action::Trace => {
                if (x - self.start.0).abs() < 5 && view::hit(self, x, y) == Some(key) {
                    self.book.onion = [0, 56, 102, 153, 204, 255].into_iter()
                        .find(|&n| n > self.original_trace).unwrap_or(0);
                }
                if self.book.onion != self.original_trace { self.unsaved = true; self.save(); }
            }
            Action::Edge => {
                let dx = self.edge;
                self.edge = 0;
                if dx >= 128 && dx > (y - self.start.1).abs() { self.back(); }
            }
            _ if view::hit(self, x, y) == Some(key) => {
                self.activate(key, now);
                #[cfg(not(test))]
                violet::haptic("press");
            }
            _ => {}
        }
    }

    fn tick(&mut self, now: u64) -> bool {
        if let Some((start, time)) = self.playing {
            self.book.play_at(start, now.saturating_sub(time))
        } else {
            let steps = self.wheel.tick(now);
            self.advance(steps)
        }
    }

    fn wait(&self, now: u64) -> Duration {
        if let Some((_, start)) = self.playing {
            let fps = u64::from(self.book.fps);
            let remaining = 1000 - now.saturating_sub(start) % 1000 * fps % 1000;
            Duration::from_millis(remaining.div_ceil(fps))
        } else if self.wheel.moving() {
            Duration::from_millis(16)
        } else { Duration::from_secs(3600) }
    }
}

fn main() -> io::Result<()> {
    let mut screen = Screen::open()?;
    let events = violet::events()?;
    let fonts = fp::Typography::load();
    let mut c = screen.canvas();
    let mut app = App::new(Path::new(ROOT));
    let clock = Instant::now();
    let millis = || clock.elapsed().as_millis() as u64;
    let mut guide = help::Guide::default();
    let mut dirty = true;
    loop {
        let now = millis();
        dirty |= guide.tick();
        dirty |= app.tick(now);
        let wait = app.wait(now);
        if dirty {
            if !guide.open() {
                view::draw(&app, &mut c, &fonts, fp::g(), fp::b());
            }
            guide.draw(&mut c, &fonts);
            screen.show_all(&c);
            dirty = false;
        }
        // Drawing and presenting count against the next frame's budget.
        match events.recv_timeout(guide.wait(wait).saturating_sub(Duration::from_millis(millis() - now))) {
            Ok(e) => {
                let now = millis();
                match e.kind {
                    LIFECYCLE if e.value == QUIT => return Ok(()),
                    LIFECYCLE if e.value == FOCUS_LOST => {
                        app.cancel();
                        guide.cancel_touch();
                        app.playing = None;
                        continue;
                    }
                    LIFECYCLE if e.focus_gained() => { fp::refresh(); app.cancel(); }
                    _ if guide.handle(&e, app.down.is_none()) => {
                        if guide.open() {
                            app.wheel.stop();
                            app.playing = None;
                            app.armed = None;
                        }
                    }
                    TOUCH_DOWN => app.press(e.x, e.y, now),
                    TOUCH_MOVE => {
                        app.drag(e.x, e.y, now);
                        // Avoid rebuilding the whole filmstrip for every pen sample.
                        if app.down == Some(Action::Paper) {
                            view::paper(&mut c, &fonts, &app, fp::b());
                            screen.show(&c, view::PAPER);
                            continue;
                        }
                    }
                    TOUCH_UP => app.release(e.x, e.y, now),
                    _ => continue,
                }
                dirty = true;
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return Ok(()),
        }
    }
}

#[cfg(test)]
mod tests;
