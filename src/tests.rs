use super::*;
use std::fs;
use violet::{Canvas, faceplate::{look, themes::THEMES, Typography}};

struct Scratch(PathBuf);
impl Scratch {
    fn new() -> Self {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("flipbook-{}-{id}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        Self(dir)
    }
}
impl Drop for Scratch {
    fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); }
}

fn tap(a: &mut App, x: i32, y: i32) {
    a.press(x, y, 10);
    a.release(x, y, 20);
}

#[test]
fn draw_trace_copy_cancel_undo_and_return_to_gallery() {
    let dir = Scratch::new();
    let mut a = App::new(&dir.0);
    tap(&mut a, 360, 1340);
    assert_eq!(a.id, Some(1));
    a.press(40, 164, 30);
    a.drag(240, 364, 50);
    a.release(440, 564, 60);
    assert_eq!(a.book.get(50, 50), 255);
    tap(&mut a, 110, 1106);
    assert_eq!(a.book.get(50, 50), 0);
    assert_eq!(a.book.composite(50, 50), 56);
    a.press(580, 880, 75);
    a.release(660, 880, 95);
    assert_eq!(a.book.onion, 136);
    tap(&mut a, 320, 364);
    tap(&mut a, 110, 1208);
    assert_eq!(a.book.get(70, 50), 255);
    assert_eq!(a.book.count(), 3);
    a.press(679, 803, 100);
    a.cancel();
    assert_eq!(a.book.get(159, 159), 0);
    tap(&mut a, 562, 112);
    assert_eq!(a.book.count(), 2);
    a.press(4, 460, 120);
    a.release(256, 502, 220);
    assert!(a.id.is_none());
    let mut fresh = App::new(&dir.0);
    tap(&mut fresh, 160, 264);
    assert_eq!(fresh.book.count(), 2);
    assert_eq!(fresh.book.onion, 136);
    assert_eq!(fresh.book.get(70, 50), 255);
    assert_eq!(fresh.book.previous().unwrap()[50 * engine::SIDE + 50], 255);
}

#[test]
fn gallery_pages_confirm_book_removal_and_never_replace_unreadable_books() {
    let dir = Scratch::new();
    let mut a = App::new(&dir.0);
    for _ in 0..5 { a.activate(Action::New, 0); a.back(); }
    fs::write(dir.0.join("6.flp"), b"incomplete").unwrap();
    a.refresh();
    tap(&mut a, 100, 230);
    assert!(a.id.is_none() && !a.message.is_empty());
    tap(&mut a, 642, 1140);
    assert_eq!(a.page, 1);
    tap(&mut a, 562, 112);
    tap(&mut a, 100, 230);
    assert_eq!(a.armed, Some(2));
    assert!(library::load(&dir.0, 2).is_ok());
    tap(&mut a, 100, 230);
    assert_eq!(a.ids, [6, 5, 4, 3, 1]);
    tap(&mut a, 360, 1340);
    tap(&mut a, 360, 1340);
    assert_eq!(a.id, Some(7));
    assert_eq!(fs::read(dir.0.join("6.flp")).unwrap(), b"incomplete");
}

#[test]
fn failed_staging_keeps_last_good_file_and_the_draft() {
    let dir = Scratch::new();
    let mut a = App::new(&dir.0);
    a.activate(Action::New, 0);
    tap(&mut a, 120, 244);
    fs::create_dir(dir.0.join("1.tmp")).unwrap();
    a.activate(Action::Insert, 0);
    a.back();
    assert_eq!(library::load(&dir.0, 1).unwrap().count(), 1);
    assert_eq!(a.book.count(), 2);
    assert!(a.unsaved && !a.message.is_empty() && a.id.is_some());
    tap(&mut a, 360, 868);
    assert!(!a.message.is_empty(), "changing the pen must keep the save warning visible");
    fs::remove_dir(dir.0.join("1.tmp")).unwrap();
    a.back();
    assert!(a.id.is_none());
    assert_eq!(library::load(&dir.0, 1).unwrap().count(), 2);
}

