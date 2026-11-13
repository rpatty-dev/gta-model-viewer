//! FiveM-safe texture optimisation.
//!
//! Oversized textures lose their largest mip levels. No pixel is re-encoded, so the mips that
//! remain are the author's originals. Only graphics memory is re-laid out (using CodeWalker's
//! page packing so the game can stream it); system memory stays byte-identical except for the
//! texture size fields and pointers into graphics memory. A file with any graphics reference this
//! walker does not recognise is refused instead of guessed at, and every result is re-parsed and
//! compared against the original before it is returned.
use crate::gta;
use crate::rsc::{Rsc, size_from_flags};
use std::collections::{HashMap, HashSet};
use std::io::Write;

const SYS: u64 = 0x5000_0000;
const GFX: u64 = 0x6000_0000;
const MAX: u64 = 4096;
const ALIGN: usize = 16;
const LIVERY_KEYS: [&str; 3] = ["livery", "sign", "lvr"];

pub struct Options {
    /// Largest allowed texture edge in pixels.
    pub max_size: u32,
    /// Leave livery / sign textures at full resolution.
    pub keep_liveries: bool,
}

#[derive(Debug)]
pub struct Change {
    pub name: String,
    pub to: (u32, u32),
}

#[derive(Debug, Default)]
pub struct Report {
    pub before: usize,
    pub after: usize,
    pub changes: Vec<Change>,
    pub liveries_kept: usize,
}

struct Tex {
    at: u64,
    name: String,
    w: u32,
    h: u32,
    stride: u32,
    levels: u32,
    data: u64,
    len: usize,
}

#[derive(Default)]
struct Walk {
    fields: HashMap<u64, u64>, // pointer field address -> graphics target
    ranges: Vec<(u64, usize)>,
    texs: Vec<Tex>,
    seen: HashSet<u64>,
}

impl Walk {
    fn gfx(&mut self, r: &Rsc, field: u64, len: usize) {
        let t = r.u64(field);
        // buffers living in system memory stay where they are, untouched
        if t >> 28 == 6 && len > 0 {
            self.fields.insert(field, t);
            self.ranges.push((t, len));
        }
    }

    fn txd(&mut self, r: &Rsc, t: u64) {
        if t == 0 || !self.seen.insert(t) {
            return;
        }
        let (tp, n) = (r.u64(t + 0x30), r.u16(t + 0x38) as u64);
        for i in 0..n.min(MAX) {
            let x = r.u64(tp + 8 * i);
            if x == 0 || !self.seen.insert(x) {
                continue;
            }
            let (w, h, stride, levels) =
                (r.u16(x + 0x50) as u32, r.u16(x + 0x52) as u32, r.u16(x + 0x56) as u32, r.u8(x + 0x5D) as u32);
            // CodeWalker's legacy size rule: stride * height, quartered per mip
            let len = (0..levels).map(|l| (stride as usize * h as usize) >> (2 * l)).sum();
            self.gfx(r, x + 0x70, len);
            if r.u16(x + 0x54) == 1 && r.u64(x + 0x70) >> 28 == 6 {
                let name = r.cstr(r.u64(x + 0x28)).to_ascii_lowercase();
                self.texs.push(Tex { at: x, name, w, h, stride, levels, data: r.u64(x + 0x70), len });
            }
        }
    }

    fn drawable(&mut self, r: &Rsc, d: u64) {
        if d == 0 || !self.seen.insert(d) {
            return;
        }
        let sg = r.u64(d + 0x10);
        if sg != 0 {
            self.txd(r, r.u64(sg + 8));
        }
        for l in 0..4 {
            let lp = r.u64(d + 0x50 + 8 * l);
            if lp == 0 {
                continue;
            }
            let (list, cnt) = (r.u64(lp), r.u16(lp + 8) as u64);
            for mi in 0..cnt.min(MAX) {
                let m = r.u64(list + 8 * mi);
                if m == 0 || !self.seen.insert(m) {
                    continue;
                }
                let (gp, gc) = (r.u64(m + 8), r.u16(m + 0x10) as u64);
                for gi in 0..gc.min(MAX) {
                    self.geometry(r, r.u64(gp + 8 * gi));
                }
            }
        }
    }

    fn geometry(&mut self, r: &Rsc, g: u64) {
        if g == 0 || !self.seen.insert(g) {
            return;
        }
        let (vb, ib) = (r.u64(g + 0x18), r.u64(g + 0x38));
        let vlen = r.u16(vb + 8) as usize * r.u32(vb + 0x18) as usize;
        self.gfx(r, g + 0x78, vlen);
        if vb != 0 && self.seen.insert(vb) {
            self.gfx(r, vb + 0x10, vlen);
            self.gfx(r, vb + 0x20, vlen);
        }
        if ib != 0 && self.seen.insert(ib) {
            self.gfx(r, ib + 0x10, r.u32(ib + 8) as usize * 2);
        }
    }

