#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
//! Visor local de PDF del ministerio: PDF -> texto -> revisión IA -> PDF.
//! La edición de páginas ocurre en el navegador (pdf-lib); aquí solo se guardan copias.
//! Sin argumentos abre la web; también: `visor_pdf extraer|pdf <ruta relativa a HOME> [carta]`
mod actualizar;

mod chat;
mod directo;
mod modelos;
#[cfg(feature = "ventana")]
mod ventana;
mod traducir;

use percent_encoding::percent_decode_str;
use regex::Regex;
use serde_json::{json, Value};
use std::collections::hash_map::DefaultHasher;
use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::UNIX_EPOCH;
use std::sync::{Arc, Mutex};
use std::{env, fs, thread};
use tiny_http::{Header, Method, Request, Response, Server};

type R<T> = Result<T, Box<dyn std::error::Error>>;

const REVISION: &str = include_str!("../REVISION.md");
const INDEX: &str = include_str!("../index.html");
const EDITOR: &str = include_str!("../editor.js");
const PDFLIB: &str = include_str!("../vendor/pdf-lib.js");
const NOVEDADES: &str = include_str!("../CHANGELOG.md");
const OMITIR: [&str; 6] = ["node_modules", "target", "build", "__pycache__", "AppData", "$RECYCLE.BIN"];
static LISTA: Mutex<Vec<String>> = Mutex::new(Vec::new());
const PUERTO: u16 = 8765;
const MAX_PDF: u64 = 300_000_000;

fn puerto() -> u16 {
    env::var("VISOR_PUERTO").ok().and_then(|p| p.parse().ok()).unwrap_or(PUERTO)
}

fn home() -> PathBuf {
    dirs::home_dir().expect("no se encontró tu carpeta personal")
}

/// Donde se guardan texto/, revisados/ y salida/.
fn datos() -> PathBuf {
    env::var_os("VISOR_DATOS")
        .map(PathBuf::from)
        .unwrap_or_else(|| dirs::document_dir().unwrap_or_else(home).join("Mis PDF"))
}

/// Carpetas que se recorren: las de `carpetas.txt`, o tu carpeta personal y los demás discos.
fn carpetas() -> Vec<PathBuf> {
    let h = home();
    if let Ok(lista) = fs::read_to_string(datos().join("carpetas.txt")) {
        return lista.lines().map(str::trim).filter(|l| !l.is_empty()).map(|l| h.join(l)).collect();
    }
    let mut c = vec![h];
    if cfg!(windows) {
        c.extend(('D'..='Z').map(|d| PathBuf::from(format!("{d}:\\"))).filter(|p| p.is_dir()));
    } else {
        let usuario = env::var("USER").unwrap_or_default();
        let montajes = if cfg!(target_os = "macos") {
            vec!["/Volumes".to_string()]
        } else {
            vec![format!("/media/{usuario}"), format!("/run/media/{usuario}"), "/mnt".to_string()]
        };
        for m in montajes {
            for e in fs::read_dir(m).into_iter().flatten().flatten() {
                if e.file_type().is_ok_and(|t| t.is_dir()) {
                    c.push(e.path());
                }
            }
        }
    }
    c
}

/// Usa la herramienta incluida en el instalador; si no está, la del sistema.
fn herramienta(nombre: &str) -> Command {
    let archivo = format!("{nombre}{}", env::consts::EXE_SUFFIX);
    let incluida = env::current_exe().ok().and_then(|exe| {
        let dir = exe.parent()?;
        [dir.join("herramientas").join(&archivo), dir.join(&archivo)].into_iter().find(|p| p.is_file())
    });
    comando(incluida.unwrap_or_else(|| PathBuf::from(nombre)))
}

fn comando(programa: impl AsRef<std::ffi::OsStr>) -> Command {
    #[allow(unused_mut)]
    let mut c = Command::new(programa);
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut c, 0x0800_0000); // sin ventana negra
    c
}

fn abrir_navegador(url: &str) -> std::io::Result<()> {
    let mut c = if cfg!(windows) {
        let mut c = comando("cmd");
        c.args(["/C", "start", "", url]);
        c
    } else {
        let mut c = comando(if cfg!(target_os = "macos") { "open" } else { "xdg-open" });
        c.arg(url);
        c
    };
    c.spawn().map(drop)
}

