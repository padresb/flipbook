//! Grayscale animation frames. Zero is paper, 255 is full ink.
use std::collections::VecDeque;
use std::f32::consts::{PI, TAU};

pub const SIDE: usize = 160;
pub const MAX_FRAMES: usize = 64;
pub const DETENTS: usize = 24;
const AREA: usize = SIDE * SIDE;
const HISTORY: usize = 32;

#[derive(Clone, Debug)]
enum Undo {
    Stroke(usize, Vec<u8>),
    Insert(usize),
    Delete(usize, Vec<u8>),
}

#[derive(Clone, Debug)]
pub struct Book {
    frames: Vec<Vec<u8>>,
    index: usize,
    pub fps: u8,
    pub onion: u8,
    before: Option<Vec<u8>>,
    history: VecDeque<Undo>,
}

impl Book {
    pub fn new() -> Self {
        Self {
            frames: vec![vec![0; AREA]], index: 0, fps: 12, onion: 56,
            before: None, history: VecDeque::new(),
        }
    }

    pub fn count(&self) -> usize { self.frames.len() }
    pub fn index(&self) -> usize { self.index }
    pub fn current(&self) -> &[u8] { &self.frames[self.index] }
    pub fn frame(&self, index: usize) -> Option<&[u8]> {
        self.frames.get(index).map(Vec::as_slice)
    }
    pub fn previous(&self) -> Option<&[u8]> { self.frame(self.index.checked_sub(1)?) }

    pub fn get(&self, x: usize, y: usize) -> u8 {
        if x < SIDE && y < SIDE { self.current()[y * SIDE + x] } else { 0 }
    }

    /// Onion skin is for the editor only. It never changes a saved frame.
    pub fn composite(&self, x: usize, y: usize) -> u8 {
        if x >= SIDE || y >= SIDE { return 0; }
        let ink = self.get(x, y) as u32;
        let ghost = self.previous().map_or(0, |p| p[y * SIDE + x]) as u32;
        (ink + ((255 - ink) * ghost * self.onion as u32 + 32_512) / 65_025) as u8
    }

    pub fn select(&mut self, index: usize) -> bool {
        if index == self.index || index >= self.count() { return false; }
        self.end_stroke();
        self.index = index;
        true
    }

    pub fn step(&mut self, delta: i32) -> bool {
        let i = (self.index as i64 + i64::from(delta)).rem_euclid(self.count() as i64);
        self.select(i as usize)
    }

    /// Compute from the original playhead and total elapsed time. Accumulating
    /// rounded per-frame durations would run fast at 24 fps.
    pub fn play_at(&mut self, start_index: usize, elapsed_ms: u64) -> bool {
        let n = self.count();
        let frames = u128::from(elapsed_ms) * u128::from(self.fps.clamp(4, 24)) / 1000;
        self.select((start_index % n + (frames % n as u128) as usize) % n)
    }

    fn remember(&mut self, op: Undo) {
        if self.history.len() == HISTORY { self.history.pop_front(); }
        self.history.push_back(op);
    }

    fn add(&mut self, copy: bool) -> bool {
        if self.count() == MAX_FRAMES { return false; }
        self.end_stroke();
        let next = if copy { self.current().to_vec() } else { vec![0; AREA] };
        self.index += 1;
        self.frames.insert(self.index, next);
        self.remember(Undo::Insert(self.index));
        true
    }
    pub fn insert(&mut self) -> bool { self.add(false) }
    pub fn duplicate(&mut self) -> bool { self.add(true) }

    pub fn delete(&mut self) -> bool {
        if self.count() == 1 { return false; }
        self.end_stroke();
        let old = self.frames.remove(self.index);
        self.remember(Undo::Delete(self.index, old));
        self.index = self.index.min(self.count() - 1);
        true
    }

    pub fn begin_stroke(&mut self) {
        self.end_stroke();
        self.before = Some(self.current().to_vec());
    }

    pub fn end_stroke(&mut self) -> bool {
        let Some(old) = self.before.take() else { return false };
        if old == self.current() { return false; }
        self.remember(Undo::Stroke(self.index, old));
        true
    }

    pub fn cancel_stroke(&mut self) -> bool {
        let Some(old) = self.before.take() else { return false };
        let changed = old != self.current();
        self.frames[self.index] = old;
        changed
    }

    pub fn can_undo(&self) -> bool {
        !self.history.is_empty() || self.before.as_ref().is_some_and(|old| old != self.current())
    }

