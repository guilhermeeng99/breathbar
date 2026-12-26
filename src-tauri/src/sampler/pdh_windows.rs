//! The swap-out counter of Windows (SPEC-0031 §3.3), through the performance
//! data helper: the raw, ever growing number behind `Pages Output/sec`.

use windows::Win32::System::Performance::{
    PDH_CSTATUS_NEW_DATA, PDH_CSTATUS_VALID_DATA, PDH_HCOUNTER, PDH_HQUERY, PDH_RAW_COUNTER,
    PdhAddEnglishCounterW, PdhCloseQuery, PdhCollectQueryData, PdhGetRawCounterValue,
    PdhOpenQueryW,
};
use windows::core::{PCWSTR, w};

use super::sysctl::CollectError;

/// An open query with its one counter.
pub struct PagesOutput {
    query: PDH_HQUERY,
    counter: PDH_HCOUNTER,
}

fn check(call: &'static str, status: u32) -> Result<(), CollectError> {
    match status {
        0 => Ok(()),
        code => Err(CollectError::Os {
            call,
            code: code.into(),
        }),
    }
}

impl PagesOutput {
    pub fn open() -> Result<Self, CollectError> {
        let mut query = PDH_HQUERY::default();
        // SAFETY: no data source means the live system; `query` is a valid
        // out-pointer.
        let status = unsafe { PdhOpenQueryW(PCWSTR::null(), 0, &mut query) };
        check("PdhOpenQueryW", status)?;
        // From here on `Drop` closes the query, also when the next call fails.
        let mut open = Self {
            query,
            counter: PDH_HCOUNTER::default(),
        };
        // The English name works in every language of Windows.
        let path = w!("\\Memory\\Pages Output/sec");
        // SAFETY: an open query, a NUL-terminated path, a valid out-pointer.
        let status = unsafe { PdhAddEnglishCounterW(open.query, path, 0, &mut open.counter) };
        check("PdhAddEnglishCounterW", status)?;
        Ok(open)
    }

    /// Pages written since Windows started.
    pub fn read(&self) -> Result<u64, CollectError> {
        // SAFETY: the query is open until `Drop`.
        check("PdhCollectQueryData", unsafe {
            PdhCollectQueryData(self.query)
        })?;
        let mut raw = PDH_RAW_COUNTER::default();
        // SAFETY: the counter belongs to the open query; the type is not asked
        // for, and `raw` is a valid out-pointer.
        let status = unsafe { PdhGetRawCounterValue(self.counter, None, &mut raw) };
        check("PdhGetRawCounterValue", status)?;
        if raw.CStatus != PDH_CSTATUS_VALID_DATA && raw.CStatus != PDH_CSTATUS_NEW_DATA {
            return Err(CollectError::Os {
                call: "Pages Output",
                code: raw.CStatus.into(),
            });
        }
        u64::try_from(raw.FirstValue).map_err(|_| CollectError::Parse {
            what: "Pages Output",
        })
    }
}

impl Drop for PagesOutput {
    fn drop(&mut self) {
        // SAFETY: opened by `open`, closed once, here. It frees the counter too.
        let status = unsafe { PdhCloseQuery(self.query) };
        if let Err(e) = check("PdhCloseQuery", status) {
            log::warn!("sampler: {e}");
        }
    }
}
