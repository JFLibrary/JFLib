// ed448 -- Ed448 signatures (RFC 8032 5.2), strict verification
//
//   Keypair::from_seed(&seed) -> Keypair { public }     sign(&msg) -> [u8; 114]
//   sign_ctx(&msg, &context) -> Option<[u8; 114]>       (a context of at most 255 bytes)
//   verify(&public, &msg, &sig) -> bool                 verify_ctx(&public, &msg, &context, &sig)
//   valid_public_key(&public) -> bool
//
// Ed448 over edwards448 (x^2 + y^2 = 1 + d x^2 y^2, d = -39081, p = 2^448 - 2^224 - 1) with
// SHAKE256 and dom4 (RFC 8032 2).  Keys are 57 bytes, signatures 114 (R || S).  Ed448ph (the
// pre-hashed variant) is not here.
//
// Verification is strict like ed25519's: the public key and R must be canonical points, S must
// be below the group order, and [S]B == R + [k]A must hold exactly (no cofactor).
// Field elements: eight 56-bit limbs; 2^448 = 2^224 + 1 folds the upper half of a product into
// the lower.  Scalar multiplication: double and add-always with masked selects; scalars modulo
// L bit-serial with masked subtraction (no branches on secret values).  The base point is
// decoded from its encoding (RFC 7748's X(P), Y(P)), which checks it is on the curve.

const M56: u64 = (1 << 56) - 1;

/// p - 2 (inversion) and (p - 3) / 4 (square roots), little-endian 64-bit words
const P_MINUS_2: [u64; 7] = [
    0xffff_ffff_ffff_fffd, 0xffff_ffff_ffff_ffff, 0xffff_ffff_ffff_ffff, 0xffff_fffe_ffff_ffff,
    0xffff_ffff_ffff_ffff, 0xffff_ffff_ffff_ffff, 0xffff_ffff_ffff_ffff,
];
const P_MINUS_3_DIV_4: [u64; 7] = [
    0xffff_ffff_ffff_ffff, 0xffff_ffff_ffff_ffff, 0xffff_ffff_ffff_ffff, 0xffff_ffff_bfff_ffff,
    0xffff_ffff_ffff_ffff, 0xffff_ffff_ffff_ffff, 0x3fff_ffff_ffff_ffff,
];
/// p in 56-bit limbs
const P: [u64; 8] = [M56, M56, M56, M56, M56 - 1, M56, M56, M56];

/// the base point's encoding (y of RFC 7748's edwards448 base point, x even)
const BASE: [u8; 57] = [
    0x14, 0xfa, 0x30, 0xf2, 0x5b, 0x79, 0x08, 0x98, 0xad, 0xc8, 0xd7, 0x4e, 0x2c, 0x13, 0xbd, 0xfd,
    0xc4, 0x39, 0x7c, 0xe6, 0x1c, 0xff, 0xd3, 0x3a, 0xd7, 0xc2, 0xa0, 0x05, 0x1e, 0x9c, 0x78, 0x87,
    0x40, 0x98, 0xa3, 0x6c, 0x73, 0x73, 0xea, 0x4b, 0x62, 0xc7, 0xc9, 0x56, 0x37, 0x20, 0x76, 0x88,
    0x24, 0xbc, 0xb6, 0x6e, 0x71, 0x46, 0x3f, 0x69, 0x00,
];

/// an element of GF(p): limbs below 2^56 + 2 after every operation (carried)
#[derive(Clone, Copy)]
struct Fe([u64; 8]);

impl Fe {
    const ZERO: Fe = Fe([0; 8]);
    const ONE: Fe = Fe([1, 0, 0, 0, 0, 0, 0, 0]);

    fn small(v: u64) -> Fe {
        Fe([v, 0, 0, 0, 0, 0, 0, 0])
    }

    /// 56 little-endian bytes (any value below 2^448)
    fn from_bytes(b: &[u8]) -> Fe {
        let mut l = [0u64; 8];
        for (i, x) in l.iter_mut().enumerate() {
            let mut w = [0u8; 8];
            w[..7].copy_from_slice(&b[i * 7..i * 7 + 7]);
            *x = u64::from_le_bytes(w);
        }
        Fe(l)
    }

