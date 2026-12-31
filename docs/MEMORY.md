# Memoria de decisiones

Qué se decidió, por qué y qué se descartó. Al cambiar una decisión, no la borres: anota la nueva y marca la anterior como sustituida. El estado actual está en [CONTEXT.md](CONTEXT.md).

## Producto

| Fecha | Decisión | Motivo o alternativa descartada |
|---|---|---|
| 24/12/2026 | Solo se listan servicios propios de Windows | Los de otros programas los usa quien los instaló |
| 24/12/2026 | Dos públicos: usuarios avanzados y personas sin conocimientos técnicos | Cada elemento se explica con palabras corrientes, y debajo van sus datos técnicos |
| 24/12/2026 | Modo sencillo y modo avanzado | Sustituido el 25/12/2026: hay un solo modo |
| 24/12/2026 | Seleccionar, revisar y aplicar todo con un solo permiso | Evita un aviso de Windows por cada cambio |
| 24/12/2026 | Solo se muestra lo desactivable | Lo esencial de Windows no aparece, para no tentar |
| 24/12/2026 | Compromisos: reversible, cada cambio explicado, sin red ni telemetría | Se ofreció adaptar las recomendaciones al equipo y no se eligió: no prometerlo |
| 24/12/2026 | Gratis y de código abierto | |

## Limpieza

| Fecha | Decisión | Motivo o alternativa descartada |
|---|---|---|
| 24/12/2026 | Los archivos se borran directamente, con aviso claro | Guardar una copia no libera espacio. Sustituye a «todo es reversible»: ahora lo es lo que se cambia en Windows |
| 24/12/2026 | Incluye Papelera, cachés de desarrollo, rastros de uso y programas de inicio. También archivos uno a uno | |
| 24/12/2026 | Registro: solo entradas cuyo destino no existe, con copia para deshacer | Se pidió un limpiador completo. Se dejaron fuera controladores, firewall, COM, fuentes y otros: mucho riesgo y casi ningún beneficio |
| 24/12/2026 | La app dice que limpiar el registro no acelera el equipo | Sinceridad sobre el efecto |
| 24/12/2026 | Historial de Chrome, Edge, Brave y Firefox, por perfil | No se tocan contraseñas, cookies, sesiones ni favoritos |
| 24/12/2026 | Firefox se edita por dentro con el SQLite de Windows | Guarda historial y marcadores en el mismo archivo. Así no se añade otra dependencia |
| 24/12/2026 | Con el navegador abierto: cerrar y continuar, omitir o cancelar | Su cierre es normal; forzarlo exige marcar una casilla |
| 24/12/2026 | Los navegadores se quedan cerrados al terminar | Se descartó reabrirlos |
| 25/12/2026 | La misma pregunta para Discord y VS Code | Antes solo decía «Ciérralas antes» |

## Desinstalar programas

