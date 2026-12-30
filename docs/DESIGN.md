---
name: Landing de Limpiador de Windows
description: Página de presentación. No se aplica a la ventana de la aplicación, que sigue los estilos de WinUI 3.
colors:
  action: "#0b62d6"
  action-dark: "#084ca8"
  pale: "#dcebff"
  amber: "#ffd27a"
  ink: "#1d2a44"
  soft: "#475674"
  ground: "#fbfcff"
  line: "#ccd9ee"
typography:
  display:
    fontFamily: "Figtree, sans-serif"
    fontSize: "clamp(2.75rem, 5.1vw, 5.25rem)"
    fontWeight: 800
    lineHeight: 1.02
    letterSpacing: "-0.03em"
  headline:
    fontFamily: "Figtree, sans-serif"
    fontSize: "clamp(2rem, 3.4vw, 3.125rem)"
    fontWeight: 800
    lineHeight: 1.1
    letterSpacing: "-0.025em"
  title:
    fontFamily: "Figtree, sans-serif"
    fontSize: "1.375rem"
    fontWeight: 800
    lineHeight: 1.25
  body:
    fontFamily: "Figtree, sans-serif"
    fontSize: "1.125rem"
    fontWeight: 500
    lineHeight: 1.55
rounded:
  control: "12px"
  panel: "clamp(1.75rem, 3vw, 2.75rem)"
spacing:
  edge: "clamp(1rem, 5.5vw, 5rem)"
  inside: "clamp(1.5rem, 4.6vw, 4rem)"
  gap: "clamp(5rem, 9vw, 8.5rem)"
components:
  button-primary:
    backgroundColor: "{colors.action}"
    textColor: "{colors.ground}"
    rounded: "{rounded.control}"
    padding: "1.05rem 1.9rem"
  button-primary-hover:
    backgroundColor: "{colors.action-dark}"
---

# Design System: Landing de Limpiador de Windows

## Overview

La landing habitual de la categoría, hecha a fondo. Lo único espectacular es la aplicación real: cada promesa se enseña con una captura o con sus propias explicaciones. La estructura y la cercanía vienen de Sweepy.

## Colors

