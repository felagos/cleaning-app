# Contexto

Punto de partida para quien retome el proyecto, sea una persona o un asistente. Describe cómo está hoy; las decisiones y sus motivos están en [MEMORY.md](MEMORY.md).

## Qué es

«Limpiador de Windows» / «Windows Cleaner»: aplicación de escritorio nativa para Windows 11 que desactiva servicios, telemetría y funciones de IA, gestiona los programas de inicio y limpia archivos, rastros y registro. Hecha en Rust con WinUI 3 (`windows-reactor`), sin web ni red. Versión 0.3.1, licencia GPL-3.0.

## Dónde está cada cosa

La aplicación está en `app/` y su landing, en `landing/`, hecha con Next.js y Bun. En la raíz queda lo común: `docs/`, `Makefile` y `LICENSE`.

| Documento | Contenido |
|---|---|
| [PRODUCT.md](PRODUCT.md) | Usuarios, alcance, compromisos y principios |
| [ARCHITECTURE.md](ARCHITECTURE.md) | Estructura del código, cómo añadir funciones y qué no se puede cambiar |
| [MEMORY.md](MEMORY.md) | Decisiones tomadas, motivos y alternativas descartadas |
| [DESIGN.md](DESIGN.md) | Sistema visual de la landing, no de la aplicación |
| [LICENSE](../LICENSE), [THIRD-PARTY.txt](../app/THIRD-PARTY.txt) | Licencia y avisos de las bibliotecas |

## Comandos

`make` se ejecuta desde la raíz; `cargo`, desde `app/`, y `bun`, desde `landing/`.

| Comando | Resultado |
|---|---|
| `make` o `make exe` | `app/target/release/limpiador-windows.exe` |
| `make installer` | Instalador en `app/target/installer/`. Necesita Inno Setup. Con `SIGN_THUMBPRINT`, lo firma |
| `make install` | Crea el instalador e instala la aplicación. Pide permiso de administrador |
| `make release` | Sube el instalador a GitHub como borrador, junto con los commits pendientes de `master`. Si la versión ya está publicada y la aplicación ha cambiado, antes sube el último número. Necesita `gh` |
| `make landing-dev` | Landing en `localhost:3000`, que se actualiza al editarla. Necesita Bun |
| `make landing` | Compila la landing |
| `make landing-start` | La compila y la sirve en `localhost:3001`, o en otro puerto con `PORT=8080`. Es la versión que hay que medir con Lighthouse |
| `bun test` y `bun run typecheck` | Pruebas y tipos de la landing |
| `cargo test --workspace` | Pruebas. No necesitan permisos ni tocan nada ajeno |
| `python app/assets/generate_icon.py` | Icono e imágenes del instalador, si cambia el dibujo. Necesita Pillow |
| `python app/installer/third_party.py` | `app/THIRD-PARTY.txt`, si cambian las dependencias |

Cierra la aplicación antes de compilar: Windows bloquea el `.exe` mientras está abierto.

## Normas de trabajo

- Código, comentarios, pruebas y mensajes de commit, en inglés. `PRODUCT.md`, este archivo y `MEMORY.md`, en español.
- Los documentos `.md` van en `docs/`. Solo `CLAUDE.md` queda en la raíz, donde Claude Code lo busca.
- Ningún texto visible va escrito en el código: va en `app/crates/i18n/locales/es.json` y `en.json`. Los de la landing, en el `es.json` y el `en.json` de cada sección; `bun test` falla si falta o sobra alguno.
- Commits en local. Se sube a GitHub solo cuando se pide.
- Las pruebas usan datos propios. No se cierran las aplicaciones reales del usuario, no se borra su historial ni se deshacen los cambios que aplicó.
- Lo que pide permiso de administrador o cambia el sistema se consulta antes.
- La versión se cambia en los cuatro `Cargo.toml` de `app/`. El `.exe`, el instalador y «Acerca de» la toman de ahí, y también la landing.

## Trampas conocidas

- WinUI avisa de que el menú se ha cerrado antes de mostrar la ventana. `Environment::settled` ignora ese aviso; sin él, el menú arranca plegado.
- Un cuadro de WinUI da el foco al primer control del contenido. En las preguntas sobre aplicaciones abiertas, los botones se activan un instante después para que Intro no cierre nada por error.
- WinUI no agranda los títulos de sus cuadros, los avisos ni algunas flechas: la aplicación dibuja los suyos.
- `windows-reactor` es una versión preliminar y está fijada: actualizarla puede cambiar la interfaz.
- Las pruebas que cierran aplicaciones van con `--test-threads=1`: comparten el mismo programa falso.
- El Explorador guarda los iconos en caché: puede mostrar uno antiguo aunque el archivo lleve el nuevo.

