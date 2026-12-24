//! The only folders and keys where anything is deleted.

use super::{Base, Filter, Origin, Section, Zone};
use Base::{Local, LocalLow, Profile, ProgramData, Roaming, Windows};
use Filter::{Everything, Named};

const DEFAULT_ZONE: Zone = Zone {
    id: "",
    section: Section::Files,
    name: "",
    what_it_is: "",
    consequence: "",
    regenerates: true,
    advanced: false,
    system: false,
    skip_recent: false,
    source: Origin::RecycleBin,
};

pub static ZONES: &[Zone] = &[
    Zone {
        id: "temp",
        name: "Archivos temporales",
        what_it_is: "Restos que dejan los programas mientras trabajan o se instalan.",
        consequence: "Nada importante. Se conserva lo que se haya usado en las últimas 24 horas.",
        skip_recent: true,
        source: Origin::Folders(&[(Local, r"Temp", Everything)]),
        ..DEFAULT_ZONE
    },
    Zone {
        id: "recycle-bin",
        name: "Papelera",
        what_it_is: "Archivos que tú has eliminado.",
        consequence: "Son archivos tuyos y no podrás restaurarlos. Mira la lista antes de borrar.",
        regenerates: false,
        source: Origin::RecycleBin,
        ..DEFAULT_ZONE
    },
    Zone {
        id: "brave",
        name: "Caché de Brave",
        what_it_is: "Copias de páginas e imágenes para cargarlas antes.",
        consequence: "Las webs tardarán algo más la primera vez. No se borran contraseñas ni sesiones. Cierra antes el navegador.",
        source: Origin::Folders(&[
            (Local, r"BraveSoftware\Brave-Browser\User Data\*\Cache", Everything),
            (Local, r"BraveSoftware\Brave-Browser\User Data\*\Code Cache", Everything),
            (Local, r"BraveSoftware\Brave-Browser\User Data\*\GPUCache", Everything),
        ]),
        ..DEFAULT_ZONE
    },
    Zone {
        id: "chrome",
        name: "Caché de Google Chrome",
        what_it_is: "Copias de páginas e imágenes para cargarlas antes.",
        consequence: "Las webs tardarán algo más la primera vez. No se borran contraseñas ni sesiones. Cierra antes el navegador.",
        source: Origin::Folders(&[
            (Local, r"Google\Chrome\User Data\*\Cache", Everything),
            (Local, r"Google\Chrome\User Data\*\Code Cache", Everything),
            (Local, r"Google\Chrome\User Data\*\GPUCache", Everything),
        ]),
        ..DEFAULT_ZONE
    },
    Zone {
        id: "edge",
        name: "Caché de Microsoft Edge",
        what_it_is: "Copias de páginas e imágenes para cargarlas antes.",
        consequence: "Las webs tardarán algo más la primera vez. No se borran contraseñas ni sesiones. Cierra antes el navegador.",
        source: Origin::Folders(&[
            (Local, r"Microsoft\Edge\User Data\*\Cache", Everything),
            (Local, r"Microsoft\Edge\User Data\*\Code Cache", Everything),
            (Local, r"Microsoft\Edge\User Data\*\GPUCache", Everything),
        ]),
        ..DEFAULT_ZONE
    },
    Zone {
        id: "firefox",
        name: "Caché de Firefox",
        what_it_is: "Copias de páginas e imágenes para cargarlas antes.",
        consequence: "Las webs tardarán algo más la primera vez. No se borran contraseñas ni sesiones. Cierra antes el navegador.",
        source: Origin::Folders(&[(Local, r"Mozilla\Firefox\Profiles\*\cache2", Everything)]),
        ..DEFAULT_ZONE
    },
    Zone {
        id: "apps",
        name: "Caché de Discord y VS Code",
        what_it_is: "Copias de imágenes y código para abrir antes estas aplicaciones.",
        consequence: "Tardarán algo más en abrirse la primera vez. Ciérralas antes.",
        source: Origin::Folders(&[
            (Roaming, r"discord\Cache", Everything),
            (Roaming, r"discord\Code Cache", Everything),
            (Roaming, r"discord\GPUCache", Everything),
            (Roaming, r"Code\Cache", Everything),
            (Roaming, r"Code\Code Cache", Everything),
            (Roaming, r"Code\CachedData", Everything),
            (Roaming, r"Code\GPUCache", Everything),
        ]),
        ..DEFAULT_ZONE
    },
    Zone {
        id: "shaders",
        name: "Shaders de juegos",
        what_it_is: "Datos gráficos que los juegos y el controlador preparan una vez.",
        consequence: "Los juegos pueden ir a tirones hasta que los vuelvan a preparar.",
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
        name: "Miniaturas",
        what_it_is: "Vistas previas de fotos, vídeos e iconos en las carpetas.",
        consequence: "Las carpetas con fotos tardarán más en mostrarse la primera vez.",
        source: Origin::Folders(&[
            (Local, r"Microsoft\Windows\Explorer", Named("thumbcache_", ".db")),
            (Local, r"Microsoft\Windows\Explorer", Named("iconcache_", ".db")),
        ]),
        ..DEFAULT_ZONE
    },
    Zone {
        id: "errors",
        name: "Informes de error de tus programas",
        what_it_is: "Datos que se guardan cuando un programa falla.",
        consequence: "No podrás usarlos para investigar fallos anteriores.",
        source: Origin::Folders(&[
            (Local, r"CrashDumps", Everything),
            (Local, r"Microsoft\Windows\WER\ReportArchive", Everything),
            (Local, r"Microsoft\Windows\WER\ReportQueue", Everything),
        ]),
        ..DEFAULT_ZONE
    },
    Zone {
        id: "windows-temp",
        name: "Temporales de Windows",
        what_it_is: "Restos de instalaciones y tareas del sistema.",
        consequence: "Nada importante. Se conserva lo que se haya usado en las últimas 24 horas.",
        system: true,
        skip_recent: true,
        source: Origin::Folders(&[(Windows, r"Temp", Everything)]),
        ..DEFAULT_ZONE
    },
    Zone {
        id: "windows-update",
        name: "Descargas de Windows Update",
        what_it_is: "Archivos de actualizaciones ya descargadas.",
        consequence: "Si queda una actualización pendiente, se volverá a descargar.",
        system: true,
        skip_recent: true,
        source: Origin::Folders(&[(Windows, r"SoftwareDistribution\Download", Everything)]),
        ..DEFAULT_ZONE
    },
    Zone {
        id: "windows-errors",
        name: "Informes de error de Windows",
        what_it_is: "Datos que se guardan cuando falla el sistema, incluidos los pantallazos azules.",
        consequence: "No podrás usarlos para investigar fallos anteriores.",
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
        name: "Registros antiguos de mantenimiento",
        what_it_is: "Anotaciones ya archivadas de instalaciones y reparaciones de Windows.",
        consequence: "Será más difícil investigar un problema antiguo de actualización.",
        advanced: true,
        system: true,
        source: Origin::Folders(&[(Windows, r"Logs\CBS", Named("cbspersist_", ""))]),
        ..DEFAULT_ZONE
    },
    Zone {
        id: "npm",
        name: "Caché de npm",
        what_it_is: "Paquetes de Node.js ya descargados.",
        consequence: "npm los volverá a descargar cuando los necesite. Harán falta conexión y tiempo.",
        advanced: true,
        source: Origin::Folders(&[(Local, r"npm-cache\_cacache", Everything), (Local, r"npm-cache\_logs", Everything)]),
        ..DEFAULT_ZONE
    },
    Zone {
        id: "pip",
        name: "Caché de pip",
        what_it_is: "Paquetes de Python ya descargados.",
        consequence: "pip los volverá a descargar cuando los necesite.",
        advanced: true,
        source: Origin::Folders(&[(Local, r"pip\Cache", Everything)]),
        ..DEFAULT_ZONE
    },
    Zone {
        id: "cargo",
        name: "Caché de Cargo",
        what_it_is: "Paquetes de Rust ya descargados.",
        consequence: "Cargo los volverá a descargar. Sin conexión no podrás compilar.",
        advanced: true,
        source: Origin::Folders(&[
            (Profile, r".cargo\registry\cache", Everything),
            (Profile, r".cargo\registry\src", Everything),
        ]),
        ..DEFAULT_ZONE
    },
    Zone {
        id: "gradle",
        name: "Caché de Gradle",
        what_it_is: "Paquetes y resultados de compilaciones de Java y Android.",
        consequence: "La próxima compilación será más lenta y necesitará conexión.",
        advanced: true,
        source: Origin::Folders(&[(Profile, r".gradle\caches", Everything)]),
        ..DEFAULT_ZONE
    },
    Zone {
        id: "maven",
        name: "Repositorio local de Maven",
        what_it_is: "Paquetes de Java descargados y los que tú has instalado con «mvn install».",
        consequence: "Los descargados vuelven solos, pero los que instalaste tú no: tendrás que compilarlos otra vez.",
        regenerates: false,
        advanced: true,
        source: Origin::Folders(&[(Profile, r".m2\repository", Everything)]),
        ..DEFAULT_ZONE
    },
    Zone {
        id: "recent",
        section: Section::Traces,
        name: "Archivos recientes",
        what_it_is: "La lista de documentos y carpetas que has abierto.",
        consequence: "La lista de recientes quedará vacía. Tus archivos y los accesos fijados no se tocan.",
        regenerates: false,
        source: Origin::Folders(&[(Roaming, r"Microsoft\Windows\Recent", Named("", ".lnk"))]),
        ..DEFAULT_ZONE
    },
    Zone {
        id: "explorer-history",
        section: Section::Traces,
        name: "Historial del Explorador y de Ejecutar",
        what_it_is: "Lo que has escrito en la barra de direcciones, el buscador y el cuadro Ejecutar.",
        consequence: "Esos cuadros dejarán de sugerirte lo que escribiste antes.",
        regenerates: false,
        source: Origin::Keys(&[
            (r"Software\Microsoft\Windows\CurrentVersion\Explorer\RunMRU", "Historial de Ejecutar"),
            (r"Software\Microsoft\Windows\CurrentVersion\Explorer\TypedPaths", "Direcciones del Explorador"),
            (r"Software\Microsoft\Windows\CurrentVersion\Explorer\WordWheelQuery", "Búsquedas del Explorador"),
            (r"Software\Microsoft\Windows\CurrentVersion\Explorer\RecentDocs", "Nombres de documentos recientes"),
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
            assert!(z.what_it_is.ends_with('.') && z.consequence.ends_with('.'), "{}", z.id);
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