    /// limbs of up to 2^123 carried into 56-bit ones; what passes 2^448 comes back as 2^224 + 1
    fn carry(mut l: [u128; 8]) -> Fe {
        for _ in 0..2 {
            let mut c = 0u128;
            for x in l.iter_mut() {
                let v = *x + c;
                *x = v & M56 as u128;
                c = v >> 56;
            }
            l[0] += c;
            l[4] += c;
        }
        Fe(l.map(|x| x as u64))
    }

    fn add(&self, o: &Fe) -> Fe {
        let mut l = [0u128; 8];
        for (i, x) in l.iter_mut().enumerate() {
            *x = self.0[i] as u128 + o.0[i] as u128;
        }
        Fe::carry(l)
    }

    /// self - o, as self + 2p - o (each limb of 2p is above a carried limb)
    fn sub(&self, o: &Fe) -> Fe {
        let mut l = [0u128; 8];
        for (i, x) in l.iter_mut().enumerate() {
            *x = self.0[i] as u128 + 2 * P[i] as u128 - o.0[i] as u128;
        }
        Fe::carry(l)
    }

    fn neg(&self) -> Fe {
        Fe::ZERO.sub(self)
    }

    fn mul(&self, o: &Fe) -> Fe {
        let (a, b) = (&self.0, &o.0);
        let mut c = [0u128; 16];
        for i in 0..8 {
            for j in 0..8 {
                c[i + j] += a[i] as u128 * b[j] as u128;
            }
        }
        // limb k >= 8 stands for 2^(56 (k - 8)) * 2^448 = 2^(56 (k - 8)) * (2^224 + 1)
        for k in (8..16).rev() {
            let v = c[k];
            c[k - 4] += v;
            c[k - 8] += v;
        }
        let mut l = [0u128; 8];
        l.copy_from_slice(&c[..8]);
        Fe::carry(l)
    }

    fn square(&self) -> Fe {
        self.mul(self)
    }

    /// self^e for a public exponent (little-endian words)
    fn pow(&self, e: &[u64; 7]) -> Fe {
        let mut r = Fe::ONE;
        for i in (0..448).rev() {
            r = r.square();
            if (e[i / 64] >> (i % 64)) & 1 == 1 {
                r = r.mul(self);
            }
        }
        r
    }

    fn invert(&self) -> Fe {
        self.pow(&P_MINUS_2)
    }

    /// the value below p, as 56-bit limbs
    fn canonical(&self) -> [u64; 8] {
        let mut l = self.0;
        for _ in 0..3 {
            let mut c = 0u64;
            for x in l.iter_mut() {
                let v = *x + c;
                *x = v & M56;
                c = v >> 56;
            }
            l[0] += c;
            l[4] += c;
        }
        // now below 2^448 < 2p: subtract p unless that borrows
        let mut t = [0u64; 8];
        let mut borrow = 0u64;
        for i in 0..8 {
            let d = l[i].wrapping_sub(P[i]).wrapping_sub(borrow);
            borrow = d >> 63;
            t[i] = d & M56;
        }
        let keep = crate::ct_mask(0u64.wrapping_sub(borrow)); // all ones: below p already
        for i in 0..8 {
            l[i] = (l[i] & keep) | (t[i] & !keep);
        }
        l
    }

    fn to_bytes(self) -> [u8; 56] {
        let l = self.canonical();
        let mut out = [0u8; 56];
        for (i, x) in l.iter().enumerate() {
            out[i * 7..i * 7 + 7].copy_from_slice(&x.to_le_bytes()[..7]);
        }
        out
    }

    fn is_zero(&self) -> bool {
        self.canonical().iter().fold(0, |a, x| a | x) == 0
    }

    fn is_odd(&self) -> bool {
        self.canonical()[0] & 1 == 1
    }

    fn ct_equal(&self, o: &Fe) -> bool {
        crate::ct_eq(&self.to_bytes(), &o.to_bytes())
    }

