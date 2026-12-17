import assert from 'node:assert/strict';
import { test } from 'node:test';
import { App } from '../src/lib/demo/app';
import { AGENTS, MODES } from '../src/lib/demo/data';
import { agentTree, attention, shapeTree, followAgent, tabStatus, watchPane, type Status } from '../src/lib/demo/model';
import { AGENT_KINDS } from '../src/lib/demo/programs';
import { world } from '../src/lib/demo/world';
import { Painter, agentTags } from '../src/lib/demo/ui';

test('Grok is in the agent catalogue, its modes and the program list', () => {
  assert.deepEqual(AGENTS.find(([kind]) => kind === 'grok'), ['grok', 'grok']);
  assert.deepEqual(MODES.grok, [
    ['accept edits', '--permission-mode acceptEdits'],
    ['auto', '--permission-mode auto'],
    ['always approve (dangerous)', '--always-approve'],
  ]);
  assert.equal(AGENT_KINDS.grok, 'grok');
});

test('Cursor is in the agent catalogue, its modes and the program list', () => {
  assert.deepEqual(AGENTS.find(([kind]) => kind === 'cursor'), ['cursor', 'cursor-agent']);
  assert.deepEqual(MODES.cursor, [
    ['plan', '--mode plan'],
    ['ask', '--mode ask'],
    ['auto review', '--auto-review'],
    ['run everything (dangerous)', '--force'],
  ]);
  assert.equal(AGENT_KINDS['cursor-agent'], 'cursor');
});

test('Copilot is in the agent catalogue, its modes and the program list', () => {
  assert.deepEqual(AGENTS.find(([kind]) => kind === 'copilot'), ['copilot', 'copilot']);
  assert.deepEqual(MODES.copilot, [
    ['plan', '--mode plan'],
    ['autopilot', '--mode autopilot'],
    ['allow all (dangerous)', '--allow-all'],
  ]);
  assert.equal(AGENT_KINDS.copilot, 'copilot');
});

test('Vibe is in the agent catalogue, its modes and the program list', () => {
  assert.deepEqual(AGENTS.find(([kind]) => kind === 'vibe'), ['vibe', 'vibe']);
  assert.deepEqual(MODES.vibe, [
    ['ask', '--agent ask'],
    ['smart approve', '--agent smart-approve'],
    ['auto-approve (dangerous)', '--agent auto-approve'],
  ]);
  assert.equal(AGENT_KINDS.vibe, 'vibe');
});

test('Settings lists Copilot with its modes', () => {
  const app = new App();
  app.virtual = true;
  app.resize(110, 40);
  world(app, { scripted: true });
  app.openSettings();
  app.settingsPage(1);
  const copilot = app.settingsRows(1).findIndex((row) => row.id === 'kind:copilot');
  assert.ok(copilot >= 0);
  app.settingsClick(copilot);
  const modes = app.overlay?.kind === 'settings' ? app.overlay.pick : undefined;
  assert.deepEqual(
    modes?.items.map((item) => item.value),
    ['default', 'plan', 'autopilot', 'allow all (dangerous)', 'extra arguments…'],
  );
  app.destroy();
});

test('Settings lists Cursor with its modes', () => {
  const app = new App();
  app.virtual = true;
  app.resize(110, 40);
  world(app, { scripted: true });
  app.openSettings();
  app.settingsPage(1);
  const cursor = app.settingsRows(1).findIndex((row) => row.id === 'kind:cursor');
  assert.ok(cursor >= 0);
  app.settingsClick(cursor);
  const modes = app.overlay?.kind === 'settings' ? app.overlay.pick : undefined;
  assert.deepEqual(
    modes?.items.map((item) => item.value),
    ['default', 'plan', 'ask', 'auto review', 'run everything (dangerous)', 'extra arguments…'],
  );
  app.destroy();
});

test('Settings lists Grok with its modes and the agent picker offers it', () => {
  const app = new App();
  app.virtual = true;
  app.resize(110, 40);
  world(app, { scripted: true });
  app.openSettings();
  app.settingsPage(1);
  const rows = app.settingsRows(1);
  const grok = rows.findIndex((row) => row.id === 'kind:grok');
  assert.ok(grok >= 0);
  assert.equal(rows[grok].label, 'grok');
  app.settingsClick(grok);
  const modes = app.overlay?.kind === 'settings' ? app.overlay.pick : undefined;
  assert.ok(modes);
  assert.deepEqual(
    modes.items.map((item) => item.value),
    ['default', 'accept edits', 'auto', 'always approve (dangerous)', 'extra arguments…'],
  );
  app.closeOverlay();
  app.openSettings();
  app.settingsPage(1);
  const agent = app.settingsRows(1).findIndex((row) => row.id === 'agent');
  app.settingsClick(agent);
  const picker = app.overlay?.kind === 'settings' ? app.overlay.pick : undefined;
  assert.ok(picker?.items.some((item) => item.value === 'grok' && item.note === 'grok'));
  app.destroy();
});