    /// Restore the frame that was edited even if the user scrubbed away from it.
    pub fn undo(&mut self) -> bool {
        if self.cancel_stroke() { return true; }
        match self.history.pop_back() {
            Some(Undo::Stroke(i, old)) => { self.frames[i] = old; self.index = i; }
            Some(Undo::Insert(i)) => { self.frames.remove(i); self.index = i - 1; }
            Some(Undo::Delete(i, old)) => { self.frames.insert(i, old); self.index = i; }
            None => return false,
        }
        true
    }

    #[cfg(test)]
    fn clear(&mut self) -> bool {
        if self.current().iter().all(|&v| v == 0) { return false; }
        let single = self.before.is_none();
        if single { self.begin_stroke(); }
        self.frames[self.index].fill(0);
        if single { self.end_stroke(); }
        true
    }

    pub fn paint(&mut self, x: usize, y: usize, radius: usize, ink: u8) -> bool {
        self.line(x, y, x, y, radius, ink)
    }

    /// Draw a round brush along the full segment between touch samples.
    pub fn line(&mut self, x0: usize, y0: usize, x1: usize, y1: usize, radius: usize, ink: u8) -> bool {
        if x0.max(y0).max(x1).max(y1) >= SIDE { return false; }
        let single = self.before.is_none();
        if single { self.begin_stroke(); }
        let pixels = &mut self.frames[self.index];
        let radius = radius.min(SIDE) as i32;
        let last = SIDE as i32 - 1;
        let (mut x, mut y) = (x0 as i32, y0 as i32);
        let (ex, ey) = (x1 as i32, y1 as i32);
        let (dx, dy) = ((ex - x).abs(), -(ey - y).abs());
        let (sx, sy) = ((ex - x).signum(), (ey - y).signum());
        let mut err = dx + dy;
        let mut changed = false;
        loop {
            for j in (y - radius).max(0)..=(y + radius).min(last) {
                for i in (x - radius).max(0)..=(x + radius).min(last) {
                    if (i - x).pow(2) + (j - y).pow(2) <= radius * radius {
                        let pixel = &mut pixels[j as usize * SIDE + i as usize];
                        changed |= *pixel != ink;
                        *pixel = ink;
                    }
                }
            }
            if x == ex && y == ey { break; }
            let twice = 2 * err;
            if twice >= dy { err += dy; x += sx; }
            if twice <= dx { err += dx; y += sy; }
        }
        if single { self.end_stroke(); }
        changed
    }

    /// FLB1 header holds count, playhead, fps and onion opacity. Each frame has
    /// a little-endian u16 byte count followed by runs of (length:u16, ink:u8).
    /// Two markers keep even detailed frames bounded: 0 = bit-packed, MAX = raw.
    pub fn encode(&self) -> Vec<u8> {
        let mut data = b"FLB1".to_vec();
        data.extend_from_slice(&[self.count() as u8, self.index as u8, self.fps.clamp(4, 24), self.onion]);
        for frame in &self.frames {
            let binary = frame.iter().all(|&v| v == 0 || v == 255);
            let limit = if binary { AREA / 8 } else { AREA };
            let start = data.len();
            data.extend_from_slice(&[0, 0]);
            let mut i = 0;
            while i < AREA && data.len() - start - 2 < limit {
                let from = i;
                let ink = frame[i];
                while i < AREA && frame[i] == ink { i += 1; }
                data.extend_from_slice(&((i - from) as u16).to_le_bytes());
                data.push(ink);
            }
            let size = data.len() - start - 2;
            if size < limit {
                data[start..start + 2].copy_from_slice(&(size as u16).to_le_bytes());
            } else {
                data.truncate(start + 2);
                if binary {
                    for group in frame.chunks_exact(8) {
                        data.push(group.iter().fold(0u8, |bits, v| (bits << 1) | (v & 1)));
                    }
                } else {
                    data[start..start + 2].copy_from_slice(&u16::MAX.to_le_bytes());
                    data.extend_from_slice(frame);
                }
            }
        }
        data.extend_from_slice(&checksum(&data).to_le_bytes());
        data
    }

