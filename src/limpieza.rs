//! Archivos y rastros que se pueden borrar. Lo que se borra aquí no se puede recuperar, así que:
//!
//! * solo se mira en las carpetas de `ZONAS`, nunca en otras;
//! * no se siguen enlaces a otras carpetas;
//! * se omite lo que esté en uso y lo que se haya tocado hace poco, donde eso importa;
//! * se borra exactamente lo que se enseñó, no lo que haya aparecido después.

use std::ffi::OsString;
use std::fs::{self, Metadata};
use std::io;
use std::os::windows::ffi::OsStringExt;
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, SystemTime};
use windows::Win32::Storage::FileSystem::{GetDriveTypeW, GetLogicalDrives};
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::UI::Shell::{
    FOLDERID_LocalAppData, FOLDERID_LocalAppDataLow, FOLDERID_Profile, FOLDERID_ProgramData, FOLDERID_RoamingAppData,
    FOLDERID_Windows, KNOWN_FOLDER_FLAG, SHGetKnownFolderPath,
};
use windows::core::{GUID, HSTRING};
use windows_registry::CURRENT_USER;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Apartado {
    Archivos,
    Rastros,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Base {
    Local,
    LocalBajo,
    Itinerante,
    Perfil,
    DatosPrograma,
    Windows,
}

#[derive(Clone, Copy, Debug)]
pub enum Filtro {
    Todo,
    /// Solo los archivos cuyo nombre empieza y termina así, sin distinguir mayúsculas.
    Nombre(&'static str, &'static str),
}

#[derive(Clone, Copy, Debug)]
pub enum Origen {
    /// Contenido de estas carpetas. Un tramo `*` equivale a cualquier subcarpeta.
    Carpetas(&'static [(Base, &'static str, Filtro)]),
    Papelera,
    /// Claves del registro del usuario que solo guardan historial.
    Claves(&'static [(&'static str, &'static str)]),
}

#[derive(Clone, Copy, Debug)]
pub struct Zona {
    pub id: &'static str,
    pub apartado: Apartado,
    pub nombre: &'static str,
    pub que_es: &'static str,
    pub consecuencia: &'static str,
    /// Windows o los programas lo vuelven a crear solos. Si es falso, hay que elegirlo a mano.
    pub se_regenera: bool,
    pub avanzado: bool,
    /// Está en carpetas de Windows y exige permiso de administrador.
    pub sistema: bool,
    /// Se omite lo modificado hace menos de un día.
    pub reposo: bool,
    pub origen: Origen,
}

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

pub fn buscar(id: &str) -> Option<&'static Zona> {
    ZONAS.iter().find(|z| z.id == id)
}

// ---- Análisis ------------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Objetivo {
    Ruta(PathBuf),
    /// El archivo guardado en la Papelera y su ficha con el nombre original.
    Papelera { datos: PathBuf, ficha: PathBuf },
    Clave(&'static str),
    /// Carpeta que solo se puede leer con permisos: se limpia entera, sin conocer su contenido.
    ZonaEntera,
}

#[derive(Clone, Debug)]
pub struct Pieza {
    pub objetivo: Objetivo,
    pub nombre: String,
    /// Dónde está o, en la Papelera, de dónde venía.
    pub lugar: String,
    pub bytes: u64,
    pub elementos: u64,
}

#[derive(Clone, Debug)]
pub struct Hallazgo {
    pub zona: &'static Zona,
    /// De mayor a menor tamaño.
    pub piezas: Vec<Pieza>,
}

impl Hallazgo {
    pub fn bytes(&self) -> u64 {
        self.piezas.iter().map(|p| p.bytes).sum()
    }
}

/// Carpetas de partida. En las pruebas apuntan todas a una carpeta propia.
#[derive(Clone, Debug)]
pub struct Bases(Vec<(Base, PathBuf)>);

