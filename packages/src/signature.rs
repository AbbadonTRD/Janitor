//! Who signed a file, as Windows sees it.

use std::ffi::c_void;
use std::path::Path;
use windows::core::{HSTRING, PCWSTR};
use windows::Win32::Foundation::HWND;
use windows::Win32::Security::Cryptography::{szOID_ORGANIZATION_NAME, CertGetNameStringW, CERT_NAME_ATTR_TYPE};
use windows::Win32::Security::WinTrust::{
    WTHelperGetProvCertFromChain, WTHelperGetProvSignerFromChain, WTHelperProvDataFromStateData, WinVerifyTrust,
    WINTRUST_ACTION_GENERIC_VERIFY_V2, WINTRUST_DATA, WINTRUST_DATA_0, WINTRUST_DATA_REVOCATION_CHECKS, WINTRUST_FILE_INFO,
    WTD_CHOICE_FILE, WTD_REVOKE_NONE, WTD_REVOKE_WHOLECHAIN, WTD_STATEACTION_CLOSE, WTD_STATEACTION_VERIFY, WTD_UI_NONE,
};

/// Nobody could say whether the certificate was withdrawn. Windows itself starts such a file too.
const NO_ANSWER: [u32; 3] = [0x8009_2012, 0x8009_2013, 0x800B_010E];

/// Whether Windows trusts the signature in this file, and the certificate belongs to the organization `maker`.
pub fn is_from(file: &Path, maker: &str) -> bool {
    match check(file, WTD_REVOKE_WHOLECHAIN) {
        Err(code) if NO_ANSWER.contains(&code) => check(file, WTD_REVOKE_NONE),
        result => result,
    }
    .is_ok_and(|signer| signer == maker)
}

/// The organization that signed it, or why Windows does not trust it.
fn check(file: &Path, withdrawn: WINTRUST_DATA_REVOCATION_CHECKS) -> Result<String, u32> {
    let path = HSTRING::from(file);
    let mut info = WINTRUST_FILE_INFO {
        cbStruct: size_of::<WINTRUST_FILE_INFO>() as u32,
        pcwszFilePath: PCWSTR(path.as_ptr()),
        ..Default::default()
    };
    let mut data = WINTRUST_DATA {
        cbStruct: size_of::<WINTRUST_DATA>() as u32,
        dwUIChoice: WTD_UI_NONE,
        fdwRevocationChecks: withdrawn,
        dwUnionChoice: WTD_CHOICE_FILE,
        Anonymous: WINTRUST_DATA_0 { pFile: &mut info },
        dwStateAction: WTD_STATEACTION_VERIFY,
        ..Default::default()
    };
    let mut action = WINTRUST_ACTION_GENERIC_VERIFY_V2;
    // SAFETY: `path` and `info` live until the end. What the helpers return belongs to the state, which is closed last.
    unsafe {
        let code = WinVerifyTrust(HWND::default(), &mut action, (&raw mut data).cast::<c_void>());
        let signer = if code == 0 { organization(&data) } else { None };
        data.dwStateAction = WTD_STATEACTION_CLOSE;
        WinVerifyTrust(HWND::default(), &mut action, (&raw mut data).cast::<c_void>());
        if code == 0 { Ok(signer.unwrap_or_default()) } else { Err(code as u32) }
    }
}

/// SAFETY: `data` comes from a check that went well and is not closed yet.
unsafe fn organization(data: &WINTRUST_DATA) -> Option<String> {
    let all = unsafe { WTHelperProvDataFromStateData(data.hWVTStateData) };
    let signer = if all.is_null() { return None } else { unsafe { WTHelperGetProvSignerFromChain(all, 0, false, 0) } };
    let own = if signer.is_null() { return None } else { unsafe { WTHelperGetProvCertFromChain(signer, 0).as_ref() } };
    let certificate = own.map(|c| c.pCert).filter(|c| !c.is_null())?;
    let mut name = [0; 256];
    let kind = Some(szOID_ORGANIZATION_NAME.as_ptr().cast::<c_void>());
    // The length counts the zero at the end.
    let length = unsafe { CertGetNameStringW(certificate, CERT_NAME_ATTR_TYPE, 0, kind, Some(&mut name)) } as usize;
    Some(String::from_utf16_lossy(&name[..length.saturating_sub(1)]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_unchanged_file_of_the_right_maker_passes() {
        let signed = Path::new(r"C:\Windows\explorer.exe");
        assert!(is_from(signed, "Microsoft Corporation"), "{:?}", check(signed, WTD_REVOKE_WHOLECHAIN));
        for other in ["Microsoft", "Lost Coast Labs, Inc.", ""] {
            assert!(!is_from(signed, other), "{other}");
        }
        // Not signed at all, and not even there.
        let own = std::env::current_exe().unwrap();
        assert!(!is_from(&own, "Microsoft Corporation") && !is_from(&own, ""));
        assert!(!is_from(Path::new(r"C:\not there.exe"), ""));

        let folder = tempfile::tempdir().unwrap();
        let copy = folder.path().join("copy.exe");
        let mut bytes = std::fs::read(signed).unwrap();
        std::fs::write(&copy, &bytes).unwrap();
        assert!(is_from(&copy, "Microsoft Corporation"));
        let middle = bytes.len() / 2;
        bytes[middle] ^= 1;
        std::fs::write(&copy, &bytes).unwrap();
        assert!(!is_from(&copy, "Microsoft Corporation"));
    }
}
