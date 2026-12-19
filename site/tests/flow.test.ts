import assert from 'node:assert/strict';
import { test } from 'node:test';
import { App } from '../src/lib/demo/app';
import { inputKey } from '../src/lib/demo/client';
import { type Flow, Progress, WAITING } from '../src/lib/demo/flow';
import { FULL_ISSUE, RUN_BRANCH } from '../src/lib/demo/flowrun';
import { keysItems } from '../src/lib/demo/keys';
import { markPane, workspaceLabel } from '../src/lib/demo/model';
import { world } from '../src/lib/demo/world';

const key = (k: string, ctrl = false) => ({ key: k, metaKey: false, isComposing: false, ctrlKey: ctrl, altKey: false, shiftKey: false });

function demo(columns = 140, rows = 46): App {
  const app = new App();
  app.virtual = true;
  app.resize(columns, rows);
  world(app, { scripted: true });
  return app;
}

function toRun(app: App): void {
  const p = app.projects.findIndex((x) => x.folder === 'payments');
  app.selectProject(p);
  app.selectWorkspace(p, app.projects[p].workspaces.findIndex((w) => workspaceLabel(w) === RUN_BRANCH));
  app.render();
}

function endOf(app: App) {
  app.render();
  let at = null;
  for (let n = 0; app.textAt('◆', n); n++) at = app.textAt('◆', n);
  return at;
}

function shown(app: App, needle: string): boolean {
  app.render();
  return app.textAt(needle) !== null;
}

function playUntil(app: App, needle: string, limit = 240000): void {
  for (let t = 0; t < limit && !shown(app, needle); t += 250) app.advance(250);
  assert.ok(shown(app, needle), `never showed ${needle}`);
}

const send = (p: Progress, flow: Flow, to: string, at: number) => p.send(flow, { from: 'orchestrator', to, text: `to ${to}`, at });

test('progress follows the plan: next stage, a loop round, a step outside the plan', () => {
  const p = new Progress();
  const last = () => p.last;
  send(p, FULL_ISSUE, 'coder', 0);
  assert.equal(last(), null);
  send(p, FULL_ISSUE, 'reviewer', 1000);
  assert.deepEqual(last()?.edge, { kind: 'forward', stage: 0 });
  send(p, FULL_ISSUE, 'security', 2000);
  assert.equal(last()?.to, 'security');
  send(p, FULL_ISSUE, 'coder', 3000);
  assert.deepEqual([last()?.edge, p.rounds(1)], [{ kind: 'loop', stage: 1 }, 1]);
  send(p, FULL_ISSUE, 'tester', 4000);
  assert.deepEqual(p.outside, { kind: 'outside', from: 0, to: 2 });
  assert.equal(p.message({ kind: 'forward', stage: 0 })?.text, 'to security');
  assert.equal(p.message({ kind: 'forward', stage: 0 }, 'reviewer')?.text, 'to reviewer');
  assert.equal(p.travelled(4500), 0.5);
  assert.equal(p.travelled(5000), null);
});

test('progress lists the stages not run since the last change', () => {
  const p = new Progress();
  for (const to of ['coder', 'reviewer', 'coder']) send(p, FULL_ISSUE, to, 0);
  assert.deepEqual(p.notRun, [1, 2]);
  send(p, FULL_ISSUE, 'reviewer', 0);
  assert.deepEqual(p.notRun, [2]);
  send(p, FULL_ISSUE, 'tester', 0);
  assert.deepEqual(p.notRun, []);
  const skipped = new Progress();
  for (const to of ['coder', 'tester']) send(skipped, FULL_ISSUE, to, 0);
  assert.deepEqual(skipped.notRun, []);
  send(skipped, FULL_ISSUE, 'reviewer', 0);
  assert.deepEqual(skipped.notRun, [2]);
});

test('a later step back keeps the stages still owed from an earlier change', () => {
  const flow: Flow = {
    ...FULL_ISSUE,
    stages: [
      { roles: ['a'] },
      { roles: ['b'], back: { to: 1, when: 'findings', atMost: 3 } },
      { roles: ['c'] },
      { roles: ['d'], back: { to: 3, when: 'findings', atMost: 3 } },
    ],
  };
  const p = new Progress();
  for (const to of ['a', 'b', 'a', 'c', 'd']) send(p, flow, to, 0);
  assert.deepEqual(p.notRun, [1]);
  send(p, flow, 'c', 0);
  assert.deepEqual(p.notRun, [1, 3]);
});