impl Bases {
    pub fn de_windows() -> Self {
        let todas: [(Base, &GUID); 6] = [
            (Local, &FOLDERID_LocalAppData),
            (LocalBajo, &FOLDERID_LocalAppDataLow),
            (Itinerante, &FOLDERID_RoamingAppData),
            (Perfil, &FOLDERID_Profile),
            (DatosPrograma, &FOLDERID_ProgramData),
            (Windows, &FOLDERID_Windows),
        ];
        Self(todas.into_iter().filter_map(|(b, id)| Some((b, carpeta_conocida(id)?))).collect())
    }

    fn ruta(&self, base: Base) -> Option<&Path> {
        self.0.iter().find(|(b, _)| *b == base).map(|(_, r)| r.as_path())
    }
}

/// Se pregunta a Windows y no a las variables de entorno, que otro programa puede alterar.
fn carpeta_conocida(id: &GUID) -> Option<PathBuf> {
    // SAFETY: Windows devuelve una cadena propia que se copia y se libera aquí.
    unsafe {
        let texto = SHGetKnownFolderPath(id, KNOWN_FOLDER_FLAG(0), None).ok()?;
        let ruta = PathBuf::from(OsString::from_wide(texto.as_wide()));
        CoTaskMemFree(Some(texto.0.cast()));
        ruta.is_absolute().then_some(ruta)
    }
}

const ES_ENLACE: u32 = 0x400;

fn es_enlace(m: &Metadata) -> bool {
    m.file_attributes() & ES_ENLACE != 0
}

/// Carpetas reales que corresponden a un patrón, descartando cualquier enlace en el camino.
fn expandir(base: &Path, patron: &str) -> Vec<PathBuf> {
    let mut rutas = vec![base.to_path_buf()];
    for tramo in patron.split('\\').filter(|t| !t.is_empty()) {
        let siguientes: Vec<PathBuf> = if tramo == "*" {
            rutas.iter().filter_map(|r| fs::read_dir(r).ok()).flatten().flatten().map(|e| e.path()).collect()
        } else {
            rutas.iter().map(|r| r.join(tramo)).collect()
        };
        rutas = siguientes
            .into_iter()
            .filter(|r| fs::symlink_metadata(r).is_ok_and(|m| m.is_dir() && !es_enlace(&m)))
            .collect();
    }
    rutas
}

fn acepta(filtro: Filtro, nombre: &str, m: &Metadata) -> bool {
    match filtro {
        Todo => true,
        Nombre(inicio, fin) => {
            let n = nombre.to_lowercase();
            m.is_file() && n.starts_with(inicio) && n.ends_with(fin)
        }
    }
}

#[derive(Default)]
struct Medida {
    bytes: u64,
    elementos: u64,
    ultimo_uso: Option<SystemTime>,
}

impl Medida {
    /// Suma un archivo o una carpeta con todo su contenido, sin entrar en enlaces.
    fn sumar(&mut self, ruta: &Path, m: &Metadata, cancelado: &dyn Fn() -> bool) {
        // La fecha de creación cuenta: al extraer un archivo se suele conservar la de modificación.
        for fecha in [m.modified(), m.created()].into_iter().flatten() {
            self.ultimo_uso = self.ultimo_uso.max(Some(fecha));
        }
        if es_enlace(m) || !m.is_dir() {
            self.elementos += 1;
            self.bytes += if es_enlace(m) { 0 } else { m.len() };
            return;
        }
        let Ok(hijos) = fs::read_dir(ruta) else { return };
        for hijo in hijos.flatten() {
            if cancelado() {
                return;
            }
            // En Windows, los datos de `DirEntry` no siguen enlaces.
            if let Ok(m) = hijo.metadata() {
                self.sumar(&hijo.path(), &m, cancelado);
            }
        }
    }
}

fn medir(ruta: &Path, cancelado: &dyn Fn() -> bool) -> Medida {
    let mut medida = Medida::default();
    if let Ok(m) = fs::symlink_metadata(ruta) {
        medida.sumar(ruta, &m, cancelado);
    }
    medida
}

const REPOSO: Duration = Duration::from_secs(24 * 60 * 60);