test('A working agent shows the moon, and turns once the spinner is picked in settings', () => {
  const app = new App();
  app.virtual = true;
  app.resize(140, 40);
  world(app);
  const icon = (): string | undefined => {
    app.render();
    return [...'◐⠋⠙⠹⠸⠼⠴⠦⠧⠇⠏'].find((glyph) => app.textAt(`├ ${glyph} claude`) !== null);
  };
  const moon = [icon()];
  app.advance(100);
  moon.push(icon());
  app.openSettings();
  app.settingsPage(5);
  app.settingsClick(app.settingsRows(5).findIndex((row) => row.id === 'working'));
  const pick = app.overlay?.kind === 'settings' ? app.overlay.pick : undefined;
  assert.deepEqual(pick?.items.map((item) => item.value), ['moon', 'spinner']);
  app.choosePick(1);
  assert.equal(app.config.workingIcon, 'spinner');
  app.closeOverlay();
  const frames = [icon()];
  app.advance(100);
  frames.push(icon());
  assert.deepEqual(moon, ['◐', '◐']);
  assert.ok(frames.every((frame) => frame && frame !== '◐') && frames[0] !== frames[1], frames.join(' '));
  app.destroy();
});

test('A tab marked as pending review keeps its ● until it is marked as reviewed', () => {
  const app = new App();
  app.virtual = true;
  app.resize(177, 46);
  world(app);
  const places = app.projects.flatMap((p) => p.workspaces.flatMap((w) => w.tabs.map((t) => ({ p, w, t }))));
  const place = places[0];
  assert.ok(place);
  followAgent(place.t.panes[0], 'claude');
  watchPane(place.t.panes[0], 'idle', true, 0);
  const target = { kind: 'tab', project: place.p.id, workspace: place.w.id, tab: place.t.id } as const;
  const labels = () => (app.overlay?.kind === 'menu' ? app.overlay.actions.map((a) => app.menuLabel(a)) : []);
  const pick = (label: string) => app.chooseMenu(labels().indexOf(label));

  app.openMenu({ x: 1, y: 1 }, target);
  assert.deepEqual(labels(), ['rename tab', 'mark as pending review', 'view context', 'sleep']);
  pick('mark as pending review');
  assert.equal(tabStatus(place.t), 'pending');
  watchPane(place.t.panes[0], 'idle', true, 1);
  assert.equal(tabStatus(place.t), 'pending');

  app.openMenu({ x: 1, y: 1 }, target);
  pick('mark as reviewed');
  assert.equal(tabStatus(place.t), 'idle');
  app.destroy();
});

test('An agent row in the agents section offers marking its pane', () => {
  const app = new App();
  app.virtual = true;
  app.resize(177, 46);
  world(app);
  const pane = app.projects[0].workspaces[0].tabs[0].panes[0];
  followAgent(pane, 'claude');
  watchPane(pane, 'idle', true, 0);
  app.openAgentMenu({ x: 1, y: 1 }, pane.id);
  const labels = app.overlay?.kind === 'menu' ? app.overlay.actions.map((a) => app.menuLabel(a)) : [];
  assert.deepEqual(labels, ['mark as pending review', 'view context', 'sleep', 'close agent']);
  app.chooseMenu(0);
  assert.equal(tabStatus(app.projects[0].workspaces[0].tabs[0]), 'pending');
  app.destroy();
});

test('Reported idle does not guess a finish, and explicit done stays acknowledged', () => {
  const app = new App();
  app.virtual = true;
  world(app, { scripted: true });
  const tab = app.projects[0].workspaces[0].tabs[0];
  const pane = tab.panes[0];
  followAgent(pane, 'claude');
  watchPane(pane, 'working', false, 0);
  watchPane(pane, 'ready', false, 1);
  assert.equal(tabStatus(tab), 'idle');
  watchPane(pane, 'done', false, 2);
  assert.equal(tabStatus(tab), 'done');
  watchPane(pane, 'done', true, 3);
  watchPane(pane, 'done', false, 4);
  assert.equal(tabStatus(tab), 'idle');
  app.destroy();
});

