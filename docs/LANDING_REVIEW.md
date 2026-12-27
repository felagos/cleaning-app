# Revisión de la landing

Hecha el 26/12/2026 sobre el commit `8c4b01c`, en `/es` y `/en`, a 1440, 800 y 390 px. Marca cada punto al resolverlo.

**Correcciones del 26/12/2026.** Quedan sin marcar las que dependen de publicar o de una decisión. Diferencias con lo propuesto:

- **5:** «Sin anuncios ni cuentas», porque «registro» también es el nombre de una función de la app.
- **8:** la captura estrecha estaba cortada en la propia imagen. Se rehízo recortando la ancha.
- **10:** se deja el ejemplo de los escáneres, que muestra bien qué se pierde.
- **Aviso de Windows:** la huella no se escribe en la página, porque cambia con cada versión. Se enlaza la página de la versión en GitHub, que la muestra.
- **Ayuda:** las incidencias de GitHub, para no publicar un correo.

**Veredicto:** la página se entiende, es rápida y accesible, y no se rompe en ningún ancho probado. Todavía no se puede publicar: la descarga no funciona y una respuesta sobre seguridad quedó desactualizada con el cambio a un solo modo. Lo más flojo es la confianza: qué hacer si Windows desconfía del instalador, quién está detrás y dónde pedir ayuda.

## Impiden publicar

- [x] La versión 0.3.0 no existe en GitHub. Ya están publicadas la 0.3.0 y la 0.3.1, que es la que descarga la página.
- [x] El repositorio era privado: fallaban la descarga, «Ver el código», «Código fuente» y «Licencia». Ya es público.
- [ ] El instalador no está firmado.
- [x] No hay dominio ni alojamiento. Ahora está en https://cleaning-app-tau-six.vercel.app.

## Errores

### Prioridad alta

- [x] **1. «¿Puedo estropear algo?» ya no dice la verdad.** `features/questions`, `safeAnswer`: «Al empezar solo ves elementos de riesgo bajo». Ahora también se ven los de riesgo medio, incluso en la captura del paso 1.
  - ES: «Lo esencial de Windows no aparece en la app. Cada elemento indica qué pierdes y, si su riesgo es medio, lo verás en la lista. Lo que cambies en Windows se puede deshacer; los archivos y rastros que borres, no.»
  - EN: “The app does not list what Windows needs to work. Each item tells you what you lose, and medium-risk ones are marked in the list. What you change in Windows can be undone; files and traces you delete cannot.”
- [x] **2. «Windows 11 de 64 bits» incluye equipos donde no se instala.** `shared/download`, `needs` y `free`, y las imágenes `share-*.png`. El instalador solo admite x64 (`ArchitecturesAllowed=x64os`), así que quedan fuera los equipos ARM, como los Snapdragon.
  - ES: «Para Windows 11 con procesador Intel o AMD. En español e inglés.» y «Gratis, para Windows 11 con Intel o AMD.»
  - EN: “For Windows 11 on Intel or AMD processors. In English and Spanish.” y “Free, for Windows 11 on Intel or AMD.”

### Prioridad media

- [x] **3. La portada promete limpieza y no la explica.** `features/hero`. No menciona los archivos, no explica «telemetría», y «vuelve atrás cuando quieras» no vale para lo borrado. La descripción de `app/[lang]/*.json` usa la misma frase.
  - ES: «Borra archivos que sobran, limita los datos que Windows 11 envía a Microsoft (telemetría) y apaga Recall y otras funciones de IA. Antes de cada cambio ves qué pierdes, y lo que cambies en Windows se puede deshacer.»
  - EN: “Delete files you don’t need, limit the data Windows 11 sends to Microsoft (telemetry), and turn off Recall and other AI features. You see what you lose before each change, and what you change in Windows can be undone.”
- [x] **4. El título de los pasos contradice su orden.** `features/steps`: «Primero lo lees, luego decides», pero el paso 1 es «Elige».
  - ES: «Entiéndelo antes de cambiarlo» · EN: “Understand it before you change it”
- [x] **5. Lo que más tranquiliza está en la sección para expertos.** `features/advanced`. Repetirlo bajo el botón de la portada. Antes, confirmar lo de los anuncios y el registro: ningún documento lo promete.
  - ES: «Sin anuncios ni registro. No envía ningún dato. Código abierto.»
  - EN: “No ads, no sign-up. It sends no data. Open source.”
- [x] **6. «Descargar», en la cabecera, no descarga.** `features/header/header.tsx` lleva a `#download`, al final de la página. En PC debería enlazar al instalador. Tampoco hay ningún botón de descarga entre la portada y el cierre: añadir uno después de «¿Te arrepientes? Deshazlo».
- [x] **7. La respuesta sobre el permiso de administrador omite la instalación.** `features/questions`, `permissionAnswer`. El instalador también lo exige (`PrivilegesRequired=admin`).
  - ES: «Windows lo exige para instalar la app y para cambiar servicios y ajustes del sistema. Para mirar no hace falta: una vez instalada, solo lo pide cuando aplicas un cambio que lo necesita.»
  - EN: “Windows requires it to install the app and to change services and system settings. Looking does not need it: once installed, the app only asks when you apply a change that does.”

### Prioridad baja

