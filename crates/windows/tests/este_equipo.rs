//! Lecturas de este equipo, sin permisos y sin cambiar nada.

use limpiador_nucleo::area::AreaReversible as _;
use limpiador_nucleo::cambio::Copia;
use limpiador_nucleo::catalogo::Catalogo;
use limpiador_nucleo::inicio::Inicio;
use limpiador_nucleo::puertos::Almacen as _;
use limpiador_nucleo::registro::Registro;
use limpiador_windows_adaptadores::{Historial, sid_actual, sistema};
use std::collections::HashSet;

#[test]
fn lee_el_catalogo_sin_permisos_de_administrador() {
    let lecturas = Catalogo::DE_WINDOWS.leer(&sistema(&sid_actual().unwrap())).expect("lectura");
    assert!(lecturas.len() > 20, "solo {}", lecturas.len());
    assert!(lecturas.iter().all(|l| !l.tecnico.is_empty()));
}

#[test]
fn los_programas_de_inicio_no_se_confunden() {
    let sid = sid_actual().unwrap();
    let entradas = Inicio::DE_WINDOWS.listar(&sid, &sistema(&sid));
    let ids: HashSet<_> = entradas.iter().map(|e| &e.id).collect();
    assert_eq!(ids.len(), entradas.len());
    assert!(entradas.iter().all(|e| Inicio::DE_WINDOWS.reconoce(&e.id)));
}

#[test]
fn los_restos_dicen_que_falta() {
    let sid = sid_actual().unwrap();
    let restos = Registro::DE_WINDOWS.buscar(&sid, &sistema(&sid));
    assert!(restos.iter().all(|r| Registro::DE_WINDOWS.reconoce(&r.id) && !r.falta.is_empty()));
}

/// Si este equipo ya tiene cambios guardados, se deben poder deshacer. Aquí solo se leen.
#[test]
fn el_historial_de_este_equipo_se_entiende() {
    for e in Historial::del_equipo().leer().unwrap().into_iter().filter(|e| e.se_puede_deshacer()) {
        assert!(!e.copias.is_empty() && e.sid.starts_with("S-1-"), "{}", e.referencia());
        assert!(e.copias.iter().all(|c| Copia::de_texto(c).is_some_and(|l| l.a_texto() == *c)), "{}", e.referencia());
    }
}
