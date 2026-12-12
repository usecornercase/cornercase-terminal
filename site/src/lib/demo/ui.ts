import { drawBotForm, botFormBounds } from './botform';
import { botRoutinesBounds, drawBotRoutines } from './botroutines';
import { drawBots, drawCard, drawChat } from './botchat';
import { drawLobby } from './lobby';
import { drawQueueForm, queueBounds } from './queue';
import type { QueueListDialog } from './queuelist';
import { counting, factor, duration, ramp, rows as statRows } from '../stats/model';
import type { Cursor } from '../term/canvas';
import { BOLD, DIM, INVERSE, type Grid, type Rect, type Style, UNDERLINE, contains, rect } from '../term/grid';
import { DEFAULT } from '../term/palette';
import { type AgentRow, type App, PAGE_NAMES, SETTING_RESULT, crop } from './app';
import { changesLabel, drawChanges, hasChanges } from './changes';
import { drawFiles } from './files';
import { drawFlow } from './flowpanel';
import { drawRecap } from './recap';
import { type FieldGrip, drawTodo, fieldLines, fieldPosition } from './todo';
import { type KeysGroup, keyWidth, keysArea, keysFrame, keysItem, keysItems } from './keys';
import {
  type Areas,
  type Border,
  activeRow,
  AGENTS_LABEL,
  agentLayout,
  GROUP_COLOURS,
  GROUP_ICONS,
  ICON_WIDTH,
  type Rows,
  type SidebarRow,
  type TreeRow,
  type WorkspaceRow,
  arrowIn,
  DONE,
  bottom,
  buttonWidth,
  MORE_LABEL,
  RECAP_LABEL,
  WORKTREES_LABEL,
  recapButton,
  worktreesButton,
  changesButton,
  helpButton,
  moreButton,
  queueButton,
  queueLabel,
  closeButton,
  formArea,
  INPUT_PROMPT,
  inner,
  intersect,
  isEmpty,
  issuesArea,
  settingsArea,
  landed,
  landingIndent,
  menuArea,
  menuButton,
  EMPTY,
  MIN_MENU_ROW_WIDTH,
  moreAbove,
  nameWidth,
  pickerArea,
  right,
  rightAligned,
  sameRow,
  sidebarLayout,
  styleColour,
  styleDone,
  styleIcon,
  styleLabels,
  type Details,
  tabLines,
  tabOthers,
  tabsIn,
  treeActiveRow,
  treeDepth,
  treeIndent,
  treeLandingIndent,
  treeLayout,
  treeRows,
  updateNotes,
  usageArea,
  usageDone,
  usageShare,
  usageInner,
  workspaceLayout,
  workspaceRows,
  TODO_DOT,
  TODO_LABEL,
  FILES_LABEL,
  todoWithDot,
  PROJECTS_TITLE,
  type Section,
  SECTION_LEAD,
  sectionTitle,
} from './layout';
import { USAGE, STATS, type UsageWindow } from './data';
import { render as markdown } from './markdown';
import { type ConfirmView, type Group, type IssuesOverlay, type Pane, REOPEN_ICON, agentsLabel, type SettingsOverlay, type Status, type Tab, type Target, attention, highest, isModal, MAX_AGENT_DEPTH, NARROW_AGENT_DEPTH, projectAttention, projectLabel, shapeTree, tabAsleep, tabLabel, tabRunning, tabStatus, workspaceLabel } from './model';
import { type Divider, type PanePlace, dividers, grab, hasRoom, visible } from './split';
import { reopenSeg } from './flow';
import { type Line, type Seg, drawLine, pad as padTo, seg, truncateLeft, truncateRight, width, wrapAll } from './text';

export type Drag = { kind: 'border'; border: Border } | { kind: 'divider'; tab: Tab; divider: Divider; area: Rect };

export interface Region {
  r: Rect;
  click?: (x: number, y: number) => void;
  right?: (x: number, y: number) => void;
  double?: () => void;
  drag?: Drag;
  grab?: Target;
  hold?: boolean;
  wheel?: (dy: number) => boolean;
  cursor?: string;
  field?: FieldGrip;
  pane?: { pane: Pane; rect: Rect; tab: Tab; alone: boolean };
}

export interface Frame {
  regions: Region[];
  cursor: Cursor | null;
  areas: Areas | null;
}

interface Band {
  r: Rect;
  pitch: number;
  lead: Seg[];
  bg: Style;
}

const DARK: Style = { fg: 8 };
const CYAN: Style = { fg: 6 };
const PRESSED: Style = { fg: 0, bg: 6, add: BOLD };
const SPINNER = '⠋⠙⠹⠸⠼⠴⠦⠧⠇⠏';
const SPIN_EVERY = 100;
const STATUS_ICONS: Record<Exclude<Status, 'working'>, Seg> = {
  idle: seg('○', { fg: 8 }),
  done: seg('✓', { fg: 2, add: BOLD }),
  pending: seg('●', { fg: 27, add: BOLD }),
  failed: seg('!', { fg: 1, add: BOLD }),
  waiting: seg('!', { fg: 208, add: BOLD }),
};
const MOON = '◐';
const spinAt = (app: App): number | null => (app.spinning() ? app.now() : null);
const statusIcon = (status: Status, now: number | null): Seg => {
  if (status !== 'working') return STATUS_ICONS[status];
  if (now === null) return seg(MOON, { fg: 3 });
  const frame = Math.floor(now / SPIN_EVERY) % SPINNER.length;
  return seg(SPINNER[frame], { fg: 3 });
};
const SLEEP_ICON = '☾';
const agentIcon = (status: Status, now: number | null, asleep: boolean): Seg => {
  const icon = statusIcon(status, now);
  return asleep ? { ...icon, t: SLEEP_ICON } : icon;
};
const SHELL_ICON = seg('›', DARK);
const PROGRAM_ICON = seg('▸', DARK);
const tabIcon = (t: Tab, now: number | null): Seg => {
  const status = tabStatus(t);
  return status ? agentIcon(status, now, tabAsleep(t)) : tabRunning(t) ? PROGRAM_ICON : SHELL_ICON;
};
const BRAND = 27;
const UNDO = 'undo';
const GO = 'go';
const SEVERITY: Record<UsageWindow['severity'], number> = { normal: 2, warning: 208, critical: 1 };
const severityOf = (percent: number): UsageWindow['severity'] => (percent >= 90 ? 'critical' : percent >= 75 ? 'warning' : 'normal');
const USAGE_BAR = '━';
const SEARCH_PLACEHOLDER = 'search projects, workspaces, tabs';
const NAMES_PLACEHOLDER = 'projects, workspaces, tabs, settings';
const SESSIONS_PLACEHOLDER = 'what was said in agents and panes';
const SESSIONS_PITCH = 2;
const MODE_WIDTH = 3;
const NO_TAB = 'no tab open';
const AGENTS_TITLE = 'Agents';
const WORKSPACES_TITLE = 'Workspaces';
const MIN_NAME = 2;
const NO_AGENTS = 'no agents running';
const MIN_WORKSPACE_WIDTH = 4;
const MIN_ROLE_WIDTH = 4;
const MIN_PLACE_WIDTH = 2;
const ROLE_SEPARATOR = ' · ';
const MOVE_LABEL = 'move here';
const SWAP_LABEL = 'swap';
const NO_TAB_HINT = ' opens a shell here';
const TAGLINE = 'every agent in its own corner';
const WELCOME_HINT = ' opens a folder';
const NEW_BUTTON = '+ New';
const ROW_MENU_ICON = '⋯';
const RESTART = 'restart';
const SHARE = 'share';
const RESTART_TITLE = 'Restart';
const RESTART_MESSAGE = 'Restart cornercase now? Its server starts again and every client comes back.';
const RESTART_SUBMIT = 'restart now';
const LOGO: [string, string][] = [
  ['   █████████', ''],
  ['▄▄▄▀▀▀▀▀▀▀▀▀', ''],
  ['███', ''],
  ['███   ', '██'],
  ['███   ', '██'],
  ['███   ', '▀▀'],
];
const CONTEXT_SEPARATOR = ' · ';
const MIN_MODEL_WIDTH = 4;
const MB = 1 << 20;
const GB = 1 << 30;

const memorySize = (bytes: number): string => {
  const megabytes = Math.round(bytes / MB);
  return megabytes < 1024 ? `${megabytes} MB` : `${(Math.round((bytes * 10) / GB) / 10).toFixed(1)} GB`;
};

function updated(ms: number): string {
  const minutes = Math.floor(ms / 60_000);
  if (minutes < 1) return 'updated just now';
  if (minutes < 60) return `updated ${minutes}m ago`;
  return `updated ${Math.floor(minutes / 60)}h ago`;
}

const middle = (r: Rect): Rect => rect(r.x, r.y + Math.floor(Math.max(0, r.h - 1) / 2), r.w, Math.min(r.h, 1));
const marker = (shown: boolean): Seg => seg(shown ? '▌ ' : '  ', CYAN);
const rail = (selected: boolean, bg: Style): Seg => (selected ? seg('▌', { ...bg, fg: 6 }) : seg(' ', bg));
const wordmark = (): Line => [seg('c', { fg: BRAND, add: BOLD }), seg('ornercase', { add: BOLD })];
type Guide = 'top' | 'tee' | 'end' | 'bar';
const arrow = (folded: boolean): Seg => seg(folded ? '▸ ' : '▾ ', DARK);

export function fitIssueButtons(buttons: string[], width: number): string[] {
  let fitted = buttons;
  for (const optional of ['schedule', 'start a flow']) {
    const needed = fitted.reduce((sum, label) => sum + [...label].length + 3, 0);
    if (needed > width + 1) fitted = fitted.filter((label) => label !== optional);
  }
  return fitted;
}

export class Painter {
  readonly regions: Region[] = [];
  cursor: Cursor | null = null;
  readonly surface: number;
  readonly hoverSurface: number;
  readonly lineColour: number;

  constructor(
    readonly app: App,
    readonly g: Grid,
  ) {
    this.surface = app.light ? 254 : 236;
    this.hoverSurface = app.light ? 255 : 235;
    this.lineColour = app.light ? 250 : 239;
  }

  hovered(r: Rect): boolean {
    const h = this.app.hover;
    return !!h && !isEmpty(r) && contains(r, h.x, h.y);
  }

  sidebarHovered(r: Rect): boolean {
    return !this.app.overlay && !this.app.rowDrag?.moved && this.hovered(r);
  }

  private landing(r: Rect, indent: number | null): void {
    if (indent === null || isEmpty(r)) return;
    this.g.clear(rect(r.x, r.y, r.w, 1));
    this.span(r.x + indent, r.y, '─'.repeat(Math.max(0, r.w - indent - 1)), CYAN, Math.max(0, r.w - indent));
  }

  statusSeg(status: Status): Seg {
    return statusIcon(status, spinAt(this.app));
  }

  region(region: Region): void {
    if (!isEmpty(region.r)) this.regions.push(region);
  }

  span(x: number, y: number, text: string, s: Style, max = Infinity): number {
    return this.g.text(x, y, text, s, max);
  }

  line(r: Rect, line: Line, base?: Style): void {
    if (base) this.g.fill(r, base);
    drawLine(this.g, r.x, r.y, line.map((s) => ({ t: s.t, s: { ...base, ...s.s, add: (base?.add ?? 0) | (s.s?.add ?? 0) } })), r.w);
  }

  band(r: Rect, line: Line, base: Style): void {
    this.g.fill(r, base);
    this.line(middle(r), line, base);
  }

  button(r: Rect, indent: string, label: string, style: Style): void {
    if (r.h > 1 && style.bg !== undefined) this.g.fill(r, { bg: style.bg });
    const m = middle(r);
    const x = this.span(m.x, m.y, indent, {}, m.w);
    this.span(x, m.y, ` ${label} `, style, Math.max(0, right(m) - x));
  }

  rowBackground(r: Rect, active: boolean): Style {
    if (active) return { bg: this.surface };
    return !this.app.dragging && this.sidebarHovered(r) ? { bg: this.hoverSurface } : {};
  }

  buttonStyle(r: Rect, idle: Style, hoverBg: number): Style {
    return this.sidebarHovered(r) ? { fg: 0, bg: hoverBg, add: BOLD } : idle;
  }

  private pickBackground(selected: boolean, r: Rect): Style {
    if (selected) return { bg: this.surface };
    return this.hovered(r) ? { bg: this.hoverSurface } : {};
  }

  private guide(x: number, r: Rect, kind: Guide): void {
    if (x >= right(r)) return;
    const mid = middle(r).y;
    for (let y = r.y; y < bottom(r); y++) {
      let ch = '';
      if (kind === 'bar' || (y < mid && (kind === 'tee' || kind === 'end')) || (y > mid && (kind === 'top' || kind === 'tee'))) ch = '│';
      else if (y === mid && kind === 'tee') ch = '├';
      else if (y === mid && kind === 'end') ch = '└';
      if (ch && this.g.at(x, y)?.ch === ' ') this.g.put(x, y, ch, { fg: this.lineColour });
    }
  }

  rail(r: Rect): void {
    for (let y = r.y; y < bottom(r); y++) if (this.g.at(r.x, y)?.ch === ' ') this.g.put(r.x, y, '▌', { fg: 6 });
  }

  private dim(): void {
    this.g.fill(rect(0, 0, this.app.cols, this.app.rows), { add: DIM });
  }

  private centered(area: Rect, lines: Line[]): Rect[] | null {
    const w = Math.max(0, ...lines.map(width));
    if (lines.length > area.h || w > area.w) return null;
    const y = area.y + Math.floor((area.h - lines.length) / 2);
    return lines.map((line, i) => {
      const x = area.x + Math.floor(area.w / 2) - Math.floor(width(line) / 2);
      drawLine(this.g, x, y + i, line, area.w);
      return rect(x, y + i, width(line), 1);
    });
  }

