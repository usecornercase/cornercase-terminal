import assert from 'node:assert/strict';
import { test } from 'node:test';
import { App } from '../src/lib/demo/app';
import { WAITING } from '../src/lib/demo/flow';
import { ORCHESTRATOR, RUN_BRANCH, type Run, refusal } from '../src/lib/demo/flowrun';
import { workspaceLabel } from '../src/lib/demo/model';
import { Agent } from '../src/lib/demo/programs';
import { pills } from '../src/lib/demo/pills';
import { DIM, rect } from '../src/lib/term/grid';
import { world } from '../src/lib/demo/world';

const notices = new Map<App, string[]>();

function demo(columns = 160, rows = 60): App {
  const app = new App();
  const said: string[] = [];
  const notice = app.flowNotice.bind(app);
  app.flowNotice = (text: string) => {
    said.push(text);
    notice(text);
  };
  notices.set(app, said);
  app.virtual = true;
  app.resize(columns, rows);
  world(app, { scripted: true });
  const p = app.projects.findIndex((x) => x.folder === 'payments');
  app.selectProject(p);
  app.selectWorkspace(p, app.projects[p].workspaces.findIndex((w) => workspaceLabel(w) === RUN_BRANCH));
  app.toggleFlow();
  app.render();
  return app;
}

function shown(app: App, needle: string): boolean {
  app.render();
  return app.textAt(needle) !== null;
}

function playUntil(app: App, done: () => boolean, what: string, limit = 240000): void {
  for (let t = 0; t < limit && !done(); t += 250) {
    app.advance(250);
    app.render();
  }
  assert.ok(done(), `never ${what}`);
}

const until = (app: App, needle: string) => playUntil(app, () => shown(app, needle), `showed ${needle}`);

function click(app: App, needle: string, offset = 1): void {
  const at = app.textAt(needle);
  assert.ok(at, needle);
  app.pointerDown(at.x + offset, at.y, 0);
  app.pointerUp();
  app.render();
}

const labels = (app: App): string[] => (app.overlay?.kind === 'menu' ? app.overlay.actions.map((a) => app.menuLabel(a)) : []);

function pick(app: App, label: string): void {
  const i = labels(app).indexOf(label);
  assert.ok(i >= 0, `${label} in ${labels(app).join(' | ')}`);
  app.chooseMenu(i);
  app.render();
}

function askWork(app: App): void {
  click(app, ' claude: ');
  pick(app, '  work');
}

const run = (app: App): Run => app.runs[0];
const paneOf = (app: App, role: string) => app.findPane(run(app).members.find((m) => m.role === role)?.pane ?? -1)?.pane;
const accounts = (app: App) => ['orchestrator', 'coder', 'reviewer', 'security', 'tester'].map((role) => paneOf(app, role)?.account ?? '');
function restarted(app: App): void {
  const round = run(app).round;
  playUntil(app, () => !run(app).change && run(app).round > round, 'restarted');
  assert.equal(notices.get(app)?.at(-1), 'the team restarted on work for claude');
}

test('the Flow panel heading has one account button per agent with accounts, under its buttons', () => {
  const app = demo();
  const pill = app.textAt(' claude: System ▾ ');
  const stop = app.textAt(' stop… ');
  const place = app.textAt('payments ›');
  assert.ok(pill && stop && place);
  assert.equal(pill.y, stop.y + 1);
  assert.equal(pill.x, place.x);
  assert.equal(app.textAt('codex:'), null);
  assert.equal(app.textAt('gemini:'), null);
  app.destroy();
});

test('a narrow panel shortens the account buttons as the app does', () => {
  const two = [{ agent: 'claude', account: 'work' }, { agent: 'codex', account: 'System' }];
  assert.deepEqual(pills(rect(0, 0, 29, 1), two).map((p) => [p.r.x, p.text]), [[1, ' work ▾ '], [10, ' System ▾ ']]);
  assert.deepEqual(pills(rect(0, 0, 40, 1), two).map((p) => p.text), [' claude: work ▾ ', ' codex: System ▾ ']);
  assert.deepEqual(pills(rect(0, 0, 9, 1), [{ agent: 'claude', account: 'personal' }]).map((p) => p.text), [' per… ▾ ']);
  assert.deepEqual(pills(rect(0, 0, 8, 1), [{ agent: 'claude', account: 'personal' }]).map((p) => p.text), [' pe… ▾ ']);
  assert.deepEqual(pills(rect(0, 0, 6, 1), [{ agent: 'claude', account: 'personal' }]), []);
});

