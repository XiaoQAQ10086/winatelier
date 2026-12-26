//! File/text hashing helpers used by the M2 tools (file checksums, duplicate
//! finder, report integrity). MD5 / SHA-1 / SHA-256 / SHA-512 go through
//! Windows CNG (`bcrypt.dll`); CRC32 (IEEE) is implemented here.
//!
//! All functions are pure computations over caller-provided bytes/paths and
//! never modify the file system.

use std::fs::File;
use std::io::{Read, Write};
use std::path::Path;

use windows_sys::Win32::Security::Cryptography::{
    BCRYPT_ALG_HANDLE, BCRYPT_HASH_HANDLE, BCRYPT_MD5_ALGORITHM, BCRYPT_SHA1_ALGORITHM,
    BCRYPT_SHA256_ALGORITHM, BCRYPT_SHA512_ALGORITHM, BCryptCloseAlgorithmProvider,
    BCryptCreateHash, BCryptDestroyHash, BCryptFinishHash, BCryptHashData,
    BCryptOpenAlgorithmProvider,
};

use windows_sys::Win32::Foundation::HANDLE;
use windows_sys::Win32::Security::Cryptography::{
    CERT_NAME_SIMPLE_DISPLAY_TYPE, CertGetNameStringW,
};
use windows_sys::Win32::Security::WinTrust::{
    WINTRUST_ACTION_GENERIC_VERIFY_V2, WINTRUST_CATALOG_INFO, WINTRUST_DATA, WINTRUST_DATA_0,
    WINTRUST_FILE_INFO, WTD_CACHE_ONLY_URL_RETRIEVAL, WTD_CHOICE_CATALOG, WTD_CHOICE_FILE,
    WTD_REVOCATION_CHECK_NONE, WTD_REVOKE_NONE, WTD_SAFER_FLAG, WTD_STATEACTION_CLOSE,
    WTD_STATEACTION_VERIFY, WTD_UI_NONE, WTD_UICONTEXT_EXECUTE, WTHelperGetProvSignerFromChain,
    WTHelperProvDataFromStateData, WinVerifyTrust,
};

use crate::{WinError, last_error};

/// Supported digest algorithms.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum HashAlg {
    Md5,
    Sha1,
    Sha256,
    Sha512,
}

impl HashAlg {
    pub const ALL: [HashAlg; 4] = [
        HashAlg::Md5,
        HashAlg::Sha1,
        HashAlg::Sha256,
        HashAlg::Sha512,
    ];

    /// Short display label (`MD5`, `SHA-1`, `SHA-256`, `SHA-512`).
    pub fn label(self) -> &'static str {
        match self {
            HashAlg::Md5 => "MD5",
            HashAlg::Sha1 => "SHA-1",
            HashAlg::Sha256 => "SHA-256",
            HashAlg::Sha512 => "SHA-512",
        }
    }

    /// Digest size in bytes.
    pub fn len_bytes(self) -> usize {
        match self {
            HashAlg::Md5 => 16,
            HashAlg::Sha1 => 20,
            HashAlg::Sha256 => 32,
            HashAlg::Sha512 => 64,
        }
    }

    fn alg_id(self) -> windows_sys::core::PCWSTR {
        match self {
            HashAlg::Md5 => BCRYPT_MD5_ALGORITHM,
            HashAlg::Sha1 => BCRYPT_SHA1_ALGORITHM,
            HashAlg::Sha256 => BCRYPT_SHA256_ALGORITHM,
            HashAlg::Sha512 => BCRYPT_SHA512_ALGORITHM,
        }
    }
}

fn status_err(status: i32) -> WinError {
    // BCrypt returns NTSTATUS codes; low 16 bits are usable as HRESULT-like
    // error codes for display. Keep the raw value so callers can compare.
    WinError(status as u32)
}

/// RAII pair of CNG handles: algorithm provider + hash object.
struct Hasher {
    alg: BCRYPT_ALG_HANDLE,
    hash: BCRYPT_HASH_HANDLE,
}

