import assert from 'node:assert/strict';
import { test } from 'node:test';
import { App, PAGE, PAGE_NAMES } from '../src/lib/demo/app';
import { inputKey } from '../src/lib/demo/client';
import { tabsIn } from '../src/lib/demo/layout';
import { rect } from '../src/lib/term/grid';
import { memoryShown, parseSize } from '../src/lib/demo/text';
import { world } from '../src/lib/demo/world';

const key = (k: string) => ({ key: k, metaKey: false, isComposing: false, ctrlKey: false, altKey: false, shiftKey: false });

test('the Machines tab is last and lists this computer, then + add machine, which needs a real cornercase, then the free memory a start needs and the heavy commands', () => {
  const app = new App(); app.virtual = true; app.resize(110, 38); world(app, { scripted: true });
  app.openSettings();
  inputKey(app, key('ArrowLeft'));
  assert.equal(app.overlay?.kind === 'settings' && app.overlay.page, PAGE.machines);
  assert.equal(PAGE_NAMES[PAGE.machines], 'Machines');
  assert.deepEqual(app.settingsRows(PAGE.machines).map((row) => [row.section, row.label]), [['', '  ▭ this computer'], ['', '+ add machine'], ['Free memory', 'a start needs'], ['Heavy commands', 'a command needs'], ['Heavy commands', 'at low priority'], ['Heavy commands', 'flows take turns']]);
  app.render();
  assert.ok(app.textAt('this computer runs the server you are using'));

  app.settingsClick(0);
  app.render();
  assert.equal(app.overlay?.kind === 'settings' && app.overlay.notice, undefined);

  app.settingsClick(1);
  app.render();
  assert.ok(app.textAt('the demo has no other machines to reach'));
  app.destroy();
});

test('a click on the Machines tab opens it, as the other tabs do', () => {
  const app = new App(); app.virtual = true; app.resize(110, 38); world(app, { scripted: true });
  app.openSettings();
  app.render();
  const tab = app.textAt(' Machines ');
  assert.ok(tab);
  app.pointerDown(tab.x + 1, tab.y, 0);
  app.pointerUp();
  assert.equal(app.overlay?.kind === 'settings' && app.overlay.page, PAGE.machines);
  app.destroy();
});

test('tabs that do not fit drop their gaps, then their padding, as the app does', () => {
  const last = (width: number) => {
    const r = tabsIn(rect(0, 0, width, 1), PAGE_NAMES).at(-1);
    return r && [r.x, r.w];
  };

  assert.deepEqual([last(90), last(80), last(72)], [[73, 10], [65, 10], [57, 8]]);
});

test('this computer says its free memory after the demo, as the app says it after its version', () => {
  const app = new App(); app.virtual = true; app.resize(110, 38); world(app, { scripted: true });
  app.openSettings();
  app.settingsPage(PAGE.machines);
  app.render();
  assert.ok(app.textAt('the demo, in your browser · 6 GB free of 16 GB'));
  app.destroy();
});

test('a start needs shows 4GB and its note, as the app draws the Free memory section', () => {
  const app = new App(); app.virtual = true; app.resize(110, 38); world(app, { scripted: true });
  app.openSettings();
  app.settingsPage(PAGE.machines);
  app.render();
  const header = app.textAt('Free memory');
  const row = app.textAt('a start needs');
  assert.ok(header && row && row.y === header.y + 1);
  assert.ok(app.textAt('4GB  what auto, the queue and flows here count on, unless a flow says'));
  app.destroy();
});

test('a start needs takes an amount, refuses what is not one and keeps it as typed', () => {
  const app = new App(); app.virtual = true; app.resize(110, 38); world(app, { scripted: true });
  app.openSettings();
  app.settingsPage(PAGE.machines);
  const at = app.settingsRows(PAGE.machines).findIndex((row) => row.id === 'defaultMemory');
  const type = (text: string) => {
    app.settingsClick(at);
    for (let i = 0; i < 12; i++) inputKey(app, key('Backspace'));
    for (const ch of text) inputKey(app, key(ch));
    inputKey(app, key('Enter'));
    app.render();
  };

  type('3 gigs');
  assert.ok(app.textAt('write an amount such as 4GB or 512MB'));
  assert.equal(app.config.defaultMemory, '4GB');

  inputKey(app, key('Escape'));
  type('1.5GB');
  assert.equal(app.config.defaultMemory, '1.5GB');
  assert.ok(app.textAt('a start that names no memory needs 1.5 GB'));
  assert.equal(app.settingsRows(PAGE.machines)[at].value, '1.5GB');
  app.destroy();
});

