//! Las únicas carpetas y claves en las que se borra.

use super::{Apartado, Base, Filtro, Origen, Zona};
use Base::{DatosPrograma, Itinerante, Local, LocalBajo, Perfil, Windows};
use Filtro::{Nombre, Todo};

const ZONA: Zona = Zona {
    id: "",
    apartado: Apartado::Archivos,
    nombre: "",
    que_es: "",
    consecuencia: "",
    se_regenera: true,
    avanzado: false,
    sistema: false,
    reposo: false,
    origen: Origen::Papelera,
};

pub static ZONAS: &[Zona] = &[
    Zona {
        id: "temporales",
        nombre: "Archivos temporales",
        que_es: "Restos que dejan los programas mientras trabajan o se instalan.",
        consecuencia: "Nada importante. Se conserva lo que se haya usado en las últimas 24 horas.",
        reposo: true,
        origen: Origen::Carpetas(&[(Local, r"Temp", Todo)]),
        ..ZONA
    },
    Zona {
        id: "papelera",
        nombre: "Papelera",
        que_es: "Archivos que tú has eliminado.",
        consecuencia: "Son archivos tuyos y no podrás restaurarlos. Mira la lista antes de borrar.",
        se_regenera: false,
        origen: Origen::Papelera,
        ..ZONA
    },
    Zona {
        id: "brave",
        nombre: "Caché de Brave",
        que_es: "Copias de páginas e imágenes para cargarlas antes.",
        consecuencia: "Las webs tardarán algo más la primera vez. No se borran contraseñas ni sesiones. Cierra antes el navegador.",
        origen: Origen::Carpetas(&[
            (Local, r"BraveSoftware\Brave-Browser\User Data\*\Cache", Todo),
            (Local, r"BraveSoftware\Brave-Browser\User Data\*\Code Cache", Todo),
            (Local, r"BraveSoftware\Brave-Browser\User Data\*\GPUCache", Todo),
        ]),
        ..ZONA
    },
    Zona {
        id: "chrome",
        nombre: "Caché de Google Chrome",
        que_es: "Copias de páginas e imágenes para cargarlas antes.",
        consecuencia: "Las webs tardarán algo más la primera vez. No se borran contraseñas ni sesiones. Cierra antes el navegador.",
        origen: Origen::Carpetas(&[
            (Local, r"Google\Chrome\User Data\*\Cache", Todo),
            (Local, r"Google\Chrome\User Data\*\Code Cache", Todo),
            (Local, r"Google\Chrome\User Data\*\GPUCache", Todo),
        ]),
        ..ZONA
    },
    Zona {
        id: "edge",
        nombre: "Caché de Microsoft Edge",
        que_es: "Copias de páginas e imágenes para cargarlas antes.",
        consecuencia: "Las webs tardarán algo más la primera vez. No se borran contraseñas ni sesiones. Cierra antes el navegador.",
        origen: Origen::Carpetas(&[
            (Local, r"Microsoft\Edge\User Data\*\Cache", Todo),
            (Local, r"Microsoft\Edge\User Data\*\Code Cache", Todo),
            (Local, r"Microsoft\Edge\User Data\*\GPUCache", Todo),
        ]),
        ..ZONA
    },
    Zona {
        id: "firefox",
        nombre: "Caché de Firefox",
        que_es: "Copias de páginas e imágenes para cargarlas antes.",
        consecuencia: "Las webs tardarán algo más la primera vez. No se borran contraseñas ni sesiones. Cierra antes el navegador.",
        origen: Origen::Carpetas(&[(Local, r"Mozilla\Firefox\Profiles\*\cache2", Todo)]),
        ..ZONA
    },
    Zona {
        id: "apps",
        nombre: "Caché de Discord y VS Code",
        que_es: "Copias de imágenes y código para abrir antes estas aplicaciones.",
        consecuencia: "Tardarán algo más en abrirse la primera vez. Ciérralas antes.",
        origen: Origen::Carpetas(&[
            (Itinerante, r"discord\Cache", Todo),
            (Itinerante, r"discord\Code Cache", Todo),
            (Itinerante, r"discord\GPUCache", Todo),
            (Itinerante, r"Code\Cache", Todo),
            (Itinerante, r"Code\Code Cache", Todo),
            (Itinerante, r"Code\CachedData", Todo),
            (Itinerante, r"Code\GPUCache", Todo),
        ]),
        ..ZONA
    },
    Zona {
        id: "shaders",
        nombre: "Shaders de juegos",
        que_es: "Datos gráficos que los juegos y el controlador preparan una vez.",
        consecuencia: "Los juegos pueden ir a tirones hasta que los vuelvan a preparar.",
        origen: Origen::Carpetas(&[
            (Local, r"NVIDIA\DXCache", Todo),
            (Local, r"NVIDIA\GLCache", Todo),
            (LocalBajo, r"NVIDIA\PerDriverVersion\DXCache", Todo),
            (Local, r"AMD\DxCache", Todo),
            (Local, r"D3DSCache", Todo),
        ]),
        ..ZONA
    },
    Zona {
        id: "miniaturas",
        nombre: "Miniaturas",
        que_es: "Vistas previas de fotos, vídeos e iconos en las carpetas.",
        consecuencia: "Las carpetas con fotos tardarán más en mostrarse la primera vez.",
        origen: Origen::Carpetas(&[
            (Local, r"Microsoft\Windows\Explorer", Nombre("thumbcache_", ".db")),
            (Local, r"Microsoft\Windows\Explorer", Nombre("iconcache_", ".db")),
        ]),
        ..ZONA
    },
    Zona {
        id: "errores",
        nombre: "Informes de error de tus programas",
        que_es: "Datos que se guardan cuando un programa falla.",
        consecuencia: "No podrás usarlos para investigar fallos anteriores.",
        origen: Origen::Carpetas(&[
            (Local, r"CrashDumps", Todo),
            (Local, r"Microsoft\Windows\WER\ReportArchive", Todo),
            (Local, r"Microsoft\Windows\WER\ReportQueue", Todo),
        ]),
        ..ZONA
    },
    Zona {
        id: "temporales-windows",
        nombre: "Temporales de Windows",
        que_es: "Restos de instalaciones y tareas del sistema.",
        consecuencia: "Nada importante. Se conserva lo que se haya usado en las últimas 24 horas.",
        sistema: true,
        reposo: true,
        origen: Origen::Carpetas(&[(Windows, r"Temp", Todo)]),
        ..ZONA
    },
    Zona {
        id: "windows-update",
        nombre: "Descargas de Windows Update",
        que_es: "Archivos de actualizaciones ya descargadas.",
        consecuencia: "Si queda una actualización pendiente, se volverá a descargar.",
        sistema: true,
        reposo: true,
        origen: Origen::Carpetas(&[(Windows, r"SoftwareDistribution\Download", Todo)]),
        ..ZONA
    },
    Zona {
        id: "errores-windows",
        nombre: "Informes de error de Windows",
        que_es: "Datos que se guardan cuando falla el sistema, incluidos los pantallazos azules.",
        consecuencia: "No podrás usarlos para investigar fallos anteriores.",
        sistema: true,
        origen: Origen::Carpetas(&[
            (DatosPrograma, r"Microsoft\Windows\WER\ReportArchive", Todo),
            (DatosPrograma, r"Microsoft\Windows\WER\ReportQueue", Todo),
            (Windows, r"Minidump", Todo),
            (Windows, r"LiveKernelReports", Todo),
            (Windows, r"", Nombre("memory.dmp", "")),
        ]),
        ..ZONA
    },
    Zona {
        id: "registros-windows",
        nombre: "Registros antiguos de mantenimiento",
        que_es: "Anotaciones ya archivadas de instalaciones y reparaciones de Windows.",
        consecuencia: "Será más difícil investigar un problema antiguo de actualización.",
        avanzado: true,
        sistema: true,
        origen: Origen::Carpetas(&[(Windows, r"Logs\CBS", Nombre("cbspersist_", ""))]),
        ..ZONA
    },
    Zona {
        id: "npm",
        nombre: "Caché de npm",
        que_es: "Paquetes de Node.js ya descargados.",
        consecuencia: "npm los volverá a descargar cuando los necesite. Harán falta conexión y tiempo.",
        avanzado: true,
        origen: Origen::Carpetas(&[(Local, r"npm-cache\_cacache", Todo), (Local, r"npm-cache\_logs", Todo)]),
        ..ZONA
    },
    Zona {
        id: "pip",
        nombre: "Caché de pip",
        que_es: "Paquetes de Python ya descargados.",
        consecuencia: "pip los volverá a descargar cuando los necesite.",
        avanzado: true,
        origen: Origen::Carpetas(&[(Local, r"pip\Cache", Todo)]),
        ..ZONA
    },
    Zona {
        id: "cargo",
        nombre: "Caché de Cargo",
        que_es: "Paquetes de Rust ya descargados.",
        consecuencia: "Cargo los volverá a descargar. Sin conexión no podrás compilar.",
        avanzado: true,
        origen: Origen::Carpetas(&[(Perfil, r".cargo\registry\cache", Todo), (Perfil, r".cargo\registry\src", Todo)]),
        ..ZONA
    },
    Zona {
        id: "gradle",
        nombre: "Caché de Gradle",
        que_es: "Paquetes y resultados de compilaciones de Java y Android.",
        consecuencia: "La próxima compilación será más lenta y necesitará conexión.",
        avanzado: true,
        origen: Origen::Carpetas(&[(Perfil, r".gradle\caches", Todo)]),
        ..ZONA
    },
    Zona {
        id: "maven",
        nombre: "Repositorio local de Maven",
        que_es: "Paquetes de Java descargados y los que tú has instalado con «mvn install».",
        consecuencia: "Los descargados vuelven solos, pero los que instalaste tú no: tendrás que compilarlos otra vez.",
        se_regenera: false,
        avanzado: true,
        origen: Origen::Carpetas(&[(Perfil, r".m2\repository", Todo)]),
        ..ZONA
    },
    Zona {
        id: "recientes",
        apartado: Apartado::Rastros,
        nombre: "Archivos recientes",
        que_es: "La lista de documentos y carpetas que has abierto.",
        consecuencia: "La lista de recientes quedará vacía. Tus archivos y los accesos fijados no se tocan.",
        se_regenera: false,
        origen: Origen::Carpetas(&[(Itinerante, r"Microsoft\Windows\Recent", Nombre("", ".lnk"))]),
        ..ZONA
    },
    Zona {
        id: "historial-explorador",
        apartado: Apartado::Rastros,
        nombre: "Historial del Explorador y de Ejecutar",
        que_es: "Lo que has escrito en la barra de direcciones, el buscador y el cuadro Ejecutar.",
        consecuencia: "Esos cuadros dejarán de sugerirte lo que escribiste antes.",
        se_regenera: false,
        origen: Origen::Claves(&[
            (r"Software\Microsoft\Windows\CurrentVersion\Explorer\RunMRU", "Historial de Ejecutar"),
            (r"Software\Microsoft\Windows\CurrentVersion\Explorer\TypedPaths", "Direcciones del Explorador"),
            (r"Software\Microsoft\Windows\CurrentVersion\Explorer\WordWheelQuery", "Búsquedas del Explorador"),
            (r"Software\Microsoft\Windows\CurrentVersion\Explorer\RecentDocs", "Nombres de documentos recientes"),
        ]),
        ..ZONA
    },
];

#[cfg(test)]
mod pruebas {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn las_zonas_estan_bien_definidas() {
        let mut vistos = HashSet::new();
        for z in ZONAS {
            assert!(vistos.insert(z.id), "repetida: {}", z.id);
            assert!(z.que_es.ends_with('.') && z.consecuencia.ends_with('.'), "{}", z.id);
            if let Origen::Carpetas(c) = z.origen {
                for (base, patron, filtro) in c {
                    assert!(!patron.contains("..") && !patron.contains('/') && !patron.contains(':'), "{}", z.id);
                    // Nunca una carpeta base entera, salvo que un nombre concreto la acote.
                    assert!(!patron.is_empty() || matches!(filtro, Nombre(i, _) if !i.is_empty()), "{}", z.id);
                    assert_eq!(z.sistema, matches!(base, Windows | DatosPrograma), "{}", z.id);
                }
            } else {
                assert!(!z.sistema);
            }
        }
    }
}
