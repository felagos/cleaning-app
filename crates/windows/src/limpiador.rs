//! Mide y borra. Lo que se borra aquí no se puede recuperar.

use limpiador_nucleo::limpieza::Base::{DatosPrograma, Itinerante, Local, LocalBajo, Perfil, Windows};
use limpiador_nucleo::limpieza::Filtro::{Nombre, Todo};
use limpiador_nucleo::limpieza::{Balance, Base, Filtro, Hallazgo, Objetivo, Origen, Pieza, Zona};
use limpiador_nucleo::puertos::Limpiador;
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

/// Limpia dentro de esas carpetas de partida.
pub struct LimpiadorWindows(pub Bases);

impl LimpiadorWindows {
    pub fn de_este_equipo() -> Self {
        Self(Bases::de_windows())
    }
}

impl Limpiador for LimpiadorWindows {
    fn analizar(&self, zona: &'static Zona, cancelado: &dyn Fn() -> bool) -> Hallazgo {
        analizar_zona(zona, &self.0, cancelado)
    }

    fn borrar(&self, piezas: &[Pieza]) -> Balance {
        borrar(piezas)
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
    let Ok(sid) = crate::permisos::sid_actual() else { return Vec::new() };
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
    let apartada =
        ruta.with_file_name(format!("~limpiador-{}-{}", std::process::id(), TURNO.fetch_add(1, Ordering::Relaxed)));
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

#[cfg(test)]
mod pruebas {
    use super::*;
    use limpiador_nucleo::limpieza::{Encargo, atender, buscar};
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
            rutas: Some(vec![
                PathBuf::from(bueno.to_string_lossy().to_uppercase()),
                ajeno.clone(),
                c.0.join(r"Minidump\..\System32\vital.dll"),
            ]),
        }];
        assert_eq!(atender(&e, &LimpiadorWindows(c.bases())).borrados, 1);
        assert!(!bueno.exists() && otro.exists() && ajeno.exists());
    }
}
