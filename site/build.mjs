import { readFileSync, writeFileSync, mkdirSync, readdirSync, statSync, copyFileSync, existsSync } from 'node:fs'
import { join, dirname, relative, resolve, posix } from 'node:path'
import { fileURLToPath } from 'node:url'
import { execFileSync } from 'node:child_process'

const here = dirname(fileURLToPath(import.meta.url))
const root = join(here, '..')
const out = process.argv[2]
if (!out) {
  console.error('usage: node site/build.mjs <out-dir>')
  process.exit(2)
}
const BASE = 'https://apps-for-ai-agents.github.io/ledge/'
const PREFIX = '/ledge/'
const read = (p) => readFileSync(p, 'utf8')
const esc = (s) => String(s).replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;')
const text = (html) => html.replace(/<[^>]+>/g, '').replace(/&quot;/g, '"').replace(/&lt;/g, '<').replace(/&gt;/g, '>').replace(/&amp;/g, '&').replace(/\s+/g, ' ').trim()
const fail = (m) => { console.error('site: ' + m); process.exit(1) }

function copyDir(src, dst) {
  mkdirSync(dst, { recursive: true })
  for (const name of readdirSync(src)) {
    if (name === '.DS_Store') continue
    const s = join(src, name)
    const d = join(dst, name)
    if (statSync(s).isDirectory()) copyDir(s, d)
    else copyFileSync(s, d)
  }
}

function lastmod(paths) {
  try {
    const iso = execFileSync('git', ['log', '-1', '--format=%cs', '--', ...paths], { cwd: root, encoding: 'utf8' }).trim()
    if (iso) return iso
  } catch (e) {}
  return new Date().toISOString().slice(0, 10)
}

const hero = JSON.parse(read(join(here, 'static/assets/hero/hero.json')))
const tokens = {
  'hero.summary': hero.before.summary,
  'hero.needs': String(hero.before.needs_rise_px),
  'hero.needs_round': String(Math.round(hero.before.needs_rise_px)),
  'hero.rise': String(hero.before.rise_px),
  'hero.velocity': String(hero.before.jump_velocity),
  'hero.node': hero.before.node,
  'hero.after': hero.after.summary,
  'hero.solution': hero.solution,
  'hero.frames': String(hero.after.frames)
}

function jumpSvg(big) {
  const v = 400, g = 980, ticks = 60, speed = 300
  const pts = []
  let y = 0, vy = -v, x = 0
  pts.push([0, 0])
  for (let k = 0; k < 200; k++) {
    if (k > 0) vy += g / ticks
    y += vy / ticks
    x += speed / ticks
    if (y > 0) break
    pts.push([x, y])
  }
  const rise = -Math.min(...pts.map((p) => p[1]))
  const ideal = (v * v) / (2 * g)
  const W = big ? 640 : 520, H = big ? 250 : 190, pad = 34
  const span = Math.max(...pts.map((p) => p[0]))
  const sx = (W - pad * 2) / span, sy = (H - pad * 1.6) / 92
  const X = (px) => (pad + px * sx).toFixed(1)
  const Y = (py) => (H - pad * 0.6 + py * sy).toFixed(1)
  const T = v / g
  let path = ''
  for (let i = 0; i <= 60; i++) {
    const t = (2 * T * i) / 60
    const px = speed * t, py = -(v * t - 0.5 * g * t * t)
    path += (i ? 'L' : 'M') + X(px) + ' ' + Y(py)
  }
  const dots = pts.map((p, i) => `<circle class="d" cx="${X(p[0])}" cy="${Y(p[1])}" r="${big ? 3.2 : 2.6}" style="transition-delay:${i * 28}ms"/>`).join('')
  const yR = Y(-rise), yI = Y(-ideal), y0 = Y(0)
  return `<svg viewBox="0 0 ${W} ${H}" role="img" aria-label="The jump of Godot's CharacterBody2D template summed tick by tick: it rises ${rise.toFixed(1)} px, while v squared over 2g gives ${ideal.toFixed(1)} px">
<line class="ln" x1="${pad}" x2="${W - pad}" y1="${y0}" y2="${y0}"/>
<line class="ln" x1="${pad}" x2="${W - pad}" y1="${yR}" y2="${yR}" stroke-dasharray="2 4"/>
<line class="ln" x1="${pad}" x2="${W - pad}" y1="${yI}" y2="${yI}" stroke-dasharray="2 4"/>
<path class="p" d="${path}"/>
${dots}
<text x="${W - pad}" y="${(+yR - 8).toFixed(1)}" text-anchor="end">${rise.toFixed(1)} px, tick by tick</text>
<text x="${W - pad}" y="${(+yI + 16).toFixed(1)}" text-anchor="end">${ideal.toFixed(1)} px, v²/2g</text>
</svg>`
}