test('a command needs takes an amount, and at low priority flips, as the Heavy commands rows of the app do', () => {
  const app = new App(); app.virtual = true; app.resize(110, 38); world(app, { scripted: true });
  app.openSettings();
  app.settingsPage(PAGE.machines);
  app.render();
  assert.ok(app.textAt('3GB  what cornercase heavy counts on, unless --memory says'));
  const at = app.settingsRows(PAGE.machines).findIndex((row) => row.id === 'heavyMemory');
  const type = (text: string) => {
    app.settingsClick(at);
    for (let i = 0; i < 12; i++) inputKey(app, key('Backspace'));
    for (const ch of text) inputKey(app, key(ch));
    inputKey(app, key('Enter'));
    app.render();
  };

  type('lots');
  assert.ok(app.textAt('write an amount such as 3GB or 512MB'));
  assert.equal(app.config.heavyMemory, '3GB');
  inputKey(app, key('Escape'));
  type('8GB');
  assert.equal(app.config.heavyMemory, '8GB');
  assert.ok(app.textAt('a heavy command that names no memory needs 8 GB'));

  const priority = app.settingsRows(PAGE.machines).findIndex((row) => row.id === 'heavyPriority');
  assert.equal(app.settingsRows(PAGE.machines)[priority].value, '[x] on');
  app.settingsClick(priority);
  app.render();
  assert.equal(app.config.heavyLowPriority, false);
  assert.equal(app.settingsRows(PAGE.machines)[priority].value, '[ ] off');
  assert.ok(app.textAt('commands run with cornercase heavy keep the normal CPU priority'));
  app.destroy();
});

test('this computer takes a name as the app does and shows it as its value', () => {
  const app = new App(); app.virtual = true; app.resize(110, 38); world(app, { scripted: true });
  app.openSettings();
  app.settingsPage(PAGE.machines);
  const at = app.settingsRows(PAGE.machines).findIndex((row) => row.id === 'here');
  const type = (text: string) => {
    app.settingsClick(at);
    for (let i = 0; i < 20; i++) inputKey(app, key('Backspace'));
    for (const ch of text) inputKey(app, key(ch));
    inputKey(app, key('Enter'));
    app.render();
  };

  app.settingsClick(at);
  for (let i = 0; i < 20; i++) inputKey(app, key('Backspace'));
  for (const ch of 'mac') inputKey(app, key(ch));
  app.render();
  assert.ok(app.textAt('name of this computer (empty is its host name): mac'));
  inputKey(app, key('Escape'));

  for (const query of ['name', 'computer name', 'host']) {
    assert.ok(app.settingsHits(query).some((hit) => hit.row?.id === 'here'), query);
  }

  type('my mac');
  assert.ok(app.textAt('use letters, digits, `.`, `_` and `-`, at most 20 characters'));
  assert.equal(app.config.computerName, '');

  type('ALL');
  assert.ok(app.textAt('`all` is kept for every machine at once'));
  inputKey(app, key('Escape'));

  type('mac');
  assert.equal(app.config.computerName, 'mac');
  assert.ok(app.textAt('this computer is named mac'));
  assert.equal(app.settingsRows(PAGE.machines)[at].value, 'mac');

  type('');
  assert.equal(app.config.computerName, '');
  assert.ok(app.textAt('this computer is named by its host name'));
  app.destroy();
});

test('amounts of memory are read and shown as the app reads and shows them', () => {
  const GB = 1024 ** 3;
  const read = ['3GB', '512 MB', '4gb', '2GiB', '8G', '1.5GB', '1024', '1TB', '0GB', 'GB', '1.2.3GB', 'three GB', '3 gigs', '-3GB'].map(parseSize);
  assert.deepEqual(read, [3 * GB, 512 * 1024 ** 2, 4 * GB, 2 * GB, 8 * GB, 1.5 * GB, 1024, 1024 * GB, null, null, null, null, null, null]);
  assert.deepEqual([32 * GB, 9.2 * GB, 6 * GB, 512 * 1024 ** 2].map(memoryShown), ['32 GB', '9.2 GB', '6 GB', '512 MB']);
});

test('flows take turns flips with its two notices, as the Heavy commands row of the app does', () => {
  const app = new App(); app.virtual = true; app.resize(110, 38); world(app, { scripted: true });
  app.openSettings();
  app.settingsPage(PAGE.machines);
  app.render();
  const at = app.settingsRows(PAGE.machines).findIndex((row) => row.id === 'heavyFlows');
  assert.equal(app.settingsRows(PAGE.machines)[at].value, '[x] on');
  app.settingsClick(at);
  app.render();
  assert.equal(app.config.heavyFlows, false);
  assert.ok(app.textAt('flows no longer tell their agents about cornercase heavy'));
  app.settingsClick(at);
  app.render();
  assert.equal(app.config.heavyFlows, true);
  assert.ok(app.textAt('flows tell their agents to take turns for tests and builds'));
  app.destroy();
});