    pub fn decode(data: &[u8]) -> Option<Self> {
        if !(12..=12 + MAX_FRAMES * (AREA + 2)).contains(&data.len()) || !data.starts_with(b"FLB1") {
            return None;
        }
        let (body, check) = data.split_at(data.len() - 4);
        if check != checksum(body).to_le_bytes() { return None; }
        let (n, index, fps, onion) = (body[4] as usize, body[5] as usize, body[6], body[7]);
        if !(1..=MAX_FRAMES).contains(&n) || index >= n || !(4..=24).contains(&fps) { return None; }
        let mut rest = &body[8..];
        let mut frames = Vec::with_capacity(n);
        for _ in 0..n {
            let (tag, tail) = rest.split_first_chunk::<2>()?;
            let tag = u16::from_le_bytes(*tag);
            let size = match tag { 0 => AREA / 8, u16::MAX => AREA, len => len as usize };
            let (data, tail) = tail.split_at_checked(size)?;
            rest = tail;
            let mut frame = vec![0; AREA];
            match tag {
                0 => {
                    for (i, v) in frame.iter_mut().enumerate() {
                        if data[i / 8] & (128 >> (i % 8)) != 0 { *v = 255; }
                    }
                }
                u16::MAX => frame.copy_from_slice(data),
                _ => {
                    if size >= AREA || size % 3 != 0 { return None; }
                    let mut at = 0;
                    for run in data.chunks_exact(3) {
                        let count = u16::from_le_bytes([run[0], run[1]]) as usize;
                        if count == 0 { return None; }
                        frame.get_mut(at..at + count)?.fill(run[2]);
                        at += count;
                    }
                    if at != AREA { return None; }
                }
            }
            frames.push(frame);
        }
        rest.is_empty().then_some(Self {
            frames, index, fps, onion, before: None, history: VecDeque::new(),
        })
    }
}

fn checksum(bytes: &[u8]) -> u32 {
    let mut a = 1u32;
    let mut b = 0u32;
    for &byte in bytes {
        a = (a + u32::from(byte)) % 65521;
        b = (b + a) % 65521;
    }
    (b << 16) | a
}

/// Rotary input in radians, time in monotonic milliseconds. The caller emits
/// a haptic tick for each returned step and uses Book::step to wrap the loop.
#[derive(Default, Debug, Clone)]
pub struct Scrubber {
    angle: Option<f32>,
    last: u64,
    fraction: f32,
    speed: f32,
}

impl Scrubber {
    pub fn stop(&mut self) { *self = Self::default(); }
    pub fn moving(&self) -> bool { self.angle.is_none() && self.speed != 0.0 }

    pub fn start(&mut self, angle: f32, now: u64) {
        self.stop();
        if angle.is_finite() { self.angle = Some(angle); }
        self.last = now;
    }

    fn detents(&mut self, steps: f32) -> i32 {
        self.fraction += steps;
        // Hysteresis around each stop keeps a resting finger from chattering.
        if self.fraction.abs() < 0.70 { return 0; }
        let whole = self.fraction.round();
        self.fraction -= whole;
        whole as i32
    }

    pub fn drag(&mut self, angle: f32, now: u64) -> i32 {
        let Some(previous) = self.angle else { return 0 };
        if !angle.is_finite() || now < self.last { return 0; }
        let delta = (angle - previous + PI).rem_euclid(TAU) - PI;
        let steps = delta * DETENTS as f32 / TAU;
        let dt = now - self.last;
        if dt > 100 {
            self.speed = 0.0;
        } else if dt > 0 {
            let instant = steps * 1000.0 / dt as f32;
            self.speed = (0.3 * self.speed + 0.7 * instant).clamp(-36.0, 36.0);
        }
        self.angle = Some(angle);
        self.last = now;
        self.detents(steps)
    }

    pub fn release(&mut self, now: u64) {
        if self.angle.is_none() { return; }
        if now.saturating_sub(self.last) > 80 || self.speed.abs() < 4.0 {
            self.stop();
            return;
        }
        self.angle = None;
        self.last = now;
    }

