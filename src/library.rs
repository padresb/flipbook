//! Gallery metadata is read one page at a time. Only the current book keeps undo history.
use crate::engine::Book;
use std::{fs, io::{self, Write}, path::Path};

pub const PAGE: usize = 4;

pub struct Cover {
    pub id: u16,
    pub count: usize,
    pub fps: u8,
    pub thumbnail: Vec<u8>,
}

pub fn list(dir: &Path) -> io::Result<Vec<u16>> {
    fs::create_dir_all(dir)?;
    let mut ids = Vec::new();
    for item in fs::read_dir(dir)? {
        let f = item?.file_name();
        if let Some(id) = f.to_str().and_then(|s| s.strip_suffix(".flp")).and_then(|s| s.parse::<u16>().ok()) {
            if id != 0 && f == format!("{id}.flp").as_str() { ids.push(id); }
        }
    }
    ids.sort_unstable_by(|a, b| b.cmp(a));
    Ok(ids)
}

pub fn load(dir: &Path, id: u16) -> io::Result<Book> {
    let bytes = fs::read(dir.join(format!("{id}.flp")))?;
    Book::decode(&bytes).ok_or_else(|| io::Error::other("unreadable flipbook"))
}

pub fn cover(dir: &Path, id: u16) -> Cover {
    match load(dir, id) {
        Ok(book) => {
            // A new, still blank tracing layer should not hide the drawing underneath.
            let art = (0..book.count()).rev().filter_map(|i| book.frame(i))
                .find(|pixels| pixels.iter().any(|&ink| ink != 0)).unwrap_or(book.current());
            Cover { id, count: book.count(), fps: book.fps, thumbnail: art.to_vec() }
        }
        Err(_) => Cover { id, count: 0, fps: 0, thumbnail: Vec::new() },
    }
}

pub fn save(dir: &Path, id: u16, book: &Book) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    let tmp = dir.join(format!("{id}.tmp"));
    let write = || -> io::Result<()> {
        let mut f = fs::File::create(&tmp)?;
        f.write_all(&book.encode())?;
        f.sync_all()?;
        drop(f);
        fs::rename(&tmp, dir.join(format!("{id}.flp")))
    };
    let result = write();
    if result.is_err() { let _ = fs::remove_file(tmp); }
    result
}

pub fn remove(dir: &Path, id: u16) -> io::Result<()> {
    fs::remove_file(dir.join(format!("{id}.flp")))
}
