// save_t -- the group "save": saved games as bytes (game::save) against references of its own: CRC-32 bit by bit
// (and its check value), a file laid out byte by byte by hand, every truncation and every single bit flip of a real
// save refused, damage behind a correct checksum (the section readers answer, never panic), the same bytes for the
// same state, a migration, the World's components by SaveId into a world built anew

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use game::save::{self, Persist, Reader, SaveBuilder, SaveError, SaveFile, SaveId, Section, Writer, crc32};
use game::story::{Effects, STATE_TAG, STATE_VERSION};
use game::{Pose, Quat, Transform, Vec3, World};

use crate::quest_t;
use crate::{Ctx, Rng};

pub fn run(c: &mut Ctx) {
    crc(c);
    layout(c);
    refusals(c);
    damage(c);
    same_bytes(c);
    migration(c);
    world(c);
}

/// CRC-32 bit by bit, the polynomial 0x04c11db7 reflected
pub fn crc_ref(data: &[u8]) -> u32 {
    let mut c = 0xffff_ffffu32;
    for &b in data {
        c ^= b as u32;
        for _ in 0..8 {
            let low = c & 1;
            c >>= 1;
            if low == 1 {
                c ^= 0xedb8_8320;
            }
        }
    }
    c ^ 0xffff_ffff
}

fn crc(c: &mut Ctx) {
    c.check(crc32(b"123456789") == 0xcbf4_3926 && crc32(b"") == 0, || format!("check value {:08x}", crc32(b"123456789")));
    let mut r = Rng::new(3);
    let mut bad = 0;
    for _ in 0..c.n(2000) {
        let n = r.below(300);
        let data: Vec<u8> = (0..n).map(|_| r.next_u64() as u8).collect();
        if crc32(&data) != crc_ref(&data) {
            bad += 1;
        }
    }
    c.check(bad == 0, || format!("{} random buffers differ from the bitwise CRC", bad));
}

fn le32(v: u32) -> [u8; 4] {
    v.to_le_bytes()
}

fn layout(c: &mut Ctx) {
    let mut b = SaveBuilder::new(*b"TEST", 3);
    b.section(*b"AAAA", 1, |w| {
        w.u8(1);
        w.u16(0x0302);
    });
    b.section(*b"BBBB", 2, |_| {});
    let bytes = b.finish();
    // by hand: the header, two sections, the checksum
    let mut want: Vec<u8> = Vec::new();
    want.extend_from_slice(b"JFSV");
    want.extend_from_slice(&[1, 0, 0, 0]);
    want.extend_from_slice(b"TEST");
    want.extend_from_slice(&le32(3));
    want.extend_from_slice(&le32(2));
    want.extend_from_slice(&le32(24 + 12 + 3 + 12 + 4));
    want.extend_from_slice(b"AAAA");
    want.extend_from_slice(&[1, 0, 0, 0]);
    want.extend_from_slice(&le32(3));
    want.extend_from_slice(&[1, 2, 3]);
    want.extend_from_slice(b"BBBB");
    want.extend_from_slice(&[2, 0, 0, 0]);
    want.extend_from_slice(&le32(0));
    let sum = crc_ref(&want);
    want.extend_from_slice(&le32(sum));
    c.check(bytes == want, || format!("layout\n  {:?}\n  {:?}", bytes, want));
    let f = SaveFile::parse(&bytes, *b"TEST");
    let ok = f.as_ref().is_ok_and(|f| {
        f.version == 3
            && f.sections.len() == 2
            && f.section(*b"AAAA").is_some_and(|s| s.version == 1 && s.data == [1, 2, 3])
            && f.section(*b"BBBB").is_some_and(|s| s.version == 2 && s.data.is_empty())
            && f.to_bytes() == bytes
    });
    c.check(ok, || format!("parsed {:?}", f));
    c.check(f.as_ref().is_ok_and(|f| f.need(*b"CCCC") == Err(SaveError::Missing(*b"CCCC"))), || String::from("missing section"));
    // a Writer's primitives against their bytes
    let mut w = Writer::new();
    w.u64(0x0102_0304_0506_0708);
    w.i64(-2);
    w.f64(-0.0);
    w.bool(true);
    w.str("Uhr");
    let mut want = Vec::new();
    want.extend_from_slice(&[8, 7, 6, 5, 4, 3, 2, 1]);
    want.extend_from_slice(&[0xfe, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff]);
    want.extend_from_slice(&[0, 0, 0, 0, 0, 0, 0, 0x80]);
    want.push(1);
    want.extend_from_slice(&[3, 0, 0, 0, b'U', b'h', b'r']);
    c.check(w.buf == want, || format!("primitives {:?}", w.buf));
    let mut r = Reader::new(&w.buf, *b"TEST");
    let back = (r.u64(), r.i64(), r.f64().map(f64::to_bits), r.bool(), r.string(), r.end());
    c.check(back == (Ok(0x0102_0304_0506_0708), Ok(-2), Ok(0x8000_0000_0000_0000), Ok(true), Ok(String::from("Uhr")), Ok(())), || format!("read back {:?}", back));
    let mut r = Reader::new(&[5, 0, 0, 0, b'a'], *b"TEST");
    c.check(matches!(r.string(), Err(SaveError::Malformed { at: 4, .. })), || String::from("a string past the end"));
    let mut r = Reader::new(&[2, 0, 0, 0, 0xc3, 0x28], *b"TEST");
    c.check(matches!(r.string(), Err(SaveError::Malformed { what, .. }) if what.contains("UTF-8")), || String::from("not UTF-8"));
    let mut r = Reader::new(&[0xff, 0xff, 0xff, 0x7f, 0, 0], *b"TEST");
    c.check(matches!(r.count(1), Err(SaveError::Malformed { .. })), || String::from("a count beyond the bytes"));
}

