//! Cambios escritos sobre el PDF conservando su diseño: la IA los describe en `cambios.json`
//! y aquí se dibujan con Typst encima de las páginas originales.
use crate::{cadena, herramienta, R};
use regex::Regex;
use serde_json::Value;
use std::fs;
use std::path::Path;

struct Palabra {
    x0: f64,
    y0: f64,
    x1: f64,
    y1: f64,
    t: String,
}

struct Pagina {
    ancho: f64,
    alto: f64,
    lineas: Vec<Vec<Palabra>>,
    /// Índice de la primera línea de cada párrafo.
    bloques: Vec<usize>,
}

fn paginas(pdf: &Path) -> R<Vec<Pagina>> {
    let r = herramienta("pdftotext").args(["-enc", "UTF-8", "-bbox-layout"]).arg(pdf).arg("-").output()?;
    if !r.status.success() {
        return Err(format!("pdftotext falló ({})", r.status).into());
    }
    let marca = Regex::new(
        r#"<page width="([\d.]+)" height="([\d.]+)">|<block |<line |<word xMin="([\d.-]+)" yMin="([\d.-]+)" xMax="([\d.-]+)" yMax="([\d.-]+)">([^<]*)</word>"#,
    )?;
    let mut out: Vec<Pagina> = Vec::new();
    for c in marca.captures_iter(&String::from_utf8_lossy(&r.stdout)) {
        let n = |i: usize| c[i].parse::<f64>().unwrap_or(0.0);
        if c.get(1).is_some() {
            out.push(Pagina { ancho: n(1), alto: n(2), lineas: Vec::new(), bloques: Vec::new() });
        } else if let Some(p) = out.last_mut() {
            if c[0].starts_with("<block") {
                p.bloques.push(p.lineas.len());
            } else if c.get(3).is_none() {
                p.lineas.push(Vec::new());
            } else if let Some(l) = p.lineas.last_mut() {
                let t = c[7].replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&amp;", "&");
                l.push(Palabra { x0: n(3), y0: n(4), x1: n(5), y1: n(6), t });
            }
        }
    }
    Ok(out)
}

fn unir(l: &[Palabra]) -> String {
    l.iter().map(|p| p.t.as_str()).collect::<Vec<_>>().join(" ")
}

/// Texto del PDF con su posición, para que la IA lo lea gastando poco.
pub fn mapa(pdf: &Path) -> R<String> {
    let mut s = String::from("Coordenadas en puntos desde la esquina superior izquierda: [x y ancho alto]\n");
    for (i, p) in paginas(pdf)?.iter().enumerate() {
        s += &format!("\n## Página {} ({:.0}×{:.0})\n", i + 1, p.ancho, p.alto);
        for l in p.lineas.iter().filter(|l| !l.is_empty()) {
            let (a, z) = (&l[0], &l[l.len() - 1]);
            s += &format!("[{:.0} {:.0} {:.0} {:.0}] {}\n", a.x0, a.y0, z.x1 - a.x0, a.y1 - a.y0, unir(l));
        }
    }
    Ok(s)
}

fn color(v: &Value, defecto: &str) -> String {
    let c = v.as_str().filter(|c| c.len() == 7 && c.starts_with('#') && c[1..].chars().all(|x| x.is_ascii_hexdigit()));
    format!("rgb(\"{}\")", c.unwrap_or(defecto))
}

/// Color de fondo (el más repetido) y de letra (el que más contrasta) de una zona de la página.
fn colores(pdf: &Path, pagina: usize, x: f64, y: f64, ancho: f64, alto: f64) -> Option<(String, String)> {
    let px = |v: f64| ((v * 2.0).round().max(0.0) as u32).to_string(); // 144 puntos por pulgada
    let n = pagina.to_string();
    let r = herramienta("pdftoppm")
        .args(["-r", "144", "-f", &n, "-l", &n, "-singlefile"])
        .args(["-x", &px(x), "-y", &px(y), "-W", &px(ancho.max(1.0)), "-H", &px(alto.max(1.0))])
        .arg(pdf)
        .output()
        .ok()?;
    // Imagen PPM: tres líneas de cabecera y después los píxeles RGB.
    let inicio = r.stdout.iter().enumerate().filter(|(_, &b)| b == b'\n').nth(2)?.0 + 1;
    let mut veces = std::collections::HashMap::new();
    for p in r.stdout[inicio..].chunks_exact(3) {
        *veces.entry([p[0], p[1], p[2]]).or_insert(0usize) += 1;
    }
    let fondo = *veces.iter().max_by_key(|(_, &n)| n)?.0;
    let distancia = |c: &[u8; 3]| c.iter().zip(fondo).map(|(&a, b)| (i32::from(a) - i32::from(b)).pow(2)).sum::<i32>();
    let tinta = *veces.keys().max_by_key(|c| distancia(c))?;
    let hex = |c: [u8; 3]| format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2]);
    let tinta = if distancia(&tinta) < 2000 { "#000000".into() } else { hex(tinta) };
    Some((hex(fondo), tinta))
}

