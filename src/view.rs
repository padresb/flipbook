use crate::{Action, App, RADII, engine::{DETENTS, MAX_FRAMES, SIDE}, library::PAGE};
use std::f32::consts::{FRAC_PI_2, TAU};
use violet::{Canvas, Color, Rect, mix, faceplate::{self as fp, Roles, Typography, studio::rect}};
use Action::*;

pub const PAPER: Rect = Rect::new(40, 164, 680, 804);
const HUB: (i32, i32) = (360, 1208);

pub fn cell(x: i32, y: i32) -> Option<(usize, usize)> {
    if x < PAPER.x0 || x >= PAPER.x1 || y < PAPER.y0 || y >= PAPER.y1 { return None; }
    Some(((x - PAPER.x0) as usize / 4, (y - PAPER.y0) as usize / 4))
}

pub fn angle(x: i32, y: i32) -> f32 {
    ((y - HUB.1) as f32).atan2((x - HUB.0) as f32)
}

fn first(a: &App) -> usize {
    a.book.index().saturating_sub(3).min(a.book.count().saturating_sub(7))
}

pub fn hit(a: &App, px: i32, py: i32) -> Option<Action> {
    if !(0..720).contains(&px) || !(60..1488).contains(&py) { return None; }
    let (x, y) = (px / 2, py / 2);
    if a.id.is_none() {
        if y < 83 && (252..310).contains(&x) && !a.ids.is_empty() { return Some(Manage); }
        for (i, cover) in a.covers.iter().enumerate() {
            let left = 12 + 170 * (i % 2) as i32;
            let top = 94 + 222 * (i / 2) as i32;
            if (left..left+166).contains(&x) && (top..top+216).contains(&y) {
                return Some(Open(cover.id));
            }
        }
        if (548..606).contains(&y) {
            if x < 112 && a.page > 0 { return Some(Page(-1)); }
            if x > 248 && (a.page+1)*PAGE < a.ids.len() { return Some(Page(1)); }
        }
        return (638..704).contains(&y).then_some(if a.manage { Manage } else { New });
    }
    if y < 82 && x < 102 { return Some(Back); }
    if x < 8 || (x < 18 && (82..405).contains(&y)) { return Some(Edge); }
    if y < 82 && (252..310).contains(&x) && a.book.can_undo() { return Some(Undo); }
    if cell(px, py).is_some() { return Some(Paper); }
    if !(8..352).contains(&x) { return None; }
    match y {
        410..=460 => Some(match x { 0..=81 => Pen, 82..=157 => Erase, 158..=235 => Width, _ => Trace }),
        467..=518 if (12..348).contains(&x) => {
            let i = first(a) + ((x-12)/48) as usize;
            (i < a.book.count()).then_some(Frame(i))
        }
        524..=686 if x < 107 => match y {
            524..=578 if a.book.count() < MAX_FRAMES => Some(Insert),
            579..=631 if a.book.count() < MAX_FRAMES => Some(Copy),
            632..=686 if a.book.count() > 1 => Some(Delete),
            _ => None,
        },
        524..=686 if x > 253 => match y {
            524..=578 if a.book.fps < 24 => Some(Fps(1)),
            632..=686 if a.book.fps > 4 => Some(Fps(-1)),
            _ => None,
        },
        524..=686 => {
            let r2 = (px - HUB.0).pow(2) + (py - HUB.1).pow(2);
            if a.book.count() < 2 || r2 > 150 * 150 { None }
            else if r2 <= 76 * 76 { Some(Play) } else { Some(Wheel) }
        }
        _ => None,
    }
}

fn style(size: f32, weight: i32) -> fp::Style {
    fp::Style { size, line: 20., weight: weight as _, ..fp::t().body }
}

fn mid(c: &mut Canvas, f: &Typography, text: &str, x: f32, y: f32, size: f32, color: Color) {
    f.label_mid(c, style(size, 500), text, x-70., x+70., y-10., color);
}

fn key(c: &mut Canvas, a: &App, f: &Typography, b: &Roles, action: Action,
       pos: [f32; 4], label: &str, strong: bool) {
    let [x, y, w, h] = pos;
    let (cx, cy) = (x+w/2., y+h/2.);
    let enabled = hit(a, (cx*2.) as i32, (cy*2.) as i32) == Some(action);
    let down = a.down == Some(action);
    let fill = match (strong, down) {
        (true, true) => b.strong_pressed, (true, false) => b.strong,
        (false, true) => b.key_pressed, _ => b.key,
    };
    let ink = if !enabled { b.ink_3 } else if strong { b.on_strong } else { b.ink_1 };
    c.round_rect(rect(x, y, w, h), if h > 56. { 38. } else { 31. }, fill);
    mid(c, f, label, cx, cy, if h > 56. { 16. } else { 14. }, ink);
}