/// a save of the story in the middle of the Taschenuhr, an app section and a world section
pub fn story_save() -> Vec<u8> {
    let Some(mut s) = quest_t::story() else { return Vec::new() };
    let _ = s.apply(&Effects::parse("earn 500; start taschenuhr; give taschenuhr; give zahnrad 13; set lohn.gefragt; counter besuche = 2; pay 350").unwrap_or_default());
    let mut b = SaveBuilder::new(*b"GT01", 1);
    b.section(STATE_TAG, STATE_VERSION, |w| s.write_state(w));
    b.section(*b"APP ", 1, |w| {
        w.vec3(Vec3::new(1.5, 0.0, -2.25));
        w.u32(1234);
    });
    b.finish()
}

fn refusals(c: &mut Ctx) {
    let bytes = story_save();
    c.check(SaveFile::parse(&bytes, *b"GT01").is_ok() && bytes.len() > 100, || format!("the save ({} bytes)", bytes.len()));
    let mut wrong = Vec::new();
    for n in 0..bytes.len() {
        match SaveFile::parse(&bytes[..n], *b"GT01") {
            Ok(_) => wrong.push(n),
            Err(SaveError::TooShort | SaveError::Length { .. }) => {}
            Err(_) => wrong.push(n),
        }
    }
    c.check(wrong.is_empty(), || format!("truncations accepted or refused oddly: {:?}", &wrong[..wrong.len().min(8)]));
    let (mut accepted, mut kinds) = (0, [0u32; 6]);
    for i in 0..bytes.len() * 8 {
        let mut b = bytes.clone();
        b[i / 8] ^= 1 << (i % 8);
        match SaveFile::parse(&b, *b"GT01") {
            Ok(_) => accepted += 1,
            Err(SaveError::BadMagic) => kinds[0] += 1,
            Err(SaveError::Format(_)) => kinds[1] += 1,
            Err(SaveError::Length { .. }) => kinds[2] += 1,
            Err(SaveError::Checksum) => kinds[3] += 1,
            Err(SaveError::OtherApp(_)) => kinds[4] += 1,
            Err(_) => kinds[5] += 1,
        }
    }
    // magic 32 bits, format 16, length 32: refused before the checksum; every other flip by the checksum
    c.check(accepted == 0 && kinds[0] == 32 && kinds[1] == 16 && kinds[2] == 32 && kinds[3] as usize == bytes.len() * 8 - 80, || format!("bit flips: {} accepted, {:?}", accepted, kinds));
    // the checks in order
    let fix = |mut b: Vec<u8>| {
        let n = b.len() - 4;
        let s = crc_ref(&b[..n]);
        b[n..].copy_from_slice(&le32(s));
        b
    };
    let mut other = bytes.clone();
    other[8..12].copy_from_slice(b"GT02");
    let other = fix(other);
    c.check(SaveFile::parse(&other, *b"GT01") == Err(SaveError::OtherApp(*b"GT02")), || String::from("another app"));
    let mut f2 = bytes.clone();
    f2[4] = 2;
    c.check(SaveFile::parse(&f2, *b"GT01") == Err(SaveError::Format(2)), || String::from("format 2"));
    let mut grown = bytes.clone();
    grown.push(0);
    c.check(matches!(SaveFile::parse(&grown, *b"GT01"), Err(SaveError::Length { .. })), || String::from("a byte more"));
    let mut table = bytes.clone();
    table[24 + 11] = 0x7f; // the first section's length: over 2 GB
    let table = fix(table);
    c.check(matches!(SaveFile::parse(&table, *b"GT01"), Err(SaveError::Malformed { section: [0, 0, 0, 0], .. })), || String::from("a section too long"));
    let mut res = bytes.clone();
    res[6] = 1;
    let res = fix(res);
    c.check(matches!(SaveFile::parse(&res, *b"GT01"), Err(SaveError::Malformed { at: 6, .. })), || String::from("reserved bytes"));
    let mut b = SaveBuilder::new(*b"GT01", 1);
    b.section(*b"AAAA", 1, |w| w.u8(1));
    b.section(*b"AAAB", 1, |w| w.u8(1));
    let mut dup = b.finish();
    dup[24 + 13 + 3] = b'A'; // the second tag like the first
    let dup = fix(dup);
    c.check(matches!(SaveFile::parse(&dup, *b"GT01"), Err(SaveError::Malformed { what, .. }) if what.contains("twice")), || String::from("a tag twice"));
    let mut tail = SaveBuilder::new(*b"GT01", 1).finish();
    tail.truncate(tail.len() - 4);
    tail.extend_from_slice(&[9, 9]);
    let n = tail.len() as u32 + 4;
    tail[20..24].copy_from_slice(&le32(n));
    let s = crc_ref(&tail);
    tail.extend_from_slice(&le32(s));
    c.check(matches!(SaveFile::parse(&tail, *b"GT01"), Err(SaveError::Malformed { what, .. }) if what.contains("after the last")), || String::from("bytes after the sections"));
    c.check(SaveFile::parse(b"JFSV", *b"GT01") == Err(SaveError::TooShort), || String::from("too short"));
    let mut magic = bytes.clone();
    magic[0] = b'X';
    c.check(SaveFile::parse(&magic, *b"GT01") == Err(SaveError::BadMagic), || String::from("magic"));
}

