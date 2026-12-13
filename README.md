# Mis PDF

Visor local de PDF para Linux, con backend en Rust y una página sin dependencias de internet.

- Biblioteca con miniaturas, favoritos, recientes, carpetas y buscador (Ctrl+K).
- Editor manual: texto, dibujo, resaltado, firma, imágenes, páginas (girar, ordenar, unir, extraer),
  marca de agua, numeración, recorte y formularios. Guarda una copia y no toca el original.
- Lector tipo libro (dos páginas, flechas y marcador).
- PDF → texto → revisión con una IA (Claude, Gemini u otra) → PDF nuevo.
- Chat flotante para preguntar o pedir cambios a Claude Code o AGY, si los tienes instalados.
- Traducción en el lector, sin tokens (traductor de Firefox) o con IA.

Extraer el texto y crear el PDF ocurre en tu equipo, sin gastar tokens. Solo la revisión los usa.

![Lista de PDF por carpeta](capturas/biblioteca.png)

![Lector tipo libro](capturas/lector.png)

## Descargas

En [Releases](../../releases): instalador para Windows, AppImage para Linux y DMG para Mac con chip Apple.
Incluyen Typst y Poppler, así que no hay que instalar nada más. No están firmados:

- **Windows:** en el aviso de SmartScreen, «Más información» → «Ejecutar de todas formas».
- **Mac:** tras el primer intento, Ajustes → Privacidad y seguridad → «Abrir igualmente».
- **Linux:** `chmod +x` al AppImage y ábrelo.

Desde la v0.3.0, el botón «Actualizar» del menú descarga e instala las versiones nuevas
desde GitHub. Solo entonces (y al comprobar si las hay) el programa se conecta a internet.

Busca PDF en tu carpeta personal y en los demás discos, y los agrupa por su ubicación real.
Los textos y PDF nuevos quedan en `Documentos/Mis PDF`. Para limitar la búsqueda, crea ahí
`carpetas.txt` con una carpeta por línea.

## Compilar desde el código

Requisitos:

[Rust](https://rustup.rs), [Typst](https://typst.app) y `poppler-utils` (`pdftotext`, `pdftoppm`, `pdfinfo`).
Solo hace falta para compilar; los instaladores ya lo incluyen todo.

En Linux, la ventana propia necesita `libwebkit2gtk-4.1-dev` para compilar. Sin ella:
`cargo build --release --no-default-features` (abre en el navegador).

## Uso

```bash
./abrir.sh                                  # web en http://127.0.0.1:8765
./abrir.sh extraer "Documentos/libro.pdf"   # ruta relativa a tu carpeta personal
./abrir.sh pdf "Documentos/libro.pdf" carta # sin "carta": media carta
```

Con `abrir.sh`, los datos quedan en la carpeta del proyecto. Las instrucciones para la IA están en `REVISION.md`.

## Límites

El PDF creado desde texto es de lectura sencilla (sin imágenes ni tablas) y los PDF escaneados necesitan OCR.
El editor no reescribe el texto original (se tapa y se escribe encima); «Tapar» oculta pero no borra el contenido.

## Licencia

MIT