function faqLd(html) {
  const qa = []
  const re = /<details><summary>([\s\S]*?)<\/summary><div class="a">([\s\S]*?)<\/div><\/details>/g
  let m
  while ((m = re.exec(html))) qa.push({ '@type': 'Question', name: text(m[1]), acceptedAnswer: { '@type': 'Answer', text: text(m[2]) } })
  if (!qa.length) return ''
  return `<script type="application/ld+json">\n${JSON.stringify({ '@context': 'https://schema.org', '@type': 'FAQPage', mainEntity: qa })}\n</script>`
}

function crumbs(name, path) {
  return `<script type="application/ld+json">\n${JSON.stringify({ '@context': 'https://schema.org', '@type': 'BreadcrumbList', itemListElement: [
    { '@type': 'ListItem', position: 1, name: 'Ledge', item: BASE },
    { '@type': 'ListItem', position: 2, name, item: BASE + path }
  ] })}\n</script>`
}

const OG_ALT = 'Ledge finds the jump that is too high in a Godot level'
function og(url) {
  const img = BASE + 'social-preview.png'
  return [
    '<meta property="og:type" content="website">',
    '<meta property="og:site_name" content="Ledge">',
    `<meta property="og:url" content="${url}">`,
    `<meta property="og:image" content="${img}">`,
    '<meta property="og:image:width" content="1280">',
    '<meta property="og:image:height" content="640">',
    `<meta property="og:image:alt" content="${esc(OG_ALT)}">`,
    '<meta name="twitter:card" content="summary_large_image">',
    `<meta name="twitter:image" content="${img}">`,
    `<meta name="twitter:image:alt" content="${esc(OG_ALT)}">`
  ].join('\n')
}

function twitter(html) {
  const t = (html.match(/<meta property="og:title" content="([^"]*)"/) || [])[1]
  const d = (html.match(/<meta property="og:description" content="([^"]*)"/) || [])[1]
  if (!t || !d) return ''
  return `<meta name="twitter:title" content="${t}">\n<meta name="twitter:description" content="${d}">`
}

