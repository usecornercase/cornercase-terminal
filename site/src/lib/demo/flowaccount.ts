import type { App } from './app';
import { AGENT_ACCOUNTS, accountLabel } from './data';
import { ORCHESTRATOR, RUN_DIR, type Run, type TeamChange, exited, resume, startRole } from './flowrun';
import { type Pane, paneStatus } from './model';
import { AGENT_KINDS, Agent } from './programs';
import type { Pill } from './pills';

const MIXED = 'mixed';
const MOVING = 1500;
const MOVING_NOTE = "the team's conversations are moving";
const POLL = 300;
const TEAM_CANCELLED = 'the account change was cancelled in the window';
const KIND_CANCELLED = 'the account change was cancelled';

type Asked = 'waiting' | 'cancelled' | 'unchanged';

interface Seat {
  role: string;
  pane: Pane;
}

const order = (kind: string): number => Object.keys(AGENT_KINDS).indexOf(kind);
const roles = (run: Run) => [run.flow.orchestrator, ...run.flow.roles];

function teamKinds(run: Run): string[] {
  const kinds = new Set(roles(run).map((role) => role.agent));
  return Object.keys(AGENT_KINDS).filter((kind) => kinds.has(kind) && (AGENT_ACCOUNTS[kind] ?? []).length > 0);
}

function teamSeats(app: App, run: Run, kind: string): Seat[] {
  const seats: Seat[] = [];
  for (const member of run.members) {
    const role = roles(run).find((r) => r.name === member.role);
    const pane = app.findPane(member.pane)?.pane;
    if (role?.agent === kind && pane) seats.push({ role: member.role, pane });
  }
  return [...seats.filter((s) => s.role !== ORCHESTRATOR), ...seats.filter((s) => s.role === ORCHESTRATOR)];
}

function teamAccounts(app: App, run: Run, kind: string): string[] {
  return [...new Set(teamSeats(app, run, kind).map((seat) => seat.pane.account ?? ''))].sort();
}

export function teamAccount(app: App, run: Run, kind: string): string | null {
  const accounts = teamAccounts(app, run, kind);
  return accounts.length === 1 ? accounts[0] : null;
}

const pillKinds = (app: App, run: Run): string[] => teamKinds(run).filter((kind) => teamSeats(app, run, kind).length > 0);

export function flowPills(app: App, run: Run): Pill[] {
  return pillKinds(app, run).map((agent) => {
    const one = teamAccount(app, run, agent);
    return { agent, account: one === null ? MIXED : accountLabel(one) };
  });
}

export const pillKind = (app: App, run: Run, index: number): string | undefined => pillKinds(app, run)[index];

export function blocker(app: App, run: Run, kind: string): string | null {
  if (!teamSeats(app, run, kind).length) return `no ${kind} agent of this run is open`;
  return run.change?.moving ? MOVING_NOTE : null;
}

export const accountAt = (kind: string, index: number): string | undefined => (index === 0 ? '' : AGENT_ACCOUNTS[kind]?.[index - 1]);
export const accountCount = (kind: string): number => 1 + (AGENT_ACCOUNTS[kind] ?? []).length;

export function ask(app: App, run: Run, kind: string, to: string): Asked {
  if (teamAccount(app, run, kind) === to) {
    const change = run.change;
    if (!change?.to.some(([k]) => k === kind)) return 'unchanged';
    change.to = change.to.filter(([k]) => k !== kind);
    if (!change.to.length) drop(app, run, KIND_CANCELLED);
    return 'cancelled';
  }
  const fresh = !run.change;
  const change: TeamChange = run.change ?? { to: [], moving: false };
  change.to = [...change.to.filter(([k]) => k !== kind), [kind, to] as [string, string]].sort(([a], [b]) => order(a) - order(b));
  run.change = change;
  if (fresh) drive(app, run, change);
  return 'waiting';
}

function drop(app: App, run: Run, why: string): void {
  run.change = null;
  if (!run.held) return;
  run.held = false;
  run.round++;
  resume(app, run, { note: teamUnchanged(why), resend: [] });
}

export function cancel(app: App, run: Run): boolean {
  if (!run.change) return false;
  drop(app, run, TEAM_CANCELLED);
  return true;
}

export function changeText(run: Run): { text: string; moving: boolean } | null {
  if (!run.change) return null;
  const to = run.change.to.map(([agent, account]) => `${agent} on ${accountLabel(account)}`);
  return { text: `restarting ${to.join(', ')}…`, moving: run.change.moving };
}

