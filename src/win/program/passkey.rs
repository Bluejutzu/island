//! Asks Windows for a passkey, and for the secret that only this one can make. It's on a
//! phone or a security key, so it's still there when the PC isn't.

use std::ptr;

use island::music::next::base64;
use windows::Win32::Foundation::HWND;
use windows::Win32::Networking::WindowsWebServices::*;
use windows::Win32::System::LibraryLoader::*;
use windows::core::{HRESULT, HSTRING, PCSTR, PCWSTR, s, w};

use super::lock::random;

/// Who it's for. Another name here would lock out every passkey there is.
const SITE: PCWSTR = w!("islandapp.dev");
/// What the secret is made from. The same goes for this.
const SALT: [u8; 32] = *b"island opens its backup with it\n";
const TIME: u32 = 3 * 60 * 1000;
/// Anything but the PC itself.
const AWAY: u32 = WEBAUTHN_CTAP_TRANSPORT_HYBRID
    | WEBAUTHN_CTAP_TRANSPORT_USB
    | WEBAUTHN_CTAP_TRANSPORT_NFC
    | WEBAUTHN_CTAP_TRANSPORT_BLE;

type Version = unsafe extern "system" fn() -> u32;
type Make = unsafe extern "system" fn(
    HWND,
    *const WEBAUTHN_RP_ENTITY_INFORMATION,
    *const WEBAUTHN_USER_ENTITY_INFORMATION,
    *const WEBAUTHN_COSE_CREDENTIAL_PARAMETERS,
    *const WEBAUTHN_CLIENT_DATA,
    *const WEBAUTHN_AUTHENTICATOR_MAKE_CREDENTIAL_OPTIONS,
    *mut *mut WEBAUTHN_CREDENTIAL_ATTESTATION,
) -> HRESULT;
type Get = unsafe extern "system" fn(
    HWND,
    PCWSTR,
    *const WEBAUTHN_CLIENT_DATA,
    *const WEBAUTHN_AUTHENTICATOR_GET_ASSERTION_OPTIONS,
    *mut *mut WEBAUTHN_ASSERTION,
) -> HRESULT;
type Free<T> = unsafe extern "system" fn(*const T);

