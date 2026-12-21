// ktx2 -- (GAME2 wave 3a) the KTX2 container (Khronos KTX 2.0) for the textures render3d draws: the subset a streamed world
// needs, written and read without a library
//
//   Ktx2 { format, srgb, size, levels }      a square texture with every mip level (TextureLevels' rules: 128 ..= 2048
//                                            texels, a power of two, down to 1 x 1)
//   ktx2.write() -> bytes                    the file: header, level index, a Basic Data Format Descriptor, one key
//                                            (KTXwriter), the levels from the smallest to the largest, each aligned
//   ktx2.write_zstd(level) -> bytes          (L2) the same with each level packed by Zstandard (supercompression scheme 2,
//                                            lib/compress): BC7 blocks of this game's textures shrink 2 to 3 times
//   Ktx2::read(bytes) -> Result<Ktx2>        the file back; refuses everything outside the subset and every length, offset
//                                            or count that does not fit (the levels must lie where the specification puts
//                                            them: the smallest first, each aligned, after the descriptor and the
//                                            key-value data), never panics
//   ktx2.with_levels(|l| ...)                TextureLevels for Renderer::add_texture_levels
//
// The subset (docs/GAMECORE.md "Komprimierte Texturen"): vkFormat VK_FORMAT_BC7_UNORM_BLOCK (145) and BC7_SRGB_BLOCK (146),
// VK_FORMAT_R8G8B8A8_UNORM (37) and R8G8B8A8_SRGB (43); 2D (pixelDepth 0, one face, layerCount 0); no supercompression or
// (L2, docs/ENGINE_LEISTUNG.md "Umsetzung L2: Platte, Teil 1") Zstandard (scheme 2: each level a Zstandard stream of its own,
// the levels one after the other without padding, no global data, as the specification has it; read with lib/compress, whose
// decoder treats its input as untrusted); every level.
// BC5 for normal maps is not taken: render3d keeps one format per array and reads normals as rgb (a texture of BC5 would need
// arrays of its own, more bindings than WebGPU's 16 sampled textures a stage leave, and a reconstruction of z in the
// shaders); BC7 keeps the normal maps as they are.  The Data Format Descriptor is written as the specification has it for
// these formats (colour model BC7 or RGBSDA, primaries BT.709, the transfer function sRGB or linear) and read back checked
// against vkFormat: a file whose descriptor says another colour space than its format is refused.

use alloc::vec::Vec;

use crate::texture::{CLASS_MAX, CLASS_MIN, TexelFormat, TextureLevels};

/// the first 12 bytes of a KTX2 file: «KTX 20»\r\n\x1a\n
pub const IDENTIFIER: [u8; 12] = [0xAB, 0x4B, 0x54, 0x58, 0x20, 0x32, 0x30, 0xBB, 0x0D, 0x0A, 0x1A, 0x0A];
/// Vulkan's numbers of the formats of the subset
pub const VK_FORMAT_R8G8B8A8_UNORM: u32 = 37;
pub const VK_FORMAT_R8G8B8A8_SRGB: u32 = 43;
pub const VK_FORMAT_BC7_UNORM_BLOCK: u32 = 145;
pub const VK_FORMAT_BC7_SRGB_BLOCK: u32 = 146;
/// the header (80 bytes) and the index up to the level index
const HEADER: usize = 80;
/// the descriptor's colour models (Khronos Data Format: KHR_DF_MODEL_RGBSDA, KHR_DF_MODEL_BC7)
const MODEL_RGBSDA: u8 = 1;
const MODEL_BC7: u8 = 134;
/// primaries BT.709; transfer functions linear and sRGB
const PRIMARIES_BT709: u8 = 1;
const TRANSFER_LINEAR: u8 = 1;
const TRANSFER_SRGB: u8 = 2;
/// a sample's channel qualifier "linear" (bit 4 of channelType): sRGB's alpha
const QUALIFIER_LINEAR: u8 = 0x10;
/// the key-value pair this writer writes
const WRITER_KEY: &[u8] = b"KTXwriter";
/// (L2) supercompressionScheme: none, Zstandard
const SCHEME_NONE: u32 = 0;
const SCHEME_ZSTD: u32 = 2;
/// (L2) where bytesPlane0..7 lie in the descriptor with its total size in front (writers before KTX 2.0.4 wrote zeros there
/// for supercompressed data; the specification now keeps the values of the data before it was packed)
const DFD_BYTES_PLANE: core::ops::Range<usize> = 20..28;

