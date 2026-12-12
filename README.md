# Mis PDF

Visor local de PDF para Linux, con backend en Rust y página en Tailwind.

- Lista tus PDF por carpeta, con buscador.
- Lector tipo libro (dos páginas, flechas y marcador).
- PDF → texto → revisión con una IA (Claude, Gemini u otra) → PDF nuevo.

Extraer el texto y crear el PDF ocurre en tu equipo, sin gastar tokens. Solo la revisión los usa.

## Requisitos

[Rust](https://rustup.rs), [Typst](https://typst.app) y `poppler-utils` (`pdftotext`, `pdftoppm`, `pdfinfo`).
La página carga Tailwind desde jsDelivr, así que necesita internet para verse con estilos.

## Uso

```bash
./abrir.sh                                  # web en http://127.0.0.1:8765
./abrir.sh extraer "Documentos/libro.pdf"   # ruta relativa a tu carpeta personal
./abrir.sh pdf "Documentos/libro.pdf" carta # sin "carta": media carta
```

Las carpetas que se leen (`CER`, `Escritorio`, `Documentos`) se cambian en `CARPETAS`, en `src/main.rs`.
Las instrucciones para la IA están en `REVISION.md`.

## Límites

El PDF nuevo es de lectura sencilla (sin imágenes ni tablas) y los PDF escaneados necesitan OCR.

## Licencia

MIT