#[test]
fn play_pause_and_change_rate_without_marking_the_page() {
    let dir = Scratch::new();
    let mut a = App::new(&dir.0);
    a.activate(Action::New, 0);
    tap(&mut a, 110, 1100);
    tap(&mut a, 606, 1100);
    assert_eq!(a.book.fps, 13);
    tap(&mut a, 360, 1208);
    assert_eq!(a.wait(20), Duration::from_millis(77));
    assert!(a.tick(97));
    assert_eq!(a.book.index(), 0);
    a.press(606, 1100, 101);
    a.release(606, 1100, 112);
    assert_eq!(a.playing, Some((0, 112)));
    assert_eq!(a.book.fps, 14);
    assert!(!a.tick(183));
    assert!(a.tick(184));
    tap(&mut a, 360, 300);
    assert!(a.playing.is_none());
    assert!(a.book.current().iter().all(|&v| v == 0));
}

#[test]
fn wheel_coasts_until_a_tap_and_eraser_only_changes_the_selected_frame() {
    let dir = Scratch::new();
    let mut a = App::new(&dir.0);
    a.open(1, demo(12, 2));
    a.book.select(0);
    a.press(476, 1208, 10);
    a.drag(360, 1324, 40);
    a.release(360, 1324, 50);
    assert_eq!(a.book.index(), 6);
    assert!(a.tick(110));
    assert!(a.book.index() > 6);
    tap(&mut a, 228, 866);
    assert!(a.erasing && !a.wheel.moving());
    let i = a.book.index();
    assert_eq!(a.book.get(25, 80), 255);
    tap(&mut a, 140, 484);
    assert_eq!(a.book.get(25, 80), 0);
    assert_eq!(a.book.frame(i-1).unwrap()[80*engine::SIDE+25], 255);
    tap(&mut a, 562, 112);
    assert_eq!(a.book.get(25, 80), 255);
}

#[test]
fn full_books_round_trip_in_the_gallery_with_bounded_storage() {
    let dir = Scratch::new();
    let mut book = Book::new();
    for _ in 1..engine::MAX_FRAMES { assert!(book.insert()); }
    library::save(&dir.0, 1, &book).unwrap();
    let len = || fs::metadata(dir.0.join("1.flp")).unwrap().len();
    assert_eq!(len(), 12 + 64 * 5, "one RLE run per blank page");
    for i in 0..engine::MAX_FRAMES {
        book.select(i);
        book.begin_stroke();
        for y in 0..engine::SIDE {
            for x in ((y+i)%2..engine::SIDE).step_by(2) { book.paint(x,y,0,255); }
        }
        book.end_stroke();
    }
    library::save(&dir.0, 1, &book).unwrap();
    assert_eq!(len(), 12 + 64 * (2 + 3200));
    let after = library::load(&dir.0, 1).unwrap();
    assert_eq!(after.count(), engine::MAX_FRAMES);
    for i in 0..engine::MAX_FRAMES { assert_eq!(book.frame(i), after.frame(i)); }
}

// Programmatically drawn fixtures for testing the gallery and both appearances.
fn demo(n: usize, motif: usize) -> Book {
    let mut b = Book::new();
    for frame in 0..n {
        if frame > 0 { b.insert(); }
        b.begin_stroke();
        match motif {
            0 => {
                let dx = 4 * frame;
                let dy = 4 * (n-frame);
                let points = [(18,35),(108,10),(86,78),(60,58),(45,72),(42,48),(18,35)];
                for p in points.windows(2) {
                    b.line(p[0].0+dx,p[0].1+dy,p[1].0+dx,p[1].1+dy,1,255);
                }
                b.line(42+dx,48+dy,108+dx,10+dy,1,255);
                b.line(45+dx,72+dy,53+dx,53+dy,1,255);
                b.line(53+dx,53+dy,108+dx,10+dy,1,255);
                b.line(53+dx,53+dy,60+dx,58+dy,1,255);
                for (x,y,x2,y2) in [(11,139,20,134),(27,130,35,129),(43,130,52,134),
                    (59,138,68,138),(75,135,78,127),(75,120,68,116),(60,117,55,124),
                    (55,133,62,143),(71,148,83,147),(92,141,95,130),(94,121,90,113)] {
                    b.line(x,y,x2,y2,1,255);
                }
            }
            1 => {
                for i in 0..1440 {
                    let a = i as f32 * std::f32::consts::TAU/1440.;
                    let r = 44. + 15.*(7.*a + frame as f32/2.).sin();
                    b.paint((80.+r*a.cos()) as usize, (80.+r*a.sin()) as usize, 1, 255);
                }
                b.paint(80,80,15,255);
            }
            2 => {
                for y in 0..6 {
                    let x = 25 + y*21;
                    let h = ((y + frame) % 6 + 1)*8;
                    b.line(x,80-h,x,80+h,5,255);
                }
            }
            _ => {
                b.paint(77,77,50,255);
                b.paint(95,54,45,0);
                for (x,y) in [(109,46),(84,70),(126,75)] {
                    b.line(x-7,y,x+7,y,1,255);
                    b.line(x,y-7,x,y+7,1,255);
                }
            }
        }
        b.end_stroke();
    }
    b
}

