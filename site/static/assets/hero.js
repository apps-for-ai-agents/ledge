(() => {
  'use strict';
  const root = document.querySelector('[data-hero]');
  if (!root) return;
  const screen = root.querySelector('.screen');
  const canvas = screen.querySelector('canvas');
  const pill = root.querySelector('.pill');
  const steps = [...root.querySelectorAll('.steps li')];
  const red = screen.querySelector('.lbl.red');
  const blue = screen.querySelector('.lbl.blue');
  const green = screen.querySelector('.lbl.green');
  const win = root.querySelector('.win');
  const base = root.dataset.hero;
  const still = matchMedia('(prefers-reduced-motion: reduce)');
  const TICK = 1000 / 60;
  const HOLD = 30;
  const SLIDE = 56;

  let d, atlas, plate, ctx, W, H, k;
  let shots = [], total = 0, clock = 0, last = 0, raf = 0, seen = false, ready = false;
  let jumpFrom = 0, apexAt = 0, redDots = [], apex = null, lastKey = '';

  const load = (src) => new Promise((ok, no) => {
    const i = new Image();
    i.decoding = 'async';
    i.onload = () => ok(i);
    i.onerror = no;
    i.src = base + src;
  });

  const ease = (t) => (t < 0.5 ? 4 * t * t * t : 1 - Math.pow(-2 * t + 2, 3) / 2);
  const clamp = (v) => Math.min(1, Math.max(0, v));

  function blit(e, dy) {
    if (!e) return;
    const r = d.atlas[e[0]];
    const x0 = Math.round(e[1] * k), y0 = Math.round((e[2] + dy) * k);
    const x1 = Math.round((e[1] + r[2]) * k), y1 = Math.round((e[2] + dy + r[3]) * k);
    ctx.drawImage(atlas, r[0], r[1], r[2], r[3], x0, y0, x1 - x0, y1 - y0);
  }

  function slideOf(seg, i) {
    if (seg === 'win') return 1;
    if (seg === 'fix') return ease(clamp((i - HOLD) / SLIDE));
    return 0;
  }

  function paint(seg, i) {
    const f = d[seg].frames[i];
    const fixed = seg === 'win';
    const e = slideOf(seg, i);
    const dy = fixed ? 0 : (d.plat_f[2] - d.plat_b[2]) * e;
    ctx.drawImage(plate, 0, 0, W, H);
    blit(fixed ? d.plat_f : d.plat_b, dy);
    if (f.c[0]) blit(f.c[0], dy);
    blit(f.f, dy);
    for (let n = 1; n < f.c.length; n++) blit(f.c[n], 0);
    blit(f.p, 0);
  }

  function dot(x, y, fill, ring) {
    ctx.beginPath();
    ctx.arc(x * k, y * k, 1.35 * k, 0, Math.PI * 2);
    ctx.fillStyle = fill;
    ctx.fill();
    ctx.lineWidth = Math.max(1, k * 0.4);
    ctx.strokeStyle = ring;
    ctx.stroke();
  }

  function trail(seg, from, upto, fill, ring, alpha) {
    if (alpha <= 0) return;
    const fr = d[seg].frames;
    ctx.globalAlpha = alpha;
    for (let i = from; i <= upto && i < fr.length; i++) if (i % 3 === 0) dot(fr[i].x, fr[i].y, fill, ring);
    ctx.globalAlpha = 1;
  }

  function shortfall(upto, alpha) {
    if (alpha <= 0) return;
    const fr = d.try.frames;
    ctx.globalAlpha = alpha;
    for (const i of redDots) {
      if (i > upto) break;
      dot(fr[i].x, fr[i].y, '#ff5a5f', 'rgba(80,10,18,.6)');
    }
    if (upto >= apexAt) {
      const g = d.godot_px;
      const fy = d.before.from_px[1] / g;
      const yRise = (fy - d.before.rise_px / g) * k;
      const yNeed = (fy - d.before.needs_rise_px / g) * k;
      const x0 = (d.before.from_px[0] / g - 4) * k;
      const x1 = d.plat_b[1] * k;
      ctx.fillStyle = 'rgba(255,90,95,.28)';
      ctx.fillRect(x0, yNeed, x1 - x0, yRise - yNeed);
      ctx.setLineDash([k * 1.5, k * 1.1]);
      ctx.lineWidth = Math.max(1, k * 0.38);
      ctx.strokeStyle = '#ff5a5f';
      ctx.beginPath(); ctx.moveTo(x0, yRise); ctx.lineTo(x1, yRise); ctx.stroke();
      ctx.strokeStyle = 'rgba(255,255,255,.95)';
      ctx.beginPath(); ctx.moveTo(x0, yNeed); ctx.lineTo(x1, yNeed); ctx.stroke();
      ctx.setLineDash([]);
    }
    ctx.globalAlpha = 1;
  }

  function plan() {
    const A = d.try.frames.length, B = d.fix.frames.length, C = d.win.frames.length;
    shots = [
      { k: 'hold', seg: 'try', i: 0, n: 40 },
      { k: 'play', seg: 'try', n: A },
      { k: 'play', seg: 'fix', n: B },
      { k: 'fade', seg: 'win', i: 0, n: 24, prev: ['fix', B - 1] },
      { k: 'hold', seg: 'win', i: 0, n: 12 },
      { k: 'play', seg: 'win', n: C },
      { k: 'hold', seg: 'win', i: C - 1, n: 54 },
      { k: 'fade', seg: 'try', i: 0, n: 24, prev: ['win', C - 1] }
    ];
    let t = 0;
    for (const s of shots) { s.t0 = t; t += s.n; }
    total = t;
    const fr = d.try.frames;
    jumpFrom = d.try.jumps[d.try.jumps.length - 1];
    const fromY = fr[jumpFrom - 1].y;
    let lo = Infinity;
    for (let i = jumpFrom; i < fr.length; i++) {
      if (fr[i].y > fromY + 0.5) break;
      if (fr[i].y < lo) { lo = fr[i].y; apexAt = i; }
      if (i % 3 === 0) redDots.push(i);
    }
    apex = { x: (fr[jumpFrom].x + d.plat_b[1]) / 2, y: (d.before.from_px[1] - d.before.needs_rise_px) / d.godot_px };
  }

  function at(t) {
    t = ((t % total) + total) % total;
    for (const s of shots) if (t < s.t0 + s.n) return { s, i: s.k === 'play' ? Math.floor(t - s.t0) : s.i, u: (t - s.t0) / s.n };
    return { s: shots[0], i: 0, u: 0 };
  }

  function overlay(seg, i, alpha) {
    if (seg === 'try') {
      trail('try', 1, Math.min(i, jumpFrom - 1), '#ffffff', 'rgba(20,24,40,.55)', 0.95 * alpha);
      if (i >= jumpFrom) shortfall(i, alpha);
    } else if (seg === 'fix') {
      const fade = 1 - clamp((i - HOLD) / 20);
      trail('try', 1, jumpFrom - 1, '#ffffff', 'rgba(20,24,40,.55)', 0.95 * fade * alpha);
      shortfall(d.try.frames.length, fade * alpha);
    } else {
      trail('win', 1, i, '#5fe08f', 'rgba(8,50,26,.6)', alpha);
    }
  }

  function ui(seg, i) {
    let key, p, s, cls, r = false, b = false, g = false;
    if (seg === 'try') {
      const failed = i >= apexAt;
      p = failed ? 'err' : 'work';
      s = failed ? d.before.summary : 'level_check';
      cls = p;
      key = 0;
      r = failed;
    } else if (seg === 'fix') {
      const moving = i >= HOLD;
      p = moving ? 'work' : 'err';
      s = moving ? 'level_edit' : d.before.summary;
      cls = p;
      key = moving ? 1 : 0;
      r = !moving;
      b = i >= HOLD - 4;
    } else {
      const done = i >= d.win.won;
      p = done ? 'ok' : 'work';
      s = done ? d.after.summary : 'winning inputs';
      cls = p;
      key = 2;
      g = done;
    }
    const sig = [p, s, key, cls, r, b, g].join('|');
    if (sig === lastKey) return;
    lastKey = sig;
    pill.className = 'pill ' + p;
    pill.textContent = s;
    steps.forEach((li, n) => { li.className = n === key ? 'on ' + cls : ''; });
    red.classList.toggle('on', r);
    blue.classList.toggle('on', b);
    green.classList.toggle('on', g);
  }

  function draw(t) {
    const { s, i, u } = at(t);
    ctx.imageSmoothingEnabled = false;
    if (s.k === 'fade') {
      const [ps, pi] = s.prev;
      paint(ps, pi);
      overlay(ps, pi, 1 - u);
      ctx.globalAlpha = ease(u);
      paint(s.seg, s.i);
      ctx.globalAlpha = 1;
      ui(s.seg === 'win' ? 'fix' : 'try', s.seg === 'win' ? HOLD + SLIDE : 0);
      return;
    }
    paint(s.seg, i);
    overlay(s.seg, i, 1);
    ui(s.seg, i);
    if (s.seg === 'fix') {
      const dy = (d.plat_f[2] - d.plat_b[2]) * slideOf('fix', i);
      const r = d.atlas[d.plat_b[0]];
      place(blue, d.plat_b[1] + r[2] / 2, d.plat_b[2] + dy - 3);
    }
  }

  const halves = new Map();
  let sw = 0, sh = 0;

  function place(el, x, y) {
    if (!halves.has(el)) halves.set(el, el.offsetWidth / 2 + 6);
    const half = halves.get(el);
    const px = Math.max(half, Math.min(sw - half, x / d.w * sw));
    el.style.left = px.toFixed(1) + 'px';
    el.style.top = (y / d.h * sh).toFixed(1) + 'px';
  }

  function pin() {
    halves.clear();
    sw = screen.clientWidth;
    sh = screen.clientHeight;
    const g = d.win.frames[d.win.won];
    place(green, g.x, g.y - 13);
    place(red, apex.x, apex.y - 4);
    const r = d.atlas[d.plat_b[0]];
    place(blue, d.plat_b[1] + r[2] / 2, d.plat_b[2] - 3);
  }

  function size() {
    const r = screen.getBoundingClientRect();
    const dpr = Math.min(window.devicePixelRatio || 1, 2);
    W = Math.max(2, Math.round(r.width * dpr));
    H = Math.max(1, Math.round(W * d.h / d.w));
    if (canvas.width !== W || canvas.height !== H) { canvas.width = W; canvas.height = H; }
    k = W / d.w;
  }

  function frame(now) {
    raf = 0;
    if (!seen || document.hidden) return;
    clock += Math.min(100, now - last) / TICK;
    last = now;
    draw(clock);
    raf = requestAnimationFrame(frame);
  }

  function run() {
    if (!ready || raf || !seen || document.hidden || still.matches) return;
    last = performance.now();
    raf = requestAnimationFrame(frame);
  }

  function stop() {
    if (raf) cancelAnimationFrame(raf);
    raf = 0;
  }

  function rest() {
    const C = d.win.frames.length - 1;
    ctx.imageSmoothingEnabled = false;
    paint('win', C);
    overlay('win', C, 1);
    ui('win', C);
  }

  async function boot() {
    try {
      const [j, a, p] = await Promise.all([fetch(base + 'hero.json').then((r) => r.json()), load('atlas.png'), load('plate.png')]);
      d = j; atlas = a; plate = p;
    } catch (e) {
      return;
    }
    ctx = canvas.getContext('2d', { alpha: false });
    plan();
    size();
    pin();
    ready = true;
    if (still.matches) rest(); else draw(0);
    screen.classList.add('live');
    run();
  }

  new IntersectionObserver((es) => {
    seen = es[es.length - 1].isIntersecting;
    if (seen) run(); else stop();
  }, { rootMargin: '60px' }).observe(screen);
  document.addEventListener('visibilitychange', () => { if (document.hidden) stop(); else run(); });
  let rs = 0;
  addEventListener('resize', () => {
    if (!ready || rs) return;
    rs = requestAnimationFrame(() => {
      rs = 0;
      size();
      pin();
      if (still.matches) rest(); else draw(clock);
    });
  });
  still.addEventListener('change', () => {
    if (!ready) return;
    if (still.matches) { stop(); rest(); } else run();
  });

  if (win && matchMedia('(hover: hover) and (pointer: fine)').matches) {
    let pending = 0;
    root.addEventListener('pointermove', (e) => {
      if (still.matches || pending) return;
      pending = requestAnimationFrame(() => {
        pending = 0;
        const r = win.getBoundingClientRect();
        const x = clamp((e.clientX - r.left) / r.width) - 0.5;
        const y = clamp((e.clientY - r.top) / r.height) - 0.5;
        win.style.transform = `rotateY(${(x * 5).toFixed(2)}deg) rotateX(${(-y * 3.5).toFixed(2)}deg)`;
      });
    });
    root.addEventListener('pointerleave', () => { win.style.transform = ''; });
  }

  const start = () => setTimeout(boot, 0);
  if (document.readyState === 'complete') start();
  else addEventListener('load', start, { once: true });
})();