    fn select(&self, o: &Fe, choice: u64) -> Fe {
        let m = crate::ct_mask(0u64.wrapping_sub(choice));
        let mut l = [0u64; 8];
        for (i, x) in l.iter_mut().enumerate() {
            *x = (self.0[i] & !m) | (o.0[i] & m);
        }
        Fe(l)
    }
}

/// a point in projective coordinates (X:Y:Z), x = X/Z, y = Y/Z
#[derive(Clone, Copy)]
struct Point {
    x: Fe,
    y: Fe,
    z: Fe,
}

struct Curve {
    d: Fe,
    base: Point,
}

impl Curve {
    fn new() -> Curve {
        let mut c = Curve { d: Fe::small(39081).neg(), base: Point::IDENTITY };
        c.base = c.decode(&BASE).expect("base point");
        c
    }

    /// RFC 8032 5.2.3, strict: None for a non-canonical y, no square root, or x = 0 with the
    /// sign bit set
    fn decode(&self, b: &[u8; 57]) -> Option<Point> {
        if b[56] & 0x7f != 0 {
            return None; // y >= 2^448
        }
        let sign = b[56] >> 7;
        let y = Fe::from_bytes(&b[..56]);
        if y.to_bytes()[..] != b[..56] {
            return None; // y >= p
        }
        let yy = y.square();
        let u = yy.sub(&Fe::ONE);
        let v = self.d.mul(&yy).sub(&Fe::ONE);
        // x = u^3 v (u^5 v^3)^((p - 3) / 4)
        let u2 = u.square();
        let u3 = u2.mul(&u);
        let v3 = v.square().mul(&v);
        let mut x = u3.mul(&v).mul(&u3.mul(&u2).mul(&v3).pow(&P_MINUS_3_DIV_4));
        if !v.mul(&x.square()).ct_equal(&u) {
            return None;
        }
        if x.is_zero() && sign == 1 {
            return None;
        }
        if x.is_odd() as u8 != sign {
            x = x.neg();
        }
        Some(Point { x, y, z: Fe::ONE })
    }
}

impl Point {
    const IDENTITY: Point = Point { x: Fe::ZERO, y: Fe::ONE, z: Fe::ONE };

    /// RFC 8032 5.2.4 (complete on an untwisted Edwards curve with non-square d)
    fn add(&self, q: &Point, c: &Curve) -> Point {
        let a = self.z.mul(&q.z);
        let b = a.square();
        let cc = self.x.mul(&q.x);
        let d = self.y.mul(&q.y);
        let e = c.d.mul(&cc).mul(&d);
        let f = b.sub(&e);
        let g = b.add(&e);
        let h = self.x.add(&self.y).mul(&q.x.add(&q.y));
        Point { x: a.mul(&f).mul(&h.sub(&cc).sub(&d)), y: a.mul(&g).mul(&d.sub(&cc)), z: f.mul(&g) }
    }

    fn double(&self) -> Point {
        let b = self.x.add(&self.y).square();
        let c = self.x.square();
        let d = self.y.square();
        let e = c.add(&d);
        let h = self.z.square();
        let j = e.sub(&h.add(&h));
        Point { x: b.sub(&e).mul(&j), y: e.mul(&c.sub(&d)), z: e.mul(&j) }
    }

    fn neg(&self) -> Point {
        Point { x: self.x.neg(), y: self.y, z: self.z }
    }

    fn select(&self, q: &Point, choice: u64) -> Point {
        Point { x: self.x.select(&q.x, choice), y: self.y.select(&q.y, choice), z: self.z.select(&q.z, choice) }
    }

    /// [k]P for a 456-bit little-endian k (no branches on its bits)
    fn mul(&self, k: &[u8; 57], c: &Curve) -> Point {
        let mut r = Point::IDENTITY;
        for i in (0..456).rev() {
            r = r.double();
            let bit = ((k[i >> 3] >> (i & 7)) & 1) as u64;
            let s = r.add(self, c);
            r = r.select(&s, bit);
        }
        r
    }

