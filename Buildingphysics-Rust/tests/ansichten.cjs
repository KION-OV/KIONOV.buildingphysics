// Optional offline gallery regression for a local Playwright + Chromium installation.
'use strict';
const fs = require('node:fs/promises');
const path = require('node:path');
const { pathToFileURL } = require('node:url');
const { strict: check } = require('node:assert');
const { chromium } = require('playwright');
const root = path.resolve(__dirname, '..');

async function run() {
  const name = process.argv[2] || 'Galerie';
  check.match(name, /^[A-Za-z0-9_-]+$/);
  const out = path.join(root, 'Testlaeufe', name);
  await fs.mkdir(out);
  const browser = await chromium.launch({ headless: true });
  const errors = [], report = [];
  try {
    const page = await browser.newPage({ viewport: { width: 1440, height: 900 }, offline: true });
    page.on('pageerror', e => errors.push(e.message));
    page.on('console', m => { if (m.type() === 'error') errors.push(m.text()); });
    page.on('request', r => { if (!r.url().startsWith('file:')) errors.push(r.url()); });
    const url = pathToFileURL(path.join(root, 'Einblick.html')).href;
    await page.goto(url);
    await page.evaluate(() => document.fonts.ready);
    const count = await page.locator('#select option').count();
    check.ok(count >= 53);
    for (const locale of ['de', 'it']) {
      await page.click('#' + locale);
      check.equal(await page.locator('html').getAttribute('lang'), locale);
      for (let i = 0; i < count; ++i) {
        await page.locator('#select').selectOption(String(i));
        const frame = await page.evaluate(async () => {
          const image = document.getElementById('shot');
          await image.decode();
          return { src: image.getAttribute('src'), width: image.naturalWidth, height: image.naturalHeight,
            text: document.getElementById('heading').textContent, link: document.getElementById('full').getAttribute('href'),
            groupCount: document.querySelectorAll('nav [aria-current=true]').length,
            overflow: document.documentElement.scrollWidth > window.innerWidth };
        });
        check.equal(frame.src, frame.link);
        check.equal(frame.src.startsWith('Einblick/IT/'), locale === 'it');
        check.ok(frame.width >= 660 && frame.height >= 540);
        check.ok(frame.text.length > 0 && !frame.overflow);
        check.equal(frame.groupCount, 1);
        report.push([locale, i + 1, frame.text, frame.src, frame.width, frame.height].join(' · '));
      }
    }
    await page.click('#de');
    await page.locator('#groups button').nth(1).click();
    check.match(page.url(), /#11-Waerme$/);
    await page.keyboard.press('ArrowRight');
    check.match(page.url(), /#12-Bruecke$/);
    await page.click('#back');
    check.match(page.url(), /#11-Waerme$/);
    await page.keyboard.press('Home');
    check.match(page.url(), /#01-Gebaeude$/);
    await page.evaluate(() => document.querySelector('#shot').decode());
    await page.screenshot({path: path.join(out, 'Einblick.png')});
    await page.click('#it');
    await page.locator('#groups button').nth(2).click();
    await page.click('#next');
    check.match(page.url(), /#Schall-3D$/);
    await page.evaluate(() => document.querySelector('#shot').decode());
    for (const [width, height] of [[1280,720],[760,690],[390,840]]) {
      await page.setViewportSize({width, height});
      const size = await page.evaluate(() => [document.documentElement.scrollWidth,document.documentElement.scrollHeight]);
      check.ok(size[0] <= width);
      await page.screenshot({path: path.join(out, 'Italiano-' + width + '.png'), fullPage:true});
      report.push('Viewport ' + width + ' × ' + height + ' · page ' + size.join(' × '));
    }
    await page.locator('#groups button').filter({ hasText: 'Libreria' }).click();
    check.match(page.url(), /#Bauteilliste$/);
    await page.keyboard.press('ArrowRight');
    check.match(page.url(), /#Wandmix$/);
    await page.setViewportSize({width:1440,height:900});
    await page.goto(url+'#Schallwerte');
    await page.waitForFunction(()=>document.querySelector('#shot').getAttribute('src')==='Einblick/IT/Schallwerte.png');
    await page.evaluate(()=>document.querySelector('#shot').decode());
    await page.screenshot({path:path.join(out,'Acustica.png')});
    await page.goto(url + '#3D-Hygro');
    await page.waitForFunction(() => document.querySelector('#shot').getAttribute('src').endsWith('3D-Hygro.png'));
    check.deepEqual(errors, []);
    report.push('OK');
    await fs.writeFile(path.join(out, 'Test.txt'), report.join('\n') + '\n');
    console.log(count, 'views in two languages, keyboard, groups, hash links, desktop, mobile, no network requests');
  } finally { await browser.close(); }
}
run().catch(e => { console.error(e); process.exitCode = 1; });