test('the account menu lists the own login and the accounts with a check on the team\'s', () => {
  const app = demo();
  click(app, ' claude: ');
  assert.deepEqual(labels(app), ['✓ System', '  home', '  work', 'manage accounts…']);
  pick(app, 'manage accounts…');
  assert.equal(app.overlay?.kind === 'settings' && app.overlay.page, 2);
  app.destroy();
});

test('picking an account waits for the team to be idle, with now and cancel', () => {
  const app = demo();
  askWork(app);
  assert.equal(app.toast?.text, 'the team restarts on work for claude once it is idle');
  const text = app.textAt(' restarting claude on work…'.trim());
  assert.ok(text);
  assert.equal(app.render().grid.at(text.x, text.y)?.fg, WAITING);
  const now = app.textAt(' now ');
  const cancel = app.textAt(' cancel ');
  assert.ok(now && cancel);
  assert.equal(now.y, text.y);
  assert.equal(cancel.y, text.y);
  assert.ok(text.x < now.x && now.x < cancel.x);
  assert.ok(shown(app, ' claude: System ▾ '));
  app.destroy();
});

test("the team's own account drops the change, and cancel drops them all", () => {
  const app = demo();
  askWork(app);
  click(app, ' claude: ');
  pick(app, '✓ System');
  assert.equal(app.toast?.text, 'claude stays on System');
  assert.ok(!shown(app, 'restarting claude'));
  askWork(app);
  click(app, ' cancel ');
  assert.equal(app.toast?.text, "the team's account change was cancelled");
  assert.ok(!shown(app, 'restarting claude'));
  app.destroy();
});

test('once idle the team restarts in its panes and the run goes on', () => {
  const app = demo();
  until(app, 'stage 1 of 3');
  const ids = run(app).members.map((m) => m.pane);
  askWork(app);
  playUntil(app, () => run(app).held, 'held its send');
  assert.ok(shown(app, 'the team of run 1 restarts on claude: work once it is idle'));
  assert.ok(shown(app, 'I end my turn'));
  playUntil(app, () => !!run(app).change?.moving, 'moving');
  assert.ok(shown(app, 'restarting claude on work…'));
  assert.ok(shown(app, ' cancel '));
  assert.ok(!shown(app, ' now '));
  const progress = run(app).progress;
  restarted(app);
  assert.ok(shown(app, ' claude: work ▾ '));
  assert.deepEqual(accounts(app), ['work', '', 'work', '', 'work']);
  assert.deepEqual(run(app).members.map((m) => m.pane), ids);
  assert.equal(run(app).progress, progress);
  const before = run(app).recorded;
  playUntil(app, () => run(app).recorded > before, 'sent the next stage');
  until(app, 'reached its end');
  app.destroy();
});

test('now restarts at once and a cut member gets its message again', () => {
  const app = demo();
  const reviewer = () => paneOf(app, 'reviewer');
  playUntil(app, () => reviewer()?.activity === 'working', 'reviewer works');
  const sent = run(app).messages.filter((m) => m.to === 'reviewer').length;
  askWork(app);
  click(app, ' now ');
  assert.equal(app.toast?.text, 'restarting the team on work for claude');
  restarted(app);
  playUntil(app, () => run(app).messages.filter((m) => m.to === 'reviewer').length === sent + 1, 'resent to the reviewer');
  assert.equal(run(app).progress.rounds(1), 0);
  until(app, 'reached its end');
  app.destroy();
});

