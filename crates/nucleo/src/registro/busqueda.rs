//! Busca lo que apunta a algo que falta. Solo lee, y ante la duda no lo da por roto.

use super::{Objetivo, Resto, Seccion, Sitios};
use crate::cambio::{Raiz, Valor};
use crate::programas::programa_de;
use crate::puertos::{Archivo, Sistema};
use std::collections::HashSet;
use std::path::{Path, PathBuf};

pub fn buscar(sitios: &Sitios, s: &Sistema) -> Vec<Resto> {
    let b = Busqueda(s);
    let mut restos = Vec::new();
    for (raiz, clave) in &sitios.desinstaladores {
        b.desinstaladores(*raiz, clave, &mut restos);
    }
    for (raiz, clave) in &sitios.rutas {
        for nombre in b.claves(*raiz, clave) {
            let clave = format!("{clave}\\{nombre}");
            let Some(ruta) = b.texto(*raiz, &clave, "").map(|t| b.limpia(&t)) else { continue };
            if b.falta(&ruta) {
                restos.push(Resto::nuevo(Seccion::Rutas, nombre, texto(&ruta), Objetivo::Clave { raiz: *raiz, clave }));
            }
        }
    }
    for (raiz, clave) in &sitios.compartidas {
        for (valor, _) in b.valores(*raiz, clave) {
            let ruta = b.limpia(&valor);
            if b.falta(&ruta) {
                let nombre = ruta.file_name().map_or_else(|| valor.clone(), |n| n.to_string_lossy().into_owned());
                let objetivo = Objetivo::Valor { raiz: *raiz, clave: clave.clone(), valor };
                restos.push(Resto::nuevo(Seccion::Compartidas, nombre, texto(&ruta), objetivo));
            }
        }
    }
    for (raiz, clave) in &sitios.sonidos {
        b.sonidos(*raiz, clave, &mut restos);
    }
    for (raiz, clave) in &sitios.ayuda {
        for (valor, dato) in b.valores(*raiz, clave) {
            // El nombre del valor es el archivo y su contenido, la carpeta.
            let Some(carpeta) = dato.como_texto() else { continue };
            let ruta = b.limpia(&carpeta).join(&valor);
            if !valor.is_empty() && b.falta(&ruta) {
                let objetivo = Objetivo::Valor { raiz: *raiz, clave: clave.clone(), valor: valor.clone() };
                restos.push(Resto::nuevo(Seccion::Ayuda, valor, texto(&ruta), objetivo));
            }
        }
    }
    if let Some((raiz, clave)) = &sitios.servicios {
        b.servicios(*raiz, clave, &mut restos);
    }
    for carpeta in &sitios.accesos {
        b.accesos(carpeta, 0, &mut restos);
    }
    restos
}

fn texto(ruta: &Path) -> String {
    ruta.display().to_string()
}

struct Busqueda<'a>(&'a Sistema);

