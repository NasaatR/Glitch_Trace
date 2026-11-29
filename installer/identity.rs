//! Read-only PE/PiPL identity check. Never load or execute a candidate AEX.
fn u16_at(b: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(
        b.get(at..at.checked_add(2)?)?.try_into().ok()?,
    ))
}
fn u32_at(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(
        b.get(at..at.checked_add(4)?)?.try_into().ok()?,
    ))
}
fn pipl_matches(b: &[u8]) -> bool {
    fn parse(b: &[u8]) -> Option<bool> {
        if b.get(..2)? != [1, 0] {
            return Some(false);
        }
        let count = u32_at(b, 6)? as usize;
        if count > b.len() / 16 {
            return None;
        }
        let mut pos = 10usize;
        let mut matched = false;
        for _ in 0..count {
            let head = b.get(pos..pos.checked_add(16)?)?;
            let len = u32_at(head, 12)? as usize;
            pos = pos.checked_add(16)?;
            let data = b.get(pos..pos.checked_add(len)?)?;
            if &head[..8] == b"MIB8ANMe" {
                let n = *data.first()? as usize;
                if data.get(1..1 + n)? != b"Nasaat GlitchTrace" {
                    return Some(false);
                }
                matched = true;
            }
            pos = pos.checked_add(len)?;
        }
        Some(matched)
    }
    parse(b) == Some(true)
}
struct Pe<'a> {
    b: &'a [u8],
    sections: Vec<(usize, usize, usize)>,
    resource: usize,
}
impl Pe<'_> {
    fn offset(&self, rva: usize) -> Option<usize> {
        for &(va, size, raw) in &self.sections {
            let relative = rva.checked_sub(va);
            if let Some(relative) = relative.filter(|n| *n < size) {
                let offset = raw.checked_add(relative)?;
                if offset < self.b.len() {
                    return Some(offset);
                }
            }
        }
        None
    }
    fn walk(&self, relative: usize, depth: u8) -> Option<bool> {
        if depth > 2 {
            return None;
        }
        let dir = self.resource.checked_add(relative)?;
        let count = usize::from(u16_at(self.b, dir + 12)?) + usize::from(u16_at(self.b, dir + 14)?);
        if count > self.b.len() / 8 {
            return None;
        }
        for i in 0..count {
            let at = dir.checked_add(16)?.checked_add(i.checked_mul(8)?)?;
            let name = u32_at(self.b, at)?;
            let child = u32_at(self.b, at + 4)?;
            if depth == 0 {
                if name & 0x8000_0000 == 0 {
                    continue;
                }
                let pos = self.resource.checked_add((name & 0x7fff_ffff) as usize)?;
                let n = u16_at(self.b, pos)? as usize;
                let raw = self
                    .b
                    .get(pos + 2..(pos + 2).checked_add(n.checked_mul(2)?)?)?;
                if raw != b"P\0i\0P\0L\0" && raw != b"P\0I\0P\0L\0" {
                    continue;
                }
            }
            if child & 0x8000_0000 != 0 {
                if self.walk((child & 0x7fff_ffff) as usize, depth + 1)? {
                    return Some(true);
                }
            } else if depth == 2 {
                let leaf = self.resource.checked_add(child as usize)?;
                let offset = self.offset(u32_at(self.b, leaf)? as usize)?;
                let length = u32_at(self.b, leaf + 4)? as usize;
                if pipl_matches(self.b.get(offset..offset.checked_add(length)?)?) {
                    return Some(true);
                }
            }
        }
        Some(false)
    }
}
pub fn is_glitchtrace(b: &[u8]) -> bool {
    fn parse(b: &[u8]) -> Option<bool> {
        if b.get(..2)? != b"MZ" {
            return Some(false);
        }
        let pe = u32_at(b, 0x3c)? as usize;
        if b.get(pe..pe.checked_add(4)?)? != b"PE\0\0"
            || u16_at(b, pe + 4)? != 0x8664
            || u16_at(b, pe + 22)? & 0x2000 == 0
        {
            return Some(false);
        }
        let opt = pe.checked_add(24)?;
        if u16_at(b, opt)? != 0x20b {
            return Some(false);
        }
        let n = u16_at(b, pe + 6)? as usize;
        let table = opt.checked_add(u16_at(b, pe + 20)? as usize)?;
        let mut parser = Pe {
            b,
            sections: Vec::new(),
            resource: 0,
        };
        if n > b.len() / 40 {
            return None;
        }
        for i in 0..n {
            let at = table.checked_add(i.checked_mul(40)?)?;
            parser.sections.push((
                u32_at(b, at + 12)? as usize,
                u32_at(b, at + 16)? as usize,
                u32_at(b, at + 20)? as usize,
            ));
        }
        parser.resource = parser.offset(u32_at(b, opt + 128)? as usize)?;
        parser.walk(0, 0)
    }
    parse(b) == Some(true)
}
#[cfg(test)]
pub fn fixture() -> Vec<u8> {
    let pipl = include_bytes!("../tests/fixtures/preview1.pipl");
    let mut b = vec![0u8; 0x280 + pipl.len()];
    fn w16(b: &mut [u8], at: usize, n: u16) {
        b[at..at + 2].copy_from_slice(&n.to_le_bytes());
    }
    fn w32(b: &mut [u8], at: usize, n: u32) {
        b[at..at + 4].copy_from_slice(&n.to_le_bytes());
    }
    b[..2].copy_from_slice(b"MZ");
    w32(&mut b, 0x3c, 0x80);
    b[0x80..0x84].copy_from_slice(b"PE\0\0");
    w16(&mut b, 0x84, 0x8664);
    w16(&mut b, 0x86, 1);
    w16(&mut b, 0x94, 240);
    w16(&mut b, 0x96, 0x2000);
    w16(&mut b, 0x98, 0x20b);
    w32(&mut b, 0x98 + 128, 0x1000);
    w32(&mut b, 0x188 + 12, 0x1000);
    w32(&mut b, 0x188 + 16, 0x1000);
    w32(&mut b, 0x188 + 20, 0x200);
    w16(&mut b, 0x200 + 12, 1);
    w32(&mut b, 0x210, 0x8000_0070);
    w32(&mut b, 0x214, 0x8000_0020);
    w16(&mut b, 0x220 + 14, 1);
    w32(&mut b, 0x230, 16000);
    w32(&mut b, 0x234, 0x8000_0040);
    w16(&mut b, 0x240 + 14, 1);
    w32(&mut b, 0x250, 1033);
    w32(&mut b, 0x254, 0x60);
    w32(&mut b, 0x260, 0x1080);
    w32(&mut b, 0x264, pipl.len() as u32);
    w16(&mut b, 0x270, 4);
    b[0x272..0x27a].copy_from_slice(b"P\0i\0P\0L\0");
    b[0x280..].copy_from_slice(pipl);
    b
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_identity_and_truncated_or_unrelated_files() {
        let b = fixture();
        assert!(is_glitchtrace(&b));
        for n in [0, 1, 64, 128, 512, b.len() - 1] {
            assert!(!is_glitchtrace(&b[..n]));
        }
        let mut other = b.clone();
        let start = other
            .windows(18)
            .position(|v| v == b"Nasaat GlitchTrace")
            .unwrap();
        other[start] = b'X';
        assert!(!is_glitchtrace(&other));
        let mut cycle = b;
        cycle[0x254..0x258].copy_from_slice(&0x8000_0020u32.to_le_bytes());
        assert!(!is_glitchtrace(&cycle));
    }
}