const partial = (n) => read(join(here, 'partials', n + '.html'))
const mini = (s) => s.replace(/\/\*[\s\S]*?\*\//g, '').replace(/\s*\n\s*/g, '').replace(/\s*([{};,>])\s*/g, '$1').replace(/;}/g, '}')
const css = mini(read(join(here, 'static/assets/site.css'))).replace(/url\(([a-z0-9.-]+\.woff2)\)/g, 'url({{R}}assets/$1)')
if (!css.includes('{{R}}assets/figtree.woff2')) fail('site.css: the font url was not rewritten')

copyDir(join(here, 'static'), out)
mkdirSync(join(out, 'assets/media'), { recursive: true })
copyFileSync(join(root, 'docs/hero.mp4'), join(out, 'assets/media/session.mp4'))
copyFileSync(join(root, 'docs/godot-platformer-demo.png'), join(out, 'assets/media/godot-platformer-demo.png'))
copyFileSync(join(root, 'docs/social-preview.png'), join(out, 'social-preview.png'))

const pagesDir = join(here, 'pages')
const pages = []
;(function walk(dir) {
  for (const name of readdirSync(dir)) {
    const p = join(dir, name)
    if (statSync(p).isDirectory()) walk(p)
    else if (name.endsWith('.html')) pages.push(p)
  }
})(pagesDir)

const sitemap = []
const checks = []
for (const src of pages) {
  const rel = relative(pagesDir, src).split('\\').join('/')
  const is404 = rel === '404.html'
  const path = is404 ? '' : rel.replace(/index\.html$/, '')
  const depth = path.split('/').filter(Boolean).length
  const R = is404 ? PREFIX : '../'.repeat(depth) || './'
  const key = path.replace(/\/$/, '')
  const url = BASE + path
  let html = read(src)
  const nav = partial('nav').replace(`data-nav="${key}"`, `data-nav="${key}" aria-current="page"`)
  html = html
    .replace('<!--#head-->', () => partial('head').replace('{{CSS}}', () => css))
    .replace('<!--#og-->', () => og(url) + '\n' + twitter(html))
    .replace('<!--#nav-->', () => nav)
    .replace('<!--#footer-->', () => partial('footer'))
    .replace('<!--#install-->', () => partial('install'))
    .replace('<!--#mcp-->', () => partial('mcp'))
    .replace(/<!--#arc(:big)?-->/g, (_, b) => jumpSvg(!!b))
    .replace(/<!--#crumbs:([^>]*?)-->/, (_, n) => crumbs(n, path))
  html = html.replace('<!--#faq-ld-->', () => faqLd(html))
  html = html.replace(/\{\{(hero\.[a-z_]+)\}\}/g, (_, k) => {
    if (!(k in tokens)) fail(`${rel}: unknown token ${k}`)
    return esc(tokens[k])
  })
  html = html.replace(/\{\{URL\}\}/g, url).replace(/\{\{R\}\}/g, R)
  if (/\{\{|<!--#/.test(html)) fail(`${rel}: a placeholder was left`)
  const h1 = (html.match(/<h1[\s>]/g) || []).length
  if (h1 !== 1) fail(`${rel}: ${h1} h1 elements`)
  const title = (html.match(/<title>([^<]*)<\/title>/) || [])[1] || ''
  const desc = (html.match(/<meta name="description" content="([^"]*)"/) || [])[1] || ''
  if (!title) fail(`${rel}: no title`)
  if (!is404) {
    if (title.length > 60) fail(`${rel}: title is ${title.length} characters`)
    if (desc.length < 120 || desc.length > 160) fail(`${rel}: description is ${desc.length} characters`)
    if (!html.includes(`<link rel="canonical" href="${url}">`)) fail(`${rel}: canonical must be ${url}`)
  }
  const dst = join(out, rel)
  mkdirSync(dirname(dst), { recursive: true })
  writeFileSync(dst, html)
  checks.push([dst, rel])
  if (!is404) sitemap.push({ loc: url, lastmod: lastmod([relative(root, src), 'site/partials', 'site/static/assets']) })
}

if (existsSync(join(out, 'play/index.html'))) {
  sitemap.push({ loc: BASE + 'play/', lastmod: lastmod(['web', 'scripts/build-pages.sh', 'site/levels']) })
  checks.push([join(out, 'play/index.html'), 'play/index.html'])
}
sitemap.sort((a, b) => (a.loc === BASE ? -1 : b.loc === BASE ? 1 : a.loc.localeCompare(b.loc)))
writeFileSync(join(out, 'sitemap.xml'), `<?xml version="1.0" encoding="UTF-8"?>\n<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">\n${sitemap.map((s) => `  <url><loc>${s.loc}</loc><lastmod>${s.lastmod}</lastmod></url>`).join('\n')}\n</urlset>\n`)

const missing = []
const local = (ref, page) => {
  if (!ref || /^(https?:|mailto:|data:|#|javascript:)/.test(ref)) return null
  const clean = ref.split('#')[0].split('?')[0]
  if (!clean) return null
  if (clean.startsWith(PREFIX)) return join(out, clean.slice(PREFIX.length))
  if (clean.startsWith('/')) return 'outside:' + clean
  return resolve(dirname(page), clean)
}
for (const [file, rel] of checks) {
  const html = read(file)
  const refs = []
  for (const m of html.matchAll(/\s(?:src|href|poster|data-src)="([^"]*)"/g)) refs.push(m[1])
  for (const m of html.matchAll(/srcset="([^"]*)"/g)) for (const part of m[1].split(',')) refs.push(part.trim().split(/\s+/)[0])
  for (const m of html.matchAll(/url\(([^)]+)\)/g)) refs.push(m[1].replace(/["']/g, ''))
  for (const m of html.matchAll(/data-hero="([^"]*)"/g)) for (const f of ['hero.json', 'atlas.png', 'plate.png']) refs.push(m[1] + f)
  const page = rel === '404.html' ? join(out, 'index.html') : file
  for (const ref of refs) {
    let p = local(ref, page)
    if (!p) continue
    if (p.startsWith('outside:')) { missing.push(`${rel}: ${ref} is outside ${PREFIX}`); continue }
    if (existsSync(p) && statSync(p).isDirectory()) p = join(p, 'index.html')
    if (!existsSync(p)) missing.push(`${rel}: ${ref}`)
  }
}
if (missing.length) fail('missing assets:\n  ' + missing.join('\n  '))
console.log(`site: ${checks.length} pages, ${sitemap.length} in the sitemap, every local asset present`)