/// why a file was refused
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ktx2Error {
    /// not a KTX2 file
    Identifier,
    /// shorter than its index says
    Truncated,
    /// a vkFormat outside the subset (BC7, RGBA8)
    Format(u32),
    /// a size, a level count or a shape outside the subset (3D, arrays, cube maps, a supercompression other than Zstandard, not
    /// square, not a class's size, levels missing)
    Shape,
    /// an offset, a length or a descriptor that does not fit (also a level packed with Zstandard that does not unpack to its
    /// length)
    Layout,
}

impl core::fmt::Display for Ktx2Error {
    fn fmt(&self, f: &mut core::fmt::Formatter) -> core::fmt::Result {
        match self {
            Ktx2Error::Identifier => write!(f, "not a KTX2 file"),
            Ktx2Error::Truncated => write!(f, "KTX2: cut short"),
            Ktx2Error::Format(v) => write!(f, "KTX2: vkFormat {v} is not BC7 or RGBA8"),
            Ktx2Error::Shape => write!(f, "KTX2: not a square 2D texture of 128 to 2048 texels with every level"),
            Ktx2Error::Layout => write!(f, "KTX2: an offset, a length or the data format descriptor does not fit"),
        }
    }
}

/// a texture of the subset (see the module header)
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ktx2 {
    pub format: TexelFormat,
    pub srgb: bool,
    /// texels a side
    pub size: u32,
    /// level k: (size >> k) texels a side, TextureLevels' bytes
    pub levels: Vec<Vec<u8>>,
}

fn vk_format(f: TexelFormat, srgb: bool) -> u32 {
    match (f, srgb) {
        (TexelFormat::Rgba8, false) => VK_FORMAT_R8G8B8A8_UNORM,
        (TexelFormat::Rgba8, true) => VK_FORMAT_R8G8B8A8_SRGB,
        (TexelFormat::Bc7, false) => VK_FORMAT_BC7_UNORM_BLOCK,
        (TexelFormat::Bc7, true) => VK_FORMAT_BC7_SRGB_BLOCK,
    }
}

/// the Basic Data Format Descriptor of a format, with its total size in front (dfdTotalSize)
fn descriptor(f: TexelFormat, srgb: bool) -> Vec<u8> {
    // a sample: bitOffset (16), bitLength - 1 (8), channelType (8), samplePosition0..3, sampleLower, sampleUpper
    let sample = |offset: u16, bits: u8, channel: u8, upper: u32| -> [u8; 16] {
        let mut s = [0u8; 16];
        s[0..2].copy_from_slice(&offset.to_le_bytes());
        s[2] = bits - 1;
        s[3] = channel;
        s[8..12].copy_from_slice(&0u32.to_le_bytes());
        s[12..16].copy_from_slice(&upper.to_le_bytes());
        s
    };
    let (model, dims, bytes, samples): (u8, [u8; 4], u8, Vec<[u8; 16]>) = match f {
        // one sample over the 128 bits of a block: channel 0 (KHR_DF_CHANNEL_BC7_COLOR)
        TexelFormat::Bc7 => (MODEL_BC7, [3, 3, 0, 0], 16, alloc::vec![sample(0, 128, 0, u32::MAX)]),
        // r g b a, a byte each; sRGB's alpha is linear
        TexelFormat::Rgba8 => {
            let a = if srgb { 15 | QUALIFIER_LINEAR } else { 15 };
            (MODEL_RGBSDA, [0; 4], 4, alloc::vec![sample(0, 8, 0, 255), sample(8, 8, 1, 255), sample(16, 8, 2, 255), sample(24, 8, a, 255)])
        }
    };
    let block = 24 + 16 * samples.len();
    let mut d = Vec::with_capacity(4 + block);
    d.extend_from_slice(&((4 + block) as u32).to_le_bytes());
    // vendorId 0 (Khronos), descriptorType 0 (basic)
    d.extend_from_slice(&0u32.to_le_bytes());
    // versionNumber 2 (KHR_DF_VERSIONNUMBER_1_3), descriptorBlockSize
    d.extend_from_slice(&2u16.to_le_bytes());
    d.extend_from_slice(&(block as u16).to_le_bytes());
    d.push(model);
    d.push(PRIMARIES_BT709);
    d.push(if srgb { TRANSFER_SRGB } else { TRANSFER_LINEAR });
    // flags: straight alpha
    d.push(0);
    d.extend_from_slice(&dims);
    // bytesPlane0..7
    d.extend_from_slice(&[bytes, 0, 0, 0, 0, 0, 0, 0]);
    for s in samples {
        d.extend_from_slice(&s);
    }
    d
}

