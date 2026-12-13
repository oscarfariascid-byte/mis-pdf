//! Actualización desde las Releases de GitHub, según el sistema operativo.
use crate::{comando, R};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;
use std::{env, fs};

const REPO: &str = "oscarfariascid-byte/mis-pdf";
const ACTUAL: &str = env!("CARGO_PKG_VERSION");
static INSTALANDO: Mutex<()> = Mutex::new(());

fn numeros(v: &str) -> Vec<u32> {
    v.trim_start_matches('v').split('.').map(|n| n.parse().unwrap_or(0)).collect()
}

fn es_mas_nueva(otra: &str, actual: &str) -> bool {
    numeros(otra) > numeros(actual)
}

/// Final del nombre del instalador que le toca a este equipo.
fn sufijo() -> Option<&'static str> {
    match (env::consts::OS, env::consts::ARCH) {
        ("windows", "x86_64") => Some("-windows-setup.exe"),
        ("linux", "x86_64") => Some("-linux-x86_64.AppImage"),
        ("macos", "aarch64") => Some("-mac-arm64.dmg"),
        _ => None,
    }
}

/// Lo que hay que reemplazar: el AppImage, la carpeta instalada o la app de Mac.
/// `None` si el programa no se instaló con un instalador (p. ej. compilado a mano).
fn instalacion() -> Option<PathBuf> {
    if cfg!(target_os = "linux") {
        return env::var_os("APPIMAGE").map(PathBuf::from).filter(|p| p.is_file());
    }
    let exe = env::current_exe().ok()?;
    if cfg!(windows) {
        return exe.parent()?.join("unins000.exe").is_file().then_some(exe);
    }
    let app = exe.ancestors().nth(3)?;
    let movida = app.starts_with("/Volumes") || app.to_string_lossy().contains("AppTranslocation");
    (app.extension()? == "app" && !movida).then(|| app.to_path_buf())
}

pub(crate) fn curl(args: &[&str]) -> R<Vec<u8>> {
    let r = comando(if cfg!(windows) { "curl.exe" } else { "curl" })
        .args(["-fsSL", "--max-time", "900", "-A", "mis-pdf"])
        .args(args)
        .output()
        .map_err(|e| format!("No se encontró curl: {e}"))?;
    if !r.status.success() {
        return Err(format!("No se pudo descargar: {}", String::from_utf8_lossy(&r.stderr).trim()).into());
    }
    Ok(r.stdout)
}

fn ultima() -> R<Value> {
    let mut url = format!("https://api.github.com/repos/{REPO}/releases/latest");
    // Solo en compilaciones de desarrollo, para probar sin publicar.
    if cfg!(debug_assertions) {
        url = env::var("VISOR_API").unwrap_or(url);
    }
    Ok(serde_json::from_slice(&curl(&[&url])?)?)
}

pub fn consultar() -> R<Value> {
    let r = ultima()?;
    let etiqueta = r["tag_name"].as_str().ok_or("GitHub no devolvió ninguna versión")?;
    Ok(json!({
        "actual": ACTUAL,
        "ultima": etiqueta.trim_start_matches('v'),
        "hay": es_mas_nueva(etiqueta, ACTUAL),
        "instalable": sufijo().is_some() && instalacion().is_some(),
        "pagina": format!("https://github.com/{REPO}/releases/latest"),
    }))
}

fn descargar(destino: &Path) -> R<()> {
    let r = ultima()?;
    if !es_mas_nueva(r["tag_name"].as_str().unwrap_or(""), ACTUAL) {
        return Err("Ya tienes la versión más reciente".into());
    }
    let sufijo = sufijo().ok_or("No hay instalador para este equipo")?;
    let a = r["assets"]
        .as_array()
        .and_then(|l| l.iter().find(|a| a["name"].as_str().is_some_and(|n| n.ends_with(sufijo))))
        .ok_or("La versión nueva todavía no tiene instalador para tu sistema; prueba en unos minutos")?;
    let url = a["browser_download_url"].as_str().ok_or("Descarga sin dirección")?;
    if !cfg!(debug_assertions) && !url.starts_with(&format!("https://github.com/{REPO}/releases/download/")) {
        return Err("Dirección de descarga no reconocida".into());
    }
    curl(&["-o", destino.to_str().ok_or("Ruta no válida")?, url])?;
    if Some(fs::metadata(destino)?.len()) != a["size"].as_u64() {
        let _ = fs::remove_file(destino);
        return Err("La descarga quedó incompleta; inténtalo de nuevo".into());
    }
    Ok(())
}