test('the run workspace offers show flow in its menu, and the panel draws the plan', () => {
  const app = demo();
  const said: string[] = [];
  app.on((event, detail) => event === 'narrate' && detail && said.push(detail));
  toRun(app);
  assert.equal(said[0], app.narration.flowHint);
  const p = app.projects.find((x) => x.folder === 'payments');
  const w = p?.workspaces.find((x) => workspaceLabel(x) === RUN_BRANCH);
  assert.ok(p && w);
  app.openMenu({ x: 4, y: 4 }, { kind: 'workspace', project: p.id, workspace: w.id });
  app.render();
  assert.ok(app.textAt('show flow'));
  if (app.overlay?.kind !== 'menu') return;
  app.chooseMenu(app.overlay.actions.findIndex((a) => a.kind === 'showFlow'));
  assert.equal(app.flowShown(), true);
  assert.ok(shown(app, 'Full issue'));
  for (const text of ['orchestrator', 'codex · gpt-5.4', 'findings · 0/3', 'failures · 0/2', '◆ open a pull request']) assert.ok(shown(app, text), text);
  inputKey(app, key('Escape'));
  assert.equal(app.flowShown(), false);
  app.destroy();
});

test('the run plays while its panel shows: working boxes, a round, then the end', () => {
  const app = demo();
  toRun(app);
  app.toggleFlow();
  playUntil(app, '┏━ coder');
  playUntil(app, 'findings · 1/3');
  playUntil(app, '┏━ tester');
  playUntil(app, 'marked as pending review');
  app.render();
  const end = endOf(app);
  assert.ok(end);
  assert.equal(app.render().grid.at(end.x, end.y)?.fg, 27);
  const run = app.runs[0];
  const done = () => run.members.slice(1).filter((m) => app.findPane(m.pane)?.pane.unseen).length;
  assert.equal(done(), 0);
  playUntil(app, '┏━ coder', 60000);
  assert.deepEqual([done(), run.messages.length], [0, 1]);
  assert.ok(!shown(app, 'exited'));
  app.destroy();
});

test('the run waits while its panel is closed', () => {
  const app = demo();
  toRun(app);
  app.advance(60000);
  assert.equal(app.runs[0].messages.length, 0);
  app.destroy();
});

test('a box goes to its tab, and an arrow shows the last message sent along it', () => {
  const app = demo();
  toRun(app);
  app.toggleFlow();
  playUntil(app, '┏━ reviewer');
  app.advance(1500);
  app.render();
  const arrow = app.textAt('▼');
  assert.ok(arrow);
  app.pointerDown(arrow.x, arrow.y, 0);
  app.pointerUp();
  assert.equal(app.overlay?.kind, 'flowMessage');
  assert.ok(shown(app, 'orchestrator → '));
  inputKey(app, key('Enter'));
  assert.equal(app.overlay, null);
  assert.ok(shown(app, 'copied to clipboard'));
  const coder = app.textAt('─ coder ─');
  assert.ok(coder);
  app.pointerDown(coder.x + 2, coder.y, 0);
  app.pointerUp();
  assert.equal(app.tab()?.name, 'coder');
  app.destroy();
});

test('a message dialog closes when its run starts over', () => {
  const app = demo();
  toRun(app);
  app.toggleFlow();
  playUntil(app, '┏━ reviewer');
  app.advance(1500);
  app.render();
  const arrow = app.textAt('▼');
  assert.ok(arrow);
  app.pointerDown(arrow.x, arrow.y, 0);
  app.pointerUp();
  assert.equal(app.overlay?.kind, 'flowMessage');
  app.runs[0].progress = new Progress();
  app.render();
  assert.equal(app.overlay, null);
  app.destroy();
});

test('each branch of an arrow opens the message its own role got', () => {
  const app = demo();
  toRun(app);
  app.toggleFlow();
  playUntil(app, '┏━ security');
  app.advance(1500);
  const opened = (nth: number) => {
    app.render();
    const arrow = app.textAt('▼', nth);
    assert.ok(arrow);
    app.pointerDown(arrow.x, arrow.y, 0);
    app.pointerUp();
    app.render();
    const heading = ['reviewer', 'security'].find((role) => app.textAt(`orchestrator → ${role} · sent`));
    app.closeOverlay();
    return heading;
  };
  assert.deepEqual([opened(0), opened(1)], ['reviewer', 'security']);
  app.destroy();
});

