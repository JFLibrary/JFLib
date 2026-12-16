// encrypt -- how a document is encrypted when it is written (Document::set_encryption) or
// written again in full (edit::Update::save_full): the standard security handler of ISO 32000-2
// (7.6.4) with AES-256 (revision 6, PDF 2.0; in a PDF 1.7 file with Adobe's extension level 8,
// as qpdf writes it) or AES-128 (revision 4, for readers older than Acrobat X).  RC4 is not
// written (pdf::read still opens it).
//
//   Encryption::aes256(user, owner)      the user password opens the file, the owner password
//   Encryption::aes128(user, owner)      also lifts the permissions; an empty owner password is
//                                        the user password (as qpdf has it)
//     .permissions(Permissions::PRINT | Permissions::COPY)       what the user may do (all)
//     .encrypt_metadata(false)           XMP metadata stays readable (encrypted)
//     .with_seed(seed)                   the 32 bytes the key, the salts and the IDs come from
//   Permissions   PRINT, MODIFY, COPY, ANNOTATE, FILL_FORMS, ACCESSIBILITY, ASSEMBLE, PRINT_HIGH,
//                 ALL, NONE; from_p / p: the /P value of a file (read::Document::permissions)
//
// Passwords of AES-256 are UTF-8, truncated to 127 bytes as ISO 32000-2 says (SASLprep is not
// applied, as pdf::read does not); those of AES-128 are PDFDocEncoding (as qpdf and Acrobat take
// them: "€" yes, a no-break space no; other characters are refused) and only their first 32 bytes
// count.  User and owner passwords that are the same after the cut are refused unless they are
// the same (an empty owner password): the user's would open the file as the owner's.
// The key, the salts and the file ID come from the system's random numbers (plat::fill_random),
// or from the seed given: the same document, the same options and the same seed give the same
// bytes, and the file key of AES-256 is the seed's, so a seed must be as secret and as random as
// a key: one seed for two documents gives both the same key, and a seed used again when the
// passwords change keeps the old key (who knew it still decrypts).  Leave the seed out for real
// encryption on the systems that have random numbers; fixed seeds are for output that must be
// reproducible, as in tests.  The browser has no random numbers of plat, so there with_seed is needed
// (from the page's crypto.getRandomValues).  Permissions are the file's request to the viewer;
// nothing in the format enforces them.

use alloc::string::String;
use core::fmt;

/// the cipher of an encrypted document
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Cipher {
    /// AES-256 (security handler revision 6): what readers since Acrobat X open
    Aes256,
    /// AES-128 (revision 4): for older readers; its password hash (MD5) is weaker
    Aes128,
}

/// what a user who opened the document with the user password may do (ISO 32000-1, Table 22)
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Permissions(u32);

impl Permissions {
    /// print (in low quality without PRINT_HIGH)
    pub const PRINT: Permissions = Permissions(1 << 2);
    /// change the document otherwise than ANNOTATE, FILL_FORMS and ASSEMBLE allow
    pub const MODIFY: Permissions = Permissions(1 << 3);
    /// copy or extract text and graphics
    pub const COPY: Permissions = Permissions(1 << 4);
    /// add or change annotations, fill in forms (with MODIFY: create fields)
    pub const ANNOTATE: Permissions = Permissions(1 << 5);
    /// fill in forms and sign, also without ANNOTATE
    pub const FILL_FORMS: Permissions = Permissions(1 << 8);
    /// extract text and graphics for accessibility
    pub const ACCESSIBILITY: Permissions = Permissions(1 << 9);
    /// insert, rotate, delete pages, bookmarks and thumbnails
    pub const ASSEMBLE: Permissions = Permissions(1 << 10);
    /// print in full quality
    pub const PRINT_HIGH: Permissions = Permissions(1 << 11);
    /// nothing
    pub const NONE: Permissions = Permissions(0);
    /// everything
    pub const ALL: Permissions = Permissions(0xF3C);