  private padded(row: Rect, label: string, area: Rect): Rect {
    return intersect(rect(row.x - 1, row.y, [...label].length + 2, 1), area);
  }

  private light(button: Rect): void {
    if (this.hovered(button)) this.g.fill(button, PRESSED);
  }

  private welcome(area: Rect): void {
    const words: Line[] = [
      wordmark(),
      [seg(TAGLINE, DARK)],
      [],
      [seg(NEW_BUTTON, CYAN), seg(WELCOME_HINT, DARK)],
    ];
    const size = Math.max(...LOGO.map(([c, k]) => [...c].length + [...k].length));
    const logo: Line[] = LOGO.map(([c, k]) => [seg(c, { fg: BRAND }), seg(k), seg(' '.repeat(size - [...c].length - [...k].length))]);
    const all = [...logo, [], ...words];
    const rows = this.centered(area, all.length <= area.h ? all : words);
    const row = rows?.[rows.length - 1];
    if (!row) return;
    const button = this.padded(row, NEW_BUTTON, area);
    this.light(button);
    this.region({ r: button, click: (x, y) => this.app.openNewMenu({ x, y }), cursor: 'pointer' });
  }

  draw(): Frame {
    const app = this.app;
    if (app.detached) {
      this.outer();
      return { regions: this.regions, cursor: this.cursor, areas: null };
    }
    const areas = app.areas();
    if (app.fileFullScreen()) {
      drawFiles(this, areas);
      return this.finish(areas);
    }
    this.pane(areas);
    if (!isEmpty(areas.tabBar) && app.project()) this.tabBar(areas.tabBar);
    if (areas.compact) {
      this.bar(areas);
      if (app.nav) this.g.clear(areas.pane);
    } else {
      this.borders(areas);
      this.searchBar(areas.search);
    }
    if (areas.tree && !isEmpty(areas.sidebar)) this.tree(areas);
    else if (!isEmpty(areas.sidebar)) this.sidebar(areas);
    if (app.config.agentsSection) this.agents(areas);
    drawBots(this, areas);
    if ([areas.separator, areas.worktrees, areas.moreSeparator, areas.more].some((r) => !isEmpty(r))) this.footer(areas);
    if (!isEmpty(areas.workspaces)) this.workspaces(areas);
    if (app.project() && [areas.workspacesSeparator, areas.issues].some((r) => !isEmpty(r))) this.issuesRow(areas);
    if (app.changesShown() && !isEmpty(areas.changes)) drawChanges(this, areas);
    else if (app.todo.open && !isEmpty(areas.changes)) drawTodo(this, areas);
    else if (app.filesShown() && !isEmpty(areas.changes)) drawFiles(this, areas);
    else if (app.recap.open && !isEmpty(areas.changes)) drawRecap(this, areas);
    else if (app.flowShown() && !isEmpty(areas.changes)) {
      const view = app.flowView();
      if (view) drawFlow(this, areas, view);
    }
    return this.finish(areas);
  }

  private finish(areas: Areas): Frame {
    const app = this.app;
    this.overlay(areas);
    this.fieldMenu();
    if (app.toast) this.toast(app.toast.text, app.toast.status, app.toast.undo ? [app.toast.label ?? UNDO, app.toast.undo] : app.toast.go ? [GO, app.toast.go] : undefined, app.toast.bug);
    return { regions: this.regions, cursor: this.cursor, areas };
  }

  private outer(): void {
    const g = this.g;
    const lines: Line[] = [
      [seg('~', { fg: 6, add: BOLD }), seg(' '), seg('❯', { fg: 5 }), seg(' cornercase')],
      ...this.app.outerLines,
      [seg('~', { fg: 6, add: BOLD }), seg(' '), seg('❯', { fg: 5 }), seg(' '), seg(this.app.outerInput)],
    ];
    const rows = wrapAll(lines, g.cols);
    rows.forEach((row, y) => row.forEach((c, x) => g.put(x, y, c.ch, c.s ?? {})));
    const last = rows.length - 1;
    this.cursor = { x: rows[last].length, y: last, shape: 'block' };
    this.region({ r: rect(0, 0, g.cols, g.rows), click: () => this.app.reattach() , cursor: 'pointer' });
  }

  private pane(areas: Areas): void {
    const app = this.app;
    const tab = app.tab();
    const bot = app.bots.current();
    const lobby = app.bots.lobby();
    if (bot) drawChat(this, areas.pane, bot, areas.pitch);
    else if (lobby) {
      if (!areas.compact || !app.nav) drawLobby(this, areas.pane, lobby);
    } else if (tab) this.tab(tab, areas.pane);
    else if (app.project()) this.noTab(areas.pane);
    else if (!app.projects.length) this.welcome(areas.pane);
  }

  private noTab(area: Rect): void {
    const app = this.app;
    const ws = app.workspace();
    const closed = ws ? app.closedCount(ws.id) : 0;
    const lines: Line[] = [];
    if (closed) {
      const label = ` ${REOPEN_ICON} reopen ${closed === 1 ? 'agent' : 'agents'} `;
      lines.push([seg(`${agentsLabel(closed)} closed`, { fg: 8, add: BOLD })], [seg(label, { fg: 6, add: BOLD })]);
    } else {
      lines.push([seg(NO_TAB, { fg: 8, add: BOLD })]);
    }
    if (!ws?.removing) lines.push([seg('+ Tab', CYAN), seg(NO_TAB_HINT, DARK)]);
    const rows = this.centered(area, lines);
    if (!rows) return;
    if (closed && ws) {
      this.light(rows[1]);
      this.region({ r: rows[1], click: () => app.reopenAgents(ws.id), cursor: 'pointer' });
    }
    if (ws?.removing) return;
    const button = this.padded(rows[rows.length - 1], '+ Tab', area);
    this.light(button);
    this.region({ r: button, click: () => app.addTab(app.active, app.project()?.active ?? 0), cursor: 'pointer' });
  }

  private tabBar(bar: Rect): void {
    const app = this.app;
    const p = app.active;
    const project = app.projects[p];
    const w = project.active;
    const tabs = project.workspaces[w]?.tabs ?? [];
    const strip = app.tabStrip(bar);
    const drag = app.rowDragView();
    const dragged = drag?.list === 'bar' && drag.row.kind === 'tab' ? drag.row.t : null;
    this.region({ r: bar, wheel: (dy) => app.scrollTabBar(bar, dy) });
    tabs.forEach((tab, t) => {
      const r = strip.item(t);
      if (isEmpty(r)) return;
      const active = tab === app.tab();
      const bg = this.rowBackground(r, active || dragged === t);
      const icon = tabIcon(tab, spinAt(app));
      const line: Line = [seg(' ', bg), { ...icon, s: { ...bg, ...icon.s } }, seg(' ', bg)];
      const count = tabOthers(tab.panes.length - 1);
      const room = Math.max(0, r.w - width(line) - 5 - (count ? 1 + count.length : 0));
      line.push(seg(truncateRight(tabLabel(tab), room), active ? { ...bg, fg: DEFAULT, add: BOLD } : { ...bg, fg: 7 }));
      if (count) line.push(seg(' ', bg), seg(count, { ...bg, fg: 8 }));
      this.band(r, line, bg);
      const grab: Target = { kind: 'tab', project: project.id, workspace: project.workspaces[w].id, tab: tab.id };
      const menu = (x: number, y: number) => app.openMenu({ x, y }, grab);
      this.region({ r, click: () => app.selectTab(p, w, t), right: menu, grab, cursor: 'pointer' });
      if (this.sidebarHovered(r)) {
        const style = (b: Rect, lit: number): Style => (this.hovered(b) ? { ...bg, fg: lit, add: BOLD } : { ...bg, fg: 8 });
        const m = strip.menu(t);
        this.band(m, [seg(ROW_MENU_ICON.padStart(m.w))], style(m, 6));
        this.region({ r: m, click: menu, right: menu, cursor: 'pointer' });
        const close = strip.close(t);
        this.band(close, [seg(centered('×', close.w))], style(close, 1));
        this.region({ r: close, click: () => app.closeTab(p, w, t), right: menu, cursor: 'pointer' });
      }
    });
    const [before, after] = strip.hidden();
    const arrows: [Rect, string, boolean, number][] = [[strip.left(), '‹', before, -1], [strip.right(), '›', after, 1]];
    for (const [r, label, more, dy] of arrows) {
      if (isEmpty(r)) continue;
      this.band(r, [seg(` ${label} `)], more ? this.buttonStyle(r, CYAN, 6) : DARK);
      if (more) this.region({ r, click: () => app.scrollTabBar(bar, dy), cursor: 'pointer' });
    }
    const landing = drag?.list === 'bar' && drag.landing ? strip.landing(drag.landing.at) : null;
    if (landing && !isEmpty(landing)) this.g.put(landing.x, landing.y, '│', { fg: 6, add: BOLD });
    const add = strip.newButton();
    this.band(add, [seg(' + ')], this.buttonStyle(add, CYAN, 6));
    this.region({ r: add, click: () => app.addTab(p, w), cursor: 'pointer' });
    const tab = app.tab();
    if (tab) this.details(bar, 1, app.barDetails(), 1);
  }

  private tab(tab: Tab, area: Rect): void {
    const app = this.app;
    const list = visible(tab.layout, area, tab.active);
    const split = list.length > 1;
    const alone = !hasRoom(tab.layout, area);
    for (const [id, r] of list) {
      const pane = tab.panes.find((p) => p.id === id);
      if (!pane) continue;
      const active = id === tab.active;
      const cursor = pane.shell.draw(this.g, r, app.focused && active && !app.overlay && !pane.asleep);
      if (active && !app.overlay && !pane.asleep && cursor) this.cursor = cursor;
      if ((split && !active && app.config.dim) || pane.asleep) this.g.fill(r, { add: DIM });
      const link = active ? app.hoveredLink(pane, r, this.g) : null;
      if (link) for (let x = link.start; x < link.end; x++) this.g.style(x, link.y, { fg: 6, add: UNDERLINE });
      const sel = app.selection;
      if (sel && sel.pane === id) {
        for (const [x, y] of app.selectedCells(r)) this.g.style(x, y, { add: INVERSE });
      }
      this.region({ r, pane: { pane, rect: r, tab, alone }, cursor: pane.shell.mouse ? 'default' : 'text' });
      if (pane.asleep) this.asleepBand(pane, r);
      if (link) this.region({ r: rect(link.start, link.y, link.end - link.start, 1), cursor: 'pointer' });
    }
    const landing = app.paneLanding();
    if (landing) this.paneLanding(landing.area, landing.place);
    this.dividers(tab, area);
  }

  private asleepBand(pane: Pane, r: Rect): void {
    const text = ` ${pane.agent ?? 'the agent'} is asleep `;
    const button = ' wake ';
    const width = text.length + button.length + 1;
    if (r.h === 0 || r.w < width) return;
    const x = r.x + Math.floor((r.w - width) / 2);
    const y = r.y + Math.floor(r.h / 2);
    this.g.fill(rect(r.x, y, r.w, 1), { bg: this.surface });
    this.span(x, y, text, { bg: this.surface, add: BOLD });
    const b = rect(x + text.length + 1, y, button.length, 1);
    this.span(b.x, b.y, button, this.pill(b, false));
    this.region({ r: b, click: () => this.app.wakeAgents([pane.id]), cursor: 'pointer' });
  }

  private paneLanding(r: Rect, place: PanePlace): void {
    this.g.fill(r, { bg: this.surface });
    const label = ` ${place === 'swap' ? SWAP_LABEL : MOVE_LABEL} `;
    if (label.length > r.w || r.h === 0) return;
    this.span(r.x + Math.floor((r.w - label.length) / 2), r.y + Math.floor(r.h / 2), label, { fg: 0, bg: 6, add: BOLD });
  }

  private dividers(tab: Tab, area: Rect): void {
    const UP = 1;
    const DOWN = 2;
    const LEFT = 4;
    const RIGHT = 8;
    const list = dividers(tab.layout, area);
    const cells = new Map<string, { x: number; y: number; links: number; lit: boolean }>();
    const key = (x: number, y: number) => `${x},${y}`;
    const dragging = this.app.dragging?.kind === 'divider' ? this.app.dragging.divider : null;
    for (const d of list) {
      const lit = (dragging && dragging.path.join() === d.path.join() && dragging.dir === d.dir) || (!dragging && this.sidebarHovered(grab(d)));
      const links = d.dir === 'right' ? UP | DOWN : LEFT | RIGHT;
      for (let y = d.line.y; y < bottom(d.line); y++) {
        for (let x = d.line.x; x < right(d.line); x++) {
          const c = cells.get(key(x, y)) ?? { x, y, links: 0, lit: false };
          c.links |= links;
          c.lit ||= !!lit;
          cells.set(key(x, y), c);
        }
      }
    }
    for (const d of list.filter((d) => d.dir === 'down')) {
      const pad = d.line.x - 1;
      const bar = pad - 1;
      if (pad < 0 || bar < 0) continue;
      const joins = !cells.has(key(pad, d.line.y)) && ((cells.get(key(bar, d.line.y))?.links ?? 0) & UP) !== 0;
      if (joins) {
        cells.set(key(pad, d.line.y), { x: pad, y: d.line.y, links: LEFT | RIGHT, lit: false });
        const b = cells.get(key(bar, d.line.y));
        if (b) b.links |= RIGHT;
      }
    }
    for (const d of list) {
      const ends: [number, number, number][] =
        d.dir === 'right'
          ? [
              [d.line.x, d.line.y - 1, DOWN],
              [d.line.x, bottom(d.line), UP],
            ]
          : [
              [d.line.x - 1, d.line.y, RIGHT],
              [right(d.line), d.line.y, LEFT],
            ];
      for (const [x, y, link] of ends) {
        const c = cells.get(key(x, y));
        if (c) c.links |= link;
      }
    }
    const symbol = (l: number) => {
      if (l === (UP | DOWN | LEFT | RIGHT)) return '┼';
      if (l === (UP | DOWN | RIGHT)) return '├';
      if (l === (UP | DOWN | LEFT)) return '┤';
      if (l === (LEFT | RIGHT | DOWN)) return '┬';
      if (l === (LEFT | RIGHT | UP)) return '┴';
      if (l & (UP | DOWN)) return '│';
      return '─';
    };
    for (const c of cells.values()) this.g.put(c.x, c.y, symbol(c.links), { fg: c.lit ? 6 : this.lineColour, bg: -1, sub: DIM | INVERSE });
    for (const d of list) {
      this.region({ r: grab(d), drag: { kind: 'divider', tab, divider: d, area: d.area }, cursor: d.dir === 'right' ? 'col-resize' : 'row-resize' });
    }
  }