fn reciente(medida: &Medida) -> bool {
    // Una fecha futura también se trata como reciente.
    medida.ultimo_uso.is_none_or(|f| f.elapsed().map_or(true, |t| t < REPOSO))
}

fn analizar_carpetas(
    zona: &'static Zona,
    bases: &Bases,
    carpetas: &[(Base, &str, Filtro)],
    cancelado: &dyn Fn() -> bool,
) -> Vec<Pieza> {
    let mut piezas = Vec::new();
    let mut sin_acceso = false;
    for (base, patron, filtro) in carpetas {
        let Some(base) = bases.ruta(*base) else { continue };
        for carpeta in expandir(base, patron) {
            let entradas = match fs::read_dir(&carpeta) {
                Ok(e) => e,
                Err(e) => {
                    sin_acceso |= e.kind() == io::ErrorKind::PermissionDenied;
                    continue;
                }
            };
            for entrada in entradas.flatten() {
                if cancelado() {
                    return piezas;
                }
                let Ok(m) = entrada.metadata() else { continue };
                let nombre = entrada.file_name().to_string_lossy().into_owned();
                if !acepta(*filtro, &nombre, &m) {
                    continue;
                }
                let ruta = entrada.path();
                let mut medida = Medida::default();
                medida.sumar(&ruta, &m, cancelado);
                if zona.reposo && reciente(&medida) {
                    continue;
                }
                piezas.push(Pieza {
                    lugar: carpeta.display().to_string(),
                    objetivo: Objetivo::Ruta(ruta),
                    nombre,
                    bytes: medida.bytes,
                    elementos: medida.elementos,
                });
            }
        }
    }
    if sin_acceso && zona.sistema {
        piezas.push(Pieza {
            objetivo: Objetivo::ZonaEntera,
            nombre: "Contenido visible solo con permiso de administrador".into(),
            lugar: String::new(),
            bytes: 0,
            elementos: 0,
        });
    }
    piezas
}

/// Lee la ficha `$I` de la Papelera: ruta original del archivo eliminado.
fn ruta_original(ficha: &[u8]) -> Option<String> {
    let version = u64::from_le_bytes(ficha.get(..8)?.try_into().ok()?);
    // La versión 2 añade la longitud del nombre; la 1 usa un espacio fijo.
    let texto = match version {
        1 => ficha.get(24..)?,
        2 => ficha.get(28..)?,
        _ => return None,
    };
    let letras: Vec<u16> =
        texto.chunks_exact(2).map(|b| u16::from_le_bytes([b[0], b[1]])).take_while(|c| *c != 0).collect();
    (!letras.is_empty()).then(|| String::from_utf16_lossy(&letras))
}

fn analizar_papelera(carpeta: &Path, cancelado: &dyn Fn() -> bool) -> Vec<Pieza> {
    let mut piezas = Vec::new();
    if !fs::symlink_metadata(carpeta).is_ok_and(|m| m.is_dir() && !es_enlace(&m)) {
        return piezas;
    }
    for entrada in fs::read_dir(carpeta).into_iter().flatten().flatten() {
        if cancelado() {
            break;
        }
        let nombre = entrada.file_name().to_string_lossy().into_owned();
        let Some(resto) = nombre.strip_prefix("$I") else { continue };
        let ficha = entrada.path();
        let datos = carpeta.join(format!("$R{resto}"));
        if fs::symlink_metadata(&datos).is_err() {
            continue;
        }
        let original = fs::read(&ficha).ok().and_then(|b| ruta_original(&b)).unwrap_or(nombre);
        let medida = medir(&datos, cancelado);
        let (lugar, nombre) = original.rsplit_once('\\').unwrap_or(("", &original));
        piezas.push(Pieza {
            nombre: nombre.into(),
            lugar: lugar.into(),
            objetivo: Objetivo::Papelera { datos, ficha },
            bytes: medida.bytes,
            elementos: medida.elementos,
        });
    }
    piezas
}