    fn fragment(&mut self, r: &Rsc) {
        self.drawable(r, r.u64(SYS + 0x30));
        let (arr, n) = (r.u64(SYS + 0x38), r.u32(SYS + 0x48) as u64);
        for i in 0..n.min(MAX) {
            self.drawable(r, r.u64(arr + 8 * i));
        }
        self.drawable(r, r.u64(SYS + 0xF8)); // cloth
        let plg = r.u64(SYS + 0xF0);
        if plg == 0 {
            return;
        }
        for k in 0..3 {
            let lod = r.u64(plg + 0x10 + 8 * k);
            if lod == 0 {
                continue;
            }
            let (cp, cn) = (r.u64(lod + 0xD0), r.u8(lod + 0x11D) as u64);
            for i in 0..cn {
                let c = r.u64(cp + 8 * i);
                if c != 0 {
                    self.drawable(r, r.u64(c + 0xA0));
                    self.drawable(r, r.u64(c + 0xA8));
                }
            }
        }
    }
}

/// Page counts per size class (5 classes, CodeWalker layout) plus the 4 tiny-page bits.
fn page_count(flags: u32) -> u32 {
    ((flags >> 17) & 0x7F)
        + ((flags >> 11) & 0x3F)
        + ((flags >> 7) & 0xF)
        + ((flags >> 5) & 0x3)
        + ((flags >> 4) & 0x1)
        + ((flags >> 24) & 0xF).count_ones()
}

/// CodeWalker `ResourceBuilder.AssignPositions2` for graphics memory: returns block offsets,
/// the page flags value and the number of pages.
fn layout(lens: &[usize], max_pages: u32) -> Result<(Vec<usize>, u32, u32), String> {
    let max_block = lens.iter().copied().max().unwrap_or(0) as u64;
    let min_block = lens.iter().copied().min().unwrap_or(0) as u64;
    let mut shift = 0u32;
    let mut base = 0x2000u64;
    while (base < min_block || base * 16 < max_block) && shift < 0xF {
        shift += 1;
        base = 0x2000 << shift;
    }
    if base * 16 < max_block {
        return Err("a graphics block is too large to page".into());
    }
    let mut order: Vec<usize> = (0..lens.len()).collect();
    order.sort_by_key(|&i| std::cmp::Reverse(lens[i]));
    loop {
        let mut pages: [Vec<u64>; 5] = Default::default();
        let mut place = vec![(0usize, 0usize, 0u64); lens.len()];
        let mut largest = 0;
        let mut size = base;
        while size < max_block {
            largest += 1;
            size *= 2;
        }
        for (n, &bi) in order.iter().enumerate() {
            let len = lens[bi] as u64;
            if n == 0 {
                pages[largest].push(len);
                place[bi] = (largest, 0, 0);
                continue;
            }
            let (mut ci, mut cs) = (0, base);
            while len > cs && ci < largest {
                ci += 1;
                cs *= 2;
            }
            let mut found = false;
            let (mut ti, mut ts) = (ci, cs);
            'search: while ti <= largest {
                for (p, used) in pages[ti].iter_mut().enumerate() {
                    let o = used.div_ceil(ALIGN as u64) * ALIGN as u64;
                    if o + len <= ts {
                        *used = o + len;
                        place[bi] = (ti, p, o);
                        found = true;
                        break 'search;
                    }
                }
                ti += 1;
                ts *= 2;
            }
            if !found {
                place[bi] = (ci, pages[ci].len(), 0);
                pages[ci].push(len);
            }
        }
        let counts: Vec<u32> = pages.iter().map(|p| p.len() as u32).collect();
        let total: u32 = counts.iter().sum();
        let fits = total <= max_pages
            && counts[0] <= 0x7F
            && counts[1] <= 0x3F
            && counts[2] <= 0xF
            && counts[3] <= 0x3
            && counts[4] <= 0x1;
        if fits {
            let mut class_off = [0u64; 5];
            let mut off = 0u64;
            for i in (0..5).rev() {
                class_off[i] = off;
                off += (base << i) * counts[i] as u64;
            }
            let offsets = place.iter().map(|&(c, p, o)| (class_off[c] + (base << c) * p as u64 + o) as usize).collect();
            let flags = shift
                | (counts[4] & 1) << 4
                | (counts[3] & 3) << 5
                | (counts[2] & 0xF) << 7
                | (counts[1] & 0x3F) << 11
                | (counts[0] & 0x7F) << 17;
            return Ok((offsets, flags, total));
        }
        if shift >= 0xF {
            return Err("unable to pack graphics pages".into());
        }
        shift += 1;
        base = 0x2000 << shift;
    }
}