  private borders(areas: Areas): void {
    const app = this.app;
    const lit = (border: Border, r: Rect) => (app.dragging?.kind === 'border' && app.dragging.border === border) || this.sidebarHovered(r);
    for (const [border, r] of [
      ['projects', areas.projectsBorder],
      ['workspaces', areas.workspacesBorder],
    ] as const) {
      for (let y = r.y; y < bottom(r); y++) this.g.put(r.x, y, '│', { fg: lit(border, r) ? 6 : this.lineColour });
      this.region({ r, drag: { kind: 'border', border }, double: () => app.resetBorder(border), cursor: 'col-resize' });
    }
    this.divider(areas.stackLine, areas.stackBorder, 'stack');
  }

  private divider(line: Rect, border: Rect, which: 'stack' | 'agents'): void {
    if (isEmpty(line)) return;
    const app = this.app;
    const moves = !isEmpty(border);
    const lit = moves && ((app.dragging?.kind === 'border' && app.dragging.border === which) || this.sidebarHovered(line));
    this.line(line, [seg(` ${'─'.repeat(Math.max(0, line.w - 2))}`, { fg: lit ? 6 : this.lineColour })]);
    if (moves) this.region({ r: line, drag: { kind: 'border', border: which }, double: () => app.resetBorder(which), cursor: 'row-resize' });
  }


  private searchBar(r: Rect): void {
    const app = this.app;
    const search = app.overlay?.kind === 'search' ? app.overlay : null;
    this.g.fill(r, { bg: this.surface });
    if (search) {
      const button = rect(right(r) - Math.min(MODE_WIDTH, r.w), r.y, Math.min(MODE_WIDTH, r.w), 1);
      const max = Math.max(0, r.w - button.w - 4);
      const query = truncateLeft(search.query, max);
      const x = this.span(r.x, r.y, ' ⌕ ', { fg: 6, bg: this.surface });
      if (search.query) this.span(x, r.y, query, { add: BOLD, bg: this.surface });
      else this.span(x, r.y, truncateRight(search.mode === 'sessions' ? SESSIONS_PLACEHOLDER : NAMES_PLACEHOLDER, max), { fg: 8, bg: this.surface });
      if (x + [...query].length < right(r)) this.cursor = { x: x + [...query].length, y: r.y, shape: 'block' };
      this.span(button.x, button.y, centered('❯', button.w), search.mode === 'sessions' ? PRESSED : { fg: 8, bg: this.surface });
      this.region({ r: button, click: () => app.toggleSearchMode(), cursor: 'pointer' });
      return;
    }
    const icon = this.sidebarHovered(r) ? CYAN : DARK;
    const x = this.span(r.x, r.y, ' ⌕ ', { ...icon, bg: this.surface });
    this.span(x, r.y, truncateRight(SEARCH_PLACEHOLDER, Math.max(0, r.w - 4)), { fg: 8, bg: this.surface }, right(r) - x);
    this.region({ r, click: () => app.openSearch(), cursor: 'text' });
  }

  private bar(areas: Areas): void {
    const app = this.app;
    const r = areas.bar;
    this.g.fill(r, { bg: this.surface });
    if (app.overlay?.kind === 'search') {
      this.searchBar(middle(r));
      return;
    }
    const showChanges = hasChanges(app.workspace());
    const showFiles = !!app.project();
    const menu = rect(r.x, r.y, r.w - areas.searchButton.w - areas.todoButton.w - (showFiles ? areas.filesButton.w : 0) - (showChanges ? areas.changesButton.w : 0), r.h);
    const todo = areas.todoButton;
    this.band(todo, todoIcon(app.config.todoDot && app.todo.pending() > 0, todo.w), app.todo.open || this.sidebarHovered(todo) ? PRESSED : { fg: 8, bg: this.surface });
    this.region({ r: todo, click: () => app.toggleTodo(), cursor: 'pointer' });
    if (showFiles) {
      const f = areas.filesButton;
      this.band(f, [seg(centered('▤', f.w))], app.filesShown() || this.sidebarHovered(f) ? PRESSED : { fg: 8, bg: this.surface });
      this.region({ r: f, click: () => app.toggleFiles(), cursor: 'pointer' });
    }
    if (showChanges) {
      const c = areas.changesButton;
      this.band(c, [seg(centered('±', c.w))], app.changesOpen || this.sidebarHovered(c) ? PRESSED : { fg: 8, bg: this.surface });
      this.region({ r: c, click: () => app.toggleChanges(), cursor: 'pointer' });
    }
    const icon = rect(menu.x, menu.y, Math.min(7, menu.w), menu.h);
    const lit = !!app.nav || this.sidebarHovered(menu);
    const menuStyle = lit ? PRESSED : { fg: 6, bg: this.surface };
    this.band(icon, menuLabel(app.attentionElsewhere(), spinAt(app), icon.w, lit), menuStyle);
    const crumbs = rect(right(icon) + 2, middle(menu).y, Math.max(0, menu.w - icon.w - 2), 1);
    this.line(crumbs, this.breadcrumb(crumbs.w), { bg: this.surface });
    this.region({ r: menu, click: () => app.toggleNav(), cursor: 'pointer' });
    const s = areas.searchButton;
    const sStyle = this.sidebarHovered(s) ? PRESSED : { fg: 8, bg: this.surface };
    this.band(s, [seg(centered('⌕', s.w))], sStyle);
    this.region({ r: s, click: () => app.openSearch(), cursor: 'pointer' });
  }

  private breadcrumb(room: number): Line {
    const app = this.app;
    const bot = app.bots.current();
    if (bot) return [seg('Bots', { fg: DEFAULT, add: BOLD }), seg(` › ${truncateRight(bot.name, Math.max(0, room - 7))}`, { fg: 7 })];
    if (app.bots.lobby()) return [seg('Bots', { fg: DEFAULT, add: BOLD })];
    const p = app.project();
    if (!p) return wordmark();
    const w = p.workspaces[p.active];
    const t = w?.tabs[w.active];
    const crumbs = [projectLabel(p), w ? workspaceLabel(w) : null, t ? tabLabel(t) : null].filter(Boolean) as string[];
    const text = truncateRight(crumbs.join(' › '), room);
    const head = Math.min([...projectLabel(p)].length, [...text].length);
    return [seg([...text].slice(0, head).join(''), { fg: DEFAULT, add: BOLD }), seg([...text].slice(head).join(''), { fg: 7 })];
  }

  title(r: Rect, text: string): void {
    this.line(middle(r), [seg(` ${text}`, { fg: 8, add: BOLD })]);
  }

  private sectionHeader(areas: Areas, section: Section, text: string): void {
    const target = sectionTitle(areas, section);
    if (isEmpty(target)) return;
    const folded = areas.folded[section];
    const app = this.app;
    this.band(target, this.titleLine(target.w, text, folded, folded ? app.sectionTags(section) : null), this.rowBackground(target, false));
    this.region({ r: target, hold: true, click: () => app.toggleSection(section), cursor: 'pointer' });
  }

  private titleLine(cells: number, text: string, folded: boolean, tags: { count: number; attention: Status | null } | null): Line {
    const bold: Style = { fg: 8, add: BOLD };
    const cut = (max: number) => (max < MIN_NAME ? '' : truncateRight(text, max));
    const lead = [seg(' '), arrow(folded)];
    const free = Math.max(0, cells - SECTION_LEAD);
    if (!tags) return [...lead, seg(cut(free), bold)];
    const room = Math.max(0, free - 1);
    const marks = fitTags(tags.attention ? [statusIcon(tags.attention, spinAt(this.app))] : [], room + 2);
    const left = room - marks.reserved;
    const wanted = ` (${tags.count})`;
    const kept = Math.min(Math.max([...text].length, MIN_NAME), WORKSPACES_TITLE.length);
    const count = this.app.config.counts && wanted.length + kept <= left ? wanted : '';
    const bare = !marks.segs.length && !count;
    const name = cut(bare ? free : left - count.length);
    const line = [...lead, seg(name, bold), seg(count, DARK)];
    pushTags(line, marks, [...name].length + count.length, room);
    return line;
  }

  more<R>(list: Rect, rows: Rows, specs: R[], named: (r: R) => boolean): void {
    const [above, under] = rows.hidden();
    const count = (from: number, to: number) => specs.slice(from, to).filter(named).length;
    for (const [n, arrow, r] of [
      [above && count(0, above), '↑', moreAbove(list)],
      [under && count(specs.length - under, specs.length), '↓', rows.moreBelow()],
    ] as const) {
      if (!n || isEmpty(r)) continue;
      this.g.clear(rect(r.x, r.y, r.w, 1));
      this.span(r.x, r.y, `  ${arrow} ${n} more`, DARK, r.w);
    }
  }

  private rowButtons(row: Rect, pitch: number, bg: Style, close: () => void, menu: (x: number, y: number) => void): void {
    const hover = this.sidebarHovered(row);
    if (!hover && pitch === 1) return;
    const style = (r: Rect, lit: number): Style => (hover && this.hovered(r) ? { ...bg, fg: lit, add: BOLD } : { ...bg, fg: 8 });
    const m = menuButton(row, pitch);
    this.band(m, [seg(ROW_MENU_ICON.padStart(m.w))], style(m, 6));
    this.region({ r: m, click: menu, right: menu, cursor: 'pointer' });
    const r = closeButton(row, pitch);
    this.band(r, [seg(centered('×', r.w))], style(r, 1));
    this.region({ r, click: close, right: menu, cursor: 'pointer' });
  }

  private details(row: Rect, pitch: number, d: Details, indent: number, agent: string | null = null, buttons?: Rect): void {
    const r = intersect(rect(row.x, middle(row).y + 1, row.w, 1), row);
    const close = buttons ?? closeButton(row, pitch);
    const free = r.w - (bottom(close) > r.y ? close.w : 0) - 1;
    const lead: Seg[] = agent === null ? [] : [seg(agent, DARK)];
    const fixed: Seg[] = [];
    if (d.percent !== null) {
      const severity = severityOf(d.percent);
      fixed.push(seg(`${d.percent}%`, severity === 'normal' ? DARK : { fg: SEVERITY[severity] }));
    }
    if (d.subagents > 0) fixed.push(seg(`${d.subagents} subagent${d.subagents === 1 ? '' : 's'}`, DARK));
    if (d.memory !== null) fixed.push(seg(memorySize(d.memory), DARK));
    const fixedWidth = width([...lead, ...fixed]) + (lead.length + fixed.length) * CONTEXT_SEPARATOR.length;
    const shift = Math.max(0, Math.min(indent, free - Math.max(0, fixedWidth - CONTEXT_SEPARATOR.length)));
    const modelRoom = Math.max(0, free - shift - fixedWidth);
    const shown = (!fixed.length && !lead.length) || modelRoom >= MIN_MODEL_WIDTH;
    const model = d.model !== null && shown ? [seg(truncateRight(d.model, modelRoom), DARK)] : [];
    const parts = [...lead, ...model, ...fixed].flatMap((part) => [seg(CONTEXT_SEPARATOR, DARK), part]).slice(1);
    this.line(r, [seg(' '.repeat(shift)), ...parts]);
  }

  private groupHeader(group: Group, max: number): Line[number] {
    return seg(`${group.icon} ${truncateRight(group.name, max)}`, { fg: group.colour, add: BOLD });
  }

  private room(b: Band): number {
    return b.r.w - width(b.lead) - closeButton(b.r, b.pitch).w - menuButton(b.r, b.pitch).w - 1;
  }

  private groupRow(b: Band, g: number): void {
    const app = this.app;
    const group = app.groups[g];
    const count = group.collapsed && app.config.counts ? ` (${app.groupSize(group.id)})` : '';
    const badge = group.collapsed ? attention(app.projects.filter((p) => p.group === group.id).map(projectAttention)) : null;
    const room = this.room(b) - 2;
    const used = 2 + count.length;
    const marks = fitTags(badge ? [statusIcon(badge, spinAt(app))] : [], room - used);
    const max = room - used - marks.reserved;
    const line = [...b.lead, arrow(group.collapsed), this.groupHeader(group, max), seg(count, DARK)];
    pushTags(line, marks, used + [...truncateRight(group.name, max)].length, room);
    this.band(b.r, line, b.bg);
    const grab: Target = { kind: 'group', group: group.id };
    const menu = (x: number, y: number) => app.openGroupMenu({ x, y }, g);
    this.region({ r: b.r, click: () => app.toggleGroup(g), right: menu, grab, cursor: 'pointer' });
    this.rowButtons(b.r, b.pitch, b.bg, () => app.askDeleteGroup(group.id), menu);
  }