| Fecha | Decisión | Motivo o alternativa descartada |
|---|---|---|
| 26/12/2026 | Página «Programas», solo con los de escritorio y de uno en uno | Se eligió así. Se descartaron las aplicaciones de Store, una cola y la desinstalación en silencio, que esconde preguntas como la de conservar los datos |
| 30/12/2026 | La página «Programas» pasa a llamarse «Desinstalador» («Uninstaller» en inglés) | Dice lo que hace. La landing toma el nombre de la app. La clave `programs` no cambia |
| 26/12/2026 | Las carpetas que deja un programa van a la Papelera | Que un nombre coincida no prueba de quién es la carpeta. Lo que Windows no pueda enviar a la Papelera se queda en su sitio: nunca se borra del todo |
| 26/12/2026 | Dos grupos, «Seguros» y «Posibles», con el motivo de cada resto | Revo usa tres niveles de búsqueda, que no dicen por qué aparece cada cosa |
| 26/12/2026 | El desinstalador se abre con los permisos del usuario | Cualquier programa puede cambiar esa orden en el registro del usuario. Si necesita más permisos, los pide él. Con la ventana abierta como administrador hay más límites, descritos abajo |
| 26/12/2026 | El proceso de administrador no sabe qué programa se desinstaló | Busca él mismo las claves que se pueden quitar y solo se fía del identificador, como en lo demás. La propuesta era pasarle los datos del programa |
| 26/12/2026 | De las carpetas se encarga Windows, y solo se pide permiso si falta | Sustituida en parte: con permisos, ya no lo hace un proceso de Windows. Primero se intenta sin ellos; una carpeta en uso no hace que se pidan |
| 26/12/2026 | Las carpetas que necesitan permiso las envía a la Papelera el proceso de administrador de la aplicación, con RedirectionGuard | Con el aviso de permiso abierto, otro programa podía cambiar la carpeta por un enlace. Esa protección solo vale para el proceso que la activa. No se une al cambio del registro, que necesita seguir enlaces legítimos, así que puede haber dos avisos |
| 26/12/2026 | Un identificador que corresponde a dos entradas no quita ninguna, y una copia nunca sustituye a otra | El identificador se puede falsificar. Cambiar su formato impediría deshacer lo guardado |
| 26/12/2026 | Con la ventana abierta como administrador, solo se abren desinstaladores de Archivos de programa o de Windows, registrados para toda la máquina | Los demás los puede cambiar cualquier programa. Bloquearlos todos impediría desinstalar en equipos donde todo se abre como administrador |
| 26/12/2026 | Sin punto de restauración, desinstalación forzada por nombre ni registros descargados | Es lento y ya hay copia y Papelera; lo segundo falla con facilidad, y lo tercero necesita la red |

## Interfaz

