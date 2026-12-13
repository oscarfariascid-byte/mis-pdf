// Panel de chat con Claude Code o AGY. Usa $, el, api, leer, pintar, acciones y docs de index.html.
(() => {
  document.head.append(el('style', {textContent: `
    #chat{position:fixed;top:0;right:0;bottom:0;width:min(380px,100vw);z-index:30;display:none;flex-direction:column;font:14px/1.45 system-ui,sans-serif;color:var(--texto);background:var(--panel);border-left:1px solid var(--borde);box-shadow:var(--sombra)}
    body.con-chat{width:calc(100% - min(380px,100vw))} body.con-chat ~ #chat{display:flex}
    #chat header{display:flex;gap:8px;align-items:center;padding:12px;border-bottom:1px solid var(--borde)}
    #chat header div{flex:1;min-width:0} #chat small{display:block;color:var(--suave);white-space:nowrap;overflow:hidden;text-overflow:ellipsis}
    #chat-mensajes{flex:1;overflow-y:auto;padding:12px;display:flex;flex-direction:column;gap:10px}
    .burbuja{padding:8px 12px;border-radius:var(--radio);border:1px solid var(--borde);white-space:pre-wrap;overflow-wrap:anywhere;margin-right:24px}
    .burbuja.mia{margin:0 0 0 40px;background:#c2620e22;border-color:transparent}
    .burbuja .pie{margin-top:8px}
    #chat-caja{margin:12px;border:1px solid var(--borde);border-radius:18px;padding:8px}
    #chat-caja textarea{width:100%;box-sizing:border-box;border:0;outline:0;resize:none;background:transparent;color:inherit;font:inherit;min-height:0;height:64px}
    #chat-caja div{display:flex;gap:6px} #chat-caja select{min-width:0} #chat-modelo{flex:1}
    #libro.con-chat{box-sizing:border-box;padding-right:min(380px,100vw)}
    #libro.con-chat>#chat{display:flex}
    #libro>#chat button,#libro>#chat select,#libro>#chat .cinta{background:var(--panel);color:var(--texto);border-color:var(--borde)}
    #libro>#chat button.primario{background:var(--acento);color:#fff}
    #chat footer{padding:0 14px 10px;font-size:11px;color:var(--suave)}
  `}));
  const mensajes = el('div', {id: 'chat-mensajes'}), titulo = el('small', {textContent: 'Elige un PDF'});
  const pregunta = el('textarea', {placeholder: 'Pide un cambio al PDF elegido…'});
  const ia = el('select', {title: 'IA'}), modelo = el('select', {id: 'chat-modelo', title: 'Modelo'});
  const enviar = el('button', {textContent: '↑', title: 'Enviar', className: 'primario', disabled: true});
  const panel = el('section', {id: 'chat'},
    el('header', {}, el('div', {}, el('strong', {textContent: 'Asistente'}), titulo),
      el('button', {textContent: 'Nuevo', onclick: () => { sesiones = {}; mensajes.replaceChildren(); burbuja('Conversación nueva.'); }}),
      el('button', {textContent: '✕', title: 'Cerrar', onclick: () => cerrar()})),
    mensajes,
    el('div', {id: 'chat-caja'}, pregunta, el('div', {}, ia, modelo, enviar)),
    el('footer', {textContent: 'El texto del PDF elegido se envía a la IA. El original no se modifica.'}));
  document.documentElement.append(panel);

  let ias, elegido, sesiones = {}, ocupado = false;
  function burbuja(texto, mia) {
    const b = el('div', {className: 'burbuja' + (mia ? ' mia' : ''), textContent: texto});
    mensajes.append(b);
    b.scrollIntoView({block: 'end'});
    return b;
  }
  const ponerModelos = () => modelo.replaceChildren(...(ias.find(x => x.id === ia.value)?.modelos ?? []).map(m => new Option(m.nombre, m.id)));
  ia.onchange = ponerModelos;

  async function abrir() {
    if ($('libro').open) mostrarEnLector(true);
    else document.body.classList.add('con-chat');
    await cargarIas();
  }
  function cerrar() {
    if ($('libro').open) mostrarEnLector(false);
    else document.body.classList.remove('con-chat');
  }
  function mostrarEnLector(si) {
    $('libro').classList.toggle('con-chat', si);
    localStorage.setItem('chatLector', si ? '1' : '0');
    ir(lib.n);
  }
  async function cargarIas() {
    if (ias) return;
    ias = await api('/ia');
    ia.replaceChildren(...ias.map(x => new Option(x.nombre, x.id)));
    ponerModelos();
    enviar.disabled = !ias.length;
    burbuja(!ias.length ? 'No encontré Claude ni AGY en este equipo. Instala Claude Code (claude.com/claude-code) o Antigravity CLI (antigravity.google), inicia sesión y recarga la página.'
      : (ias.length === 1 ? `Encontré ${ias[0].nombre}.` : 'Encontré Claude y AGY; elige cuál usar.') + ' Dime qué quieres cambiar en el PDF.');
  }
  function fijar(d) {
    if (ocupado || elegido === d) return;
    if (elegido) { sesiones = {}; mensajes.replaceChildren(); ias = undefined; }
    elegido = d;
    titulo.textContent = d.titulo;
  }
  async function elegir(d) {
    fijar(d);
    await abrir();
    pregunta.focus();
  }

  async function mandar() {
    if ($('libro').open && lib.d !== elegido) { fijar(lib.d); await cargarIas(); }
    const mensaje = pregunta.value.trim(), d = elegido, quien = ia.value;
    if (!mensaje || !quien || ocupado) return;
    if (!d) return burbuja('Primero elige un PDF (menú ⋯ → «Pedir cambios en el chat»).');
    pregunta.value = '';
    ocupado = enviar.disabled = true;
    burbuja(mensaje, true);
    const respuesta = burbuja('Pensando…');
    const formato = $('formato').value;
    try {
      const r = await api('/chat', {ruta: d.ruta, ia: quien, modelo: modelo.value, mensaje, sesion: sesiones[quien] ?? '', formato});
      sesiones[quien] = r.sesion;
      respuesta.textContent = r.respuesta || (r.cambiado ? "Listo." : "La IA no respondió nada.");
      if (r.cambiado) {
        Object.assign(d, {texto: true, revisado: true, salida: true});
        pintar();
        const pie = el('div', {className: 'pie'});
        pie.append(el('button', {textContent: 'Leer PDF nuevo', className: 'primario', onclick: () => leer(d, 1)}),
          el('button', {textContent: 'Deshacer', onclick: async () => { burbuja((await api('/deshacer', {ruta: d.ruta, formato})).respuesta); pie.remove(); refrescar(d); }}));
        respuesta.append(pie);
        refrescar(d);
      }
    } catch (e) {
      respuesta.textContent = '⚠ ' + e.message;
    } finally {
      ocupado = false;
      enviar.disabled = false;
    }
  }
  // Si el lector está abierto con ese PDF, muestra la versión nueva.
  const refrescar = d => $('libro').open && lib.d === d && leer(d, 1);
  enviar.onclick = mandar;
  panel.addEventListener('keydown', e => e.stopPropagation()); // que escribir no pase las páginas
  pregunta.onkeydown = e => { if (e.key === 'Enter' && !e.shiftKey) { e.preventDefault(); mandar(); } };

  document.querySelector('.barra').append(el('button', {textContent: '💬 Chat', className: 'primario', onclick: abrir}));
  // Al leer un PDF, el chat va dentro del lector, a la derecha.
  const leerBase = leer;
  window.leer = async (d, nuevo) => {
    await leerBase(d, nuevo);
    $('libro').append(panel);
    fijar(d);
    const si = localStorage.getItem('chatLector') !== '0' && innerWidth > 900;
    $('libro').classList.toggle('con-chat', si);
    ir(lib.n);
    await cargarIas();
  };
  $('libro').addEventListener('close', () => document.documentElement.append(panel));
  $('lupa-libro').before(el('button', {textContent: '💬 Chat', onclick: () => $('libro').classList.contains('con-chat') ? cerrar() : abrir()}));
  $('hojas').onclick = e => {
    if ($('hojas').classList.contains('zoom')) return zoom();
    const r = $('hojas').getBoundingClientRect();
    pasar(e.clientX < r.left + r.width / 2 ? -1 : 1);
  };
  const base = acciones;
  window.acciones = d => [...base(d), ['brillo', 'Pedir cambios en el chat', () => elegir(d)]];
})();
