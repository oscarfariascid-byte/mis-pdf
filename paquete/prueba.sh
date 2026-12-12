#!/bin/sh
# Prueba de humo del programa empaquetado: PDF -> texto -> PDF -> número de páginas.
set -eu
APP="$1"; TYPST="$2"
T="${RUNNER_TEMP:-/tmp}/prueba"; mkdir -p "$T"
export VISOR_DATOS="$T/datos"
printf '= Prueba\n\nEste párrafo tiene acentos y suficiente texto para que la extracción funcione bien.\n' > "$T/in.typ"
"$TYPST" compile "$T/in.typ" "$T/Álgebra prueba.pdf"
"$APP" extraer "$T/Álgebra prueba.pdf"
grep -q "suficiente texto" "$VISOR_DATOS"/texto/*.md
"$APP" pdf "$T/Álgebra prueba.pdf"
test -s "$(ls "$VISOR_DATOS"/salida/*.pdf)"
echo "Prueba correcta"