| Fecha | Decisión | Motivo o alternativa descartada |
|---|---|---|
| 24/12/2026 | Aspecto de la Configuración de Windows 11, con controles estándar | Convención de la categoría, elegida a propósito |
| 24/12/2026 | Español e inglés. Al abrirse usa el idioma de Windows, no el de la región | |
| 24/12/2026 | Texto de 100 a 200 %, con los iconos incluidos; tema, y detalles siempre abiertos | |
| 24/12/2026 | El botón del menú lo abre fijo junto a la página, no flotando | En ventanas estrechas sí flota: no cabe |
| 25/12/2026 | Página «Resumen» al abrir | Se descartó destacar lo recomendable dentro de Servicios |
| 25/12/2026 | El menú arranca abierto siempre que quepa | |
| 25/12/2026 | Limpieza va justo debajo de Resumen | Antes iba después de Inicio |
| 25/12/2026 | La página de deshacer se sigue llamando «Historial» | Se propusieron «Cambios» y «Deshacer», porque coincide con el historial del navegador |
| 25/12/2026 | La acción principal destaca si hay vuelta atrás; al borrar destaca «Cancelar» | |
| 25/12/2026 | Se puede volver a activar cualquier programa de inicio, y lo demás solo si lo desactivó la app | En lo ajeno no se sabe cómo estaba antes |
| 25/12/2026 | Un solo modo: se ve todo, también Registro, y el riesgo medio se lee en la lista y en la revisión | El selector escondía Registro y parte de los elementos. Los botones que seleccionan varios siguen dejando fuera el riesgo medio y las cachés de desarrollo |
| 25/12/2026 | Registro no se amplía a ActiveX, extensiones, fuentes ni firewall, como hacen CCleaner y otros | Es donde un error estropea programas. Tampoco hay niveles de gravedad ni limpieza automática |
| 25/12/2026 | El aviso de un cambio terminado permite deshacerlo | Antes había que buscarlo en Historial |
| 30/12/2026 | Lo seleccionado tiene una barra propia al pie de la lista, con «Quitar selección» y «Revisar» | «Revisar» cambiaba de sitio al marcar algo y, en ventanas estrechas, se iba con la lista. En ventanas muy bajas va con lo de arriba. Con el teclado se llega antes que a la lista |
| 30/12/2026 | Las tarjetas no repiten el estado que dice el título de su grupo, solo «Riesgo medio» y lo que se salga de él | El riesgo se perdía entre estados repetidos. Los lectores de pantalla siguen oyendo el estado completo |
| 30/12/2026 | Cada página con lista tiene su buscador, y el menú ya no tiene | Los dos hacían lo mismo y el del menú parecía buscar en toda la aplicación. Resumen, Configuración y los restos de un programa no tienen: son listas cortas |
| 30/12/2026 | Historial va al pie del menú, junto a Configuración | Es la vuelta atrás, y en ventanas bajas quedaba fuera de la vista |
| 30/12/2026 | En Resumen, lo que no es urgente va en una sola tarjeta | Pesaba lo mismo que lo que hay que revisar |
| 30/12/2026 | Archivos se separa en «Recomendado» y «Solo si sabes lo que es», y los totales también | «Se pueden borrar 16 GB» sumaba cachés de desarrollo y la Papelera, que el propio botón dejaba fuera. Se descartó una lista única con etiquetas |
| 30/12/2026 | «Seleccionar lo que se regenera» pasa a «Seleccionar lo recomendado» | Incluía informes de error, que no se regeneran |
| 30/12/2026 | Con una búsqueda, marcar una categoría o varios a la vez solo afecta a lo que se ve | En Archivos se marcaba la categoría entera, también lo oculto y sin avisar |
| 30/12/2026 | Volver a analizar conserva lo marcado, pero no marca lo nuevo | Lo nuevo no lo ha visto nadie, y borrarlo no se deshace |
| 30/12/2026 | «Inicio» pasa a llamarse «Programas de inicio» | Parecía la portada. La clave `startup` no cambia |
| 30/12/2026 | Lo que se desactivó desde la app y vuelve a estar activo se avisa en Resumen y en su tarjeta, como «Reactivado» | Windows lo hace al actualizarse. Solo cuenta lo de ese usuario y lo confirmado; lo activo en parte no, porque puede ser lo que no se pudo desactivar |
| 30/12/2026 | En Historial y en Programas de inicio se eligen varios y se deshacen o activan con un solo permiso. Historial se agrupa por días | Pedía un permiso por cada uno. Se descartó agrupar por operación: casi todas tienen un solo cambio |
| 30/12/2026 | Los grupos de Servicios, Telemetría y Funciones de IA se pliegan, y solo el primero empieza abierto | Lo detenido pesaba igual que lo activo. Al buscar, o con los detalles siempre abiertos, se ven todos |
| 30/12/2026 | El resultado de un cambio se queda en su página hasta cerrarlo o hacer otro | Al cambiar de página se perdía, con la lista de fallos |
| 30/12/2026 | Cerrar la ventana durante un cambio pregunta antes | Lo que falta se quedaría sin hacer |
| 30/12/2026 | El éxito y la atención tienen los colores de WinUI escritos en el código, salvo con un tema de contraste | `windows-reactor` no los ofrece, y con el color de acento un éxito podía parecer un error |
| 30/12/2026 | «Acerca de» enlaza al código y a las incidencias, y dice que se abren en el navegador | El repositorio ya es público. La app sigue sin usar la red |
| 30/12/2026 | La ventana recuerda su sitio y su tamaño, y Archivos, la fecha y lo liberado en la última limpieza | Se guardan en el registro del usuario, junto a sus preferencias |
| 31/12/2026 | «Programas de inicio» muestra el icono de cada programa, y uno genérico si no hay uno fiable | Un icono equivocado confunde más. Los de Microsoft Store los entrega Windows, que elige la variante según su propio tema y no el de la app. El cuadro de confirmación e Historial siguen sin iconos |

## Icono