    /// the permissions of a /P value (the bits of the eight above)
    pub fn from_p(p: u32) -> Permissions {
        Permissions(p & 0xF3C)
    }

    /// the /P value: these bits, bits 7 and 8 and 13 to 32 set as revisions 3 and later want
    pub fn p(self) -> u32 {
        (self.0 & 0xF3C) | 0xFFFF_F0C0
    }

    pub fn contains(self, other: Permissions) -> bool {
        self.0 & other.0 == other.0
    }
}

impl core::ops::BitOr for Permissions {
    type Output = Permissions;
    fn bitor(self, o: Permissions) -> Permissions {
        Permissions(self.0 | o.0)
    }
}

impl core::ops::BitOrAssign for Permissions {
    fn bitor_assign(&mut self, o: Permissions) {
        self.0 |= o.0;
    }
}

/// how a document is encrypted: the cipher, the passwords, the permissions
#[derive(Clone, PartialEq, Eq)]
pub struct Encryption {
    pub(crate) cipher: Cipher,
    pub(crate) user: String,
    pub(crate) owner: String,
    pub(crate) permissions: Permissions,
    pub(crate) encrypt_metadata: bool,
    pub(crate) seed: Option<[u8; 32]>,
}

// the passwords are not shown
impl fmt::Debug for Encryption {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Encryption").field("cipher", &self.cipher).field("permissions", &self.permissions).field("encrypt_metadata", &self.encrypt_metadata).finish_non_exhaustive()
    }
}

impl Encryption {
    /// AES-256 with these passwords, every permission, metadata encrypted
    pub fn aes256(user: &str, owner: &str) -> Encryption {
        Encryption::new(Cipher::Aes256, user, owner)
    }

    /// AES-128 with these passwords (PDFDocEncoding, the first 32 bytes count), every permission,
    /// metadata encrypted
    pub fn aes128(user: &str, owner: &str) -> Encryption {
        Encryption::new(Cipher::Aes128, user, owner)
    }

    fn new(cipher: Cipher, user: &str, owner: &str) -> Encryption {
        let owner = if owner.is_empty() { user } else { owner };
        Encryption { cipher, user: String::from(user), owner: String::from(owner), permissions: Permissions::ALL, encrypt_metadata: true, seed: None }
    }

    /// what the user password allows
    pub fn permissions(mut self, p: Permissions) -> Encryption {
        self.permissions = p;
        self
    }

    /// whether the XMP metadata is encrypted too (true)
    pub fn encrypt_metadata(mut self, on: bool) -> Encryption {
        self.encrypt_metadata = on;
        self
    }

    /// the bytes the key, the salts and the file ID come from (instead of the system's random
    /// numbers): the same document and the same seed give the same file.  Keep it as secret as a
    /// key, random, and fresh for each encryption (a seed used again when the passwords change
    /// keeps the old key): who knows the seed can decrypt without a password.  Fixed seeds are
    /// for reproducible output such as tests
    pub fn with_seed(mut self, seed: [u8; 32]) -> Encryption {
        self.seed = Some(seed);
        self
    }

    pub fn cipher(&self) -> Cipher {
        self.cipher
    }

    /// the seed, or 32 random bytes of the system (None in the browser, which has none)
    pub(crate) fn seed(&self) -> Option<[u8; 32]> {
        if let Some(s) = self.seed {
            return Some(s);
        }
        #[cfg(any(windows, target_os = "linux", target_vendor = "apple", target_os = "android"))]
        {
            Some(plat::random_bytes::<32>())
        }
        #[cfg(not(any(windows, target_os = "linux", target_vendor = "apple", target_os = "android")))]
        {
            None
        }
    }
}

/// n bytes for `what`, from the seed
pub(crate) fn derive(seed: &[u8; 32], what: &[u8]) -> [u8; 32] {
    let mut h = crypto::Sha256::new();
    h.update(b"jflib pdf encryption ");
    h.update(what);
    h.update(seed);
    h.finalize()
}