impl Hasher {
    fn new(alg: HashAlg) -> Result<Self, WinError> {
        let mut alg_handle: BCRYPT_ALG_HANDLE = std::ptr::null_mut();
        // SAFETY: valid algorithm id (static NUL-terminated wide string), null
        // implementation selects the default provider, out-pointer is valid.
        let status = unsafe {
            BCryptOpenAlgorithmProvider(&mut alg_handle, alg.alg_id(), std::ptr::null(), 0)
        };
        if status < 0 {
            return Err(status_err(status));
        }
        let mut hash_handle: BCRYPT_HASH_HANDLE = std::ptr::null_mut();
        // SAFETY: algorithm handle came from BCryptOpenAlgorithmProvider; no
        // object buffer is supplied so CNG allocates it (pbhashobject = null).
        let status = unsafe {
            BCryptCreateHash(
                alg_handle,
                &mut hash_handle,
                std::ptr::null_mut(),
                0,
                std::ptr::null(),
                0,
                0,
            )
        };
        if status < 0 {
            // SAFETY: alg_handle is a valid provider handle.
            unsafe {
                BCryptCloseAlgorithmProvider(alg_handle, 0);
            }
            return Err(status_err(status));
        }
        Ok(Self {
            alg: alg_handle,
            hash: hash_handle,
        })
    }

    fn update(&mut self, data: &[u8]) -> Result<(), WinError> {
        // BCryptHashData takes a u32 length; feed in bounded chunks so large
        // files never overflow the length parameter.
        for chunk in data.chunks(1 << 30) {
            // SAFETY: hash handle is valid; chunk pointer/length describe a
            // live borrowed slice.
            let status =
                unsafe { BCryptHashData(self.hash, chunk.as_ptr(), chunk.len() as u32, 0) };
            if status < 0 {
                return Err(status_err(status));
            }
        }
        Ok(())
    }

    fn finish(self, out_len: usize) -> Result<Vec<u8>, WinError> {
        let mut out = vec![0u8; out_len];
        // SAFETY: hash handle is valid; out holds out_len writable bytes.
        let status = unsafe { BCryptFinishHash(self.hash, out.as_mut_ptr(), out_len as u32, 0) };
        if status < 0 {
            return Err(status_err(status));
        }
        Ok(out)
    }
}

impl Drop for Hasher {
    fn drop(&mut self) {
        // SAFETY: both handles were created by CNG and are destroyed once.
        unsafe {
            BCryptDestroyHash(self.hash);
            BCryptCloseAlgorithmProvider(self.alg, 0);
        }
    }
}

/// Hash an in-memory buffer with the given algorithm.
pub fn hash_bytes(alg: HashAlg, data: &[u8]) -> Result<Vec<u8>, WinError> {
    let mut h = Hasher::new(alg)?;
    h.update(data)?;
    h.finish(alg.len_bytes())
}

/// Hash a file's contents, streaming it in 1 MiB chunks.
pub fn hash_file(alg: HashAlg, path: &Path) -> Result<Vec<u8>, WinError> {
    let mut file = File::open(path).map_err(|_| last_error())?;
    let mut h = Hasher::new(alg)?;
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let n = file.read(&mut buf).map_err(|_| last_error())?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n])?;
    }
    h.finish(alg.len_bytes())
}

/// Lowercase hexadecimal encoding of a digest.
pub fn hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(DIGITS[(b >> 4) as usize] as char);
        out.push(DIGITS[(b & 0x0f) as usize] as char);
    }
    out
}

/// Convenience: hash bytes and return the lowercase hex string.
pub fn hex_digest(alg: HashAlg, data: &[u8]) -> Result<String, WinError> {
    Ok(hex(&hash_bytes(alg, data)?))
}

/// Convenience: hash a file and return the lowercase hex string.
pub fn hex_file(alg: HashAlg, path: &Path) -> Result<String, WinError> {
    Ok(hex(&hash_file(alg, path)?))
}

