// Isla flotante de chat con Claude Code o AGY. Usa $, el, api, leer, ir, lib, pasar, zoom, pintar y acciones de index.html.
(() => {
  document.head.append(el('style', {textContent: `
    #chat{position:fixed;right:16px;top:70px;width:min(370px,calc(100vw - 32px));height:calc(100vh - 86px);z-index:30;display:none;flex-direction:column;overflow:hidden;resize:both;min-width:280px;min-height:300px;
      font:14px/1.45 system-ui,sans-serif;color:var(--texto);background:var(--panel);border:1px solid var(--borde);border-radius:22px;box-shadow:0 18px 55px #0005}
    body.con-chat ~ #chat,#libro.con-chat>#chat{display:flex}
    #libro.reserva{box-sizing:border-box;padding-right:min(402px,100vw)}
    #chat header{display:flex;flex-direction:column;gap:6px;padding:10px 12px;border-bottom:1px solid var(--borde);cursor:move;user-select:none}
    #chat header>div{display:flex;gap:6px;align-items:center} #chat header strong{flex:1}
    #chat-lista{width:100%;min-width:0;cursor:pointer}
    #chat small{color:var(--suave);white-space:nowrap;overflow:hidden;text-overflow:ellipsis;cursor:pointer}
    #chat-mensajes{flex:1;min-height:0;overflow-y:auto;padding:12px;display:flex;flex-direction:column;gap:10px}
    .burbuja{padding:8px 12px;border-radius:var(--radio);border:1px solid var(--borde);white-space:pre-wrap;overflow-wrap:anywhere;margin-right:24px}
    .burbuja.mia{margin:0 0 0 40px;background:#c2620e22;border-color:transparent}
    .burbuja .pie{margin-top:8px}
    #chat-caja{margin:10px;border:1px solid var(--borde);border-radius:18px;padding:8px}
    #chat-caja textarea{width:100%;box-sizing:border-box;border:0;outline:0;resize:none;background:transparent;color:inherit;font:inherit;min-height:0;height:60px}
    #chat-caja div{display:flex;gap:6px} #chat-caja select{min-width:0} #chat-modelo{flex:1}
    #chat footer{padding:0 14px 10px;font-size:11px;color:var(--suave)}
    #libro>#chat button,#libro>#chat select{background:var(--panel);color:var(--texto);border-color:var(--borde)}
    #libro>#chat button.primario{background:var(--acento);color:#fff}
  `}));
  const mensajes = el('div', {id: 'chat-mensajes'}), subtitulo = el('small', {title: 'Quitar el PDF elegido'});
  const lista = el('select', {id: 'chat-lista', title: 'Mis chats y conversaciones de AGY'});
  const pregunta = el('textarea', {placeholder: 'Escribe tu mensaje…'});
  const ia = el('select', {title: 'IA'}), modelo = el('select', {id: 'chat-modelo', title: 'Modelo'});
  const enviar = el('button', {textContent: '↑', title: 'Enviar', className: 'primario', disabled: true});
  const cabecera = el('header', {},
    el('div', {}, el('strong', {textContent: 'Asistente'}),
      el('button', {textContent: '🧠', title: 'Memoria y preferencias de este PDF', onclick: () => verMemoria()}),
      el('button', {textContent: '＋', title: 'Chat nuevo', onclick: () => nuevo()}),
      el('button', {textContent: '🗑', title: 'Quitar este chat de la lista', onclick: () => borrar()}),
      el('button', {textContent: '✕', title: 'Cerrar', onclick: () => cerrar()})),
    lista, subtitulo);
  const panel = el('section', {id: 'chat'}, cabecera, mensajes,
    el('div', {id: 'chat-caja'}, pregunta, el('div', {}, ia, modelo, enviar)),
    el('footer', {textContent: 'El mensaje y el texto del PDF elegido se envían a la IA.'}));
  document.documentElement.append(panel);
  const notaTexto = el('textarea', {style: 'width:100%;height:50vh;box-sizing:border-box;font:13px/1.5 monospace'});
  const notaTitulo = el('h3', {style: 'margin-top:0'});
  let notaRuta;
  const dialogo = el('dialog', {style: 'width:min(640px,92vw)'}, notaTitulo, notaTexto,
    el('div', {className: 'pie'},
      el('button', {textContent: 'Guardar', className: 'primario', onclick: async () => {
        await api('/memoria', {ruta: notaRuta, texto: notaTexto.value});
        dialogo.close();
      }}),
      el('button', {textContent: 'Cerrar', onclick: () => dialogo.close()})));
  dialogo.addEventListener('keydown', e => e.stopPropagation());
  document.body.append(dialogo);
  async function verMemoria() {
    const d = $('libro').open ? lib.d : elegido;
    if (!d) return void burbuja('Elige un PDF para ver su memoria.');
    notaRuta = d.ruta;
    notaTitulo.textContent = `Memoria de «${d.titulo}» (${d.titulo}.AGENTS.md)`;
    notaTexto.value = (await api('/memoria?ruta=' + encodeURIComponent(d.ruta))).texto;
    dialogo.showModal();
  }

  // Los chats se guardan en el navegador; los de AGY además se sincronizan con su historial.
  let chats = guardado('chats') || [], activo = guardado('chatActivo'), anteriores = [];
  let ias, elegido, ocupado = false, movido = false;
  const actual = () => chats.find(c => c.id === activo);
  const persistir = () => { guardado('chats', chats); guardado('chatActivo', activo); };

  function nuevo(datos = {}) {
    const favorita = ias?.find(x => x.preferida)?.id;
    const c = {id: Date.now().toString(36), nombre: 'Chat nuevo', ia: favorita || ia.value, modelo: favorita ? '' : modelo.value, ruta: '', agy: '', claude: {}, mensajes: [], ...datos};
    chats = chats.filter(x => x.mensajes.length || x.agy); // sin chats vacíos repetidos
    chats.unshift(c);
    chats = chats.slice(0, 40);
    activo = c.id;
    persistir(); mostrar(); pintarLista();
    return c;
  }
  // Cada PDF tiene su propio chat, para no arrastrar (ni pagar) el contexto de otros.
  function paraPdf(d) {
    if (!d || actual()?.ruta === d.ruta) return;
    const suyo = chats.find(c => c.ruta === d.ruta);
    if (!suyo) return void nuevo({ruta: d.ruta, nombre: '📄 ' + d.titulo});
    activo = suyo.id;
    persistir(); mostrar(); pintarLista(); sincronizar(suyo);
  }
  function borrar() {
    const c = actual();
    if (!c || ocupado || !confirm(`¿Quitar «${c.nombre}» de la lista?`)) return;
    chats = chats.filter(x => x !== c);
    activo = chats[0]?.id;
    if (!activo) return void nuevo();
    persistir(); mostrar(); pintarLista();
  }
  function pintarLista() {
    const grupo = (label, ops) => ops.length ? el('optgroup', {label}, ...ops) : null;
    const enlazadas = new Set(chats.map(c => c.agy));
    lista.replaceChildren(...[grupo('Mis chats', chats.map(c => new Option(c.nombre, c.id))),
      grupo('Conversaciones de AGY', anteriores.filter(a => !enlazadas.has(a.id)).map(a => new Option(`${a.fecha.slice(5, 10)} · ${a.titulo}`, 'agy:' + a.id)))].filter(Boolean));
    lista.value = activo;
  }
  function burbuja(texto, mia) {
    const b = el('div', {className: 'burbuja' + (mia ? ' mia' : ''), textContent: texto.replace(/\[([^\]]*)\]\(file:[^)]*\)/g, '$1')});
    mensajes.append(b);
    b.scrollIntoView({block: 'nearest'});
    return b;
  }
  const bienvenida = () => !ias ? '' : !ias.length ? 'No encontré Claude ni AGY en este equipo. Instala Claude Code (claude.com/claude-code) o Antigravity CLI (antigravity.google), inicia sesión y recarga la página.'
    : (ias.length === 1 ? `Encontré ${ias[0].nombre}.` : 'Encontré Claude y AGY; elige cuál usar.') + ' Pregúntame algo o pide cambios en el PDF.';
  function mostrar() {
    const c = actual();
    mensajes.replaceChildren();
    if (!c) return;
    if (ias?.some(x => x.id === c.ia)) { ia.value = c.ia; ponerModelos(); modelo.value = c.modelo; }
    if (!c.mensajes.length) burbuja(bienvenida());
    for (const m of c.mensajes) {
      const b = burbuja(m.t, m.mia);
      if (m.ruta) b.append(pieCambio(m));
    }
    mensajes.scrollTop = mensajes.scrollHeight;
  }
  function pieCambio(m) {
    const d = () => docs.find(x => x.ruta === m.ruta);
    const pie = el('div', {className: 'pie'});
    pie.append(el('button', {textContent: 'Leer PDF nuevo', className: 'primario', onclick: () => d() && leer(d(), m.version || 1)}),
      el('button', {textContent: 'Deshacer', onclick: async () => {
        const r = await api('/deshacer', {ruta: m.ruta, formato: $('formato').value, version: m.version || 1});
        burbuja(r.respuesta);
        delete m.ruta; persistir(); pie.remove(); refrescar(d(), m.version === 2 ? 0 : 1);
      }}));
    return pie;
  }
  // Trae lo que se haya conversado en AGY (también desde la terminal).
  async function sincronizar(c) {
    if (!c?.agy || ocupado) return;
    const h = await api('/agy/historial?id=' + c.agy);
    if (h.length === c.visto) return;
    c.visto = h.length;
    if (h.length) c.mensajes = h;
    persistir();
    if (c === actual()) mostrar();
  }
  async function cargarAnteriores() {
    if (!ias?.some(x => x.id === 'agy')) return;
    anteriores = await api('/agy/conversaciones');
    pintarLista();
  }
  lista.onchange = () => {
    if (lista.value.startsWith('agy:')) {
      const a = anteriores.find(x => x.id === lista.value.slice(4));
      sincronizar(nuevo({nombre: a.titulo, ia: 'agy', modelo: '', agy: a.id}));
    } else {
      activo = lista.value; persistir(); mostrar(); sincronizar(actual());
    }
  };

  const ponerModelos = () => modelo.replaceChildren(...(ias.find(x => x.id === ia.value)?.modelos ?? []).map(m => new Option(m.nombre, m.id)));
  const recordar = () => { const c = actual(); if (c) { c.ia = ia.value; c.modelo = modelo.value; persistir(); } };
  ia.onchange = () => { ponerModelos(); recordar(); };
  modelo.onchange = recordar;

  async function cargarIas() {
    if (ias) return;
    ias = await api('/ia');
    ia.replaceChildren(...ias.map(x => new Option(x.nombre, x.id)));
    ponerModelos();
    enviar.disabled = !ias.length;
    // La primera vez con una IA preferida, los chats ya guardados pasan a usarla.
    const favorita = ias.find(x => x.preferida)?.id;
    if (favorita && guardado('iaPreferida') !== favorita) {
      chats.forEach(c => { c.ia = favorita; c.modelo = ''; });
      guardado('iaPreferida', favorita);
      persistir();
    }
    if (!actual()) nuevo(); else { mostrar(); pintarLista(); }
    await Promise.all([cargarAnteriores(), sincronizar(actual())]);
  }
  function fijar(d) {
    elegido = d;
    subtitulo.textContent = d ? `📄 ${d.titulo}  ✕` : 'Sin PDF elegido (menú ⋯ → «Pedir cambios en el chat»)';
  }
  subtitulo.onclick = () => { if (!$('libro').open) fijar(); };
  async function abrir() {
    if ($('libro').open) enLector(true);
    else document.body.classList.add('con-chat');
    await cargarIas();
  }
  function cerrar() {
    if ($('libro').open) enLector(false);
    else document.body.classList.remove('con-chat');
  }
  // En el lector se reserva espacio para el chat, salvo que se haya arrastrado a otro sitio.
  function enLector(si) {
    $('libro').classList.toggle('con-chat', si);
    $('libro').classList.toggle('reserva', si && !movido && innerWidth > 900);
    localStorage.setItem('chatLector', si ? '1' : '0');
    ir(lib.n);
  }
  async function elegir(d) {
    fijar(d);
    await abrir();
    paraPdf(d);
    pregunta.focus();
  }

  const refrescar = (d, version) => d && $('libro').open && lib.d === d && leer(d, version);
  async function mandar() {
    await cargarIas();
    const mensaje = pregunta.value.trim(), quien = ia.value, elModelo = modelo.value;
    const d = $('libro').open ? lib.d : elegido;
    if (!mensaje || !quien || !actual() || ocupado) return;
    fijar(d);
    if (actual().ruta && d) paraPdf(d);
    const c = actual();
    c.ia = quien; c.modelo = elModelo;
    if (d) c.ruta = d.ruta;
    if (!c.mensajes.length) mensajes.replaceChildren();
    if (c.nombre === 'Chat nuevo') { c.nombre = mensaje.slice(0, 40); pintarLista(); }
    pregunta.value = '';
    ocupado = enviar.disabled = true;
    c.mensajes.push({mia: true, t: mensaje});
    burbuja(mensaje, true);
    const espera = burbuja('Pensando…');
    const ruta = d?.ruta ?? '';
    try {
      const r = await api('/chat', {ruta, ia: quien, modelo: elModelo, mensaje, formato: $('formato').value,
        sesion: (quien === 'agy' ? c.agy : c.claude[ruta]) ?? '', continua: c.preparado === 'v2|' + quien + '|' + ruta});
      c.preparado = 'v2|' + quien + '|' + ruta;
      if (quien === 'agy') c.agy = r.sesion; else c.claude[ruta] = r.sesion;
      const m = {mia: false, t: r.respuesta || (r.cambiado ? 'Listo.' : 'La IA no respondió nada.')};
      if (r.cambiado) {
        m.ruta = ruta;
        m.version = r.version;
        Object.assign(d, r.version === 2 ? {editado: true} : {texto: true, revisado: true, salida: true});
        pintar();
        refrescar(d, r.version);
      }
      if (r.memoria) m.t += '\n\n🧠 Memoria actualizada.';
      c.mensajes.push(m);
      if (quien === 'agy') c.visto = (await api('/agy/historial?id=' + c.agy)).length;
    } catch (e) {
      c.mensajes.push({mia: false, t: '⚠ ' + e.message});
    } finally {
      ocupado = false;
      enviar.disabled = false;
      espera.remove();
      persistir();
      if (c === actual()) mostrar();
    }
  }
  enviar.onclick = mandar;
  pregunta.onkeydown = e => { if (e.key === 'Enter' && !e.shiftKey) { e.preventDefault(); mandar(); } };
  panel.addEventListener('keydown', e => e.stopPropagation()); // que escribir no pase las páginas
  addEventListener('focus', () => { if (ias && panel.offsetParent !== null) { cargarAnteriores(); sincronizar(actual()); } });

  // Arrastrar la isla desde su cabecera.
  cabecera.onpointerdown = e => {
    if (e.target.closest('button,select,small')) return;
    const r = panel.getBoundingClientRect(), dx = e.clientX - r.left, dy = e.clientY - r.top;
    cabecera.setPointerCapture(e.pointerId);
    cabecera.onpointermove = m => {
      Object.assign(panel.style, {right: 'auto', left: Math.max(0, Math.min(innerWidth - 80, m.clientX - dx)) + 'px',
        top: Math.max(0, Math.min(innerHeight - 60, m.clientY - dy)) + 'px', height: Math.min(r.height, innerHeight - 40) + 'px'});
      if (!movido && $('libro').open) { movido = true; $('libro').classList.remove('reserva'); ir(lib.n); }
      movido = true;
    };
    cabecera.onpointerup = () => cabecera.onpointermove = null;
  };

  document.querySelector('.barra').append(el('button', {textContent: '💬 Chat', className: 'primario', onclick: abrir}));
  // Al leer un PDF, la isla pasa dentro del lector.
  const leerBase = leer;
  window.leer = async (d, version) => {
    await leerBase(d, version);
    $('libro').append(panel);
    fijar(d);
    enLector(localStorage.getItem('chatLector') !== '0' && innerWidth > 900);
    await cargarIas();
    if (lib.d === d) paraPdf(d);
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
  fijar();
})();