  private projectRow(b: Band, p: number, summary: boolean, click: (x: number, y: number) => void): void {
    const app = this.app;
    const project = app.projects[p];
    const count = summary && app.config.counts ? ` (${project.workspaces.length})` : '';
    const room = this.room(b);
    const badge = summary ? projectAttention(project) : null;
    const marks = fitTags(badge ? [statusIcon(badge, spinAt(app))] : [], room - count.length);
    const name = truncateRight(projectLabel(project), room - count.length - marks.reserved);
    const line = [...b.lead, seg(name, p === app.active ? { fg: DEFAULT, add: BOLD } : { fg: 7 }), seg(count, DARK)];
    pushTags(line, marks, [...name].length + count.length, room);
    this.band(b.r, line, b.bg);
    const grab: Target = { kind: 'project', project: project.id };
    const menu = (x: number, y: number) => app.openMenu({ x, y }, grab);
    this.region({ r: b.r, click, right: menu, grab, cursor: 'pointer' });
    this.rowButtons(b.r, b.pitch, b.bg, () => app.askCloseProject(project.id), menu);
  }

  private workspaceRow(b: Band, p: number, w: number, badge: 'off' | 'attention' | 'highest', click: (x: number, y: number) => void): void {
    const app = this.app;
    const project = app.projects[p];
    const ws = project.workspaces[w];
    const active = p === app.active && w === project.active;
    const style: Style = ws.removing ? { fg: 8, add: BOLD } : active ? { fg: DEFAULT, add: BOLD } : { fg: 7, add: BOLD };
    const room = this.room(b);
    const statuses = ws.tabs.map(tabStatus);
    const status = badge === 'highest' ? highest(statuses) : badge === 'attention' ? attention(statuses) : null;
    const behind = app.config.fetchMinutes && ws.behind ? [seg(`↓${ws.behind}`, { fg: 3 })] : [];
    const closed = app.reopenableCount(ws.id);
    const reopen = closed > 0 ? [reopenSeg(false)] : [];
    const tags = ws.removing ? [seg('removing…', DARK)] : [...(status ? [statusIcon(status, spinAt(app))] : []), ...reopen, ...behind];
    const changed = ws.removing ? null : app.againstBase(project, ws);
    const marks = fitRowTags(tags, changed, workspaceLabel(ws), room);
    const name = truncateRight(workspaceLabel(ws), room - marks.reserved);
    const line = [...b.lead, seg(name, style)];
    const at = status ? 2 : 0;
    const tag = !ws.removing && reopen.length && marks.segs.length > at ? rect(b.r.x + width(b.lead) + room - marks.width + at, b.r.y, 1, Math.min(b.pitch, b.r.h)) : null;
    if (tag && this.sidebarHovered(tag)) marks.segs[at] = reopenSeg(true);
    pushTags(line, marks, [...name].length, room);
    this.band(b.r, line, b.bg);
    if (ws.removing) return;
    const grab: Target = { kind: 'workspace', project: project.id, workspace: ws.id };
    const menu = (x: number, y: number) => app.openMenu({ x, y }, grab);
    this.region({ r: b.r, click, right: menu, grab, cursor: 'pointer' });
    if (tag) this.region({ r: tag, click: () => app.reopenAgents(ws.id), cursor: 'pointer' });
    this.rowButtons(b.r, b.pitch, b.bg, () => (b.pitch > 1 ? app.askCloseWorkspace(p, w) : app.closeWorkspace(p, w)), menu);
  }

  private tabRow(b: Band, p: number, w: number, t: number, active: boolean): void {
    const app = this.app;
    const project = app.projects[p];
    const ws = project.workspaces[w];
    const tab = ws.tabs[t];
    const room = this.room(b) - ICON_WIDTH;
    const others = tab.panes.length - 1;
    const marks = fitTags(others > 0 ? [seg(`+${others}`, DARK)] : [], room);
    const fit = room - marks.reserved;
    const name = marks.segs.length ? [...truncateRight(tabLabel(tab), fit)].slice(0, Math.max(0, fit)).join('') : truncateRight(tabLabel(tab), room);
    const line = [...b.lead];
    line.push(tabIcon(tab, spinAt(app)), seg(' '));
    line.push(seg(name, active ? { fg: DEFAULT } : { fg: 7 }));
    pushTags(line, marks, [...name].length, room);
    this.band(b.r, line, b.bg);
    const details = app.tabDetails(tab);
    if (tabLines(details) > 1) this.details(b.r, b.pitch, details, width(b.lead) + ICON_WIDTH);
    const grab: Target = { kind: 'tab', project: project.id, workspace: ws.id, tab: tab.id };
    const menu = (x: number, y: number) => app.openMenu({ x, y }, grab);
    this.region({ r: b.r, click: () => app.selectTab(p, w, t), right: menu, grab, cursor: 'pointer' });
    this.rowButtons(b.r, b.pitch, b.bg, () => (b.pitch > 1 ? app.askCloseTab(p, w, t) : app.closeTab(p, w, t)), menu);
  }

  private newTab(r: Rect, indent: string, p: number, w: number): void {
    if (this.app.projects[p]?.workspaces[w]?.removing) return;
    this.button(r, indent, '+ Tab', this.buttonStyle(r, DARK, 6));
    this.region({ r, click: () => this.app.addTab(p, w), cursor: 'pointer' });
  }

  private newWorkspace(r: Rect, indent: string, p: number): void {
    this.button(r, indent, NEW_BUTTON, this.buttonStyle(r, CYAN, 6));
    this.region({ r, click: (x, y) => this.app.openNewWorkspaceMenu({ x, y }, p), cursor: 'pointer' });
  }

  private newProject(b: Rect): void {
    this.g.clear(b);
    this.button(b, ' ', NEW_BUTTON, this.buttonStyle(b, CYAN, 6));
    this.region({ r: b, click: (x, y) => this.app.openNewMenu({ x, y }), cursor: 'pointer' });
  }

  private sidebar(areas: Areas): void {
    const app = this.app;
    this.sectionHeader(areas, 'projects', PROJECTS_TITLE);
    if (areas.folded.projects) return;
    const all = app.sidebarRows();
    const base = sidebarLayout(areas.list, areas.pitch, all, app.projectsScroll);
    const drag = app.rowDragView();
    const landing = drag?.list === 'sidebar' ? drag.landing : null;
    const indent = landing && landingIndent(landing.spot);
    const dragged = (row: SidebarRow) => drag?.list === 'sidebar' && sameRow(drag.row, row);
    const [sidebar, line] = landed(all, base, landing, { kind: 'landing' } as SidebarRow);
    const rows = sidebarLayout(areas.list, areas.pitch, sidebar, base.first());
    const marked = activeRow(sidebar, app.active, app.groupIndex(app.project()?.group));
    const pitch = areas.pitch;
    this.region({ r: areas.list, wheel: (dy) => app.scrollProjects(base, dy) });
    sidebar.forEach((spec, i) => {
      const r = rows.item(i);
      if (isEmpty(r) || spec.kind === 'gap') return;
      if (spec.kind === 'landing') return this.landing(r, indent);
      if (spec.kind === 'group') {
        this.groupRow({ r, pitch, lead: [marker(i === marked)], bg: this.rowBackground(r, dragged(spec)) }, spec.g);
        if (i === marked) this.rail(r);
        return;
      }
      const active = spec.p === app.active;
      const lead = [marker(active), seg(app.projects[spec.p].group !== undefined ? '  ' : '')];
      this.projectRow({ r, pitch, lead, bg: this.rowBackground(r, active || dragged(spec)) }, spec.p, true, () => app.selectProject(spec.p));
      if (active) this.rail(r);
    });
    this.more(areas.list, rows, sidebar, (s) => s.kind === 'group' || s.kind === 'project');
    this.newProject(rows.buttonRect());
    this.landing(line, indent);
  }

  private tree(areas: Areas): void {
    const app = this.app;
    this.sectionHeader(areas, 'projects', PROJECTS_TITLE);
    if (areas.folded.projects) return;
    const shape = app.treeShape();
    const base = treeLayout(areas.list, shape, treeRows(shape), app.projectsScroll);
    const drag = app.rowDragView();
    const landing = drag?.list === 'tree' ? drag.landing : null;
    const indent = landing && drag?.list === 'tree' ? treeLandingIndent(shape, drag.row, landing.spot) : null;
    const dragged = (row: TreeRow) => drag?.list === 'tree' && sameRow(drag.row, row);
    const [all, line] = landed(treeRows(shape), base, landing, { kind: 'landing' } as TreeRow);
    const rows = treeLayout(areas.list, shape, all, base.first());
    const p = app.project();
    const w = p?.workspaces[p.active];
    const marked = p ? treeActiveRow(all, shape, app.active, p.active, w?.tabs.length ? w.active : null) : -1;
    const folded = (row: TreeRow) => (row.kind === 'project' ? shape.projects[row.p].collapsed : row.kind === 'ws' && !!shape.projects[row.p].workspaces[row.w]?.collapsed);
    const pitch = 1;
    this.region({ r: areas.list, wheel: (dy) => app.scrollProjects(base, dy) });
    all.forEach((row, i) => {
      const r = rows.item(i);
      if (isEmpty(r) || row.kind === 'gap') return;
      if (row.kind === 'landing') {
        this.landing(r, indent);
        const tab = treeAmongTabs(all, i);
        if (tab) this.guide(r.x + treeIndent(shape, tab) - 2, r, 'bar');
        return;
      }
      const mark = i === marked;
      const bg = this.rowBackground(r, mark || dragged(row));
      const spaces = seg(' '.repeat(2 * treeDepth(shape, row)));
      const lead = [marker(mark), spaces, row.kind === 'ws' && shape.tabBar ? seg('  ') : arrow(folded(row))];
      const fold = arrowIn(r, shape, row);
      const button = ' '.repeat(treeIndent(shape, row) - 1);
      const guide = r.x + treeIndent(shape, row) - 2;
      if (row.kind === 'group') this.groupRow({ r, pitch, lead: [marker(mark)], bg }, row.g);
      else if (row.kind === 'project') {
        this.projectRow({ r, pitch, lead, bg }, row.p, folded(row), (x, y) => (contains(fold, x, y) ? app.toggleFold(row.p) : app.selectProject(row.p)));
      } else if (row.kind === 'ws') {
        this.workspaceRow({ r, pitch, lead, bg }, row.p, row.w, shape.tabBar ? 'attention' : folded(row) ? 'highest' : 'off', (x, y) => (contains(fold, x, y) ? app.toggleFold(row.p, row.w) : app.selectWorkspace(row.p, row.w)));
      } else if (row.kind === 'tab') {
        this.tabRow({ r, pitch, lead: [marker(mark), spaces], bg }, row.p, row.w, row.t, mark);
        this.guide(guide, r, 'tee');
      } else if (row.kind === 'newTab') {
        this.newTab(r, button, row.p, row.w);
        this.guide(guide, r, 'end');
      } else this.newWorkspace(r, button, row.p);
      if (mark) this.rail(r);
    });
    this.more(areas.list, rows, all, (r) => r.kind === 'group' || r.kind === 'project' || r.kind === 'ws' || r.kind === 'tab');
    this.newProject(rows.buttonRect());
    this.landing(line, indent);
  }

  private agents(areas: Areas): void {
    const app = this.app;
    if (isEmpty(areas.agents)) {
      const b = areas.agentsButton;
      if (isEmpty(b)) return;
      this.button(b, '', AGENTS_LABEL, this.buttonStyle(b, CYAN, 6));
      this.region({ r: b, click: () => app.navTo('agents'), cursor: 'pointer' });
      return;
    }
    this.divider(areas.agentsLine, areas.agentsBorder, 'agents');
    if (areas.compact) this.backButton(areas);
    this.sectionHeader(areas, 'agents', AGENTS_TITLE);
    if (areas.folded.agents) return;
    const list = areas.agentsList;
    const entries = shapeTree(app.agentShown(), list.w < MIN_MENU_ROW_WIDTH ? NARROW_AGENT_DEPTH : MAX_AGENT_DEPTH);
    const rows = agentLayout(list, areas.pitch, entries.length, app.agentsScroll);
    if (!entries.length) {
      const first = middle(rect(list.x, list.y, list.w, Math.min(areas.pitch, list.h)));
      this.span(first.x, first.y, `  ${NO_AGENTS}`, DARK, first.w);
    }
    this.region({ r: list, wheel: (dy) => app.scrollAgents(rows, dy) });
    entries.forEach((entry, i) => {
      const r = rows.item(i);
      if (isEmpty(r)) return;
      this.agentRow(r, areas.pitch, entry);
      const right = (x: number, y: number) => app.openAgentMenu({ x, y }, entry.pane);
      const lead = rect(r.x, r.y, 2 * entry.depth + 2, r.h);
      const click = (x: number, y: number) =>
        entry.fold !== null && contains(lead, x, y) ? app.toggleAgentFold(entry.pane) : app.jumpToPane(entry.pane);
      this.region({ r, click, right, hold: true, cursor: 'pointer' });
      const close = r.w < MIN_MENU_ROW_WIDTH ? EMPTY : closeButton(r, areas.pitch);
      if (this.sidebarHovered(r) || close.h > 1) this.region({ r: close, click: () => app.askCloseAgent(entry.pane), right, cursor: 'pointer' });
    });
    this.more(list, rows, entries, () => true);
  }