fn align(n: usize, to: usize) -> usize {
    n.div_ceil(to) * to
}

fn u32_at(b: &[u8], at: usize) -> Result<u32, Ktx2Error> {
    let s = b.get(at..at + 4).ok_or(Ktx2Error::Truncated)?;
    Ok(u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
}

fn u64_at(b: &[u8], at: usize) -> Result<u64, Ktx2Error> {
    let s = b.get(at..at + 8).ok_or(Ktx2Error::Truncated)?;
    let mut a = [0u8; 8];
    a.copy_from_slice(s);
    Ok(u64::from_le_bytes(a))
}

impl Ktx2 {
    /// the levels as Renderer::add_texture_levels takes them
    pub fn with_levels<R>(&self, f: impl FnOnce(&TextureLevels) -> R) -> R {
        let refs: Vec<&[u8]> = self.levels.iter().map(|l| l.as_slice()).collect();
        f(&TextureLevels { size: self.size, format: self.format, srgb: self.srgb, levels: &refs })
    }

    /// whether its size and levels are the subset's
    fn shape_ok(&self) -> bool {
        self.size.is_power_of_two()
            && (CLASS_MIN..=CLASS_MAX).contains(&self.size)
            && self.levels.len() == TextureLevels::level_count(self.size) as usize
            && self.levels.iter().enumerate().all(|(k, l)| l.len() == TextureLevels::level_bytes(self.size, k as u32, self.format))
    }

    /// the file's bytes (None: the size or the levels are outside the subset)
    pub fn write(&self) -> Option<Vec<u8>> {
        self.write_with(None)
    }

    /// (L2) the file's bytes with each level packed by Zstandard at `level` (1 ..= 22; KTX2 supercompression scheme 2).  Lossless:
    /// read() gives the same texture back.  None: the size or the levels are outside the subset
    pub fn write_zstd(&self, level: i32) -> Option<Vec<u8>> {
        self.write_with(Some(level))
    }

    fn write_with(&self, zstd: Option<i32>) -> Option<Vec<u8>> {
        if !self.shape_ok() {
            return None;
        }
        let n = self.levels.len();
        // (Zstandard: each level packed on its own; the levels lie one after the other, without padding)
        let packed: Option<Vec<Vec<u8>>> = zstd.map(|z| self.levels.iter().map(|l| compress::zstd::compress(l, z)).collect());
        let level = |k: usize| -> &[u8] {
            match &packed {
                Some(p) => &p[k],
                None => &self.levels[k],
            }
        };
        let dfd = descriptor(self.format, self.srgb);
        // the key-value data: one pair, its length in front, padded to 4
        let mut kvd = Vec::new();
        let mut pair = WRITER_KEY.to_vec();
        pair.push(0);
        pair.extend_from_slice(b"JFLib render3d\0");
        kvd.extend_from_slice(&(pair.len() as u32).to_le_bytes());
        kvd.extend_from_slice(&pair);
        while kvd.len() % 4 != 0 {
            kvd.push(0);
        }
        let index_end = HEADER + 24 * n;
        let dfd_at = index_end;
        let kvd_at = dfd_at + dfd.len();
        let mut at = kvd_at + kvd.len();
        // the levels, the smallest first, each at a multiple of lcm(block size, 4): 16 for BC7, 4 for RGBA8 (packed: 1)
        let unit = match (self.format, zstd) {
            (_, Some(_)) => 1,
            (TexelFormat::Bc7, None) => 16,
            (TexelFormat::Rgba8, None) => 4,
        };
        let mut places = alloc::vec![0usize; n];
        for k in (0..n).rev() {
            at = align(at, unit);
            places[k] = at;
            at += level(k).len();
        }
        let mut out = Vec::with_capacity(at);
        out.extend_from_slice(&IDENTIFIER);
        for v in [vk_format(self.format, self.srgb), 1, self.size, self.size, 0, 0, 1, n as u32, if zstd.is_some() { SCHEME_ZSTD } else { SCHEME_NONE }] {
            out.extend_from_slice(&v.to_le_bytes());
        }
        for v in [dfd_at as u32, dfd.len() as u32, kvd_at as u32, kvd.len() as u32] {
            out.extend_from_slice(&v.to_le_bytes());
        }
        // no supercompression global data
        out.extend_from_slice(&0u64.to_le_bytes());
        out.extend_from_slice(&0u64.to_le_bytes());
        for k in 0..n {
            let (len, full) = (level(k).len() as u64, self.levels[k].len() as u64);
            for v in [places[k] as u64, len, full] {
                out.extend_from_slice(&v.to_le_bytes());
            }
        }
        out.extend_from_slice(&dfd);
        out.extend_from_slice(&kvd);
        for k in (0..n).rev() {
            out.resize(places[k], 0);
            out.extend_from_slice(level(k));
        }
        Some(out)
    }

    /// a file of the subset -> the texture (never panics; refuses what lies outside the subset or does not fit)
    pub fn read(b: &[u8]) -> Result<Ktx2, Ktx2Error> {
        if b.len() < 12 || b[..12] != IDENTIFIER {
            return Err(Ktx2Error::Identifier);
        }
        if b.len() < HEADER {
            return Err(Ktx2Error::Truncated);
        }
        let vk = u32_at(b, 12)?;
        let (format, srgb) = match vk {
            VK_FORMAT_R8G8B8A8_UNORM => (TexelFormat::Rgba8, false),
            VK_FORMAT_R8G8B8A8_SRGB => (TexelFormat::Rgba8, true),
            VK_FORMAT_BC7_UNORM_BLOCK => (TexelFormat::Bc7, false),
            VK_FORMAT_BC7_SRGB_BLOCK => (TexelFormat::Bc7, true),
            v => return Err(Ktx2Error::Format(v)),
        };
        let type_size = u32_at(b, 16)?;
        let (w, h, depth, layers, faces, nlev, scheme) = (u32_at(b, 20)?, u32_at(b, 24)?, u32_at(b, 28)?, u32_at(b, 32)?, u32_at(b, 36)?, u32_at(b, 40)?, u32_at(b, 44)?);
        if type_size != 1 || w != h || depth != 0 || layers != 0 || faces != 1 || (scheme != SCHEME_NONE && scheme != SCHEME_ZSTD) {
            return Err(Ktx2Error::Shape);
        }
        if !w.is_power_of_two() || !(CLASS_MIN..=CLASS_MAX).contains(&w) || nlev != TextureLevels::level_count(w) {
            return Err(Ktx2Error::Shape);
        }
        let (dfd_at, dfd_len, kvd_at, kvd_len) = (u32_at(b, 48)? as usize, u32_at(b, 52)? as usize, u32_at(b, 56)? as usize, u32_at(b, 60)? as usize);
        let (sgd_at, sgd_len) = (u64_at(b, 64)?, u64_at(b, 72)?);
        let n = nlev as usize;
        let index_end = HEADER + 24 * n;
        if b.len() < index_end {
            return Err(Ktx2Error::Truncated);
        }
        if sgd_len != 0 || sgd_at != 0 {
            return Err(Ktx2Error::Layout);
        }
        // the descriptor: where the index says, after it, inside the file, as this format's
        let inside = |at: usize, len: usize| at >= index_end && at.checked_add(len).is_some_and(|e| e <= b.len());
        if !inside(dfd_at, dfd_len) || dfd_len < 4 || (kvd_len > 0 && !inside(kvd_at, kvd_len)) {
            return Err(Ktx2Error::Layout);
        }
        let want = descriptor(format, srgb);
        let dfd = &b[dfd_at..dfd_at + dfd_len];
        // ((L2) packed: bytesPlane as the data had them before, or zeros as older writers wrote them)
        let zeroed = scheme == SCHEME_ZSTD && dfd.len() == want.len() && dfd[DFD_BYTES_PLANE].iter().all(|&x| x == 0) && dfd[..DFD_BYTES_PLANE.start] == want[..DFD_BYTES_PLANE.start] && dfd[DFD_BYTES_PLANE.end..] == want[DFD_BYTES_PLANE.end..];
        if dfd != want.as_slice() && !zeroed {
            return Err(Ktx2Error::Layout);
        }
        // the key-value pairs: each inside the data, a key ending in 0
        let mut k = 0;
        let kvd = if kvd_len > 0 { &b[kvd_at..kvd_at + kvd_len] } else { &[][..] };
        while k < kvd.len() {
            let len = u32_at(kvd, k).map_err(|_| Ktx2Error::Layout)? as usize;
            let start = k + 4;
            let end = start.checked_add(len).filter(|&e| e <= kvd.len()).ok_or(Ktx2Error::Layout)?;
            if !kvd[start..end].contains(&0) {
                return Err(Ktx2Error::Layout);
            }
            k = align(end, 4);
        }
        let unit = match (format, scheme) {
            (_, SCHEME_ZSTD) => 1,
            (TexelFormat::Bc7, _) => 16,
            (TexelFormat::Rgba8, _) => 4,
        };
        // the levels where the specification puts them: after the descriptor and the key-value data, the smallest first,
        // each at the next multiple of lcm(block size, 4), packed ones right after each other (a level elsewhere is refused:
        // a flipped bit of an offset would read other bytes as a level)
        let mut place = (dfd_at + dfd_len).max(if kvd_len > 0 { kvd_at + kvd_len } else { 0 }) as u64;
        let mut places = alloc::vec![0u64; n];
        for i in (0..n).rev() {
            place = place.div_ceil(unit) * unit;
            places[i] = place;
            place = place.checked_add(if scheme == SCHEME_ZSTD { u64_at(b, HEADER + 24 * i + 8)? } else { TextureLevels::level_bytes(w, i as u32, format) as u64 }).ok_or(Ktx2Error::Layout)?;
        }
        let mut levels = Vec::with_capacity(n);
        for i in 0..n {
            let at = u64_at(b, HEADER + 24 * i)?;
            let len = u64_at(b, HEADER + 24 * i + 8)?;
            let unc = u64_at(b, HEADER + 24 * i + 16)?;
            let need = TextureLevels::level_bytes(w, i as u32, format) as u64;
            if (scheme == SCHEME_NONE && len != need) || unc != need || at != places[i] {
                return Err(Ktx2Error::Layout);
            }
            let end = at.checked_add(len).ok_or(Ktx2Error::Layout)?;
            if end > b.len() as u64 {
                return Err(Ktx2Error::Truncated);
            }
            let data = &b[at as usize..end as usize];
            if scheme == SCHEME_ZSTD {
                let l = compress::zstd::decompress(data, need as usize).filter(|l| l.len() as u64 == need).ok_or(Ktx2Error::Layout)?;
                levels.push(l);
            } else {
                levels.push(data.to_vec());
            }
        }
        Ok(Ktx2 { format, srgb, size: w, levels })
    }
}