fn recorrer(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entradas) = fs::read_dir(dir) else { return };
    for e in entradas.flatten() {
        let nombre = e.file_name().to_string_lossy().into_owned();
        let biblioteca_mac = cfg!(target_os = "macos") && nombre == "Library";
        if nombre.starts_with('.') || biblioteca_mac || OMITIR.contains(&nombre.as_str()) {
            continue;
        }
        let Ok(tipo) = e.file_type() else { continue }; // no sigue enlaces simbólicos
        let p = e.path();
        if p == datos() {
            continue;
        }
        if tipo.is_dir() {
            recorrer(&p, out);
        } else if tipo.is_file() && p.extension().is_some_and(|x| x.eq_ignore_ascii_case("pdf")) {
            out.push(p);
        }
    }
}

/// Rutas de los PDF, relativas a HOME.
fn listar() -> Vec<String> {
    let h = home();
    let mut todos = Vec::new();
    for c in carpetas() {
        recorrer(&c, &mut todos);
    }
    let mut rels: Vec<String> = todos
        .iter()
        .filter_map(|p| p.strip_prefix(&h).unwrap_or(p).to_str().map(String::from))
        .collect();
    rels.sort();
    rels.dedup();
    *LISTA.lock().unwrap() = rels.clone();
    rels
}

fn nombre(rel: &str) -> String {
    let sin_ext = Path::new(rel).with_extension("");
    let re = Regex::new(r"[^\w\-]+").unwrap();
    let n = re.replace_all(&sin_ext.to_string_lossy(), "_").trim_matches('_').to_string();
    if n.len() <= 200 {
        return n;
    }
    // Rutas muy largas: el final del nombre más una huella para que no se repita.
    let mut h = DefaultHasher::new();
    rel.hash(&mut h);
    let mut i = n.len() - 180;
    while !n.is_char_boundary(i) {
        i += 1;
    }
    format!("{}_{:016x}", &n[i..], h.finish())
}

fn archivo(carpeta: &str, rel: &str, ext: &str) -> PathBuf {
    datos().join(carpeta).join(format!("{}.{ext}", nombre(rel)))
}

fn fuente(rel: &str) -> Option<PathBuf> {
    ["revisados", "texto"].iter().map(|c| archivo(c, rel, "md")).find(|p| p.exists())
}

fn ficha(rel: &str) -> R<Value> {
    let p = Path::new(rel);
    let m = fs::metadata(home().join(rel))?;
    Ok(json!({
        "ruta": rel,
        "carpeta": home().join(rel).parent().map(|x| x.to_string_lossy().into_owned()),
        "titulo": p.file_stem().map(|x| x.to_string_lossy()),
        "mb": (m.len() as f64 / 1e5).round() / 10.0,
        "fecha": m.modified()?.duration_since(UNIX_EPOCH)?.as_secs(),
        "texto": archivo("texto", rel, "md").exists(),
        "revisado": archivo("revisados", rel, "md").exists(),
        "salida": archivo("salida", rel, "pdf").exists(),
        "editado": archivo("editados", rel, "pdf").exists(),
    }))
}

/// Une líneas cortadas y quita números de página y encabezados repetidos.
fn limpiar(crudo: &str) -> String {
    let paginas: Vec<Vec<&str>> =
        crudo.split('\x0c').map(|p| p.lines().map(str::trim).collect()).collect();
    let mut veces: HashMap<&str, usize> = HashMap::new();
    for pag in &paginas {
        let llenas: Vec<&str> = pag.iter().copied().filter(|l| !l.is_empty()).collect();
        let bordes: HashSet<&str> =
            llenas.iter().take(2).chain(llenas.iter().rev().take(2)).copied().collect();
        for l in bordes {
            *veces.entry(l).or_default() += 1;
        }
    }
    let minimo = (paginas.len() as f64 * 0.3).max(3.0);
    let numero = Regex::new(r"^[-–—\s]*\d{1,4}[-–—\s]*$").unwrap();
    let mut parrafos: Vec<String> = Vec::new();
    let mut actual = String::new();
    for l in paginas.iter().flatten().copied() {
        if veces.get(l).is_some_and(|&v| v as f64 > minimo) || numero.is_match(l) {
            continue;
        }
        if l.is_empty() {
            if actual.ends_with(['.', ':', '?', '!', '»', '"', '”']) {
                parrafos.push(std::mem::take(&mut actual));
            }
        } else if actual.ends_with('-') && l.starts_with(char::is_lowercase) {
            actual.pop();
            actual.push_str(l);
        } else {
            if !actual.is_empty() {
                actual.push(' ');
            }
            actual.push_str(l);
        }
    }
    if !actual.is_empty() {
        parrafos.push(actual);
    }
    parrafos.join("\n\n") + "\n"
}