## Seguridad

El 25/12/2026 se auditó tres veces todo el código, solo leyéndolo. No quedan vulnerabilidades altas ni medias conocidas.

- **Corregido** (`bf09417`): un programa sin permisos podía desviar la limpieza de errores de Windows y hacer que se borraran, como administrador, archivos de otra carpeta. Los `.exe` e instaladores generados antes de ese commit tienen el fallo: no hay que repartirlos.
- **Corregido** en la 0.3.1: al quitar un resto, la aplicación podía contactar como administrador con un servidor de red si la ruta empezaba por `//`. Ahora solo se miran rutas con letra de unidad. La 0.3.0 tiene el fallo.
- **Reforzado** (`5211f25`): borrado con la ventana abierta como administrador, y copias del historial con caracteres nulos.
- **Rutas personales:** el `.exe` que se publica se compila con `make`. Con `cargo build` llevaría dentro la carpeta de usuario de quien lo compila.
- **Condición del diseño:** la aplicación debe estar en Archivos de programa. Un `.exe` suelto en una carpeta donde cualquiera puede escribir carga las bibliotecas que encuentre a su lado.

## Pendiente

**Por corregir, de la auditoría**

- Los nombres con caracteres nulos dentro de una clave copiada no se rechazan, y la copia no sería exacta. Solo afecta al registro del usuario.
- La copia temporal de `places.sqlite` (`browser_history.rs`) debería crearse solo si no existe. Importa si la ventana se abre como administrador.
- La Papelera en unidades creadas con `subst` podría omitir elementos desde `bf09417`.

**Por decidir**

- Ver todo lo que arranca con Windows (servicios automáticos y tareas programadas), con opción de activar y desactivar. Falta elegir: ampliar «Inicio» o crear otra página; qué hacer con lo que es de Windows; y si se pueden cambiar los servicios de otros programas, que hoy no se tocan. Se recomendó ampliar «Inicio», mostrar lo de Windows sin poder cambiarlo y avisar del riesgo en lo ajeno.
- Nombre definitivo, versiones de Windows compatibles y cómo se publican las actualizaciones sin usar la red.
- Hacer público el repositorio. Es privado, y la GPL obliga a ofrecer el código a quien reciba el programa.
- Revisar las condiciones de Windows App Runtime, que va dentro del instalador, antes de publicarlo.
- Comprar el certificado para firmar; se recomendó Certum Open Source en la nube. `make installer` ya firma la aplicación, el desinstalador y el instalador si `SIGN_THUMBPRINT` tiene la huella del certificado. Necesita `signtool`, del SDK de Windows, y tener abierta la sesión de SimplySign Desktop. Sin esa variable, el instalador sale sin firma.

**Antes de publicar la landing (`landing/`)**

- El botón descarga `windows-cleaner-<versión>-x64-setup.exe` de la versión `v<versión>` en GitHub. La 0.3.1 ya está publicada, sin firma. No funciona hasta que el repositorio sea público. Tampoco «Ayuda y errores» ni la huella del instalador.
- Elegir dónde se aloja. Necesita un servidor con Bun o Node encendido: no sirve un alojamiento de solo archivos, como GitHub Pages. Para compilarla hace falta el repositorio completo. Y, con el dominio, añadir la dirección canónica, `hreflang`, `robots.txt`, `sitemap.xml` y la imagen para compartir, ya preparada en `landing/public/img/share-{es,en}.png`.
- Si el alojamiento guarda copias de las páginas, separar las de móvil y escritorio: el botón cambia. Next.js no deja añadir `User-Agent` a `Vary`.
- Activar HSTS en el alojamiento, cuando haya HTTPS. Las demás cabeceras de seguridad están en `landing/next.config.ts`.
- Repetir las capturas si cambia la interfaz.
- Al firmar el instalador, cambiar la pregunta sobre el aviso de Windows (`features/questions`), que dice que no está firmado. Si cambia mucho de tamaño, también los 130 MB de `shared/download`.
- Lo que queda de la revisión está en [LANDING_REVIEW.md](LANDING_REVIEW.md).

**Sin comprobar en condiciones reales**

- La limpieza como administrador con las protecciones nuevas, y el borrado en memorias USB, que usa otro método.
- Borrar el historial de Chrome, Edge y Brave reales, y cerrar esas aplicaciones, Discord o VS Code. Se probó con programas falsos y con un perfil de prueba de Firefox.
- «Volver a activar» con permiso de administrador, y con aplicaciones de Microsoft Store.
- El instalador en un equipo sin Windows App Runtime.
- Narrador y temas de contraste alto, revisados por una persona.