fn papeleras() -> Vec<PathBuf> {
    const EXTRAIBLE: u32 = 2;
    const FIJA: u32 = 3;
    let Ok(sid) = crate::elevacion::sid_actual() else { return Vec::new() };
    // SAFETY: consultas sin punteros de salida.
    let unidades = unsafe { GetLogicalDrives() };
    (0..26u8)
        .filter(|i| unidades & (1 << i) != 0)
        .map(|i| format!("{}:\\", char::from(b'A' + i)))
        .filter(|u| [EXTRAIBLE, FIJA].contains(&unsafe { GetDriveTypeW(&HSTRING::from(u.as_str())) }))
        .map(|u| PathBuf::from(format!("{u}$Recycle.Bin\\{sid}")))
        .collect()
}

fn analizar_claves(claves: &[(&'static str, &'static str)]) -> Vec<Pieza> {
    claves
        .iter()
        .filter_map(|(clave, nombre)| {
            let k = CURRENT_USER.open(clave).ok()?;
            let entradas = k.values().ok()?.filter(|(n, _)| !n.to_lowercase().starts_with("mrulist")).count();
            (entradas > 0).then(|| Pieza {
                objetivo: Objetivo::Clave(clave),
                nombre: (*nombre).into(),
                lugar: format!("HKCU\\{clave}"),
                bytes: 0,
                elementos: entradas as u64,
            })
        })
        .collect()
}

fn analizar_zona(zona: &'static Zona, bases: &Bases, cancelado: &dyn Fn() -> bool) -> Hallazgo {
    let mut piezas = match zona.origen {
        Origen::Carpetas(c) => analizar_carpetas(zona, bases, c, cancelado),
        Origen::Papelera => papeleras().iter().flat_map(|p| analizar_papelera(p, cancelado)).collect(),
        Origen::Claves(c) => analizar_claves(c),
    };
    piezas.sort_by(|a, b| b.bytes.cmp(&a.bytes).then_with(|| a.nombre.cmp(&b.nombre)));
    Hallazgo { zona, piezas }
}

/// Mira todas las zonas a la vez. No borra ni cambia nada.
pub fn analizar(cancelado: &(dyn Fn() -> bool + Sync)) -> Vec<Hallazgo> {
    let bases = Bases::de_windows();
    let mut hallazgos: Vec<Hallazgo> = std::thread::scope(|s| {
        let hilos: Vec<_> = ZONAS.iter().map(|z| s.spawn(|| analizar_zona(z, &bases, &|| cancelado()))).collect();
        hilos.into_iter().filter_map(|h| h.join().ok()).collect()
    });
    hallazgos.retain(|h| !h.piezas.is_empty());
    hallazgos
}

// ---- Borrado -------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Balance {
    pub bytes: u64,
    pub borrados: u64,
    /// En uso o protegidos: se han dejado como estaban, o a medias si algo se bloqueó durante el borrado.
    pub omitidos: u64,
}

impl Balance {
    pub fn sumar(&mut self, otro: Self) {
        self.bytes += otro.bytes;
        self.borrados += otro.borrados;
        self.omitidos += otro.omitidos;
    }
}

/// Borra una ruta. Las carpetas se renombran antes: Windows lo impide si algo de dentro está
/// abierto, y así una carpeta en uso se deja entera en lugar de quedar a medias.
fn borrar_ruta(ruta: &Path) -> io::Result<()> {
    static TURNO: AtomicU32 = AtomicU32::new(0);
    let m = fs::symlink_metadata(ruta)?;
    if es_enlace(&m) {
        // Quita el enlace, nunca lo que hay al otro lado.
        return fs::remove_dir(ruta).or_else(|_| fs::remove_file(ruta));
    }
    if !m.is_dir() {
        return fs::remove_file(ruta).or_else(|e| {
            // Un archivo de solo lectura no se deja borrar hasta quitarle esa marca.
            let mut permisos = m.permissions();
            if !permisos.readonly() {
                return Err(e);
            }
            #[expect(clippy::permissions_set_readonly_false, reason = "en Windows solo quita el atributo")]
            permisos.set_readonly(false);
            fs::set_permissions(ruta, permisos)?;
            fs::remove_file(ruta)
        });
    }
    let apartada = ruta.with_file_name(format!(
        "~limpiador-{}-{}",
        std::process::id(),
        TURNO.fetch_add(1, Ordering::Relaxed)
    ));
    fs::rename(ruta, &apartada)?;
    // La biblioteca estándar no sigue enlaces al borrar un árbol.
    fs::remove_dir_all(&apartada).inspect_err(|_| {
        let _ = fs::rename(&apartada, ruta);
    })
}