fn extraer(rel: &str) -> R<()> {
    let r = herramienta("pdftotext")
        .args(["-enc", "UTF-8"])
        .arg(home().join(rel))
        .arg("-")
        .output()?;
    if !r.status.success() {
        return Err(format!("pdftotext falló ({}): {}", r.status, String::from_utf8_lossy(&r.stderr)).into());
    }
    let crudo = String::from_utf8_lossy(&r.stdout);
    if crudo.trim().chars().count() < 50 {
        return Err("El PDF no tiene texto (parece escaneado); necesita OCR.".into());
    }
    let titulo = Path::new(rel).file_stem().unwrap_or_default().to_string_lossy();
    let destino = archivo("texto", rel, "md");
    fs::create_dir_all(destino.parent().unwrap())?;
    fs::write(destino, format!("# {titulo}\n\n{}", limpiar(&crudo)))?;
    Ok(())
}

fn cadena(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}

/// **negrita** y *cursiva*; todo lo demás va como texto literal.
fn linea_typ(s: &str) -> String {
    let re = Regex::new(r"\*\*(.+?)\*\*|\*([^*\s][^*]*?)\*").unwrap();
    let mut out = String::new();
    let mut fin = 0;
    let literal = |out: &mut String, t: &str| {
        if !t.is_empty() {
            out.push_str(&format!("#{};", cadena(t)));
        }
    };
    for c in re.captures_iter(s) {
        let todo = c.get(0).unwrap();
        literal(&mut out, &s[fin..todo.start()]);
        match c.get(1) {
            Some(n) => out.push_str(&format!("#strong({});", cadena(n.as_str()))),
            None => out.push_str(&format!("#emph({});", cadena(&c[2]))),
        }
        fin = todo.end();
    }
    literal(&mut out, &s[fin..]);
    out
}

fn md_a_typ(md: &str) -> String {
    let titulo = Regex::new(r"^(#{1,4})\s+(.*)").unwrap();
    let item = Regex::new(r"^([-*]|\d+\.)\s+(.*)").unwrap();
    let mut bloques: Vec<String> = Vec::new();
    let (mut sueltas, mut cita): (Vec<&str>, Vec<&str>) = (Vec::new(), Vec::new());
    // La línea vacía final cierra lo que quede pendiente.
    for l in md.lines().map(str::trim).chain([""]) {
        let es_cita = l.starts_with('>');
        let especial = l.is_empty()
            || es_cita
            || l == "---"
            || titulo.is_match(l)
            || item.is_match(l);
        if especial && !sueltas.is_empty() {
            bloques.push(linea_typ(&sueltas.join(" ")));
            sueltas.clear();
        }
        if !es_cita && !cita.is_empty() {
            bloques.push(format!("#quote(block: true)[{}]", linea_typ(&cita.join(" "))));
            cita.clear();
        }
        if es_cita {
            cita.push(l.trim_start_matches(['>', ' ']));
        } else if let Some(c) = titulo.captures(l) {
            bloques.push(format!("#heading(level: {})[{}]", c[1].len(), linea_typ(&c[2])));
        } else if let Some(c) = item.captures(l) {
            let f = if c[1].starts_with(|x: char| x.is_ascii_digit()) { "enum" } else { "list" };
            bloques.push(format!("#{f}([{}])", linea_typ(&c[2])));
        } else if l == "---" {
            bloques.push("#pagebreak(weak: true)".into());
        } else if !l.is_empty() {
            sueltas.push(l);
        }
    }
    bloques.join("\n\n")
}

