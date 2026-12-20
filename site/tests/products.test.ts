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
