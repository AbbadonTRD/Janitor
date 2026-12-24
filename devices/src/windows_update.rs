//! Drivers that Windows Update would offer. Only searches, takes about half a minute.

use windows::core::{Interface, BSTR};
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED};
use windows::Win32::System::UpdateAgent::{
    orcSucceeded, orcSucceededWithErrors, IUpdateSession, IWindowsDriverUpdate, UpdateSession,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offer {
    pub hardware: String,
    pub title: String,
    /// `YYYY-MM-DD`
    pub date: String,
}

pub fn offers() -> windows::core::Result<Vec<Offer>> {
    let mut offers = Vec::new();
    // SAFETY: all objects stay on this thread.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let session: IUpdateSession = CoCreateInstance(&UpdateSession, None, CLSCTX_INPROC_SERVER)?;
        session.SetClientApplicationID(&BSTR::from("Janitor"))?;
        let result = session.CreateUpdateSearcher()?.Search(&BSTR::from("IsInstalled=0 and Type='Driver'"))?;
        let code = result.ResultCode()?;
        if code != orcSucceeded && code != orcSucceededWithErrors {
            return Err(windows::Win32::Foundation::E_FAIL.into());
        }
        let updates = result.Updates()?;
        for i in 0..updates.Count()? {
            let Ok(driver) = updates.get_Item(i)?.cast::<IWindowsDriverUpdate>() else { continue };
            offers.push(Offer {
                hardware: driver.DriverHardwareID()?.to_string(),
                title: driver.Title()?.to_string(),
                date: day(driver.DriverVerDate()?),
            });
        }
    }
    Ok(offers)
}

/// OLE counts days since 30 December 1899.
fn day(ole: f64) -> String {
    // Civil date from days, after Howard Hinnant.
    let z = ole.floor() as i64 - 25_569 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (day, month) = (doy - (153 * mp + 2) / 5 + 1, if mp < 10 { mp + 3 } else { mp - 9 });
    format!("{:04}-{month:02}-{day:02}", yoe + era * 400 + i64::from(month <= 2))
}

#[cfg(test)]
mod tests {
    #[test]
    fn ole_dates() {
        assert_eq!(super::day(25_569.0), "1970-01-01");
        assert_eq!(super::day(45_351.5), "2024-02-29");
        assert_eq!(super::day(46_379.0), "2026-12-23");
    }
}
