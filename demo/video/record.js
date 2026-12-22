const { chromium } = require('playwright');
const fs = require('fs');
const path = require('path');
const [, , build, exe] = process.argv;
const fps = 30;
(async () => {
  const browser = await chromium.launch({ executablePath: exe });
  const errors = [];
  async function scene(name, url, seconds, fakeFirst, setup) {
    const page = await browser.newPage({ viewport: { width: 1280, height: 720 } });
    page.on('pageerror', e => errors.push(name + ': ' + e));
    page.on('console', m => { if (m.type() === 'error') errors.push(name + ': ' + m.text()); });
    if (fakeFirst) await page.clock.install({ time: 0 });
    await page.goto(url);
    await page.evaluate(() => document.fonts.ready);
    if (!fakeFirst) {
      await page.waitForFunction(() => /checked in/.test(document.body.innerText));
      await page.clock.install({ time: 0 });
    }
    await page.clock.pauseAt(60000);
    await setup(page);
    await page.clock.runFor(1);
    const dir = path.join(build, name);
    fs.mkdirSync(dir, { recursive: true });
    const n = Math.round(seconds * fps);
    for (let i = 0; i < n; i++) {
      await page.screenshot({ path: path.join(dir, String(i).padStart(4, '0') + '.png') });
      await page.clock.runFor(1000 / fps);
    }
    await page.close();
  }
  await scene('a', 'file://' + path.join(build, 'terminal.html'), 5.2, true, async page => {
    await page.evaluate(() => window.go());
  });
  await scene('b', 'file://' + path.join(build, 'sky-play.html'), 4.8, false, async page => {
    await page.keyboard.press('KeyP');
  });
  await browser.close();
  console.log(JSON.stringify({ errors }));
})();
