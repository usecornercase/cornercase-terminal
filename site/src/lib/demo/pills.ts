import { type Rect, rect } from '../term/grid';
import { len } from './flow';
import { truncateRight } from './text';

const ARROW = ' ▾';
const MIN_NAME = 3;

export interface Pill {
  agent: string;
  account: string;
}

const full = (pill: Pill): string => ` ${pill.agent}: ${pill.account}${ARROW} `;
const short = (pill: Pill): string => ` ${pill.account}${ARROW} `;

function fitting(texts: string[], room: number): string[] {
  let used = 0;
  const kept: string[] = [];
  for (const text of texts) {
    const wanted = len(text) + (kept.length ? 1 : 0);
    if (used + wanted > room) break;
    used += wanted;
    kept.push(text);
  }
  return kept;
}

export function pills(row: Rect, list: Pill[]): { i: number; r: Rect; text: string }[] {
  if (row.w <= 0 || row.h <= 0 || !list.length) return [];
  const room = Math.max(0, row.w - 1);
  let texts = fitting(list.map(full), room);
  if (texts.length < list.length) texts = fitting(list.map(short), room);
  if (!texts.length) {
    const name = Math.max(0, room - (len(ARROW) + 2));
    if (name < MIN_NAME) return [];
    texts = [` ${truncateRight(list[0].account, name)}${ARROW} `];
  }
  let x = row.x + 1;
  return texts.map((text, i) => {
    const r = rect(x, row.y, len(text), 1);
    x = r.x + r.w + 1;
    return { i, r, text };
  });
}
