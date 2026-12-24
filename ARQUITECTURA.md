# Arquitectura

```
src/                 la ventana y el único punto de conexión (equipo.rs)
  paginas/           una página por archivo
crates/windows/      adaptadores: cumplen los puertos con las API de Windows
crates/nucleo/       reglas, motor y puertos; no depende de Windows
```

Las dependencias van siempre hacia `nucleo`. Como es un crate sin dependencias, el compilador rechaza cualquier llamada a Windows desde dentro.

## Añadir una función

1. **Núcleo:** una carpeta en `crates/nucleo/src/` con un tipo que implemente `AreaReversible`: qué identificadores son suyos y qué pasos propone. La copia, la restauración y el historial los pone el motor.
2. **Conexión:** una línea en `AREAS`, en `src/equipo.rs`.
3. **Página:** un archivo en `src/paginas/` que implemente `Pagina` y una línea en `todas()`. El menú sale de ahí.
4. **Solo si usa una parte nueva de Windows:** un puerto en `puertos.rs` y su adaptador en `crates/windows/`.

Lo que borra sin vuelta atrás no es un área reversible: va por `limpieza`.

## Lo que no se puede cambiar a la ligera

- El texto de `Copia`, los identificadores y la ruta del historial. Están guardados en los equipos de los usuarios y hacen falta para deshacer. Hay pruebas que los fijan.
- El proceso con permisos solo acepta identificadores que reconozca un área, y vuelve a buscar los elementos por su cuenta.

## Pruebas

`cargo test --workspace` no necesita permisos y solo toca claves, tareas y carpetas propias. `cargo run --example prueba_admin` comprueba los servicios de verdad y necesita una consola de administrador.