const changeLabels = (run: Run): string => (run.change?.to ?? []).map(([agent, account]) => `${accountLabel(account)} for ${agent}`).join(', ');

const teamUnchanged = (why: string): string =>
  `Your team did not restart on another account (${why}), so its panes and accounts are as they were. A send refused while the change waited was not delivered: send it again, then go on with the plan.`;

function draft(pane: Pane): boolean {
  const fg = pane.shell.fg;
  if (fg instanceof Agent) return fg.pending !== '';
  return !fg && pane.shell.input !== '';
}

function quiet(app: App, run: Run): boolean {
  return run.members.every((member) => {
    const pane = app.findPane(member.pane)?.pane;
    if (!pane) return true;
    if (draft(pane)) return false;
    if (exited(pane)) return true;
    const status = paneStatus(pane);
    return status !== 'working' && status !== 'waiting';
  });
}

function drive(app: App, run: Run, change: TeamChange): void {
  const check = () => {
    if (run.change !== change || change.moving) return;
    if (app.flowPlaying(run) && quiet(app, run)) return restart(app, run);
    app.after(POLL, check);
  };
  app.after(POLL, check);
}

const names = (list: string[]): string => (list.length <= 1 ? (list[0] ?? '') : `${list.slice(0, -1).join(', ')} and ${list[list.length - 1]}`);

function who(list: string[], singular: string, plural: string, rest: string): string {
  if (!list.length) return '';
  return list.length === 1 ? ` ${list[0]} ${singular} ${rest}` : ` ${names(list)} ${plural} ${rest}`;
}

function accountNote(run: Run, cut: string[], fresh: string[]): string {
  const to = (run.change?.to ?? []).map(([agent, account]) => `${agent}: ${accountLabel(account)}`).join(', ');
  const team = run.members.filter((m) => m.role !== ORCHESTRATOR).map((m) => `${m.role} is pane ${m.pane}`);
  const own = run.members.find((m) => m.role === ORCHESTRATOR)?.pane;
  const ids = `${team.join(', ')}${own === undefined ? '' : `, and you are pane ${own}`}`;
  const its = (list: string[]) => (list.length === 1 ? 'its' : 'their');
  const notes = who(cut, 'was', 'were', `cut in the middle of ${its(cut)} turn.`) + who(fresh, 'starts', 'start', `over in a new conversation with only ${its(fresh)} role.`);
  return (
    `Your team restarted on another account (${to}), each agent in its own pane, so the pane ids are unchanged: ${ids}. The run's folder is still ${RUN_DIR}.${notes} ` +
    'Any wait you had running ended, and a send refused while the team waited for the restart was not delivered: check what each one last answered with `cornercase read --last-message`, send again what is missing, then go on with the plan. If the plan was already done, answer `ok` and do nothing else.'
  );
}

export function restartNow(app: App, run: Run): string {
  if (run.change?.moving) return "the team's conversations are already moving";
  const text = `restarting the team on ${changeLabels(run)}`;
  restart(app, run);
  return text;
}

function restart(app: App, run: Run): void {
  const change = run.change;
  if (!change || change.moving) return;
  change.moving = true;
  const seats = change.to.flatMap(([kind, to]) => teamSeats(app, run, kind).map((seat) => ({ ...seat, to })));
  const moving = seats.filter((seat) => (seat.pane.account ?? '') !== seat.to);
  const cut = moving.filter((seat) => paneStatus(seat.pane) === 'working').map((seat) => seat.role);
  const told = new Set(run.messages.map((m) => m.to));
  const fresh = moving.filter((seat) => seat.role !== ORCHESTRATOR && !told.has(seat.role) && !exited(seat.pane)).map((seat) => seat.role);
  app.dirty();
  app.after(MOVING, () => {
    if (run.change !== change) return;
    for (const seat of moving) restartSeat(app, run, seat);
    const note = accountNote(run, cut.filter((r) => r !== ORCHESTRATOR), fresh);
    const labels = changeLabels(run);
    run.change = null;
    run.round++;
    app.flowNotice(`the team restarted on ${labels}`);
    resume(app, run, { note, resend: cut.filter((r) => r !== ORCHESTRATOR) });
  });
}

function restartSeat(app: App, run: Run, seat: Seat & { to: string }): void {
  seat.pane.account = seat.to;
  if (exited(seat.pane)) return;
  const found = app.findPane(seat.pane.id);
  const role = roles(run).find((r) => r.name === seat.role);
  if (!found || !role) return;
  seat.pane.shell.finish();
  startRole(app, found.p, found.w, seat.pane, role);
}