- [x] **8. En el móvil, la captura técnica se corta** en «Tipo de inicio», antes de las dependencias y la ruta que promete el texto. `features/advanced/advanced.module.css`, `max-height: 27rem`.
- [x] **9. El historial no se borra «uno a uno».** `features/functions`, `files`. En la app se elige por perfil del navegador.
  - ES: «Borra temporales y cachés, por grupos o uno a uno, y el historial de tus navegadores.»
  - EN: “Delete temporary files and caches, in groups or one by one, and your browsers’ history.”
- [ ] **10. El ejemplo de los escáneres puede asustar** a quien tiene una impresora multifunción. Alternativa: «Modo de demostración en tiendas». Discutible: el ejemplo actual muestra bien qué se pierde.

## Lo que falta

### Prioridad alta

- [x] **Qué hacer si Windows avisa al abrir el instalador.** Lo mejor es firmarlo, aunque una firma nueva puede no quitar el aviso desde el primer día. Si se publica sin firma, añadir una pregunta y la huella SHA-256.
  - ES: «¿Por qué Windows me avisa al abrir el instalador?» «Porque el instalador todavía no está firmado y Windows no reconoce a su autor. Descárgalo solo desde esta página. Si prefieres no continuar, puedes revisar antes el código.»
  - EN: “Why does Windows warn me when I open the installer?” “Because the installer is not signed yet and Windows does not recognize its author. Download it only from this page. If you would rather not continue, you can review the code first.”

### Prioridad media

- [x] **La limpieza del registro.** «Todo lo que puedes revisar en Windows 11» no la nombra. Con cinco funciones hay que rehacer la rejilla, o juntarla con archivos y rastros.
  - ES: «Registro: quita entradas que apuntan a archivos que ya no existen, con copia para deshacerlo. Pone orden, pero no acelera el equipo.»
  - EN: “Registry: remove entries that point to files that no longer exist, with a copy to undo it. It tidies up, but does not make your PC faster.”
- [x] **Quién está detrás y dónde pedir ayuda.** El autor solo aparece en el copyright. Añadir «Ayuda y errores» / “Help and bug reports” en el pie. Por decidir: un correo o las incidencias de GitHub.
- [x] **Cómo se actualiza la app.** Por decidir el método. La app no usa la red y no puede avisar.
  - ES: «¿Cómo se actualiza la app?» «La app no se conecta a internet, así que no avisa de versiones nuevas. Vuelve a esta página para ver si hay una.»
  - EN: “How do I update the app?” “The app does not connect to the internet, so it cannot tell you about new versions. Come back to this page to check for one.”
- [x] **Una forma cómoda de pasar el enlace del móvil al PC.** Usar el menú de compartir del teléfono y dejar la copia como alternativa: «Enviar enlace a mi PC» / “Send link to my PC”.

### Prioridad baja

- [x] **El tamaño de la descarga:** 129 MB el instalador 0.3.0 local. Tomar el dato del archivo final.
- [x] **Lo que depende del dominio:** `og:image`, dirección canónica, `hreflang`, `robots.txt` y `sitemap.xml`. Ya estaba previsto.

## Lo que funciona bien

- El titular y el botón se ven sin bajar en los tres anchos.
- No promete velocidad y avisa de lo que no se puede recuperar.
- «Deshacer» y la tabla «Qué pierdes» explican la app con sus propias palabras.
- Lighthouse móvil de `/es`, en local: 100 en las cuatro categorías (mediana de 3).
- Sin desbordes ni imágenes rotas, foco visible, contraste mínimo de 4,65:1 y página 404 clara en los dos idiomas.

## Por dónde empezar

1. Corregir las dos respuestas de las preguntas frecuentes (1 y 7).
2. Cambiar «64 bits» por «procesador Intel o AMD» (2).
3. Reescribir la entradilla y poner la línea de confianza bajo el botón (3 y 5).
4. Añadir el registro y arreglar el título de los pasos (4).
5. Resolver la confianza en la descarga: firma o explicación del aviso, contacto y botón de la cabecera (6).

## Segunda revisión, 26/12/2026

Sobre la página publicada. Las correcciones estaban bien, salvo el aviso de Windows, que quedó a medias. Lighthouse móvil: 100 en las cuatro categorías, en `/es` y `/en`. Hallazgos nuevos:

- [x] El correo personal se veía en los commits. Historial reescrito.
- [x] La 0.3.0 se podía descargar con un fallo conocido. Instalador retirado, con aviso en su nota.
- [x] La respuesta sobre el aviso de Windows no decía cómo seguir ni cómo comparar la huella.
- [x] Pedir ayuda exige una cuenta de GitHub y no se avisaba.
- [x] No se decía cómo saber si hay una versión nueva.
- [x] El repositorio no tenía presentación: `docs/README.md` y descripción.
- [x] «Registro» no se explicaba.
- [x] Un iPad podía recibir «Descargar gratis».
- [ ] A 320 × 568 px el botón queda fuera de la primera pantalla. Con el título más pequeño sube de 730 a 677 px en español y de 588 a 580 en inglés. Para que quepa habría que acortar la entradilla.
- [ ] Confirmar en un Windows en español los botones del aviso: «Más información» y «Ejecutar de todas formas».

## Sin comprobar

- La descarga y la instalación reales, y el aviso exacto de Windows.
- El rechazo del instalador en un equipo ARM: se deduce de su configuración.
- Teléfonos reales, Safari y Firefox. El móvil se emuló con Edge.
- El mensaje «Enlace copiado»: el navegador de prueba bloqueó el portapapeles.
- Lectores de pantalla, contraste alto de Windows y texto al 200 %.
- Lighthouse en `/en` y la velocidad en un alojamiento real.
