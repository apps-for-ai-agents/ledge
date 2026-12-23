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
    ArrowDown: 8, KeyS: 8, Space: 16, KeyZ: 16, KeyK: 16,
    TouchL: 1, TouchR: 2, TouchU: 4, TouchD: 8, TouchJ: 16
  };
  const PAD = { L: 'TouchL', R: 'TouchR', U: 'TouchU', D: 'TouchD', J: 'TouchJ' };
  const DEATH = [[8, 'spikes'], [16, 'enemy'], [32, 'fall']];
  const DEFAULTS = { mode: 'platformer', jump: '3', speed: '6', enemy_speed: '2', platform_speed: '2', time: '120', coins: 'optional' };
  const NOUN = {
    '#': ['a block', 'a %-tile step', '% blocks'],
    '=': ['a one-way step', 'a %-tile one-way platform', '% one-way tiles'],
    'H': ['a ladder rung', 'a %-tile ladder', '% ladder tiles'],
    '^': ['a spike', '% spikes', '% spikes'],
    'o': ['a coin', '% coins', '% coins'],
    'k': ['a key', '% keys', '% keys'],
    'D': ['a door', '% doors', '% doors'],
    'E': ['an enemy', '% enemies', '% enemies'],
    'M': ['a moving platform', 'a %-tile moving platform', '% moving platform tiles'],
    '~': ['a track tile', 'a %-tile track', '% track tiles'],
    '|': ['a track tile', 'a %-tile track', '% track tiles'],
    'G': ['the goal', 'the goal', 'goals'],
    '@': ['the start', 'the start', 'starts']
  };

  const $ = (id) => document.getElementById(id);
  const enc = new TextEncoder();
  const dec = new TextDecoder();
  const stage = $('stage');
  const canvas = $('view');
  const ctx = canvas.getContext('2d');
  const off = document.createElement('canvas');
  const octx = off.getContext('2d');
  const ta = $('src');
  const pad = $('pad');
  const ui = {
    name: $('name'), time: $('time'), coins: $('coins'), status: $('status'),
    physics: $('physics'), diags: $('diags'), keys: $('keys'),
    watch: $('b-watch'), edit: $('b-edit'), pick: $('pick'),
    pill: $('pill'), vline: $('vline'), acts: $('acts'),
    fix: $('b-fix'), again: $('b-again'), back: $('b-back')
  };

  let w = null;
  let module = null;
  let worker = null;
  let noWorker = false;
  let seq = 0;
  let ok = false;
  let mode = 'off';
  let over = false;
  let post = 0;
  let plan = null;
  let ri = 0;
  let solution = null;
  let custom = null;
  let report = null;
  let checkMs = 0;
  let pending = false;
  let failed = '';
  let watchAfter = false;
  let trailAfter = false;
  let showTrail = false;
  let focusIdx = -1;
  let pinned = -1;
  let flashN = 0;
  let flashT = 0;
  let dirty = true;
  let acc = 0;
  let last = 0;
  let tapped = 0;
  let loaded = '';
  let boot = { text: '', inputs: '' };
  let cfg = null;
  let cur = -1;
  let edits = [];
  let editT0 = 0;
  let fixLine = '';
  let moved = false;
  let look = null;
  const cam = { x: 0, y: 0, sw: 0, sh: 0, k: 1, on: false, snap: true };
  const narrow = matchMedia('(max-width: 720px)');
  const held = new Set();
  const touches = new Map();
  const texts = new Map();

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

  function put(bytes) {
    const p = w.alloc(bytes.length);
    mem(p, bytes.length).set(bytes);
    return p;
  }

  function call(fn, text) {
    const b = enc.encode(text);
    const p = put(b);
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

  function split(text) {
    const lines = text.replace(/\r/g, '').split('\n');
    const head = {};
    const rows = [];
    let i = 0;
    for (; i < lines.length; i++) {
      const t = lines[i].trim();
      if (/^(map\s*:?|\[map\]|map\s*=)$/i.test(t)) break;
      const m = t.match(/^([a-z_]+)\s*:\s*(.*?)\s*$/i);
      if (m) head[m[1].toLowerCase()] = m[2];
    }
    for (i++; i < lines.length; i++) {
      const t = lines[i].replace(/\s+$/, '');
      if (!t) {
        if (rows.length) break;
        continue;
      }
      if (t.includes(':') || /^\s*\[?entities\]?\s*$/i.test(t)) break;
      rows.push(t.replace(/ /g, '.'));
    }
    return { head, rows };
  }

  function header(text, key) {
    return split(text).head[key] || '';
  }

  function noun(c, n, row) {
    const f = NOUN[c] || ['a `' + c + '` tile', '% `' + c + '` tiles', '% `' + c + '` tiles'];
    const s = n === 1 ? f[0] : row ? f[1] : f[2];
    return s.replace('%', String(n));
  }

  function changes(a, b) {
    const A = split(a);
    const B = split(b);
    const h = Math.max(A.rows.length, B.rows.length);
    const wd = Math.max(0, ...A.rows.map((r) => r.length), ...B.rows.map((r) => r.length));
    const at = (rows, x, y) => (rows[y] && rows[y][x]) || '.';
    const seen = new Set();
    const groups = [];
    for (let y = 0; y < h; y++) {
      for (let x = 0; x < wd; x++) {
        const o = at(A.rows, x, y);
        const n = at(B.rows, x, y);
        if (o === n || seen.has(x + ',' + y)) continue;
        const cells = [];
        const todo = [[x, y]];
        seen.add(x + ',' + y);
        while (todo.length) {
          const [cx, cy] = todo.pop();
          cells.push([cx, cy]);
          for (const [dx, dy] of [[1, 0], [-1, 0], [0, 1], [0, -1]]) {
            const nx = cx + dx;
            const ny = cy + dy;
            const key = nx + ',' + ny;
            if (nx < 0 || ny < 0 || nx >= wd || ny >= h || seen.has(key)) continue;
            if (at(A.rows, nx, ny) === o && at(B.rows, nx, ny) === n) {
              seen.add(key);
              todo.push([nx, ny]);
            }
          }
        }
        const xs = cells.map((c) => c[0]);
        const ys = cells.map((c) => c[1]);
        const x0 = Math.min(...xs);
        const y0 = Math.min(...ys);
        groups.push({
          o, n, count: cells.length, x: x0, y: y0,
          w: Math.max(...xs) - x0 + 1, h: Math.max(...ys) - y0 + 1,
          row: new Set(ys).size === 1 || new Set(xs).size === 1
        });
      }
    }
    const empty = (c) => c === '.';
    const parts = [];
    const used = new Set();
    groups.forEach((g, i) => {
      if (used.has(i)) return;
      if (empty(g.n) && g.count === 1) {
        const j = groups.findIndex((q, k) => !used.has(k) && k !== i && empty(q.o) && q.n === g.o && q.count === 1);
        if (j >= 0) {
          used.add(i).add(j);
          parts.push('moved ' + noun(g.o, 1) + ' from (' + g.x + ',' + g.y + ') to (' + groups[j].x + ',' + groups[j].y + ')');
          return;
        }
      }
      used.add(i);
      const where = ' at (' + g.x + ',' + g.y + ')';
      if (empty(g.o)) parts.push('added ' + noun(g.n, g.count, g.row) + where);
      else if (empty(g.n)) parts.push('removed ' + noun(g.o, g.count, g.row) + where);
      else parts.push('turned ' + noun(g.o, g.count, g.row) + where + ' into ' + (NOUN[g.n] ? noun(g.n, g.count, g.row).replace(/^a |^an |^\d+ /, '') : '`' + g.n + '`'));
    });
    for (const k of Object.keys(B.head)) {
      if (k === 'name' || A.head[k] === B.head[k]) continue;
      if (A.head[k] === undefined && DEFAULTS[k] === B.head[k]) continue;
      parts.push('set `' + k + ': ' + B.head[k] + '`');
    }
    if (A.rows.length !== B.rows.length || Math.max(0, ...A.rows.map((r) => r.length)) !== Math.max(0, ...B.rows.map((r) => r.length))) {
      parts.push('resized the map');
    }
    let text = '';
    if (parts.length === 1) text = parts[0];
    else if (parts.length === 2) text = parts[0] + ' and ' + parts[1];
    else if (parts.length > 2) text = parts.slice(0, 2).join(', ') + ' and ' + (parts.length - 2) + ' more change' + (parts.length > 3 ? 's' : '');
    return { rects: groups.filter((g) => !empty(g.n)), text };
  }

  function setStatus(text, cls) {
    ui.status.textContent = text;
    ui.status.className = cls || '';
  }

  function hud() {
    const t = w.frame_t();
    ui.time.textContent = (t / 60).toFixed(2) + ' s';
    ui.coins.textContent = w.coins() + '/' + w.coins_total();
  }

  function entry() {
    return cfg && cur >= 0 ? cfg.levels[cur] : null;
  }

  function keyHelp(top) {
    const k = (s) => '<kbd>' + s + '</kbd>';
    const move = top
      ? k('&larr;') + k('&uarr;') + k('&rarr;') + k('&darr;') + ' or ' + k('WASD') + ' move'
      : k('&larr;') + k('&rarr;') + ' or ' + k('A') + k('D') + ' move, ' + k('&uarr;') + k('&darr;') + ' or ' + k('W') + k('S') + ' climb, ' + k('Space') + ' ' + k('Z') + ' ' + k('K') + ' jump';
    const lv = entry();
    const fix = lv && lv.fix !== undefined ? ' &middot; ' + k('F') + ' let the agent fix it' : '';
    ui.keys.innerHTML = move + ' &middot; ' + k('R') + ' restart &middot; ' + k('P') + ' watch ' + (custom ? 'replay' : 'solver') + fix + ' &middot; ' + k('E') + ' editor';
  }

  function esc(s) {
    return String(s).replace(/[&<>"]/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' })[c]);
  }

  function headline(msg) {
    return msg.replace(/^unreachable: /, '').replace(/ \(from \(-?\d+,-?\d+\)\)$/, '');
  }

  function verdict() {
    const lv = entry();
    let pill = 'checking';
    let cls = '';
    let line = '';
    let html = false;
    if (failed) {
      pill = 'error';
      cls = 'err';
      line = failed;
    } else if (!ok) {
      pill = 'level has errors';
      cls = 'err';
      line = report ? (report.diagnostics.find((d) => d.severity === 'error') || {}).message || '' : 'fix the level text and press Check & load';
    } else if (pending || !report) {
      line = fixLine ? 'the agent ' + fixLine : 'playing every route headless';
    } else if (report.beatable === true) {
      pill = 'beatable';
      cls = 'ok';
      const coins = report.coins.collected + ' of ' + report.coins.total + ' coins';
      line = fixLine
        ? esc('the agent ' + fixLine) + '. Solver: <b>' + esc(report.time_s) + ' s</b>, ' + coins + '.'
        : 'solver finishes in <b>' + esc(report.time_s) + ' s</b> with ' + coins + '.';
      html = true;
    } else if (report.beatable === null || report.verdict === 'unknown') {
      pill = 'unknown';
      cls = 'warn';
      const d = report.diagnostics.find((x) => x.severity !== 'info');
      line = d ? headline(d.message) : 'the search stopped at its limit';
    } else {
      pill = 'not beatable';
      cls = 'err';
      const d = report.diagnostics.find((x) => x.severity === 'error');
      line = d ? headline(d.message) : report.summary;
    }
    ui.pill.textContent = pill;
    ui.pill.className = cls;
    if (html) ui.vline.innerHTML = line;
    else ui.vline.textContent = line;
    const canFix = !!lv && lv.fix !== undefined;
    const isFix = !!lv && lv.base !== undefined;
    ui.fix.hidden = !canFix;
    ui.again.hidden = !isFix || pending;
    ui.back.hidden = !isFix;
    ui.acts.hidden = ui.fix.hidden && ui.again.hidden && ui.back.hidden;
  }

  function loadLevel(text, inputs) {
    seq++;
    if (pending && worker) {
      worker.terminate();
      worker = null;
    }
    pending = false;
    failed = '';
    watchAfter = false;
    ta.value = text;
    loaded = text;
    ok = call(w.load, text) === 0;
    custom = null;
    solution = null;
    report = null;
    focusIdx = pinned = -1;
    showTrail = false;
    look = null;
    moved = false;
    if (inputs) {
      const n = call(w.inputs, inputs);
      if (n > 0) custom = mem(w.inputs_ptr(), n).slice();
      else console.warn('ledge: could not read the replay inputs');
    }
    ui.name.textContent = header(text, 'name') || 'untitled level';
    document.title = ui.name.textContent + ' \u00b7 Ledge';
    ui.watch.textContent = custom ? 'Watch replay' : 'Watch solver';
    const top = /^topdown/i.test(header(text, 'mode'));
    document.body.classList.toggle('td', top);
    keyHelp(top);
    ui.diags.textContent = '';
    ui.physics.textContent = '';
    cam.snap = true;
    restart();
    verdict();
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
    look = null;
    cam.snap = true;
    dirty = true;
    setStatus(custom ? 'watching replay' : 'watching solver', '');
  }

  function checker() {
    let ready = null;
    const te = new TextEncoder();
    const td = new TextDecoder();
    onmessage = async (e) => {
      const m = e.data;
      if (m.module) {
        ready = WebAssembly.instantiate(m.module, {});
        return;
      }
      try {
        const x = (await ready).exports;
        const b = te.encode(m.text);
        const p = x.alloc(b.length);
        new Uint8Array(x.memory.buffer, p, b.length).set(b);
        x.load(p, b.length);
        x.dealloc(p, b.length);
        const t0 = performance.now();
        const n = x.check();
        const ms = performance.now() - t0;
        const json = td.decode(new Uint8Array(x.memory.buffer, x.json_ptr(), n));
        const sol = new Uint8Array(x.memory.buffer, x.solution_ptr(), x.solution_len()).slice();
        postMessage({ seq: m.seq, json, sol, ms }, [sol.buffer]);
      } catch (err) {
        postMessage({ seq: m.seq, error: String((err && err.message) || err) });
      }
    };
  }

  function spawn() {
    if (noWorker || !module || typeof Worker === 'undefined' || typeof w.adopt !== 'function') return null;
    try {
      const url = URL.createObjectURL(new Blob(['(' + checker.toString() + ')()'], { type: 'text/javascript' }));
      const wk = new Worker(url);
      wk.onmessage = (e) => {
        const m = e.data;
        if (m.seq !== seq || wk !== worker) return;
        if (m.error) finishCheck(null, null, 0, false, m.error);
        else finishCheck(JSON.parse(m.json), m.sol, m.ms, true, '');
      };
      wk.onerror = (e) => {
        e.preventDefault();
        if (wk !== worker) return;
        console.warn('ledge: the background checker failed, checking on the page instead');
        noWorker = true;
        worker = null;
        if (pending) mainCheck(seq);
      };
      wk.postMessage({ module });
      return wk;
    } catch (e) {
      noWorker = true;
      return null;
    }
  }

  function mainCheck(my) {
    if (my !== seq) return;
    const t0 = performance.now();
    let rep;
    let sol;
    try {
      const n = w.check();
      rep = JSON.parse(dec.decode(mem(w.json_ptr(), n)));
      sol = mem(w.solution_ptr(), w.solution_len()).slice();
    } catch (e) {
      finishCheck(null, null, 0, false, e.message);
      return;
    }
    finishCheck(rep, sol, performance.now() - t0, false, '');
  }

  function check(trail) {
    seq++;
    if (pending && worker) {
      worker.terminate();
      worker = null;
    }
    pending = true;
    failed = '';
    trailAfter = trail;
    ui.physics.textContent = 'checking';
    verdict();
    const my = seq;
    const text = loaded;
    requestAnimationFrame(() => setTimeout(() => {
      if (my !== seq) return;
      if (!worker) worker = spawn();
      if (worker) worker.postMessage({ seq: my, text });
      else mainCheck(my);
    }, 0));
  }

  function spotsText(rep) {
    return rep.diagnostics.map((d) => d.at
      ? [d.severity, d.at[0], d.at[1], d.from ? d.from[0] : '-', d.from ? d.from[1] : '-', d.code].join(' ')
      : '-').join('\n');
  }

  function finishCheck(rep, sol, ms, adopt, err) {
    pending = false;
    if (err) {
      failed = 'the checker stopped: ' + err;
      ui.physics.textContent = '';
      verdict();
      return;
    }
    report = rep;
    solution = sol;
    checkMs = ms;
    if (adopt) {
      const s = enc.encode(spotsText(rep));
      const p1 = put(sol);
      const p2 = put(s);
      w.adopt(p1, sol.length, p2, s.length);
      w.dealloc(p1, sol.length);
      w.dealloc(p2, s.length);
    }
    focusIdx = pinned = -1;
    if (trailAfter) showTrail = true;
    showReport();
    const first = report.diagnostics.findIndex((d) => d.at && d.severity === 'error');
    if (first >= 0) {
      pinned = first;
      setFocus(first, false, !moved && mode === 'play');
    }
    dirty = true;
    verdict();
    if (watchAfter) {
      watchAfter = false;
      watch();
    }
  }

  function showReport() {
    const r = report;
    ui.name.textContent = r.name || ui.name.textContent;
    const p = r.physics;
    const parts = [r.summary];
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

  function setFocus(i, flash, pan) {
    focusIdx = i;
    w.focus(i);
    flashN = flash && i >= 0 ? 6 : 0;
    flashT = performance.now();
    const d = report && i >= 0 ? report.diagnostics[i] : null;
    if (pan && d && d.at) look = d.at;
    else if (!pan && moved) look = null;
    for (const li of ui.diags.children) li.classList.toggle('pin', li.dataset.i !== undefined && +li.dataset.i === pinned);
    dirty = true;
  }

  function markMode() {
    const trail = showTrail || mode === 'replay';
    if (trail) return 1;
    return focusIdx >= 0 || located() ? 2 : 0;
  }

  function tilePx() {
    const lw = w.level_w ? w.level_w() : 0;
    return lw > 0 && off.width ? off.width / lw : 16;
  }

  function fit() {
    const fw = off.width;
    const fh = off.height;
    if (!w || fw < 2 || fh < 2) return;
    const dpr = window.devicePixelRatio || 1;
    const cs = getComputedStyle(stage);
    const padY = parseFloat(cs.paddingTop) + parseFloat(cs.paddingBottom);
    const hug = narrow.matches;
    const aw = Math.max(48, stage.clientWidth - parseFloat(cs.paddingLeft) - parseFloat(cs.paddingRight));
    const ah = Math.max(48, hug ? Math.floor(innerHeight * 0.5) - padY : stage.clientHeight - padY);
    const tile = tilePx();
    const minTile = Math.max(12, Math.min(24, aw / 30));
    const fitK = Math.min(aw * dpr / fw, ah * dpr / fh);
    const minK = minTile * dpr / tile;
    let k;
    if (dpr >= 2) k = Math.min(Math.max(fitK, minK), 6 * dpr);
    else {
      const f = Math.floor(fitK);
      k = f >= minK ? Math.min(f, 6) : Math.max(1, Math.round(minK));
    }
    const cw = Math.max(1, Math.min(Math.round(fw * k), Math.floor(aw * dpr)));
    const ch = Math.max(1, Math.min(Math.round(fh * k), Math.floor(ah * dpr)));
    if (canvas.width !== cw || canvas.height !== ch) {
      canvas.width = cw;
      canvas.height = ch;
    }
    canvas.style.width = cw / dpr + 'px';
    canvas.style.height = ch / dpr + 'px';
    stage.style.height = hug ? Math.ceil(ch / dpr + padY) + 'px' : '';
    cam.k = k;
    cam.sw = Math.min(fw, cw / k);
    cam.sh = Math.min(fh, ch / k);
    cam.on = cam.sw < fw - 0.5 || cam.sh < fh - 0.5;
    cam.snap = true;
    dirty = true;
  }

  function follow(dt) {
    const fw = off.width;
    const fh = off.height;
    if (!cam.on) {
      cam.x = cam.y = 0;
      return;
    }
    const tile = tilePx();
    let tx;
    let ty;
    if (look) {
      tx = (look[0] + 0.5) * tile;
      ty = (look[1] + 0.5) * tile;
    } else {
      tx = w.player_x ? w.player_x() : fw / 2;
      ty = w.player_y ? w.player_y() : fh / 2;
    }
    const clampX = (v) => Math.max(0, Math.min(fw - cam.sw, v));
    const clampY = (v) => Math.max(0, Math.min(fh - cam.sh, v));
    let gx = cam.x;
    let gy = cam.y;
    const dzx = look ? 0 : cam.sw * 0.12;
    const dzy = look ? 0 : cam.sh * 0.14;
    const cx = cam.x + cam.sw / 2;
    const cy = cam.y + cam.sh * 0.55;
    if (cam.snap) {
      gx = tx - cam.sw / 2;
      gy = ty - cam.sh * 0.55;
    } else {
      if (tx > cx + dzx) gx = tx - dzx - cam.sw / 2;
      else if (tx < cx - dzx) gx = tx + dzx - cam.sw / 2;
      if (ty > cy + dzy) gy = ty - dzy - cam.sh * 0.55;
      else if (ty < cy - dzy) gy = ty + dzy - cam.sh * 0.55;
    }
    gx = clampX(gx);
    gy = clampY(gy);
    if (cam.snap) {
      cam.x = gx;
      cam.y = gy;
      cam.snap = false;
      return;
    }
    const a = 1 - Math.exp(-dt / (look ? 140 : 90));
    cam.x += (gx - cam.x) * a;
    cam.y += (gy - cam.y) * a;
    if (Math.abs(gx - cam.x) < 0.3) cam.x = gx;
    if (Math.abs(gy - cam.y) < 0.3) cam.y = gy;
    if (cam.x !== gx || cam.y !== gy) dirty = true;
  }

  function box(x, y, bw, bh, t, color) {
    octx.fillStyle = color;
    octx.fillRect(x - t, y - t, bw + 2 * t, t);
    octx.fillRect(x - t, y + bh, bw + 2 * t, t);
    octx.fillRect(x - t, y, t, bh);
    octx.fillRect(x + bw, y, t, bh);
  }

  function overlay(now) {
    if (!edits.length) return;
    const t = now - editT0;
    if (t < 2600) dirty = true;
    if (t < 2600 && Math.floor(t / 325) % 2 === 1) return;
    const tile = tilePx();
    for (const r of edits) {
      const x = r.x * tile;
      const y = r.y * tile;
      const bw = r.w * tile;
      const bh = r.h * tile;
      octx.fillStyle = 'rgba(130,201,138,0.22)';
      octx.fillRect(x, y, bw, bh);
      box(x, y, bw, bh, 1, '#0d2412');
      box(x - 1, y - 1, bw + 2, bh + 2, 2, '#9be0a3');
    }
  }

  function draw(now, dt) {
    dirty = false;
    const p = w.render(markMode());
    const fw = w.frame_w();
    const fh = w.frame_h();
    if (off.width !== fw || off.height !== fh) {
      off.width = fw;
      off.height = fh;
      fit();
    }
    follow(dt);
    const sx = Math.max(0, Math.min(Math.round(cam.x), Math.floor(fw - cam.sw)));
    const sy = Math.max(0, Math.min(Math.round(cam.y), Math.floor(fh - cam.sh)));
    const sw = Math.min(fw - sx, Math.ceil(cam.sw) + 1);
    const sh = Math.min(fh - sy, Math.ceil(cam.sh) + 1);
    const img = new ImageData(new Uint8ClampedArray(w.memory.buffer, p, fw * fh * 4), fw, fh);
    octx.putImageData(img, 0, 0, sx, sy, sw, sh);
    overlay(now);
    ctx.imageSmoothingEnabled = false;
    ctx.drawImage(off, sx, sy, cam.sw, cam.sh, 0, 0, canvas.width, canvas.height);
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
    post = 150;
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
    verdict();
  }

  function tick() {
    if (over) {
      if (post > 0 && w.idle) {
        post--;
        w.idle();
        dirty = true;
      }
      return;
    }
    if (mode === 'off') return;
    let b;
    if (mode === 'replay') {
      if (ri >= plan.length) {
        finish(0);
        return;
      }
      b = plan[ri++];
    } else {
      b = buttons();
      if (b && !moved) {
        moved = true;
        look = null;
      }
    }
    const r = w.step(b);
    dirty = true;
    if (r & 3) finish(r);
  }

  function frame(now) {
    const dt = Math.max(0, Math.min(now - last, 250));
    acc += dt;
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
    if (dirty) draw(now, dt);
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
      const c = JSON.parse(t);
      return c && Array.isArray(c.levels) && c.levels.length ? c : null;
    } catch (e) {
      console.warn('ledge: the level list is not JSON');
      return null;
    }
  }

  function stem(file) {
    return file.replace(/^.*\//, '').replace(/\.lvl$/, '');
  }

  async function fetchLevel(file) {
    if (texts.has(file)) return texts.get(file);
    const r = await fetch(file);
    if (!r.ok) throw new Error(file + ': ' + r.status);
    const t = await r.text();
    texts.set(file, t);
    return t;
  }

  async function pickLevel(i, play) {
    const lv = cfg.levels[i];
    ui.pick.value = String(i);
    let text;
    let base = null;
    try {
      text = await fetchLevel(lv.file);
      if (lv.base !== undefined) base = await fetchLevel(cfg.levels[lv.base].file);
    } catch (e) {
      setStatus('could not load ' + lv.file, 'err');
      return;
    }
    cur = i;
    history.replaceState(null, '', '?l=' + encodeURIComponent(stem(lv.file)));
    boot = { text, inputs: '' };
    const d = base !== null ? changes(base, text) : { rects: [], text: '' };
    edits = d.rects;
    fixLine = d.text;
    editT0 = performance.now();
    loadLevel(text, '');
    check(!!play);
    if (play) watch();
  }

  function agentFix() {
    const lv = entry();
    if (lv && lv.fix !== undefined) pickLevel(lv.fix, true);
  }

  function brokenLevel() {
    const lv = entry();
    if (lv && lv.base !== undefined) pickLevel(lv.base, false);
  }

  function checkAndLoad() {
    const text = ta.value;
    if (text !== loaded) {
      edits = [];
      fixLine = '';
    }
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
    if (b && !e.code.startsWith('Touch')) {
      e.preventDefault();
      if (!held.has(e.code)) tapped |= b;
      held.add(e.code);
      return;
    }
    if (e.repeat) return;
    if (e.code === 'KeyR') restart();
    else if (e.code === 'KeyP') watch();
    else if (e.code === 'KeyE') toggleEditor(true);
    else if (e.code === 'KeyF' && entry() && entry().fix !== undefined) agentFix();
    else return;
    e.preventDefault();
  });

  addEventListener('keyup', (e) => {
    if (KEYS[e.code]) {
      held.delete(e.code);
      if (!typing(e)) e.preventDefault();
    }
  });

  function padSync() {
    const now = new Set(touches.values());
    for (const c of Object.values(PAD)) {
      const was = held.has(c);
      const is = now.has(c);
      if (is && !was) {
        tapped |= KEYS[c];
        held.add(c);
      } else if (!is && was) {
        held.delete(c);
      }
    }
    for (const el of pad.querySelectorAll('[data-b]')) el.classList.toggle('down', now.has(PAD[el.dataset.b]));
  }

  function padKey(x, y) {
    const el = document.elementFromPoint(x, y);
    const k = el && el.closest ? el.closest('[data-b]') : null;
    return k && pad.contains(k) ? PAD[k.dataset.b] : null;
  }

  pad.addEventListener('pointerdown', (e) => {
    e.preventDefault();
    if (!w) return;
    if (e.pointerType === 'touch') document.body.classList.add('touch');
    try {
      pad.setPointerCapture(e.pointerId);
    } catch (err) {
      console.warn('ledge: no pointer capture');
    }
    if (over && touches.size === 0) restart();
    touches.set(e.pointerId, padKey(e.clientX, e.clientY));
    padSync();
  });
  pad.addEventListener('pointermove', (e) => {
    if (!touches.has(e.pointerId)) return;
    e.preventDefault();
    const c = padKey(e.clientX, e.clientY);
    if (c !== touches.get(e.pointerId)) {
      touches.set(e.pointerId, c);
      padSync();
    }
  });
  const lift = (e) => {
    if (touches.delete(e.pointerId)) padSync();
  };
  pad.addEventListener('pointerup', lift);
  pad.addEventListener('pointercancel', lift);
  pad.addEventListener('lostpointercapture', lift);
  pad.addEventListener('contextmenu', (e) => e.preventDefault());
  addEventListener('pointerdown', (e) => {
    if (e.pointerType === 'touch') document.body.classList.add('touch');
  }, { passive: true });

  addEventListener('blur', () => {
    held.clear();
    touches.clear();
    padSync();
  });

  const on = (id, fn) => $(id).addEventListener('click', (e) => {
    e.currentTarget.blur();
    if (w) fn();
  });
  on('b-restart', restart);
  on('b-watch', watch);
  on('b-check', () => check(true));
  on('b-edit', () => toggleEditor(true));
  on('b-load', checkAndLoad);
  on('b-fix', agentFix);
  on('b-again', watch);
  on('b-back', brokenLevel);

  ui.diags.addEventListener('mouseover', (e) => {
    const li = e.target.closest('li[data-i]');
    if (li && +li.dataset.i !== focusIdx) setFocus(+li.dataset.i, true, true);
  });
  ui.diags.addEventListener('mouseleave', () => setFocus(pinned, false, false));
  ui.diags.addEventListener('click', (e) => {
    const li = e.target.closest('li[data-i]');
    if (!li) return;
    const i = +li.dataset.i;
    pinned = pinned === i ? -1 : i;
    setFocus(pinned === -1 ? i : pinned, true, true);
  });

  new ResizeObserver(fit).observe(stage);
  addEventListener('resize', fit);

  async function start() {
    try {
      const t = tag('ledge-wasm');
      let bytes = t ? b64(t) : await (await fetch('ledge.wasm')).arrayBuffer();
      if (t && $('ledge-wasm').dataset.deflate) {
        bytes = await new Response(new Blob([bytes]).stream().pipeThrough(new DecompressionStream('deflate-raw'))).arrayBuffer();
      }
      module = await WebAssembly.compile(bytes);
      w = (await WebAssembly.instantiate(module, {})).exports;
    } catch (e) {
      setStatus('engine not loaded', 'err');
      failed = 'Could not load ledge.wasm. Serve this folder over http, or use the single-file page from `ledge play --web`.';
      verdict();
      return;
    }
    cfg = levelMenu();
    const q = new URLSearchParams(location.search);
    if (cfg && !tag('ledge-level') && !q.get('level')) {
      document.body.classList.add('menu');
      ui.pick.hidden = false;
      cfg.levels.forEach((lv, i) => ui.pick.append(new Option(lv.name || stem(lv.file), String(i))));
      ui.pick.addEventListener('change', () => {
        ui.pick.blur();
        pickLevel(+ui.pick.value, false);
      });
      const want = q.get('l');
      const i = Math.max(0, cfg.levels.findIndex((lv) => stem(lv.file) === want));
      await pickLevel(i, false);
    } else {
      cfg = null;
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
