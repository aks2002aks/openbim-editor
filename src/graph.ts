/**
 * Visual programming: a graph of nodes, wired output to input, that works out numbers and points and builds
 * elements from them. The graph is run by the editor's own commands, so what it builds is ordinary, editable
 * model. Graphs are kept in this browser.
 */
import type { Store } from './model';

type Value = number[] | { x: number; y: number }[];
interface Port {
  name: string;
  /** What it carries: numbers or points. */
  of: 'n' | 'p';
  /** The value used when nothing is wired to it (numbers only). */
  value?: number;
}
interface Kind {
  title: string;
  inputs: Port[];
  /** What comes out, if anything. */
  out?: 'n' | 'p';
  /** Work out its output from its inputs, each already a list. */
  run: (input: Record<string, Value>, store: Store, log: (line: string) => void, node?: GraphNode) => Value | void;
}
export interface GraphNode {
  id: string;
  kind: string;
  x: number;
  y: number;
  /** The numbers typed into its unwired inputs. */
  values: Record<string, number>;
  /** The node wired to each input. */
  wires: Record<string, string>;
  /** A formula node's formula. */
  text?: string;
}

const nums = (v: Value | undefined): number[] => (v ?? []) as number[];
const pts = (v: Value | undefined): { x: number; y: number }[] => (v ?? []) as { x: number; y: number }[];
/** Lists of different lengths are matched up by repeating the last value of the shorter. */
const zip = <A, B>(a: A[], b: B[]): [A, B][] => Array.from({ length: a.length && b.length ? Math.max(a.length, b.length) : 0 }, (_, i) => [a[Math.min(i, a.length - 1)], b[Math.min(i, b.length - 1)]]);