impl Busqueda<'_> {
    fn claves(&self, raiz: Raiz, clave: &str) -> Vec<String> {
        self.0.registro.subclaves(raiz, clave).unwrap_or_default()
    }

    fn valores(&self, raiz: Raiz, clave: &str) -> Vec<(String, Valor)> {
        self.0.registro.valores(raiz, clave).unwrap_or_default()
    }

    fn valor(&self, raiz: Raiz, clave: &str, valor: &str) -> Option<Valor> {
        self.0.registro.leer(raiz, clave, valor).ok()?
    }

    fn texto(&self, raiz: Raiz, clave: &str, valor: &str) -> Option<String> {
        self.valor(raiz, clave, valor)?.como_texto()
    }

    fn numero(&self, raiz: Raiz, clave: &str, valor: &str) -> Option<u32> {
        self.valor(raiz, clave, valor)?.como_numero()
    }

    fn estado(&self, ruta: &Path) -> Archivo {
        self.0.archivos.estado(ruta)
    }

    /// Verdadero solo si se puede afirmar que falta.
    fn falta(&self, ruta: &Path) -> bool {
        // Sin extensión, lo más probable es que la orden se haya cortado por un espacio.
        if ruta.extension().is_none() || self.estado(ruta) != Archivo::Falta {
            return false;
        }
        // Un programa de 32 bits que dice System32 se refiere en realidad a SysWOW64.
        let texto = ruta.to_string_lossy().to_lowercase();
        !texto.contains(r"\system32\")
            || self.estado(Path::new(&texto.replace(r"\system32\", r"\syswow64\"))) == Archivo::Falta
    }

    fn limpia(&self, texto: &str) -> PathBuf {
        PathBuf::from(self.0.programas.expandir(texto.trim().trim_matches('"')))
    }

    /// Exige que falte todo lo que la entrada menciona: desinstalador, carpeta e icono.
    fn desinstaladores(&self, raiz: Raiz, clave: &str, restos: &mut Vec<Resto>) {
        for id in self.claves(raiz, clave) {
            let clave = format!("{clave}\\{id}");
            let leer = |n: &str| self.texto(raiz, &clave, n).filter(|t| !t.trim().is_empty());
            let marca = |n: &str| self.numero(raiz, &clave, n).is_some_and(|v| v != 0);
            // Los de Windows Installer guardan sus datos en otro sitio, y los del sistema no se ven.
            if marca("WindowsInstaller") || marca("SystemComponent") {
                continue;
            }
            let (Some(nombre), Some(orden)) = (leer("DisplayName"), leer("UninstallString")) else { continue };
            let Some(programa) = programa_de(&orden, &*self.0.programas).filter(|p| self.falta(p)) else { continue };
            let carpeta_falta =
                leer("InstallLocation").is_none_or(|t| self.estado(&self.limpia(&t)) == Archivo::Falta);
            let icono_falta = leer("DisplayIcon").is_none_or(|t| {
                // El icono puede llevar un número: «programa.exe,0».
                let t =
                    t.rsplit_once(',').filter(|(_, n)| n.trim().parse::<i32>().is_ok()).map_or(t.as_str(), |(r, _)| r);
                self.estado(&self.limpia(t)) == Archivo::Falta
            });
            if carpeta_falta && icono_falta {
                let objetivo = Objetivo::Clave { raiz, clave };
                restos.push(Resto::nuevo(Seccion::Desinstaladores, nombre, texto(&programa), objetivo));
            }
        }
    }

    /// Solo servicios de programas, parados por fuerza porque su archivo falta. Quedan fuera los
    /// controladores, los de Windows, los que alguien necesita y los que usan una cuenta con contraseña,
    /// que no se podría recuperar.
    fn servicios(&self, raiz: Raiz, clave: &str, restos: &mut Vec<Resto>) {
        const PROPIO_O_COMPARTIDO: [u32; 2] = [0x10, 0x20];
        const INTERACTIVO: u32 = 0x100;
        const CUENTAS: [&str; 5] = [
            "localsystem",
            r"nt authority\system",
            r"nt authority\localservice",
            r"nt authority\networkservice",
            r".\localsystem",
        ];
        let nombres = self.claves(raiz, clave);
        let necesarios: HashSet<String> = nombres
            .iter()
            .filter_map(|n| self.valor(raiz, &format!("{clave}\\{n}"), "DependOnService"))
            .flat_map(|v| v.como_lista())
            .map(|d| d.to_lowercase())
            .collect();
        let windows = self.0.programas.expandir("%windir%").to_lowercase() + "\\";
        for n in nombres {
            let clave = format!("{clave}\\{n}");
            let tipo = self.numero(raiz, &clave, "Type").unwrap_or_default() & !INTERACTIVO;
            if !PROPIO_O_COMPARTIDO.contains(&tipo) || necesarios.contains(&n.to_lowercase()) {
                continue;
            }
            let cuenta = self.texto(raiz, &clave, "ObjectName").unwrap_or_default().to_lowercase();
            if !CUENTAS.contains(&cuenta.as_str()) {
                continue;
            }
            let orden = self.texto(raiz, &clave, "ImagePath");
            let Some(programa) = orden.and_then(|t| programa_de(&t, &*self.0.programas)).filter(|p| self.falta(p))
            else {
                continue;
            };
            if programa.to_string_lossy().to_lowercase().starts_with(&windows) {
                continue;
            }
            // Un nombre que empieza por @ es una referencia a un archivo, que aquí tampoco estará.
            let visible = self.texto(raiz, &clave, "DisplayName").filter(|t| !t.is_empty() && !t.starts_with('@'));
            let nombre = visible.unwrap_or_else(|| n.clone());
            restos.push(Resto::nuevo(Seccion::Servicios, nombre, texto(&programa), Objetivo::Servicio(n)));
        }
    }

    fn sonidos(&self, raiz: Raiz, clave: &str, restos: &mut Vec<Resto>) {
        for app in self.claves(raiz, clave) {
            for suceso in self.claves(raiz, &format!("{clave}\\{app}")) {
                let clave = format!("{clave}\\{app}\\{suceso}\\.Current");
                let Some(sonido) = self.texto(raiz, &clave, "") else { continue };
                let ruta = self.limpia(&sonido);
                if !sonido.trim().is_empty() && self.falta(&ruta) {
                    let objetivo = Objetivo::Valor { raiz, clave, valor: String::new() };
                    restos.push(Resto::nuevo(Seccion::Sonidos, suceso, texto(&ruta), objetivo));
                }
            }
        }
    }

    fn accesos(&self, carpeta: &Path, nivel: u8, restos: &mut Vec<Resto>) {
        const NIVELES: u8 = 6;
        for f in self.0.archivos.hijos(carpeta) {
            if f.es_enlace {
                continue;
            }
            if f.es_carpeta {
                if nivel < NIVELES {
                    self.accesos(&f.ruta, nivel + 1, restos);
                }
                continue;
            }
            if !f.ruta.extension().is_some_and(|e| e.eq_ignore_ascii_case("lnk")) {
                continue;
            }
            // Un acceso sin ruta apunta a otra cosa: una aplicación de la Store, un panel de Windows…
            let Some(destino) = self.0.programas.destino_de_acceso(&f.ruta) else { continue };
            if self.estado(&destino) == Archivo::Falta {
                let nombre = f.ruta.file_stem().unwrap_or_default().to_string_lossy().into_owned();
                restos.push(Resto::nuevo(Seccion::Accesos, nombre, texto(&destino), Objetivo::Acceso(f.ruta)));
            }
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::memoria::Memoria;

    #[test]
    fn ante_la_duda_no_falta() {
        let m = Memoria::default();
        let s = m.sistema();
        s.archivos.devolver_acceso(Path::new(r"c:\windows\syswow64\cmd.exe"), b"").unwrap();
        let falta = |r: &str| Busqueda(&s).falta(Path::new(r));
        assert!(falta(r"C:\No\x.exe") && falta(r"C:\Windows\System32\otro.exe"));
        assert!(!falta(r"C:\No\x"), "sin extensión puede estar cortada");
        assert!(!falta("x.exe"), "sin carpeta no se sabe dónde está");
        assert!(!falta(r"C:\Windows\System32\cmd.exe"), "un programa de 32 bits se refiere a SysWOW64");
        assert!(!falta(&programa_de(r"C:\Algo raro\quitar.bat", &*s.programas).unwrap().to_string_lossy()));
    }
}