| Fecha | Decisión | Motivo o alternativa descartada |
|---|---|---|
| 24/12/2026 | Dos interruptores, en azul de Windows | Sustituida |
| 24/12/2026 | Limpiacristales en diagonal (opción D) | Sustituida: a 32 píxeles parecía una letra |
| 25/12/2026 | **Ventana con la persiana a medio bajar (opción L)** | Quien está dentro decide qué entra. La escoba ya la usan CCleaner y BleachBit. Tiene dibujos propios para tamaños pequeños |

## Técnica

| Fecha | Decisión | Motivo o alternativa descartada |
|---|---|---|
| 24/12/2026 | Rust nativo con WinUI 3 | Una web no puede cambiar servicios de Windows |
| 24/12/2026 | Arquitectura hexagonal en varios crates | Que se puedan añadir funciones sin tocar las existentes |
| 24/12/2026 | Código fuente en inglés | |
| 24/12/2026 | Se mantienen en español la ruta y los campos del historial, y los identificadores guardados | Traducirlos impediría deshacer cambios ya hechos |
| 24/12/2026 | Traducciones con el formato de archivos de i18next | La biblioteca es de JavaScript y no sirve en Rust |
| 24/12/2026 | Los elementos están en el código, no en un CSV | El CSV del análisis inicial se eliminó |
| 24/12/2026 | El permiso se pide al aplicar, con un proceso aparte | La ventana nunca se ejecuta como administrador |
| 25/12/2026 | Al borrar, cada elemento se abre, se comprueba dónde está de verdad y se borra lo que se abrió (`removal.rs`) | Cualquier usuario puede escribir en las carpetas de informes de errores y cambiarlas por un enlace a mitad de la limpieza. Bloquear solo la carpeta no lo impide |
| 25/12/2026 | La limpieza como administrador activa RedirectionGuard y, si Windows no lo ofrece, no borra nada | Es la protección que recomienda Microsoft. También se activa al borrar si alguien abre la ventana como administrador. No se activa en los demás cambios: la app no podría comprobar los programas instalados con enlaces legítimos |
| 25/12/2026 | Una copia con un carácter nulo se rechaza y no se cambia nada | Windows separa con ellos las copias guardadas, y una se partiría en dos |
| 25/12/2026 | Si una clave del registro se borra solo en parte, se añade lo que falta sin sobrescribir nada. Si no se puede, el cambio queda pendiente | Antes se daba por completa porque existía, y lo borrado se perdía. Al deshacer un cambio terminado se sigue respetando la clave que otro programa haya creado de nuevo |
| 25/12/2026 | La aplicación va en `app/` y la landing en su propia carpeta; en la raíz, solo lo común | Antes la app ocupaba la raíz y se mezclaba con la landing. `LICENSE` sigue en la raíz porque cubre todo y GitHub la busca ahí |

## Distribución