fn thumbnail(c: &mut Canvas, pixels: &[u8], x: i32, y: i32, side: i32, bg: Color, ink: Color) {
    // Use the strongest mark in each footprint so a one-pixel stroke survives.
    for row in 0..side {
        for col in 0..side {
            let (u, v) = (col * SIDE as i32 / side, row * SIDE as i32 / side);
            let (u1, v1) = ((col+1)*SIDE as i32/side, (row+1)*SIDE as i32/side);
            let mut value = 0;
            for py in v..v1.max(v+1) {
                for px in u..u1.max(u+1) {
                    value = value.max(pixels[py as usize * SIDE + px as usize]);
                }
            }
            if value > 0 {
                c.px[(y+row) as usize * c.w + (x+col) as usize] = mix(bg, ink, value as f32/255.);
            }
        }
    }
}

fn gallery(c: &mut Canvas, f: &Typography, a: &App, g: &Roles, b: &Roles) {
    crate::help::header_ink(c, f, "Flipbook", crate::SUBTITLE, g.ink_1, g.ink_2);
    if a.ids.is_empty() {
        // Three stacked sheets show the same ball in successive positions.
        for i in 0..3 {
            let d = (i as f32 - 1.) * 27.;
            let r = rect(102.+d, 208.-d, 156., 156.);
            c.round_rect(r, 36., g.ink_3);
            c.round_rect(r.inset(2), 34., b.key);
            for j in 0..=i {
                c.circle(274.+d*2.+j as f32*84., 632.-d*2.-(j%2) as f32*112., 32.,
                         if i == j { b.ink_1 } else { mix(b.key,b.ink_1,0.22) });
            }
        }
        mid(c, f, "Draw your first loop", 180., 448., 21., g.ink_1);
        mid(c, f, "Start a new flipbook and draw a ball.", 180., 486., 14., g.ink_2);
        mid(c, f, "Tap + Frame and draw it a little higher.", 180., 506., 14., g.ink_2);
        mid(c, f, "Tap play to watch it move.", 180., 526., 14., g.ink_2);
    } else {
        mid(c, f, if a.manage { "Done" } else { "Edit" }, 281., 45., 14., g.ink_1);
    }
    for (i, cover) in a.covers.iter().enumerate() {
        let x = 12. + (i % 2) as f32 * 170.;
        let y = 94. + (i / 2) as f32 * 222.;
        let card = rect(x, y, 166., 216.);
        let bg = if a.down == Some(Open(cover.id)) { b.key_pressed } else { b.key };
        c.round_rect(card, 40., bg);
        if cover.count > 0 {
            thumbnail(c, &cover.thumbnail, card.x0+22, card.y0+16, 288, bg, b.ink_1);
        }
        let label = if a.manage {
            if a.armed == Some(cover.id) { "Tap to confirm".into() } else { format!("Delete {:02}", cover.id) }
        } else { format!("Loop {:02}", cover.id) };
        f.label(c, style(16.,500), &label, x+15., y+161., if a.manage { b.fault } else { b.ink_1 });
        let detail = match cover.count {
            0 => "Can’t open".into(),
            1 => format!("1 frame · {} fps", cover.fps),
            n => format!("{n} frames · {} fps", cover.fps),
        };
        f.label(c, style(13.,400), &detail, x+15., y+183., b.ink_2);
    }
    if a.ids.len() > PAGE {
        if a.page > 0 { key(c,a,f,b,Page(-1),[12.,551.,98.,48.],"Previous",false); }
        if (a.page+1)*PAGE < a.ids.len() { key(c,a,f,b,Page(1),[250.,551.,98.,48.],"Next",false); }
        mid(c,f,&format!("{} / {}",a.page+1,a.ids.len().div_ceil(PAGE)),180.,575.,14.,g.ink_2);
    }
    if a.manage {
        key(c,a,f,b,Manage,[12.,640.,336.,62.],"Done",true);
    } else {
        key(c,a,f,b,New,[12.,640.,336.,62.],"New flipbook",true);
    }
}

pub fn paper(c: &mut Canvas, f: &Typography, a: &App, b: &Roles) {
    let playing = a.playing.is_some();
    let bg = b.key;
    let mut empty = true;
    for y in 0..SIDE {
        let start = (PAPER.y0 as usize + 4*y) * c.w + PAPER.x0 as usize;
        for x in 0..SIDE {
            let ink = if playing { a.book.get(x, y) } else { a.book.composite(x, y) };
            empty &= ink == 0;
            let color = if ink == 0 { bg } else { mix(bg, b.ink_1, ink as f32/255.) };
            c.px[start+4*x..start+4*x+4].fill(color);
        }
        for row in 1..4 {
            c.px.copy_within(start..start+640, start+row*c.w);
        }
    }
    if !playing && empty && a.book.count() == 1 && a.down != Some(Paper) {
        mid(c,f,"Draw your first frame here",180.,242.,17.,b.ink_2);
    }
}