fn rect(x: f64, y: f64, ancho: f64, alto: f64, relleno: &str) -> String {
    format!("place(top + left, dx: {x:.2}pt, dy: {y:.2}pt, rect(width: {ancho:.2}pt, height: {alto:.2}pt, fill: {relleno}, stroke: none))\n")
}

fn estilo(op: &Value, tam: f64, tinta: &str) -> String {
    let fuente = match op["fuente"].as_str() {
        Some("sans") => r#"("Liberation Sans", "Arial", "Helvetica", "Libertinus Serif")"#,
        Some("mono") => r#""DejaVu Sans Mono""#,
        _ => r#""Libertinus Serif""#,
    };
    let peso = if op["negrita"] == true { ", weight: \"bold\"" } else { "" };
    format!("size: {tam:.2}pt, font: {fuente}, fill: {}{peso}, top-edge: \"ascender\", bottom-edge: \"descender\"", color(&op["color"], tinta))
}

/// Dibuja un cambio en una página. Devuelve cuántas veces se aplicó.
fn dibujar(op: &Value, p: &Pagina, base: &Path, pagina: usize, out: &mut String) -> usize {
    let num = |k: &str| op[k].as_f64();
    let tipo = op["tipo"].as_str().unwrap_or("");
    let fondo = color(&op["fondo"], "#ffffff");
    match tipo {
        "texto" => {
            let (Some(x), Some(y), Some(t)) = (num("x"), num("y"), op["texto"].as_str()) else { return 0 };
            let ancho = num("ancho").unwrap_or(p.ancho - x - 20.0).max(10.0);
            *out += &format!(
                "place(top + left, dx: {x:.2}pt, dy: {y:.2}pt, block(width: {ancho:.2}pt, text({}, {})))\n",
                estilo(op, num("tam").unwrap_or(12.0), "#000000"),
                cadena(t)
            );
            1
        }
        "tapar" => {
            let (Some(x), Some(y), Some(a), Some(h)) = (num("x"), num("y"), num("ancho"), num("alto")) else { return 0 };
            *out += &rect(x, y, a, h, &fondo);
            1
        }
        "reemplazar" | "resaltar" => {
            let buscar = op["buscar"].as_str().unwrap_or("").split_whitespace().collect::<Vec<_>>().join(" ");
            if buscar.is_empty() {
                return 0;
            }
            let margen = p.lineas.iter().flatten().map(|w| w.x1).fold(0.0, f64::max);
            let mut veces = 0;
            for l in &p.lineas {
                let linea = unir(l);
                let Some(inicio) = linea.find(&buscar) else { continue };
                let fin = inicio + buscar.len();
                // Palabras que toca la coincidencia y sus límites dentro de la línea.
                let mut pos = 0;
                let (mut primera, mut ultima, mut desde, mut hasta) = (None, 0, 0, 0);
                for (i, w) in l.iter().enumerate() {
                    let cierre = pos + w.t.len();
                    if cierre > inicio && pos < fin {
                        if primera.is_none() {
                            primera = Some(i);
                            desde = pos;
                        }
                        ultima = i;
                        hasta = cierre;
                    }
                    pos = cierre + 1;
                }
                let Some(primera) = primera else { continue };
                let (a, z) = (&l[primera], &l[ultima]);
                let (y, alto) = (a.y0, a.y1 - a.y0);
                veces += 1;
                if tipo == "resaltar" {
                    *out += &rect(a.x0, y, z.x1 - a.x0, alto, &format!("{}.transparentize(55%)", color(&op["color"], "#ffe000")));
                    continue;
                }
                let nuevo = format!("{}{}{}", &linea[desde..inicio], op["nuevo"].as_str().unwrap_or(""), &linea[fin..hasta]);
                let resto = unir(&l[ultima + 1..]);
                let entera = if resto.is_empty() { nuevo.clone() } else { format!("{nuevo} {resto}") };
                let fin_linea = l[l.len() - 1].x1;
                let ancho = z.x1 - a.x0;
                let cola = fin_linea - a.x0;
                let libre = (margen.max(fin_linea) - a.x0).max(ancho);
                let (detras, tinta) = colores(base, pagina, a.x0, y, ancho, alto).unwrap_or(("#ffffff".into(), "#000000".into()));
                let fondo = color(&op["fondo"], &detras);
                let est = estilo(op, num("tam").unwrap_or(alto * 0.86), &tinta);
                // Si cabe en el hueco se escribe solo ahí; si no, se rehace el resto de la línea.
                *out += &format!(
                    "context {{\n let corto = text({est}, {})\n if measure(corto).width <= {:.2}pt {{\n {} place(top + left, dx: {:.2}pt, dy: {y:.2}pt, corto)\n }} else {{\n let largo = text({est}, {})\n let w = measure(largo).width\n {} place(top + left, dx: {:.2}pt, dy: {y:.2}pt, if w > {libre:.2}pt {{ scale(x: {libre:.2}pt / w * 100%, origin: left, reflow: false, largo) }} else {{ largo }})\n }}\n}}\n",
                    cadena(&nuevo),
                    ancho * 1.06 + 1.0,
                    rect(a.x0 - 0.5, y - 0.5, ancho + 1.0, alto + 1.0, &fondo),
                    a.x0,
                    cadena(&entera),
                    rect(a.x0 - 0.5, y - 0.5, cola + 1.0, alto + 1.0, &fondo),
                    a.x0,
                );
            }
            veces
        }
        _ => 0,
    }
}

