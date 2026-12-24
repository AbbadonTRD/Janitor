//! The devices of this PC with their drivers.

use serde::Serialize;
use windows::core::GUID;
use windows::Win32::Devices::DeviceAndDriverInstallation::*;
use windows::Win32::Devices::Properties::*;
use windows::Win32::Foundation::{DEVPROPKEY, FILETIME, SYSTEMTIME};
use windows::Win32::System::Time::FileTimeToSystemTime;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    Graphics,
    Chipset,
    Network,
    Sound,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Driver {
    pub kind: Kind,
    pub name: String,
    pub vendor: String,
    pub version: String,
    /// `YYYY-MM-DD`
    pub date: Option<String>,
    pub hardware: Vec<String>,
    /// False if Windows only remembers it.
    pub present: bool,
}

/// Without the drivers of Windows itself, those come with its updates.
pub fn read() -> Vec<Driver> {
    let classes = [
        (Kind::Graphics, GUID_DEVCLASS_DISPLAY),
        (Kind::Network, GUID_DEVCLASS_NET),
        (Kind::Network, GUID_DEVCLASS_BLUETOOTH),
        (Kind::Sound, GUID_DEVCLASS_MEDIA),
    ];
    let mut all: Vec<Driver> = Vec::new();
    for driver in classes.into_iter().flat_map(|(kind, class)| of_class(kind, &class)) {
        // A sound chip shows up once per output.
        if !all.iter().any(|d| d.name == driver.name && d.version == driver.version) {
            all.push(driver);
        }
    }
    all
}

fn of_class(kind: Kind, class: &GUID) -> Vec<Driver> {
    // A graphics card that Windows lost is worth knowing, an old USB stick is not.
    let flags = if kind == Kind::Graphics { SETUP_DI_GET_CLASS_DEVS_FLAGS(0) } else { DIGCF_PRESENT };
    let mut found = Vec::new();
    // SAFETY: the list is ours and freed once, the structure carries its own length.
    unsafe {
        let Ok(list) = SetupDiGetClassDevsW(Some(class), None, None, flags) else { return found };
        let mut device = SP_DEVINFO_DATA { cbSize: size_of::<SP_DEVINFO_DATA>() as u32, ..Default::default() };
        for index in 0.. {
            if SetupDiEnumDeviceInfo(list, index, &mut device).is_err() {
                break;
            }
            found.extend(driver(kind, list, &device));
        }
        let _ = SetupDiDestroyDeviceInfoList(list);
    }
    found
}

fn driver(kind: Kind, list: HDEVINFO, device: &SP_DEVINFO_DATA) -> Option<Driver> {
    let text = |key| property(list, device, key).and_then(|b| texts(&b).into_iter().next());
    let vendor = text(&DEVPKEY_Device_DriverProvider)?;
    let hardware = texts(&property(list, device, &DEVPKEY_Device_HardwareIds)?);
    // Virtual adapters of VPNs and the like belong to their program.
    let real = |id: &String| ["PCI\\", "USB\\", "HDAUDIO\\"].iter().any(|bus| id.to_uppercase().starts_with(bus));
    if vendor == "Microsoft" || !hardware.iter().any(real) {
        return None;
    }
    Some(Driver {
        kind,
        name: text(&DEVPKEY_Device_FriendlyName).or_else(|| text(&DEVPKEY_Device_DeviceDesc))?,
        vendor,
        version: text(&DEVPKEY_Device_DriverVersion)?,
        date: property(list, device, &DEVPKEY_Device_DriverDate).and_then(|b| date(&b)),
        hardware,
        present: property(list, device, &DEVPKEY_Device_IsPresent).is_some_and(|b| b.first().is_some_and(|v| *v != 0)),
    })
}

fn property(list: HDEVINFO, device: &SP_DEVINFO_DATA, key: &DEVPROPKEY) -> Option<Vec<u8>> {
    let (mut kind, mut buffer, mut size) = (DEVPROPTYPE(0), vec![0u8; 4096], 0);
    // SAFETY: Windows writes at most as much as the buffer holds.
    unsafe { SetupDiGetDevicePropertyW(list, device, key, &mut kind, Some(&mut buffer), Some(&mut size), 0) }.ok()?;
    buffer.truncate(size as usize);
    Some(buffer)
}

fn texts(bytes: &[u8]) -> Vec<String> {
    let wide: Vec<u16> = bytes.as_chunks::<2>().0.iter().map(|b| u16::from_le_bytes(*b)).collect();
    wide.split(|c| *c == 0).filter(|t| !t.is_empty()).map(String::from_utf16_lossy).collect()
}

fn date(bytes: &[u8]) -> Option<String> {
    let time = u64::from_le_bytes(bytes.try_into().ok()?);
    let time = FILETIME { dwLowDateTime: time as u32, dwHighDateTime: (time >> 32) as u32 };
    let mut day = SYSTEMTIME::default();
    // SAFETY: plain call.
    unsafe { FileTimeToSystemTime(&time, &mut day) }.ok()?;
    Some(format!("{:04}-{:02}-{:02}", day.wYear, day.wMonth, day.wDay))
}