fn damage(c: &mut Ctx) {
    // random damage behind a checksum that fits: the container or the story's reader refuses, or reads a state;
    // never a panic.  A state that reads writes back to the same bytes
    let bytes = story_save();
    let mut r = Rng::new(77);
    let (mut container, mut refused, mut read, mut same) = (0u32, 0u32, 0u32, 0u32);
    for _ in 0..c.n(20_000) {
        let mut b = bytes.clone();
        for _ in 0..1 + r.below(4) {
            let i = 24 + r.below(b.len() - 28);
            b[i] = match r.below(3) {
                0 => r.next_u64() as u8,
                1 => b[i] ^ (1 << r.below(8)),
                _ => [0, 0xff, 0x7f, 0x80][r.below(4)],
            };
        }
        let n = b.len() - 4;
        let s = crc_ref(&b[..n]);
        b[n..].copy_from_slice(&le32(s));
        let Ok(f) = SaveFile::parse(&b, *b"GT01") else {
            container += 1;
            continue;
        };
        let Some(mut story) = quest_t::story() else { continue };
        let Some(sec) = f.section(STATE_TAG) else {
            container += 1;
            continue;
        };
        match story.read_state(&mut sec.reader(), sec.version) {
            Ok(()) => {
                read += 1;
                let mut w = Writer::new();
                story.write_state(&mut w);
                same += (w.buf == sec.data) as u32;
            }
            Err(_) => refused += 1,
        }
    }
    c.check(read == same && refused > 0 && read > 0, || format!("damaged saves: {} by the container, {} by the reader, {} read ({} the same bytes)", container, refused, read, same));
    // a story whose read was refused keeps its state
    let Some(mut story) = quest_t::story() else { return };
    let _ = story.apply(&Effects::parse("set behalten").unwrap_or_default());
    let before = story.state.clone();
    let r = story.read_state(&mut Reader::new(&[1, 0, 0, 0], STATE_TAG), STATE_VERSION);
    c.check(r.is_err() && story.state == before, || format!("refused read: {:?}", r));
    let r = story.read_state(&mut Reader::new(&[], STATE_TAG), 2);
    c.check(matches!(r, Err(SaveError::Malformed { .. })), || String::from("an unknown layout"));
    // flags out of order (written by hand)
    let mut w = Writer::new();
    w.u32(2);
    w.str("b");
    w.str("a");
    let r = story.read_state(&mut Reader::new(&w.buf, STATE_TAG), STATE_VERSION);
    c.check(matches!(r, Err(SaveError::Malformed { what, .. }) if what.contains("order")), || format!("out of order: {:?}", r));
}

