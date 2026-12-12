import assert from 'node:assert/strict';
import { test } from 'node:test';
import { App } from '../src/lib/demo/app';
import { inputKey } from '../src/lib/demo/client';
import { type Pane, type Tab } from '../src/lib/demo/model';
import { world } from '../src/lib/demo/world';

const key = (k: string) => ({ key: k, metaKey: false, isComposing: false, ctrlKey: false, altKey: false, shiftKey: false });

function demo(): App {
  const app = new App();
  app.virtual = true;
  app.resize(177, 46);
  world(app, { scripted: true });
  app.render();
  return app;
}

function agentTab(app: App): { tab: Tab; t: number; pane: Pane } {
  const w = app.project()!.active;
  const tabs = app.project()!.workspaces[w].tabs;
  if (tabs.length < 2) app.addTab(app.active, w);
  const pane = tabs[0].panes[0];
  pane.agent = 'claude';
  pane.activity = 'idle';
  return { tab: tabs[0], t: 0, pane };
}

function otherTab(app: App, t: number): void {
  const p = app.active;
  const w = app.project()!.active;
  const tabs = app.project()!.workspaces[w].tabs;
  app.selectTab(p, w, t === 0 ? Math.min(1, tabs.length - 1) : 0);
}

function tabMenu(app: App, tab: Tab): string[] {
  const p = app.project()!;
  app.openMenu({ x: 2, y: 2 }, { kind: 'tab', project: p.id, workspace: p.workspaces[p.active].id, tab: tab.id });
  if (app.overlay?.kind !== 'menu') return assert.fail('no menu');
  return app.overlay.actions.map((a) => app.menuLabel(a));
}

function choose(app: App, label: string): void {
  if (app.overlay?.kind !== 'menu') return assert.fail('no menu');
  app.chooseMenu(app.overlay.actions.findIndex((a) => app.menuLabel(a) === label));
}

test('an agent on screen does not sleep and the toast says why', () => {
  const app = demo();
  const { tab, t, pane } = agentTab(app);
  app.selectTab(app.active, app.project()!.active, t);
  tabMenu(app, tab);
  choose(app, 'sleep');
  assert.ok(!pane.asleep);
  assert.match(app.toast?.text ?? '', /is on screen: go to another tab first/);
  app.destroy();
});

test("a tab's menu puts its agent to sleep off screen, and its row shows the moon", () => {
  const app = demo();
  const { tab, t, pane } = agentTab(app);
  otherTab(app, t);
  assert.ok(tabMenu(app, tab).includes('sleep'));
  choose(app, 'sleep');
  assert.ok(pane.asleep);
  assert.match(app.toast?.text ?? '', /is asleep/);
  app.render();
  assert.ok(app.textAt('☾'));
  assert.ok(tabMenu(app, tab).includes('wake'));
  app.destroy();
});

test('a sleeping pane shows its band, and a key or wake brings it back', () => {
  const app = demo();
  const { tab, t, pane } = agentTab(app);
  otherTab(app, t);
  tabMenu(app, tab);
  choose(app, 'sleep');
  app.selectTab(app.active, app.project()!.active, t);
  app.render();
  assert.ok(app.textAt(' wake '));
  inputKey(app, key('x'));
  assert.ok(!pane.asleep);
  app.destroy();
});

test('sleep idle agents is a number of minutes on the Agents tab, off by default', () => {
  const app = demo();
  app.openSettings();
  app.settingsPage(1);
  const ids = app.settingsRows(1).map((row) => row.id);
  assert.equal(ids[ids.indexOf('awake') + 1], 'sleep');
  assert.equal(app.settingsRows(1).find((row) => row.id === 'sleep')?.value, 'off');
  app.settingsClick(ids.indexOf('sleep'));
  for (const k of ['Backspace', '3', '0', 'Enter']) inputKey(app, key(k));
  assert.equal(app.config.sleepMinutes, 30);
  assert.equal(app.settingsRows(1).find((row) => row.id === 'sleep')?.value, '30 min');
  app.destroy();
});

test('the band sits on the middle row of a sleeping pane, centred, and the pane shows no cursor', () => {
  const app = demo();
  const { tab, t, pane } = agentTab(app);
  otherTab(app, t);
  tabMenu(app, tab);
  choose(app, 'sleep');
  app.selectTab(app.active, app.project()!.active, t);
  const { cursor } = app.render();
  const r = app.panesOf(tab, app.areas().pane).find(([id]) => id === pane.id)?.[1];
  const label = app.textAt(' claude is asleep ');
  if (!r || !label) return assert.fail('no pane or band');
  assert.equal(label.y, r.y + Math.floor(r.h / 2));
  assert.equal(label.x, r.x + Math.floor((r.w - ' claude is asleep '.length - ' wake '.length - 1) / 2));
  assert.equal(cursor, null);
  app.destroy();
});