fn ejecutar(programa: &str, args: &[&std::ffi::OsStr]) -> R<()> {
    let r = Command::new(programa).args(args).output()?;
    if !r.status.success() {
        return Err(format!("{programa} falló: {}", String::from_utf8_lossy(&r.stderr).trim()).into());
    }
    Ok(())
}

/// Abre la versión nueva cuando esta ya se haya cerrado, sin abrir otra pestaña.
fn relanzar(programa: &Path) -> R<()> {
    Command::new("sh")
        .args(["-c", "sleep 2; exec \"$0\""])
        .arg(programa)
        .env("SIN_NAVEGADOR", "1")
        .spawn()?;
    Ok(())
}

/// Descarga e instala. Quien llama debe cerrar el programa justo después.
pub fn instalar() -> R<()> {
    let _turno = INSTALANDO.try_lock().map_err(|_| "Ya hay una actualización en curso")?;
    let actual = instalacion().ok_or("Esta copia no se instaló con un instalador; descarga la versión nueva desde GitHub")?;
    if cfg!(windows) {
        let setup = env::temp_dir().join("Mis-PDF-actualizacion.exe");
        descargar(&setup)?;
        let ps = |p: &Path| format!("'{}'", p.to_string_lossy().replace('\'', "''"));
        let guion = format!(
            "Start-Sleep 2; Start-Process -Wait {} -ArgumentList '/VERYSILENT','/SUPPRESSMSGBOXES','/NORESTART'; Start-Process {}",
            ps(&setup),
            ps(&actual)
        );
        comando("powershell")
            .args(["-NoProfile", "-Command", &guion])
            .env("SIN_NAVEGADOR", "1")
            .spawn()?;
    } else if cfg!(target_os = "macos") {
        let dmg = env::temp_dir().join("Mis-PDF-actualizacion.dmg");
        let disco = env::temp_dir().join("mis-pdf-disco");
        descargar(&dmg)?;
        fs::create_dir_all(&disco)?;
        ejecutar("hdiutil", &["attach".as_ref(), "-nobrowse".as_ref(), "-mountpoint".as_ref(), disco.as_ref(), dmg.as_ref()])?;
        let nueva = actual.with_extension("nueva");
        let vieja = actual.with_extension("anterior");
        let _ = fs::remove_dir_all(&nueva);
        let copia = ejecutar("ditto", &[disco.join("Mis PDF.app").as_os_str(), nueva.as_ref()]);
        let _ = ejecutar("hdiutil", &["detach".as_ref(), disco.as_ref()]);
        copia?;
        // Si el cambio falla, la app anterior vuelve a su sitio.
        let _ = fs::remove_dir_all(&vieja);
        fs::rename(&actual, &vieja)?;
        if let Err(e) = fs::rename(&nueva, &actual) {
            fs::rename(&vieja, &actual)?;
            return Err(e.into());
        }
        let _ = fs::remove_dir_all(&vieja);
        relanzar(&actual.join("Contents/MacOS/visor_pdf"))?;
    } else {
        let nueva = actual.with_extension("nueva");
        descargar(&nueva)?;
        #[cfg(unix)]
        fs::set_permissions(&nueva, std::os::unix::fs::PermissionsExt::from_mode(0o755))?;
        fs::rename(&nueva, &actual)?;
        relanzar(&actual)?;
    }
    Ok(())
}

#[cfg(test)]
mod pruebas {
    use super::es_mas_nueva;

    #[test]
    fn compara_versiones_por_numero() {
        assert!(es_mas_nueva("v0.3.1", "0.3.0"));
        assert!(es_mas_nueva("v0.10.0", "0.9.9"));
        assert!(!es_mas_nueva("v0.3.0", "0.3.0"));
        assert!(!es_mas_nueva("v0.2.1", "0.3.0"));
    }
}
