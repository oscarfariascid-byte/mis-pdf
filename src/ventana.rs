//! Ventana propia del programa, con el motor web del sistema (WebView2, WebKit o WebKitGTK).
use crate::{abrir_navegador, datos, R};
use tao::dpi::LogicalSize;
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoop};
use tao::window::WindowBuilder;

/// Muestra la página en una ventana. Solo vuelve si la ventana no se pudo crear.
pub fn abrir(url: &str) -> R<()> {
    let bucle = EventLoop::new();
    let ventana = WindowBuilder::new().with_title("Mis PDF").with_inner_size(LogicalSize::new(1280.0, 820.0)).build(&bucle)?;
    // Aquí se guardan los chats y las preferencias de la página.
    let mut contexto = wry::WebContext::new(Some(datos().join(".webview")));
    let constructor = wry::WebViewBuilder::new_with_web_context(&mut contexto)
        .with_url(url)
        .with_clipboard(true)
        .with_new_window_req_handler(|url, _| {
            let _ = abrir_navegador(&url);
            wry::NewWindowResponse::Deny
        })
        .with_download_started_handler(|_, destino| {
            if let (Some(carpeta), Some(nombre)) = (dirs::download_dir(), destino.file_name()) {
                *destino = carpeta.join(nombre);
            }
            true
        });
    #[cfg(target_os = "linux")]
    let vista = {
        use tao::platform::unix::WindowExtUnix;
        use wry::WebViewBuilderExtUnix;
        constructor.build_gtk(ventana.default_vbox().ok_or("No se pudo preparar la ventana")?)?
    };
    #[cfg(not(target_os = "linux"))]
    let vista = constructor.build(&ventana)?;
    bucle.run(move |evento, _, flujo| {
        let _ = (&vista, &ventana); // viven mientras dure la ventana
        *flujo = ControlFlow::Wait;
        if let Event::WindowEvent { event: WindowEvent::CloseRequested, .. } = evento {
            *flujo = ControlFlow::Exit;
        }
    })
}