  private agentRow(r: Rect, pitch: number, entry: AgentRow): void {
    const bg = this.rowBackground(r, entry.active);
    const depth = entry.depth;
    const line: Line = [marker(entry.active), seg(' '.repeat(2 * depth)), agentIcon(entry.status, spinAt(this.app), entry.asleep), seg(' ')];
    const indent = width(line);
    const close = r.w < MIN_MENU_ROW_WIDTH ? EMPTY : closeButton(r, pitch);
    const room = Math.max(0, r.w - indent - close.w - 1);
    const tags = agentTags(entry, spinAt(this.app), room);
    const place = agentPlace(entry, room - tags.reserved, { fg: entry.active ? DEFAULT : 7 });
    line.push(...place);
    pushTags(line, tags, width(place), room);
    this.band(r, line, bg);
    if (entry.fold !== null) this.span(r.x + 2 * depth + 1, middle(r).y, entry.fold ? '▸' : '▾', DARK, 1);
    this.agentClose(r, close, bg);
    this.details(r, pitch, entry.details, indent, entry.agent, close);
    if (depth > 0) {
      for (const level of entry.bars) this.guide(r.x + 2 * level, r, 'bar');
      this.guide(r.x + 2 * depth, r, entry.last ? 'end' : 'tee');
    }
    if (entry.active) this.rail(r);
  }

  private agentClose(row: Rect, close: Rect, bg: Style): void {
    const hover = this.sidebarHovered(row);
    if (isEmpty(close) || (!hover && close.h === 1)) return;
    const lit = hover && this.hovered(close);
    const style: Style = lit ? { ...bg, fg: 1, add: BOLD } : { ...bg, fg: 8 };
    this.band(close, [seg(centered('×', close.w))], style);
  }

  private backButton(areas: Areas): void {
    const style = this.buttonStyle(areas.back, CYAN, 6);
    this.button(areas.back, '', '‹ Projects', style);
    this.region({ r: areas.back, click: () => this.app.pressBack(), cursor: 'pointer' });
  }

  back(areas: Areas, name: string): void {
    this.backButton(areas);
    const restX = right(areas.back);
    const m = middle(areas.back);
    this.span(restX, m.y, ` ${truncateRight(name, Math.max(0, right(areas.bar) - restX - 1))}`, { fg: 8, add: BOLD });
  }

  private footer(areas: Areas): void {
    const app = this.app;
    for (const r of [areas.separator, areas.moreSeparator]) {
      if (!isEmpty(r)) this.line(r, [seg(` ${'─'.repeat(Math.max(0, r.w - 2))}${areas.compact ? ' ' : ''}`, { fg: this.lineColour })]);
    }
    const help = helpButton(areas.more);
    if (!isEmpty(help)) {
      this.button(help, '', 'Help', this.buttonStyle(help, DARK, 6));
      this.region({ r: help, click: (x, y) => app.openHelp({ x, y }), cursor: 'pointer' });
    }
    const waiting = app.queueWaiting();
    const queue = queueButton(areas.more, waiting);
    if (!isEmpty(queue)) {
      this.button(queue, '', queueLabel(waiting), this.buttonStyle(queue, { fg: 3 }, 6));
      this.region({ r: queue, click: () => app.openQueue(), cursor: 'pointer' });
    }
    const whole = moreButton(areas.more);
    const more = isEmpty(queue) ? whole : { ...whole, w: queue.x - whole.x };
    this.button(more, ' ', MORE_LABEL, this.buttonStyle(more, DARK, 6));
    this.region({ r: more, click: (x, y) => app.openMore({ x, y }), cursor: 'pointer' });
    if (!isEmpty(areas.worktrees)) {
      const worktrees = worktreesButton(areas.worktrees);
      this.button(worktrees, ' ', WORKTREES_LABEL, this.buttonStyle(worktrees, DARK, 6));
      this.region({ r: worktrees, click: () => app.openWorktrees(), cursor: 'pointer' });
      const recap = recapButton(areas.worktrees);
      if (!isEmpty(recap)) {
        this.button(recap, '', RECAP_LABEL, this.buttonStyle(recap, app.recap.open ? { fg: 6 } : DARK, 6));
        this.region({ r: recap, click: () => app.toggleRecap(), cursor: 'pointer' });
      }
    }
  }

  private workspaces(areas: Areas): void {
    const app = this.app;
    if (app.bots.current() && !areas.compact) return drawCard(this, areas);
    if (app.bots.page && !areas.compact) return;
    const p = app.project();
    if (!isEmpty(areas.back)) this.backButton(areas);
    this.sectionHeader(areas, 'workspaces', !isEmpty(areas.back) && p ? projectLabel(p) : WORKSPACES_TITLE);
    if (!p || areas.folded.workspaces) return;
    const list = areas.workspacesList;
    const tabs = app.tabLines();
    const listed = app.tabsListed();
    const folds = app.workspacesFolded();
    const all = workspaceRows(tabs, listed, folds);
    const base = workspaceLayout(list, areas.pitch, all, tabs, app.workspacesScroll);
    const drag = app.rowDragView();
    const landing = drag?.list === 'workspaces' ? drag.landing : null;
    const indent = landing && landingIndent(landing.spot);
    const dragged = (row: WorkspaceRow) => drag?.list === 'workspaces' && sameRow(drag.row, row);
    const [rowsSpec, line] = landed(all, base, landing, { kind: 'landing' } as WorkspaceRow);
    const rows = workspaceLayout(list, areas.pitch, rowsSpec, tabs, base.first());
    const pitch = areas.pitch;
    this.region({ r: list, wheel: (dy) => app.scrollWorkspaces(base, dy) });
    rowsSpec.forEach((spec, i) => {
      const r = rows.item(i);
      if (isEmpty(r) || spec.kind === 'gap') return;
      const guide = r.x + 2;
      if (spec.kind === 'landing') {
        this.landing(r, indent);
        if (amongTabs(rowsSpec, i)) this.guide(guide, r, 'bar');
        return;
      }
      if (spec.kind === 'ws') {
        const folded = listed && !!folds[spec.w];
        const marked = folded && spec.w === p.active;
        const lead = [marker(marked), listed ? arrow(folded) : seg('  ')];
        const fold = rect(r.x, r.y, 4, r.h);
        const click = (x: number, y: number) => (listed && contains(fold, x, y) ? app.toggleFold(app.active, spec.w) : app.selectWorkspace(app.active, spec.w));
        this.workspaceRow({ r, pitch, lead, bg: this.rowBackground(r, marked || dragged(spec)) }, app.active, spec.w, folded ? 'highest' : 'attention', click);
        if (!folded) this.guide(guide, r, 'top');
        if (marked) this.rail(r);
      } else if (spec.kind === 'tab') {
        const active = spec.w === p.active && spec.t === p.workspaces[spec.w].active;
        this.tabRow({ r, pitch, lead: [marker(active), seg('  ')], bg: this.rowBackground(r, active || dragged(spec)) }, app.active, spec.w, spec.t, active);
        this.guide(guide, r, 'tee');
        if (active) this.rail(r);
      } else {
        this.newTab(r, '   ', app.active, spec.w);
        this.guide(guide, r, 'end');
      }
    });
    this.more(list, rows, rowsSpec, (r) => r.kind === 'ws' || r.kind === 'tab');
    this.newWorkspace(rows.buttonRect(), ' ', app.active);
    this.landing(line, indent);
  }

  private issuesRow(areas: Areas): void {
    const app = this.app;
    this.line(areas.workspacesSeparator, [seg(` ${'─'.repeat(Math.max(0, areas.workspacesSeparator.w - 2))}`, { fg: this.lineColour })]);
    const label = !areas.compact && hasChanges(app.workspace()) ? changesLabel(app.activeChangesDiff()) : null;
    const changes = label === null ? null : changesButton(areas.issues, label);
    const issues = changes ? { ...areas.issues, w: changes.x - areas.issues.x } : areas.issues;
    this.button(issues, ' ', 'Issues', this.buttonStyle(issues, DARK, 6));
    this.region({ r: issues, click: () => app.openIssues(), cursor: 'pointer' });
    if (label !== null && changes) {
      const idle: Style = app.changesOpen ? { fg: 6, add: BOLD } : DARK;
      this.button(changes, '', label, this.buttonStyle(changes, idle, 6));
      this.region({ r: changes, click: () => app.toggleChanges(), cursor: 'pointer' });
    }
    if (!areas.compact) {
      const r = todoWithDot(areas, app.config.todoDot && app.todo.pending() > 0);
      const style = this.buttonStyle(r, app.todo.open ? { fg: 6, add: BOLD } : DARK, 6);
      if (r === areas.todoButton) this.button(r, '', TODO_LABEL, style);
      else this.line(r, [seg(` ${TODO_LABEL} `, style), seg(TODO_DOT, { ...style, fg: 8 }), seg(' ', style)]);
      this.region({ r, click: () => app.toggleTodo(), cursor: 'pointer' });
      const f = areas.filesButton;
      this.button(f, '', FILES_LABEL, this.buttonStyle(f, app.filesShown() ? { fg: 6, add: BOLD } : DARK, 6));
      this.region({ r: f, click: () => app.toggleFiles(), cursor: 'pointer' });
    }
  }

  private box(r: Rect, title: string): void {
    this.g.clear(r);
    this.g.box(r, { fg: 8 }, title || undefined, { add: BOLD, fg: -1 });
  }

  private backdrop(close: boolean): void {
    const app = this.app;
    this.region({ r: rect(0, 0, app.cols, app.rows), click: close ? () => app.closeOverlay() : () => {}, right: close ? () => app.closeOverlay() : () => {} });
  }

  private dialogBackdrop(r: Rect): void {
    const app = this.app;
    this.region({ r: rect(0, 0, app.cols, app.rows), click: () => app.dismissDialog(), right: () => {} });
    this.region({ r, click: () => {}, right: () => {} });
  }

  private overlay(areas: Areas): void {
    const o = this.app.overlay;
    if (!o) return;
    if (isModal(o)) this.dim();
    if (o.kind === 'menu') return this.menu();
    if (o.kind === 'keys') return this.keys(areas, o.group);
    if (o.kind === 'newWorkspace' || o.kind === 'rename' || o.kind === 'newGroup') return this.form();
    if (o.kind === 'groupStyle') return this.groupStyle(o.group);
    if (o.kind === 'restart') return this.restart(o.scroll);
    if (o.kind === 'flowMessage') return this.flowMessage(o.scroll);
    const confirm = this.app.confirmView();
    if (confirm) return this.confirm(confirm);
    if (o.kind === 'picker') return this.picker();
    if (o.kind === 'settings') return this.settings(o);
    if (o.kind === 'usage') return this.usage();
    if (o.kind === 'queue') { this.dialogBackdrop(queueBounds(this.app.cols, this.app.rows, o)); return drawQueueForm(this, o); }
    if (o.kind === 'bot') { this.dialogBackdrop(botFormBounds(this.app.cols, this.app.rows, o)); return drawBotForm(this, o); }
    if (o.kind === 'botroutines') { this.dialogBackdrop(botRoutinesBounds(this.app.cols, this.app.rows)); return drawBotRoutines(this, o); }
    if (o.kind === 'issues') return this.issues(o);
    if (o.kind === 'queuelist') return this.queueList(o);
    if (o.kind === 'search') return this.results(areas);
  }

  private fieldMenu(): void {
    const app = this.app;
    const menu = app.fieldMenu;
    if (!menu) return;
    const r = menuArea(app.cols, app.rows, menu.at, menu.items.map((item) => item.label));
    this.box(r, '');
    menu.items.forEach((item, i) => {
      const row = intersect(rect(r.x + 1, r.y + 1 + i, r.w - 2, 1), r);
      const lit = !item.off && this.hovered(row);
      const bg: Style = lit ? { bg: this.surface } : {};
      this.line(row, [rail(lit, bg), seg(`${item.label} `, item.off ? DARK : lit ? { add: BOLD } : {})], bg);
    });
  }

  private menu(): void {
    const app = this.app;
    const o = app.overlay;
    if (o?.kind !== 'menu') return;
    const items = o.actions.map((a) => app.menuLabel(a));
    const r = menuArea(app.cols, app.rows, o.at, items);
    this.backdrop(true);
    this.box(r, '');
    items.forEach((item, i) => {
      const row = intersect(rect(r.x + 1, r.y + 1 + i, r.w - 2, 1), r);
      const off = app.menuDisabled(o.actions[i]);
      const lit = !off && this.hovered(row);
      const bg: Style = lit ? { bg: this.surface } : {};
      const text: Style = lit ? { add: BOLD } : off ? { ...DARK, add: DIM } : {};
      this.line(row, [rail(lit, bg), seg(`${item} `, text)], bg);
      if (!off) this.region({ r: row, click: () => app.chooseMenu(i), cursor: 'pointer' });
    });
  }

  private keys(areas: Areas, group: KeysGroup | null): void {
    const app = this.app;
    const items = keysItems(group);
    const hint = app.keysHint();
    const menu = keysArea(keysFrame(areas.pane, rect(0, 0, app.cols, app.rows), items), items, hint);
    this.backdrop(true);
    this.box(menu, group ? `Keys › ${group[0].toUpperCase()}${group.slice(1)}` : 'Keys');
    const kw = keyWidth(items);
    items.forEach((item, i) => {
      const r = keysItem(menu, items, i);
      if (isEmpty(r)) return;
      const lit = !!item.step && this.hovered(r);
      const bg: Style = lit ? { bg: this.surface } : {};
      const bold: Style = lit ? { ...bg, add: BOLD } : bg;
      const label: Style = item.step && 'open' in item.step ? { ...bold, fg: BRAND } : bold;
      this.line(r, [rail(lit, bg), seg(`${padTo(item.key, kw)}  `, { ...bg, fg: 6, add: BOLD }), seg(item.label, label)], bg);
      if (item.step) this.region({ r, click: () => app.keysClick(group, i), cursor: 'pointer' });
    });
    if (menu.h >= 4) this.span(menu.x + 2, menu.y + menu.h - 2, truncateRight(hint, Math.max(0, menu.w - 4)), DARK);
  }