fn borrar_pieza(pieza: &Pieza) -> Balance {
    let hecho = match &pieza.objetivo {
        Objetivo::Ruta(r) => borrar_ruta(r),
        // Sin la ficha, el archivo dejaría de verse en la Papelera: se quita después de los datos.
        Objetivo::Papelera { datos, ficha } => borrar_ruta(datos).map(|()| {
            let _ = fs::remove_file(ficha);
        }),
        Objetivo::Clave(clave) => CURRENT_USER.remove_tree(clave).map_err(io::Error::from),
        Objetivo::ZonaEntera => return Balance::default(),
    };
    match hecho {
        Ok(()) => Balance { bytes: pieza.bytes, borrados: pieza.elementos, omitidos: 0 },
        // Ya no estaba: no es un fallo, pero tampoco se ha liberado nada.
        Err(e) if e.kind() == io::ErrorKind::NotFound => Balance::default(),
        Err(_) => {
            let queda = match &pieza.objetivo {
                Objetivo::Ruta(r) | Objetivo::Papelera { datos: r, .. } => medir(r, &|| false),
                _ => Medida { bytes: pieza.bytes, elementos: pieza.elementos, ultimo_uso: None },
            };
            Balance {
                bytes: pieza.bytes.saturating_sub(queda.bytes),
                borrados: pieza.elementos.saturating_sub(queda.elementos),
                omitidos: queda.elementos.max(1),
            }
        }
    }
}

/// Borra lo indicado, que debe venir de un análisis. No tiene vuelta atrás.
pub fn borrar(piezas: &[Pieza]) -> Balance {
    let mut total = Balance::default();
    for p in piezas {
        total.sumar(borrar_pieza(p));
    }
    total
}

// ---- Encargo con permisos ------------------------------------------------------------------

/// Lo que se pide borrar en una zona del sistema: entera o solo algunas rutas.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Encargo {
    pub zona: String,
    pub rutas: Option<Vec<PathBuf>>,
}

/// Texto para pasarlo como argumento: `zona` o `zona:ruta:ruta`, con las rutas en hexadecimal.
pub fn a_argumento(encargos: &[Encargo]) -> String {
    let partes: Vec<String> = encargos
        .iter()
        .map(|e| {
            let mut t = e.zona.clone();
            for r in e.rutas.iter().flatten() {
                t.push(':');
                t.extend(r.to_string_lossy().bytes().map(|b| format!("{b:02x}")));
            }
            t
        })
        .collect();
    partes.join(",")
}

pub fn de_argumento(texto: &str) -> Option<Vec<Encargo>> {
    texto
        .split(',')
        .map(|parte| {
            let mut campos = parte.split(':');
            let zona = buscar(campos.next()?).filter(|z| z.sistema)?;
            let rutas: Vec<PathBuf> = campos
                .map(|h| String::from_utf8(crate::cambios::de_hex(h)?).ok().map(PathBuf::from))
                .collect::<Option<_>>()?;
            Some(Encargo { zona: zona.id.into(), rutas: (!rutas.is_empty()).then_some(rutas) })
        })
        .collect()
}

/// Windows no distingue mayúsculas en las rutas: `C:\Windows` y `C:\WINDOWS` son la misma.
fn misma_ruta(a: &Path, b: &Path) -> bool {
    a.to_string_lossy().to_lowercase() == b.to_string_lossy().to_lowercase()
}