test('the keys menu lists the flow keys, and a workspace without a run says so', () => {
  const app = demo(110, 38);
  assert.deepEqual(
    keysItems('workspace').map((item) => item.key),
    ['n', 's', 'r', 'f', 'a', 'o', 'x'],
  );
  app.config.prefix = 'ctrl+]';
  for (const k of [key(']', true), key('w'), key('f')]) inputKey(app, k);
  assert.equal(app.flowShown(), false);
  assert.ok(shown(app, 'this workspace runs no flow'));
  app.destroy();
});

test("the workspaces' + New offers a workspace or a flow, and the projects' + New no flow", () => {
  const app = demo();
  app.render();
  const labels = () => (app.overlay?.kind === 'menu' ? app.overlay.actions.map((a) => app.menuLabel(a)) : []);
  const click = (nth: number) => {
    const at = app.textAt('+ New', nth);
    assert.ok(at);
    app.pointerDown(at.x + 1, at.y, 0);
    app.pointerUp();
    app.render();
  };
  click(0);
  assert.deepEqual(labels(), ['open project', 'new group']);
  app.closeOverlay();
  app.render();
  click(1);
  assert.deepEqual(labels(), ['new workspace', 'start a flow…']);
  app.chooseMenu(0);
  assert.equal(app.overlay?.kind, 'newWorkspace');
  app.destroy();
});

test('starting and editing flows need a real cornercase', () => {
  const app = demo(110, 38);
  app.openNewWorkspaceMenu({ x: 2, y: 2 }, app.active);
  if (app.overlay?.kind !== 'menu') return assert.fail('no menu');
  app.chooseMenu(app.overlay.actions.findIndex((a) => a.kind === 'startFlow'));
  assert.ok(shown(app, 'the demo only plays the flow in payments'));
  app.openSettings();
  inputKey(app, key('ArrowRight'));
  assert.equal(app.settingsRows(1).some((row) => row.id === 'flows'), false);
  inputKey(app, key('ArrowRight'));
  inputKey(app, key('ArrowRight'));
  const rows = app.settingsRows(3);
  assert.deepEqual(rows.map((row) => row.label), ['Arena', 'Bug, test first', 'Cross review', 'Full issue', 'Quick']);
  app.settingsClick(rows.findIndex((row) => row.label === 'Quick'));
  assert.ok(shown(app, 'the demo only plays the flow in payments'));
  app.destroy();
});

test('a repository project offers project settings, which need a real cornercase', () => {
  const app = demo(110, 38);
  app.openMenu({ x: 2, y: 2 }, { kind: 'project', project: app.projects[app.active].id });
  if (app.overlay?.kind !== 'menu') return assert.fail('no menu');
  const at = app.overlay.actions.findIndex((a) => a.kind === 'projectSettings');
  assert.ok(at >= 0);
  assert.equal(app.menuLabel(app.overlay.actions[at]), 'project settings');
  app.chooseMenu(at);
  assert.ok(shown(app, 'the demo runs no setup scripts'));
  app.destroy();
});

test('a repository project offers worktrees, which need a real cornercase', () => {
  const app = demo(110, 38);
  app.openMenu({ x: 2, y: 2 }, { kind: 'project', project: app.projects[app.active].id });
  if (app.overlay?.kind !== 'menu') return assert.fail('no menu');
  const at = app.overlay.actions.findIndex((a) => a.kind === 'worktrees');
  assert.ok(at >= 0);
  assert.equal(app.menuLabel(app.overlay.actions[at]), 'worktrees');
  app.chooseMenu(at);
  assert.ok(shown(app, 'the demo has no worktrees on disk'));
  app.destroy();
});

test("the Flow panel lists the run's files as it plays, and a click opens one", () => {
  const app = demo(140, 60);
  toRun(app);
  app.toggleFlow();
  app.render();
  assert.ok(shown(app, 'Files · 1'));
  assert.ok(shown(app, 'task.md'));
  assert.ok(shown(app, 'nothing yet'));
  playUntil(app, 'coder-1.md');
  assert.ok(shown(app, 'Files · '));
  const at = app.textAt('coder-1.md');
  assert.ok(at);
  app.pointerDown(at.x + 1, at.y, 0);
  app.pointerUp();
  app.render();
  assert.equal(app.filesShown(), true);
  assert.ok(shown(app, '# coder, answer 1'));
  app.destroy();
});

