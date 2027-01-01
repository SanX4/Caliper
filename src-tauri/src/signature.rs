//! Whether a list of files comes from who makes the releases. The key is public;
//! the secret half never leaves its owner, and is the one that signs the Android
//! app: scripts/android-release.ps1.

use std::ptr::{null, null_mut};
use windows_sys::Win32::Security::Cryptography::*;

/// The modulus of the RSA key. Its exponent is 65537.
pub const RELEASE_KEY: &[u8] = include_bytes!("../release-key.bin");

pub struct Sha256(BCRYPT_HASH_HANDLE);

impl Sha256 {
    pub fn new() -> Self {
        let mut hash = null_mut();
        let failed = unsafe { BCryptCreateHash(BCRYPT_SHA256_ALG_HANDLE, &mut hash, null_mut(), 0, null(), 0, 0) };
        assert_eq!(failed, 0, "Windows always has SHA-256");
        Sha256(hash)
    }

    pub fn add(&mut self, data: &[u8]) {
        unsafe { BCryptHashData(self.0, data.as_ptr(), data.len() as u32, 0) };
    }

    pub fn finish(self) -> [u8; 32] {
        let mut out = [0; 32];
        unsafe { BCryptFinishHash(self.0, out.as_mut_ptr(), 32, 0) };
        out
    }
}

impl Drop for Sha256 {
    fn drop(&mut self) {
        unsafe { BCryptDestroyHash(self.0) };
    }
}

pub fn holds(key: &[u8], data: &[u8], signature: &[u8]) -> bool {
    let mut hash = Sha256::new();
    hash.add(data);
    let hash = hash.finish();
    // Six numbers, the exponent, the modulus: BCRYPT_RSAKEY_BLOB.
    let head = [BCRYPT_RSAPUBLIC_MAGIC, key.len() as u32 * 8, 3, key.len() as u32, 0, 0];
    let mut blob: Vec<u8> = head.iter().flat_map(|n| n.to_le_bytes()).collect();
    blob.extend([1, 0, 1]);
    blob.extend(key);
    let padding = BCRYPT_PKCS1_PADDING_INFO { pszAlgId: BCRYPT_SHA256_ALGORITHM };
    unsafe {
        let mut handle = null_mut();
        let (kind, size) = (BCRYPT_RSAPUBLIC_BLOB, blob.len() as u32);
        if BCryptImportKeyPair(BCRYPT_RSA_ALG_HANDLE, null_mut(), kind, &mut handle, blob.as_ptr(), size, 0) != 0 {
            return false;
        }
        let (length, padding) = (signature.len() as u32, (&raw const padding).cast());
        let answer = BCryptVerifySignature(handle, padding, hash.as_ptr(), 32, signature.as_ptr(), length, BCRYPT_PAD_PKCS1);
        BCryptDestroyKey(handle);
        answer == 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Made with OpenSSL and a key that was thrown away.
    const KEY: &[u8] = include_bytes!("../tests/signed/key.bin");
    const LIST: &[u8] = include_bytes!("../tests/signed/SHA256SUMS.txt");
    const SIGNATURE: &[u8] = include_bytes!("../tests/signed/SHA256SUMS.txt.sig");

    #[test]
    fn a_signature_holds_for_one_list_and_one_key() {
        assert!(holds(KEY, LIST, SIGNATURE));
        assert!(!holds(RELEASE_KEY, LIST, SIGNATURE));
        assert!(!holds(KEY, &LIST[1..], SIGNATURE));
        for wrong in [&SIGNATURE[1..], &[], &[0; 384]] {
            assert!(!holds(KEY, LIST, wrong));
        }
        let mut bent = SIGNATURE.to_vec();
        bent[200] ^= 1;
        assert!(!holds(KEY, LIST, &bent));
    }

    #[test]
    fn the_release_key_is_one() {
        assert_eq!((RELEASE_KEY.len(), RELEASE_KEY[0] >> 7, RELEASE_KEY[383] & 1), (384, 1, 1));
        let mut hash = Sha256::new();
        hash.add(b"abc");
        assert_eq!(hash.finish()[..4], [0xba, 0x78, 0x16, 0xbf]);
    }
}
