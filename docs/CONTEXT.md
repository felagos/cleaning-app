# Contexto

Punto de partida para quien retome el proyecto, sea una persona o un asistente. Describe cómo está hoy; las decisiones y sus motivos están en [MEMORY.md](MEMORY.md).

## Qué es

«Limpiador de Windows» / «Windows Cleaner»: aplicación de escritorio nativa para Windows 11 que desactiva servicios, telemetría y funciones de IA, gestiona los programas de inicio y limpia archivos, rastros y registro. Hecha en Rust con WinUI 3 (`windows-reactor`), sin web ni red. Versión 0.2.0, licencia GPL-3.0.

## Dónde está cada cosa

| Documento | Contenido |
|---|---|
| [PRODUCT.md](PRODUCT.md) | Usuarios, alcance, compromisos y principios |
| [ARCHITECTURE.md](ARCHITECTURE.md) | Estructura del código, cómo añadir funciones y qué no se puede cambiar |
| [MEMORY.md](MEMORY.md) | Decisiones tomadas, motivos y alternativas descartadas |
| [LICENSE](../LICENSE), [THIRD-PARTY.txt](../THIRD-PARTY.txt) | Licencia y avisos de las bibliotecas |

## Comandos

| Comando | Resultado |
|---|---|
| `make` o `make exe` | `target/release/limpiador-windows.exe` |
| `make installer` | Instalador en `target/installer/`. Necesita Inno Setup |
| `make install` | Crea el instalador e instala la aplicación. Pide permiso de administrador |
| `cargo test --workspace` | Pruebas. No necesitan permisos ni tocan nada ajeno |
| `python assets/generate_icon.py` | Icono e imágenes del instalador, si cambia el dibujo. Necesita Pillow |
| `python installer/third_party.py` | `THIRD-PARTY.txt`, si cambian las dependencias |

Cierra la aplicación antes de compilar: Windows bloquea el `.exe` mientras está abierto.

## Normas de trabajo

- Código, comentarios, pruebas y mensajes de commit, en inglés. `PRODUCT.md`, este archivo y `MEMORY.md`, en español.
- Los documentos `.md` van en `docs/`. Solo `CLAUDE.md` queda en la raíz, donde Claude Code lo busca.
- Ningún texto visible va escrito en el código: va en `crates/i18n/locales/es.json` y `en.json`.
- Commits en local. Se sube a GitHub solo cuando se pide.
- Las pruebas usan datos propios. No se cierran las aplicaciones reales del usuario, no se borra su historial ni se deshacen los cambios que aplicó.
- Lo que pide permiso de administrador o cambia el sistema se consulta antes.
- La versión se cambia en los cuatro `Cargo.toml`. El `.exe`, el instalador y «Acerca de» la toman de ahí.

## Trampas conocidas

- WinUI avisa de que el menú se ha cerrado antes de mostrar la ventana. `Environment::settled` ignora ese aviso; sin él, el menú arranca plegado.
- Un cuadro de WinUI da el foco al primer control del contenido. En las preguntas sobre aplicaciones abiertas, los botones se activan un instante después para que Intro no cierre nada por error.
- WinUI no agranda los títulos de sus cuadros, los avisos ni algunas flechas: la aplicación dibuja los suyos.
- `windows-reactor` es una versión preliminar y está fijada: actualizarla puede cambiar la interfaz.
- Las pruebas que cierran aplicaciones van con `--test-threads=1`: comparten el mismo programa falso.
- El Explorador guarda los iconos en caché: puede mostrar uno antiguo aunque el archivo lleve el nuevo.

## Pendiente

**Por decidir**

- Ver todo lo que arranca con Windows (servicios automáticos y tareas programadas), con opción de activar y desactivar. Falta elegir: ampliar «Inicio» o crear otra página; qué hacer con lo que es de Windows; y si se pueden cambiar los servicios de otros programas, que hoy no se tocan. Se recomendó ampliar «Inicio», mostrar lo de Windows sin poder cambiarlo y permitir lo ajeno solo en el modo avanzado.
- Nombre definitivo, versiones de Windows compatibles y cómo se publican las actualizaciones sin usar la red.
- Hacer público el repositorio. Es privado, y la GPL obliga a ofrecer el código a quien reciba el programa.
- Revisar las condiciones de Windows App Runtime, que va dentro del instalador, antes de publicarlo.
- Firmar el `.exe` y el instalador.

**Sin comprobar en condiciones reales**

- Borrar el historial de Chrome, Edge y Brave reales, y cerrar esas aplicaciones, Discord o VS Code. Se probó con programas falsos y con un perfil de prueba de Firefox.
- «Volver a activar» con permiso de administrador, y con aplicaciones de Microsoft Store.
- `make install` completo. Se probó con un instalador simulado.
- El instalador en un equipo sin Windows App Runtime.
- Narrador y temas de contraste alto, revisados por una persona.