test("the run's folder holds the task from the start, and a click shows it whole", () => {
  const app = demo(140, 60);
  toRun(app);
  app.toggleFlow();
  app.render();
  const at = app.textAt('task.md');
  assert.ok(at);
  app.pointerDown(at.x + 1, at.y, 0);
  app.pointerUp();
  app.render();
  assert.equal(app.filesShown(), true);
  assert.ok(shown(app, 'Check the Stripe signature'));
  app.destroy();
});

test("back from a run's file shows the Flow panel again, scrolled where it was", () => {
  const app = demo(140, 60);
  toRun(app);
  app.toggleFlow();
  playUntil(app, 'coder-1.md');
  app.resize(140, 26);
  app.render();
  for (let n = 0; n < 60 && !app.textAt('coder-1.md'); n++) {
    app.scrollFlow(1);
    app.render();
  }
  const scroll = app.flowScroll;
  assert.ok(scroll > 0);
  const at = app.textAt('coder-1.md');
  assert.ok(at);
  app.pointerDown(at.x + 1, at.y, 0);
  app.pointerUp();
  assert.equal(app.filesShown(), true);
  app.render();
  const back = app.textAt('‹');
  assert.ok(back);
  app.pointerDown(back.x, back.y, 0);
  app.pointerUp();
  app.render();
  assert.equal(app.flowShown(), true);
  assert.equal(app.filesShown(), false);
  assert.equal(app.flowScroll, scroll);
  assert.deepEqual(app.textAt('coder-1.md'), at);
  app.destroy();
});

test('the end stays lit once the orchestrator marked it, until the run starts over', () => {
  const app = demo();
  toRun(app);
  app.toggleFlow();
  playUntil(app, 'marked as pending review');
  app.render();
  const end = endOf(app);
  assert.ok(end);
  const own = app.findPane(app.runs[0].members[0].pane)?.pane;
  assert.ok(own);
  assert.equal(app.render().grid.at(end.x, end.y)?.fg, 27);
  markPane(own, false);
  assert.equal(app.render().grid.at(end.x, end.y)?.fg, 27);
  playUntil(app, '┏━ coder', 60000);
  assert.notEqual(app.render().grid.at(end.x, end.y)?.fg, 27);
  app.destroy();
});

test('the Flow panel heading follows the run: running, its stage, its loop and its end', () => {
  const app = demo(140, 60);
  toRun(app);
  app.toggleFlow();
  assert.ok(shown(app, 'Full issue · running'));
  assert.ok(shown(app, 'not started'));
  playUntil(app, 'stage 1 of 3');
  assert.ok(shown(app, 'payments ›'));
  playUntil(app, 'findings 1/3');
  assert.ok(shown(app, 'stage 1 of 3 · findings 1/3'));
  playUntil(app, 'reached its end');
  assert.equal(app.textAt('Full issue · running'), null);
  app.destroy();
});

test('the Flow panel heading says which stages have not run since the last change, in orange, until they get the work', () => {
  const app = demo(160, 60);
  toRun(app);
  app.toggleFlow();
  playUntil(app, 'stage 2 and 3 not run since the last change');
  const at = app.textAt('stage 2 and 3 not run since the last change');
  assert.ok(at);
  assert.equal(app.render().grid.at(at.x, at.y)?.fg, WAITING);
  playUntil(app, 'stage 3 not run since the last change');
  playUntil(app, 'stage 3 of 3');
  assert.equal(app.textAt('not run since the last change'), null);
  app.destroy();
});

test('the note on its own row stays when the panel is scrolled past the summary', () => {
  const app = demo(110, 60);
  toRun(app);
  app.toggleFlow();
  playUntil(app, 'stage 2 and 3 not run');
  assert.equal(app.scrollFlow(3), true);
  assert.ok(shown(app, 'stage 2 and 3 not run'));
  app.destroy();
});