fn save_render(c: &Canvas, name: &str) {
    let Some(dir) = std::env::var_os("FLIPBOOK_FRAMES") else { return };
    let mut bytes = vec![0u8; 54];
    bytes[..2].copy_from_slice(b"BM");
    for (offset, n) in [(2,54+720*1600*3u32),(10,54),(14,40),(18,720),(22,1600)] {
        bytes[offset..offset+4].copy_from_slice(&n.to_le_bytes());
    }
    bytes[26] = 1;
    bytes[28] = 24;
    for row in c.px.chunks_exact(720).rev() {
        for p in row { bytes.extend_from_slice(&p.to_le_bytes()[..3]); }
    }
    fs::write(Path::new(&dir).join(format!("{name}.bmp")),bytes).unwrap();
}

#[test]
fn render_both_appearances_and_check_exact_canvas_edges() {
    let dir = Scratch::new();
    let mut a = App::new(&dir.0);
    let f = Typography::load();
    let mut c = Canvas::new(720, 1600);
    assert_eq!(view::cell(39, 164), None);
    assert_eq!(view::cell(679, 803), Some((159, 159)));
    assert_eq!(view::cell(680, 804), None);
    let ivory = look::elfenbein();
    let theme = &THEMES[ivory.theme.unwrap()];
    let (g, b, _) = look::colours(theme, false, false, ivory.ground, ivory.boxes);
    view::draw(&a, &mut c, &f, &g, &b);
    save_render(&c, "empty");
    for (i, n) in [6,12,8,10].into_iter().enumerate() {
        library::save(&dir.0, i as u16 + 1, &demo(n, 3-i)).unwrap();
    }
    a.refresh();
    view::draw(&a, &mut c, &f, &g, &b);
    save_render(&c, "gallery");
    a.open(4, demo(10, 0));
    a.book.select(7);
    let (u,v) = (18+4*7,35+4*3);
    view::draw(&a, &mut c, &f, &g, &b);
    assert_eq!(c.px[(164+4*v)*720+40+4*u], b.ink_1);
    save_render(&c, "editor");
    let night = look::night();
    let (dg, db, _) = look::colours(theme, true, false, night.ground, night.boxes);
    view::draw(&a, &mut c, &f, &dg, &db);
    assert_eq!(c.px[(164+4*v)*720+40+4*u], db.ink_1);
    save_render(&c, "night");
    a.book.insert();
    view::draw(&a, &mut c, &f, &g, &b);
    let at = (164+4*v)*720+40+4*u;
    assert_ne!(c.px[at], b.key);
    a.playing = Some((8, 0));
    view::draw(&a, &mut c, &f, &g, &b);
    assert_eq!(c.px[at], b.key, "a blank frame stays blank in playback");
}

#[test]
fn info_target_never_undoes_a_stroke_or_starts_gallery_editing() {
    let dir = Scratch::new();
    let mut a = App::new(&dir.0);
    a.activate(Action::New, 0);
    tap(&mut a, 240, 364);
    assert_eq!(view::hit(&a, 562, 112), Some(Action::Undo));
    assert_eq!(view::hit(&a, 668, 100), None);
    a.back();
    assert_eq!(view::hit(&a, 562, 112), Some(Action::Manage));
    assert_eq!(view::hit(&a, 668, 100), None);
}
