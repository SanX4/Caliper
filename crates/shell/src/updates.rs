//! What a release has for this device. It is read from the list of sums that
//! comes with every release, so one small file answers whether there is anything
//! new, what it is called and what has to be in it.

use caliper_protocol::product::NAME;

/// The list, and its signature: made with the key that also signs the Android app.
pub const LIST: &str = "SHA256SUMS.txt";
pub const SIGNATURE: &str = "SHA256SUMS.txt.sig";
/// Where the releases are. The newest is in `latest/download`.
pub const RELEASES: &str = concat!(env!("CARGO_PKG_REPOSITORY"), "/releases");
/// More than any file of a release will ever have.
pub const LARGEST: u64 = 200 << 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Setup,
    Portable,
    Phone,
}

impl Kind {
    fn ending(self) -> &'static str {
        match self {
            Kind::Setup => "windows-x64-setup.exe",
            Kind::Portable => "windows-x64-portable.zip",
            Kind::Phone => "android-arm64.apk",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offer {
    pub version: String,
    /// Only letters, digits, dots and dashes: safe as the name of a file.
    pub file: String,
    pub sha256: [u8; 32],
}

impl Offer {
    /// Below the address of the releases.
    pub fn path(&self) -> String {
        format!("download/v{}/{}", self.version, self.file)
    }
}

fn numbers(version: &str) -> Option<[u32; 3]> {
    let mut parts = version.split('.');
    let mut next = || parts.next().filter(|p| p.bytes().all(|b| b.is_ascii_digit()))?.parse().ok();
    let all = [next()?, next()?, next()?];
    parts.next().is_none().then_some(all)
}

fn sum(text: &str) -> Option<[u8; 32]> {
    let mut out = [0; 32];
    if text.len() != 64 || !text.is_ascii() {
        return None;
    }
    for (i, byte) in out.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&text[2 * i..2 * i + 2], 16).ok()?;
    }
    Some(out)
}

/// The file for this device, if it is newer than what runs. Never an older one:
/// an old list has a signature that holds as well.
pub fn newer(list: &str, kind: Kind, now: &str) -> Option<Offer> {
    let now = numbers(now)?;
    list.lines()
        .filter_map(|line| {
            let (hash, file) = line.trim_end().split_once("  ")?;
            let version = file.strip_prefix(NAME)?.strip_prefix('-')?.strip_suffix(kind.ending())?.strip_suffix('-')?;
            let offer = Offer { version: version.into(), file: file.into(), sha256: sum(hash)? };
            Some((numbers(version)?, offer))
        })
        .filter(|(version, _)| *version > now)
        .max_by_key(|(version, _)| *version)
        .map(|(_, offer)| offer)
}

#[cfg(test)]
mod tests {
    use super::*;

    const HASH: &str = "370685a5f1921cf4fcdfe90d65027d2802614d7cada10736b8606131d45b746f";

    fn list(names: &[&str]) -> String {
        names.iter().map(|n| format!("{HASH}  {n}\n")).collect()
    }

    #[test]
    fn each_device_finds_its_own_file() {
        let all = list(&[
            "Caliper-0.10.0-android-arm64.apk",
            "Caliper-0.10.0-windows-x64-portable.zip",
            "Caliper-0.10.0-windows-x64-setup.exe",
        ]);
        let file = |kind| newer(&all, kind, "0.9.12").map(|o| o.path());
        assert_eq!(file(Kind::Setup).unwrap(), "download/v0.10.0/Caliper-0.10.0-windows-x64-setup.exe");
        assert_eq!(file(Kind::Portable).unwrap(), "download/v0.10.0/Caliper-0.10.0-windows-x64-portable.zip");
        assert_eq!(file(Kind::Phone).unwrap(), "download/v0.10.0/Caliper-0.10.0-android-arm64.apk");
        assert_eq!(newer(&all, Kind::Phone, "0.9.12").unwrap().sha256[..2], [0x37, 0x06]);
    }

    #[test]
    fn neither_the_same_nor_an_older_one() {
        let all = list(&["Caliper-0.4.0-windows-x64-setup.exe"]);
        for now in ["0.4.0", "0.4.1", "0.10.0", "1.0.0"] {
            assert_eq!(newer(&all, Kind::Setup, now), None, "{now}");
        }
        assert!(newer(&all, Kind::Setup, "0.3.9").is_some());
    }

    #[test]
    fn a_release_without_a_file_for_this_device_offers_nothing() {
        assert_eq!(newer(&list(&["Caliper-9.0.0-windows-x64-setup.exe"]), Kind::Phone, "0.4.0"), None);
    }

    #[test]
    fn what_is_not_a_name_of_ours_is_left_alone() {
        for name in [
            "Other-9.0.0-windows-x64-setup.exe",
            "Caliper-9.0-windows-x64-setup.exe",
            "Caliper-9.0.0.1-windows-x64-setup.exe",
            "Caliper-9.0.0-beta-windows-x64-setup.exe",
            "Caliper-+9.0.0-windows-x64-setup.exe",
            "Caliper-..\\9.0.0-windows-x64-setup.exe",
            "../Caliper-9.0.0-windows-x64-setup.exe",
        ] {
            assert_eq!(newer(&list(&[name]), Kind::Setup, "0.4.0"), None, "{name}");
        }
        for line in ["", "x", "12  Caliper-9.0.0-windows-x64-setup.exe", "<html>Not found</html>"] {
            assert_eq!(newer(line, Kind::Setup, "0.4.0"), None, "{line}");
        }
    }
}