    fn encode(&self) -> [u8; 57] {
        let zi = self.z.invert();
        let x = self.x.mul(&zi);
        let y = self.y.mul(&zi);
        let mut b = [0u8; 57];
        b[..56].copy_from_slice(&y.to_bytes());
        b[56] = (x.is_odd() as u8) << 7;
        b
    }
}

// scalars modulo L = 2^446 - 13818066809895115352007386748515426880336692474882178609894547503885

const L: [u64; 7] = [
    0x2378_c292_ab58_44f3, 0x216c_c272_8dc5_8f55, 0xc44e_db49_aed6_3690, 0xffff_ffff_7cca_23e9,
    0xffff_ffff_ffff_ffff, 0xffff_ffff_ffff_ffff, 0x3fff_ffff_ffff_ffff,
];

/// an n-word little-endian number mod L (bit-serial: r = 2r + bit, minus L unless that borrows)
fn reduce_words(n: &[u64]) -> [u64; 7] {
    let mut r = [0u64; 7];
    for bit in (0..n.len() * 64).rev() {
        // r < L < 2^446, so 2r + 1 < 2^447 fits
        let b = (n[bit / 64] >> (bit % 64)) & 1;
        for i in (1..7).rev() {
            r[i] = (r[i] << 1) | (r[i - 1] >> 63);
        }
        r[0] = (r[0] << 1) | b;
        let mut t = [0u64; 7];
        let mut borrow = 0u64;
        for i in 0..7 {
            let (d, b1) = r[i].overflowing_sub(L[i]);
            let (d, b2) = d.overflowing_sub(borrow);
            t[i] = d;
            borrow = (b1 | b2) as u64;
        }
        let keep_r = crate::ct_mask(0u64.wrapping_sub(borrow));
        for i in 0..7 {
            r[i] = (r[i] & keep_r) | (t[i] & !keep_r);
        }
    }
    r
}

fn words(b: &[u8]) -> [u64; 7] {
    let mut w = [0u64; 7];
    for (i, x) in w.iter_mut().enumerate() {
        *x = crate::le64(&b[i * 8..]);
    }
    w
}

fn scalar_bytes(r: &[u64; 7]) -> [u8; 57] {
    let mut out = [0u8; 57];
    for (i, x) in r.iter().enumerate() {
        out[i * 8..i * 8 + 8].copy_from_slice(&x.to_le_bytes());
    }
    out
}

/// 114 little-endian bytes (a SHAKE256 output) mod L
fn reduce114(b: &[u8; 114]) -> [u8; 57] {
    let mut n = [0u64; 15];
    for (i, x) in n.iter_mut().enumerate() {
        let mut w = [0u8; 8];
        let end = (i * 8 + 8).min(114);
        w[..end - i * 8].copy_from_slice(&b[i * 8..end]);
        *x = u64::from_le_bytes(w);
    }
    scalar_bytes(&reduce_words(&n))
}

/// (a * b + c) mod L of scalars below 2^448 (57 bytes, the last zero)
fn mul_add(a: &[u8; 57], b: &[u8; 57], c: &[u8; 57]) -> [u8; 57] {
    let (a, b, c) = (words(&a[..56]), words(&b[..56]), words(&c[..56]));
    let mut n = [0u64; 15];
    for i in 0..7 {
        let mut carry = 0u128;
        for j in 0..7 {
            let t = a[i] as u128 * b[j] as u128 + n[i + j] as u128 + carry;
            n[i + j] = t as u64;
            carry = t >> 64;
        }
        n[i + 7] = carry as u64;
    }
    let mut carry = 0u128;
    for (i, x) in n.iter_mut().enumerate() {
        let t = *x as u128 + if i < 7 { c[i] as u128 } else { 0 } + carry;
        *x = t as u64;
        carry = t >> 64;
    }
    scalar_bytes(&reduce_words(&n))
}

/// whether 57 little-endian bytes are a reduced scalar (< L)
fn is_canonical(s: &[u8; 57]) -> bool {
    if s[56] != 0 {
        return false;
    }
    let v = words(&s[..56]);
    for i in (0..7).rev() {
        if v[i] != L[i] {
            return v[i] < L[i];
        }
    }
    false
}

