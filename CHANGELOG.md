# Notas de versión

## v0.4.1 (2026-12-12)

- El traductor permite elegir la IA y el modelo.
- Se puede fijar la IA y el traductor por defecto en `preferencias.json`, en la carpeta de datos.

## v0.4.0 (2026-12-12)

**Nuevo**
- Ventana propia en Windows y Mac (y en Linux al compilar desde el código); ya no depende del navegador.
- Traducción en el lector a seis idiomas, página por página, con el traductor de Firefox
  (sin tokens, en tu equipo) o con IA.
- La IA puede leer el PDF y escribir sobre él conservando el diseño: reemplazar, agregar, resaltar o tapar.
- Chat como isla flotante, con varios chats, uno por PDF, y las conversaciones anteriores de AGY.
- Memoria y preferencias junto a cada PDF (`Nombre.AGENTS.md`), compartida por Claude y AGY.

**A tener en cuenta**
- El traductor normal descarga cada idioma la primera vez (unos 20 MB).
- El AppImage de Linux sigue abriendo en el navegador.
- Lo reemplazado o tapado sigue dentro del archivo: no sirve para ocultar datos privados.

## v0.3.1 (2026-12-12)

**Nuevo: chat con tu IA**
- Al leer un PDF aparece un chat a la derecha para pedir cambios a Claude o AGY, con elección de modelo.
- Detecta cuál está instalado; hace falta tener al menos uno e iniciada la sesión.
- El PDF modificado se muestra en el lector y el cambio se puede deshacer.
- La IA trabaja sobre una copia del texto, sin acceso a la terminal.

**A tener en cuenta**
- El PDF nuevo se rehace desde el texto, sin el diseño original. El archivo original no se modifica.
- El texto del PDF se envía a la IA elegida.

## v0.3.0 (2026-12-12)

**Nuevo: editor manual de PDF**
- Escribir texto, dibujar, resaltar, tapar y añadir rectángulos, elipses, líneas, flechas, ✓ y ✗.
- Insertar imágenes y firmar dibujando con el mouse o el dedo.
- Girar, reordenar (arrastrando), duplicar, eliminar, extraer y añadir páginas en blanco.
- Unir otros PDF o imágenes dentro del documento.
- Marca de agua, numeración, recorte de márgenes, formularios y datos del documento.
- Deshacer y rehacer. Se guarda como copia: el PDF original no se modifica.

**Nueva interfaz**
- Cuadrícula de portadas: cada PDF muestra su primera página con contenido, saltando las hojas en blanco.
- Menú lateral con Biblioteca, Favoritos, Recientes, Mis versiones y carpetas.
- Miniaturas, vista de cuadrícula o lista, orden y filtros.
- Buscador que también encuentra dentro del texto ya extraído, y paleta de comandos con Ctrl+K.
- Animaciones, tema claro y oscuro, avisos emergentes y estas notas de versión.
- Lector con ampliación y barra de progreso.

**Actualizaciones**
- Botón para actualizar: descarga e instala la versión nueva en Windows, Linux y Mac.
  Desde versiones anteriores hay que descargar esta a mano una última vez.

**Arreglos**
- Linux: el AppImage ya puede crear PDF (Typst quedaba dañado al empaquetarlo).
- Los errores de las herramientas internas ahora dicen qué falló.

**A tener en cuenta**
- El texto que ya trae el PDF no se puede reescribir; se tapa y se escribe encima.
- «Tapar» y «Recortar» ocultan, pero no borran el contenido del archivo: no sirven para datos secretos.
- Los PDF protegidos con contraseña o permisos no se pueden editar.

## v0.2.1 (2026-12-12)

**Nuevo**
- Instalador para Windows, AppImage para Linux y DMG para Mac con chip Apple.
- No hay que instalar nada: cada descarga incluye lo necesario.
- La página funciona sin internet.
- Busca PDF en todo el equipo y muestra la ubicación real de cada carpeta.

**Cambios**
- Los textos y PDF nuevos se guardan en `Documentos/Mis PDF`.

**A tener en cuenta**
- Los instaladores no están firmados; el README explica cómo abrirlos.
- La revisión del texto necesita una IA externa (Claude, Gemini u otra); leer y crear PDF no.
- Los PDF escaneados todavía no se pueden convertir a texto.

## v0.2.0 (sin publicar)

- La compilación para Linux falló; todo su contenido está en v0.2.1.

## v0.1.0 (2026-12-12)

- Primera versión: lector tipo libro y flujo PDF → texto → revisión → PDF.
