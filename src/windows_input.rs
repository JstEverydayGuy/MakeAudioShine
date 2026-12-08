use std::ffi::c_void;
use windows::{
    core::{IUnknown, IUnknown_Vtbl, Interface, GUID, HRESULT, HSTRING, PCWSTR, PWSTR},
    Win32::{
        Devices::FunctionDiscovery::PKEY_Device_FriendlyName,
        Media::Audio::{
            eCapture, eCommunications, eConsole, eMultimedia, ERole, IMMDevice,
            IMMDeviceEnumerator, MMDeviceEnumerator, DEVICE_STATE_ACTIVE,
        },
        System::Com::{
            CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize,
            StructuredStorage::PropVariantToStringAlloc, CLSCTX_ALL, COINIT_APARTMENTTHREADED,
            STGM_READ,
        },
    },
};

const ROLES: [ERole; 3] = [eConsole, eMultimedia, eCommunications];
const POLICY_CLIENT: GUID = GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);

// Windows exposes this COM interface outside the public Core Audio SDK.
#[repr(transparent)]
#[derive(Clone)]
struct PolicyConfig(IUnknown);

#[repr(C)]
struct PolicyConfigVtbl {
    base: IUnknown_Vtbl,
    format_and_property_methods: [unsafe extern "system" fn(); 10],
    set_default_endpoint: unsafe extern "system" fn(*mut c_void, PCWSTR, ERole) -> HRESULT,
}

unsafe impl Interface for PolicyConfig {
    type Vtable = PolicyConfigVtbl;
    const IID: GUID = GUID::from_u128(0xf8679f50_850a_41cf_9c72_430f290290c8);
}

struct Apartment(bool);

impl Apartment {
    fn enter() -> windows::core::Result<Self> {
        let result = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        if result.0 as u32 == 0x80010106 {
            return Ok(Self(false)); // The thread already owns another COM apartment.
        }
        result.ok()?;
        Ok(Self(true))
    }
}

impl Drop for Apartment {
    fn drop(&mut self) {
        if self.0 {
            unsafe { CoUninitialize() };
        }
    }
}

fn task_string(value: PWSTR) -> windows::core::Result<String> {
    let text = unsafe { value.to_string() };
    unsafe { CoTaskMemFree(Some(value.0.cast())) };
    Ok(text?)
}

fn device_id(device: &IMMDevice) -> windows::core::Result<String> {
    task_string(unsafe { device.GetId()? })
}

fn default_input(devices: &IMMDeviceEnumerator, role: ERole) -> windows::core::Result<String> {
    device_id(&unsafe { devices.GetDefaultAudioEndpoint(eCapture, role)? })
}

fn cable_input(devices: &IMMDeviceEnumerator) -> windows::core::Result<Option<String>> {
    let collection = unsafe { devices.EnumAudioEndpoints(eCapture, DEVICE_STATE_ACTIVE)? };
    for index in 0..unsafe { collection.GetCount()? } {
        let device = unsafe { collection.Item(index)? };
        let name = (|| unsafe {
            let properties = device.OpenPropertyStore(STGM_READ)?;
            let name = properties.GetValue(&PKEY_Device_FriendlyName)?;
            task_string(PropVariantToStringAlloc(&name)?)
        })();
        if name.is_ok_and(|name| crate::devices::is_vb_cable_output(&name)) {
            return device_id(&device).map(Some);
        }
    }
    Ok(None)
}

fn set_input(policy: &PolicyConfig, device: &str, role: ERole) -> windows::core::Result<()> {
    let id = HSTRING::from(device);
    unsafe {
        (policy.vtable().set_default_endpoint)(policy.as_raw(), PCWSTR(id.as_ptr()), role).ok()
    }
}

#[derive(Default)]
pub struct CaptureDefaults {
    cable: String,
    previous: Vec<(ERole, String)>,
}