  dialogButtons(row: Rect, submit: string, onSubmit: () => void, onCancel: () => void, label = 'cancel', dangerous = false): void {
    const cancel = intersect(rect(right(row) - buttonWidth(label), row.y, buttonWidth(label), 1), row);
    const ok = intersect(rect(cancel.x - buttonWidth(submit) - 1, row.y, buttonWidth(submit), 1), row);
    this.submitButton(ok, submit, onSubmit, dangerous);
    this.span(cancel.x, cancel.y, ` ${label} `, this.pill(cancel, false));
    this.region({ r: cancel, click: onCancel, cursor: 'pointer' });
  }

  private pill(r: Rect, primary: boolean, dangerous = false): Style {
    if (primary && dangerous) return this.hovered(r) ? { fg: 0, bg: 1, add: BOLD } : { fg: 1, bg: this.surface, add: BOLD };
    if (primary) return this.hovered(r) ? PRESSED : { fg: 6, bg: this.surface, add: BOLD };
    return this.hovered(r) ? { fg: 0, bg: 7 } : { fg: 7, bg: this.surface };
  }

  private submitButton(r: Rect, label: string, onClick: () => void, dangerous = false): void {
    this.span(r.x, r.y, ` ${label} `, this.pill(r, true, dangerous), r.w);
    this.region({ r, click: onClick, cursor: 'pointer' });
  }

  private input(row: Rect, label: string, value: string, focused = true): void {
    const lbl = label ? `${label} ` : '';
    const max = Math.max(0, row.w - INPUT_PROMPT.length - [...lbl].length - 1);
    const v = truncateLeft(value, max);
    let x = this.span(row.x, row.y, INPUT_PROMPT, CYAN);
    x = this.span(x, row.y, lbl, DARK);
    x = this.span(x, row.y, v, { add: BOLD });
    if (focused && x < right(row)) this.cursor = { x, y: row.y, shape: 'block' };
  }

  private nameInput(row: Rect, value: string, cursor: number | undefined): void {
    const chars = [...value];
    const field = { chars, cursor: Math.min(cursor ?? chars.length, chars.length) };
    const w = nameWidth(this.app.cols, this.app.rows);
    const [line, col] = fieldPosition(field, w);
    const [from, to] = fieldLines(field, w)[line];
    const x = this.span(row.x, row.y, INPUT_PROMPT, CYAN);
    this.span(x, row.y, chars.slice(from, to).join(''), { add: BOLD }, w);
    this.cursor = { x: x + Math.min(col, w - 1), y: row.y, shape: 'block' };
  }

  private form(): void {
    const app = this.app;
    const o = app.overlay;
    if (!o || (o.kind !== 'newWorkspace' && o.kind !== 'rename' && o.kind !== 'newGroup')) return;
    const r = formArea(app.cols, app.rows);
    this.dialogBackdrop(r);
    const title = o.kind === 'rename' ? app.renameTitle(o.target) : o.kind === 'newGroup' ? 'New group' : 'New workspace';
    this.box(r, title);
    const c = rect(r.x + 2, r.y + 1, r.w - 4, r.h - 2);
    this.span(c.x, c.y, 'name', DARK);
    this.nameInput(rect(c.x, c.y + 1, c.w, 1), o.input, o.cursor);
    if (o.kind === 'newWorkspace') {
      this.span(c.x, c.y + 2, truncateLeft(app.newWorkspaceHint(o), c.w), DARK);
      if (o.worktree !== null) {
        const t = rect(c.x, c.y + 3, c.w, 1);
        this.span(t.x, t.y, `${o.worktree ? '[x]' : '[ ]'} with its own worktree`, this.hovered(t) ? CYAN : {});
        this.region({ r: t, click: () => app.toggleWorktree(), cursor: 'pointer' });
      }
      if (o.creating) {
        this.span(c.x, c.y + 4, 'creating…', DARK);
        this.cursor = null;
      } else if (o.error) this.span(c.x, c.y + 4, truncateRight(o.error, c.w), { fg: 1 });
    } else if (o.kind === 'newGroup') this.span(c.x, c.y + 2, truncateLeft('right-click a project or its ⋯ to move it into the group', c.w), DARK);
    else this.span(c.x, c.y + 2, truncateLeft(app.renameHint(o.target), c.w), DARK);
    this.dialogButtons(rect(c.x, bottom(c) - 1, c.w, 1), o.kind === 'rename' ? 'rename' : 'create', () => app.submitForm(), () => app.closeOverlay());
  }

  private groupStyle(id: number): void {
    const app = this.app;
    const group = app.group(id);
    if (!group) return;
    const { cols, rows } = app;
    this.dialogBackdrop(formArea(cols, rows));
    this.box(formArea(cols, rows), group.name);
    const [iconLabel, colourLabel, last] = styleLabels(cols, rows);
    this.span(iconLabel.x, iconLabel.y, 'icon', DARK, iconLabel.w);
    this.span(colourLabel.x, colourLabel.y, 'colour', DARK, colourLabel.w);
    GROUP_ICONS.forEach((icon, i) => {
      const cell = styleIcon(cols, rows, i);
      if (isEmpty(cell)) return;
      const style: Style = icon === group.icon ? PRESSED : this.hovered(cell) ? CYAN : { fg: group.colour };
      this.span(cell.x, cell.y, ` ${icon} `, style, cell.w);
      this.region({ r: cell, click: () => app.setGroupStyle(icon), cursor: 'pointer' });
    });
    GROUP_COLOURS.forEach((colour, i) => {
      const cell = styleColour(cols, rows, i);
      if (isEmpty(cell)) return;
      const chosen = colour === group.colour;
      const [open, close, edge]: [string, string, Style] = chosen ? ['[', ']', { fg: DEFAULT, add: BOLD }] : this.hovered(cell) ? ['[', ']', DARK] : [' ', ' ', DARK];
      drawLine(this.g, cell.x, cell.y, [seg(open, edge), seg('██', { fg: colour }), seg(close, edge)], cell.w);
      this.region({ r: cell, click: () => app.setGroupStyle(undefined, colour), cursor: 'pointer' });
    });
    const done = styleDone(cols, rows);
    const max = Math.max(0, last.w - done.w - 5);
    this.line(last, [seg('▾ ', DARK), this.groupHeader(group, max)]);
    this.submitButton(done, DONE, () => app.closeOverlay());
  }

  private usage(): void {
    const app = this.app;
    const { loading, at } = app.usage;
    const r0 = usageArea(app.cols, app.rows, 0);
    const width = usageInner(r0).w;
    const status = loading ? 'loading…' : at === null ? '' : updated(app.now() - at);
    const lines: Line[] = [];
    for (const section of USAGE) {
      const title = at === null ? section.agent : `${section.agent} · ${section.plan} plan`;
      const room = width - [...title].length - [...status].length;
      lines.push([seg(title, { add: BOLD }), seg(' '.repeat(Math.max(0, room))), seg(status, DARK)], []);
      for (const w of at === null ? [] : section.windows) {
        const colour: Style = { fg: SEVERITY[w.severity] };
        const percent = `${w.percent}%`;
        const resets = ` · ${w.resets}`;
        const filled = Math.ceil((width * Math.min(w.percent, 100)) / 100);
        const room = width - [...w.label].length - percent.length - [...resets].length;
        lines.push([seg(w.label), seg(' '.repeat(Math.max(0, room))), seg(percent, { ...colour, add: BOLD }), seg(resets, DARK)]);
        lines.push([seg(USAGE_BAR.repeat(filled), colour), seg(USAGE_BAR.repeat(width - filled), { fg: this.lineColour })]);
        lines.push([]);
      }
    }
    const r = usageArea(app.cols, app.rows, Math.max(lines.length, this.statsLines(width).length));
    this.dialogBackdrop(r);
    this.box(r, 'Usage');
    const c = usageInner(r);
    this.tabs(rect(c.x, c.y, c.w, 1), ['Limits', 'Stats'], app.usage.page, (i) => app.usagePage(i));
    const body = app.usage.page === 1 ? this.statsLines(c.w) : lines;
    body.slice(0, Math.max(0, c.h - 3)).forEach((line, i) => this.line(rect(c.x, c.y + 2 + i, c.w, 1), line));
    if (app.usage.page === 1) { const share = usageShare(r); this.span(share.x, share.y, ' share ', this.pill(share, false)); this.region({ r: share, click: () => app.shareStats(), cursor: 'pointer' }); }
    this.submitButton(usageDone(r), DONE, () => app.closeOverlay());
  }

  private statsLines(width: number): Line[] {
    const n = STATS.windows['24h'];
    const headline = `${factor(n)} in the last 24 h · ${duration(n[2])} of work in ${duration(n[3])}`;
    const lines: Line[] = wrapAll([[seg(headline)]], width).map((row) => row.map((c) => seg(c.ch)));
    lines.push([]);
    const col = Math.max(0, Math.floor((width - 20) / 3));
    lines.push([seg(' '.repeat(18) + ['24 h', '7 days', 'total'].map((s) => s.padStart(col)).join(' '), DARK)]);
    const columns = (['24h', '7d', 'all'] as const).map((window) => statRows(STATS.windows[window]));
    columns[0].forEach(([label], i) => {
      lines.push([seg(label.padEnd(18) + columns.map((c) => c[i][1].padStart(col)).join(' '))]);
    });
    lines.push([]);
    const weeks = Math.min(26, Math.floor(width / 2));
    for (let row = 0; row < 7; row++) {
      const line: Line = [seg(' '.repeat(Math.max(0, width - weeks * 2)))];
      for (let week = weeks - 1; week >= 0; week--) { const level = STATS.levels[week * 7 + 6 - row] ?? 0; line.push(seg('■ ', { fg: level === 0 ? this.lineColour : ramp[level] })); }
      lines.push(line);
    }
    const left = `${weeks} weeks · ${counting(STATS.days)}`;
    const legend: Line = [seg('less · ', DARK), ...[1,2,3,4].map((level) => seg('■ ', { fg: ramp[level] })), seg('more', DARK)];
    if (left.length + 19 > width) lines.push([seg(left, DARK)], legend);
    else lines.push([seg(left + ' '.repeat(width - left.length - 19), DARK), ...legend]);
    lines.push([]);
    return lines;
  }

  private confirm({ title, message, submit, extra, note, dangerous }: ConfirmView): void {
    const app = this.app;
    const r = formArea(app.cols, app.rows);
    this.dialogBackdrop(r);
    this.box(r, title);
    const c = rect(r.x + 2, r.y + 1, r.w - 4, r.h - 2);
    const rows = wrapAll([[seg(message)]], c.w);
    rows.slice(0, 4).forEach((row, i) => row.forEach((cell, x) => this.g.put(c.x + x, c.y + i, cell.ch, {})));
    if (note) this.span(c.x, c.y + 4, note, DARK);
    const row = rect(c.x, bottom(c) - 1, c.w, 1);
    this.dialogButtons(row, submit, () => app.submitConfirm(), () => app.closeOverlay(), 'cancel', dangerous);
    if (extra) {
      const end = Math.max(row.x, right(row) - buttonWidth('cancel') - 1 - buttonWidth(submit) - 1);
      const x = Math.max(row.x, end - buttonWidth(extra));
      const r = rect(x, row.y, end - x, 1);
      this.span(r.x, r.y, ` ${extra} `, this.pill(r, false), r.w);
      this.region({ r, click: () => app.submitExtra(), cursor: 'pointer' });
    }
  }

  private restart(scroll: number): void {
    const app = this.app;
    const r = pickerArea(app.cols, app.rows);
    this.dialogBackdrop(r);
    this.box(r, RESTART_TITLE);
    const c = rect(r.x + 2, r.y + 1, Math.max(0, r.w - 4), Math.max(0, r.h - 2));
    markdown(RESTART_MESSAGE, c.w)
      .slice(0, 3)
      .forEach((line, i) => drawLine(this.g, c.x, c.y + i, line, c.w));
    const notes = updateNotes(app.cols, app.rows);
    const lines = app.restartNotes(notes.w);
    const first = Math.min(scroll, Math.max(0, lines.length - notes.h));
    lines.slice(first, first + notes.h).forEach((line, i) => drawLine(this.g, notes.x, notes.y + i, line, notes.w));
    this.region({ r: notes, wheel: (dy) => app.scrollRestart(dy) });
    this.dialogButtons(rect(c.x, bottom(c) - 1, c.w, 1), RESTART_SUBMIT, () => app.restartNow(), () => app.closeOverlay());
  }

  private flowMessage(scroll: number): void {
    const app = this.app;
    const o = app.overlay;
    const message = o?.kind === 'flowMessage' ? app.flowMessage(o) : null;
    if (!message) return;
    const r = pickerArea(app.cols, app.rows);
    this.dialogBackdrop(r);
    this.box(r, 'Message');
    const c = rect(r.x + 2, r.y + 1, Math.max(0, r.w - 4), Math.max(0, r.h - 2));
    this.span(c.x, c.y, truncateRight(`${message.from} → ${message.to} · sent`, c.w), {});
    const notes = updateNotes(app.cols, app.rows);
    const lines = app.flowMessageLines(notes.w);
    const first = Math.min(scroll, Math.max(0, lines.length - notes.h));
    lines.slice(first, first + notes.h).forEach((line, i) => drawLine(this.g, notes.x, notes.y + i, line, notes.w));
    this.region({ r: notes, wheel: (dy) => app.scrollFlowMessage(dy) });
    this.dialogButtons(rect(c.x, bottom(c) - 1, c.w, 1), 'copy', () => app.copyFlowMessage(), () => app.closeOverlay(), 'done');
  }