/// Single-pass streaming digests for a file (MD5, SHA-1, SHA-256, SHA-512, CRC-32).
#[derive(Clone, Debug)]
pub struct FileDigests {
    pub md5: String,
    pub sha1: String,
    pub sha256: String,
    pub sha512: String,
    pub crc32: u32,
}

/// Compute MD5, SHA-1, SHA-256, SHA-512, and IEEE CRC-32 in a single sequential
/// 1 MiB streaming pass over `path` (5× fewer disk reads than calling each separately).
pub fn hash_all_file(path: &Path) -> Result<FileDigests, WinError> {
    let mut file = File::open(path).map_err(|_| last_error())?;
    let mut h_md5 = Hasher::new(HashAlg::Md5)?;
    let mut h_sha1 = Hasher::new(HashAlg::Sha1)?;
    let mut h_sha256 = Hasher::new(HashAlg::Sha256)?;
    let mut h_sha512 = Hasher::new(HashAlg::Sha512)?;
    let mut crc = 0xFFFF_FFFFu32;
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let n = file.read(&mut buf).map_err(|_| last_error())?;
        if n == 0 {
            break;
        }
        let chunk = &buf[..n];
        h_md5.update(chunk)?;
        h_sha1.update(chunk)?;
        h_sha256.update(chunk)?;
        h_sha512.update(chunk)?;
        for &byte in chunk {
            crc ^= u32::from(byte);
            for _ in 0..8 {
                let mask = (crc & 1).wrapping_neg();
                crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
            }
        }
    }
    Ok(FileDigests {
        md5: hex(&h_md5.finish(HashAlg::Md5.len_bytes())?),
        sha1: hex(&h_sha1.finish(HashAlg::Sha1.len_bytes())?),
        sha256: hex(&h_sha256.finish(HashAlg::Sha256.len_bytes())?),
        sha512: hex(&h_sha512.finish(HashAlg::Sha512.len_bytes())?),
        crc32: !crc,
    })
}