test('A failed agent has a red mark and reaches the attention rollup', () => {
  const app = new App();
  app.virtual = true;
  app.resize(140, 40);
  world(app, { scripted: true });
  const pane = app.projects[0].workspaces[0].tabs[0].panes[0];
  followAgent(pane, 'claude');
  const { grid } = app.render();
  followAgent(pane, 'claude');
  watchPane(pane, 'failed', false, 0);
  grid.reset();
  new Painter(app, grid).draw();
  assert.equal(attention(['done', 'pending', 'failed']), 'failed');
  assert.equal(attention(['failed', 'waiting']), 'waiting');
  assert.ok(grid.cells.some((cell) => cell.ch === '!' && cell.fg === 1));
  assert.equal(watchPane(pane, 'failed', false, 1000), 'failed');
  app.destroy();
});

test('An agent toast has a go that shows its tab, and lasts six seconds', () => {
  const app = new App();
  app.virtual = true;
  app.resize(177, 46);
  world(app);
  let toast = app.toast;
  for (let t = 0; t < 120000 && !toast; t += 250) {
    app.advance(250);
    app.render();
    toast = app.toast;
  }
  assert.ok(toast?.go, `a toast with a go: ${JSON.stringify(toast)}`);
  assert.ok(toast.until - app.now() > 2000);
  app.render();
  const before = app.tab();
  const at = app.textAt(' go ');
  assert.ok(at, 'the go button');
  app.pointerDown(at.x + 1, at.y, 0);
  app.pointerUp();
  assert.equal(app.toast, null);
  assert.notEqual(app.tab(), before);
  app.destroy();
});

test('The agents section hangs a flow team under its orchestrator', () => {
  const app = new App();
  app.virtual = true;
  app.resize(177, 60);
  world(app, { scripted: true });
  app.config.agentsSection = true;
  app.widths = { ...app.widths, agents: 40 };
  const payments = () => app.agentRows().filter((row) => row.project === 'payments');
  for (let t = 0; t < 60000 && payments().length < 5; t += 250) {
    app.advance(250);
    app.render();
  }
  const team = payments();
  assert.equal(team.length, 5);
  const ids = app.agentRows().map((row) => row.pane);
  const lead = ids.indexOf(team[0].pane);
  assert.deepEqual(ids.slice(lead, lead + 5), team.map((row) => row.pane));
  assert.deepEqual(team.map((row) => row.depth), [0, 1, 1, 1, 1]);
  assert.deepEqual(team.slice(1).map((row) => row.last), [false, false, false, true]);
  assert.ok(team.slice(1).every((row) => row.parent === team[0].pane));

  assert.deepEqual(team.map((row) => [row.role, row.place]), [
    ['orchestrator', true],
    ['coder', false],
    ['reviewer', false],
    ['security', false],
    ['tester', false],
  ]);

  const drawnLines = () => {
    const { grid } = app.render();
    const list = app.areas().agentsList;
    return Array.from({ length: list.h }, (_, i) => grid.line(list.y + i).slice(list.x, list.x + list.w));
  };
  const lines = drawnLines();
  const lead0 = lines.findIndex((line) => line.includes('payments'));
  assert.ok(lead0 >= 0, lines.join('\n'));
  assert.equal(lines.filter((line) => line.includes('payments')).length, 1, lines.join('\n'));
  assert.match(lines[lead0], /^[▌ ]▾\S payments › /);
  assert.ok(!lines[lead0].includes('orchestrator'), lines[lead0]);
  const members = [2, 4, 6, 8].map((n) => lines[lead0 + n]);
  const roles = ['coder', 'reviewer', 'security', 'tester'];
  members.forEach((line, i) => assert.match(line, new RegExp(`^[▌ ] [├└] \\S ${roles[i]}\\s*$`), members.join('\n')));
  assert.deepEqual(members.map((line) => line.slice(2, 3)), ['├', '├', '├', '└']);
  assert.equal(lines[lead0 + 3].slice(2, 3), '│');

  app.widths = { ...app.widths, projects: 60, agents: 40 };
  const wide = drawnLines();
  assert.ok(wide.some((line) => line.includes('payments › fix/webhook-signature · orchestrator')), wide.join('\n'));
  app.destroy();
});