test('the Flow panel lists the team, and a click on a row goes to that role', () => {
  const app = demo(140, 60);
  toRun(app);
  app.toggleFlow();
  assert.ok(shown(app, 'Team · 5'));
  const rows = ['orchestrator', 'coder', 'reviewer', 'security', 'tester'].map((role) => {
    const at = app.textAt(`${role} `);
    assert.ok(at, role);
    return at.y;
  });
  assert.deepEqual([...rows].sort((a, b) => a - b), rows);
  assert.ok(shown(app, 'codex · gpt-5.4'));
  const reviewer = app.textAt('reviewer ');
  assert.ok(reviewer);
  app.pointerDown(reviewer.x + 1, reviewer.y, 0);
  app.pointerUp();
  assert.equal(app.tab()?.name, 'reviewer');
  app.destroy();
});

test('a role whose agent exited reads exited with a ▶ in the Flow panel, and the ▶ brings it back', () => {
  const app = demo(140, 60);
  toRun(app);
  app.toggleFlow();
  const run = app.runs[0];
  const coder = run.members.find((m) => m.role === 'coder')?.pane ?? 0;
  const found = app.findPane(coder);
  assert.ok(found);
  assert.equal(app.reopenableCount(run.workspace), 0);
  found.pane.shell.finish();
  assert.ok(shown(app, '▶ coder'));
  const mark = app.textAt('▶ coder');
  assert.ok(mark);
  assert.equal(app.render().grid.at(mark.x, mark.y)?.fg, 6);
  assert.equal(app.render().grid.at(mark.x + 2, mark.y)?.fg, 8);
  assert.ok(shown(app, 'exited'));
  assert.equal(app.reopenableCount(run.workspace), 1);
  app.pointerDown(mark.x + 2, mark.y, 0);
  app.pointerUp();
  assert.equal(app.tab()?.name, 'coder');
  app.pointerDown(mark.x, mark.y, 0);
  app.pointerUp();
  assert.ok(found.pane.shell.fg);
  assert.match(app.toast?.text ?? '', /1 agent reopened in /);
  assert.ok(!shown(app, '▶ coder'));
  assert.equal(app.reopenableCount(run.workspace), 0);
  app.destroy();
});

test('a pane whose shell runs a job is not an exited role', () => {
  const app = demo(140, 60);
  toRun(app);
  app.toggleFlow();
  const run = app.runs[0];
  const coder = run.members.find((m) => m.role === 'coder')?.pane ?? 0;
  const found = app.findPane(coder);
  assert.ok(found);
  found.pane.shell.finish();
  assert.ok(shown(app, '▶ coder'));
  found.pane.shell.run('npm run dev');
  assert.ok(found.pane.shell.busy);
  assert.ok(!shown(app, '▶ coder'));
  assert.equal(app.reopenableCount(run.workspace), 0);
  app.destroy();
});

test('the Flow panel lists the messages newest first, and a click opens one with copy', () => {
  const app = demo(140, 60);
  toRun(app);
  app.toggleFlow();
  assert.ok(shown(app, 'Messages · 0'));
  playUntil(app, 'Messages · 3');
  const first = app.textAt('#1 ·');
  const last = app.textAt('#3 ·');
  assert.ok(first && last);
  assert.ok(last.y < first.y);
  assert.ok(shown(app, 'stage 1 → 2'));
  const copied: string[] = [];
  app.on((event, detail) => {
    if (event === 'copy' && detail) copied.push(detail);
  });
  app.pointerDown(first.x, first.y, 0);
  app.pointerUp();
  assert.equal(app.overlay?.kind, 'flowMessage');
  assert.ok(shown(app, 'orchestrator → coder · sent'));
  inputKey(app, key('Enter'));
  assert.deepEqual(copied, ['Check the Stripe signature before handling a webhook, then commit.']);
  app.destroy();
});

test('the Flow panel shows file sizes, and open folder and stop need a real cornercase', () => {
  const app = demo(140, 60);
  toRun(app);
  app.toggleFlow();
  playUntil(app, 'coder-1.md');
  assert.ok(shown(app, ' bytes · ') || shown(app, ' KB · '));
  const folder = app.textAt('open folder');
  assert.ok(folder);
  app.pointerDown(folder.x + 1, folder.y, 0);
  app.pointerUp();
  assert.match(app.toast?.text ?? '', /the demo opens no other apps/);
  app.advance(7000);
  const stop = app.textAt(' stop… ');
  assert.ok(stop);
  app.pointerDown(stop.x + 1, stop.y, 0);
  app.pointerUp();
  assert.match(app.toast?.text ?? '', /the demo closes no agents/);
  app.destroy();
});
