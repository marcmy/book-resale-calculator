use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use std::{
    fs, io,
    path::{Path, PathBuf},
};
pub const OFFICIAL_URL: &str = "https://pe.usps.com/text/dmm300/notice123.htm";
pub const CHECK_INTERVAL_MS: i64 = 86_400_000;
pub const MAX_BYTES: usize = 64 * 1024;
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RateData {
    pub source_url: String,
    pub effective_date: String,
    pub rates: Vec<f64>,
}
impl RateData {
    pub fn date(&self) -> Option<NaiveDate> {
        NaiveDate::parse_from_str(&self.effective_date, "%B %d, %Y").ok()
    }
    pub fn valid(&self) -> bool {
        self.source_url == OFFICIAL_URL
            && self.date().is_some()
            && self.rates.len() == 70
            && self.rates.iter().all(|r| {
                r.is_finite()
                    && *r > 0.0
                    && *r < 1000.0
                    && (r * 100.0 - (r * 100.0).round()).abs() < 1e-7
            })
            && self.rates.windows(2).all(|r| r[1] >= r[0])
    }
    pub fn bundled() -> Self {
        let r: Self =
            serde_json::from_str(include_str!("../rates.json").trim_start_matches('\u{feff}'))
                .expect("bundled rates JSON");
        assert!(r.valid(), "invalid bundled rates");
        r
    }
    pub fn accept(&mut self, other: Self) -> bool {
        if other.valid() && other.date() >= self.date() && *self != other {
            *self = other;
            true
        } else {
            false
        }
    }
    pub fn display_date(&self) -> String {
        self.date()
            .map(|d| d.format("%b %-d, %Y").to_string())
            .unwrap_or_else(|| self.effective_date.clone())
    }
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Cache {
    schema_version: u32,
    checked_at: String,
    pub data: RateData,
}
impl Cache {
    pub fn new(data: RateData, now: i64) -> Self {
        Self {
            schema_version: 1,
            checked_at: DateTime::<Utc>::from_timestamp_millis(now)
                .unwrap_or_else(Utc::now)
                .to_rfc3339(),
            data,
        }
    }
    pub fn checked_ms(&self) -> Option<i64> {
        DateTime::parse_from_rfc3339(&self.checked_at)
            .ok()
            .map(|t| t.timestamp_millis())
    }
    pub fn read(path: &Path) -> Option<Self> {
        let f = fs::File::open(path).ok()?;
        use std::io::Read;
        let mut b = Vec::new();
        f.take(MAX_BYTES as u64 + 1).read_to_end(&mut b).ok()?;
        if b.len() > MAX_BYTES {
            return None;
        }
        let cache: Self = serde_json::from_slice(&b).ok()?;
        (cache.schema_version == 1 && cache.checked_ms().is_some() && cache.data.valid())
            .then_some(cache)
    }
    pub fn write(&self, path: &Path) -> io::Result<()> {
        let data = serde_json::to_vec_pretty(self).map_err(io::Error::other)?;
        atomic_write(path, &data)
    }
}
pub fn atomic_write(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?
    }
    let tmp = path.with_extension(format!(
        "{}.{}.tmp",
        std::process::id(),
        Utc::now().timestamp_nanos_opt().unwrap_or_default()
    ));
    let result = (|| {
        use std::io::Write;
        let mut f = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
        drop(f);
        #[cfg(windows)]
        {
            use std::os::windows::ffi::OsStrExt;
            use windows_sys::Win32::Storage::FileSystem::{
                MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH, MoveFileExW,
            };
            let from: Vec<u16> = tmp.as_os_str().encode_wide().chain(Some(0)).collect();
            let to: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
            if unsafe {
                MoveFileExW(
                    from.as_ptr(),
                    to.as_ptr(),
                    MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
                )
            } == 0
            {
                return Err(io::Error::last_os_error());
            }
            Ok(())
        }
        #[cfg(not(windows))]
        {
            fs::rename(&tmp, path)
        }
    })();
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result
}
pub fn user_dir() -> Option<PathBuf> {
    std::env::var_os("BRC_USER_DATA_DIR")
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os("APPDATA")
                .map(|p| PathBuf::from(p).join("Book Resale Calculator Native"))
        })
}
pub fn cache_path(dir: &Path) -> PathBuf {
    dir.join("rate-data").join("usps-media-mail.json")
}
pub fn load(dir: Option<&Path>) -> (RateData, i64) {
    let mut data = RateData::bundled();
    let mut checked = 0;
    let mut paths = Vec::new();
    if std::env::var_os("BRC_USER_DATA_DIR").is_none()
        && let Some(appdata) = std::env::var_os("APPDATA")
    {
        for legacy in ["Book Resale Calculator", "book-resale-calculator"] {
            paths.push(cache_path(&PathBuf::from(&appdata).join(legacy)));
        }
    }
    if let Some(dir) = dir {
        paths.push(cache_path(dir));
    }
    for path in paths {
        if let Some(c) = Cache::read(&path)
            && (c.data.date() > data.date()
                || (c.data.date() == data.date() && c.checked_ms().unwrap_or(0) >= checked))
        {
            checked = c.checked_ms().unwrap_or(0);
            data = c.data;
        }
    }
    (data, checked)
}
pub fn due(now: i64, checked: i64) -> bool {
    checked <= 0 || checked > now || now.saturating_sub(checked) >= CHECK_INTERVAL_MS
}
#[cfg(windows)]
pub fn fetch() -> io::Result<RateData> {
    use std::{
        ffi::c_void,
        ptr::{null, null_mut},
    };
    use windows_sys::Win32::Networking::WinHttp::*;
    fn w(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(Some(0)).collect()
    }
    struct Handle(*mut c_void);
    impl Handle {
        fn new(p: *mut c_void) -> io::Result<Self> {
            if p.is_null() {
                Err(io::Error::last_os_error())
            } else {
                Ok(Self(p))
            }
        }
    }
    impl Drop for Handle {
        fn drop(&mut self) {
            unsafe {
                WinHttpCloseHandle(self.0);
            }
        }
    }
    fn ok(b: i32) -> io::Result<()> {
        if b == 0 {
            Err(io::Error::last_os_error())
        } else {
            Ok(())
        }
    }
    unsafe {
        let session = Handle::new(WinHttpOpen(
            w("BookResaleCalculator/2").as_ptr(),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            null(),
            null(),
            0,
        ))?;
        ok(WinHttpSetTimeouts(session.0, 5000, 5000, 5000, 5000))?;
        let conn = Handle::new(WinHttpConnect(
            session.0,
            w("raw.githubusercontent.com").as_ptr(),
            443,
            0,
        ))?;
        let req = Handle::new(WinHttpOpenRequest(
            conn.0,
            w("GET").as_ptr(),
            w("/marcmy/book-resale-calculator/main/rates.json").as_ptr(),
            null(),
            null(),
            null(),
            WINHTTP_FLAG_SECURE,
        ))?;
        let policy = WINHTTP_OPTION_REDIRECT_POLICY_NEVER;
        ok(WinHttpSetOption(
            req.0,
            WINHTTP_OPTION_REDIRECT_POLICY,
            (&policy as *const u32).cast(),
            4,
        ))?;
        ok(WinHttpSendRequest(
            req.0,
            w("Accept: application/json\r\nCache-Control: no-cache\r\n").as_ptr(),
            u32::MAX,
            null(),
            0,
            0,
            0,
        ))?;
        ok(WinHttpReceiveResponse(req.0, null_mut()))?;
        let mut status = 0u32;
        let mut size = 4u32;
        ok(WinHttpQueryHeaders(
            req.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            null(),
            (&mut status as *mut u32).cast(),
            &mut size,
            null_mut(),
        ))?;
        if status != 200 {
            return Err(io::Error::other(format!("rate feed HTTP {status}")));
        }
        let mut data = Vec::new();
        let mut buf = [0u8; 8192];
        let start = std::time::Instant::now();
        loop {
            let mut n = 0;
            ok(WinHttpReadData(
                req.0,
                buf.as_mut_ptr().cast(),
                buf.len() as u32,
                &mut n,
            ))?;
            if n == 0 {
                break;
            }
            if data.len() + n as usize > MAX_BYTES || start.elapsed().as_secs() > 15 {
                return Err(io::Error::other("rate feed exceeded limit"));
            }
            data.extend_from_slice(&buf[..n as usize]);
        }
        let r: RateData = serde_json::from_slice(&data).map_err(io::Error::other)?;
        if !r.valid() {
            return Err(io::Error::other("invalid USPS rate feed"));
        }
        Ok(r)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn valid_bundled() {
        assert!(RateData::bundled().valid())
    }
    #[test]
    fn rejects_invalid() {
        let r = RateData::bundled();
        for mut x in [r.clone(), r.clone(), r.clone(), r.clone(), r.clone()]
            .into_iter()
            .enumerate()
            .map(|(i, mut r)| {
                match i {
                    0 => {
                        r.rates.pop();
                    }
                    1 => r.rates[0] = f64::NAN,
                    2 => r.rates[0] = 0.0,
                    3 => r.rates[0] = 4.393,
                    _ => r.effective_date = "February 30, 2026".into(),
                };
                r
            })
        {
            assert!(!x.valid());
            x.rates.clear();
        }
    }
    #[test]
    fn date_and_same_day_corrections() {
        let mut r = RateData::bundled();
        let mut n = r.clone();
        n.effective_date = "January 01, 2000".into();
        assert!(!r.accept(n));
        let mut n = r.clone();
        *n.rates.last_mut().unwrap() += 0.01;
        assert!(r.accept(n.clone()));
        assert!(!r.accept(n));
    }
    #[test]
    fn cache_roundtrip() {
        let dir = std::env::temp_dir().join(format!(
            "brc-test-{}-{}",
            std::process::id(),
            Utc::now().timestamp_nanos_opt().unwrap()
        ));
        let p = cache_path(&dir);
        let n = Utc::now().timestamp_millis();
        let r = RateData::bundled();
        Cache::new(r.clone(), n).write(&p).unwrap();
        let c = Cache::read(&p).unwrap();
        assert_eq!(c.checked_ms(), Some(n));
        assert_eq!(c.data, r);
        Cache::new(r, n + 1).write(&p).unwrap();
        assert_eq!(Cache::read(&p).unwrap().checked_ms(), Some(n + 1));
        fs::write(&p, "invalid").unwrap();
        assert!(Cache::read(&p).is_none());
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn daily_check_and_clock_skew() {
        let n = CHECK_INTERVAL_MS * 10;
        assert!(due(n, 0));
        assert!(!due(n, n - 1));
        assert!(due(n, n - CHECK_INTERVAL_MS));
        assert!(due(n, n + 1));
    }
}