  private picker(): void {
    const app = this.app;
    const o = app.overlay;
    if (!o || o.kind !== 'picker') return;
    const r = pickerArea(app.cols, app.rows);
    this.dialogBackdrop(r);
    this.box(r, o.group === undefined ? 'Open project' : 'Add project');
    const c = rect(r.x + 2, r.y + 1, r.w - 4, r.h - 2);
    const path = app.pickerPath(o);
    const max = Math.max(0, c.w - INPUT_PROMPT.length - 1);
    const filter = truncateLeft(o.filter, max);
    const shown = truncateLeft(path, Math.max(0, max - [...filter].length));
    let x = this.span(c.x, c.y, INPUT_PROMPT, CYAN);
    x = this.span(x, c.y, shown, {});
    x = this.span(x, c.y, filter, { add: BOLD });
    this.cursor = { x, y: c.y, shape: 'block' };
    const list = rect(c.x, c.y + 2, c.w, Math.max(0, c.h - 4));
    const items = app.pickerItems(o);
    if (!items.length) this.span(list.x, list.y, o.filter ? ' no matches' : ' no folders here', DARK);
    const first = Math.min(o.scroll, Math.max(0, items.length - list.h));
    items.slice(first, first + list.h).forEach((item, k) => {
      const i = first + k;
      const row = rect(list.x, list.y + k, list.w, 1);
      const selected = o.selected === i;
      const bg = this.pickBackground(selected, row);
      const branch = item.branch ?? '';
      const name = truncateLeft(item.name, row.w - branch.length - 3);
      this.g.fill(row, bg);
      this.line(rect(row.x, row.y, 1, 1), [rail(selected, bg)]);
      this.span(row.x + 1, row.y, name, { ...bg, ...(selected ? { add: BOLD } : {}) });
      this.span(right(row) - branch.length - 1, row.y, branch, { ...bg, fg: 8 });
      this.region({ r: row, click: () => app.pickerClick(i), cursor: 'pointer' });
    });
    this.region({ r: list, wheel: (dy) => app.pickerScroll(dy) });
    this.span(c.x, bottom(c) - 2, truncateLeft(app.pickerHint(o), c.w), DARK);
    this.dialogButtons(rect(c.x, bottom(c) - 1, c.w, 1), 'open', () => app.pickerOpen(), () => app.closeOverlay());
  }

  private tabs(row: Rect, names: string[], active: number, onClick: (i: number) => void, dimmed: boolean[] = []): void {
    tabsIn(row, names).forEach((r, i) => {
      const lit: Style = i === active ? { fg: 6, bg: this.surface, add: BOLD } : this.hovered(r) ? CYAN : { fg: 7 };
      const style: Style = dimmed[i] ? { ...lit, fg: 8, add: DIM } : lit;
      this.span(r.x, r.y, r.w < buttonWidth(names[i]) ? names[i] : ` ${names[i]} `, style, r.w);
      this.region({ r, click: () => onClick(i), cursor: 'pointer' });
    });
  }

  private settings(o: SettingsOverlay): void {
    const app = this.app;
    const r = settingsArea(app.cols, app.rows);
    this.dialogBackdrop(r);
    this.box(r, 'Settings');
    const c = inner(r);
    const tabsRow = rect(c.x, c.y, c.w, 1);
    const body = rect(c.x, c.y + 2, c.w, Math.max(0, c.h - 5));
    const editRow = rect(c.x, bottom(body), c.w, 1);
    const noteRow = rect(c.x, bottom(body) + 1, c.w, 1);
    const buttonsRow = rect(c.x, bottom(body) + 2, c.w, 1);
    const query = o.query ?? '';
    const hits = app.settingsHits(query);
    const names = query ? PAGE_NAMES.map((name, page) => `${name} ${hits.filter((hit) => hit.page === page).length}`) : PAGE_NAMES;
    const empty = PAGE_NAMES.map((_, page) => !!query && !hits.some((hit) => hit.page === page));
    this.tabs(tabsRow, names, o.page, (i) => app.settingsPage(i), empty);
    const findRow = rect(c.x, c.y + 1, c.w, 1);
    const x = this.span(findRow.x, findRow.y, ' ⌕ ', { fg: 6 });
    this.span(x, findRow.y, query || 'search settings', query ? { add: BOLD } : { fg: 8 }, right(findRow) - x);
    if (o.pick) {
      this.input(rect(body.x, body.y, body.w, 1), o.pick.title, o.pick.filter);
      const list = rect(body.x, body.y + 2, body.w, Math.max(0, body.h - 2));
      const items = app.pickChoices(o);
      if (!items.length) this.span(list.x, list.y, ' nothing matches', DARK);
      items.slice(0, list.h).forEach((item, i) => {
        const row = rect(list.x, list.y + i, list.w, 1);
        const selected = Math.min(o.pick!.selected, items.length - 1) === i;
        const base = this.pickBackground(selected, row);
        this.g.fill(row, base);
        this.line(rect(row.x, row.y, 1, 1), [rail(selected, base)]);
        const value: Style = { ...base, ...(item.dangerous ? { fg: 1 } : {}), add: BOLD };
        const x = this.span(row.x + 1, row.y, `${item.value.padEnd(32)} `, value);
        this.span(x, row.y, item.note, { ...base, fg: 8 }, right(row) - x);
        this.region({ r: row, click: () => app.choosePick(i), cursor: 'pointer' });
      });
    } else if (query) {
      if (!hits.length) this.span(body.x, body.y, ' nothing matches', DARK);
      this.region({ r: body, wheel: (dy) => app.settingsHitsWheel(dy) });
      const chosen = Math.min(o.found ?? 0, hits.length - 1);
      const scroll = Math.max(0, chosen + 1 - body.h);
      hits.slice(scroll, scroll + body.h).forEach((hit, n) => {
        const i = scroll + n;
        const rr = rect(body.x, body.y + n, body.w, 1);
        const selected = chosen === i;
        const bg: Style = selected ? { bg: this.surface } : {};
        this.g.fill(rr, bg);
        let at = this.span(rr.x, rr.y, selected ? '▌ ' : '  ', { ...bg, fg: 6 });
        at = this.span(at, rr.y, truncateRight(hit.title, 42).padEnd(44), { ...bg, ...(selected ? { add: BOLD } : {}) });
        if (hit.value) at = this.span(at, rr.y, `${truncateRight(hit.value, 20)}  `, bg);
        this.span(at, rr.y, hit.note, { ...bg, fg: 8 }, right(rr) - at);
        this.region({ r: rr, click: () => app.chooseHit(i), cursor: 'pointer' });
      });
    } else {
      const rows = app.settingsRows(o.page);
      const lines: ({ kind: 'blank' } | { kind: 'header'; text: string } | { kind: 'row'; i: number })[] = [];
      rows.forEach((row, i) => {
        if (row.section && (i === 0 || rows[i - 1].section !== row.section)) {
          if (i > 0) lines.push({ kind: 'blank' });
          lines.push({ kind: 'header', text: row.section });
        }
        lines.push({ kind: 'row', i });
      });
      const at = Math.max(0, lines.findIndex((line) => line.kind === 'row' && line.i === o.cursor));
      const first = at < body.h ? 0 : Math.min(at + 1 - body.h, at - 1);
      lines.slice(first, first + body.h).forEach((line, n) => {
        const y = body.y + n;
        if (line.kind === 'header') this.span(body.x, y, line.text, { fg: 8, add: BOLD });
        if (line.kind !== 'row') return;
        const row = rows[line.i];
        const selected = line.i === o.cursor;
        const rr = rect(body.x, y, body.w, 1);
        const bg: Style = selected ? { bg: this.surface } : {};
        this.g.fill(rr, bg);
        let x = this.span(rr.x, y, selected ? '▌ ' : '  ', { ...bg, fg: 6 });
        x = this.span(x, y, truncateRight(row.label, 24).padEnd(26), { ...bg, ...(selected ? { add: BOLD } : {}) });
        const value = truncateRight(row.value, Math.floor((rr.w - 30) / 2) + 10);
        x = this.span(x, y, value, { ...bg, ...(row.dangerous ? { fg: 1 } : {}) });
        if (value && row.note) x = this.span(x, y, '  ', bg);
        this.span(x, y, row.note, { ...bg, fg: 8 }, right(rr) - x);
        this.region({ r: rr, click: () => app.settingsClick(line.i), cursor: 'pointer' });
      });
    }
    if (o.edit) this.input(editRow, `${o.edit.label}:`, o.edit.token ? '•'.repeat(o.edit.input.length) : o.edit.input);
    const note = o.busy ?? o.edit?.error ?? o.notice ?? app.settingsHint(o);
    this.span(noteRow.x, noteRow.y, truncateRight(note, noteRow.w), o.edit?.error && !o.busy ? { fg: 1 } : DARK);
    if (o.busy) this.cursor = null;
    const [share, restart, done] = rightAligned(buttonsRow, [SHARE, RESTART, DONE], buttonWidth, 1);
    this.span(share.x, share.y, ` ${SHARE} `, this.pill(share, false), share.w);
    this.region({ r: share, click: () => app.shareSettings(), cursor: 'pointer' });
    this.span(restart.x, restart.y, ` ${RESTART} `, this.pill(restart, false), restart.w);
    this.region({ r: restart, click: () => app.openRestart(), cursor: 'pointer' });
    this.submitButton(done, DONE, () => app.closeOverlay());
  }

  private issues(o: IssuesOverlay): void {
    const app = this.app;
    const r = issuesArea(app.cols, app.rows);
    this.dialogBackdrop(r);
    this.box(r, `Issues · ${app.issuesProjectName(o)}`);
    const c = inner(r);
    const tabsRow = rect(c.x, c.y, c.w, 1);
    const inputRow = rect(c.x, c.y + 2, c.w, 1);
    const list = rect(c.x, c.y + 4, c.w, Math.max(0, c.h - 6));
    const noteRow = rect(c.x, bottom(c) - 2, c.w, 1);
    const buttonsRow = rect(c.x, bottom(c) - 1, c.w, 1);
    const view = app.issuesView(o);
    if (view.naming) {
      const naming = view.naming;
      this.span(tabsRow.x, tabsRow.y, truncateRight(naming.heading, tabsRow.w), { add: BOLD });
      [inputRow, rect(list.x, list.y, list.w, 1)].forEach((row, i) => {
        const [label, value] = naming.fields[i];
        this.input(row, label, value, i === naming.focus);
        this.region({ r: row, click: () => app.issuesNamingField(i as 0 | 1), cursor: 'text' });
      });
      const help = wrapAll(naming.help.map((h) => [seg(h)]), list.w - 2);
      help.slice(0, Math.max(0, list.h - 2)).forEach((row, i) => row.forEach((cell, x) => this.g.put(list.x + 1 + x, list.y + 2 + i, cell.ch, DARK)));
    } else if (view.detail) {
      const area = rect(c.x, c.y, c.w, noteRow.y - c.y);
      const lines = view.detail;
      lines.slice(o.detailScroll, o.detailScroll + area.h).forEach((line, i) => drawLine(this.g, area.x, area.y + i, line, area.w));
      this.region({ r: area, wheel: (dy) => app.issuesScrollDetail(dy, lines.length - area.h) });
    } else {
      this.tabs(tabsRow, view.tabs, o.tab, (i) => app.issuesTab(i));
      const toggles = view.toggles;
      rightAligned(tabsRow, toggles.map((t) => t.label), (l) => buttonWidth(l) + 4, 2).forEach((tr, i) => {
        const t = toggles[i];
        this.span(tr.x, tr.y, ` ${t.on ? '[x]' : '[ ]'} ${t.label} `, this.hovered(tr) ? CYAN : {}, tr.w);
        this.region({ r: tr, click: () => app.issuesToggle(i), cursor: 'pointer' });
      });
      if (view.token) {
        this.input(inputRow, view.token.label, view.token.input);
        const help = wrapAll(view.token.help.map((h) => [seg(h)]), list.w - 2);
        help.slice(0, list.h).forEach((row, i) => row.forEach((cell, x) => this.g.put(list.x + 1 + x, list.y + i, cell.ch, {})));
      } else {
        this.input(inputRow, '', view.picking ? o.agentPick?.filter ?? '' : o.filter);
        const items = view.items;
        if (!items.length) this.span(list.x, list.y, ` ${view.empty}`, DARK);
        const keyWidth = Math.max(0, ...items.map((i) => [...i.key].length));
        const first = Math.min(view.scroll, Math.max(0, items.length - list.h));
        items.slice(first, first + list.h).forEach((item, k) => {
          const i = first + k;
          const row = rect(list.x, list.y + k, list.w, 1);
          const chosen = view.selected === i;
          const bg = this.pickBackground(chosen, row);
          const style: Style = chosen ? { ...bg, add: BOLD } : bg;
          this.g.fill(row, bg);
          const meta = truncateRight(item.meta, Math.floor(row.w / 3));
          const title = truncateRight(item.title, row.w - keyWidth - meta.length - 6);
          this.line(rect(row.x, row.y, 1, 1), [rail(chosen, bg)]);
          let x = this.span(row.x + 1, row.y, `${item.key.padEnd(keyWidth)}  `, { ...style, fg: item.danger ? 1 : 6 });
          x = this.span(x, row.y, title, style);
          this.span(right(row) - meta.length - 1, row.y, meta, { ...bg, fg: item.colour ?? 8 });
          this.region({ r: row, click: () => app.issuesClick(i), cursor: 'pointer' });
        });
        if (view.tail && items.length < list.h) this.span(list.x + 1, list.y + Math.max(1, items.length), truncateRight(view.tail, Math.max(0, list.w - 2)), DARK);
        this.region({ r: list, wheel: (dy) => app.issuesScroll(dy) });
      }
    }
    const busy = o.busy;
    const note = busy ?? o.notice ?? view.hint;
    this.span(noteRow.x, noteRow.y, truncateRight(note, noteRow.w), view.error && !busy ? { fg: 1 } : DARK);
    if (busy) this.cursor = null;
    const labels = fitIssueButtons(view.buttons, buttonsRow.w);
    rightAligned(buttonsRow, labels, buttonWidth, 1).forEach((br, i) => {
      this.span(br.x, br.y, ` ${labels[i]} `, this.pill(br, i === 0));
      this.region({ r: br, click: () => app.issuesButton(labels[i]), cursor: 'pointer' });
    });
  }