fn same_bytes(c: &mut Ctx) {
    let a = story_save();
    let b = story_save();
    c.check(a == b, || String::from("two saves of one state"));
    // the same state reached in another order
    let (Some(mut s1), Some(mut s2)) = (quest_t::story(), quest_t::story()) else { return };
    let _ = s1.apply(&Effects::parse("set z; set a; counter y = 1; counter b = 2; start brief; start taschenuhr").unwrap_or_default());
    let _ = s2.apply(&Effects::parse("counter b = 2; set a; start brief; counter y = 1; set z; start taschenuhr").unwrap_or_default());
    let (mut w1, mut w2) = (Writer::new(), Writer::new());
    s1.write_state(&mut w1);
    s2.write_state(&mut w2);
    c.check(w1.buf == w2.buf, || String::from("another order, the same bytes"));
    // save, load, save: the same bytes
    let f = SaveFile::parse(&a, *b"GT01");
    let again = f.as_ref().ok().and_then(|f| {
        let mut s = quest_t::story()?;
        let sec = f.section(STATE_TAG)?;
        s.read_state(&mut sec.reader(), sec.version).ok()?;
        let app = f.section(*b"APP ")?.clone();
        let mut b = SaveBuilder::new(*b"GT01", 1);
        b.section(STATE_TAG, STATE_VERSION, |w| s.write_state(w));
        b.put(app);
        Some(b.finish())
    });
    c.check(again.as_ref() == Some(&a), || String::from("save, load, save"));
}

fn migration(c: &mut Ctx) {
    // version 1 of an app section: a score as u32; version 2: as u64, and a name
    let mut b = SaveBuilder::new(*b"GT01", 1);
    b.section(*b"APP ", 1, |w| w.u32(4711));
    let v1 = b.finish();
    let Ok(mut f) = SaveFile::parse(&v1, *b"GT01") else {
        c.check(false, || String::from("v1"));
        return;
    };
    let mut calls = 0;
    let r = f.migrate(2, &mut |f: &mut SaveFile| {
        calls += 1;
        let Some(s) = f.section_mut(*b"APP ") else { return Err(SaveError::Missing(*b"APP ")) };
        let old = s.reader().u32()?;
        let mut w = Writer::new();
        w.u64(old as u64);
        w.str("Kessler");
        *s = Section { tag: *b"APP ", version: 2, data: w.buf };
        f.version = 2;
        Ok(())
    });
    let mut b2 = SaveBuilder::new(*b"GT01", 2);
    b2.section(*b"APP ", 2, |w| {
        w.u64(4711);
        w.str("Kessler");
    });
    c.check(r.is_ok() && calls == 1 && f.to_bytes() == b2.finish(), || format!("migrated: {:?}", r));
    // a newer save is refused; a step that does not raise the version is refused
    let r = f.migrate(1, &mut |_: &mut SaveFile| Ok(()));
    c.check(r == Err(SaveError::TooNew { version: 2, current: 1 }), || format!("too new: {:?}", r));
    let Ok(mut f) = SaveFile::parse(&v1, *b"GT01") else { return };
    let r = f.migrate(3, &mut |_: &mut SaveFile| Ok(()));
    c.check(matches!(r, Err(SaveError::Migration(_))), || format!("a step that stays: {:?}", r));
    let r = f.migrate(1, &mut |_: &mut SaveFile| Err(SaveError::Checksum));
    c.check(r.is_ok(), || String::from("nothing to migrate"));
}

/// a component of the test: a door, open or shut
#[derive(Clone, Copy, Debug, PartialEq)]
struct Door {
    open: bool,
    angle: f64,
}

impl Persist for Door {
    fn write(&self, w: &mut Writer) {
        w.bool(self.open);
        w.f64(self.angle);
    }
    fn read(r: &mut Reader<'_>) -> Result<Door, SaveError> {
        Ok(Door { open: r.bool()?, angle: r.finite()? })
    }
}

/// the world as the content builds it: entities 10..15 with SaveIds, some with doors
fn content_world(order: &[u64]) -> World {
    let mut w = World::new();
    w.spawn_with((Pose::at(Vec3::new(9.0, 9.0, 9.0)),)); // scenery without a SaveId
    for &id in order {
        let e = w.spawn_with((SaveId(id), Pose::at(Vec3::new(id as f64, 0.0, 0.0))));
        if id % 2 == 0 {
            w.insert(e, Door { open: false, angle: 0.0 });
        }
    }
    w
}