fn generar(rel: &str, formato: &str) -> R<()> {
    let md = fs::read_to_string(fuente(rel).ok_or("Primero extrae el texto.")?)?;
    let (ancho, alto, cuerpo) = match formato {
        "carta" => ("8.5in", "11in", "12pt"),
        _ => ("5.5in", "8.5in", "13pt"),
    };
    let cab = format!(
        r#"#set page(width: {ancho}, height: {alto}, margin: (x: 1.6cm, y: 1.8cm), numbering: "1")
#set text(font: "Libertinus Serif", size: {cuerpo}, lang: "es")
#set par(justify: true, leading: 0.7em, spacing: 1.1em)
#show heading: set block(above: 1.4em, below: 0.9em)
#show quote: set pad(x: 0.8em)
"#
    );
    let pdf = archivo("salida", rel, "pdf");
    fs::create_dir_all(pdf.parent().unwrap())?;
    let typ = pdf.with_extension("typ");
    fs::write(&typ, cab + &md_a_typ(&md))?;
    let r = herramienta("typst").arg("compile").arg(&typ).arg(&pdf).output()?;
    fs::remove_file(&typ)?;
    if !r.status.success() {
        let detalle: String = String::from_utf8_lossy(&r.stderr).chars().take(500).collect();
        return Err(format!("typst falló ({}): {detalle}", r.status).into());
    }
    Ok(())
}

fn valida(ruta: &str) -> R<&str> {
    // Usa la última búsqueda para no recorrer el disco en cada página.
    let conocida = LISTA.lock().unwrap().iter().any(|r| r == ruta);
    if conocida || listar().iter().any(|r| r == ruta) {
        Ok(ruta)
    } else {
        Err("Archivo no permitido".into())
    }
}

fn cabecera<'a>(req: &'a Request, nombre: &'static str) -> Option<&'a str> {
    req.headers().iter().find(|h| h.field.equiv(nombre)).map(|h| h.value.as_str())
}

fn num_paginas(pdf: &Path) -> R<u32> {
    let r = herramienta("pdfinfo").arg(pdf).output()?;
    String::from_utf8_lossy(&r.stdout)
        .lines()
        .find_map(|l| l.strip_prefix("Pages:")?.trim().parse().ok())
        .ok_or_else(|| "No se pudo leer el PDF".into())
}

/// Una página como PNG, para el lector tipo libro.
fn pagina(pdf: &Path, n: u32, ancho: u32) -> R<Vec<u8>> {
    let n = n.to_string();
    let lado = ancho.clamp(100, 2400).to_string();
    let r = herramienta("pdftoppm")
        .args(["-png", "-singlefile", "-cropbox", "-scale-to", &lado, "-f", &n, "-l", &n])
        .arg(pdf)
        .output()?;
    if !r.status.success() || r.stdout.is_empty() {
        return Err("No se pudo mostrar la página".into());
    }
    Ok(r.stdout)
}

/// ¿La imagen PGM (grises) tiene algo más que una hoja en blanco o un número de página?
fn tiene_contenido(pgm: &[u8]) -> bool {
    // Cabecera: "P5\n<ancho> <alto>\n255\n"
    let pixeles = pgm.splitn(4, |&b| b == b'\n').nth(3).unwrap_or_default();
    let oscuros = pixeles.iter().filter(|&&p| p < 230).count();
    oscuros * 1000 > pixeles.len() * 2
}

/// Primera página con contenido (revisa las 12 primeras).
fn primera_con_contenido(pdf: &Path) -> u32 {
    for n in 1..=12 {
        let n_txt = n.to_string();
        let r = herramienta("pdftoppm")
            .args(["-gray", "-singlefile", "-cropbox", "-scale-to", "200", "-f", &n_txt, "-l", &n_txt])
            .arg(pdf)
            .output();
        match r {
            Ok(r) if r.status.success() && !r.stdout.is_empty() => {
                if tiene_contenido(&r.stdout) {
                    return n;
                }
            }
            _ => break,
        }
    }
    1
}

/// Miniatura de la biblioteca, guardada en disco hasta que el PDF cambie.
fn miniatura(rel: &str) -> R<Vec<u8>> {
    let pdf = home().join(rel);
    let cache = archivo("miniaturas", rel, "png");
    let fecha = |p: &Path| fs::metadata(p).and_then(|m| m.modified()).ok();
    if fecha(&cache).is_some_and(|c| Some(c) > fecha(&pdf)) {
        return Ok(fs::read(cache)?);
    }
    let png = pagina(&pdf, primera_con_contenido(&pdf), 420)?;
    fs::create_dir_all(cache.parent().unwrap())?;
    fs::write(cache, &png)?;
    Ok(png)
}

/// El PDF que pide la página: 0 original, 1 nuevo (texto), 2 editado, 3 borrador del editor.
fn version(rel: &str, cual: Option<&str>) -> PathBuf {
    match cual {
        Some("1") => archivo("salida", rel, "pdf"),
        Some("2") => archivo("editados", rel, "pdf"),
        Some("3") => archivo("borradores", rel, "pdf"),
        _ => home().join(rel),
    }
}

