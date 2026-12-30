# Contexto

Punto de partida para quien retome el proyecto, sea una persona o un asistente. Describe cómo está hoy; las decisiones y sus motivos están en [MEMORY.md](MEMORY.md).

## Qué es

«Limpiador de Windows» / «Windows Cleaner»: aplicación de escritorio nativa para Windows 11 que desactiva servicios, telemetría y funciones de IA, gestiona los programas de inicio, desinstala programas y limpia archivos, rastros y registro. Hecha en Rust con WinUI 3 (`windows-reactor`), sin web ni red. Versión 0.4.2, licencia GPL-3.0.

## Dónde está cada cosa

La aplicación está en `app/` y su landing, en `landing/`, hecha con Next.js y Bun. En la raíz queda lo común: `docs/`, `Makefile` y `LICENSE`.

| Documento | Contenido |
|---|---|
| [README.md](README.md) | Presentación del repositorio en GitHub, en inglés y español |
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
- Commits en local. Se sube a GitHub solo cuando se pide. El repositorio es público: los commits llevan la dirección `noreply` de GitHub y no un correo personal.
- Las pruebas usan datos propios. No se cierran las aplicaciones reales del usuario, no se borra su historial ni se deshacen los cambios que aplicó.
- Lo que pide permiso de administrador o cambia el sistema se consulta antes.
- La versión se cambia en los cuatro `Cargo.toml` de `app/`. El `.exe`, el instalador y «Acerca de» la toman de ahí, y también la landing.

## Trampas conocidas

- WinUI avisa de que el menú se ha cerrado antes de mostrar la ventana. `Environment::settled` ignora ese aviso; sin él, el menú arranca plegado.
- Un cuadro de WinUI da el foco al primer control del contenido. En las preguntas sobre aplicaciones abiertas, los botones se activan un instante después para que Intro no cierre nada por error.
- El botón que abre el menú es de la aplicación, y desde él se anuncian los resultados a los lectores de pantalla: `windows-reactor` solo lo permite desde algunos controles, y ese está siempre. La primera entrada del menú le deja sitio con un margen, porque la cabecera del menú de WinUI desaparece al plegarlo.
- WinUI no agranda los títulos de sus cuadros, los avisos ni algunas flechas: la aplicación dibuja los suyos.
- Si se deja que la operación de archivos de Windows pida permiso por su cuenta (`FOFX_SHOWELEVATIONPROMPT`), muestra antes otro cuadro, que se quedó esperando en la prueba. Por eso las carpetas que lo necesitan las envía el proceso de administrador de la propia aplicación.
- El cierre de la ventana se intercepta en `app/src/native.rs` con una subclase de Win32: `windows-reactor` no avisa antes de cerrar.
- Probar la app mueve la ventana guardada del usuario. Para pruebas conviene una copia que guarde sus preferencias en otra clave.
- `windows-reactor` es una versión preliminar y está fijada: actualizarla puede cambiar la interfaz.
- Las pruebas que cierran aplicaciones van con `--test-threads=1`: comparten el mismo programa falso.
- El Explorador guarda los iconos en caché: puede mostrar uno antiguo aunque el archivo lleve el nuevo.

## Seguridad

El 25/12/2026 se auditó tres veces todo el código, solo leyéndolo. No quedan vulnerabilidades altas ni medias conocidas.

- **Corregido** (`ff8a5c7`): un programa sin permisos podía desviar la limpieza de errores de Windows y hacer que se borraran, como administrador, archivos de otra carpeta. Los `.exe` e instaladores generados antes de ese commit tienen el fallo: no hay que repartirlos.
- **Corregido** en la 0.3.1: al quitar un resto, la aplicación podía contactar como administrador con un servidor de red si la ruta empezaba por `//`. Ahora solo se miran rutas con letra de unidad. La 0.3.0 tiene el fallo: su instalador se retiró de GitHub y su nota lo advierte.
- **Reforzado** (`f4befd1`): borrado con la ventana abierta como administrador, y copias del historial con caracteres nulos.
- **Rutas personales:** el `.exe` que se publica se compila con `make`. Con `cargo build` llevaría dentro la carpeta de usuario de quien lo compila.
- **Condición del diseño:** la aplicación debe estar en Archivos de programa. Un `.exe` suelto en una carpeta donde cualquiera puede escribir carga las bibliotecas que encuentre a su lado.

## Pendiente

**Por corregir, de la auditoría**

- Los nombres con caracteres nulos dentro de una clave copiada no se rechazan, y la copia no sería exacta. Solo afecta al registro del usuario.
- La copia temporal de `places.sqlite` (`browser_history.rs`) debería crearse solo si no existe. Importa si la ventana se abre como administrador.
- La Papelera en unidades creadas con `subst` podría omitir elementos desde `ff8a5c7`.

**Desinstalar programas**

- El 26/12/2026, un proceso de la aplicación instalada siguió vivo sin ventana y sin gastar procesador, e impidió reinstalarla. Ese día se había desinstalado un programa y quitado un resto del registro. No se reproduce al cerrar durante la carga, con la pregunta abierta, durante una desinstalación, con los restos en pantalla tras enviar una carpeta a la Papelera ni tras quitar una clave con permiso de administrador. Falta probarlo mientras se quitan restos y después de un uso largo. Si se repite, conviene examinar el proceso antes de cerrarlo.
- Buscar restos de programas que se desinstalaron antes, sin esta aplicación. Se dejó para después porque es lo que más puede equivocarse: una carpeta que no corresponde a nada instalado puede ser de un programa portátil.
- `cargo run --example programs [nombre]` enseña lo que se ofrecería para cada programa, sin cambiar nada. Sirve para buscar falsos positivos al cambiar las reglas.

