// Traducción en el lector: cada página se traduce al mirarla, con el traductor de Firefox (sin tokens) o con IA. Usa $, el, toast, lib, ir y leer de index.html.
(() => {
  const idiomas = [['', '🌐 Original'], ['es', 'Español'], ['en', 'Inglés'], ['pt', 'Portugués'], ['fr', 'Francés'], ['de', 'Alemán'], ['it', 'Italiano']];
  const sel = el('select', {title: 'Traducir las páginas que vas leyendo'}, ...idiomas.map(([v, t]) => new Option(t, v)));
  const normal = () => new Option('⚡ Normal (sin tokens)', 'normal');
  const motor = el('select', {title: 'Con qué traducir'}, normal());
  // Las IA instaladas y sus modelos; se usa lo último elegido o lo que diga preferencias.json.
  const motoresListos = fetch('/ia').then(r => r.json()).then(ias => {
    motor.replaceChildren(normal(), ...ias.map(ia => el('optgroup', {label: '✨ ' + ia.nombre},
      ...ia.modelos.filter(m => m.id).map(m => new Option(`✨ ${ia.nombre} · ${m.nombre.replace('Claude ', '')}`, `ia~${ia.id}~${m.id}`)))));
    motor.value = localStorage.getItem('motorTraductor') || ias[0]?.traductor || 'normal';
    if (!motor.value) motor.value = 'normal';
  });
  const estado = el('span', {style: 'font-size:12px;opacity:.8'});
  document.head.append(el('style', {textContent: 'aside select{-webkit-appearance:none;appearance:none} #libro .cinta select{-webkit-appearance:none;appearance:none;width:auto;padding:6px 12px;background:#2b2825;color:#eee7dc;border-color:#ffffff24} #hojas img.traduciendo{opacity:.45;filter:blur(1px)}'}));
  $('lupa-libro').before(sel, motor, estado);
  const enCurso = new Map(); // página → promesa, para no pedirla dos veces
  let pendientes = 0;
  const avisar = () => estado.textContent = pendientes ? 'Traduciendo…' : '';

  async function enviar(cuerpo) {
    const r = await fetch('/traducir', {method: 'POST', headers: {'Content-Type': 'application/json'}, body: JSON.stringify(cuerpo)});
    const d = await r.json();
    if (!r.ok) throw new Error(d.error);
    return d;
  }
  // Traductor de Firefox (Bergamot): corre dentro del programa; cada idioma se descarga una vez.
  const registro = [], pares = new Set();
  let traductor;
  async function prepararPar(de, a) {
    if (pares.has(de + a)) return;
    estado.textContent = 'Descargando idioma…';
    const r = await fetch(`/modelo?de=${de}&a=${a}`);
    const modelo = await r.json();
    if (!r.ok) throw new Error(modelo.error);
    for (const f of Object.values(modelo.files)) f.name = new URL('/modelos/' + f.name, location).href;
    registro.push(modelo);
    pares.add(de + a);
  }
  // Idioma del texto según sus palabras más comunes.
  const comunes = {es: 'el la los las que de y en un una para con por del se', en: 'the of and to in is you that for with on are this be',
    pt: 'o os as um uma que de e em para com não do da', fr: 'le la les des et est un une que pour dans ne pas du',
    de: 'der die das und ist nicht mit ein eine zu den von auf', it: 'il lo gli che di e un una per con non del della sono'};
  function detectar(textos, destino) {
    const palabras = textos.join(' ').toLowerCase().split(/[^\p{L}]+/u).slice(0, 600);
    const puntos = Object.entries(comunes).map(([idioma, lista]) => {
      const set = new Set(lista.split(' '));
      return [idioma, palabras.filter(p => set.has(p)).length];
    }).sort((a, b) => b[1] - a[1]);
    return puntos[0][1] ? puntos[0][0] : destino === 'es' ? 'en' : 'es';
  }
  async function traducirNormal(textos, destino) {
    const origen = detectar(textos, destino);
    if (origen === destino) return textos;
    // Entre dos idiomas distintos del inglés se pasa por el inglés.
    const pasos = origen !== 'en' && destino !== 'en' ? [[origen, 'en'], ['en', destino]] : [[origen, destino]];
    for (const [de, a] of pasos) await prepararPar(de, a);
    if (!traductor) {
      const {TranslatorBacking, LatencyOptimisedTranslator} = await import('/bergamot/translator.js');
      class Local extends TranslatorBacking {
        loadModelRegistery() { return Promise.resolve(registro); }
      }
      const opciones = {downloadTimeout: 0};
      traductor = new LatencyOptimisedTranslator(opciones, new Local(opciones));
    }
    let hechos = textos;
    for (const [from, to] of pasos) {
      const salida = [];
      for (const text of hechos) salida.push((await traductor.translate({from, to, text, html: false})).target.text);
      hechos = salida;
    }
    return hechos;
  }
  async function traducirPagina(cuerpo) {
    const d = await enviar(cuerpo);
    if (!d.textos) return;
    await enviar({...cuerpo, textos: await traducirNormal(d.textos, cuerpo.idioma)});
  }
  function pedir(pagina, idioma, con, ruta, nuevo) {
    const clave = [ruta, nuevo, idioma, con, pagina].join('|');
    if (!enCurso.has(clave)) {
      pendientes++; avisar();
      enCurso.set(clave, traducirPagina({ruta, pagina, idioma, nuevo, motor: con})
        .finally(() => { pendientes--; avisar(); enCurso.delete(clave); }));
    }
    return enCurso.get(clave);
  }
  const irBase = ir;
  window.ir = n => {
    irBase(n);
    const idioma = sel.value, con = motor.value, actual = lib;
    if (!idioma) return;
    const nuevo = Number(new URLSearchParams(actual.q).get('nuevo'));
    for (const img of $('hojas').querySelectorAll('img')) {
      const pagina = Number(img.alt.split(' ').pop());
      img.classList.add('traduciendo');
      pedir(pagina, idioma, con, actual.d.ruta, nuevo)
        .then(() => { if (img.isConnected && lib === actual && sel.value === idioma && motor.value === con) img.src = `/pagina?${actual.q}&n=${pagina}&idioma=${idioma}&motor=${con}&v=${actual.v}`; })
        .catch(e => toast(`Página ${pagina}: ${e.message}`, true))
        .finally(() => img.classList.remove('traduciendo'));
    }
  };
  sel.onchange = async () => { await motoresListos; ir(lib.n); };
  motor.onchange = () => { localStorage.setItem('motorTraductor', motor.value); ir(lib.n); };
  // Cada PDF se abre en su idioma original, para no gastar sin querer.
  const leerBase = leer;
  window.leer = (d, version) => {
    if (!$('libro').open) sel.value = '';
    return leerBase(d, version);
  };
})();
