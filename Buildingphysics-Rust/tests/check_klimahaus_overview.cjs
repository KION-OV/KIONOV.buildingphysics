// Optional offline interaction and print checks with Playwright and Chromium.
// node tests/check_klimahaus_overview.cjs <dossier> <new output folder>
'use strict';
const fs = require('node:fs/promises');
const path = require('node:path');
const { pathToFileURL } = require('node:url');
const { strict: check } = require('node:assert');
const { chromium } = require('playwright');

async function run(folder, dest) {
  check.ok(folder && dest);
  const root = path.resolve(folder);
  const out = path.resolve(dest);
  const url = pathToFileURL(path.join(root, 'Pruefstand.html')).href;
  const status = JSON.parse(await fs.readFile(path.join(root, 'Pruefstand.json')));
  check.ok(status.variants.length);
  await fs.mkdir(out);
  const browser = await chromium.launch({headless: true});
  const errors = [];
  try {
    const page = await browser.newPage({offline: true, reducedMotion: 'reduce'});
    page.on('pageerror', e => errors.push(e.message));
    page.on('console', m => { if (m.type() === 'error') errors.push(m.text()); });
    page.on('request', r => { if (!r.url().startsWith('file:')) errors.push(r.url()); });
    await page.goto(url);
    await page.evaluate(() => document.fonts.ready);
    const lang = await page.locator('html').getAttribute('lang');
    check.ok(['de', 'it'].includes(lang));
    check.equal(await page.locator('#project').textContent(), status.project);
    const project = status.variants.at(-1);
    const item = page.locator('#' + project.folder);
    const link = page.locator('a[href="#' + project.folder + '"]');
    for (const [width, height] of [[1440, 900], [1280, 720], [951, 700], [720, 660], [660, 540], [390, 844], [320, 640]]) {
      await page.setViewportSize({width, height});
      await page.evaluate(() => window.scrollTo(0, 0));
      const state = await page.evaluate(() => ({
        fonts: Array.from(document.fonts).map(f => f.status),
        logo: document.querySelector('header img').naturalWidth,
        overflow: document.documentElement.scrollWidth > window.innerWidth,
      }));
      check.ok(state.logo && !state.overflow && state.fonts.length === 2);
      check.deepEqual(state.fonts, ['loaded', 'loaded']);
      const problems = await page.evaluate(() => {
        const issues = [];
        for (const table of document.querySelectorAll('.scroll table')) {
          const columns = [...table.querySelectorAll('thead th')];
          const container = table.parentNode;
          if (container.scrollWidth > container.clientWidth + 1) issues.push('table overflow');
          if (getComputedStyle(table.querySelector('thead')).position === 'absolute') {
            for (const row of table.tBodies[0].rows) {
              for (const cell of row.cells) {
                if (cell.dataset.label !== columns[cell.cellIndex].textContent) issues.push('label');
                if (cell.scrollWidth > cell.clientWidth + 1) issues.push('cell overflow');
              }
            }
          } else {
            for (const cell of columns) {
              const range = document.createRange();
              for (const word of cell.textContent.matchAll(/\S+/gu)) {
                range.setStart(cell.firstChild, word.index);
                range.setEnd(cell.firstChild, word.index + word[0].length);
                if (range.getClientRects().length > 1) issues.push(word[0]);
              }
            }
          }
        }
        return issues;
      });
      check.deepEqual(problems, [], lang + ' ' + width + ' ' + problems.join(' '));
      await page.screenshot({path: path.join(out, lang + '-' + width + '.png')});
      await link.focus();
      await page.keyboard.press('Enter');
      await page.waitForURL(url + '#' + project.folder);
      check.ok(await item.isVisible());
      check.ok((await item.locator('h2').textContent()).includes(project.name));
      const details = item.locator('details').last();
      if (await details.count()) {
        const before = await details.evaluate(d => d.open);
        await details.locator('summary').focus();
        await page.keyboard.press('Enter');
        check.equal(await details.evaluate(d => d.open), !before);
        await page.keyboard.press('Space');
        check.equal(await details.evaluate(d => d.open), before);
      }
      check.ok(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth));
      await item.locator('a[href="#top"]').click();
      await page.waitForURL(url + '#top');
    }
    await page.setViewportSize({width: 1280, height: 720});
    await link.click();
    await page.screenshot({path: path.join(out, lang + '-variant.png')});
    // Open all folded groups explicitly for the print test.
    await page.evaluate(() => document.querySelectorAll('details').forEach(e => { e.open = true; }));
    await page.pdf({path:path.join(out, lang+'.pdf'), printBackground:true, preferCSSPageSize:true});
    check.deepEqual(errors, []);
    console.log('BP-OVERVIEW-BROWSER',lang,status.variants.length,'7 sizes, keyboard, offline, print OK');
  } finally {
    await browser.close();
  }
}

run(...process.argv.slice(2)).catch(err => {console.error(err); process.exitCode = 1;});