impl CaptureDefaults {
    pub fn switch(&mut self) -> Result<(), String> {
        if !self.previous.is_empty() {
            return Ok(());
        }
        let _apartment = Apartment::enter().map_err(|error| error.to_string())?;
        unsafe {
            let devices: IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
                    .map_err(|error| error.to_string())?;
            let cable = cable_input(&devices)
                .map_err(|error| error.to_string())?
                .ok_or("Windows could not find CABLE Output.")?;
            let mut original = Vec::new();
            for role in ROLES {
                let id = default_input(&devices, role)
                    .map_err(|error| format!("Could not save your previous microphone: {error}"))?;
                if id != cable {
                    original.push((role, id));
                }
            }
            if original.is_empty() {
                return Err("Set your regular microphone as the Windows default before enabling automatic switching.".into());
            }
            let policy: PolicyConfig = CoCreateInstance(&POLICY_CLIENT, None, CLSCTX_ALL)
                .map_err(|error| error.to_string())?;
            self.cable = cable;
            for (role, id) in original {
                self.previous.push((role, id));
                if let Err(error) = set_input(&policy, &self.cable, role) {
                    return match self.restore_with(&devices, &policy) {
                        Ok(()) => Err(error.to_string()),
                        Err(restore) => Err(format!("{error}. Restoring microphones: {restore}")),
                    };
                }
            }
        }
        Ok(())
    }

    pub fn restore(&mut self) -> windows::core::Result<()> {
        if self.previous.is_empty() {
            return Ok(());
        }
        let _apartment = Apartment::enter()?;
        let devices = unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)? };
        let policy = unsafe { CoCreateInstance(&POLICY_CLIENT, None, CLSCTX_ALL)? };
        self.restore_with(&devices, &policy)
    }

    fn restore_with(
        &mut self,
        devices: &IMMDeviceEnumerator,
        policy: &PolicyConfig,
    ) -> windows::core::Result<()> {
        self.restore_roles(
            |role| default_input(devices, role),
            |id, role| set_input(policy, id, role),
        )
    }

    fn restore_roles(
        &mut self,
        mut current_input: impl FnMut(ERole) -> windows::core::Result<String>,
        mut set_input: impl FnMut(&str, ERole) -> windows::core::Result<()>,
    ) -> windows::core::Result<()> {
        let mut failure = None;
        self.previous.retain(|(role, id)| {
            let result = current_input(*role).and_then(|current| {
                if current == self.cable {
                    set_input(id, *role)?;
                }
                Ok(())
            });
            if let Err(error) = result {
                failure = Some(error);
                return true;
            }
            false
        });
        failure.map_or(Ok(()), Err)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn restore_skips_manual_changes_and_retries_failed_roles() {
        let mut defaults = CaptureDefaults {
            cable: "cable".into(),
            previous: vec![
                (eConsole, "mic".into()),
                (eMultimedia, "mic".into()),
                (eCommunications, "headset".into()),
            ],
        };
        let mut writes = Vec::new();
        let result = defaults.restore_roles(
            |role| {
                Ok(if role == eMultimedia {
                    "new mic"
                } else {
                    "cable"
                }
                .into())
            },
            |id, role| {
                if role == eCommunications {
                    return Err(HRESULT(0x80004005_u32 as i32).into());
                }
                writes.push((role, id.to_owned()));
                Ok(())
            },
        );
        assert!(result.is_err());
        assert_eq!(writes, [(eConsole, "mic".into())]);
        assert_eq!(defaults.previous, [(eCommunications, "headset".into())]);
        defaults
            .restore_roles(
                |_| Ok("cable".into()),
                |id, role| {
                    writes.push((role, id.to_owned()));
                    Ok(())
                },
            )
            .unwrap();
        assert_eq!(writes[1], (eCommunications, "headset".into()));
        assert!(defaults.previous.is_empty());
    }
}

impl Drop for CaptureDefaults {
    fn drop(&mut self) {
        let _ = self.restore();
    }
}