/// Returns `Ok(None)` when nothing needs optimising.
pub fn optimise(file_name: &str, bytes: &[u8], opt: &Options) -> Result<Option<(Vec<u8>, Report)>, String> {
    let original = gta::load(file_name, bytes)?; // also rejects gen9 / unknown types
    let r = Rsc::load(bytes)?;
    let ext = file_name.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    let mut w = Walk::default();
    match ext.as_str() {
        "ytd" => w.txd(&r, SYS),
        "ydr" => w.drawable(&r, SYS),
        "yft" => w.fragment(&r),
        "ydd" => {
            let (dp, n) = (r.u64(SYS + 0x30), r.u16(SYS + 0x38) as u64);
            for i in 0..n.min(MAX) {
                w.drawable(&r, r.u64(dp + 8 * i));
            }
        }
        _ => return Err(format!("cannot optimise .{ext}")),
    }

    // every graphics pointer in system memory must be one we understand
    for (i, c) in r.sys.as_chunks::<8>().0.iter().enumerate() {
        let v = u64::from_le_bytes(*c);
        if v >> 28 == 6 && ((v & 0x0FFF_FFFF) as usize) < r.gfx.len() && !w.fields.contains_key(&(SYS + 8 * i as u64)) {
            return Err(format!("unrecognised graphics reference at 0x{:X}; left untouched", SYS + 8 * i as u64));
        }
    }
    if w.ranges.iter().any(|&(t, len)| (t & 0x0FFF_FFFF) as usize + len > r.gfx.len()) {
        return Err("graphics reference out of range; left untouched".into());
    }

    // merge overlapping ranges into blocks
    let mut ranges = w.ranges.clone();
    ranges.sort_unstable();
    let mut blocks: Vec<(u64, u64)> = vec![];
    for (t, len) in ranges {
        let end = t + len as u64;
        match blocks.last_mut() {
            Some(b) if t < b.1 => b.1 = b.1.max(end),
            _ => blocks.push((t, end)),
        }
    }
    let find = |t: u64| blocks.partition_point(|b| b.0 <= t) - 1;
    let src = |b: (u64, u64)| &r.gfx[(b.0 & 0x0FFF_FFFF) as usize..(b.1 & 0x0FFF_FFFF) as usize];
    let mut data: Vec<Vec<u8>> = blocks.iter().map(|&b| src(b).to_vec()).collect();

    let mut sys = r.sys.clone();
    let put16 = |sys: &mut [u8], at: u64, v: u16| {
        let o = (at - SYS) as usize;
        sys[o..o + 2].copy_from_slice(&v.to_le_bytes());
    };
    let mut report = Report { before: bytes.len(), ..Default::default() };
    for t in &w.texs {
        let mut k = 0;
        while (t.w.max(t.h) >> k) > opt.max_size && k + 1 < t.levels && (t.w.min(t.h) >> (k + 1)) >= 4 {
            k += 1;
        }
        if k == 0 {
            continue;
        }
        if opt.keep_liveries && LIVERY_KEYS.iter().any(|key| t.name.contains(key)) {
            report.liveries_kept += 1;
            continue;
        }
        let bi = find(t.data);
        if blocks[bi] != (t.data, t.data + t.len as u64) {
            continue; // texture shares memory with something else: leave it alone
        }
        let skip: usize = (0..k).map(|l| (t.stride as usize * t.h as usize) >> (2 * l)).sum();
        data[bi] = src(blocks[bi])[skip..].to_vec();
        put16(&mut sys, t.at + 0x50, (t.w >> k) as u16);
        put16(&mut sys, t.at + 0x52, (t.h >> k) as u16);
        put16(&mut sys, t.at + 0x56, (t.stride >> k) as u16);
        sys[(t.at + 0x5D - SYS) as usize] = (t.levels - k) as u8;
        report.changes.push(Change { name: t.name.clone(), to: (t.w >> k, t.h >> k) });
    }
    if report.changes.is_empty() {
        return Ok(None);
    }

    // re-layout graphics memory and repoint every field into it
    let old_pages = page_count(r.gfx_flags);
    let lens: Vec<usize> = data.iter().map(Vec::len).collect();
    let (offsets, flags, pages) = layout(&lens, old_pages)?;
    let gfx_size = size_from_flags(flags);
    let mut gfx = vec![0u8; gfx_size];
    for (d, &o) in data.iter().zip(&offsets) {
        gfx[o..o + d.len()].copy_from_slice(d);
    }
    for (&field, &target) in &w.fields {
        let bi = find(target);
        let new = GFX + offsets[bi] as u64 + (target - blocks[bi].0);
        let o = (field - SYS) as usize;
        sys[o..o + 8].copy_from_slice(&new.to_le_bytes());
    }
    let pages_info = r.u64(SYS + 8);
    if pages_info >> 28 == 5 && r.u8(pages_info + 9) as u32 == old_pages {
        sys[(pages_info + 9 - SYS) as usize] = pages as u8;
    }

    let mut enc = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::best());
    enc.write_all(&sys).and_then(|_| enc.write_all(&gfx)).map_err(|e| e.to_string())?;
    let body = enc.finish().map_err(|e| e.to_string())?;
    let mut out = Vec::with_capacity(16 + body.len());
    for v in [0x37435352, r.version, r.sys_flags, (r.gfx_flags & 0xF000_0000) | flags] {
        out.extend_from_slice(&v.to_le_bytes());
    }
    out.extend_from_slice(&body);

    verify(&original, &gta::load(file_name, &out)?, &report)?;
    report.after = out.len();
    Ok(Some((out, report)))
}