| Fecha | Decisión | Motivo o alternativa descartada |
|---|---|---|
| 24/12/2026 | Instalador con Inno Setup, que incluye Windows App Runtime | Sustituida en parte: ya no lo incluye |
| 26/12/2026 | El instalador descarga Windows App Runtime de Microsoft, solo si falta, y comprueba su huella | Con la GPL no se puede distribuir junto a la app, según la FSF, y Microsoft exige que el usuario acepte sus condiciones, que no se mostraban. Se descartó añadir una excepción a la GPL. A cambio, un equipo sin él necesita internet; si la descarga falla, la app se instala y ofrece descargarlo al abrirse |
| 24/12/2026 | Al desinstalar se conserva el historial | Los cambios siguen en Windows y se podrían deshacer al reinstalar |
| 25/12/2026 | `make install` instala sin preguntas | |
| 25/12/2026 | Al borrar, una barra en el aviso dice cuánto va, y se puede detener | Se descartaron el progreso en cada fila, que se pierde al desplazarse, y un diálogo, que tapa la lista |
| 25/12/2026 | La barra avanza por elementos y no por GB | El tiempo depende de cuántos archivos hay: 4.000 de 2 KB tardan casi lo mismo que 4.000 de 64 KB, y 4 archivos con 256 MB, 19 ms |
| 25/12/2026 | Lo que se borra como administrador no dice cuánto va ni se puede detener | Lo hace otro proceso, que solo avisa al terminar |
| 25/12/2026 | Versión 0.2.0 | Hay funciones nuevas y sigue siendo compatible. Para la 1.0 faltan decisiones |
| 25/12/2026 | Versión 0.3.0 | Añade el progreso del borrado. También distingue los instaladores con las correcciones de seguridad de los 0.2.0 que no las tienen |
| 26/12/2026 | Versión 0.4.0 | Añade la página «Programas» |
| 26/12/2026 | Versión 0.4.1 | Corrige lo que se hace como administrador al quitar restos |
| 27/12/2026 | Versión 0.4.2 | Añade un buscador a la página «Programas» |
| 30/12/2026 | Versión 0.5.0 | Aplica la revisión de diseño: 33 mejoras de la ventana |
| 31/12/2026 | Versión 0.5.1 | Añade los iconos a «Programas de inicio» |
| 26/12/2026 | Versión 0.3.2 | El instalador pasa de 129 MB a 3 |
| 26/12/2026 | Versión 0.3.1 | Corrige el contacto con servidores de red al quitar restos y quita del `.exe` las rutas de quien lo compila. Distingue ese instalador del 0.3.0, ya publicado |
| 25/12/2026 | GPL-3.0, solo esa versión, a nombre de Felipe Lagos | Con MIT se podría distribuir una copia cerrada sin enseñar los cambios |
| 25/12/2026 | «Acerca de» no enlaza al código | Sustituida el 30/12/2026. El repositorio era privado y el enlace no habría funcionado. Ya es público: se puede añadir en otra versión |
| 26/12/2026 | Repositorio público, con el historial reescrito para quitar el correo personal | Los commits anteriores cambiaron de identificador. La copia del historial antiguo está fuera del repositorio |

## Landing

