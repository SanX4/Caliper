// The part of Markdown that notes use, read into pieces that components draw.
// Nothing becomes HTML on the way, so a note cannot bring any with it.

export type Inline =
  | { kind: 'text' | 'code'; text: string }
  | { kind: 'strong' | 'em' | 'del'; parts: Inline[] }
  | { kind: 'link'; href: string; parts: Inline[] };

export interface ListItem {
  parts: Inline[];
  depth: number;
  /** "1." or nothing for a dot. */
  mark?: string;
  /** Undefined: not a box to tick. */
  checked?: boolean;
  /** Where it stands in the text. */
  line: number;
}

export type Block =
  | { kind: 'heading'; level: number; parts: Inline[] }
  | { kind: 'text' | 'quote'; lines: Inline[][] }
  | { kind: 'list'; items: ListItem[] }
  | { kind: 'code'; text: string }
  | { kind: 'rule' };

const INLINE =
  /(`+)(.+?)\1(?!`)|\[([^\]]+)\]\((https?:\/\/[^\s)]+)\)|(https?:\/\/[^\s<>]+[^\s<>.,;:!?)\]'"\u060c\u061b\u061f])|\*\*(\S|\S.*?\S)\*\*|__(\S|\S.*?\S)__(?!\w)|~~(\S|\S.*?\S)~~|\*(\S|\S.*?\S)\*|(?<![\p{L}\p{N}_])_(\S|\S.*?\S)_(?![\p{L}\p{N}_])/u;

export function inline(text: string): Inline[] {
  const out: Inline[] = [];
  let rest = text;
  while (rest) {
    const m = INLINE.exec(rest);
    if (!m) break;
    if (m.index) out.push({ kind: 'text', text: rest.slice(0, m.index) });
    const strong = m[6] ?? m[7];
    const em = m[9] ?? m[10];
    if (m[2]) out.push({ kind: 'code', text: m[2] });
    else if (m[4]) out.push({ kind: 'link', href: m[4], parts: [{ kind: 'text', text: m[3] }] });
    else if (m[5]) out.push({ kind: 'link', href: m[5], parts: [{ kind: 'text', text: m[5] }] });
    else if (strong) out.push({ kind: 'strong', parts: inline(strong) });
    else if (m[8]) out.push({ kind: 'del', parts: inline(m[8]) });
    else out.push({ kind: 'em', parts: inline(em) });
    rest = rest.slice(m.index + m[0].length);
  }
  if (rest) out.push({ kind: 'text', text: rest });
  return out;
}

const ITEM = /^(\s*)(?:[-*+]|([\d\u06f0-\u06f9]{1,4})[.)])\s+(?:\[([ xX])\]\s+)?(.*)$/;
const FENCE = /^\s*(```+|~~~+)/;

export function markdown(text: string): Block[] {
  const out: Block[] = [];
  const lines = text.split(/\r?\n/);
  for (let i = 0; i < lines.length; i++) {
    const line = lines[i];
    if (!line.trim()) continue;
    const fence = FENCE.exec(line)?.[1];
    if (fence) {
      const code: string[] = [];
      while (++i < lines.length && !lines[i].trim().startsWith(fence)) code.push(lines[i]);
      out.push({ kind: 'code', text: code.join('\n') });
      continue;
    }
    const heading = /^(#{1,6})\s+(.+?)\s*#*$/.exec(line);
    if (heading) {
      out.push({ kind: 'heading', level: heading[1].length, parts: inline(heading[2]) });
      continue;
    }
    if (/^\s*([-*_])(\s*\1){2,}\s*$/.test(line)) {
      out.push({ kind: 'rule' });
      continue;
    }
    const before = lines[i - 1]?.trim() ? out.at(-1) : undefined;
    const item = ITEM.exec(line);
    if (item) {
      const [, space, number, box, words] = item;
      const list = out.at(-1)?.kind === 'list' ? (out.at(-1) as Block & { kind: 'list' }) : { kind: 'list' as const, items: [] };
      if (out.at(-1) !== list) out.push(list);
      list.items.push({
        parts: inline(words),
        depth: Math.min(6, Math.floor(space.replace(/\t/g, '  ').length / 2)),
        line: i,
        ...(number && { mark: number }),
        ...(box && { checked: box !== ' ' }),
      });
      continue;
    }
    const quote = /^\s*>\s?(.*)$/.exec(line);
    const kind = quote ? 'quote' : 'text';
    const parts = inline(quote ? quote[1] : line);
    if (before?.kind === kind) before.lines.push(parts);
    else out.push({ kind, lines: [parts] });
  }
  return out;
}

/** The same text with the box on that line ticked, or not. */
export const tick = (text: string, line: number) =>
  text
    .split('\n')
    .map((l, i) => (i === line ? l.replace(/\[([ xX])\]/, (_, x) => (x === ' ' ? '[x]' : '[ ]')) : l))
    .join('\n');