export const KINDS: Record<string, Kind> = {
  number: { title: 'Number', inputs: [{ name: 'value', of: 'n', value: 1 }], out: 'n', run: (i) => nums(i.value) },
  range: {
    title: 'Range',
    inputs: [{ name: 'start', of: 'n', value: 0 }, { name: 'step', of: 'n', value: 1 }, { name: 'count', of: 'n', value: 5 }],
    out: 'n',
    run: (i) => Array.from({ length: Math.max(0, Math.min(500, Math.round(nums(i.count)[0] ?? 0))) }, (_, k) => (nums(i.start)[0] ?? 0) + k * (nums(i.step)[0] ?? 0)),
  },
  math: {
    title: 'a × b + c',
    inputs: [{ name: 'a', of: 'n', value: 1 }, { name: 'b', of: 'n', value: 1 }, { name: 'c', of: 'n', value: 0 }],
    out: 'n',
    run: (i) => zip(zip(nums(i.a), nums(i.b)), nums(i.c)).map(([[a, b], c]) => a * b + c),
  },
  formula: {
    title: 'Formula of a, b',
    inputs: [{ name: 'a', of: 'n', value: 1 }, { name: 'b', of: 'n', value: 1 }],
    out: 'n',
    // The formula is the node's own text: arithmetic on a and b, with the functions of Math.
    run: (i, _store, log, node) => {
      const text = (node?.text ?? 'a + b').trim() || 'a + b';
      if (!/^[\sab0-9+\-*/%().,<>=!?:&|a-zA-Z]*$/.test(text) || /[a-zA-Z_$][\w$]*\s*\[|=>|\b(?:this|window|document|globalThis|Function|eval|constructor|import|new)\b/.test(text)) {
        log(`Formula: "${text}" is not arithmetic on a and b.`);
        return [];
      }
      let work: (a: number, b: number, m: Math) => unknown;
      try {
        work = new Function('a', 'b', 'Math', `"use strict"; const {sin,cos,tan,sqrt,abs,min,max,round,floor,ceil,PI,pow,atan2,hypot} = Math; return (${text});`) as typeof work;
      } catch {
        log(`Formula: "${text}" could not be read.`);
        return [];
      }
      return zip(nums(i.a), nums(i.b)).map(([a, b]) => {
        const v = Number(work(a, b, Math));
        return Number.isFinite(v) ? v : 0;
      });
    },
  },
  point: {
    title: 'Point',
    inputs: [{ name: 'x', of: 'n', value: 0 }, { name: 'y', of: 'n', value: 0 }],
    out: 'p',
    run: (i) => zip(nums(i.x), nums(i.y)).map(([x, y]) => ({ x, y })),
  },
  grid: {
    title: 'Grid of points',
    inputs: [{ name: 'across', of: 'n', value: 4 }, { name: 'down', of: 'n', value: 3 }, { name: 'spacing x', of: 'n', value: 5 }, { name: 'spacing y', of: 'n', value: 5 }],
    out: 'p',
    run: (i) => {
      const [nx, ny] = [Math.min(100, Math.round(nums(i.across)[0] ?? 0)), Math.min(100, Math.round(nums(i.down)[0] ?? 0))];
      const out: { x: number; y: number }[] = [];
      for (let r = 0; r < ny; r++) for (let c = 0; c < nx; c++) out.push({ x: c * (nums(i['spacing x'])[0] ?? 0), y: r * (nums(i['spacing y'])[0] ?? 0) });
      return out;
    },
  },
  circle: {
    title: 'Points on a circle',
    inputs: [{ name: 'radius', of: 'n', value: 5 }, { name: 'count', of: 'n', value: 8 }],
    out: 'p',
    run: (i) => {
      const n = Math.max(0, Math.min(360, Math.round(nums(i.count)[0] ?? 0)));
      return Array.from({ length: n }, (_, k) => ({ x: (nums(i.radius)[0] ?? 0) * Math.cos((k / n) * 2 * Math.PI), y: (nums(i.radius)[0] ?? 0) * Math.sin((k / n) * 2 * Math.PI) }));
    },
  },
  move: {
    title: 'Move points',
    inputs: [{ name: 'points', of: 'p' }, { name: 'by x', of: 'n', value: 0 }, { name: 'by y', of: 'n', value: 0 }],
    out: 'p',
    run: (i) => pts(i.points).map((p) => ({ x: p.x + (nums(i['by x'])[0] ?? 0), y: p.y + (nums(i['by y'])[0] ?? 0) })),
  },
  walls: {
    title: 'Walls between',
    inputs: [{ name: 'from', of: 'p' }, { name: 'to', of: 'p' }],
    run: (i, store, log) => {
      const pairs = zip(pts(i.from), pts(i.to)).filter(([a, b]) => Math.hypot(a.x - b.x, a.y - b.y) > 0.05);
      for (const [a, b] of pairs) store.addWall(a.x, a.y, b.x, b.y);
      log(`${pairs.length} wall${pairs.length === 1 ? '' : 's'} built.`);
    },
  },
  loop: {
    title: 'Walls round',
    inputs: [{ name: 'points', of: 'p' }],
    run: (i, store, log) => {
      const p = pts(i.points);
      if (p.length < 3) return log('Walls round: it needs three points or more.');
      p.forEach((a, k) => store.addWall(a.x, a.y, p[(k + 1) % p.length].x, p[(k + 1) % p.length].y));
      log(`${p.length} walls built in a ring.`);
    },
  },
  columns: {
    title: 'Columns at',
    inputs: [{ name: 'points', of: 'p' }],
    run: (i, store, log) => {
      for (const p of pts(i.points)) store.addColumn(p.x, p.y);
      log(`${pts(i.points).length} column${pts(i.points).length === 1 ? '' : 's'} placed.`);
    },
  },
  floor: {
    title: 'Floor within',
    inputs: [{ name: 'points', of: 'p' }],
    run: (i, store, log) => {
      if (pts(i.points).length < 3) return log('Floor within: it needs three points or more.');
      store.addSlab('floor', pts(i.points));
      log('A floor built.');
    },
  },
  watch: {
    title: 'Watch',
    inputs: [{ name: 'numbers', of: 'n' }, { name: 'points', of: 'p' }],
    run: (i, _store, log) => {
      if (nums(i.numbers).length) log(`Numbers: ${nums(i.numbers).slice(0, 12).map((n) => +n.toFixed(3)).join(', ')}${nums(i.numbers).length > 12 ? ', …' : ''}`);
      if (pts(i.points).length) log(`${pts(i.points).length} points: ${pts(i.points).slice(0, 6).map((p) => `(${+p.x.toFixed(2)}, ${+p.y.toFixed(2)})`).join(' ')}${pts(i.points).length > 6 ? ' …' : ''}`);
    },
  },
};

/**
 * Run a graph: each node once its inputs are worked out, those that build last in the order they were placed.
 * Throws if the wiring goes round in a circle. Returns what the nodes said.
 */
export function runGraph(nodes: GraphNode[], store: Store): string[] {
  const lines: string[] = [];
  const done = new Map<string, Value>();
  const byId = new Map(nodes.map((n) => [n.id, n]));
  const waiting = new Set<string>();
  const value = (node: GraphNode): Value => {
    if (done.has(node.id)) return done.get(node.id)!;
    if (waiting.has(node.id)) throw new Error('The wiring goes round in a circle.');
    waiting.add(node.id);
    const kind = KINDS[node.kind];
    const input: Record<string, Value> = {};
    for (const port of kind.inputs) {
      const from = byId.get(node.wires[port.name] ?? '');
      input[port.name] = from && KINDS[from.kind].out === port.of ? value(from) : port.of === 'n' ? [node.values[port.name] ?? port.value ?? 0] : [];
    }
    const out = kind.run(input, store, (line) => lines.push(line), node) ?? [];
    waiting.delete(node.id);
    done.set(node.id, out);
    return out;
  };
  // Nodes that give a value are worked out when asked for; those that only act are run in turn.
  for (const node of nodes) if (!KINDS[node.kind].out) value(node);
  if (!lines.length) lines.push('Nothing was built: add a node that builds, such as Walls between or Columns at, and wire points to it.');
  return lines;
}

/** The nodes of a graph file, or null if the text is not one. Nodes of a kind this editor does not have are left out. */
export function readGraph(text: string): GraphNode[] | null {
  let found: unknown;
  try {
    found = JSON.parse(text).graph;
  } catch {
    return null;
  }
  if (!Array.isArray(found)) return null;
  return (found as Partial<GraphNode>[])
    .filter((n): n is GraphNode => typeof n?.id === 'string' && typeof n.kind === 'string' && !!KINDS[n.kind])
    .map((n) => ({ id: n.id, kind: n.kind, x: Number(n.x) || 0, y: Number(n.y) || 0, values: { ...(n.values ?? {}) }, wires: { ...(n.wires ?? {}) }, ...(typeof n.text === 'string' ? { text: n.text } : {}) }));
}

const SAVED = 'web-bim-editor.graph';
/** A graph to start from: a grid of columns with a ring of walls round it. */
const EXAMPLE: GraphNode[] = [
  { id: 'g', kind: 'grid', x: 20, y: 20, values: { across: 4, down: 3, 'spacing x': 5, 'spacing y': 5 }, wires: {} },
  { id: 'c', kind: 'columns', x: 300, y: 30, values: {}, wires: { points: 'g' } },
  { id: 'x', kind: 'range', x: 20, y: 230, values: { start: -1, step: 17, count: 2 }, wires: {} },
  { id: 'p1', kind: 'point', x: 230, y: 200, values: { y: -1 }, wires: { x: 'x' } },
  { id: 'p2', kind: 'point', x: 230, y: 300, values: { y: 11 }, wires: { x: 'x' } },
  { id: 'w', kind: 'walls', x: 440, y: 240, values: {}, wires: { from: 'p1', to: 'p2' } },
];

/** The graph editor: nodes to drag about, ports to wire by clicking an output and then an input, and a Run button. */
export function openGraph(store: Store, say: (message: string, isError?: boolean) => void): void {
  let nodes: GraphNode[];
  try {
    nodes = JSON.parse(localStorage.getItem(SAVED) ?? 'null') ?? structuredClone(EXAMPLE);
  } catch {
    nodes = structuredClone(EXAMPLE);
  }
  nodes = nodes.filter((n) => KINDS[n.kind]);
  const keep = () => {
    try {
      localStorage.setItem(SAVED, JSON.stringify(nodes));
    } catch {
      // It still holds for this session.
    }
  };

  const box = document.createElement('dialog');
  box.className = 'dialog wide graph';
  const title = document.createElement('h2');
  title.textContent = 'Graph';
  const palette = document.createElement('div');
  palette.className = 'graph-palette';
  const board = document.createElement('div');
  board.className = 'graph-board';
  const wires = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
  board.append(wires);
  const output = document.createElement('pre');
  output.className = 'graph-output';
  const bar = document.createElement('div');
  bar.className = 'dialog-bar';
  const foot = document.createElement('div');
  foot.className = 'dialog-foot';
  foot.textContent = 'Click an output (right of a node), then an input (left) to wire them. Click a wired input to free it.';
  const button = (label: string, action: () => void) => {
    const b = document.createElement('button');
    b.textContent = label;
    b.addEventListener('click', action);
    return b;
  };
  bar.append(
    foot,
    button('Run', () => {
      try {
        // One undo step for the whole run.
        let lines: string[] = [];
        store.batch(() => (lines = runGraph(nodes, store)));
        output.textContent = lines.join('\n');
        say(`Graph run: ${lines.join(' ')}`);
      } catch (err) {
        output.textContent = (err as Error).message;
        say((err as Error).message, true);
      }
    }),
    button('Example', () => {
      nodes = structuredClone(EXAMPLE);
      draw();
    }),
    button('Clear', () => {
      nodes = [];
      draw();
    }),
    button('Save file', () => {
      const link = document.createElement('a');
      link.href = URL.createObjectURL(new Blob([JSON.stringify({ graph: nodes }, null, 2)], { type: 'application/json' }));
      link.download = 'graph.json';
      link.click();
      setTimeout(() => URL.revokeObjectURL(link.href), 1000);
      foot.textContent = `The graph's ${nodes.length} nodes were saved to graph.json.`;
    }),
    button('Load file', () => file.click()),
    button('Close', () => box.close()),
  );
  const file = document.createElement('input');
  file.type = 'file';
  file.accept = '.json,application/json';
  file.hidden = true;
  bar.append(file);
  file.addEventListener('change', async () => {
    const picked = file.files?.[0];
    file.value = '';
    if (!picked) return;
    const loaded = readGraph(await picked.text());
    if (!loaded) return void (foot.textContent = `${picked.name} is not a graph file.`);
    nodes = loaded;
    draw();
    foot.textContent = `${nodes.length} nodes loaded from ${picked.name}.`;
  });
  for (const [kind, { title: name }] of Object.entries(KINDS)) {
    palette.append(
      button(name, () => {
        nodes.push({ id: `n${Date.now().toString(36)}${Math.random().toString(36).slice(2, 5)}`, kind, x: 30 + (nodes.length % 5) * 24, y: 30 + (nodes.length % 5) * 24, values: {}, wires: {} });
        draw();
      }),
    );
  }
  const body = document.createElement('div');
  body.className = 'graph-body';
  body.append(palette, board);
  box.append(title, body, output, bar);
  box.addEventListener('close', () => box.remove());
  document.body.append(box);

  /** The output port clicked, waiting for an input to be wired to. */
  let from: string | null = null;
  function draw(): void {
    keep();
    for (const old of board.querySelectorAll('.graph-node')) old.remove();
    const where = new Map<string, HTMLElement>();
    for (const node of nodes) {
      const kind = KINDS[node.kind];
      const card = document.createElement('div');
      card.className = 'graph-node';
      card.style.left = `${node.x}px`;
      card.style.top = `${node.y}px`;
      const head = document.createElement('header');
      head.textContent = kind.title;
      const remove = document.createElement('button');
      remove.textContent = '×';
      remove.title = 'Remove this node';
      remove.addEventListener('click', () => {
        nodes = nodes.filter((n) => n !== node);
        for (const n of nodes) for (const [port, id] of Object.entries(n.wires)) if (id === node.id) delete n.wires[port];
        draw();
      });
      head.append(remove);
      // Dragged by its heading.
      head.addEventListener('pointerdown', (e) => {
        if (e.target === remove) return;
        const [sx, sy, nx, ny] = [e.clientX, e.clientY, node.x, node.y];
        const move = (m: PointerEvent) => {
          node.x = Math.max(0, nx + m.clientX - sx);
          node.y = Math.max(0, ny + m.clientY - sy);
          card.style.left = `${node.x}px`;
          card.style.top = `${node.y}px`;
          drawWires(where);
        };
        const up = () => {
          window.removeEventListener('pointermove', move);
          window.removeEventListener('pointerup', up);
          keep();
        };
        window.addEventListener('pointermove', move);
        window.addEventListener('pointerup', up);
      });
      card.append(head);
      for (const port of kind.inputs) {
        const row = document.createElement('label');
        const dot = document.createElement('i');
        dot.className = `port in ${port.of}${node.wires[port.name] ? ' wired' : ''}`;
        dot.title = node.wires[port.name] ? 'Wired: click to free it' : `Takes ${port.of === 'n' ? 'numbers' : 'points'}: click an output first, then here`;
        dot.dataset.port = `${node.id}|${port.name}`;
        dot.addEventListener('click', (e) => {
          e.preventDefault();
          if (node.wires[port.name]) delete node.wires[port.name];
          else if (from && from !== node.id && KINDS[nodes.find((n) => n.id === from)?.kind ?? '']?.out === port.of) node.wires[port.name] = from;
          else if (from) foot.textContent = `That output gives ${port.of === 'n' ? 'points, and this input takes numbers' : 'numbers, and this input takes points'}.`;
          from = null;
          draw();
        });
        row.append(dot, port.name);
        if (port.of === 'n' && !node.wires[port.name]) {
          const input = document.createElement('input');
          input.type = 'number';
          input.step = 'any';
          input.value = String(node.values[port.name] ?? port.value ?? 0);
          input.addEventListener('change', () => {
            node.values[port.name] = Number(input.value) || 0;
            keep();
          });
          row.append(input);
        }
        card.append(row);
      }
      if (node.kind === 'formula') {
        const formula = document.createElement('input');
        formula.type = 'text';
        formula.className = 'formula';
        formula.value = node.text ?? 'a + b';
        formula.title = 'Arithmetic on a and b, with sin, cos, sqrt, abs, min, max, round, PI and the like';
        formula.addEventListener('change', () => {
          node.text = formula.value;
          keep();
        });
        card.append(formula);
      }
      if (kind.out) {
        const dot = document.createElement('i');
        dot.className = `port out ${kind.out}${from === node.id ? ' picked' : ''}`;
        dot.title = `Gives ${kind.out === 'n' ? 'numbers' : 'points'}: click, then click an input`;
        dot.dataset.out = node.id;
        dot.addEventListener('click', () => {
          from = from === node.id ? null : node.id;
          draw();
        });
        card.append(dot);
      }
      board.append(card);
      where.set(node.id, card);
    }
    drawWires(where);
  }
  function drawWires(where: Map<string, HTMLElement>): void {
    const frame = board.getBoundingClientRect();
    const middle = (e: Element): [number, number] => {
      const r = e.getBoundingClientRect();
      return [r.left + r.width / 2 - frame.left + board.scrollLeft, r.top + r.height / 2 - frame.top + board.scrollTop];
    };
    let paths = '';
    for (const node of nodes) {
      for (const [port, id] of Object.entries(node.wires)) {
        const a = where.get(id)?.querySelector('.port.out');
        const b = where.get(node.id)?.querySelector(`[data-port="${node.id}|${port}"]`);
        if (!a || !b) continue;
        const [[x1, y1], [x2, y2]] = [middle(a), middle(b)];
        const bend = Math.max(30, Math.abs(x2 - x1) / 2);
        paths += `<path d="M${x1} ${y1} C${x1 + bend} ${y1} ${x2 - bend} ${y2} ${x2} ${y2}" />`;
      }
    }
    wires.innerHTML = paths;
  }
  box.showModal();
  draw();
}
