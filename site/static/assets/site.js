(() => {
  'use strict';
  const $$ = (s, r = document) => [...r.querySelectorAll(s)];
  const still = matchMedia('(prefers-reduced-motion: reduce)');

  const nav = document.querySelector('.nav');
  if (nav) {
    const onScroll = () => nav.classList.toggle('stuck', scrollY > 8);
    addEventListener('scroll', onScroll, { passive: true });
    onScroll();
  }

  const once = (els, fn, opts) => {
    if (!els.length) return;
    if (!('IntersectionObserver' in window)) { els.forEach(fn); return; }
    const io = new IntersectionObserver((es) => {
      for (const e of es) if (e.isIntersecting) { io.unobserve(e.target); fn(e.target); }
    }, opts || { rootMargin: '0px 0px -12% 0px' });
    els.forEach((el) => io.observe(el));
  };

  once($$('[data-reveal]'), (el) => el.classList.add('in'));
  once($$('.race,.sizes,.arc'), (el) => el.classList.add('go'), { rootMargin: '0px 0px -20% 0px' });
  once($$('.out.wait'), (el) => {
    const spans = $$('span', el);
    spans.forEach((s, i) => { s.style.transitionDelay = (still.matches ? 0 : i * 90) + 'ms'; });
    requestAnimationFrame(() => el.classList.remove('wait'));
  }, { rootMargin: '0px 0px -18% 0px' });

  for (const b of $$('.copy')) {
    b.addEventListener('click', async () => {
      const pre = b.parentElement.querySelector('pre');
      const text = (b.dataset.text || pre.innerText).trim() + '\n';
      try {
        await navigator.clipboard.writeText(text);
        b.textContent = 'Copied';
      } catch (e) {
        b.textContent = 'Select and copy';
      }
      setTimeout(() => { b.textContent = 'Copy'; }, 1600);
    });
  }

  for (const box of $$('[data-tabs]')) {
    const tabs = $$('[role=tab]', box);
    const pick = (t, focus) => {
      for (const o of tabs) {
        const on = o === t;
        o.setAttribute('aria-selected', on);
        o.tabIndex = on ? 0 : -1;
        document.getElementById(o.getAttribute('aria-controls')).hidden = !on;
      }
      if (focus) t.focus();
    };
    tabs.forEach((t, i) => {
      t.addEventListener('click', () => pick(t));
      t.addEventListener('keydown', (e) => {
        const d = e.key === 'ArrowRight' ? 1 : e.key === 'ArrowLeft' ? -1 : 0;
        if (d) { e.preventDefault(); pick(tabs[(i + d + tabs.length) % tabs.length], true); }
      });
    });
    const p = ((navigator.userAgentData && navigator.userAgentData.platform) || navigator.platform || '').toLowerCase();
    const want = /win/.test(p) ? 'windows' : /linux|x11/.test(p) && !/android/.test(p) ? 'linux' : /mac/.test(p) ? 'mac-arm' : '';
    const t = want && tabs.find((o) => o.dataset.os === want);
    if (t) pick(t);
  }

  for (const box of $$('[data-finds]')) {
    const tabs = $$('[role=tab]', box);
    const imgs = $$('.frame img', box);
    const cap = box.querySelector('[data-cap]');
    let cur = 0, timer = 0, visible = false, held = false;
    const pick = (i) => {
      cur = i;
      tabs.forEach((t, n) => {
        t.setAttribute('aria-selected', n === i);
        t.tabIndex = n === i ? 0 : -1;
      });
      const want = tabs[i].dataset.img;
      imgs.forEach((im) => {
        const on = im.dataset.img === want;
        if (on && im.loading === 'lazy') im.loading = 'eager';
        im.classList.toggle('on', on);
      });
      if (cap) cap.innerHTML = tabs[i].dataset.cap;
    };
    const tick = () => {
      clearTimeout(timer);
      if (!visible || held || still.matches) return;
      timer = setTimeout(() => { pick((cur + 1) % tabs.length); tick(); }, 4200);
    };
    tabs.forEach((t, i) => {
      t.addEventListener('click', () => { held = true; pick(i); clearTimeout(timer); });
      t.addEventListener('mouseenter', () => { held = true; pick(i); clearTimeout(timer); });
      t.addEventListener('keydown', (e) => {
        const d = e.key === 'ArrowDown' ? 1 : e.key === 'ArrowUp' ? -1 : 0;
        if (d) { e.preventDefault(); held = true; const n = (i + d + tabs.length) % tabs.length; pick(n); tabs[n].focus(); }
      });
    });
    box.addEventListener('mouseleave', () => { held = false; tick(); });
    new IntersectionObserver((es) => { visible = es[0].isIntersecting; tick(); }, { threshold: 0.35 }).observe(box);
  }

  for (const box of $$('[data-session]')) {
    const video = box.querySelector('video');
    const items = $$('[data-from]', box);
    if (!video) continue;
    let started = false;
    const sync = () => {
      const t = video.currentTime;
      items.forEach((li) => {
        const on = t >= +li.dataset.from && t < +li.dataset.to;
        li.classList.toggle('on', on);
      });
    };
    video.addEventListener('timeupdate', sync);
    video.addEventListener('playing', () => box.classList.add('playing'));
    const play = () => {
      if (still.matches) return;
      if (!started) {
        started = true;
        video.preload = 'auto';
      }
      const p = video.play();
      if (p && p.catch) p.catch(() => {});
    };
    new IntersectionObserver((es) => {
      if (es[0].isIntersecting) play(); else video.pause();
    }, { threshold: 0.4 }).observe(video);
    document.addEventListener('visibilitychange', () => { if (document.hidden) video.pause(); });
  }
})();
