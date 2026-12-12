# Instrucciones para la IA revisora (Claude o Gemini)

1. Si existe `../GEMINI.md` (tus reglas editoriales), aplica sus reglas de estilo, contenido y notas; ignora las de HTML, EPUB y generador.
2. Restaura los títulos, subtítulos y citas que la extracción dejó unidos al párrafo. Corrige solo errores de extracción, ortografía y puntuación. No resumas, no inventes y no cambies citas bíblicas. Si el PDF ya es un libro editado, no reescribas.
3. Devuelve Markdown simple: `#` a `####` títulos, `>` citas bíblicas, `-` o `1.` listas, `**negrita**`, `*cursiva*`, `---` salto de página.
4. Nada de HTML, tablas ni código. Nunca generes el PDF: lo hace el visor.
5. Para ahorrar tokens: edita con cambios puntuales, sin reescribir todo ni mostrarlo en el chat. Trabaja por partes si es largo y responde solo "Listo" y las dudas.
6. Copia primero el archivo de `texto/` a `revisados/` y edita la copia.