/// Aplica la lista de cambios sobre `base` y escribe `destino`. Devuelve los que no se encontraron.
pub fn aplicar(base: &Path, cambios: &str, destino: &Path) -> R<Vec<String>> {
    let ops: Vec<Value> = serde_json::from_str(cambios).map_err(|e| format!("cambios.json no es válido: {e}"))?;
    let pags = paginas(base)?;
    let tmp = destino.with_extension("trabajo");
    fs::create_dir_all(&tmp)?;
    fs::copy(base, tmp.join("base.pdf"))?;
    let mut veces = vec![0; ops.len()];
    let mut typ = String::new();
    for (i, p) in pags.iter().enumerate() {
        typ += &format!(
            "#page(width: {:.3}pt, height: {:.3}pt, margin: 0pt)[#image(\"base.pdf\", page: {}, width: 100%, height: 100%)\n#{{\n",
            p.ancho,
            p.alto,
            i + 1
        );
        for (j, op) in ops.iter().enumerate() {
            if op["pagina"].as_u64().is_none_or(|n| n == 0 || n == i as u64 + 1) {
                veces[j] += dibujar(op, p, base, i + 1, &mut typ);
            }
        }
        typ += "}]\n";
    }
    fs::write(tmp.join("doc.typ"), typ)?;
    let r = herramienta("typst").arg("compile").arg(tmp.join("doc.typ")).arg(tmp.join("salida.pdf")).output()?;
    if !r.status.success() {
        let detalle: String = String::from_utf8_lossy(&r.stderr).chars().take(400).collect();
        return Err(format!("typst falló: {detalle}").into());
    }
    fs::rename(tmp.join("salida.pdf"), destino)?;
    fs::remove_dir_all(&tmp)?;
    Ok(ops
        .iter()
        .zip(veces)
        .filter(|(_, n)| *n == 0)
        .map(|(o, _)| o["buscar"].as_str().or(o["texto"].as_str()).unwrap_or("un cambio").to_string())
        .collect())
}

/// Párrafos de una página que contienen letras: (líneas, texto).
fn parrafos(p: &Pagina) -> Vec<(&[Vec<Palabra>], String)> {
    (0..p.bloques.len())
        .filter_map(|i| {
            let fin = p.bloques.get(i + 1).copied().unwrap_or(p.lineas.len());
            let lineas = &p.lineas[p.bloques[i]..fin];
            let mut texto = String::new();
            for l in lineas.iter().filter(|l| !l.is_empty()) {
                if texto.ends_with('-') {
                    texto.pop();
                } else if !texto.is_empty() {
                    texto.push(' ');
                }
                texto += &unir(l);
            }
            texto.chars().any(char::is_alphabetic).then_some((lineas, texto))
        })
        .collect()
}

