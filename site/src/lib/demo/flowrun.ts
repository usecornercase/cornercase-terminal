import type { App } from './app';
import { type Edge, type Flow, type FlowRole, type Message, Progress, TRAVEL } from './flow';
import { type Pane, type Project, type Workspace, markPane } from './model';
import { Agent } from './programs';
import { accountLabel } from './data';

export const ORCHESTRATOR = 'orchestrator';
export const RUN_BRANCH = 'fix/webhook-signature';
export const RUN_DIR = '/home/you/.local/state/cornercase/runs/2026-10-17-fix-webhook-signature';
export const RUN_TASK = 'Check the Stripe signature before a webhook changes a charge.';
const MEMBER_PACE = 1500;
const BETWEEN = 1500;
const POLL = 300;
const AGAIN_AFTER = 20000;
const FRAME = 50;

export interface RunMessage extends Message {
  seq: number;
  edge: Edge | null;
}

export interface Run {
  workspace: number;
  flow: Flow;
  task: string;
  members: { role: string; pane: number }[];
  progress: Progress;
  messages: RunMessage[];
  recorded: number;
  files: RunFile[];
  ended: boolean;
  change: TeamChange | null;
  stage: number;
  sent: boolean;
  held: boolean;
  round: number;
}

export interface TeamChange {
  to: [string, string][];
  moving: boolean;
}

export interface Resume {
  note: string;
  resend: string[];
}

export interface RunFile {
  name: string;
  at: number;
  text: string;
  bytes: number;
}

export const FULL_ISSUE: Flow = {
  name: 'Full issue',
  orchestrator: { name: ORCHESTRATOR, agent: 'claude', model: 'opus' },
  roles: [
    { name: 'coder', agent: 'codex', model: 'gpt-5.4' },
    { name: 'reviewer', agent: 'claude' },
    { name: 'security', agent: 'gemini' },
    { name: 'tester', agent: 'claude' },
  ],
  stages: [
    { roles: ['coder'] },
    { roles: ['reviewer', 'security'], back: { to: 1, when: 'findings', atMost: 3 } },
    { roles: ['tester'], back: { to: 1, when: 'failures', atMost: 2 } },
  ],
  end: 'open a pull request',
};

const SCRIPT: [string, string][][] = [
  [['coder', 'Check the Stripe signature before handling a webhook, then commit.']],
  [
    ['reviewer', 'Review the signature check on this branch against main.'],
    ['security', 'Look for security problems in the signature check.'],
  ],
  [['coder', 'reviewer found 1 problem: compare the signatures in constant time.']],
  [
    ['reviewer', 'Review it again: coder now compares in constant time.'],
    ['security', 'Look for security problems again.'],
  ],
  [['tester', 'Test the webhooks with a signed and a forged event.']],
];

const ARGS: Record<string, string[]> = {
  claude: ['--dangerously-skip-permissions'],
  codex: ['--dangerously-bypass-approvals-and-sandbox'],
  gemini: ['--yolo', '--skip-trust'],
};

function agentOf(app: App, run: Run, role: string): Agent | null {
  const id = run.members.find((m) => m.role === role)?.pane;
  const fg = id === undefined ? null : app.findPane(id)?.pane.shell.fg;
  return fg instanceof Agent ? fg : null;
}

const taskFile = (app: App): RunFile => ({ name: 'task.md', at: app.now(), text: RUN_TASK, bytes: RUN_TASK.length });

export function startRole(app: App, p: Project, w: Workspace, pane: Pane, role: FlowRole): void {
  const args = [...(ARGS[role.agent] ?? []), ...(role.model ? ['--model', role.model] : [])];
  pane.shell.start(new Agent(app.host(p, w, () => pane.id), () => pane.shell.finish(), role.agent, args, { trusted: true }));
}

export const exited = (pane: Pane): boolean => !pane.shell.busy;

const exitedPane = (app: App, id: number): boolean => {
  const found = app.findPane(id);
  return !!found && exited(found.pane);
};

export function exitedPanes(app: App, run: Run): number[] {
  const roles = [ORCHESTRATOR, ...run.flow.roles.map((r) => r.name)];
  const ids = roles.map((role) => run.members.find((m) => m.role === role)?.pane);
  return ids.filter((id): id is number => id !== undefined && exitedPane(app, id));
}

export function bringBack(app: App, run: Run): number {
  const back = exitedPanes(app, run);
  const roles = [run.flow.orchestrator, ...run.flow.roles];
  const lead = run.members.find((m) => m.role === ORCHESTRATOR)?.pane;
  const order = [...back.filter((id) => id !== lead), ...back.filter((id) => id === lead)];
  for (const id of order) {
    const found = app.findPane(id);
    const role = roles.find((r) => run.members.find((m) => m.role === r.name)?.pane === id);
    if (found && role) startRole(app, found.p, found.w, found.pane, role);
  }
  return order.length;
}

export function startRun(app: App, p: Project): Run {
  const w = app.addWorkspace(p, RUN_BRANCH, true);
  const run: Run = { workspace: w.id, flow: FULL_ISSUE, task: RUN_TASK, members: [], progress: new Progress(), messages: [], recorded: 0, files: [taskFile(app)], ended: false, change: null, stage: 0, sent: false, held: false, round: 0 };
  for (const role of [FULL_ISSUE.orchestrator, ...FULL_ISSUE.roles]) {
    const pane = app.newPane(p, w);
    if (run.members.length) pane.parent = run.members[0].pane;
    startRole(app, p, w, pane, role);
    const tab = app.newTab([pane]);
    tab.name = role.name;
    w.tabs.push(tab);
    run.members.push({ role: role.name, pane: pane.id });
  }
  app.runs.push(run);
  play(app, run);
  return run;
}