/// Busca dentro del texto ya extraído o revisado.
fn buscar(q: &str) -> Vec<Value> {
    let q = q.trim().to_lowercase();
    if q.chars().count() < 3 {
        return Vec::new();
    }
    let lista = LISTA.lock().unwrap().clone();
    let mut hallados = Vec::new();
    for rel in lista {
        let Some(texto) = fuente(&rel).and_then(|p| fs::read_to_string(p).ok()) else { continue };
        let Some(linea) = texto.lines().find(|l| l.to_lowercase().contains(&q)) else { continue };
        let bajo = linea.to_lowercase();
        let desde = bajo[..bajo.find(&q).unwrap_or(0)].chars().count().saturating_sub(60);
        let trozo: String = linea.chars().skip(desde).take(160).collect();
        hallados.push(json!({"ruta": rel, "trozo": trozo}));
        if hallados.len() == 40 {
            break;
        }
    }
    hallados
}

fn parametros(query: &str) -> HashMap<&str, &str> {
    query.split('&').filter_map(|p| p.split_once('=')).collect()
}

fn ruta_de(params: &HashMap<&str, &str>) -> R<String> {
    Ok(percent_decode_str(params.get("ruta").ok_or("Falta la ruta")?).decode_utf8()?.into_owned())
}

/// Devuelve (tipo de contenido, cuerpo).
fn atender(req: &mut Request) -> R<(&'static str, Vec<u8>)> {
    const JSON: &str = "application/json";
    let url = req.url().to_string();
    let (path, query) = url.split_once('?').unwrap_or((&url, ""));
    let params = parametros(query);
    // PDF del editor: se guarda como copia, nunca sobre el original.
    if *req.method() == Method::Post && (path == "/borrador" || path == "/editado") {
        if cabecera(req, "Content-Type") != Some("application/pdf") {
            return Err("Petición no válida".into());
        }
        let ruta = ruta_de(&params)?;
        let rel = valida(&ruta)?;
        let mut datos_pdf = Vec::new();
        req.as_reader().take(MAX_PDF + 1).read_to_end(&mut datos_pdf)?;
        if datos_pdf.len() as u64 > MAX_PDF || !datos_pdf.starts_with(b"%PDF") {
            return Err("El archivo no es un PDF válido o supera 300 MB".into());
        }
        let destino = version(rel, Some(if path == "/editado" { "2" } else { "3" }));
        fs::create_dir_all(destino.parent().unwrap())?;
        fs::write(&destino, datos_pdf)?;
        return Ok((JSON, json!({"archivo": destino.to_string_lossy()}).to_string().into_bytes()));
    }
    if *req.method() == Method::Post {
        if cabecera(req, "Content-Type") != Some(JSON) {
            return Err("Petición no válida".into());
        }
        let mut cuerpo = String::new();
        req.as_reader().take(20_000_000).read_to_string(&mut cuerpo)?;
        let d: Value = serde_json::from_str(&cuerpo)?;
        if path == "/salir" || path == "/actualizar" {
            if path == "/actualizar" {
                actualizar::instalar()?;
            }
            thread::spawn(|| {
                thread::sleep(std::time::Duration::from_millis(500));
                std::process::exit(0);
            });
            return Ok((JSON, b"{}".to_vec()));
        }
        // El chat puede usarse sin PDF elegido.
        if path == "/chat" && d["ruta"].as_str().unwrap_or("").is_empty() {
            return Ok((JSON, serde_json::to_vec(&chat::conversar(None, &d)?)?));
        }
        let rel = valida(d["ruta"].as_str().unwrap_or(""))?;
        match path {
            "/chat" => return Ok((JSON, serde_json::to_vec(&chat::conversar(Some(rel), &d)?)?)),
            "/traducir" => return Ok((JSON, serde_json::to_vec(&traducir::pagina(rel, &d)?)?)),
            "/memoria" => chat::guardar_memoria(rel, d["texto"].as_str().ok_or("Falta el texto")?)?,
            "/deshacer" => return Ok((JSON, serde_json::to_vec(&chat::deshacer(rel, &d)?)?)),
            "/extraer" => extraer(rel)?,
            "/generar" => generar(rel, d["formato"].as_str().unwrap_or(""))?,
            "/guardar" => {
                let destino = archivo("revisados", rel, "md");
                fs::create_dir_all(destino.parent().unwrap())?;
                fs::write(destino, d["texto"].as_str().ok_or("Falta el texto")?)?;
            }
            _ => return Err("Acción desconocida".into()),
        }
        return Ok((JSON, serde_json::to_vec(&ficha(rel)?)?));
    }
    match path {
        "/" => return Ok(("text/html; charset=utf-8", INDEX.into())),
        "/editor.js" => return Ok(("text/javascript; charset=utf-8", EDITOR.into())),
        "/traducir.js" => return Ok(("text/javascript; charset=utf-8", include_str!("../traducir.js").into())),
        "/bergamot/translator.js" => return Ok(("text/javascript; charset=utf-8", include_str!("../vendor/bergamot/translator.js").into())),
        "/bergamot/worker/translator-worker.js" => return Ok(("text/javascript; charset=utf-8", include_str!("../vendor/bergamot/worker/translator-worker.js").into())),
        "/bergamot/worker/bergamot-translator-worker.js" => return Ok(("text/javascript; charset=utf-8", include_str!("../vendor/bergamot/worker/bergamot-translator-worker.js").into())),
        "/bergamot/worker/bergamot-translator-worker.wasm" => return Ok(("application/wasm", include_bytes!("../vendor/bergamot/worker/bergamot-translator-worker.wasm").to_vec())),
        "/modelo" => {
            let (de, a) = query.split_once('&').ok_or("Faltan los idiomas")?;
            let modelo = modelos::preparar(de.strip_prefix("de=").unwrap_or(""), a.strip_prefix("a=").unwrap_or(""))?;
            return Ok((JSON, serde_json::to_vec(&modelo)?));
        }
        p if p.starts_with("/modelos/") => {
            return Ok(("application/octet-stream", fs::read(modelos::archivo_modelo(&p[9..])?)?));
        }
        "/chat.js" => return Ok(("text/javascript; charset=utf-8", include_str!("../chat.js").into())),
        "/pdf-lib.js" => return Ok(("text/javascript; charset=utf-8", PDFLIB.into())),
        "/novedades" => {
            let v = json!({"version": env!("CARGO_PKG_VERSION"), "notas": NOVEDADES});
            return Ok((JSON, serde_json::to_vec(&v)?));
        }
        "/actualizacion" => return Ok((JSON, serde_json::to_vec(&actualizar::consultar()?)?)),
        "/buscar" => {
            let q = percent_decode_str(params.get("q").unwrap_or(&"")).decode_utf8()?;
            return Ok((JSON, serde_json::to_vec(&buscar(&q))?));
        }
        "/ia" => return Ok((JSON, serde_json::to_vec(&chat::disponibles())?)),
        "/agy/conversaciones" => return Ok((JSON, serde_json::to_vec(&chat::conversaciones())?)),
        "/agy/historial" => {
            let id = query.strip_prefix("id=").ok_or("Falta la conversación")?;
            return Ok((JSON, serde_json::to_vec(&chat::historial(id)?)?));
        }
        "/lista" => {
            let fichas: Vec<Value> = listar().iter().filter_map(|r| ficha(r).ok()).collect();
            return Ok((JSON, serde_json::to_vec(&fichas)?));
        }
        _ => {}
    }
    let ruta = ruta_de(&params)?;
    let rel = valida(&ruta)?;
    let pdf = version(rel, params.get("nuevo").copied());
    match path {
        "/paginas" => Ok((JSON, json!({"total": num_paginas(&pdf)?}).to_string().into_bytes())),
        "/portada" => Ok(("image/png", miniatura(rel)?)),
        "/pagina" => {
            let ancho = params.get("w").and_then(|w| w.parse().ok()).unwrap_or(1400);
            let n: u32 = params.get("n").ok_or("Falta n")?.parse()?;
            // Las páginas traducidas se guardan sueltas, una por archivo.
            let png = match params.get("idioma") {
                Some(codigo) => {
                    let motor = params.get("motor").copied().unwrap_or("normal");
                    pagina(&traducir::ruta(rel, params.get("nuevo").copied(), codigo, motor, n)?, 1, ancho)?
                }
                None => pagina(&pdf, n, ancho)?,
            };
            Ok(("image/png", png))
        }
        "/memoria" => Ok((JSON, serde_json::to_vec(&json!({"texto": chat::leer_memoria(rel)}))?)),
        "/pdf" => Ok(("application/pdf", fs::read(pdf)?)),
        "/texto" => {
            let n = nombre(rel);
            let v = json!({
                "texto": fs::read_to_string(fuente(rel).ok_or("Aún no hay texto")?)?,
                "encargo": format!("Lee {d}/REVISION.md y revisa {d}/texto/{n}.md. \
                    Guarda el resultado en {d}/revisados/{n}.md. No generes PDF.", d = datos().display()),
            });
            Ok((JSON, serde_json::to_vec(&v)?))
        }
        _ => Err("No existe".into()),
    }
}

