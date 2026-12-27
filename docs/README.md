# Windows Cleaner / Limpiador de Windows

**[English](#english) · [Español](#español)**

## English

A native Windows 11 app to turn off services, telemetry and AI features, manage the programs that open at startup, uninstall programs and review what they leave behind, and clean up files, traces and broken registry entries. It shows what you lose before each change, and what it changes in Windows can be undone. Deleted files and traces cannot be recovered.

It works offline and does not collect or send any data.

- **Download:** [cleaning-app-tau-six.vercel.app](https://cleaning-app-tau-six.vercel.app/en) or the [latest version](https://github.com/felagos/cleaning-app/releases/latest). For Windows 11 on Intel or AMD processors. The installer is not signed yet, so Windows may warn you.
- **Help and bug reports:** [issues](https://github.com/felagos/cleaning-app/issues).
- **Build it:** with Rust and GNU Make, run `make` from the root. `make installer` also needs [Inno Setup](https://jrsoftware.org/isinfo.php), and `make landing`, [Bun](https://bun.sh).
- **License:** [GPL-3.0](../LICENSE). Not affiliated with Microsoft.

## Español

Aplicación nativa para Windows 11 que desactiva servicios, telemetría y funciones de IA, gestiona los programas que se abren al iniciar sesión, desinstala programas y revisa lo que dejan, y limpia archivos, rastros y entradas rotas del registro. Antes de cada cambio muestra qué pierdes, y lo que cambia en Windows se puede deshacer. Los archivos y rastros borrados no se pueden recuperar.

Funciona sin conexión y no recopila ni envía ningún dato.

- **Descarga:** [cleaning-app-tau-six.vercel.app](https://cleaning-app-tau-six.vercel.app/es) o la [última versión](https://github.com/felagos/cleaning-app/releases/latest). Para Windows 11 con procesador Intel o AMD. El instalador todavía no está firmado y Windows puede avisarte.
- **Ayuda y errores:** [incidencias](https://github.com/felagos/cleaning-app/issues).
- **Compilar:** con Rust y GNU Make, ejecuta `make` desde la raíz. `make installer` necesita además [Inno Setup](https://jrsoftware.org/isinfo.php), y `make landing`, [Bun](https://bun.sh).
- **Licencia:** [GPL-3.0](../LICENSE). Sin relación con Microsoft.

Documentos del proyecto: [contexto](CONTEXT.md), [producto](PRODUCT.md), [arquitectura](ARCHITECTURE.md), [decisiones](MEMORY.md) y [diseño de la landing](DESIGN.md).
