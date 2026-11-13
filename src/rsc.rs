//! RAGE RSC7 resource container (GTA V legacy / FiveM). Layout per CodeWalker.
use std::io::Read;

pub struct Rsc {
    pub version: u32,
    pub sys_flags: u32,
    pub gfx_flags: u32,
    pub sys: Vec<u8>,
    pub gfx: Vec<u8>,
}

pub fn size_from_flags(f: u32) -> usize {
    let s = ((f >> 27) & 1)
        + (((f >> 26) & 1) << 1)
        + (((f >> 25) & 1) << 2)
        + (((f >> 24) & 1) << 3)
        + (((f >> 17) & 0x7F) << 4)
        + (((f >> 11) & 0x3F) << 5)
        + (((f >> 7) & 0xF) << 6)
        + (((f >> 5) & 0x3) << 7)
        + (((f >> 4) & 0x1) << 8);
    ((0x200u32 << (f & 0xF)) as usize) * s as usize
}

impl Rsc {
    pub fn load(b: &[u8]) -> Result<Rsc, String> {
        if b.len() < 16 {
            return Err("file too small".into());
        }
        let u = |o: usize| u32::from_le_bytes(b[o..o + 4].try_into().unwrap());
        match u(0) {
            0x37435352 => {}
            0x38435352 => return Err("RSC8 (GTA V Enhanced / gen9) is not supported".into()),
            _ => return Err("not a RSC7 resource (encrypted or wrong file type)".into()),
        }
        let (version, sf, gf) = (u(4), u(8), u(12));
        let mut d = Vec::new();
        if flate2::read::DeflateDecoder::new(&b[16..]).read_to_end(&mut d).is_err() {
            d.clear();
            if flate2::read::ZlibDecoder::new(&b[16..]).read_to_end(&mut d).is_err() {
                d = b[16..].to_vec(); // shortcut: assume stored uncompressed if both inflaters fail
            }
        }
        let ss = size_from_flags(sf).min(d.len());
        let gfx = d.split_off(ss);
        Ok(Rsc { version, sys_flags: sf, gfx_flags: gf, sys: d, gfx })
    }

    pub fn bytes(&self, p: u64, len: usize) -> Option<&[u8]> {
        if p >> 32 != 0 {
            return None;
        }
        let off = (p & 0x0FFF_FFFF) as usize;
        let mem = match (p >> 28) & 0xF {
            5 => &self.sys,
            6 => &self.gfx,
            _ => return None,
        };
        mem.get(off..off.checked_add(len)?)
    }
    pub fn u8(&self, p: u64) -> u8 {
        self.bytes(p, 1).map_or(0, |b| b[0])
    }
    pub fn u16(&self, p: u64) -> u16 {
        self.bytes(p, 2).map_or(0, |b| u16::from_le_bytes([b[0], b[1]]))
    }
    pub fn i16(&self, p: u64) -> i16 {
        self.u16(p) as i16
    }
    pub fn u32(&self, p: u64) -> u32 {
        self.bytes(p, 4).map_or(0, |b| u32::from_le_bytes(b.try_into().unwrap()))
    }
    pub fn u64(&self, p: u64) -> u64 {
        self.bytes(p, 8).map_or(0, |b| u64::from_le_bytes(b.try_into().unwrap()))
    }
    pub fn f32(&self, p: u64) -> f32 {
        f32::from_bits(self.u32(p))
    }
    pub fn vec3(&self, p: u64) -> [f32; 3] {
        [self.f32(p), self.f32(p + 4), self.f32(p + 8)]
    }
    pub fn cstr(&self, p: u64) -> String {
        let mut s = Vec::new();
        for i in 0..256 {
            match self.bytes(p + i, 1) {
                Some([0]) | None => break,
                Some(b) => s.push(b[0]),
            }
        }
        String::from_utf8_lossy(&s).into_owned()
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn flags() {
        // base 0x200<<1 = 0x400, one page of *16 => 0x4000
        assert_eq!(super::size_from_flags((1 << 17) | 1), 0x4000);
        assert_eq!(super::size_from_flags(1 << 27), 0x200);
    }
}
