//! Modelos del traductor de Firefox: se bajan una vez por par de idiomas y luego funcionan sin internet.
use crate::actualizar::curl;
use crate::{datos, R};
use serde_json::{json, Value};
use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;

static TURNO: Mutex<()> = Mutex::new(());
const INDICE: &str = "https://firefox.settings.services.mozilla.com/v1/buckets/main/collections/translations-models/records";
const ARCHIVOS: &str = "https://firefox-settings-attachments.cdn.mozilla.net/";

fn par_valido(de: &str, a: &str) -> bool {
    let conocido = |i: &str| ["es", "pt", "fr", "de", "it"].contains(&i);
    (de == "en" && conocido(a)) || (a == "en" && conocido(de))
}

/// Descarga lo que falte y devuelve la ficha del modelo que usa la página.
pub fn preparar(de: &str, a: &str) -> R<Value> {
    if !par_valido(de, a) {
        return Err("No hay traductor para ese par de idiomas.".into());
    }
    let _turno = TURNO.lock().map_err(|_| "La descarga anterior falló; reinicia el visor.")?;
    let carpeta = datos().join("modelos").join(format!("{de}{a}"));
    let ficha = carpeta.join("ficha.json");
    if let Ok(texto) = fs::read_to_string(&ficha) {
        return Ok(serde_json::from_str(&texto)?);
    }
    fs::create_dir_all(&carpeta)?;
    let indice: Value = serde_json::from_slice(&curl(&[INDICE])?)?;
    let registros = indice["data"].as_array().ok_or("No pude leer la lista de modelos.")?;
    let mut archivos = serde_json::Map::new();
    for tipo in ["model", "lex", "vocab"] {
        // Las versiones 1.x son las compatibles con el motor incluido.
        let r = registros
            .iter()
            .filter(|r| r["fromLang"] == de && r["toLang"] == a && r["fileType"] == tipo)
            .filter(|r| r["version"].as_str().is_some_and(|v| v.starts_with("1.")))
            .max_by_key(|r| r["version"].as_str().unwrap_or("").to_string())
            .ok_or("Mozilla no tiene un modelo compatible para ese idioma.")?;
        let adjunto = &r["attachment"];
        let nombre = adjunto["filename"].as_str().filter(|n| nombre_valido(n)).ok_or("Modelo no válido")?;
        let url = format!("{ARCHIVOS}{}", adjunto["location"].as_str().ok_or("Modelo sin dirección")?);
        let destino = carpeta.join(nombre);
        curl(&["-o", destino.to_str().ok_or("Ruta no válida")?, &url])?;
        // La página comprueba la huella antes de usar el archivo.
        archivos.insert(tipo.into(), json!({"name": format!("{de}{a}/{nombre}"), "expectedSha256Hash": adjunto["hash"]}));
    }
    let modelo = json!({"from": de, "to": a, "files": archivos});
    fs::write(ficha, modelo.to_string())?;
    Ok(modelo)
}

fn nombre_valido(n: &str) -> bool {
    !n.contains("..") && n.chars().all(|c| c.is_ascii_alphanumeric() || "._-".contains(c))
}

/// Ruta de un archivo ya descargado, a partir de «esen/archivo».
pub fn archivo_modelo(ruta: &str) -> R<PathBuf> {
    match ruta.split_once('/') {
        Some((par, nombre)) if par.len() == 4 && par.chars().all(|c| c.is_ascii_lowercase()) && nombre_valido(nombre) => {
            Ok(datos().join("modelos").join(par).join(nombre))
        }
        _ => Err("Modelo no válido".into()),
    }
}