fn dial(c: &mut Canvas, f: &Typography, a: &App, b: &Roles) {
    let (x, y) = (HUB.0 as f32, HUB.1 as f32);
    c.circle(x,y,142.,if a.down == Some(Wheel) { b.key_pressed } else { b.key });
    let index = a.book.index();
    for i in 0..DETENTS {
        let theta = TAU * i as f32 / DETENTS as f32 - FRAC_PI_2;
        let (s, k) = theta.sin_cos();
        let r = if i%3 == 0 { 101. } else { 112. };
        if index % DETENTS == i {
            c.circle(x+k*113.,y+s*113.,8.,b.ink_1);
        } else {
            c.line(x+k*r,y+s*r,x+k*125.,y+s*125.,3.5,b.ink_3);
        }
    }
    let enabled = a.book.count() > 1;
    let center = if !enabled { b.key_well } else if a.down == Some(Play) { b.strong_pressed } else { b.strong };
    let ink = if enabled { b.on_strong } else { b.ink_3 };
    c.circle(x,y,77.,center);
    if a.playing.is_some() {
        for col in [-15, 15] {
            c.round_rect(Rect::new(HUB.0+col-6,HUB.1-24,HUB.0+col+6,HUB.1+24),4.,ink);
        }
    } else {
        for col in 0..43 {
            let h = (43-col) as f32 * 0.59;
            let at = x + col as f32 - 15.;
            c.line(at,y-h,at,y+h,2.5,ink);
        }
    }
    mid(c,f,&format!("Frame {} / {}",index+1,a.book.count()),180.,696.,13.,b.ink_2);
}

fn editor(c: &mut Canvas, f: &Typography, a: &App, id: u16, g: &Roles, b: &Roles) {
    for d in [-1.,1.] { c.line(36.,90.,49.,90.+d*13.,3.5,g.ink_1); }
    f.label(c,style(14.,500),"Gallery",31.,35.,g.ink_1);
    crate::help::header_ink(c, f, &format!("Loop {id:02}"), crate::SUBTITLE, g.ink_1, g.ink_2);
    mid(c,f,"Undo",281.,45.,14.,if a.book.can_undo(){g.ink_1}else{g.ink_3});
    paper(c,f,a,b);
    key(c,a,f,b,Pen,[12.,414.,69.,43.],"Pen",!a.erasing);
    key(c,a,f,b,Erase,[85.,414.,69.,43.],"Erase",a.erasing);
    key(c,a,f,b,Width,[158.,414.,74.,43.],&format!("{} px",RADII[a.width]*2+1),false);
    key(c,a,f,b,Trace,[236.,414.,112.,43.],&format!("Trace {}%",(a.book.onion as u32*100+127)/255),false);

    for i in 0..7 {
        let index = first(a)+i;
        let x = 28+96*i as i32;
        let r = Rect::new(x,940,x+88,1028);
        let Some(frame) = a.book.frame(index) else {
            c.circle((x+44) as f32,984.,3.5,g.ink_3);
            continue;
        };
        let selected = index == a.book.index();
        c.round_rect(r,16.,if selected { g.ink_1 } else { b.key });
        c.round_rect(r.inset(4),12.,b.key);
        thumbnail(c,frame,x+8,948,72,b.key,b.ink_1);
    }
    key(c,a,f,b,Insert,[12.,530.,91.,47.],"+ Frame",false);
    key(c,a,f,b,Copy,[12.,581.,91.,47.],"Copy",false);
    key(c,a,f,b,Delete,[12.,632.,91.,47.],"Delete",false);
    key(c,a,f,b,Fps(1),[257.,530.,91.,47.],"+",false);
    mid(c,f,&format!("{} fps",a.book.fps),302.5,604.,15.,g.ink_1);
    key(c,a,f,b,Fps(-1),[257.,632.,91.,47.],"−",false);
    dial(c,f,a,b);
    if a.edge > 0 {
        let x = a.edge.min(150) as f32;
        c.circle(x-42.,484.,52.,g.strong);
        for d in [-1.,1.] { c.line(x-51.,484.,x-36.,484.+d*15.,4.,g.on_strong); }
    }
}

pub fn draw(a: &App, c: &mut Canvas, f: &Typography, g: &Roles, b: &Roles) {
    c.fill(c.bounds(),g.chassis);
    if let Some(id) = a.id { editor(c,f,a,id,g,b); } else { gallery(c,f,a,g,b); }
    let tip = if !a.message.is_empty() { a.message }
        else if a.manage { "Tap twice to delete a book" }
        else if a.id.is_none() { "" }
        else if a.down == Some(Trace) { "Slide to fade or strengthen the trace" }
        else if a.book.count() == 1 { "Tap + Frame to trace your drawing" }
        else if a.playing.is_some() { "Playing without traces" }
        else if a.book.count() == MAX_FRAMES { "64 frames · maximum length" }
        else { "Turn the ring to scrub" };
    mid(c,f,tip,180.,723.,13.,if a.message.is_empty(){g.ink_2}else{g.fault});
    fp::home_indicator(c);
}
