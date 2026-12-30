# Product

<!-- impeccable:product-schema 1 -->

## Platform

web

## Stack

App de escritorio nativa para Windows, escrita en Rust, con interfaz WinUI 3 mediante `windows-rs`. Sin interfaz web ni webview.

El valor `web` de Platform es solo el más cercano que admite el esquema (`web`, `ios`, `android`, `adaptive`): no autoriza HTML/CSS ni convenciones de navegador. Prevalecen las convenciones de Windows y WinUI 3.

Validado en una prueba técnica (2026-12-24, ya retirada; sigue en el historial de Git) con `windows-reactor` 0.101, la biblioteca de WinUI 3 del repositorio `microsoft/windows-rs`, y Rust GNU sin Build Tools. Es una versión preliminar y su API puede cambiar: fijar la versión. Requiere Windows App Runtime 2.6.4 o posterior, salvo que se distribuya junto a la app.

## Users

Dos públicos principales, ambos confirmados:

- **Usuarios avanzados:** gamers, desarrolladores y entusiastas que quieren controlar qué se ejecuta en su Windows.
- **Usuarios sin conocimientos técnicos:** personas que quieren un PC más limpio y necesitan explicaciones y opciones seguras.

## Product Purpose

Permite revisar y limpiar Windows desde un solo lugar: servicios innecesarios, telemetría, funciones de IA y archivos sobrantes. Tiene éxito si ambos públicos entienden qué van a cambiar, lo aplican y pueden volver atrás.

## Positioning

Limpieza de Windows que explica cada cambio, permite deshacer lo que toca de Windows, avisa antes de borrar archivos y funciona sin red ni telemetría propia. El código abierto permite comprobarlo.

## Operating Context

- Se ejecuta en local, en el PC que se va a limpiar.
- Leer el estado de muchos elementos no exige elevación; cambiar servicios y políticas del sistema requiere permisos de administrador.
- Las actualizaciones de Windows pueden volver a activar elementos desactivados o añadir otros nuevos.

## Capabilities and Constraints

Alcance confirmado:

- **Resumen (página inicial):** qué merece la pena revisar y dónde. Primero lo activo de riesgo bajo, lo que se desactivó y ha vuelto a activarse, los programas de inicio y los archivos recomendados; después, lo que falta por comprobar y lo que no corre prisa. «Analizar todo» solo mira.
- **Servicios de Windows:** ver, clasificar y desactivar los innecesarios, sin tocar los de terceros.
- **Telemetría:** desactivar servicios, tareas programadas y ajustes de recopilación de datos.
- **Funciones de IA:** bloquear Copilot, Recall, Click to Do y la IA de Paint, Edge y otras apps.
- **Limpieza de archivos:** borrar temporales, cachés, informes de error y Papelera, por categorías o archivo a archivo. Lo recomendado va separado de lo que hay que conocer antes, como la Papelera y las cachés de desarrollo.
- **Progreso del borrado:** en Archivos y Rastros, cuántos elementos se han borrado, cuánto se ha liberado y un botón para detenerlo. Lo que ya se ha borrado no vuelve.
- **Rastros de uso:** borrar las listas de lo abierto y buscado, y el historial de Chrome, Edge, Brave y Firefox, perfil a perfil. No se tocan contraseñas, cookies, sesiones, favoritos ni pestañas guardadas.
- **Aplicaciones abiertas:** antes de borrar la caché o el historial de un navegador, o la caché de Discord y VS Code, la app pregunta si cerrarlos, omitirlos o cancelar. Nunca fuerza el cierre sin que el usuario marque la casilla, y no los vuelve a abrir.
- **Desinstalar programas:** los de escritorio, de uno en uno y con su propio desinstalador. La lista se busca por nombre o empresa y se ordena. Después se revisa lo que dejan, separado en «Seguros» (se sabe que era suyo) y «Posibles» (solo coincide el nombre), con el motivo de cada uno y nada marcado. Las carpetas van a la Papelera; las entradas del registro se quitan con copia para deshacer. Desinstalar no se puede deshacer, y la app lo dice antes. No se ofrecen restos de Windows, de Microsoft ni de otro programa instalado. Las aplicaciones de Microsoft Store quedan fuera.
- **Programas de inicio:** desactivarlos, volver a activarlos o quitar su entrada, con copia para deshacer. Usa el mismo registro que el Administrador de tareas. Las aplicaciones de Microsoft Store no se pueden quitar.
- **Limpieza del registro:** servicios sin programa, desinstaladores, rutas de programas, accesos directos, archivos compartidos, sonidos y ayuda. Solo entradas cuyo destino no existe, y con copia para deshacer. Descartado a propósito el resto (controladores, servicios de Windows, firewall, extensiones, controles COM, fuentes): mucho riesgo y casi ningún beneficio. También la detección de software malicioso y una «integridad» sin criterio comprobable. La app debe decir que no libera espacio apreciable ni acelera el equipo.

Compromisos:

- **Los cambios en Windows se pueden deshacer:** se guarda el estado anterior y se restaura uno a uno o todos.
- **Los archivos y rastros borrados no se pueden recuperar,** y la app lo avisa antes. La excepción son las carpetas que deja un programa desinstalado, que van a la Papelera. Nada viene marcado de entrada y no hay limpieza en un clic.
- **Cada cambio se explica** en lenguaje claro: qué hace el elemento, qué se pierde y qué riesgo tiene.
- **Sin red ni telemetría:** la app funciona en local y no envía ningún dato.

Un solo modo: todos ven todo lo que se puede desactivar o limpiar. La lista dice qué hace cada elemento y, si su riesgo es medio, también eso. Al abrirlo se ve qué se pierde, el riesgo y los datos técnicos: nombre, dependencias, tipo de inicio y ruta. Los botones que seleccionan varios dejan fuera el riesgo medio.

Idiomas confirmados: español e inglés. Al abrirse usa el de Windows, o inglés si Windows está en otro. Los mensajes que escribe el propio Windows quedan en su idioma.

Accesibilidad confirmada, en la página Configuración: tamaño del texto de 100 a 200 % sin que nada se corte, tema claro u oscuro, y detalles siempre abiertos. Todo se maneja con el teclado y los resultados se anuncian a los lectores de pantalla.

Aplicación de cambios: el usuario selecciona, revisa el conjunto y lo aplica con un solo permiso de administrador. Los elementos esenciales de Windows no se muestran.

Distribución: gratis y de código abierto, con licencia GPL-3.0 (solo esa versión). Autoría: Felipe Lagos.

Decisiones abiertas:

- Nombre del producto. Provisionales: «Limpiador de Windows» y «Windows Cleaner».
- Cómo se publican las actualizaciones de la app, dado el compromiso de no usar la red.
- Versiones de Windows compatibles.
- Detección de hardware y programas instalados para adaptar las recomendaciones: se ofreció como compromiso distintivo y no se eligió. No prometerla.

## Brand Commitments

- Preferencia visual del usuario: la convención de la categoría, al nivel de calidad de la Configuración de Windows 11, con controles WinUI 3 estándar.

## Evidence on Hand

No existen todavía mediciones de rendimiento, testimonios, usuarios, capturas ni logotipo. No inventarlos.

## Product Principles

1. Explicar antes de cambiar: nadie aplica algo sin poder saber qué hace y qué pierde.
2. Ningún cambio en Windows sin vuelta atrás; ningún borrado sin aviso claro.
3. Ser sinceros sobre el efecto: no prometer mejoras de rendimiento que no se hayan medido.
4. La confianza se demuestra: funcionamiento local y código a la vista.
5. Servir a quien no sabe sin estorbar a quien sabe.
