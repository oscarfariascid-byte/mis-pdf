#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
//! Visor local de PDF del ministerio: PDF -> texto -> revisión IA -> PDF.
//! Sin argumentos abre la web; también: `visor_pdf extraer|pdf <ruta relativa a HOME> [carta]`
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
const TAILWIND: &str = include_str!("../vendor/tailwind.js");
const OMITIR: [&str; 6] = ["node_modules", "target", "build", "__pycache__", "AppData", "$RECYCLE.BIN"];
static LISTA: Mutex<Vec<String>> = Mutex::new(Vec::new());
const PUERTO: u16 = 8765;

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
fn pagina(pdf: &Path, n: u32) -> R<Vec<u8>> {
    let n = n.to_string();
    let r = herramienta("pdftoppm")
        .args(["-png", "-singlefile", "-scale-to", "1400", "-f", &n, "-l", &n])
        .arg(pdf)
        .output()?;
    if !r.status.success() || r.stdout.is_empty() {
        return Err("No se pudo mostrar la página".into());
    }
    Ok(r.stdout)
}

/// Devuelve (tipo de contenido, cuerpo).
fn atender(req: &mut Request) -> R<(&'static str, Vec<u8>)> {
    const JSON: &str = "application/json";
    let url = req.url().to_string();
    let (path, query) = url.split_once('?').unwrap_or((&url, ""));
    if *req.method() == Method::Post {
        if cabecera(req, "Content-Type") != Some(JSON) {
            return Err("Petición no válida".into());
        }
        let mut cuerpo = String::new();
        req.as_reader().take(20_000_000).read_to_string(&mut cuerpo)?;
        let d: Value = serde_json::from_str(&cuerpo)?;
        if path == "/salir" {
            thread::spawn(|| {
                thread::sleep(std::time::Duration::from_millis(300));
                std::process::exit(0);
            });
            return Ok((JSON, b"{}".to_vec()));
        }
        let rel = valida(d["ruta"].as_str().unwrap_or(""))?;
        match path {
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
        "/tailwind.js" => return Ok(("text/javascript; charset=utf-8", TAILWIND.into())),
        "/lista" => {
            let fichas: Vec<Value> = listar().iter().filter_map(|r| ficha(r).ok()).collect();
            return Ok((JSON, serde_json::to_vec(&fichas)?));
        }
        _ => {}
    }
    let params: HashMap<&str, &str> =
        query.split('&').filter_map(|p| p.split_once('=')).collect();
    let ruta = percent_decode_str(params.get("ruta").ok_or("Falta la ruta")?).decode_utf8()?;
    let rel = valida(&ruta)?;
    let pdf = if params.get("nuevo") == Some(&"1") {
        archivo("salida", rel, "pdf")
    } else {
        home().join(rel)
    };
    match path {
        "/paginas" => Ok((JSON, json!({"total": num_paginas(&pdf)?}).to_string().into_bytes())),
        "/pagina" => Ok(("image/png", pagina(&pdf, params.get("n").ok_or("Falta n")?.parse()?)?)),
        "/pdf" => Ok(("application/pdf", fs::read(home().join(rel))?)),
        "/salida" => Ok(("application/pdf", fs::read(archivo("salida", rel, "pdf"))?)),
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

fn responder(mut req: Request) {
    // Solo se aceptan peticiones locales
    let local = [format!("127.0.0.1:{PUERTO}"), format!("localhost:{PUERTO}")];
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
    let args: Vec<String> = env::args().skip(1).collect();
    match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        [] => {}
        ["extraer", ruta] => return extraer(ruta),
        ["pdf", ruta] => return generar(ruta, "media"),
        ["pdf", ruta, formato] => return generar(ruta, formato),
        _ => return Err("Uso: visor_pdf [extraer|pdf <ruta> [carta]]".into()),
    }
    let url = format!("http://127.0.0.1:{PUERTO}");
    let srv = match Server::http(("127.0.0.1", PUERTO)) {
        Ok(s) => Arc::new(s),
        Err(e) => {
            // Ya hay un visor abierto: solo mostrarlo.
            if std::net::TcpStream::connect(("127.0.0.1", PUERTO)).is_ok() {
                abrir_navegador(&url)?;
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
    if env::var_os("SIN_NAVEGADOR").is_none() {
        let _ = abrir_navegador(&url);
    }
    for req in srv.incoming_requests() {
        thread::spawn(move || responder(req));
    }
    Ok(())
}