pub fn bloques(pdf: &Path, n: u32) -> R<Vec<String>> {
    let pags = paginas(pdf)?;
    let p = pags.get((n as usize).wrapping_sub(1)).ok_or("Página fuera de rango")?;
    Ok(parrafos(p).into_iter().map(|x| x.1).collect())
}

/// Escribe en `destino` la página `n` con cada párrafo reemplazado por su traducción.
pub fn traducida(pdf: &Path, n: u32, textos: &[String], destino: &Path) -> R<()> {
    let pags = paginas(pdf)?;
    let p = pags.get((n as usize).wrapping_sub(1)).ok_or("Página fuera de rango")?;
    let mut typ = format!(
        "#set par(leading: 0.2em)\n#page(width: {:.3}pt, height: {:.3}pt, margin: 0pt)[#image(\"base.pdf\", page: {n}, width: 100%, height: 100%)\n#{{\n",
        p.ancho, p.alto
    );
    let margen = p.lineas.iter().flatten().map(|w| w.x1).fold(0.0, f64::max);
    for ((lineas, _), nuevo) in parrafos(p).into_iter().zip(textos) {
        let lineas: Vec<&Vec<Palabra>> = lineas.iter().filter(|l| !l.is_empty()).collect();
        let palabras = || lineas.iter().flat_map(|l| l.iter());
        let x = palabras().map(|w| w.x0).fold(f64::MAX, f64::min);
        let y = palabras().map(|w| w.y0).fold(f64::MAX, f64::min);
        let derecha = palabras().map(|w| w.x1).fold(0.0, f64::max);
        let abajo = palabras().map(|w| w.y1).fold(0.0, f64::max);
        let alto_linea = lineas[0].iter().map(|w| w.y1 - w.y0).fold(0.0, f64::max);
        let (fondo, tinta) = colores(pdf, n as usize, x, y, derecha - x, abajo - y).unwrap_or(("#ffffff".into(), "#000000".into()));
        for l in &lineas {
            let (a, z) = (&l[0], &l[l.len() - 1]);
            typ += &rect(a.x0 - 0.5, a.y0 - 0.5, z.x1 - a.x0 + 1.0, a.y1 - a.y0 + 1.0, &format!("rgb(\"{fondo}\")"));
        }
        // Un título centrado se mantiene centrado; una línea suelta puede usar hasta el margen.
        let centrado = lineas.len() == 1 && ((x + derecha) / 2.0 - p.ancho / 2.0).abs() < p.ancho * 0.03;
        let (izquierda, ancho) = if centrado {
            (p.ancho * 0.05, p.ancho * 0.9)
        } else if lineas.len() == 1 {
            (x, (margen.max(derecha) - x).max(derecha - x))
        } else {
            (x, derecha - x + 2.0)
        };
        let alineado = if centrado { "center" } else { "left" };
        // Se achica la letra hasta que la traducción quepa en el espacio del original.
        typ += &format!(
            "context {{\n let armar(s) = block(width: {ancho:.2}pt, align({alineado}, text(size: s, font: \"Libertinus Serif\", fill: rgb(\"{tinta}\"), top-edge: \"ascender\", bottom-edge: \"descender\", {})))\n let s = {:.2}pt\n while s > 4pt and measure(armar(s)).height > {:.2}pt {{ s -= 0.25pt }}\n place(top + left, dx: {izquierda:.2}pt, dy: {y:.2}pt, armar(s))\n}}\n",
            cadena(nuevo),
            alto_linea * 0.86,
            (abajo - y) * 1.12 + 1.0,
        );
    }
    typ += "}]\n";
    let tmp = destino.with_extension("trabajo");
    fs::create_dir_all(&tmp)?;
    fs::copy(pdf, tmp.join("base.pdf"))?;
    fs::write(tmp.join("doc.typ"), typ)?;
    let r = herramienta("typst").arg("compile").arg(tmp.join("doc.typ")).arg(tmp.join("salida.pdf")).output()?;
    if !r.status.success() {
        return Err(format!("typst falló: {}", String::from_utf8_lossy(&r.stderr).chars().take(400).collect::<String>()).into());
    }
    fs::rename(tmp.join("salida.pdf"), destino)?;
    fs::remove_dir_all(&tmp)?;
    Ok(())
}