test('An agent tree keeps sidebar order, nests children and roots orphans', () => {
  const rows = [
    { id: 1, parent: null },
    { id: 2, parent: 9 },
    { id: 3, parent: 1 },
    { id: 4, parent: 3 },
    { id: 5, parent: 1 },
  ];
  const tree = agentTree(rows, (r) => r.id, (r) => r.parent);
  assert.deepEqual(
    tree.map((r) => [r.id, r.depth, r.last, r.bars]),
    [
      [1, 0, false, []],
      [3, 1, false, []],
      [4, 2, true, [1]],
      [5, 1, true, []],
      [2, 0, true, []],
    ],
  );
});

test('A capped agent tree draws the depth it shows', () => {
  const rows = [
    { id: 1, parent: null },
    { id: 2, parent: 1 },
    { id: 3, parent: 2 },
    { id: 4, parent: 3 },
    { id: 5, parent: 4 },
  ];
  const wide = agentTree(rows, (r) => r.id, (r) => r.parent);
  assert.deepEqual(
    wide.map((r) => [r.id, r.depth, r.last, r.bars]),
    [
      [1, 0, true, []],
      [2, 1, true, []],
      [3, 2, true, []],
      [4, 3, false, []],
      [5, 3, true, []],
    ],
  );
  const narrow = shapeTree(agentTree([{ id: 1, parent: null }, { id: 2, parent: 1 }, { id: 3, parent: 2 }], (r) => r.id, (r) => r.parent), 1);
  assert.deepEqual(
    narrow.map((r) => [r.id, r.depth, r.last]),
    [
      [1, 0, true],
      [2, 1, false],
      [3, 1, true],
    ],
  );
});

test('Folding an agent tree hides every level, never roots the hidden rows and ends the guides', () => {
  const rows = [
    { id: 1, parent: null },
    { id: 2, parent: 1 },
    { id: 3, parent: 2 },
    { id: 4, parent: 1 },
    { id: 5, parent: null },
  ];
  const pick = (folded: number[], cap?: number) =>
    agentTree(rows, (r) => r.id, (r) => r.parent, cap, (r) => folded.includes(r.id)).map((r) => [r.id, r.fold, r.hidden.length]);
  assert.deepEqual(pick([1]), [[1, true, 3], [5, null, 0]]);
  assert.deepEqual(pick([2]), [[1, false, 0], [2, true, 1], [4, null, 0], [5, null, 0]]);
  assert.deepEqual(pick([]).map((r) => r[1]), [false, false, null, null, null]);
  const narrow = shapeTree(agentTree(rows.slice(0, 3), (r) => r.id, (r) => r.parent, 1, (r) => r.id === 2), 1);
  assert.deepEqual(narrow.map((r) => [r.id, r.depth, r.last]), [[1, 0, true], [2, 1, true]]);
});

test('The arrow folds an agent team into its row and the menu brings it back', () => {
  const app = new App();
  app.virtual = true;
  app.resize(177, 60);
  world(app, { scripted: true });
  app.config.agentsSection = true;
  app.widths = { ...app.widths, agents: 40 };
  const payments = () => app.agentRows().filter((row) => row.project === 'payments');
  for (let t = 0; t < 60000 && payments().length < 5; t += 250) {
    app.advance(250);
    app.render();
  }
  const orchestrator = payments()[0];
  const lines = () => {
    const { grid } = app.render();
    const list = app.areas().agentsList;
    return Array.from({ length: list.h }, (_, i) => grid.line(list.y + i).slice(list.x, list.x + list.w));
  };
  const before = app.tab();
  const at = () => {
    const list = app.areas().agentsList;
    const y = lines().findIndex((line) => line.includes('payments'));
    return { x: list.x + 1, y: list.y + y };
  };
  const arrow = at();
  app.pointerDown(arrow.x, arrow.y, 0);
  app.pointerUp();

  const folded = lines();
  assert.equal(app.tab(), before);
  assert.equal(folded.filter((line) => line.includes('payments')).length, 1, folded.join('\n'));
  assert.ok(!folded.some((line) => line.includes('coder')), folded.join('\n'));
  assert.match(folded.find((line) => line.includes('payments')) ?? '', /▸\S payments › .*\+4(\s+×)?\s*$/);
  assert.equal(app.agentRows().filter((row) => row.project === 'payments').length, 5);

  app.openAgentMenu({ x: arrow.x + 5, y: arrow.y }, orchestrator.pane);
  assert.ok(app.overlay?.kind === 'menu' && app.overlay.actions.some((a) => a.kind === 'agentFold' && !a.collapsed));
  const open = app.overlay.actions.findIndex((a) => a.kind === 'agentFold');
  app.chooseMenu(open);
  assert.equal(app.overlay, null);
  const back = lines();
  assert.ok(back.some((line) => line.includes('coder')), back.join('\n'));
  assert.match(back.find((line) => line.includes('payments')) ?? '', /▾\S payments › /);
  app.destroy();
});