/// Parte con permisos. Vuelve a analizar por su cuenta y solo borra lo que encuentra ella misma,
/// así que una ruta ajena a la zona no sirve de nada.
pub fn atender(encargos: &[Encargo], bases: &Bases) -> Balance {
    let mut total = Balance::default();
    for e in encargos {
        let Some(zona) = buscar(&e.zona).filter(|z| z.sistema) else { continue };
        let mut hallazgo = analizar_zona(zona, bases, &|| false);
        if let Some(rutas) = &e.rutas {
            hallazgo.piezas.retain(|p| matches!(&p.objetivo, Objetivo::Ruta(r) if rutas.iter().any(|x| misma_ruta(x, r))));
        }
        total.sumar(borrar(&hallazgo.piezas));
    }
    total
}

/// Tamaño en palabras, con coma decimal: «6,8 GB».
pub fn tamano(bytes: u64) -> String {
    const UNIDADES: [&str; 4] = ["KB", "MB", "GB", "TB"];
    if bytes < 1024 {
        return format!("{bytes} bytes");
    }
    let mut valor = bytes as f64 / 1024.0;
    let mut i = 0;
    while valor >= 1000.0 && i + 1 < UNIDADES.len() {
        valor /= 1024.0;
        i += 1;
    }
    let texto = if valor < 10.0 && i > 0 { format!("{valor:.1}") } else { format!("{valor:.0}") };
    format!("{} {}", texto.replace('.', ","), UNIDADES[i])
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use std::collections::HashSet;
    use std::fs::File;
    use std::process::Command;

    /// Carpeta propia de cada prueba; se borra al terminar.
    struct Campo(PathBuf);

    impl Campo {
        fn nuevo(nombre: &str) -> Self {
            let r = std::env::temp_dir().join(format!("limpiador-prueba-{nombre}-{}", std::process::id()));
            fs::create_dir_all(&r).unwrap();
            // Los nombres cortos (8.3) impedirían comparar rutas.
            Self(PathBuf::from(fs::canonicalize(r).unwrap().to_string_lossy().trim_start_matches(r"\\?\")))
        }

        fn archivo(&self, ruta: &str, bytes: usize) -> PathBuf {
            let r = self.0.join(ruta);
            fs::create_dir_all(r.parent().unwrap()).unwrap();
            fs::write(&r, vec![1; bytes]).unwrap();
            r
        }

        fn bases(&self) -> Bases {
            Bases([Local, LocalBajo, Itinerante, Perfil, DatosPrograma, Windows].map(|b| (b, self.0.clone())).to_vec())
        }

        /// Enlace de carpeta (junction), que un usuario normal puede crear.
        fn enlace(&self, desde: &str, hasta: &Path) -> PathBuf {
            let r = self.0.join(desde);
            fs::create_dir_all(r.parent().unwrap()).unwrap();
            let hecho = Command::new("cmd").args(["/c", "mklink", "/J"]).arg(&r).arg(hasta).output().unwrap();
            assert!(hecho.status.success());
            r
        }

        fn envejecer(&self, ruta: &Path) {
            use std::os::windows::fs::{FileTimesExt, OpenOptionsExt};
            const PARA_CARPETAS: u32 = 0x0200_0000;
            let viejo = SystemTime::now() - Duration::from_secs(3 * 24 * 3600);
            let f = fs::OpenOptions::new().write(true).custom_flags(PARA_CARPETAS).open(ruta).unwrap();
            f.set_times(fs::FileTimes::new().set_modified(viejo).set_created(viejo)).unwrap();
        }
    }

    impl Drop for Campo {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn ver(id: &str, c: &Campo) -> Hallazgo {
        analizar_zona(buscar(id).unwrap(), &c.bases(), &|| false)
    }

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

    #[test]
    fn mide_y_borra_solo_lo_elegido() {
        let c = Campo::nuevo("elegido");
        let grande = c.archivo(r"D3DSCache\grande\a.bin", 5000);
        let chico = c.archivo(r"D3DSCache\chico.bin", 100);
        let ajeno = c.archivo(r"Documentos\importante.txt", 50);
        let h = ver("shaders", &c);
        assert_eq!(h.piezas.iter().map(|p| p.bytes).collect::<Vec<_>>(), [5000, 100]);
        assert_eq!(borrar(&h.piezas[..1]), Balance { bytes: 5000, borrados: 1, omitidos: 0 });
        assert!(!grande.exists() && !grande.parent().unwrap().exists());
        assert!(chico.exists() && ajeno.exists());
        assert!(c.0.join("D3DSCache").exists(), "la carpeta de la caché se conserva");
    }

    #[test]
    fn no_sigue_enlaces_al_medir_ni_al_borrar() {
        let c = Campo::nuevo("enlaces");
        let tesoro = c.archivo(r"Fuera\tesoro.txt", 9000);
        let fuera = c.0.join("Fuera");
        c.enlace(r"D3DSCache\directo", &fuera);
        c.archivo(r"D3DSCache\normal\x.bin", 10);
        c.enlace(r"D3DSCache\normal\dentro", &fuera);
        let h = ver("shaders", &c);
        assert_eq!(h.bytes(), 10, "lo que hay tras el enlace no cuenta");
        assert_eq!(borrar(&h.piezas).omitidos, 0);
        assert!(tesoro.exists(), "el destino del enlace no se toca");
        assert_eq!(fs::read_dir(c.0.join("D3DSCache")).unwrap().count(), 0);
    }

    #[test]
    fn descarta_una_zona_que_es_un_enlace() {
        let c = Campo::nuevo("raiz");
        let tesoro = c.archivo(r"Fuera\tesoro.txt", 9000);
        c.enlace("D3DSCache", &c.0.join("Fuera"));
        assert!(ver("shaders", &c).piezas.is_empty());
        assert!(tesoro.exists());
    }

    #[test]
    fn una_carpeta_en_uso_se_deja_entera() {
        use std::os::windows::fs::OpenOptionsExt;
        let c = Campo::nuevo("uso");
        let otro = c.archivo(r"D3DSCache\app\otro.bin", 20);
        let abierto = c.archivo(r"D3DSCache\app\sub\abierto.bin", 10);
        let manejador = fs::OpenOptions::new().read(true).share_mode(0).open(&abierto).unwrap();
        let h = ver("shaders", &c);
        let b = borrar(&h.piezas);
        assert_eq!((b.bytes, b.borrados), (0, 0));
        assert!(b.omitidos > 0);
        assert!(otro.exists() && abierto.exists(), "no debe quedar a medias ni con otro nombre");
        drop(manejador);
        assert_eq!(borrar(&h.piezas).omitidos, 0);
        assert!(!otro.exists());
    }

    #[test]
    fn respeta_lo_usado_en_las_ultimas_24_horas() {
        let c = Campo::nuevo("reposo");
        c.archivo(r"Temp\nuevo.tmp", 10);
        let viejo = c.archivo(r"Temp\viejo.tmp", 20);
        c.envejecer(&viejo);
        // Carpeta vieja con un archivo reciente dentro: se conserva entera.
        let mixta = c.archivo(r"Temp\mixta\viejo.tmp", 30);
        c.envejecer(&mixta);
        c.archivo(r"Temp\mixta\nuevo.tmp", 40);
        c.envejecer(&c.0.join(r"Temp\mixta"));
        let h = ver("temporales", &c);
        assert_eq!(h.piezas.iter().map(|p| p.nombre.as_str()).collect::<Vec<_>>(), ["viejo.tmp"]);
    }

    #[test]
    fn los_filtros_y_comodines_acotan() {
        let c = Campo::nuevo("filtros");
        c.archivo(r"Microsoft\Windows\Explorer\thumbcache_96.db", 10);
        c.archivo(r"Microsoft\Windows\Explorer\otra.db", 10);
        assert_eq!(ver("miniaturas", &c).piezas.len(), 1);
        c.archivo(r"Google\Chrome\User Data\Default\Cache\f_1", 10);
        c.archivo(r"Google\Chrome\User Data\Profile 1\Code Cache\f_2", 10);
        c.archivo(r"Google\Chrome\User Data\Default\Login Data", 10);
        let h = ver("chrome", &c);
        assert_eq!(h.piezas.len(), 2);
        assert!(h.piezas.iter().all(|p| p.nombre != "Login Data"));
        c.archivo(r"Microsoft\Windows\Recent\doc.lnk", 10);
        c.archivo(r"Microsoft\Windows\Recent\AutomaticDestinations\f01b4d95cf55d32a.automaticDestinations-ms", 10);
        assert_eq!(ver("recientes", &c).piezas.len(), 1, "los accesos fijados no se ofrecen");
    }

    #[test]
    fn la_papelera_muestra_el_nombre_original() {
        let c = Campo::nuevo("papelera");
        let original: Vec<u16> = "C:\\Fotos\\playa ñ.jpg\0".encode_utf16().collect();
        let mut ficha = 2u64.to_le_bytes().to_vec();
        ficha.extend([0; 16]);
        ficha.extend((original.len() as u32).to_le_bytes());
        ficha.extend(original.iter().flat_map(|c| c.to_le_bytes()));
        let i = c.archivo("$IABC.jpg", 0);
        fs::write(&i, ficha).unwrap();
        let r = c.archivo("$RABC.jpg", 700);
        let suelto = c.archivo("$RSINFICHA.jpg", 5);
        let p = analizar_papelera(&c.0, &|| false);
        assert_eq!(p.len(), 1);
        assert_eq!((p[0].nombre.as_str(), p[0].lugar.as_str(), p[0].bytes), ("playa ñ.jpg", "C:\\Fotos", 700));
        assert_eq!(borrar_pieza(&p[0]).bytes, 700);
        assert!(!i.exists() && !r.exists() && suelto.exists());
        assert_eq!(ruta_original(&[9; 40]), None);
        assert_eq!(ruta_original(&[]), None);
    }

    #[test]
    fn borra_archivos_de_solo_lectura() {
        let c = Campo::nuevo("lectura");
        let r = c.archivo(r"D3DSCache\fijo.bin", 10);
        let mut p = File::open(&r).unwrap().metadata().unwrap().permissions();
        p.set_readonly(true);
        fs::set_permissions(&r, p).unwrap();
        assert_eq!(borrar(&ver("shaders", &c).piezas).borrados, 1);
        assert!(!r.exists());
    }

    #[test]
    fn el_encargo_con_permisos_no_sale_de_su_zona() {
        let c = Campo::nuevo("encargo");
        let bueno = c.archivo(r"Minidump\a.dmp", 10);
        let otro = c.archivo(r"Minidump\b.dmp", 10);
        let ajeno = c.archivo(r"System32\vital.dll", 10);
        let e = vec![Encargo {
            zona: "errores-windows".into(),
            // Con otras mayúsculas, como puede devolverlas Windows.
            rutas: Some(vec![PathBuf::from(bueno.to_string_lossy().to_uppercase()), ajeno.clone(), c.0.join(r"Minidump\..\System32\vital.dll")]),
        }];
        let e = de_argumento(&a_argumento(&e)).unwrap();
        assert_eq!(atender(&e, &c.bases()).borrados, 1);
        assert!(!bueno.exists() && otro.exists() && ajeno.exists());
        assert_eq!(de_argumento("temporales"), None, "una zona del usuario no se limpia con permisos");
        assert_eq!(de_argumento("inventada"), None);
        assert_eq!(de_argumento("errores-windows:zz"), None);
    }

    #[test]
    fn escribe_tamanos_legibles() {
        assert_eq!(tamano(0), "0 bytes");
        assert_eq!(tamano(2048), "2 KB");
        assert_eq!(tamano(6_800 * 1024 * 1024), "6,6 GB");
        assert_eq!(tamano(1010 * 1024 * 1024), "1,0 GB");
        assert_eq!(tamano(25 * 1024 * 1024 * 1024), "25 GB");
    }
}