  private queueList(o: QueueListDialog): void {
    const app = this.app;
    const r = issuesArea(app.cols, app.rows);
    this.dialogBackdrop(r);
    this.box(r, 'Queue');
    const c = inner(r);
    const list = rect(c.x, c.y + 2, c.w, Math.max(0, c.h - 4));
    const noteRow = rect(c.x, bottom(c) - 2, c.w, 1);
    const buttonsRow = rect(c.x, bottom(c) - 1, c.w, 1);
    const view = app.queueListView(o);
    this.input(rect(c.x, c.y, c.w, 1), '', o.filter);
    const items = view.rows;
    if (!items.length) this.span(list.x, list.y, ` ${view.empty}`, DARK);
    const whenWidth = Math.max(0, ...items.map((i) => [...i.when].length));
    const first = Math.min(view.scroll, Math.max(0, items.length - list.h));
    items.slice(first, first + list.h).forEach((item, k) => {
      const i = first + k;
      const row = rect(list.x, list.y + k, list.w, 1);
      const chosen = view.selected === i;
      const bg = this.pickBackground(chosen, row);
      const style: Style = chosen ? { ...bg, add: BOLD } : bg;
      this.g.fill(row, bg);
      const indent = item.run ? '  ' : '';
      const fixed = 6 + indent.length + whenWidth;
      const meta = item.run ? truncateRight(item.meta, Math.floor(row.w / 2)) : truncateRight(item.meta, Math.max(0, Math.floor(row.w / 3) - [...item.hidden].length)) + item.hidden;
      const title = truncateRight(item.title, Math.max(0, row.w - fixed - [...meta].length - 1));
      this.line(rect(row.x, row.y, 1, 1), [rail(chosen, bg)]);
      let x = this.span(row.x + 1, row.y, item.fold === null ? '  ' : item.fold ? '▸ ' : '▾ ', { ...bg, ...DARK });
      x = this.span(x, row.y, `${indent}${item.when.padEnd(whenWidth)}  `, { ...style, fg: 6 });
      this.span(x, row.y, title, item.run ? { ...style, fg: item.colour ?? 8 } : item.dim ? { ...style, ...DARK } : style);
      this.span(right(row) - [...meta].length - 1, row.y, meta, { ...bg, fg: item.run ? 8 : item.colour ?? 8 });
      this.region({ r: row, click: () => app.queueListClick(item.id), cursor: 'pointer' });
      if (item.fold !== null) this.region({ r: rect(row.x, row.y, 3, 1), click: () => app.queueListFold(item.id), cursor: 'pointer' });
    });
    if (view.tail && items.length < list.h) this.span(list.x + 1, list.y + Math.max(1, items.length), truncateRight(view.tail, Math.max(0, list.w - 2)), DARK);
    this.region({ r: list, wheel: (dy) => app.queueListScroll(dy) });
    this.span(noteRow.x, noteRow.y, truncateRight(view.hint, noteRow.w), DARK);
    rightAligned(buttonsRow, view.buttons, buttonWidth, 1).forEach((br, i) => {
      this.span(br.x, br.y, ` ${view.buttons[i]} `, this.pill(br, i === 0));
      this.region({ r: br, click: () => app.queueListButton(view.buttons[i]), cursor: 'pointer' });
    });
  }

  private results(areas: Areas): void {
    const app = this.app;
    const o = app.overlay;
    if (!o || o.kind !== 'search') return;
    this.backdrop(true);
    const bar = areas.compact ? middle(areas.bar) : areas.search;
    this.region({ r: areas.compact ? areas.bar : areas.search, click: () => {} });
    const button = rect(right(bar) - Math.min(MODE_WIDTH, bar.w), bar.y, Math.min(MODE_WIDTH, bar.w), 1);
    this.region({ r: button, click: () => app.toggleSearchMode(), cursor: 'pointer' });
    if (!o.query) return;
    const r = areas.results;
    this.g.clear(r);
    const list = rect(r.x, r.y, r.w, Math.max(0, r.h - 2));
    const hint = rect(r.x, bottom(r) - 1, r.w, 1);
    const sessions = o.mode === 'sessions';
    const pitch = sessions ? SESSIONS_PITCH : 1;
    const results = app.searchResults(o.query, o.mode);
    if (!results.length) this.span(list.x, list.y, '  no matches', DARK);
    const visible = Math.max(1, Math.floor(list.h / pitch));
    const first = Math.min(o.scroll, Math.max(0, results.length - visible));
    results.slice(first, first + visible).forEach((res, k) => {
      const i = first + k;
      const row = rect(list.x, list.y + k * pitch, list.w, pitch);
      const selected = o.selected === i;
      const bg = this.pickBackground(selected, row);
      const base: Style = selected ? { ...bg, add: BOLD } : bg;
      const matched: Style = { ...bg, fg: 6, add: BOLD };
      const ctxStyle: Style = { ...bg, fg: 8 };
      this.g.fill(row, bg);
      const context = truncateLeft(res.context, Math.floor(row.w / 2));
      this.line(rect(row.x, row.y, 1, pitch), [rail(selected, bg)]);
      if (sessions) {
        const [text, [from, to]] = crop(res.name, res.hit ?? [0, 0], Math.max(0, row.w - 3));
        const chars = [...text];
        let x = this.span(row.x + 2, row.y, chars.slice(0, from).join(''), base);
        x = this.span(x, row.y, chars.slice(from, to).join(''), matched);
        this.span(x, row.y, chars.slice(to).join(''), base);
        const detail = truncateRight(res.detail ?? '', Math.max(0, row.w - 4));
        const room = Math.max(0, row.w - [...detail].length - 4);
        const shown = truncateLeft(res.context, room);
        this.span(row.x + 1, row.y + 1, ` ${detail}`, ctxStyle);
        this.span(right(row) - [...shown].length - 1, row.y + 1, shown, ctxStyle);
      } else {
        const name = truncateRight(res.name, row.w - context.length - 5);
        let x = row.x + 2;
        const at = name.toLowerCase().indexOf(o.query.toLowerCase());
        if (at >= 0) {
          x = this.span(x, row.y, name.slice(0, at), base);
          x = this.span(x, row.y, name.slice(at, at + o.query.length), matched);
          x = this.span(x, row.y, name.slice(at + o.query.length), base);
        } else x = this.span(x, row.y, name, base);
        this.span(right(row) - context.length - 1, row.y, context, ctxStyle);
      }
      this.region({ r: row, click: () => app.searchGo(i), cursor: 'pointer' });
    });
    const selected = results[Math.min(o.selected, results.length - 1)];
    if (sessions && app.saidCapped(o.query)) this.span(hint.x, hint.y, `  the first ${results.length} matches`, DARK);
    else if (sessions && selected) this.span(hint.x, hint.y, `  enter goes to ${truncateLeft(selected.context, hint.w - 16)}`, DARK);
    else if (selected) this.span(hint.x, hint.y, `  ${truncateLeft(`enter ${selected.kind === SETTING_RESULT ? 'opens' : 'goes to'} ${selected.name}`, hint.w - 2)}`, DARK);
  }

  private toast(message: string, status?: Status, button?: [string, () => void], bug?: boolean): void {
    const app = this.app;
    const w = Math.min(3 + [...message].length + 1 + (button ? button[0].length + 3 : 0) + 2, app.cols);
    const h = Math.min(3, app.rows);
    const r = rect(Math.max(0, app.cols - w - 1), Math.max(0, app.rows - h - 1), w, h);
    const icon = bug ? seg('✗', { fg: 1, add: BOLD }) : status ? statusIcon(status, spinAt(app)) : seg('✓', { fg: 2 });
    this.g.clear(r);
    this.g.box(r, { fg: icon.s?.fg ?? 2 });
    const x = this.span(r.x + 1, r.y + 1, ` ${icon.t} `, icon.s ?? {});
    this.span(x, r.y + 1, message, {}, right(r) - 1 - x);
    if (!button) return;
    const [label, act] = button;
    const b = intersect(rect(right(r) - label.length - 4, r.y + 1, label.length + 2, 1), r);
    this.span(b.x, b.y, ` ${label} `, this.hovered(b) ? PRESSED : { fg: 6, add: BOLD });
    this.region({ r: b, click: act, cursor: 'pointer' });
  }
}

export function agentTags(entry: AgentRow, now: number | null, room: number): Tags {
  return fitTags(foldTags(entry, now), room - MIN_PLACE_WIDTH);
}

function foldTags(entry: AgentRow, now: number | null): Seg[] {
  if (entry.fold !== true) return [];
  return [...(entry.badge ? [statusIcon(entry.badge, now)] : []), ...(entry.hiddenCount > 0 ? [seg(`+${entry.hiddenCount}`, DARK)] : [])];
}

function agentPlace(entry: AgentRow, room: number, name: Style): Line {
  if (entry.role !== null && !entry.place) return [seg(truncateRight(entry.role, room), name)];
  const project = [...entry.project].length;
  const rest = room - (project + 3);
  const spans: Line =
    entry.workspace !== null && rest >= MIN_WORKSPACE_WIDTH
      ? [seg(entry.project, name), seg(' › ', DARK), seg(truncateRight(entry.workspace, rest), name)]
      : [seg(truncateRight(entry.project, room), name)];
  if (entry.role !== null) {
    const left = room - (width(spans) + [...ROLE_SEPARATOR].length);
    if (left >= MIN_ROLE_WIDTH) spans.push(seg(ROLE_SEPARATOR, DARK), seg(truncateRight(entry.role, left), name));
  }
  return spans;
}

function amongTabs(rows: WorkspaceRow[], i: number): boolean {
  const above = rows[i - 1];
  const below = rows[i + 1];
  const owner = above && (above.kind === 'ws' || above.kind === 'tab') ? above.w : null;
  const next = below && (below.kind === 'tab' || below.kind === 'new') ? below.w : null;
  return owner !== null && owner === next;
}

function treeAmongTabs(rows: TreeRow[], i: number): TreeRow | null {
  const above = rows[i - 1];
  const below = rows[i + 1];
  if (!above || !below || (above.kind !== 'ws' && above.kind !== 'tab') || (below.kind !== 'tab' && below.kind !== 'newTab')) return null;
  return above.p === below.p && above.w === below.w ? { kind: 'tab', p: above.p, w: above.w, t: 0 } : null;
}

function todoIcon(pending: boolean, w: number): Line {
  if (!pending) return [seg(centered('☐', w))];
  const left = Math.floor((w - 1) / 2);
  return [seg(`${' '.repeat(left)}☐ ${TODO_DOT}${' '.repeat(Math.max(0, w - left - 3))}`)];
}

function menuLabel(status: Status | null, now: number | null, w: number, lit: boolean): Line {
  if (!status) return [seg(centered('≡', w))];
  const icon = statusIcon(status, now);
  const left = Math.floor((w - 1) / 2);
  return [seg(`${' '.repeat(left)}≡ `), lit ? seg(icon.t) : icon, seg(' '.repeat(Math.max(0, w - left - 3)))];
}

interface Tags {
  segs: Seg[];
  width: number;
  reserved: number;
}

function fitTags(tags: Seg[], room: number): Tags {
  const segs: Seg[] = [];
  let width = 0;
  for (const tag of tags) {
    const next = segs.length ? width + 1 + [...tag.t].length : [...tag.t].length;
    if (next + 1 >= room) break;
    if (segs.length) segs.push(seg(' '));
    segs.push(tag);
    width = next;
  }
  return { segs, width, reserved: segs.length ? width + 1 : 0 };
}

const MIN_NAME_WIDTH = 8;

function fitRowTags(tags: Seg[], changed: { added: number; removed: number } | null, name: string, room: number): Tags {
  const without = fitTags(tags, room);
  if (!changed || without.segs.filter((s) => s.t !== ' ').length !== tags.length) return without;
  const counts = [seg(`+${changed.added}`, { fg: 2 }), seg(`\u2212${changed.removed}`, { fg: 1 })];
  const wanted = tags.length + 2;
  const withCount = fitTags([...tags, ...counts], room);
  const fits = withCount.segs.filter((s) => s.t !== ' ').length === wanted;
  const keeps = room - withCount.reserved >= Math.min([...name].length, MIN_NAME_WIDTH);
  return fits && keeps ? withCount : without;
}

function pushTags(line: Line, tags: Tags, used: number, room: number): void {
  if (!tags.segs.length) return;
  line.push(seg(' '.repeat(Math.max(0, room - used - tags.width))), ...tags.segs);
}

export function centered(text: string, w: number): string {
  const n = [...text].length;
  const left = Math.max(0, Math.floor((w - n) / 2));
  return ' '.repeat(left) + text + ' '.repeat(Math.max(0, w - n - left));
}