function agentsDemo(): App {
  const app = new App();
  app.virtual = true;
  app.resize(177, 46);
  world(app);
  app.config.agentsSection = true;
  const pane = app.projects[0].workspaces[0].tabs[0].panes[0];
  followAgent(pane, 'claude');
  watchPane(pane, 'idle', true, 0);
  app.render();
  return app;
}

test('An agent row shows a close button on hover, and pressing it says it needs a real cornercase', () => {
  const app = agentsDemo();
  const list = app.areas().agentsList;
  const inList = (at: { x: number; y: number } | null) => at !== null && at.y >= list.y && at.y < list.y + list.h && at.x > list.x + list.w - 8;
  assert.ok(!inList(app.textAt('×')), 'no button without hover');
  app.pointerMove(list.x + 4, list.y, 0);
  app.render();
  const at = app.textAt('×');
  assert.ok(inList(at), 'the button shows on the hovered row');
  app.pointerDown(at!.x, at!.y, 0);
  app.pointerUp();
  app.render();
  assert.ok(app.textAt('the demo closes no agents'));
  app.destroy();
});

test('The agent menu offers close agent, which says it needs a real cornercase', () => {
  const app = agentsDemo();
  const pane = app.agentRows()[0].pane;
  app.openAgentMenu({ x: 1, y: 1 }, pane);
  if (app.overlay?.kind !== 'menu') return assert.fail('no menu');
  const last = app.overlay.actions.length - 1;
  assert.equal(app.menuLabel(app.overlay.actions[last]), 'close agent');
  app.chooseMenu(last);
  app.render();
  assert.ok(app.textAt('the demo closes no agents'));
  app.destroy();
});

test('The agent menu offers view context before close agent, which says it needs a real cornercase', () => {
  const app = agentsDemo();
  const pane = app.agentRows()[0].pane;
  app.openAgentMenu({ x: 1, y: 1 }, pane);
  if (app.overlay?.kind !== 'menu') return assert.fail('no menu');
  const labels = app.overlay.actions.map((a) => app.menuLabel(a));
  assert.equal(labels[labels.length - 3], 'view context');
  assert.equal(labels[labels.length - 2], 'sleep');
  app.chooseMenu(labels.length - 3);
  app.render();
  assert.ok(app.textAt('the demo\'s agents are not real Claude Code sessions'));
  app.destroy();
});

test('A split tab lists one view context for each agent, named and numbered', () => {
  const app = agentsDemo();
  const place = app.findPane(app.agentRows()[0].pane);
  assert.ok(place);
  const second = { ...place.t.panes[0], id: 9001 };
  const third = { ...place.t.panes[0], id: 9002 };
  const other = { ...place.t.panes[0], id: 9003 };
  followAgent(other, 'codex');
  place.t.panes.push(second, third, other);
  const target = { kind: 'tab', project: place.p.id, workspace: place.w.id, tab: place.t.id } as const;
  app.openMenu({ x: 1, y: 1 }, target);
  const labels = app.overlay?.kind === 'menu' ? app.overlay.actions.map((a) => app.menuLabel(a)) : [];
  assert.deepEqual(
    labels.filter((l) => l.startsWith('view context')),
    ['view context · Claude Code', 'view context · Claude Code 2', 'view context · Claude Code 3', 'view context · Codex'],
  );
  app.destroy();
});

test('The close button keeps its column, so hovering a row does not move its text', () => {
  const app = agentsDemo();
  const list = app.areas().agentsList;
  const text = () => app.textAt('claude');
  const rest = text();
  app.pointerMove(list.x + 4, list.y, 0);
  app.render();
  assert.deepEqual(text(), rest);
  app.destroy();
});

test('A folded agent row drops its tags before its place gets narrower than two cells', () => {
  const app = agentsDemo();
  const row = { ...app.agentRows()[0], fold: true, hiddenCount: 4 };
  const shown = (badge: Status | null, room: number) => agentTags({ ...row, badge }, null, room).segs.map((s) => s.t).join('');
  assert.deepEqual([shown(null, 6), shown(null, 5)], ['+4', '']);
  const icon = shown('waiting', 7);
  assert.equal(icon.length, 1);
  assert.deepEqual([shown('waiting', 8), shown('waiting', 6)], [`${icon} +4`, icon]);
  app.destroy();
});
