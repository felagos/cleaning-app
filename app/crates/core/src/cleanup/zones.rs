//! The only folders and keys where anything is deleted.

use super::{App, Base, Filter, Origin, Section, Zone};
use Base::{Local, LocalLow, Profile, ProgramData, Roaming, Windows};
use Filter::{Everything, Named};

const DEFAULT_ZONE: Zone = Zone {
    id: "",
    section: Section::Files,
    regenerates: true,
    apart: false,
    system: false,
    skip_recent: false,
    app: None,
    source: Origin::RecycleBin,
};

pub static ZONES: &[Zone] = &[
    Zone { id: "temp", skip_recent: true, source: Origin::Folders(&[(Local, r"Temp", Everything)]), ..DEFAULT_ZONE },
    Zone { id: "recycle-bin", regenerates: false, source: Origin::RecycleBin, ..DEFAULT_ZONE },
    Zone {
        id: "brave",
        app: Some(App::Brave),
        source: Origin::Folders(&[
            (Local, r"BraveSoftware\Brave-Browser\User Data\*\Cache", Everything),
            (Local, r"BraveSoftware\Brave-Browser\User Data\*\Code Cache", Everything),
            (Local, r"BraveSoftware\Brave-Browser\User Data\*\GPUCache", Everything),
        ]),
        ..DEFAULT_ZONE
    },
    Zone {
        id: "chrome",
        app: Some(App::Chrome),
        source: Origin::Folders(&[
            (Local, r"Google\Chrome\User Data\*\Cache", Everything),
            (Local, r"Google\Chrome\User Data\*\Code Cache", Everything),
            (Local, r"Google\Chrome\User Data\*\GPUCache", Everything),
        ]),
        ..DEFAULT_ZONE
    },
    Zone {
        id: "edge",
        app: Some(App::Edge),
        source: Origin::Folders(&[
            (Local, r"Microsoft\Edge\User Data\*\Cache", Everything),
            (Local, r"Microsoft\Edge\User Data\*\Code Cache", Everything),
            (Local, r"Microsoft\Edge\User Data\*\GPUCache", Everything),
        ]),
        ..DEFAULT_ZONE
    },
    Zone {
        id: "firefox",
        app: Some(App::Firefox),
        source: Origin::Folders(&[(Local, r"Mozilla\Firefox\Profiles\*\cache2", Everything)]),
        ..DEFAULT_ZONE
    },
    Zone {
        id: "discord",
        app: Some(App::Discord),
        source: Origin::Folders(&[
            (Roaming, r"discord\Cache", Everything),
            (Roaming, r"discord\Code Cache", Everything),
            (Roaming, r"discord\GPUCache", Everything),
        ]),
        ..DEFAULT_ZONE
    },
    Zone {
        id: "vscode",
        app: Some(App::VsCode),
        source: Origin::Folders(&[
            (Roaming, r"Code\Cache", Everything),
            (Roaming, r"Code\Code Cache", Everything),
            (Roaming, r"Code\CachedData", Everything),
            (Roaming, r"Code\GPUCache", Everything),
        ]),
        ..DEFAULT_ZONE
    },
    Zone {
        id: "shaders",
        source: Origin::Folders(&[
            (Local, r"NVIDIA\DXCache", Everything),
            (Local, r"NVIDIA\GLCache", Everything),
            (LocalLow, r"NVIDIA\PerDriverVersion\DXCache", Everything),
            (Local, r"AMD\DxCache", Everything),
            (Local, r"D3DSCache", Everything),
        ]),
        ..DEFAULT_ZONE
    },
    Zone {
        id: "thumbnails",
        source: Origin::Folders(&[
            (Local, r"Microsoft\Windows\Explorer", Named("thumbcache_", ".db")),
            (Local, r"Microsoft\Windows\Explorer", Named("iconcache_", ".db")),
        ]),
        ..DEFAULT_ZONE
    },
    Zone {
        id: "errors",
        source: Origin::Folders(&[
            (Local, r"CrashDumps", Everything),
            (Local, r"Microsoft\Windows\WER\ReportArchive", Everything),
            (Local, r"Microsoft\Windows\WER\ReportQueue", Everything),
        ]),
        ..DEFAULT_ZONE
    },
    Zone {
        id: "windows-temp",
        system: true,
        skip_recent: true,
        source: Origin::Folders(&[(Windows, r"Temp", Everything)]),
        ..DEFAULT_ZONE
    },
    Zone {
        id: "windows-update",
        system: true,
        skip_recent: true,
        source: Origin::Folders(&[(Windows, r"SoftwareDistribution\Download", Everything)]),
        ..DEFAULT_ZONE
    },
    Zone {
        id: "windows-errors",
        system: true,
        source: Origin::Folders(&[
            (ProgramData, r"Microsoft\Windows\WER\ReportArchive", Everything),
            (ProgramData, r"Microsoft\Windows\WER\ReportQueue", Everything),
            (Windows, r"Minidump", Everything),
            (Windows, r"LiveKernelReports", Everything),
            (Windows, r"", Named("memory.dmp", "")),
        ]),
        ..DEFAULT_ZONE
    },
    Zone {
        id: "windows-logs",
        apart: true,
        system: true,
        source: Origin::Folders(&[(Windows, r"Logs\CBS", Named("cbspersist_", ""))]),
        ..DEFAULT_ZONE
    },
    Zone {
        id: "npm",
        apart: true,
        source: Origin::Folders(&[(Local, r"npm-cache\_cacache", Everything), (Local, r"npm-cache\_logs", Everything)]),
        ..DEFAULT_ZONE
    },
    Zone { id: "pip", apart: true, source: Origin::Folders(&[(Local, r"pip\Cache", Everything)]), ..DEFAULT_ZONE },
    Zone {
        id: "cargo",
        apart: true,
        source: Origin::Folders(&[
            (Profile, r".cargo\registry\cache", Everything),
            (Profile, r".cargo\registry\src", Everything),
        ]),
        ..DEFAULT_ZONE
    },
    Zone {
        id: "gradle",
        apart: true,
        source: Origin::Folders(&[(Profile, r".gradle\caches", Everything)]),
        ..DEFAULT_ZONE
    },
    Zone {
        id: "maven",
        regenerates: false,
        apart: true,
        source: Origin::Folders(&[(Profile, r".m2\repository", Everything)]),
        ..DEFAULT_ZONE
    },
    Zone {
        id: "brave-history",
        section: Section::Traces,
        regenerates: false,
        app: Some(App::Brave),
        source: Origin::BrowserHistory(App::Brave),
        ..DEFAULT_ZONE
    },
    Zone {
        id: "chrome-history",
        section: Section::Traces,
        regenerates: false,
        app: Some(App::Chrome),
        source: Origin::BrowserHistory(App::Chrome),
        ..DEFAULT_ZONE
    },
    Zone {
        id: "edge-history",
        section: Section::Traces,
        regenerates: false,
        app: Some(App::Edge),
        source: Origin::BrowserHistory(App::Edge),
        ..DEFAULT_ZONE
    },
    Zone {
        id: "firefox-history",
        section: Section::Traces,
        regenerates: false,
        app: Some(App::Firefox),
        source: Origin::BrowserHistory(App::Firefox),
        ..DEFAULT_ZONE
    },
    Zone {
        id: "recent",
        section: Section::Traces,
        regenerates: false,
        source: Origin::Folders(&[(Roaming, r"Microsoft\Windows\Recent", Named("", ".lnk"))]),
        ..DEFAULT_ZONE
    },
    Zone {
        id: "explorer-history",
        section: Section::Traces,
        regenerates: false,
        source: Origin::Keys(&[
            (r"Software\Microsoft\Windows\CurrentVersion\Explorer\RunMRU", "zones.explorer-history.runBox"),
            (r"Software\Microsoft\Windows\CurrentVersion\Explorer\TypedPaths", "zones.explorer-history.addresses"),
            (r"Software\Microsoft\Windows\CurrentVersion\Explorer\WordWheelQuery", "zones.explorer-history.searches"),
            (r"Software\Microsoft\Windows\CurrentVersion\Explorer\RecentDocs", "zones.explorer-history.documents"),
        ]),
        ..DEFAULT_ZONE
    },
];

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn zones_are_well_defined() {
        let mut seen = HashSet::new();
        for z in ZONES {
            assert!(seen.insert(z.id), "repeated: {}", z.id);
            if let Origin::Folders(c) = z.source {
                for (base, pattern, filter_rule) in c {
                    assert!(!pattern.contains("..") && !pattern.contains('/') && !pattern.contains(':'), "{}", z.id);
                    // Never a whole base folder, unless a specific name narrows it down.
                    assert!(!pattern.is_empty() || matches!(filter_rule, Named(i, _) if !i.is_empty()), "{}", z.id);
                    assert_eq!(z.system, matches!(base, Windows | ProgramData), "{}", z.id);
                }
            } else {
                assert!(!z.system);
            }
        }
    }
}
