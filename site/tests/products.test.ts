import assert from 'node:assert/strict';
import { existsSync, readFileSync } from 'node:fs';
import { test } from 'node:test';
import { PRODUCTS } from '../src/data/products';

const page = (path: string) => `src/pages${path}index.astro`;

test('every product has a page, and the page draws the shared nav and footer for that product', () => {
  for (const { id, path } of PRODUCTS) {
    if (id === 'terminal') continue;
    assert.ok(existsSync(page(path)), path);
    const astro = readFileSync(page(path), 'utf8');
    assert.ok(astro.includes(`<Nav product="${id}"`), `${id} nav`);
    assert.ok(astro.includes(`<Footer product="${id}"`), `${id} footer`);
    assert.ok(astro.includes('components/site/Nav.astro') && astro.includes('components/site/Footer.astro'), `${id} imports`);
  }
});

test('every product page that moves draws the shared field', () => {
  for (const { id, path } of PRODUCTS) {
    if (id === 'terminal') continue;
    assert.ok(readFileSync(page(path), 'utf8').includes('<canvas class="field" data-field'), id);
  }
});

test('the nav names each product in every language of the landing', () => {
  for (const locale of ['en', 'es', 'pt-br']) {
    const words = readFileSync(`src/i18n/${locale}.ts`, 'utf8');
    for (const { id } of PRODUCTS) assert.match(words, new RegExp(`\\n    ${id}: '`), `${locale} ${id}`);
  }
});

test('every desktop icon gets a mask id of its own, so a hidden copy never holds the visible one\'s cut-out', async () => {
  const { nextId } = await import('../src/products/desktop/lib/ids');
  const ids = [nextId('cut-done'), nextId('cut-done'), nextId('cut-failed')];
  assert.equal(new Set(ids).size, ids.length);
  const icon = readFileSync('src/products/desktop/components/Icon.astro', 'utf8');
  assert.ok(icon.includes('nextId(') && !icon.includes('id="cut-${name}"'));
});

test('the desktop install box hides its other commands only once its buttons work', () => {
  const css = readFileSync('src/products/desktop/styles/page.css', 'utf8');
  assert.ok(!/(^|\n)(\.js |html:not\(\.js\) )\.install/.test(css));
  assert.ok(css.includes('.install.is-live .install__line:not(.is-on)'));
  assert.ok(readFileSync('src/products/desktop/client/page.ts', 'utf8').includes("box.classList.add('is-live')"));
});

test('the mobile captions keep their absolute place in a pinned chapter', () => {
  const css = readFileSync('src/products/mobile/styles/landing.css', 'utf8');
  assert.ok(!css.includes('.motion .ch__pin > *'));
});

test('the desktop page links the docs on this site, not on the production origin', () => {
  for (const file of ['components/Download.astro', 'components/Hero.astro', 'data/links.ts']) {
    assert.ok(!readFileSync(`src/products/desktop/${file}`, 'utf8').includes('href="https://usecornercase.dev'), file);
  }
  assert.ok(!readFileSync('src/products/desktop/data/links.ts', 'utf8').includes('/docs/installation/'));
});