/// Geometry must be bit-identical and every texture present, decodable, at the expected size.
fn verify(a: &gta::Asset, b: &gta::Asset, report: &Report) -> Result<(), String> {
    let fail = |what: &str| Err(format!("verification failed ({what}); nothing written"));
    if a.drawables.len() != b.drawables.len() || a.textures.len() != b.textures.len() {
        return fail("asset count");
    }
    for (da, db) in a.drawables.iter().zip(&b.drawables) {
        for (la, lb) in da.lods.iter().zip(&db.lods) {
            if la.len() != lb.len()
                || la.iter().zip(lb).any(|(x, y)| x.verts != y.verts || x.idx != y.idx || x.tex != y.tex)
            {
                return fail("geometry");
            }
        }
    }
    let changed: HashMap<&str, (u32, u32)> = report.changes.iter().map(|c| (c.name.as_str(), c.to)).collect();
    // the parser collects textures in parallel; compare by name
    let mut ta: Vec<_> = a.textures.iter().collect();
    let mut tb: Vec<_> = b.textures.iter().collect();
    ta.sort_by(|x, y| x.name.cmp(&y.name).then(x.w.cmp(&y.w)));
    tb.sort_by(|x, y| x.name.cmp(&y.name).then(x.w.cmp(&y.w)));
    for (x, y) in ta.iter().zip(&tb) {
        let want = changed.get(x.name.as_str()).copied().unwrap_or((x.w, x.h));
        if x.name != y.name || (y.w, y.h) != want || y.rgba.len() != (want.0 * want.1 * 4) as usize {
            return fail(&format!("texture {}", x.name));
        }
        if !changed.contains_key(x.name.as_str()) && x.rgba != y.rgba {
            return fail(&format!("texture {} changed", x.name));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout_packs_into_valid_pages() {
        let lens = [0x30000, 0x1000, 0x800, 0x20, 0x20000];
        let (offs, flags, pages) = layout(&lens, 128).unwrap();
        let size = size_from_flags(flags);
        assert_eq!(page_count(flags), pages);
        for (i, (&o, &l)) in offs.iter().zip(&lens).enumerate() {
            assert!(o + l <= size, "block {i} out of bounds");
            assert_eq!(o % ALIGN, 0);
            for (j, (&o2, &l2)) in offs.iter().zip(&lens).enumerate() {
                assert!(i == j || o + l <= o2 || o2 + l2 <= o, "blocks {i} and {j} overlap");
            }
        }
    }

    /// Set GTAV_SAMPLE_YTD / GTAV_SAMPLE_YFT to real files to run the end-to-end round trip.
    #[test]
    fn round_trip_real_files() {
        for var in ["GTAV_SAMPLE_YTD", "GTAV_SAMPLE_YFT", "GTAV_SAMPLE_YDR"] {
            let Ok(path) = std::env::var(var) else { continue };
            let bytes = std::fs::read(&path).unwrap();
            let name = std::path::Path::new(&path).file_name().unwrap().to_string_lossy().into_owned();
            match optimise(&name, &bytes, &Options { max_size: 512, keep_liveries: true }) {
                Ok(Some((out, rep))) => {
                    assert!(out.len() < bytes.len(), "{name} did not shrink");
                    eprintln!("{name}: {} -> {} bytes, {} textures resized", rep.before, rep.after, rep.changes.len());
                }
                Ok(None) => eprintln!("{name}: nothing to optimise"),
                Err(e) => panic!("{name}: {e}"),
            }
        }
    }
}