fn save_world(w: &World) -> Vec<u8> {
    let mut b = SaveBuilder::new(*b"GT01", 1);
    b.section(*b"WRLD", 1, |out| {
        save::write_ids(w, out);
        save::write_column::<Pose>(w, out);
        save::write_column::<Door>(w, out);
    });
    b.finish()
}

fn world(c: &mut Ctx) {
    // the game ran: 11 picked up (despawned), 20 dropped (a new id), doors 10 and 12 open, 13 moved and turned
    let mut w = content_world(&[10, 11, 12, 13, 14]);
    let find = |w: &World, id: u64| w.column::<SaveId>().and_then(|col| col.iter().find(|(_, s)| s.0 == id).map(|(e, _)| e));
    if let Some(e) = find(&w, 11) {
        w.despawn(e);
    }
    let e20 = w.spawn_with((SaveId(20), Pose::at(Vec3::new(0.25, 1.0, -3.5))));
    w.insert(e20, Door { open: true, angle: 0.5 });
    for id in [10, 12] {
        if let Some(e) = find(&w, id) {
            w.insert(e, Door { open: true, angle: 1.25 });
        }
    }
    if let Some(e) = find(&w, 14) {
        w.remove::<Door>(e);
    }
    let turned = Transform { pos: Vec3::new(13.0, 0.5, -1.0), rot: Quat::from_yaw_pitch(0.3, 0.0), scale: [1.0, 2.0, 1.0] };
    if let Some(e) = find(&w, 13) {
        if let Some(mut p) = w.get_mut::<Pose>(e) {
            p.now = turned;
        }
    }
    let bytes = save_world(&w);
    // load into the content's world, its entities made in another order
    let mut fresh = content_world(&[14, 13, 12, 11, 10]);
    let loaded = SaveFile::parse(&bytes, *b"GT01").and_then(|f| {
        let sec = f.need(*b"WRLD")?;
        let mut r = sec.reader();
        let ids = save::read_ids(&mut r)?;
        let poses = save::read_column::<Pose>(&mut r)?;
        let doors = save::read_column::<Door>(&mut r)?;
        r.end()?;
        let map = save::apply_ids(&mut fresh, &ids);
        save::apply_column(&mut fresh, &map, poses);
        save::apply_column(&mut fresh, &map, doors);
        Ok(map.len())
    });
    let ids: Vec<u64> = {
        let mut v: Vec<u64> = fresh.column::<SaveId>().map_or(Vec::new(), |c| c.values().iter().map(|s| s.0).collect());
        v.sort_unstable();
        v
    };
    let door = |id| find(&fresh, id).and_then(|e| fresh.get::<Door>(e).copied());
    let pose = |id| find(&fresh, id).and_then(|e| fresh.get::<Pose>(e).copied());
    let ok = loaded == Ok(5)
        && ids == [10, 12, 13, 14, 20]
        && door(10) == Some(Door { open: true, angle: 1.25 })
        && door(12) == Some(Door { open: true, angle: 1.25 })
        && door(14).is_none()
        && door(20) == Some(Door { open: true, angle: 0.5 })
        && pose(13).is_some_and(|p| p.now == turned && p.prev == turned)
        && pose(20).is_some_and(|p| p.now.pos == Vec3::new(0.25, 1.0, -3.5))
        && fresh.len() == 6;
    c.check(ok, || format!("loaded world: {:?} ids {:?} doors {:?} {:?} {:?}", loaded, ids, door(10), door(14), door(20)));
    c.check(save_world(&fresh) == bytes, || String::from("the loaded world saves to the same bytes"));
    // a column out of order is refused before anything changes
    let mut out = Writer::new();
    out.u32(2);
    out.u64(5);
    out.u64(3);
    c.check(matches!(save::read_ids(&mut Reader::new(&out.buf, *b"WRLD")), Err(SaveError::Malformed { .. })), || String::from("ids out of order"));
    // a pose with a NaN is refused
    let mut out = Writer::new();
    out.u32(1);
    out.u64(1);
    Transform::IDENTITY.write(&mut out);
    let nan_at = 12;
    out.buf[nan_at..nan_at + 8].copy_from_slice(&f64::NAN.to_bits().to_le_bytes());
    c.check(matches!(save::read_column::<Pose>(&mut Reader::new(&out.buf, *b"WRLD")), Err(SaveError::Malformed { .. })), || String::from("a NaN position"));
}