/// CRC-32 (IEEE 802.3, reflected polynomial 0xEDB88320) as used by ZIP.
pub fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &byte in data {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

/// Hash a file and write the digest hex to a writer (used for `.sha256`-style
/// sidecar exports). Returns the number of bytes written.
pub fn write_hex_digest<W: Write>(
    alg: HashAlg,
    path: &Path,
    mut out: W,
) -> Result<usize, WinError> {
    let line = format!("{}  {}\r\n", hex_file(alg, path)?, path.display());
    out.write(line.as_bytes()).map_err(|_| last_error())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_vectors_for_abc() {
        assert_eq!(
            hex_digest(HashAlg::Md5, b"abc").unwrap(),
            "900150983cd24fb0d6963f7d28e17f72"
        );
        assert_eq!(
            hex_digest(HashAlg::Sha1, b"abc").unwrap(),
            "a9993e364706816aba3e25717850c26c9cd0d89d"
        );
        assert_eq!(
            hex_digest(HashAlg::Sha256, b"abc").unwrap(),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(
            hex_digest(HashAlg::Sha512, b"abc").unwrap(),
            "ddaf35a193617abacc417349ae20413112e6fa4e89a97ea20a9eeee64b55d39a\
             2192992a274fc1a836ba3c23a3feebbd454d4423643ce80e2a9ac94fa54ca49f"
        );
    }

    #[test]
    fn empty_input_and_chunked_update_match() {
        assert_eq!(
            hex_digest(HashAlg::Sha256, b"").unwrap(),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        // Streaming in odd-sized chunks yields the same digest.
        let data: Vec<u8> = (0..10_000u32).map(|i| (i * 31 % 251) as u8).collect();
        let one_shot = hash_bytes(HashAlg::Sha256, &data).unwrap();
        let mut h = Hasher::new(HashAlg::Sha256).unwrap();
        for chunk in data.chunks(977) {
            h.update(chunk).unwrap();
        }
        assert_eq!(h.finish(32).unwrap(), one_shot);
    }

    #[test]
    fn file_hash_matches_buffer_hash_and_crc32_vector() {
        let dir = std::env::temp_dir().join(format!("wa-hash-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("sample.bin");
        let payload = b"WinAtelier M2 file hashing test payload \x00\x01\x02";
        std::fs::write(&file, payload).unwrap();
        assert_eq!(
            hash_file(HashAlg::Sha256, &file).unwrap(),
            hash_bytes(HashAlg::Sha256, payload).unwrap()
        );
        assert_eq!(
            hex_file(HashAlg::Md5, &file).unwrap(),
            hex_digest(HashAlg::Md5, payload).unwrap()
        );
        assert!(hash_file(HashAlg::Sha256, &dir.join("missing.bin")).is_err());
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
        assert_eq!(crc32(b""), 0);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn all_algorithms_report_expected_digest_lengths() {
        for alg in HashAlg::ALL {
            let digest = hash_bytes(alg, b"length probe").unwrap();
            assert_eq!(digest.len(), alg.len_bytes(), "{}", alg.label());
            assert_eq!(hex(&digest).len(), alg.len_bytes() * 2);
        }
    }
}

// ---------------------------------------------------------------------------
// Authenticode signature verification (WinVerifyTrust)
// ---------------------------------------------------------------------------

const TRUST_E_NOSIGNATURE: u32 = 0x800B_0100;
const TRUST_E_SUBJECT_FORM_UNKNOWN: u32 = 0x800B_0003;

/// Outcome of `WinVerifyTrust` for a file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SignatureStatus {
    /// The file has a valid Authenticode signature trusted by the system.
    Valid,
    /// The file is not signed.
    NotSigned,
    /// Signed but not trusted (expired/revoked/unknown root/...).
    Untrusted(u32),
}

impl SignatureStatus {
    pub fn label_zh(&self) -> &'static str {
        match self {
            SignatureStatus::Valid => "已签名且可信",
            SignatureStatus::NotSigned => "未签名",
            SignatureStatus::Untrusted(_) => "签名无效或不受信任",
        }
    }

    pub fn is_trusted(&self) -> bool {
        matches!(self, SignatureStatus::Valid)
    }
}

/// Signature verification result for a file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SignatureInfo {
    pub status: SignatureStatus,
    /// Signer's simple display name (e.g. `Microsoft Windows`) when the
    /// signature could be verified and the certificate is available.
    pub signer: Option<String>,
    /// Raw HRESULT returned by WinVerifyTrust (0 on success).
    pub raw_code: u32,
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Extract the primary signer's certificate display name from a verification
/// state handle.
///
/// # Safety
/// `state` must be the `hWVTStateData` handle returned by a successful
/// WinVerifyTrust call that has not yet been closed.
unsafe fn signer_from_state(state: HANDLE) -> Option<String> {
    // SAFETY: all pointers are null-checked before dereferencing; the state
    // handle stays valid until WTD_STATEACTION_CLOSE.
    unsafe {
        let prov = WTHelperProvDataFromStateData(state);
        if prov.is_null() {
            return None;
        }
        let sgnr = WTHelperGetProvSignerFromChain(prov, 0, 0, 0);
        if sgnr.is_null() {
            return None;
        }
        let sgnr = &*sgnr;
        if sgnr.csCertChain == 0 || sgnr.pasCertChain.is_null() {
            return None;
        }
        let cert = &*sgnr.pasCertChain;
        if cert.pCert.is_null() {
            return None;
        }
        let len = CertGetNameStringW(
            cert.pCert,
            CERT_NAME_SIMPLE_DISPLAY_TYPE,
            0,
            std::ptr::null(),
            std::ptr::null_mut(),
            0,
        );
        if len <= 1 {
            return None;
        }
        let mut buf = vec![0u16; len as usize];
        let written = CertGetNameStringW(
            cert.pCert,
            CERT_NAME_SIMPLE_DISPLAY_TYPE,
            0,
            std::ptr::null(),
            buf.as_mut_ptr(),
            len,
        );
        if written <= 1 {
            return None;
        }
        let units = (written as usize - 1).min(buf.len());
        Some(String::from_utf16_lossy(&buf[..units]))
    }
}

/// Fallback verification for catalog-signed Windows system binaries (e.g. `cmd.exe`)
/// using `CryptCATAdmin*` + `WinVerifyTrust(WTD_CHOICE_CATALOG)`.
unsafe fn verify_catalog_signature(path: &Path, wpath: &[u16]) -> Option<SignatureInfo> {
    use std::os::windows::io::AsRawHandle;

    #[repr(C)]
    struct CatalogInfo {
        cb_struct: u32,
        wsz_catalog_file: [u16; 260],
    }

    #[link(name = "wintrust")]
    unsafe extern "system" {
        fn CryptCATAdminAcquireContext2(
            ph_cat_admin: *mut isize,
            pg_subsystem: *const std::ffi::c_void,
            pwsz_hash_algorithm: *const u16,
            p_strong_hash_policy: *const std::ffi::c_void,
            dw_flags: u32,
        ) -> i32;
        fn CryptCATAdminReleaseContext(h_cat_admin: isize, dw_flags: u32) -> i32;
        fn CryptCATAdminCalcHashFromFileHandle2(
            h_cat_admin: isize,
            h_file: HANDLE,
            pcb_hash: *mut u32,
            pb_hash: *mut u8,
            dw_flags: u32,
        ) -> i32;
        fn CryptCATAdminEnumCatalogFromHash(
            h_cat_admin: isize,
            pb_hash: *const u8,
            cb_hash: u32,
            dw_flags: u32,
            ph_prev_cat_info: *mut isize,
        ) -> isize;
        fn CryptCATAdminReleaseCatalogContext(
            h_cat_admin: isize,
            h_cat_info: isize,
            dw_flags: u32,
        ) -> i32;
        fn CryptCATCatalogInfoFromContext(
            h_cat_info: isize,
            ps_cat_info: *mut CatalogInfo,
            dw_flags: u32,
        ) -> i32;
    }

    let file = File::open(path).ok()?;
    let h_file = file.as_raw_handle() as HANDLE;

    let mut h_admin: isize = 0;
    let alg = wide("SHA256");
    if unsafe {
        CryptCATAdminAcquireContext2(
            &mut h_admin,
            std::ptr::null(),
            alg.as_ptr(),
            std::ptr::null(),
            0,
        )
    } == 0
    {
        return None;
    }
    let mut hash_len = 0u32;
    let _ = unsafe {
        CryptCATAdminCalcHashFromFileHandle2(
            h_admin,
            h_file,
            &mut hash_len,
            std::ptr::null_mut(),
            0,
        )
    };
    if hash_len == 0 || hash_len > 256 {
        unsafe { CryptCATAdminReleaseContext(h_admin, 0) };
        return None;
    }
    let mut hash = vec![0u8; hash_len as usize];
    if unsafe {
        CryptCATAdminCalcHashFromFileHandle2(h_admin, h_file, &mut hash_len, hash.as_mut_ptr(), 0)
    } == 0
    {
        unsafe { CryptCATAdminReleaseContext(h_admin, 0) };
        return None;
    }
    hash.truncate(hash_len as usize);

    let mut h_cat = unsafe {
        CryptCATAdminEnumCatalogFromHash(
            h_admin,
            hash.as_ptr(),
            hash.len() as u32,
            0,
            std::ptr::null_mut(),
        )
    };
    let member_tag_hex = hex(&hash).to_ascii_uppercase();
    let w_tag = wide(&member_tag_hex);
    let mut last_err: Option<SignatureInfo> = None;

    while h_cat != 0 {
        let mut cat_info = CatalogInfo {
            cb_struct: std::mem::size_of::<CatalogInfo>() as u32,
            wsz_catalog_file: [0u16; 260],
        };
        let got_info = unsafe { CryptCATCatalogInfoFromContext(h_cat, &mut cat_info, 0) } != 0;
        if got_info {
            let mut wci: WINTRUST_CATALOG_INFO = unsafe { std::mem::zeroed() };
            wci.cbStruct = std::mem::size_of::<WINTRUST_CATALOG_INFO>() as u32;
            wci.pcwszCatalogFilePath = cat_info.wsz_catalog_file.as_ptr();
            wci.pcwszMemberFilePath = wpath.as_ptr();
            wci.pcwszMemberTag = w_tag.as_ptr();
            wci.pbCalculatedFileHash = hash.as_mut_ptr();
            wci.cbCalculatedFileHash = hash.len() as u32;
            wci.hCatAdmin = h_admin;

            let mut data: WINTRUST_DATA = unsafe { std::mem::zeroed() };
            data.cbStruct = std::mem::size_of::<WINTRUST_DATA>() as u32;
            data.dwUIChoice = WTD_UI_NONE;
            data.fdwRevocationChecks = WTD_REVOKE_NONE;
            data.dwUnionChoice = WTD_CHOICE_CATALOG;
            data.Anonymous = WINTRUST_DATA_0 { pCatalog: &mut wci };
            data.dwStateAction = WTD_STATEACTION_VERIFY;
            data.dwProvFlags =
                WTD_CACHE_ONLY_URL_RETRIEVAL | WTD_REVOCATION_CHECK_NONE | WTD_SAFER_FLAG;
            data.dwUIContext = WTD_UICONTEXT_EXECUTE;

            let mut action = WINTRUST_ACTION_GENERIC_VERIFY_V2;
            let status = unsafe {
                WinVerifyTrust(
                    std::ptr::null_mut(),
                    &mut action,
                    (&mut data as *mut WINTRUST_DATA).cast(),
                )
            };
            let raw = status as u32;
            let signer = if status == 0 {
                unsafe { signer_from_state(data.hWVTStateData) }
            } else {
                None
            };
            data.dwStateAction = WTD_STATEACTION_CLOSE;
            unsafe {
                WinVerifyTrust(
                    std::ptr::null_mut(),
                    &mut action,
                    (&mut data as *mut WINTRUST_DATA).cast(),
                );
            }
            if status == 0 {
                unsafe {
                    CryptCATAdminReleaseCatalogContext(h_admin, h_cat, 0);
                    CryptCATAdminReleaseContext(h_admin, 0);
                }
                return Some(SignatureInfo {
                    status: SignatureStatus::Valid,
                    signer,
                    raw_code: raw,
                });
            }
            if raw != TRUST_E_NOSIGNATURE && raw != TRUST_E_SUBJECT_FORM_UNKNOWN {
                last_err = Some(SignatureInfo {
                    status: SignatureStatus::Untrusted(raw),
                    signer: None,
                    raw_code: raw,
                });
            }
        }
        let mut prev = h_cat;
        h_cat = unsafe {
            CryptCATAdminEnumCatalogFromHash(
                h_admin,
                hash.as_ptr(),
                hash.len() as u32,
                0,
                &mut prev,
            )
        };
    }
    unsafe { CryptCATAdminReleaseContext(h_admin, 0) };
    last_err
}

/// Verify the Authenticode signature of an executable/DLL/MSI file.
///
/// Uses `WinVerifyTrust` with the generic verify-v2 policy (falling back to
/// Windows Security Catalog verification for catalog-signed OS binaries), no UI,
/// and no network revocation lookups so it works offline and never blocks.
pub fn verify_signature(path: &Path) -> SignatureInfo {
    if !path.is_file() {
        return SignatureInfo {
            status: SignatureStatus::Untrusted(2), // ERROR_FILE_NOT_FOUND
            signer: None,
            raw_code: 2,
        };
    }
    let wpath = wide(&path.to_string_lossy());
    // SAFETY: plain zero-initialised WinTrust structs; pointers reference live
    // local variables for the duration of the calls.
    unsafe {
        let mut file: WINTRUST_FILE_INFO = std::mem::zeroed();
        file.cbStruct = std::mem::size_of::<WINTRUST_FILE_INFO>() as u32;
        file.pcwszFilePath = wpath.as_ptr();

        let mut data: WINTRUST_DATA = std::mem::zeroed();
        data.cbStruct = std::mem::size_of::<WINTRUST_DATA>() as u32;
        data.dwUIChoice = WTD_UI_NONE;
        data.fdwRevocationChecks = WTD_REVOKE_NONE;
        data.dwUnionChoice = WTD_CHOICE_FILE;
        data.Anonymous = WINTRUST_DATA_0 { pFile: &mut file };
        data.dwStateAction = WTD_STATEACTION_VERIFY;
        data.dwProvFlags =
            WTD_CACHE_ONLY_URL_RETRIEVAL | WTD_REVOCATION_CHECK_NONE | WTD_SAFER_FLAG;
        data.dwUIContext = WTD_UICONTEXT_EXECUTE;

        let mut action = WINTRUST_ACTION_GENERIC_VERIFY_V2;
        let status = WinVerifyTrust(
            std::ptr::null_mut(),
            &mut action,
            (&mut data as *mut WINTRUST_DATA).cast(),
        );
        let raw = status as u32;
        let signer = if status == 0 {
            signer_from_state(data.hWVTStateData)
        } else {
            None
        };
        // Release the verification state allocated above.
        data.dwStateAction = WTD_STATEACTION_CLOSE;
        WinVerifyTrust(
            std::ptr::null_mut(),
            &mut action,
            (&mut data as *mut WINTRUST_DATA).cast(),
        );
        if raw == TRUST_E_NOSIGNATURE
            && let Some(cat) = verify_catalog_signature(path, &wpath)
        {
            return cat;
        }
        let status = if status == 0 {
            SignatureStatus::Valid
        } else if raw == TRUST_E_NOSIGNATURE || raw == TRUST_E_SUBJECT_FORM_UNKNOWN {
            SignatureStatus::NotSigned
        } else {
            SignatureStatus::Untrusted(raw)
        };
        SignatureInfo {
            status,
            signer,
            raw_code: raw,
        }
    }
}

#[cfg(test)]
mod signature_tests {
    use super::*;

    #[test]
    fn unsigned_temp_file_reports_not_signed() {
        let dir = std::env::temp_dir().join(format!("wa-sig-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("unsigned.bin");
        std::fs::write(&file, b"plain bytes, no signature").unwrap();
        let info = verify_signature(&file);
        assert_eq!(info.status, SignatureStatus::NotSigned, "{info:?}");
        assert!(info.signer.is_none());
        assert_eq!(SignatureStatus::NotSigned.label_zh(), "未签名");
        // Missing file is reported without panicking.
        let missing = verify_signature(&dir.join("missing.exe"));
        assert!(!missing.status.is_trusted());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn system_binary_signature_has_microsoft_signer() {
        let notepad = Path::new(r"C:\Windows\System32\notepad.exe");
        if !notepad.is_file() {
            return;
        }
        let info = verify_signature(notepad);
        // Windows 11 may ship some inbox binaries catalog-signed only; when an
        // embedded signature is present it must verify with a signer name.
        if info.status == SignatureStatus::Valid {
            let signer = info.signer.expect("valid signature must expose a signer");
            assert!(
                signer.to_lowercase().contains("microsoft"),
                "signer: {signer}"
            );
            assert!(SignatureStatus::Valid.is_trusted());
        } else {
            assert_eq!(info.status, SignatureStatus::NotSigned, "{info:?}");
        }
    }
}