- **Azul de acción** (#0b62d6): botones, segunda línea del titular y panel de los pasos.
- **Azul pálido** (#dcebff): portada, desinstalar programas y cierre.
- **Ámbar** (#ffd27a): solo el panel de deshacer.
- **Tinta** (#1d2a44): texto y panel de los detalles técnicos. **Tinta suave** (#475674): texto secundario.
- El índigo, el ámbar y el naranja del icono (#3a3f9e, #ffc24a, #f2762e) solo aparecen en las ilustraciones.

## Typography

Figtree en todo, servida por la propia landing. 800 en títulos, 700 en botones y enlaces, 500 en el texto.

## Layout

Los colores, tamaños y curvas compartidos están en `landing/app/globals.css`; cada componente tiene su propio CSS al lado.

Ancho máximo de 100rem. Los paneles de color se alternan con secciones sin fondo. Las seis funciones van en filas de tres; en 43.75em, de dos, y en 28.75em, una debajo de otra. Cambia a una columna en 68em, la tabla se apila en 56em y las capturas pasan a ser detalles en 43.75em. Los cortes van en `em` para que respondan al tamaño del texto.

## Elevation & Depth

Solo tienen sombra las ventanas de la aplicación y la demostración del historial, porque flotan sobre un panel: `0 1.6rem 4rem rgb(29 42 68 / 0.24)`.

## Shapes

Paneles muy redondeados, controles a 12px. Las ventanas salen por un borde del panel y nunca pierden el dato que demuestran.

## Components

- **Botón principal:** azul con texto blanco. Está en la portada, después de «Deshacer» y en el cierre. En el móvil abre el menú de compartir en vez de descargar, y donde no lo hay copia el enlace. Debajo queda un enlace discreto al instalador.
- **Pasos:** tres botones numerados que cambian la captura. El activo es blanco. En el móvil no se pulsa nada: cada paso lleva debajo su detalle.
- **Detalles:** en el móvil, en vez de la ventana entera, solo la parte que demuestra lo que dice el texto, casi tan ancha como el panel. A 360 px de ancho, su letra mide unos 13 px, y la de las descripciones, 11.
- **Pasos con el scroll:** es el momento principal de la página. En escritorio, el panel se queda quieto y la rueda baja las capturas como la persiana, con una pausa en cada paso; Av Pág avanza uno. La tarjeta no sigue a la rueda, porque a medio camino taparía el texto. En pantallas estrechas o bajas, con movimiento reducido o sin JavaScript, los pasos solo se pulsan.
- **Desinstalar programas:** el título y el texto van arriba, uno junto a otro, y la ventana sale por abajo. Es la única sección con esa composición. En el móvil, el detalle enseña los dos grupos, «Seguros» y «Posibles»: con uno solo no se entendería la diferencia.
- **Demostración del historial:** funciona, y avisa de que no cambia nada.
- **Selector de idioma:** todos los idiomas en el mismo orden, con el actual sobre blanco y sin enlace. En la cabecera del móvil, «ES» y «EN». Sin banderas.
- **Volver arriba:** botón flotante de tinta con una flecha, de 56 px, abajo a la derecha. Aparece al recorrer el 30 % de la página, solo con CSS, y entra desde abajo con el propio scroll. No es azul para no competir con «Descargar». Es el último elemento del teclado.
- **Ilustraciones:** `landing/shared/icon/icon.tsx`, 100 × 100, trazo de 4 en #23265f y formas geométricas.

## Motion

La idea común es la persiana del icono.

- **Portada:** la ventana de la aplicación se descubre una vez, al cargar.
- **Pasos:** al avanzar, la captura nueva baja entera por delante de la anterior; al retroceder, sube y la deja ver. La tarjeta blanca se desliza hasta el paso elegido. Duran 0,6 y 0,5 s con la misma curva, `cubic-bezier(0.32, 0.72, 0, 1)`.
- **Funciones:** al pasar el ratón, cada ilustración representa lo que hace la app: el engranaje se apaga, el dato vuelve al sobre, la cara se duerme, el papel cae en la papelera, el programa se va y deja su caja, y la entrada rota sale de la lista. El texto no se mueve.
- **Secciones:** al llegar con el scroll, cada una sube 72 px en 0,9 s y aparece en 0,6 s, una sola vez. La portada y lo que ya se ve al cargar no se ocultan nunca. Lo hace `landing/app/[lang]/reveal.tsx`; sin él se ve todo.
- **Confirmaciones:** la fila deshecha se ilumina en ámbar, y «Deshacer todo» recorre las filas cada 60 ms. El aviso de copiado ocupa el sitio de la nota para no mover la página.
- **Selector de idioma:** la tarjeta blanca se desliza hasta el idioma elegido en 0,4 s, con la curva de los pasos. Sale al pulsar, sin esperar a la otra página, y si se cambia de idea a medio camino, vuelve desde donde está. No se mueve al cargar. Con movimiento reducido, se funde.
- **Respuestas:** se despliegan en 0,3 s y se cierran en 0,2 s.
- **Botones:** al pulsarlos se encogen un 2 % en 0,16 s, todos igual (`--press`).
- **Movimiento reducido:** nada se desplaza ni cambia de tamaño, pero quedan los fundidos y los colores. Las secciones se ven desde el principio.

## Do's and Don'ts

### Do:

- **Do** usar capturas reales, con el acento azul predeterminado de Windows.
- **Do** tomar los nombres y explicaciones de los textos de la aplicación (`landing/adapters/application-files.ts`).

### Don't:

- **Don't** prometer velocidad ni mostrar cifras, testimonios o insignias que no existan.
- **Don't** ligar otra sección al scroll: con dos, ninguna destaca y la página se alarga.
- **Don't** animar los iconos en bucle ni los pasos solos, ni retrasar más el texto de las secciones: ahora se lee en 0,25 s.
- **Don't** cargar analítica, cookies ni nada de otros servidores.