#[cfg(test)]
mod pruebas {
    use super::tiene_contenido;

    fn pgm(oscuros: usize) -> Vec<u8> {
        let mut v = b"P5\n100 100\n255\n".to_vec();
        v.extend((0..10_000).map(|i| if i < oscuros { 0u8 } else { 255 }));
        v
    }

    #[test]
    fn salta_hojas_en_blanco_y_solo_numeradas() {
        assert!(!tiene_contenido(&pgm(0)));
        assert!(!tiene_contenido(&pgm(10)));
        assert!(tiene_contenido(&pgm(60)));
    }
}

fn responder(mut req: Request) {
    // Solo se aceptan peticiones locales
    let local = [format!("127.0.0.1:{}", puerto()), format!("localhost:{}", puerto())];
    let (code, tipo, cuerpo) = if !cabecera(&req, "Host").is_some_and(|h| local.iter().any(|l| l == h)) {
        (403, "text/plain", b"host".to_vec())
    } else {
        match atender(&mut req) {
            Ok((t, c)) => (200, t, c),
            Err(e) => (400, "application/json", json!({"error": e.to_string()}).to_string().into_bytes()),
        }
    };
    let h = Header::from_bytes("Content-Type", tipo).unwrap();
    let _ = req.respond(Response::from_data(cuerpo).with_status_code(code).with_header(h));
}