/// One of Windows' own for passkeys. The island has to start without them too, as older ones
/// don't have that file.
///
/// # Safety
/// `T` has to be what the function with this name is.
unsafe fn find<T: Copy>(name: PCSTR) -> Option<T> {
    const { assert!(size_of::<T>() == size_of::<usize>()) };
    unsafe {
        let all = LoadLibraryExW(w!("webauthn.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?;
        let found = GetProcAddress(all, name)?;
        Some(std::mem::transmute_copy(&found))
    }
}

/// Older ones know passkeys, but not their secrets.
pub fn able() -> bool {
    unsafe { find::<Version>(s!("WebAuthNGetApiVersionNumber")) }
        .is_some_and(|version| unsafe { version() } >= WEBAUTHN_API_VERSION_6)
}

fn bytes(at: *const u8, long: u32) -> Vec<u8> {
    if at.is_null() {
        return Vec::new();
    }
    unsafe { std::slice::from_raw_parts(at, long as usize) }.to_vec()
}

/// What a passkey signs. Nobody checks that here, as it's only about the secret.
fn asks(what: &str) -> Option<String> {
    let challenge = base64(&random::<32>()?);
    Some(format!(
        r#"{{"type":"webauthn.{what}","challenge":"{challenge}","origin":"https://islandapp.dev","crossOrigin":false}}"#
    ))
}

fn client(json: &mut str) -> WEBAUTHN_CLIENT_DATA {
    WEBAUTHN_CLIENT_DATA {
        dwVersion: WEBAUTHN_CLIENT_DATA_CURRENT_VERSION,
        cbClientDataJSON: json.len() as u32,
        pbClientDataJSON: json.as_mut_ptr(),
        pwszHashAlgId: WEBAUTHN_HASH_ALGORITHM_SHA_256,
    }
}

/// Makes a new one, and tells its name. Waits for whoever has to say yes.
pub fn make(window: HWND) -> Option<Vec<u8>> {
    let (mut who, mut json) = (random::<16>()?, asks("create")?);
    let name = HSTRING::from("Island backup");
    let site = WEBAUTHN_RP_ENTITY_INFORMATION {
        dwVersion: WEBAUTHN_RP_ENTITY_INFORMATION_CURRENT_VERSION,
        pwszId: SITE,
        pwszName: w!("Island"),
        ..Default::default()
    };
    let user = WEBAUTHN_USER_ENTITY_INFORMATION {
        dwVersion: WEBAUTHN_USER_ENTITY_INFORMATION_CURRENT_VERSION,
        cbId: who.len() as u32,
        pbId: who.as_mut_ptr(),
        pwszName: PCWSTR(name.as_ptr()),
        pwszDisplayName: PCWSTR(name.as_ptr()),
        ..Default::default()
    };
    let kind = |algorithm| WEBAUTHN_COSE_CREDENTIAL_PARAMETER {
        dwVersion: WEBAUTHN_COSE_CREDENTIAL_PARAMETER_CURRENT_VERSION,
        pwszCredentialType: WEBAUTHN_CREDENTIAL_TYPE_PUBLIC_KEY,
        lAlg: algorithm,
    };
    let mut kinds = [
        kind(WEBAUTHN_COSE_ALGORITHM_ECDSA_P256_WITH_SHA256),
        kind(WEBAUTHN_COSE_ALGORITHM_RSASSA_PKCS1_V1_5_WITH_SHA256),
    ];
    let kinds = WEBAUTHN_COSE_CREDENTIAL_PARAMETERS {
        cCredentialParameters: kinds.len() as u32,
        pCredentialParameters: kinds.as_mut_ptr(),
    };
    let how = WEBAUTHN_AUTHENTICATOR_MAKE_CREDENTIAL_OPTIONS {
        dwVersion: WEBAUTHN_AUTHENTICATOR_MAKE_CREDENTIAL_OPTIONS_VERSION_6,
        dwTimeoutMilliseconds: TIME,
        dwAuthenticatorAttachment: WEBAUTHN_AUTHENTICATOR_ATTACHMENT_CROSS_PLATFORM,
        bRequireResidentKey: true.into(),
        dwUserVerificationRequirement: WEBAUTHN_USER_VERIFICATION_REQUIREMENT_REQUIRED,
        dwAttestationConveyancePreference: WEBAUTHN_ATTESTATION_CONVEYANCE_PREFERENCE_NONE,
        bEnablePrf: true.into(),
        ..Default::default()
    };
    unsafe {
        let data = client(&mut json);
        let call: Make = find(s!("WebAuthNAuthenticatorMakeCredential"))?;
        let free: Free<WEBAUTHN_CREDENTIAL_ATTESTATION> =
            find(s!("WebAuthNFreeCredentialAttestation"))?;
        let mut made = ptr::null_mut();
        call(window, &site, &user, &kinds, &data, &how, &mut made).ok().ok()?;
        let id = bytes((*made).pbCredentialId, (*made).cbCredentialId);
        free(made);
        (!id.is_empty()).then_some(id)
    }
}

/// The secret of the one with this name, or of whichever someone picks. It's the same each
/// time. `None` if nobody said yes, or if it can't make any.
pub fn secret(window: HWND, id: Option<&[u8]>) -> Option<Vec<u8>> {
    let any = id.is_none();
    let (mut id, mut json, mut salt) = (id.unwrap_or_default().to_vec(), asks("get")?, SALT);
    let mut one = WEBAUTHN_CREDENTIAL_EX {
        dwVersion: WEBAUTHN_CREDENTIAL_EX_CURRENT_VERSION,
        cbId: id.len() as u32,
        pbId: id.as_mut_ptr(),
        pwszCredentialType: WEBAUTHN_CREDENTIAL_TYPE_PUBLIC_KEY,
        dwTransports: AWAY,
    };
    let mut one = &raw mut one;
    let mut only = WEBAUTHN_CREDENTIAL_LIST { cCredentials: 1, ppCredentials: &raw mut one };
    let mut salt = WEBAUTHN_HMAC_SECRET_SALT {
        cbFirst: salt.len() as u32,
        pbFirst: salt.as_mut_ptr(),
        cbSecond: 0,
        pbSecond: ptr::null_mut(),
    };
    let mut salts =
        WEBAUTHN_HMAC_SECRET_SALT_VALUES { pGlobalHmacSalt: &raw mut salt, ..Default::default() };
    let how = WEBAUTHN_AUTHENTICATOR_GET_ASSERTION_OPTIONS {
        dwVersion: WEBAUTHN_AUTHENTICATOR_GET_ASSERTION_OPTIONS_VERSION_6,
        dwTimeoutMilliseconds: TIME,
        dwAuthenticatorAttachment: WEBAUTHN_AUTHENTICATOR_ATTACHMENT_CROSS_PLATFORM,
        // with and without it are two different secrets
        dwUserVerificationRequirement: WEBAUTHN_USER_VERIFICATION_REQUIREMENT_REQUIRED,
        pAllowCredentialList: if any { ptr::null_mut() } else { &raw mut only },
        pHmacSecretSaltValues: &raw mut salts,
        ..Default::default()
    };
    unsafe {
        let data = client(&mut json);
        let call: Get = find(s!("WebAuthNAuthenticatorGetAssertion"))?;
        let free: Free<WEBAUTHN_ASSERTION> = find(s!("WebAuthNFreeAssertion"))?;
        let mut said = ptr::null_mut();
        call(window, SITE, &data, &how, &mut said).ok().ok()?;
        let made = (*said).pHmacSecret;
        let new = (*said).dwVersion >= WEBAUTHN_ASSERTION_VERSION_3;
        let out = (new && !made.is_null()).then(|| bytes((*made).pbFirst, (*made).cbFirst));
        free(said);
        out.filter(|s| s.len() == WEBAUTHN_CTAP_ONE_HMAC_SECRET_LENGTH as usize)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_may_not_have_it() {
        assert!(unsafe { find::<Version>(s!("WebAuthNMakesTea")) }.is_none());
        // whichever it is, it says so without falling over
        able();
    }
}