test("while the conversations move the menu's accounts are disabled", () => {
  const app = demo();
  askWork(app);
  click(app, ' now ');
  assert.ok(run(app).change?.moving);
  click(app, ' claude: ');
  assert.deepEqual(labels(app), ['✓ System', '  home', '  work', "the team's conversations are moving", 'manage accounts…']);
  const home = app.textAt('  home');
  assert.ok(home);
  assert.ok(((app.render().grid.at(home.x + 2, home.y)?.attr ?? 0) & DIM) !== 0);
  app.toast = null;
  app.pointerDown(home.x + 2, home.y, 0);
  app.pointerUp();
  assert.equal(app.toast, null);
  assert.deepEqual(run(app).change?.to, [['claude', 'work']]);
  app.destroy();
});

test('a waiting change does not restart while the panel is closed', () => {
  const app = demo();
  askWork(app);
  app.toggleFlow();
  for (let t = 0; t < 60000; t += 250) app.advance(250);
  assert.deepEqual(run(app).change, { to: [['claude', 'work']], moving: false });
  app.toggleFlow();
  restarted(app);
  app.destroy();
});

test('the label reads mixed when the claude seats disagree', () => {
  const app = demo();
  const tester = paneOf(app, 'tester');
  assert.ok(tester);
  tester.account = 'home';
  assert.ok(shown(app, ' claude: mixed ▾ '));
  click(app, ' claude: ');
  assert.ok(labels(app).every((label) => !label.startsWith('✓')));
  app.destroy();
});

test('a restart at the run\'s end answers ok and the run starts over on the new account', () => {
  const app = demo();
  until(app, 'reached its end');
  askWork(app);
  restarted(app);
  assert.equal(paneOf(app, ORCHESTRATOR)?.account, 'work');
  until(app, 'stage 1 of 3');
  assert.equal(paneOf(app, ORCHESTRATOR)?.account, 'work');
  app.destroy();
});

test('a send refused while the conversations move says the team restarts once they have moved', () => {
  const app = demo();
  run(app).change = { to: [['claude', 'work']], moving: false };
  assert.equal(
    refusal(run(app), 3),
    'the team of run 1 restarts on claude: work once it is idle, so nothing was sent to pane 3: end your turn now; you will be told when the team is back, or that it did not restart, and can send it again then',
  );
  run(app).change = { to: [['claude', 'work']], moving: true };
  assert.match(refusal(run(app), 3), /^the team of run 1 restarts on claude: work as soon as its conversations have moved, so nothing was sent to pane 3: /);
  app.destroy();
});

test('a draft in a seat keeps a waiting change waiting, and the restart comes once it is gone', () => {
  const app = demo();
  until(app, 'reached its end');
  const reviewer = paneOf(app, 'reviewer');
  const agent = reviewer?.shell.fg;
  assert.ok(agent instanceof Agent);
  agent.paste('half a th');
  askWork(app);
  for (let t = 0; t < 10000; t += 250) app.advance(250);
  assert.deepEqual(run(app).change, { to: [['claude', 'work']], moving: false });
  assert.equal(agent.pending, 'half a th');
  for (const _ of 'half a th') agent.key({ key: 'Backspace' });
  restarted(app);
  app.destroy();
});

test('a change cancelled after the orchestrator ended its turn on a refusal tells it so, and the run goes on', () => {
  const app = demo();
  until(app, 'stage 1 of 3');
  askWork(app);
  playUntil(app, () => run(app).held, 'held its send');
  const before = run(app).recorded;
  click(app, ' cancel ');
  assert.ok(shown(app, 'Your team did not restart on another account'));
  playUntil(app, () => run(app).recorded > before, 'sent again');
  until(app, 'reached its end');
  app.destroy();
});

test('picking the team\'s own account after a refusal tells the orchestrator the change was cancelled', () => {
  const app = demo(300, 60);
  until(app, 'stage 1 of 3');
  askWork(app);
  playUntil(app, () => run(app).held, 'held its send');
  click(app, ' claude: ');
  pick(app, '✓ System');
  assert.ok(shown(app, 'Your team did not restart on another account (the account change was cancelled), so its panes'));
  assert.ok(!run(app).held);
  app.destroy();
});
