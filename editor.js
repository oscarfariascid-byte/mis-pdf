// Editor manual de PDF. Todo ocurre en el navegador con pdf-lib; el servidor solo
// dibuja las páginas del borrador y guarda la copia final. El original no se toca.
'use strict';
(() => {
const {PDFDocument, StandardFonts, rgb, degrees, BlendMode, LineCapStyle, PDFTextField, PDFCheckBox, PDFDropdown, PDFRadioGroup, PDFOptionList} = PDFLib;
const SVG = 'http://www.w3.org/2000/svg';
const HERRAMIENTAS = [['sel', 'Seleccionar (V)'], ['texto', 'Texto (T)'], ['pluma', 'Dibujar (D)'], ['resaltar', 'Resaltar (R)'], ['tapar', 'Tapar (B)'],
  ['rect', 'Rectángulo'], ['elipse', 'Elipse'], ['linea', 'Línea'], ['flecha', 'Flecha'], ['visto', '✓'], ['cruz', '✗']];
const TECLAS = {v: 'sel', t: 'texto', d: 'pluma', r: 'resaltar', b: 'tapar'};

let E = null;            // estado del documento abierto
let herr = 'sel';
const estilo = {color: '#d62828', grosor: 2, tamano: 14, opacidad: 1, fuente: 'Helvetica'};
let zoom = 1;

const capa = $('capa'), hoja = $('hoja');
const boton = (txt, onclick, extra = {}) => el('button', {textContent: txt, onclick, type: 'button', ...extra});
const sep = () => el('span', {className: 'sep'});
const nodo = (tag, attrs) => { const n = document.createElementNS(SVG, tag); for (const k in attrs) n.setAttribute(k, attrs[k]); return n; };
const anots = () => E.anots[E.pag] ||= [];
const hayAnots = () => Object.values(E.anots).some(l => l.length);

// ---------- Abrir ----------
window.abrirEditor = async function (d, version = 0) {
  try {
    toast('Abriendo editor…');
    const r = await fetch(`/pdf?ruta=${encodeURIComponent(d.ruta)}&nuevo=${version}`);
    if (!r.ok) throw new Error((await r.json()).error);
    const bytes = new Uint8Array(await r.arrayBuffer());
    let doc;
    try { doc = await PDFDocument.load(bytes); }
    catch (e) { throw new Error(/encrypt/i.test(e.message) ? 'Este PDF está protegido con contraseña o permisos; no se puede editar.' : 'No se pudo abrir este PDF para editarlo: ' + e.message); }
    E = {d, doc, bytes, pag: 0, marcadas: new Set([0]), anots: {}, pasado: [], futuro: [], sel: null, sucio: false, v: 0};
    herr = 'sel'; zoom = 1;
    marcarReciente(d);
    await subir();
    $('e-titulo').textContent = d.titulo;
    $('editor').showModal();
    barras(); tiras(); mostrar();
  } catch (e) { toast(e.message, true); }
};

async function subir() {
  const r = await fetch('/borrador?ruta=' + encodeURIComponent(E.d.ruta), {method: 'POST', headers: {'Content-Type': 'application/pdf'}, body: E.bytes});
  if (!r.ok) throw new Error((await r.json()).error);
  E.v = Date.now();
}
const imagen = (n, w) => `/pagina?ruta=${encodeURIComponent(E.d.ruta)}&nuevo=3&n=${n}&w=${w}&v=${E.v}`;

// ---------- Geometría ----------
// El lienzo usa puntos PDF tal como se ve la página (origen arriba a la izquierda).
function geometria(page) {
  const c = page.getCropBox(), r = ((page.getRotation().angle % 360) + 360) % 360;
  const W = r % 180 ? c.height : c.width, H = r % 180 ? c.width : c.height;
  const P = (u, v) => r === 90 ? {x: c.x + v, y: c.y + u}
    : r === 180 ? {x: c.x + c.width - u, y: c.y + v}
    : r === 270 ? {x: c.x + c.width - v, y: c.y + c.height - u}
    : {x: c.x + u, y: c.y + c.height - v};
  return {W, H, r, P};
}

// ---------- Vista ----------
function mostrar() {
  cerrarEscritura();
  const g = geometria(E.doc.getPage(E.pag));
  const caja = $('lienzo');
  const base = Math.min((caja.clientWidth - 48) / g.W, (caja.clientHeight - 48) / g.H);
  E.escala = Math.max(base, .1) * zoom;
  hoja.style.width = g.W * E.escala + 'px';
  hoja.style.height = g.H * E.escala + 'px';
  const src = imagen(E.pag + 1, Math.min(2400, Math.round(Math.max(g.W, g.H) * E.escala * devicePixelRatio)));
  if ($('e-img').getAttribute('src') !== src) $('e-img').src = src;
  capa.setAttribute('viewBox', `0 0 ${g.W} ${g.H}`);
  dibujar();
  [...$('tiras').children].forEach((t, i) => { t.classList.toggle('sel', E.marcadas.has(i)); if (i === E.pag) t.scrollIntoView({block: 'nearest'}); });
  estado();
}

function caja(a) {
  if (a.t === 'pluma') {
    const xs = a.pts.map(p => p[0]), ys = a.pts.map(p => p[1]);
    return {x: Math.min(...xs), y: Math.min(...ys), w: Math.max(...xs) - Math.min(...xs), h: Math.max(...ys) - Math.min(...ys)};
  }
  if (a.t === 'linea') return {x: Math.min(a.x, a.x2), y: Math.min(a.y, a.y2), w: Math.abs(a.x2 - a.x), h: Math.abs(a.y2 - a.y)};
  if (a.t === 'texto') {
    const l = a.texto.split('\n');
    const ctx = document.createElement('canvas').getContext('2d');
    ctx.font = fuenteCss(a, a.tamano);
    return {x: a.x, y: a.y, w: Math.max(...l.map(t => ctx.measureText(t).width)), h: l.length * a.tamano * 1.2};
  }
  return {x: a.x, y: a.y, w: a.w, h: a.h};
}
const familia = f => f.startsWith('Times') ? '"Times New Roman", serif' : f.startsWith('Courier') ? '"Courier New", monospace' : 'Helvetica, Arial, sans-serif';
const fuenteCss = (a, px) => `${a.fuente.includes('Bold') ? 'bold ' : ''}${px}px ${familia(a.fuente)}`;

function puntas(a) {
  const ang = Math.atan2(a.y2 - a.y, a.x2 - a.x), l = 6 + a.grosor * 3;
  return [-1, 1].map(s => [a.x2 - l * Math.cos(ang + s * .45), a.y2 - l * Math.sin(ang + s * .45)]);
}

function figura(a) {
  const trazo = {stroke: a.color, 'stroke-width': a.grosor, fill: 'none', opacity: a.opacidad, 'stroke-linecap': 'round', 'stroke-linejoin': 'round'};
  if (a.t === 'pluma') return nodo('polyline', {...trazo, points: a.pts.join(' ')});
  if (a.t === 'linea') {
    const g = nodo('g', {});
    g.append(nodo('line', {...trazo, x1: a.x, y1: a.y, x2: a.x2, y2: a.y2}));
    if (a.flecha) puntas(a).forEach(([x, y]) => g.append(nodo('line', {...trazo, x1: a.x2, y1: a.y2, x2: x, y2: y})));
    return g;
  }
  if (a.t === 'resaltar') return nodo('rect', {x: a.x, y: a.y, width: a.w, height: a.h, fill: a.color, opacity: a.opacidad, style: 'mix-blend-mode:multiply'});
  if (a.t === 'tapar') return nodo('rect', {x: a.x, y: a.y, width: a.w, height: a.h, fill: a.color});
  if (a.t === 'rect') return nodo('rect', {...trazo, x: a.x, y: a.y, width: a.w, height: a.h});
  if (a.t === 'elipse') return nodo('ellipse', {...trazo, cx: a.x + a.w / 2, cy: a.y + a.h / 2, rx: a.w / 2, ry: a.h / 2});
  if (a.t === 'img') return nodo('image', {x: a.x, y: a.y, width: a.w, height: a.h, href: a.datos, opacity: a.opacidad, preserveAspectRatio: 'none'});
  const t = nodo('text', {fill: a.color, opacity: a.opacidad, 'font-size': a.tamano, 'font-family': familia(a.fuente), 'font-weight': a.fuente.includes('Bold') ? 'bold' : 'normal'});
  a.texto.split('\n').forEach((linea, i) => {
    const s = nodo('tspan', {x: a.x, y: a.y + a.tamano * (.9 + i * 1.2)});
    s.textContent = linea;
    t.append(s);
  });
  return t;
}

function dibujar() {
  capa.replaceChildren();
  anots().forEach((a, i) => {
    const f = figura(a);
    f.dataset.i = i;
    f.style.cursor = herr === 'sel' ? 'move' : '';
    f.style.pointerEvents = herr === 'sel' ? 'all' : 'none';
    capa.append(f);
  });
  const a = anots()[E.sel];
  if (a && herr === 'sel') {
    const c = caja(a), m = 3 / E.escala, lado = 10 / E.escala;
    capa.append(nodo('rect', {class: 'marco', x: c.x - m, y: c.y - m, width: c.w + 2 * m, height: c.h + 2 * m}));
    const [x, y] = a.t === 'linea' ? [a.x2, a.y2] : [c.x + c.w, c.y + c.h];
    const asa = nodo('rect', {class: 'asa', x: x - lado / 2, y: y - lado / 2, width: lado, height: lado});
    asa.dataset.asa = 1;
    capa.append(asa);
  }
}

// ---------- Historial ----------
const foto = () => ({bytes: E.bytes, anots: JSON.stringify(E.anots), pag: E.pag});
function recordar() {
  E.pasado.push(foto());
  if (E.pasado.length > 30) E.pasado.shift();
  E.futuro = []; E.sucio = true;
}
let ocupado = false;
async function viajar(de, a) {
  if (ocupado || !de.length) return;
  ocupado = true;
  try {
    a.push(foto());
    const f = de.pop(), cambia = f.bytes !== E.bytes;
    E.anots = JSON.parse(f.anots); E.sel = null; E.sucio = true;
    if (cambia) { E.bytes = f.bytes; E.doc = await PDFDocument.load(f.bytes); await subir(); }
    E.pag = Math.min(f.pag, E.doc.getPageCount() - 1); E.marcadas = new Set([E.pag]);
    if (cambia) tiras();
    mostrar();
  } finally { ocupado = false; }
}

// ---------- Ratón y lápiz ----------
let arrastre = null;
function punto(e) {
  const r = capa.getBoundingClientRect();
  return [(e.clientX - r.left) / E.escala, (e.clientY - r.top) / E.escala].map(n => Math.round(n * 100) / 100);
}
capa.onpointerdown = e => {
  if (e.button || ocupado) return;
  e.preventDefault();
  if ($('escribir')) return cerrarEscritura();
  const [x, y] = punto(e);
  if (herr === 'sel') {
    if (e.target.dataset.asa) { recordar(); arrastre = {modo: 'tamano', x, y, orig: structuredClone(anots()[E.sel])}; }
    else {
      const f = e.target.closest('[data-i]');
      E.sel = f ? +f.dataset.i : null;
      if (f) arrastre = {modo: 'mover', x, y, orig: structuredClone(anots()[E.sel]), movido: false};
      dibujar(); estado();
    }
  } else if (herr === 'texto') {
    return escribir({t: 'texto', x, y, texto: '', ...estilo}, null);
  } else if (herr === 'visto' || herr === 'cruz') {
    recordar();
    const s = estilo.tamano, base = {color: estilo.color, grosor: Math.max(2, s / 7), opacidad: estilo.opacidad};
    if (herr === 'visto') anots().push({t: 'pluma', ...base, pts: [[x - s / 2, y], [x - s / 8, y + s / 2.5], [x + s / 2, y - s / 2]]});
    else anots().push({t: 'linea', ...base, x: x - s / 2, y: y - s / 2, x2: x + s / 2, y2: y + s / 2}, {t: 'linea', ...base, x: x + s / 2, y: y - s / 2, x2: x - s / 2, y2: y + s / 2});
    dibujar(); estado();
  } else {
    recordar();
    const base = {color: estilo.color, grosor: estilo.grosor, opacidad: estilo.opacidad};
    const nueva = herr === 'pluma' ? {t: 'pluma', ...base, pts: [[x, y]]}
      : herr === 'linea' || herr === 'flecha' ? {t: 'linea', ...base, flecha: herr === 'flecha', x, y, x2: x, y2: y}
      : {t: herr, ...base, x, y, w: 0, h: 0};
    if (herr === 'resaltar') { nueva.color = estilo.color === '#d62828' ? '#ffe14d' : estilo.color; nueva.opacidad = Math.min(estilo.opacidad, .45); }
    if (herr === 'tapar') { nueva.color = estilo.color === '#d62828' ? '#ffffff' : estilo.color; nueva.opacidad = 1; }
    anots().push(nueva);
    arrastre = {modo: 'crear', x, y};
    dibujar();
  }
  if (arrastre) capa.setPointerCapture(e.pointerId);
};
capa.onpointermove = e => {
  if (!arrastre) return;
  const [x, y] = punto(e), dx = x - arrastre.x, dy = y - arrastre.y, o = arrastre.orig;
  if (arrastre.modo === 'crear') {
    const a = anots().at(-1);
    if (a.t === 'pluma') a.pts.push([x, y]);
    else if (a.t === 'linea') { a.x2 = x; a.y2 = y; }
    else Object.assign(a, {x: Math.min(x, arrastre.x), y: Math.min(y, arrastre.y), w: Math.abs(dx), h: Math.abs(dy)});
  } else {
    const a = anots()[E.sel];
    if (arrastre.modo === 'mover') {
      if (!arrastre.movido && Math.hypot(dx, dy) < 2 / E.escala) return;
      if (!arrastre.movido) { recordar(); arrastre.movido = true; }
      if (a.t === 'pluma') a.pts = o.pts.map(([px, py]) => [px + dx, py + dy]);
      else { a.x = o.x + dx; a.y = o.y + dy; if (a.t === 'linea') { a.x2 = o.x2 + dx; a.y2 = o.y2 + dy; } }
    } else if (a.t === 'linea') { a.x2 = o.x2 + dx; a.y2 = o.y2 + dy; }
    else if (a.t === 'texto') { const c = caja(o); a.tamano = Math.max(5, Math.round(o.tamano * (c.h + dy) / c.h)); }
    else if (a.t === 'pluma') {
      const c = caja(o), fx = Math.max(.05, (c.w + dx) / (c.w || 1)), fy = Math.max(.05, (c.h + dy) / (c.h || 1));
      a.pts = o.pts.map(([px, py]) => [c.x + (px - c.x) * fx, c.y + (py - c.y) * fy]);
    } else {
      a.w = Math.max(4, o.w + dx);
      a.h = a.t === 'img' && !e.shiftKey ? a.w * o.h / o.w : Math.max(4, o.h + dy);
    }
  }
  dibujar();
};
capa.onpointerup = capa.onpointercancel = () => {
  if (!arrastre) return;
  if (arrastre.modo === 'crear') {
    const a = anots().at(-1), c = caja(a);
    if (c.w < 2 && c.h < 2) { anots().pop(); E.pasado.pop(); dibujar(); }
  }
  arrastre = null; estado();
};
capa.ondblclick = e => {
  const f = e.target.closest('[data-i]');
  if (herr === 'sel' && f && anots()[f.dataset.i].t === 'texto') escribir(structuredClone(anots()[f.dataset.i]), +f.dataset.i);
};

// ---------- Cuadro de texto ----------
let cerrar = null;
function escribir(a, indice) {
  cerrarEscritura();
  const t = el('textarea', {id: 'escribir', value: a.texto, placeholder: 'Escribe… (Esc o clic fuera para terminar)'});
  Object.assign(t.style, {left: a.x * E.escala + 'px', top: a.y * E.escala + 'px', font: fuenteCss(a, a.tamano * E.escala), color: a.color, width: Math.max(180, caja({...a, texto: a.texto || ' '}).w * E.escala + 30) + 'px'});
  const alto = () => t.style.height = (t.value.split('\n').length * a.tamano * 1.2 * E.escala + 8) + 'px';
  alto(); t.oninput = alto;
  cerrar = () => {
    cerrar = null;
    const texto = t.value.replace(/\s+$/, '');
    t.remove();
    if (indice == null && texto) { recordar(); anots().push({...a, texto}); E.sel = anots().length - 1; }
    else if (indice != null && texto !== a.texto) { recordar(); texto ? anots()[indice].texto = texto : anots().splice(indice, 1); }
    dibujar(); estado();
  };
  t.onkeydown = e => { e.stopPropagation(); if (e.key === 'Escape') { e.preventDefault(); cerrarEscritura(); } };
  hoja.append(t);
  setTimeout(() => t.focus());
}
function cerrarEscritura() { if (cerrar) cerrar(); }

// ---------- Volcar las anotaciones al PDF ----------
const color = h => rgb(...[1, 3, 5].map(i => parseInt(h.slice(i, i + 2), 16) / 255));
let sinSoporte = false;
function legible(fuente, texto) {
  return [...texto.replace(/\t/g, '    ')].map(c => { try { fuente.encodeText(c); return c; } catch { sinSoporte = true; return '?'; } }).join('');
}
async function volcar(doc, todas) {
  const fuentes = {}, imagenes = new Map();
  for (const [n, lista] of Object.entries(todas)) {
    if (!lista.length) continue;
    const page = doc.getPage(+n), {r, P} = geometria(page);
    for (const a of lista) {
      const linea = (p, q) => page.drawLine({start: P(...p), end: P(...q), thickness: a.grosor, color: color(a.color), opacity: a.opacidad, lineCap: LineCapStyle.Round});
      if (a.t === 'pluma') a.pts.slice(1).forEach((p, i) => linea(a.pts[i], p));
      else if (a.t === 'linea') { linea([a.x, a.y], [a.x2, a.y2]); if (a.flecha) puntas(a).forEach(p => linea([a.x2, a.y2], p)); }
      else if (a.t === 'texto') {
        const f = fuentes[a.fuente] ||= await doc.embedFont(a.fuente);
        a.texto.split('\n').forEach((l, i) => page.drawText(legible(f, l), {...P(a.x, a.y + a.tamano * (.9 + i * 1.2)), size: a.tamano, font: f, color: color(a.color), opacity: a.opacidad, rotate: degrees(r)}));
      } else if (a.t === 'img') {
        let img = imagenes.get(a.datos);
        if (!img) imagenes.set(a.datos, img = await (a.datos.startsWith('data:image/jpeg') ? doc.embedJpg(a.datos) : doc.embedPng(a.datos)));
        page.drawImage(img, {...P(a.x, a.y + a.h), width: a.w, height: a.h, opacity: a.opacidad, rotate: degrees(r)});
      } else if (a.t === 'elipse') {
        const rx = a.w / 2, ry = a.h / 2;
        page.drawEllipse({...P(a.x + rx, a.y + ry), xScale: r % 180 ? ry : rx, yScale: r % 180 ? rx : ry, borderColor: color(a.color), borderWidth: a.grosor, borderOpacity: a.opacidad, opacity: 0});
      } else {
        const p = P(a.x, a.y), q = P(a.x + a.w, a.y + a.h);
        const box = {x: Math.min(p.x, q.x), y: Math.min(p.y, q.y), width: Math.abs(q.x - p.x), height: Math.abs(q.y - p.y)};
        if (a.t === 'rect') page.drawRectangle({...box, borderColor: color(a.color), borderWidth: a.grosor, borderOpacity: a.opacidad, opacity: 0});
        else page.drawRectangle({...box, color: color(a.color), opacity: a.opacidad, blendMode: a.t === 'resaltar' ? BlendMode.Multiply : BlendMode.Normal});
      }
    }
  }
}

// Todo cambio de páginas pasa por aquí: fija las anotaciones, aplica y vuelve a dibujar.
async function modificar(fn, mensaje) {
  if (ocupado) return;
  cerrarEscritura();
  ocupado = true;
  const antes = foto();
  try {
    const doc = await PDFDocument.load(E.bytes);
    sinSoporte = false;
    await volcar(doc, E.anots);
    const res = await fn(doc) || {};
    E.bytes = await doc.save();
    E.doc = await PDFDocument.load(E.bytes);
    E.pasado.push(antes); if (E.pasado.length > 30) E.pasado.shift();
    E.futuro = []; E.anots = {}; E.sel = null; E.sucio = true;
    E.pag = Math.max(0, Math.min(res.pag ?? E.pag, E.doc.getPageCount() - 1));
    E.marcadas = new Set(res.marcadas ?? [E.pag]);
    await subir();
    tiras();
    if (mensaje) toast(mensaje);
    if (sinSoporte) toast('Algunos símbolos no existen en la fuente y se cambiaron por «?».', true);
  } catch (e) { toast('No se pudo aplicar el cambio: ' + e.message, true); }
  finally { ocupado = false; mostrar(); }
}

// ---------- Páginas ----------
const marcadas = () => [...E.marcadas].sort((a, b) => a - b);
function tiras() {
  $('tiras').replaceChildren(...E.doc.getPages().map((_, i) => {
    const t = el('div', {className: 'tira', draggable: true}, el('img', {src: imagen(i + 1, 180), loading: 'lazy', alt: '', draggable: false}), String(i + 1));
    t.onclick = e => {
      cerrarEscritura();
      if (e.ctrlKey || e.metaKey) { E.marcadas.has(i) && E.marcadas.size > 1 ? E.marcadas.delete(i) : E.marcadas.add(i); }
      else if (e.shiftKey) { E.marcadas = new Set(); for (let k = Math.min(i, E.pag); k <= Math.max(i, E.pag); k++) E.marcadas.add(k); }
      else E.marcadas = new Set([i]);
      if (!e.shiftKey) E.pag = i;
      E.sel = null; mostrar();
    };
    t.ondragstart = e => e.dataTransfer.setData('text/pagina', i);
    t.ondragover = e => { e.preventDefault(); t.classList.add('sobre'); };
    t.ondragleave = () => t.classList.remove('sobre');
    t.ondrop = e => {
      e.preventDefault(); t.classList.remove('sobre');
      const de = e.dataTransfer.getData('text/pagina');
      if (de !== '' && +de !== i) mover(+de, i);
    };
    return t;
  }));
}
const mover = (de, a) => modificar(doc => {
  if (a < 0 || a >= doc.getPageCount()) return;
  const p = doc.getPage(de);
  doc.removePage(de); doc.insertPage(a, p);
  return {pag: a};
});
const girar = g => modificar(doc => {
  marcadas().forEach(i => { const p = doc.getPage(i); p.setRotation(degrees((p.getRotation().angle + g + 360) % 360)); });
  return {marcadas: marcadas()};
});
function borrar() {
  const m = marcadas();
  if (m.length >= E.doc.getPageCount()) return toast('El PDF debe conservar al menos una página.', true);
  if (!confirm(m.length > 1 ? `¿Eliminar ${m.length} páginas?` : `¿Eliminar la página ${m[0] + 1}?`)) return;
  modificar(doc => { m.reverse().forEach(i => doc.removePage(i)); return {pag: m.at(-1)}; }, 'Páginas eliminadas.');
}
const duplicar = () => modificar(async doc => {
  const m = marcadas(), copias = await doc.copyPages(doc, m), en = m.at(-1) + 1;
  copias.forEach((p, k) => doc.insertPage(en + k, p));
  return {pag: en};
}, 'Páginas duplicadas.');
const enBlanco = () => modificar(doc => {
  const g = geometria(doc.getPage(E.pag));
  doc.insertPage(E.pag + 1, [g.W, g.H]);
  return {pag: E.pag + 1};
});

function archivos(accept, varios) {
  return new Promise(res => {
    const i = el('input', {type: 'file', accept, multiple: varios});
    i.onchange = () => res([...i.files]);
    i.click();
  });
}
const comoDataUrl = f => new Promise((res, rej) => { const r = new FileReader(); r.onload = () => res(r.result); r.onerror = rej; r.readAsDataURL(f); });
// Cualquier formato de imagen del navegador se convierte a PNG o se deja en JPEG.
async function leerImagen(f) {
  const img = await createImageBitmap(f);
  if (f.type === 'image/jpeg' && f.size < 4e6) {
    // Las fotos con orientación EXIF se redibujan para que no salgan giradas.
    const c = el('canvas', {width: img.width, height: img.height});
    c.getContext('2d').drawImage(img, 0, 0);
    return {datos: c.toDataURL('image/jpeg', .92), w: img.width, h: img.height};
  }
  const k = Math.min(1, 2600 / Math.max(img.width, img.height));
  const c = el('canvas', {width: Math.round(img.width * k), height: Math.round(img.height * k)});
  c.getContext('2d').drawImage(img, 0, 0, c.width, c.height);
  return {datos: c.toDataURL(f.type === 'image/jpeg' ? 'image/jpeg' : 'image/png', .92), w: c.width, h: c.height};
}
async function unir() {
  const fs = await archivos('application/pdf,image/*', true);
  if (!fs.length) return;
  await modificar(async doc => {
    let en = E.pag + 1;
    for (const f of fs) {
      if (f.type === 'application/pdf' || /\.pdf$/i.test(f.name)) {
        const otro = await PDFDocument.load(await f.arrayBuffer());
        for (const p of await doc.copyPages(otro, otro.getPageIndices())) doc.insertPage(en++, p);
      } else {
        const g = geometria(doc.getPage(E.pag)), im = await leerImagen(f);
        const img = await (im.datos.startsWith('data:image/jpeg') ? doc.embedJpg(im.datos) : doc.embedPng(im.datos));
        const p = doc.insertPage(en++, [g.W, g.H]), k = Math.min(g.W / im.w, g.H / im.h);
        p.drawImage(img, {x: (g.W - im.w * k) / 2, y: (g.H - im.h * k) / 2, width: im.w * k, height: im.h * k});
      }
    }
    return {pag: E.pag + 1};
  }, 'Archivos añadidos.');
}

function descargar(bytes, nombre) {
  const url = URL.createObjectURL(new Blob([bytes], {type: 'application/pdf'}));
  el('a', {href: url, download: nombre}).click();
  setTimeout(() => URL.revokeObjectURL(url), 30000);
}
async function final() {
  cerrarEscritura();
  const doc = await PDFDocument.load(E.bytes);
  sinSoporte = false;
  await volcar(doc, E.anots);
  const bytes = await doc.save();
  if (sinSoporte) toast('Algunos símbolos no existen en la fuente y se cambiaron por «?».', true);
  return bytes;
}
async function extraerPaginas() {
  const todo = await PDFDocument.load(await final()), nuevo = await PDFDocument.create();
  (await nuevo.copyPages(todo, marcadas())).forEach(p => nuevo.addPage(p));
  descargar(await nuevo.save(), `${E.d.titulo} (páginas ${marcadas().map(i => i + 1).join(', ').slice(0, 40)}).pdf`);
}
async function guardar() {
  try {
    const r = await fetch('/editado?ruta=' + encodeURIComponent(E.d.ruta), {method: 'POST', headers: {'Content-Type': 'application/pdf'}, body: await final()});
    const res = await r.json();
    if (!r.ok) throw new Error(res.error);
    E.sucio = false; E.d.editado = true;
    toast('Guardado como copia en ' + res.archivo);
  } catch (e) { toast('No se pudo guardar: ' + e.message, true); }
}

// ---------- Ventanas de opciones ----------
function modal(titulo, cuerpo, aplicar, textoBoton = 'Aplicar') {
  const m = $('modal');
  m.replaceChildren(el('h3', {textContent: titulo, style: 'margin-top:0'}), el('div', {className: 'campos'}, ...cuerpo),
    el('div', {className: 'pie'}, boton('Cancelar', () => m.close()), boton(textoBoton, () => { m.close(); aplicar(); }, {className: 'primario'})));
  m.showModal();
}
function campo(rotulo, valor = '', tipo = 'text') {
  const i = el('input', {type: tipo, value: valor});
  if (tipo === 'checkbox') i.checked = !!valor;
  return [el('label', {}, rotulo + ' ', i), i];
}
function lista(rotulo, opciones, valor) {
  const s = el('select', {}, ...opciones.map(([v, t]) => el('option', {value: v, textContent: t})));
  s.value = valor;
  return [el('label', {}, rotulo, s), s];
}
const alcance = () => lista('Páginas', [['todas', 'Todas'], ['marcadas', 'Solo las seleccionadas']], 'todas');
const indices = (doc, s) => s.value === 'todas' ? doc.getPageIndices() : marcadas();

function marcaDeAgua() {
  const [l1, texto] = campo('Texto', 'BORRADOR'), [l2, tam] = campo('Tamaño', 60, 'number'), [l3, op] = campo('Opacidad (%)', 20, 'number'), [l4, donde] = alcance();
  modal('Marca de agua', [l1, l2, l3, l4], () => modificar(async doc => {
    const f = await doc.embedFont(StandardFonts.HelveticaBold), t = legible(f, texto.value), s = +tam.value || 60;
    for (const i of indices(doc, donde)) {
      const page = doc.getPage(i), {W, H, r, P} = geometria(page), an = f.widthOfTextAtSize(t, s), c = Math.SQRT1_2;
      // Texto centrado, subiendo a 45° en la vista.
      page.drawText(t, {...P(W / 2 - an / 2 * c + s / 3 * c, H / 2 + an / 2 * c + s / 3 * c), size: s, font: f, color: rgb(.45, .45, .45), opacity: (+op.value || 20) / 100, rotate: degrees(r + 45)});
    }
  }, 'Marca de agua añadida.'));
}
function numerar() {
  const [l1, fmt] = campo('Formato ({n} = página, {t} = total)', '{n} / {t}'), [l2, desde] = campo('Empezar en', 1, 'number'),
    [l3, pos] = lista('Posición', [['abajo-centro', 'Abajo al centro'], ['abajo-derecha', 'Abajo a la derecha'], ['arriba-derecha', 'Arriba a la derecha'], ['arriba-centro', 'Arriba al centro']], 'abajo-centro'), [l4, donde] = alcance();
  modal('Numerar páginas o encabezado', [l1, l2, l3, l4], () => modificar(async doc => {
    const f = await doc.embedFont(StandardFonts.Helvetica), lis = indices(doc, donde), ini = +desde.value || 1;
    lis.forEach((i, k) => {
      const page = doc.getPage(i), {W, H, r, P} = geometria(page);
      const t = legible(f, fmt.value.replaceAll('{n}', ini + k).replaceAll('{t}', ini + lis.length - 1)), an = f.widthOfTextAtSize(t, 10);
      const [v, h] = pos.value.split('-');
      page.drawText(t, {...P(h === 'centro' ? (W - an) / 2 : W - an - 30, v === 'arriba' ? 28 : H - 20), size: 10, font: f, color: rgb(.15, .15, .15), rotate: degrees(r)});
    });
  }, 'Numeración añadida.'));
}
function recortar() {
  const [l1, mm] = campo('Recortar de cada borde (mm)', 10, 'number'), [l2, donde] = alcance();
  modal('Recortar márgenes', [l1, l2, el('p', {textContent: 'El recorte solo oculta los bordes; no elimina el contenido del archivo.'})], () => modificar(doc => {
    const p = Math.max(0, +mm.value || 0) * 72 / 25.4;
    for (const i of indices(doc, donde)) {
      const page = doc.getPage(i), c = page.getCropBox();
      if (c.width > 2 * p + 20 && c.height > 2 * p + 20) page.setCropBox(c.x + p, c.y + p, c.width - 2 * p, c.height - 2 * p);
    }
  }, 'Márgenes recortados.'));
}
function datos() {
  const [l1, t] = campo('Título', E.doc.getTitle() || ''), [l2, a] = campo('Autor', E.doc.getAuthor() || ''), [l3, s] = campo('Asunto', E.doc.getSubject() || '');
  modal('Datos del documento', [l1, l2, l3], () => modificar(doc => { doc.setTitle(t.value); doc.setAuthor(a.value); doc.setSubject(s.value); }, 'Datos actualizados.'));
}
function formulario() {
  const campos = E.doc.getForm().getFields();
  if (!campos.length) return toast('Este PDF no tiene campos de formulario rellenables. Usa la herramienta Texto para escribir encima.');
  const filas = [], leer = [];
  for (const c of campos) {
    const nombre = c.getName();
    if (c.isReadOnly()) continue;
    if (c instanceof PDFTextField) {
      const i = el(c.isMultiline() ? 'textarea' : 'input', {value: c.getText() || '', style: 'width:100%'});
      filas.push(el('label', {}, nombre, i));
      leer.push(form => { if (i.value !== (c.getText() || '')) form.getTextField(nombre).setText(i.value); });
    } else if (c instanceof PDFCheckBox) {
      const [l, i] = campo(nombre, c.isChecked(), 'checkbox');
      filas.push(l);
      leer.push(form => i.checked ? form.getCheckBox(nombre).check() : form.getCheckBox(nombre).uncheck());
    } else if (c instanceof PDFDropdown || c instanceof PDFRadioGroup || c instanceof PDFOptionList) {
      const actual = [c.getSelected()].flat()[0] || '';
      const [l, s] = lista(nombre, [['', '—'], ...c.getOptions().map(o => [o, o])], actual);
      filas.push(l);
      const metodo = c instanceof PDFDropdown ? 'getDropdown' : c instanceof PDFRadioGroup ? 'getRadioGroup' : 'getOptionList';
      leer.push(form => { if (s.value && s.value !== actual) form[metodo](nombre).select(s.value); });
    }
  }
  const [lf, fijar] = campo('Fijar respuestas (ya no se podrán cambiar)', false, 'checkbox');
  modal('Rellenar formulario', [...filas, lf], () => modificar(doc => {
    const form = doc.getForm();
    leer.forEach(fn => fn(form));
    if (fijar.checked) form.flatten();
  }, 'Formulario actualizado.'));
}

// ---------- Imagen y firma ----------
function colocar(im, anchoMax) {
  recordar();
  const g = geometria(E.doc.getPage(E.pag)), w = Math.min(anchoMax, g.W * .8), h = w * im.h / im.w;
  anots().push({t: 'img', x: (g.W - w) / 2, y: Math.max(0, (g.H - h) / 2), w, h, datos: im.datos, opacidad: estilo.opacidad});
  herr = 'sel'; E.sel = anots().length - 1; barras(); dibujar(); estado();
}
async function insertarImagen() {
  const [f] = await archivos('image/*');
  if (f) colocar(await leerImagen(f), 300);
}
function firmar() {
  const lienzo = el('canvas', {id: 'firma', width: 900, height: 340});
  const ctx = lienzo.getContext('2d');
  Object.assign(ctx, {lineWidth: 5, lineCap: 'round', lineJoin: 'round', strokeStyle: '#10245c'});
  let dibujando = false, hay = false;
  const p = e => { const r = lienzo.getBoundingClientRect(); return [(e.clientX - r.left) * 900 / r.width, (e.clientY - r.top) * 340 / r.height]; };
  lienzo.onpointerdown = e => { dibujando = true; lienzo.setPointerCapture(e.pointerId); ctx.beginPath(); ctx.moveTo(...p(e)); };
  lienzo.onpointermove = e => { if (dibujando) { hay = true; ctx.lineTo(...p(e)); ctx.stroke(); } };
  lienzo.onpointerup = () => dibujando = false;
  const previa = guardado('firma');
  const usar = previa && boton('Usar mi última firma', () => { $('modal').close(); colocar(previa, 180); });
  const limpiar = boton('Borrar', () => { ctx.clearRect(0, 0, 900, 340); hay = false; });
  modal('Firma: dibuja con el mouse o el dedo', [lienzo, el('div', {className: 'pie'}, usar || null, limpiar)], () => {
    if (!hay) return;
    const im = {datos: lienzo.toDataURL('image/png'), w: 900, h: 340};
    guardado('firma', im);
    colocar(im, 180);
  }, 'Insertar firma');
}

// ---------- Barras de herramientas ----------
let ui = {};
function barras() {
  ui.deshacer = boton('↶ Deshacer', () => { cerrarEscritura(); viajar(E.pasado, E.futuro); });
  ui.rehacer = boton('↷ Rehacer', () => { cerrarEscritura(); viajar(E.futuro, E.pasado); });
  $('e-archivo').replaceChildren(ui.deshacer, ui.rehacer, sep(),
    boton('−', () => { zoom = Math.max(.3, zoom / 1.25); mostrar(); }, {title: 'Alejar'}),
    boton('Ajustar', () => { zoom = 1; mostrar(); }),
    boton('+', () => { zoom = Math.min(5, zoom * 1.25); mostrar(); }, {title: 'Acercar'}), sep(),
    boton('Guardar copia', guardar, {className: 'activo', title: 'Ctrl+S'}),
    boton('Descargar', async () => descargar(await final(), E.d.titulo + ' (editado).pdf')),
    boton('Cerrar', salir));

  const cambiar = (clave, valor) => {
    estilo[clave] = valor;
    const a = E.sel != null && anots()[E.sel];
    const sirve = a && (clave === 'color' ? a.t !== 'img' : clave === 'opacidad' ? a.t !== 'tapar' : clave === 'grosor' ? 'grosor' in a : a.t === 'texto');
    if (sirve) { recordar(); a[clave] = valor; dibujar(); estado(); }
  };
  const control = (rotulo, attrs, clave, num) => {
    const i = el('input', {value: estilo[clave], ...attrs});
    i.onchange = () => cambiar(clave, num ? +i.value || estilo[clave] : i.value);
    return el('label', {}, rotulo + ' ', i);
  };
  const fuente = el('select', {title: 'Fuente'}, ...Object.entries({Helvetica: 'Helvetica', 'Helvetica-Bold': 'Helvetica negrita', 'Times-Roman': 'Times', 'Times-Bold': 'Times negrita', Courier: 'Courier'})
    .map(([v, t]) => el('option', {value: v, textContent: t})));
  fuente.value = estilo.fuente;
  fuente.onchange = () => cambiar('fuente', fuente.value);
  $('e-herr').replaceChildren(
    ...HERRAMIENTAS.map(([id, t]) => boton(t.replace(/ \(.\)/, ''), () => usarHerramienta(id), {title: t, className: herr === id ? 'activo' : ''})),
    boton('Imagen', insertarImagen), boton('Firma', firmar), sep(),
    control('Color', {type: 'color'}, 'color'),
    control('Grosor', {type: 'range', min: 1, max: 20}, 'grosor', true),
    control('Letra', {type: 'number', min: 5, max: 200, style: 'width:64px'}, 'tamano', true), fuente,
    control('Opacidad', {type: 'range', min: .1, max: 1, step: .05}, 'opacidad', true));

  ui.quitar = boton('Quitar elemento', quitar, {title: 'Supr'});
  $('e-pag').replaceChildren(ui.quitar, sep(), el('span', {textContent: 'Páginas:'}),
    boton('⟲ Girar', () => girar(-90)), boton('⟳ Girar', () => girar(90)),
    boton('↑ Subir', () => mover(E.pag, E.pag - 1)), boton('↓ Bajar', () => mover(E.pag, E.pag + 1)),
    boton('Duplicar', duplicar), boton('Eliminar', borrar), boton('En blanco', enBlanco),
    boton('Añadir PDF o imágenes', unir), boton('Extraer seleccionadas', extraerPaginas), sep(),
    el('span', {textContent: 'Documento:'}),
    boton('Marca de agua', marcaDeAgua), boton('Numerar', numerar), boton('Recortar', recortar),
    boton('Formulario', formulario), boton('Datos', datos));
  estado();
}
function estado() {
  if (!ui.deshacer) return;
  ui.deshacer.disabled = !E.pasado.length;
  ui.rehacer.disabled = !E.futuro.length;
  ui.quitar.disabled = E.sel == null || !anots()[E.sel];
}
function usarHerramienta(id) {
  cerrarEscritura();
  herr = id; E.sel = null;
  barras(); dibujar();
  capa.style.cursor = id === 'sel' ? 'default' : id === 'texto' ? 'text' : 'crosshair';
}
function quitar() {
  if (E.sel == null || !anots()[E.sel]) return;
  recordar(); anots().splice(E.sel, 1); E.sel = null; dibujar(); estado();
}
function salir() {
  cerrarEscritura();
  if (E.sucio && !confirm('Hay cambios sin guardar. ¿Cerrar de todos modos?')) return;
  E.sucio = false;
  $('editor').close();
}
$('editor').oncancel = e => { e.preventDefault(); if (cerrar) cerrarEscritura(); else salir(); };
$('editor').onclose = () => { E = null; ui = {}; pintar(); };
addEventListener('beforeunload', e => { if (E && (E.sucio || hayAnots() && E.sucio)) e.preventDefault(); });
addEventListener('resize', () => E && $('editor').open && mostrar());
addEventListener('keydown', e => {
  if (!E || !$('editor').open || $('modal').open || /^(INPUT|TEXTAREA|SELECT)$/.test(e.target.tagName)) return;
  const t = e.key.toLowerCase(), ctrl = e.ctrlKey || e.metaKey;
  if (ctrl && t === 'z') { e.preventDefault(); e.shiftKey ? viajar(E.futuro, E.pasado) : viajar(E.pasado, E.futuro); }
  else if (ctrl && t === 'y') { e.preventDefault(); viajar(E.futuro, E.pasado); }
  else if (ctrl && t === 's') { e.preventDefault(); guardar(); }
  else if (ctrl) return;
  else if (e.key === 'Delete' || e.key === 'Backspace') { e.preventDefault(); quitar(); }
  else if (e.key === 'PageDown' && E.pag < E.doc.getPageCount() - 1) { e.preventDefault(); E.pag++; E.marcadas = new Set([E.pag]); E.sel = null; mostrar(); }
  else if (e.key === 'PageUp' && E.pag > 0) { e.preventDefault(); E.pag--; E.marcadas = new Set([E.pag]); E.sel = null; mostrar(); }
  else if (TECLAS[t]) usarHerramienta(TECLAS[t]);
});
})();