/// SHAKE256(dom4(0, context) || parts, 114) mod L
fn hash_reduce(context: &[u8], parts: &[&[u8]]) -> [u8; 57] {
    let mut h = crate::Shake256::new();
    h.update(b"SigEd448");
    h.update(&[0, context.len() as u8]);
    h.update(context);
    for p in parts {
        h.update(p);
    }
    let mut out = [0u8; 114];
    h.finalize_xof().read(&mut out);
    let r = reduce114(&out);
    crate::zeroize(&mut out);
    r
}

/// an Ed448 key pair from its 57-byte seed (the private key of RFC 8032)
#[derive(Clone)]
pub struct Keypair {
    seed: [u8; 57],
    s: [u8; 57],
    prefix: [u8; 57],
    pub public: [u8; 57],
}

impl Drop for Keypair {
    fn drop(&mut self) {
        crate::zeroize(&mut self.seed);
        crate::zeroize(&mut self.s);
        crate::zeroize(&mut self.prefix);
    }
}

impl Keypair {
    /// the key pair of a seed: SHAKE256 of it, the scalar pruned as RFC 8032 5.2.5 says
    pub fn from_seed(seed: &[u8; 57]) -> Keypair {
        let mut h = [0u8; 114];
        crate::shake256(seed, &mut h);
        let mut s = [0u8; 57];
        s.copy_from_slice(&h[..57]);
        s[0] &= 0xfc;
        s[56] = 0;
        s[55] |= 0x80;
        let mut prefix = [0u8; 57];
        prefix.copy_from_slice(&h[57..]);
        crate::zeroize(&mut h);
        let c = Curve::new();
        let public = c.base.mul(&s, &c).encode();
        Keypair { seed: *seed, s, prefix, public }
    }

    /// the seed (to store the key)
    pub fn seed(&self) -> &[u8; 57] {
        &self.seed
    }

    /// Ed448 with the empty context
    pub fn sign(&self, msg: &[u8]) -> [u8; 114] {
        self.sign_ctx(msg, &[]).expect("empty context")
    }

    /// Ed448 with a context (at most 255 bytes; None for a longer one)
    pub fn sign_ctx(&self, msg: &[u8], context: &[u8]) -> Option<[u8; 114]> {
        if context.len() > 255 {
            return None;
        }
        let c = Curve::new();
        let mut r = hash_reduce(context, &[&self.prefix, msg]);
        let rb = c.base.mul(&r, &c).encode();
        let k = hash_reduce(context, &[&rb, &self.public, msg]);
        let s = mul_add(&k, &self.s, &r);
        crate::zeroize(&mut r);
        let mut sig = [0u8; 114];
        sig[..57].copy_from_slice(&rb);
        sig[57..].copy_from_slice(&s);
        Some(sig)
    }
}

/// strict verification of an Ed448 signature with the empty context
pub fn verify(public: &[u8; 57], msg: &[u8], sig: &[u8; 114]) -> bool {
    verify_ctx(public, msg, &[], sig)
}

/// strict verification with a context (a context over 255 bytes verifies nothing)
pub fn verify_ctx(public: &[u8; 57], msg: &[u8], context: &[u8], sig: &[u8; 114]) -> bool {
    if context.len() > 255 {
        return false;
    }
    let c = Curve::new();
    let Some(a) = c.decode(public) else { return false };
    let mut rb = [0u8; 57];
    rb.copy_from_slice(&sig[..57]);
    if c.decode(&rb).is_none() {
        return false;
    }
    let mut s = [0u8; 57];
    s.copy_from_slice(&sig[57..]);
    if !is_canonical(&s) {
        return false;
    }
    let k = hash_reduce(context, &[&rb, public, msg]);
    // [S]B - [k]A must encode to R
    let check = c.base.mul(&s, &c).add(&a.neg().mul(&k, &c), &c);
    crate::ct_eq(&check.encode(), &rb)
}

/// whether 57 bytes are a valid (canonical, on-curve) public key
pub fn valid_public_key(public: &[u8; 57]) -> bool {
    Curve::new().decode(public).is_some()
}
