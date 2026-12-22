(() => {
  'use strict';

  const DEMO = [
    'name: Sky steps',
    'map:',
    '############################',
    '#..........................#',
    '#..........................#',
    '#..........................#',
    '#..........................#',
    '#.....................G....#',
    '#..........o.........####..#',
    '#.........###.......o......#',
    '#...o..............###.....#',
    '#@.........................#',
    '############################',
    ''
  ].join('\n');

  const STEP = 1000 / 60;
  const KEYS = {
    ArrowLeft: 1, KeyA: 1, ArrowRight: 2, KeyD: 2, ArrowUp: 4, KeyW: 4,
    ArrowDown: 8, KeyS: 8, Space: 16, KeyZ: 16, KeyK: 16
  };
  const DEATH = [[8, 'spikes'], [16, 'enemy'], [32, 'fall']];

  const $ = (id) => document.getElementById(id);
  const enc = new TextEncoder();
  const dec = new TextDecoder();
  const stage = $('stage');
  const canvas = $('view');
  const ctx = canvas.getContext('2d');
  const ta = $('src');
  const ui = {
    name: $('name'), time: $('time'), coins: $('coins'), status: $('status'),
    summary: $('summary'), physics: $('physics'), diags: $('diags'), keys: $('keys'),
    watch: $('b-watch'), edit: $('b-edit'), pick: $('pick')
  };

  let w = null;
  let img = null;
  let ok = false;
  let mode = 'off';
  let over = false;
  let plan = null;
  let ri = 0;
  let solution = null;
  let custom = null;
  let report = null;
  let checkMs = 0;
  let pending = false;
  let watchAfter = false;
  let showTrail = false;
  let focusIdx = -1;
  let pinned = -1;
  let flashN = 0;
  let flashT = 0;
  let dirty = true;
  let acc = 0;
  let last = 0;
  let tapped = 0;
  let boot = { text: '', inputs: '' };
  let statusText = '';
  const held = new Set();

  function tag(id) {
    const el = $(id);
    return el ? el.textContent.trim() : '';
  }

  function b64(s) {
    const bin = atob(s.replace(/\s+/g, ''));
    const out = new Uint8Array(bin.length);
    for (let i = 0; i < bin.length; i++) out[i] = bin.charCodeAt(i);
    return out;
  }

  function mem(ptr, len) {
    return new Uint8Array(w.memory.buffer, ptr, len);
  }

  function call(fn, text) {
    const b = enc.encode(text);
    const p = w.alloc(b.length);
    mem(p, b.length).set(b);
    const r = fn(p, b.length);
    w.dealloc(p, b.length);
    return r;
  }

  function levelSource() {
    const t = tag('ledge-level');
    if (t) return dec.decode(b64(t));
    const q = new URLSearchParams(location.search).get('level');
    if (q) {
      try {
        let s = q.trim().replace(/ /g, '+').replace(/-/g, '+').replace(/_/g, '/');
        while (s.length % 4) s += '=';
        return dec.decode(b64(s));
      } catch (e) {
        console.warn('ledge: ?level= is not base64url, showing the demo level');
      }
    }
    return DEMO;
  }

  function header(text, key) {
    const m = text.split('map:')[0].match(new RegExp('^\\s*' + key + '\\s*:\\s*(.*?)\\s*$', 'mi'));
    return m ? m[1] : '';
  }

  function setStatus(text, cls) {
    statusText = text;
    ui.status.textContent = text;
    ui.status.className = cls || '';
  }

  function hud() {
    const t = w.frame_t();
    ui.time.textContent = (t / 60).toFixed(2) + ' s';
    ui.coins.textContent = w.coins() + '/' + w.coins_total();
  }

  function keyHelp(top) {
    const k = (s) => '<kbd>' + s + '</kbd>';
    const move = top
      ? k('&larr;') + k('&uarr;') + k('&rarr;') + k('&darr;') + ' or ' + k('WASD') + ' move'
      : k('&larr;') + k('&rarr;') + ' or ' + k('A') + k('D') + ' move, ' + k('&uarr;') + k('&darr;') + ' or ' + k('W') + k('S') + ' climb, ' + k('Space') + ' ' + k('Z') + ' ' + k('K') + ' jump';
    ui.keys.innerHTML = move + ' &middot; ' + k('R') + ' restart &middot; ' + k('P') + ' watch ' + (custom ? 'replay' : 'solver') + ' &middot; ' + k('E') + ' editor';
  }

  function loadLevel(text, inputs) {
    ta.value = text;
    ok = call(w.load, text) === 0;
    custom = null;
    solution = null;
    report = null;
    focusIdx = pinned = -1;
    showTrail = false;
    if (inputs) {
      const n = call(w.inputs, inputs);
      if (n > 0) custom = mem(w.inputs_ptr(), n).slice();
      else console.warn('ledge: could not read the replay inputs');
    }
    ui.name.textContent = header(text, 'name') || 'untitled level';
    document.title = ui.name.textContent + ' \u00b7 Ledge';
    ui.watch.textContent = custom ? 'Watch replay' : 'Watch solver';
    keyHelp(/^topdown/i.test(header(text, 'mode')));
    ui.diags.textContent = '';
    ui.physics.textContent = '';
    restart();
  }

  function restart() {
    w.reset();
    mode = ok ? 'play' : 'off';
    over = false;
    plan = null;
    ri = 0;
    acc = 0;
    tapped = 0;
    showTrail = false;
    dirty = true;
    setStatus(ok ? 'playing' : 'level has errors', ok ? '' : 'err');
  }

  function watch() {
    if (!ok) return;
    if (pending) {
      watchAfter = true;
      return;
    }
    const p = custom || solution;
    if (!p || !p.length) {
      setStatus(report ? 'solver found no route' : 'run Check first', 'err');
      return;
    }
    w.reset();
    mode = 'replay';
    plan = p;
    ri = 0;
    over = false;
    acc = 0;
    showTrail = true;
    dirty = true;
    setStatus(custom ? 'watching replay' : 'watching solver', '');
  }

  function check(trail) {
    if (pending) return;
    pending = true;
    ui.summary.textContent = 'checking';
    ui.summary.className = '';
    ui.physics.textContent = '';
    setTimeout(() => {
      const t0 = performance.now();
      try {
        const n = w.check();
        checkMs = performance.now() - t0;
        report = JSON.parse(dec.decode(mem(w.json_ptr(), n)));
        solution = mem(w.solution_ptr(), w.solution_len()).slice();
      } catch (e) {
        pending = false;
        ui.summary.textContent = 'the checker stopped: ' + e.message;
        ui.summary.className = 'err';
        return;
      }
      pending = false;
      focusIdx = pinned = -1;
      if (trail) showTrail = true;
      showReport();
      const first = report.diagnostics.findIndex((d) => d.at && d.severity === 'error');
      if (first >= 0) {
        pinned = first;
        setFocus(first, false);
      }
      dirty = true;
      if (watchAfter) {
        watchAfter = false;
        watch();
      }
    }, 30);
  }

  function showReport() {
    const r = report;
    ui.name.textContent = r.name || ui.name.textContent;
    ui.summary.textContent = r.summary;
    ui.summary.className = r.beatable ? 'ok' : 'err';
    const p = r.physics;
    const parts = [];
    if (r.played && r.mode === 'platformer') parts.push('jump ' + p.jump_tiles + ' tiles, gap ' + p.gap_tiles + ' tiles, run ' + p.run_tiles_per_s + ' tiles/s');
    if (r.played) parts.push(r.mode + ' ' + r.width + 'x' + r.height);
    parts.push('checked in ' + Math.round(checkMs) + ' ms');
    ui.physics.textContent = parts.join(' \u00b7 ');
    ui.diags.textContent = '';
    r.diagnostics.forEach((d, i) => {
      if (d.severity === 'info' && d.message === r.summary) return;
      const li = document.createElement('li');
      li.className = d.severity;
      const sev = document.createElement('span');
      sev.className = 'sev';
      sev.textContent = d.severity;
      const msg = document.createElement('div');
      msg.textContent = d.message;
      li.append(sev, msg);
      if (d.at) {
        li.dataset.i = i;
        const at = document.createElement('span');
        at.className = 'at';
        at.textContent = 'show (' + d.at[0] + ',' + d.at[1] + ')';
        msg.append(at);
      }
      if (d.fix) {
        const fix = document.createElement('div');
        fix.className = 'fix';
        fix.textContent = 'fix: ' + d.fix;
        li.append(fix);
      }
      ui.diags.append(li);
    });
  }

  function located() {
    return !!report && report.diagnostics.some((d) => d.at && d.severity !== 'info');
  }

  function setFocus(i, flash) {
    focusIdx = i;
    w.focus(i);
    flashN = flash && i >= 0 ? 6 : 0;
    flashT = performance.now();
    for (const li of ui.diags.children) li.classList.toggle('pin', li.dataset.i !== undefined && +li.dataset.i === pinned);
    dirty = true;
  }

  function markMode() {
    const trail = showTrail || mode === 'replay';
    if (trail) return 1;
    return focusIdx >= 0 || located() ? 2 : 0;
  }

  function fit() {
    const dpr = window.devicePixelRatio || 1;
    const aw = stage.clientWidth - 28;
    const ah = stage.clientHeight - 28;
    const k = Math.max(1, Math.min(6 * dpr, Math.floor(Math.min(aw * dpr / canvas.width, ah * dpr / canvas.height))));
    canvas.style.width = canvas.width * k / dpr + 'px';
    canvas.style.height = canvas.height * k / dpr + 'px';
  }

  function draw() {
    dirty = false;
    const p = w.render(markMode());
    const fw = w.frame_w();
    const fh = w.frame_h();
    if (!img || canvas.width !== fw || canvas.height !== fh) {
      canvas.width = fw;
      canvas.height = fh;
      img = ctx.createImageData(fw, fh);
      fit();
    }
    img.data.set(mem(p, fw * fh * 4));
    ctx.putImageData(img, 0, 0);
    hud();
  }

  function buttons() {
    let b = tapped;
    for (const c of held) b |= KEYS[c];
    tapped = 0;
    return b;
  }

  function finish(bits) {
    over = true;
    const secs = (w.frame_t() / 60).toFixed(2) + ' s';
    const who = mode === 'replay' ? (custom ? ' (replay)' : ' (solver)') : '';
    if (bits & 1) {
      setStatus('won in ' + secs + who, 'ok');
    } else if (bits & 2) {
      const ev = bits >> 8;
      const cause = DEATH.filter(([m]) => ev & m).map(([, n]) => n)[0] || 'unknown';
      setStatus('died: ' + cause + who, 'err');
    } else {
      setStatus('replay ended at ' + secs, 'warn');
    }
  }

  function tick() {
    if (over || mode === 'off') return;
    let b;
    if (mode === 'replay') {
      if (ri >= plan.length) {
        finish(0);
        return;
      }
      b = plan[ri++];
    } else {
      b = buttons();
    }
    const r = w.step(b);
    dirty = true;
    if (r & 3) finish(r);
  }

  function frame(now) {
    acc += Math.max(0, Math.min(now - last, 250));
    last = now;
    let n = 0;
    while (acc >= STEP) {
      acc -= STEP;
      if (++n <= 8) tick();
    }
    if (flashN > 0 && now - flashT > 140) {
      flashN--;
      flashT = now;
      w.focus(flashN % 2 ? 1 << 30 : focusIdx);
      dirty = true;
    }
    if (dirty) draw();
    requestAnimationFrame(frame);
  }

  function typing(e) {
    const t = e.target;
    return t && (t.tagName === 'TEXTAREA' || t.tagName === 'INPUT');
  }

  function toggleEditor(focus) {
    const on = document.body.classList.toggle('edit');
    ui.edit.classList.toggle('on', on);
    if (on && focus !== false) ta.focus();
    else ta.blur();
    requestAnimationFrame(fit);
  }

  function levelMenu() {
    const t = tag('ledge-levels');
    if (!t) return null;
    try {
      const cfg = JSON.parse(t);
      return cfg && Array.isArray(cfg.levels) && cfg.levels.length ? cfg : null;
    } catch (e) {
      console.warn('ledge: the level list is not JSON');
      return null;
    }
  }

  function stem(file) {
    return file.replace(/^.*\//, '').replace(/\.lvl$/, '');
  }

  async function fetchLevel(file) {
    const r = await fetch(file);
    if (!r.ok) throw new Error(file + ': ' + r.status);
    return r.text();
  }

  async function pickLevel(cfg, i) {
    const lv = cfg.levels[i];
    ui.pick.value = String(i);
    let text;
    try {
      text = await fetchLevel(lv.file);
    } catch (e) {
      setStatus('could not load ' + lv.file, 'err');
      return;
    }
    history.replaceState(null, '', '?l=' + encodeURIComponent(stem(lv.file)));
    boot = { text, inputs: '' };
    loadLevel(text, '');
    check(false);
  }

  function checkAndLoad() {
    const text = ta.value;
    loadLevel(text, text === boot.text ? boot.inputs : '');
    check(true);
  }

  addEventListener('keydown', (e) => {
    if (!w) return;
    if (typing(e)) {
      if (e.key === 'Enter' && (e.metaKey || e.ctrlKey)) {
        e.preventDefault();
        checkAndLoad();
      } else if (e.key === 'Escape') {
        e.target.blur();
      }
      return;
    }
    if (e.metaKey || e.ctrlKey || e.altKey) return;
    const b = KEYS[e.code];
    if (b) {
      e.preventDefault();
      if (!held.has(e.code)) tapped |= b;
      held.add(e.code);
      return;
    }
    if (e.repeat) return;
    if (e.code === 'KeyR') restart();
    else if (e.code === 'KeyP') watch();
    else if (e.code === 'KeyE') toggleEditor(true);
    else return;
    e.preventDefault();
  });

  addEventListener('keyup', (e) => {
    if (KEYS[e.code]) {
      held.delete(e.code);
      if (!typing(e)) e.preventDefault();
    }
  });

  addEventListener('blur', () => held.clear());

  const on = (id, fn) => $(id).addEventListener('click', (e) => {
    e.currentTarget.blur();
    if (w) fn();
  });
  on('b-restart', restart);
  on('b-watch', watch);
  on('b-check', () => check(true));
  on('b-edit', () => toggleEditor(true));
  on('b-load', checkAndLoad);

  ui.diags.addEventListener('mouseover', (e) => {
    const li = e.target.closest('li[data-i]');
    if (li && +li.dataset.i !== focusIdx) setFocus(+li.dataset.i, true);
  });
  ui.diags.addEventListener('mouseleave', () => setFocus(pinned, false));
  ui.diags.addEventListener('click', (e) => {
    const li = e.target.closest('li[data-i]');
    if (!li) return;
    const i = +li.dataset.i;
    pinned = pinned === i ? -1 : i;
    setFocus(pinned === -1 ? i : pinned, true);
  });

  new ResizeObserver(fit).observe(stage);

  async function start() {
    let bytes;
    try {
      const t = tag('ledge-wasm');
      bytes = t ? b64(t) : await (await fetch('ledge.wasm')).arrayBuffer();
      if (t && $('ledge-wasm').dataset.deflate) {
        bytes = await new Response(new Blob([bytes]).stream().pipeThrough(new DecompressionStream('deflate-raw'))).arrayBuffer();
      }
      w = (await WebAssembly.instantiate(bytes, {})).instance.exports;
    } catch (e) {
      setStatus('engine not loaded', 'err');
      ui.summary.textContent = 'Could not load ledge.wasm. Serve this folder over http, or use the single-file page from `ledge play --web`.';
      ui.summary.className = 'err';
      return;
    }
    const cfg = levelMenu();
    const q = new URLSearchParams(location.search);
    if (cfg && !tag('ledge-level') && !q.get('level')) {
      document.body.classList.add('menu');
      ui.pick.hidden = false;
      cfg.levels.forEach((lv, i) => ui.pick.append(new Option(lv.name || stem(lv.file), String(i))));
      ui.pick.addEventListener('change', () => {
        ui.pick.blur();
        pickLevel(cfg, +ui.pick.value);
      });
      const want = q.get('l');
      const i = Math.max(0, cfg.levels.findIndex((lv) => stem(lv.file) === want));
      if (cfg.editor) toggleEditor(false);
      await pickLevel(cfg, i);
    } else {
      boot = { text: levelSource(), inputs: tag('ledge-inputs') };
      loadLevel(boot.text, boot.inputs);
      if (custom) watch();
      check(false);
    }
    last = performance.now();
    requestAnimationFrame(frame);
  }

  start();
})();