**Por decidir**

- Ver todo lo que arranca con Windows (servicios automáticos y tareas programadas), con opción de activar y desactivar. Falta elegir: ampliar «Inicio» o crear otra página; qué hacer con lo que es de Windows; y si se pueden cambiar los servicios de otros programas, que hoy no se tocan. Se recomendó ampliar «Inicio», mostrar lo de Windows sin poder cambiarlo y avisar del riesgo en lo ajeno.
- Nombre definitivo, versiones de Windows compatibles y cómo se publican las actualizaciones sin usar la red.
- Comprar el certificado para firmar; se recomendó Certum Open Source en la nube. `make installer` ya firma la aplicación, el desinstalador y el instalador si `SIGN_THUMBPRINT` tiene la huella del certificado. Necesita `signtool`, del SDK de Windows, y tener abierta la sesión de SimplySign Desktop. Sin esa variable, el instalador sale sin firma.

**Landing (`landing/`)**

- El botón descarga `windows-cleaner-<versión>-x64-setup.exe` de la versión `v<versión>` en GitHub. Funciona desde que el repositorio es público. La 0.4.2 está publicada, sin firma. El instalador de la 0.3.1 se retiró porque llevaba dentro Windows App Runtime (ver `MEMORY.md`), y su nota lo explica. Al subir otra versión, el botón falla hasta que se publica su borrador.
- Está en Vercel: https://cleaning-app-tau-six.vercel.app. Con otro dominio, se cambia `landing/core/site.ts`, de donde salen la dirección canónica, `hreflang`, `robots.txt`, `sitemap.xml` y la imagen para compartir. Vercel ya envía HSTS y no guarda copias de las páginas; si algún día las guardara, habría que separar las de móvil y escritorio, porque el botón cambia. Las demás cabeceras de seguridad están en `landing/next.config.ts`.
- Las capturas de desinstalar usan un programa inventado, «Example Editor», sin rutas que lleven el nombre del usuario: una carpeta en Archivos de programa, otra en ProgramData y dos claves. Al repetirlas hay que crearlo y borrarlo, y pide permiso de administrador.
- Al repetir la captura de la portada, cambiar también `share-es.png` y `share-en.png`, que la llevan dentro.
- Las capturas son de la 0.4.2: faltan las de los cambios del 30/12/2026 («Desinstalador», «Programas de inicio», barra de selección, buscador en cada página, Historial al pie, grupos de Archivos y Resumen nuevo). Hay que hacerlas al publicar la próxima versión, no antes: la landing descarga la 0.4.2.
- Repetir las capturas si cambia la interfaz, también las reducidas: sus anchos están en `landing/shared/capture/capture.tsx` y van en el nombre del archivo. `bun test` falla si falta o sobra alguna, pero no si está anticuada. Las `-n` son los detalles del móvil: ventana de 656 a 696 px de ancho, tema claro y texto al 200 %, con una copia de la app que guarda sus preferencias en otra clave; después se recortan, y el acento se pasa a azul.
- Al actualizar Next.js, comprobar que Lighthouse no vuelve a avisar de «Legacy JavaScript»: `landing/polyfills.js` sustituye un archivo interno suyo.
- Al firmar el instalador, cambiar la pregunta sobre el aviso de Windows (`features/questions`), que dice que no está firmado. Si cambia mucho de tamaño, también los 3 MB de `shared/download`.
- A 320 × 568 px el botón queda fuera de la primera pantalla. Para que quepa habría que acortar la entradilla.
- Confirmar en un Windows en español los botones del aviso: «Más información» y «Ejecutar de todas formas».
- Discutible: el ejemplo de los escáneres puede asustar a quien tiene una impresora multifunción. Alternativa: «Modo de demostración en tiendas».
- Sin comprobar: teléfonos reales, Safari, Firefox, lectores de pantalla, contraste alto y texto al 200 %.

**Sin comprobar en condiciones reales**

- Deshacer o activar varios a la vez con el permiso de administrador, y el aviso «Reactivado» con un caso real. La lógica tiene pruebas.
- El aviso al cerrar, durante un borrado real. Se probó con un trabajo simulado.
- La limpieza como administrador con las protecciones nuevas, y el borrado en memorias USB, que usa otro método.
- Borrar el historial de Chrome, Edge y Brave reales, y cerrar esas aplicaciones, Discord o VS Code. Se probó con programas falsos y con un perfil de prueba de Firefox.
- Desinstalar un programa real. Con uno falso se probó todo en la ventana, también una carpeta de Archivos de programa, una clave de todo el equipo y deshacerla.
- Desde una cuenta sin permisos, con la contraseña de otro administrador: las carpetas que lo necesiten podrían ir a la Papelera de ese administrador.
- «Volver a activar» con permiso de administrador, y con aplicaciones de Microsoft Store.
- El instalador en un equipo sin Windows App Runtime. La descarga se probó con una variante sin permisos de administrador que lo daba por ausente, sin llegar a instalarlo.
- Narrador y temas de contraste alto, revisados por una persona.