| Fecha | Decisión | Motivo o alternativa descartada |
|---|---|---|
| 25/12/2026 | Portada habitual de la categoría, con la estructura de Sweepy | Se descartaron un álbum de cromos y una fachada con persianas |
| 25/12/2026 | Convence primero a personas sin conocimientos técnicos y la acción es descargar | En el móvil, el botón copia el enlace: allí no se puede instalar. Debajo hay un enlace al instalador porque Google lee la versión móvil |
| 25/12/2026 | El título, la entradilla y los encabezados nombran Windows 11, la telemetría y Recall | El titular, «Un Windows más limpio», no dice qué hace la app. No se promete quitar la telemetría, porque la app la limita, ni Copilot, porque solo bloquea el antiguo: la aplicación nueva se desinstala aparte |
| 25/12/2026 | El selector de idioma muestra los dos y marca el actual | Solo se veía el otro, y «Español» en la página inglesa parecía el idioma actual. Se descartó un menú: esconde dos opciones y añade un clic |
| 26/12/2026 | Cambiar de idioma no recarga la página y conserva la altura, con el `Link` de Next.js y sin precarga | Al recargar volvía arriba. Es lo único de Next.js que puede usar `shared`. Sin JavaScript sigue siendo un enlace normal |
| 26/12/2026 | La tarjeta del selector de idioma se anima con la Web Animations API, y su último movimiento se guarda fuera del componente | Al cambiar de idioma, Next.js sustituye el selector, y una transición de CSS se cortaría a la mitad. `motion-capture` de impeccable falla a veces aquí: rechaza las animaciones que empiezan tarde y sale la página de error, pero no ocurre en un navegador normal |
| 25/12/2026 | Una sola página de error en los dos idiomas, con `globalNotFound`, experimental en Next.js | La dirección no dice el idioma. Con `not-found.tsx`, `/fr` llegaba vacía sin JavaScript |
| 25/12/2026 | Página estática generada con Python | Sustituida |
| 25/12/2026 | Next.js con Bun, generada en el servidor en cada visita. La carpeta pasa de `site/` a `landing/` | El servidor elige el idioma y reconoce los móviles antes de enviar la página. A cambio, necesita un servidor encendido |
| 25/12/2026 | Dependencias con versión exacta y solo las imprescindibles | Sin Tailwind ni bibliotecas de traducción o animación |
| 25/12/2026 | Sin analítica, cookies ni peticiones a otros servidores. La telemetría de Next.js, desactivada | Sería incoherente con lo que promete la app |
| 25/12/2026 | Cada componente de la landing tiene su propio módulo de CSS | Antes había una sola hoja de estilos para toda la página |
| 25/12/2026 | La landing sigue la arquitectura hexagonal de la app y crece por secciones independientes | Cada una lleva su componente, su CSS y sus textos. Una prueba impide que se crucen las capas |
| 25/12/2026 | Animaciones solo donde algo cambia o confirma una acción, con la persiana como idea común | Se descartaron los iconos en bucle y los pasos que avanzan solos |
| 25/12/2026 | La rueda baja la persiana en los pasos, y solo ahí | Los pasos 2 y 3 no se veían sin pulsar. La página se alarga un 29 % en escritorio. Se hizo con el método de la skill scroll-craft, pero sin su motor: son casi 1.300 líneas para un solo efecto |
| 25/12/2026 | Las secciones aparecen al bajar, con una duración fija | Antes se había descartado. Ligado al scroll con `view()` tapaba menos texto, pero duraba 0,25 s junto al borde inferior y no se notaba |
| 25/12/2026 | Las explicaciones salen de los textos de la app; el resto, de los textos de cada sección | Las pruebas de la app fallan con textos que ella no usa |
| 25/12/2026 | Capturas reales, con el texto al 150 % y el acento pasado a azul | El azul es el predeterminado de Windows. Se hicieron con una copia que guarda sus preferencias aparte |
| 26/12/2026 | La ayuda y los errores van a las incidencias de GitHub | Un correo quedaría a la vista de todos. Exige una cuenta de GitHub, y el enlace lo dice |
| 26/12/2026 | En el móvil, las capturas son detalles de la app con el texto al 200 %, y los tres pasos se ven a la vez | La ventana entera quedaba con letra de 7 px, y al pulsar un paso la captura cambiaba fuera de la pantalla. Se descartaron un acordeón, que esconde dos pasos, y una captura fija, que ocupa media pantalla |
| 26/12/2026 | En el móvil, el botón usa el menú de compartir y copia el enlace si no existe | Con la copia, había que pegarlo después en otra aplicación para llevarlo al PC |
| 26/12/2026 | Una pregunta explica el aviso de Windows y enlaza la huella que publica GitHub | Escrita en la página, quedaría desactualizada en cada versión |
| 26/12/2026 | El iPad se reconoce en el navegador, por su pantalla táctil | Safari dice al servidor que es un Mac, y ofrecía descargar el instalador |
| 26/12/2026 | Los requisitos dicen «Intel o AMD» en vez de «64 bits» | Los equipos ARM también son de 64 bits y el instalador no los admite |
| 26/12/2026 | «Programas» tiene icono y sección propia, antes de «Deshacer», y cuenta por qué aparece cada resto | Se descartó prometer que no queda nada atrás, porque la app no puede garantizarlo. La sección dice que desinstalar no se deshace |
| 26/12/2026 | Los estilos van dentro de la página, con `inlineCss`, experimental en Next.js | Retrasaban el primer dibujo. A cambio, no se guardan entre visitas, pero son 6 KB y casi todas son la primera |
| 26/12/2026 | Se quitan los polyfills de Next.js, salvo `URL.canParse` | Los navegadores que admite ya tienen los demás. Next.js no ofrece una opción, así que se hace con un alias |