    pub fn tick(&mut self, now: u64) -> i32 {
        if !self.moving() || now <= self.last { return 0; }
        // Integrate exponential friction exactly, even when a draw is late.
        let decay = (-((now - self.last) as f32) / 180.0).exp();
        let steps = self.speed * 0.18 * (1.0 - decay);
        self.speed *= decay;
        self.last = now;
        let whole = self.detents(steps);
        if self.speed.abs() < 0.1 { self.stop(); }
        whole
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn current_frame_is_blank_until_painted_even_with_a_visible_trace() {
        let mut b = Book::new();
        b.paint(2, 2, 1, 255);
        b.insert();
        assert_eq!((b.get(2, 2), b.composite(2, 2)), (0, 56));
        b.onion = 0;
        assert_eq!(b.composite(2, 2), 0);
        b.onion = 135;
        b.paint(2, 2, 0, 255);
        assert_eq!(b.composite(2, 2), 255);
        b.paint(2, 2, 0, 0);
        assert_eq!(b.composite(2, 2), 135);
        assert_eq!(b.frame(0).unwrap()[2 * SIDE + 2], 255);
    }

    #[test]
    fn undo_survives_copy_insert_delete_and_scrubbing() {
        let mut b = Book::new();
        b.begin_stroke();
        b.line(0, 0, 159, 159, 2, 255);
        b.paint(5, 8, 3, 128);
        b.end_stroke();
        let initial = b.current().to_vec();
        b.duplicate();
        b.clear();
        b.insert();
        b.select(0);
        b.delete();
        assert_eq!(b.count(), 2);
        b.select(1);
        b.undo();
        assert_eq!((b.count(), b.index()), (3, 0));
        assert_eq!(b.current(), initial);
        b.undo();
        assert_eq!((b.count(), b.index(), b.get(0, 0)), (2, 1, 0));
        b.undo();
        assert_eq!(b.current(), initial);
        b.undo();
        assert_eq!((b.count(), b.index()), (1, 0));
        b.undo();
        assert!(b.current().iter().all(|&v| v == 0));
        assert!(!b.undo() && !b.delete());
    }

    #[test]
    fn cancelled_and_no_op_edits_leave_the_undo_stack_untouched() {
        let mut b = Book::new();
        assert!(!b.paint(SIDE, SIDE, 1, 255));
        b.begin_stroke();
        b.paint(0, 0, 2, 255);
        assert!(b.cancel_stroke());
        assert!(!b.can_undo());
        assert!(!b.clear());
        for i in 0..HISTORY + 5 { b.paint(i, 0, 0, 255); }
        for _ in 0..HISTORY { assert!(b.undo()); }
        assert!(b.current()[..5].iter().all(|&v| v == 255));
        assert_eq!(b.get(5, 0), 0);
        assert!(!b.can_undo());
    }

    #[test]
    fn exact_frame_boundaries_and_loop_after_ten_minutes() {
        let mut b = Book::new();
        for _ in 1..MAX_FRAMES { assert!(b.insert()); }
        assert!(!b.duplicate() && !b.insert());
        for fps in 4..=24 {
            b.fps = fps;
            for frame in [1u64, 2, 63, 64, 65, 600 * fps as u64] {
                let ms = (frame * 1000).div_ceil(fps as u64);
                b.play_at(7, ms - 1);
                assert_eq!(b.index(), (6 + frame as usize) % MAX_FRAMES);
                b.play_at(7, ms);
                assert_eq!(b.index(), (7 + frame as usize) % MAX_FRAMES);
            }
        }
        b.select(0);
        b.step(-1);
        assert_eq!(b.index(), 63);
        b.step(2);
        assert_eq!(b.index(), 1);
    }

    #[test]
    fn packed_raw_and_rle_frames_reopen_without_losing_edits() {
        let mut b = Book::new();
        assert_eq!(b.encode().len(), 17);
        b.line(15, 3, 144, 50, 1, 255);
        b.insert();
        for (i, c) in b.frames[1].iter_mut().enumerate() { *c = if i % 2 == 0 { 255 } else { 0 }; }
        assert!(b.encode().len() < 4096);
        b.insert();
        for (i, c) in b.frames[2].iter_mut().enumerate() { *c = i as u8; }
        while b.count() < MAX_FRAMES { b.insert(); }
        b.fps = 22;
        b.onion = 37;
        b.select(5);
        let mut data = b.encode();
        let reopened = Book::decode(&data).unwrap();
        assert_eq!(reopened.frames, b.frames);
        assert_eq!((reopened.fps, reopened.onion, reopened.index()), (22, 37, 5));
        assert!(!reopened.can_undo());
        assert!(Book::decode(&data[..data.len() - 1]).is_none());
        data[20] ^= 1;
        assert!(Book::decode(&data).is_none());
    }

    #[test]
    fn rotary_input_wraps_without_jumps_and_stops_after_a_flick() {
        let mut s = Scrubber::default();
        let unit = TAU / DETENTS as f32;
        s.start(PI - 0.1, 0);
        assert_eq!(s.drag(-PI + 0.1, 20), 1);
        assert_eq!(s.drag(-PI + 0.095, 30), 0);
        s.release(250);
        assert!(!s.moving());
        s.start(0.0, 300);
        assert_eq!(s.drag(-2.0 * unit, 350), -2);
        s.release(355);
        let mut late = s.clone();
        let early: i32 = (1..=120).map(|i| s.tick(355 + i * 16)).sum();
        assert!(early < 0 && early > -8);
        assert_eq!(early, late.tick(2275));
        assert!(!s.moving() && !late.moving());
    }
}