export function record(app: App, run: Run, to: string, text: string): void {
  const message = { from: ORCHESTRATOR, to, text, at: app.now() };
  const edge = run.progress.send(run.flow, message);
  run.messages.push({ ...message, seq: ++run.recorded, edge });
  for (let t = FRAME; t <= TRAVEL + FRAME; t += FRAME) app.after(t, () => app.dirty());
  app.dirty();
}

const RUN_ID = 1;
const HELD_REPLY = 'The team restarts on another account: I end my turn and send again once it is back.';

function teamRestartHolds(run: Run): string {
  const to = (run.change?.to ?? []).map(([agent, account]) => `${agent}: ${accountLabel(account)}`);
  const when = run.change?.moving ? 'as soon as its conversations have moved' : 'once it is idle';
  return `the team of run ${RUN_ID} restarts on ${to.join(', ')} ${when}`;
}

export const refusal = (run: Run, pane: number): string => `${teamRestartHolds(run)}, so nothing was sent to pane ${pane}: end your turn now; you will be told when the team is back, or that it did not restart, and can send it again then`;

function write(app: App, run: Run, role: string, summary: string): void {
  const n = run.files.filter((f) => f.name.startsWith(`${role}-`)).length + 1;
  const text = `# ${role}, answer ${n}\n\n${summary}\n`;
  run.files.push({ name: `${role}-${n}.md`, at: app.now(), text, bytes: text.length });
  app.dirty();
}

export const resume = (app: App, run: Run, back: Resume): void => play(app, run, back);

function play(app: App, run: Run, back?: Resume): void {
  const round = run.round;
  const live = () => run.round === round;
  const pane = (role: string) => run.members.find((m) => m.role === role)?.pane ?? 0;
  const lead = () => agentOf(app, run, ORCHESTRATOR);
  const later = (ms: number, then: () => void) => app.after(ms, () => live() && then());
  const when = (ready: () => boolean, then: () => void) => {
    const check = () => {
      if (!live()) return;
      if (app.flowPlaying(run) && ready()) then();
      else app.after(POLL, check);
    };
    app.after(POLL, check);
  };
  const send = (role: string, text: string) => {
    lead()?.tool('Bash', `cornercase send --pane ${pane(role)} --enter '${text}'`, `sent to ${role}`);
    agentOf(app, run, role)?.submit(text, MEMBER_PACE);
    record(app, run, role, text);
  };
  const hold = (role: string) => {
    lead()?.tool('Bash', `cornercase send --pane ${pane(role)} --enter '…'`, refusal(run, pane(role)));
    lead()?.end(HELD_REPLY, '40s');
    run.held = true;
    app.dirty();
  };
  const stage = (i: number, only: string[] | null = null) => {
    run.stage = i;
    const sends = SCRIPT[i];
    if (!sends) return finish();
    if (only === null) run.sent = false;
    if (run.change) return hold(sends[0][0]);
    if (only === null) {
      for (const [role, text] of sends) send(role, text);
      run.sent = true;
    } else for (const [role, text] of sends) if (only.includes(role)) send(role, text);
    const panes = sends.map(([role]) => `--pane ${pane(role)}`).join(' ');
    lead()?.tool('Bash', `cornercase wait --all ${panes} --until turn-over --timeout 540`, 'idle');
    when(
      () => sends.every(([role]) => !agentOf(app, run, role)?.working),
      () => {
        const summary = i === 1 ? 'reviewer: 1 finding, security: no findings' : 'done';
        for (const [role, text] of sends) write(app, run, role, role === 'reviewer' && i === 1 ? 'One finding: compare the signatures in constant time.' : `Done: ${text}`);
        lead()?.tool('Bash', `cornercase read --last-message ${panes}`, summary);
        write(app, run, ORCHESTRATOR, `Read ${sends.map(([role]) => role).join(' and ')}: ${summary}.`);
        later(BETWEEN, () => when(() => true, () => stage(i + 1)));
      },
    );
  };
  const again = () => {
    const own = app.findPane(pane(ORCHESTRATOR))?.pane;
    later(AGAIN_AFTER, () =>
      when(
        () => true,
        () => {
          if (own) markPane(own, false);
          run.progress = new Progress();
          run.ended = false;
          run.messages = [];
          run.recorded = 0;
          run.files = [taskFile(app)];
          begin();
        },
      ),
    );
  };
  const finish = () => {
    run.stage = SCRIPT.length;
    const own = app.findPane(pane(ORCHESTRATOR))?.pane;
    lead()?.tool('Bash', 'gh pr create --fill', 'https://github.com/acme/payments/pull/31');
    lead()?.tool('Bash', `cornercase mark --pane ${pane(ORCHESTRATOR)}`, 'marked as pending review');
    lead()?.end('**Done.** The pull request is open: one round of review fixed the comparison, and the tests pass.', '2m 40s');
    if (own) markPane(own, true);
    app.dirty();
    again();
  };
  const begin = () => {
    run.stage = 0;
    run.sent = false;
    lead()?.begin(`You are the orchestrator of a team of coding agents that cornercase started for the flow "Full issue". Task: ${RUN_TASK}`);
    lead()?.tool('Bash', `cornercase wait --all ${run.members.slice(1).map((m) => `--pane ${m.pane}`).join(' ')} --until turn-over --timeout 540`, 'all ready');
    later(BETWEEN, () => stage(0));
  };
  const goOn = (b: Resume) => {
    run.held = false;
    lead()?.begin(b.note);
    if (run.stage >= SCRIPT.length) {
      lead()?.end('ok', '3s');
      app.dirty();
      return again();
    }
    const sent = run.sent;
    later(BETWEEN, () => stage(run.stage, sent ? b.resend : null));
  };
  if (back) goOn(back);
  else when(() => true, begin);
}
