//! Read the official WorldCover 2021 COG's byte-class tiles with HTTP ranges.
use crate::maps::{cache, get_range, moved};
use flate2::read::ZlibDecoder;
use glam::vec2;
use std::{
    collections::{BTreeSet, HashMap},
    fs,
    io::Read,
};

const BLOCK: usize = 1024;
const GRID: usize = 36000;
const ACROSS: usize = GRID.div_ceil(BLOCK);
type Origin = (i32, i32);
type Key = (Origin, usize);

#[derive(Default)]
pub struct Cover(HashMap<Key, Vec<u8>>);

fn pixel((lat, lon): (f64, f64)) -> (Key, usize) {
    let lon = (lon + 180.).rem_euclid(360.) - 180.;
    let (south, west) = ((lat / 3.).floor() as i32 * 3, (lon / 3.).floor() as i32 * 3);
    let row = (((south as f64 + 3. - lat) * 12000.) as usize).min(GRID - 1);
    let col = (((lon - west as f64) * 12000.) as usize).min(GRID - 1);
    (
        ((south, west), row / BLOCK * ACROSS + col / BLOCK),
        row % BLOCK * BLOCK + col % BLOCK,
    )
}

fn cog_name((south, west): Origin) -> String {
    let ns = if south < 0 { 'S' } else { 'N' };
    let ew = if west < 0 { 'W' } else { 'E' };
    format!("{ns}{:02}{ew}{:03}", south.abs(), west.abs())
}

fn range(url: &str, first: usize, count: usize) -> Option<Vec<u8>> {
    if count == 0 || count > 2 * BLOCK * BLOCK {
        return None;
    }
    let bytes = get_range(
        url,
        Some(&format!("{first}-{}", first.checked_add(count - 1)?)),
    )
    .ok()?;
    (bytes.len() == count).then_some(bytes)
}

fn block_ranges(data: &[u8]) -> Option<(usize, usize)> {
    if data.get(..4)? != b"II*\0" {
        return None;
    }
    let short = |i: usize| Some(u16::from_le_bytes(data.get(i..i + 2)?.try_into().ok()?) as usize);
    let long = |i: usize| Some(u32::from_le_bytes(data.get(i..i + 4)?.try_into().ok()?) as usize);
    let ifd = long(4)?;
    let mut fields = HashMap::new();
    for i in 0..short(ifd)? {
        let tag = ifd + 2 + i * 12;
        fields.insert(short(tag)?, (long(tag + 4)?, long(tag + 8)?));
    }
    for (tag, value) in [
        (256, GRID),
        (257, GRID),
        (258, 8),
        (259, 8),
        (317, 1),
        (322, BLOCK),
        (323, BLOCK),
    ] {
        if fields.get(&tag) != Some(&(1, value)) {
            return None;
        }
    }
    let (n, offsets) = *fields.get(&324)?;
    let (m, counts) = *fields.get(&325)?;
    (n == ACROSS * ACROSS && n == m).then_some((offsets, counts))
}

fn fetch_block(url: &str, info: (&[u8], usize, usize), index: usize) -> Option<Vec<u8>> {
    let (data, offsets, counts) = info;
    let read = |base: usize| -> Option<usize> {
        let from = base + index * 4;
        Some(u32::from_le_bytes(data.get(from..from + 4)?.try_into().ok()?) as usize)
    };
    range(url, read(offsets)?, read(counts)?)
}

impl Cover {
    pub fn load(center: (f64, f64)) -> Self {
        let keys: BTreeSet<_> = (-2..=2)
            .flat_map(|y| {
                (-2..=2)
                    .map(move |x| pixel(moved(center, vec2(x as f32 * 465., y as f32 * 465.))).0)
            })
            .collect();
        let root = cache();
        let mut headers = HashMap::new();
        let mut cover = Self::default();
        for (origin, index) in keys {
            let name = cog_name(origin);
            let path = root
                .as_ref()
                .map(|p| p.join(format!("worldcover-2021-{name}-{index}.z")));
            let url = format!(
                "https://esa-worldcover.s3.eu-central-1.amazonaws.com/v200/2021/map/ESA_WorldCover_10m_2021_v200_{name}_Map.tif"
            );
            let inflate = |bytes: &[u8]| -> Option<Vec<u8>> {
                let mut decoded = Vec::new();
                ZlibDecoder::new(bytes)
                    .take((BLOCK * BLOCK + 1) as u64)
                    .read_to_end(&mut decoded)
                    .ok()?;
                (decoded.len() == BLOCK * BLOCK).then_some(decoded)
            };
            let cached = path
                .as_ref()
                .and_then(|p| fs::read(p).ok())
                .and_then(|b| inflate(&b));
            let decoded = cached.or_else(|| {
                let header = headers
                    .entry(origin)
                    .or_insert_with(|| range(&url, 0, 32768))
                    .as_ref()?;
                let (offsets, counts) = block_ranges(header)?;
                let bytes = fetch_block(&url, (header, offsets, counts), index)?;
                let decoded = inflate(&bytes)?;
                if let Some(p) = &path {
                    let _ = fs::write(p, bytes);
                }
                Some(decoded)
            });
            if let Some(decoded) = decoded {
                cover.0.insert((origin, index), decoded);
            }
        }
        cover
    }
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
    pub fn at(&self, location: (f64, f64)) -> Option<u8> {
        let (key, index) = pixel(location);
        self.0
            .get(&key)?
            .get(index)
            .copied()
            .filter(|&class| class != 0)
    }
}

pub fn tint(class: Option<u8>) -> Option<u32> {
    Some(match class? {
        10 | 95 => 0x567651, // trees or mangroves
        20 | 30 | 100 => 0x849857,
        40 => 0xa5a16c,
        50 => 0x96948b,
        60 => 0xb7a589,
        70 => 0xdcdfe1,
        80 | 90 => 0x708c84,
        _ => return None,
    })
}