fn main() -> R<()> {
    let mut args: Vec<String> = env::args().skip(1).collect();
    let en_navegador = args.iter().any(|a| a == "--navegador");
    args.retain(|a| a != "--navegador");
    match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        [] => {}
        ["extraer", ruta] => return extraer(ruta),
        ["pdf", ruta] => return generar(ruta, "media"),
        ["pdf", ruta, formato] => return generar(ruta, formato),
        _ => return Err("Uso: visor_pdf [--navegador] [extraer|pdf <ruta> [carta]]".into()),
    }
    let url = format!("http://127.0.0.1:{}", puerto());
    let srv = match Server::http(("127.0.0.1", puerto())) {
        Ok(s) => Arc::new(s),
        Err(e) => {
            // Ya hay un visor abierto: solo mostrarlo.
            if std::net::TcpStream::connect(("127.0.0.1", puerto())).is_ok() {
                mostrar(&url, en_navegador);
                return Ok(());
            }
            return Err(e.to_string().into());
        }
    };
    fs::create_dir_all(datos())?;
    for (archivo, texto) in [("REVISION.md", REVISION), ("CLAUDE.md", "@REVISION.md\n"), ("GEMINI.md", "@./REVISION.md\n")] {
        let p = datos().join(archivo);
        if !p.exists() {
            fs::write(p, texto)?;
        }
    }
    println!("Visor en {url}  (Ctrl+C para salir)");
    let servidor = thread::spawn(move || {
        for req in srv.incoming_requests() {
            thread::spawn(move || responder(req));
        }
    });
    if env::var_os("SIN_NAVEGADOR").is_none() {
        mostrar(&url, en_navegador);
    }
    // Sin ventana propia (o en el navegador) el programa sigue hasta «Cerrar visor».
    let _ = servidor.join();
    Ok(())
}

/// Abre la ventana del programa; si el equipo no puede, usa el navegador.
fn mostrar(url: &str, en_navegador: bool) {
    #[cfg(feature = "ventana")]
    if !en_navegador {
        // Al cerrar la ventana termina el programa, así que solo vuelve si falló.
        if let Err(e) = ventana::abrir(url) {
            eprintln!("No se pudo abrir la ventana ({e}); uso el navegador.");
        }
    }
    let _ = en_navegador;
    let _ = abrir_navegador(url);
}
