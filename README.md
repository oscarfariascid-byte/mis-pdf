# Mis PDF

Visor local de PDF para Linux, con backend en Rust y página en Tailwind.

- Lista tus PDF por carpeta, con buscador.
- Lector tipo libro (dos páginas, flechas y marcador).
- PDF → texto → revisión con una IA (Claude, Gemini u otra) → PDF nuevo.

Extraer el texto y crear el PDF ocurre en tu equipo, sin gastar tokens. Solo la revisión los usa.

![Lista de PDF por carpeta](capturas/biblioteca.png)

![Lector tipo libro](capturas/lector.png)

## Descargas

En [Releases](../../releases): instalador para Windows, AppImage para Linux y DMG para Mac con chip Apple.
Incluyen Typst y Poppler, así que no hay que instalar nada más. No están firmados:

- **Windows:** en el aviso de SmartScreen, «Más información» → «Ejecutar de todas formas».
- **Mac:** tras el primer intento, Ajustes → Privacidad y seguridad → «Abrir igualmente».
- **Linux:** `chmod +x` al AppImage y ábrelo.

Busca PDF en tu carpeta personal y en los demás discos, y los agrupa por su ubicación real.
Los textos y PDF nuevos quedan en `Documentos/Mis PDF`. Para limitar la búsqueda, crea ahí
`carpetas.txt` con una carpeta por línea.

## Compilar desde el código

Requisitos:

[Rust](https://rustup.rs), [Typst](https://typst.app) y `poppler-utils` (`pdftotext`, `pdftoppm`, `pdfinfo`).
Solo hace falta para compilar; los instaladores ya lo incluyen todo.

## Uso

```bash
./abrir.sh                                  # web en http://127.0.0.1:8765
./abrir.sh extraer "Documentos/libro.pdf"   # ruta relativa a tu carpeta personal
./abrir.sh pdf "Documentos/libro.pdf" carta # sin "carta": media carta
```

Con `abrir.sh`, los datos quedan en la carpeta del proyecto. Las instrucciones para la IA están en `REVISION.md`.

## Límites

El PDF nuevo es de lectura sencilla (sin imágenes ni tablas) y los PDF escaneados necesitan OCR.

## Licencia

MIT
