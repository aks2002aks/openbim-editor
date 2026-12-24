/**
 * Worksharing: one central copy of the project on a server, which each
 * person synchronises with. Synchronising takes in what others have sent,
 * element by element, and then sends this copy's changes.
 */

import type { Project } from './model';

/** What this browser knows of a shared project: where it is, and the central copy as last seen. */
export interface Link {
  server: string;
  name: string;
  user: string;
  /** The server's password, if it asks for one. Kept in this browser. */
  password?: string;
  revision: number;
  /** The central project as of `revision`: what this copy's changes are measured against. */
  base: Project | null;
}

const KEY = 'web-bim-editor.share';

export function readLink(): Link {
  try {
    return { server: 'http://localhost:5185', name: '', user: '', revision: 0, base: null, ...JSON.parse(localStorage.getItem(KEY) ?? '{}') };
  } catch {
    return { server: 'http://localhost:5185', name: '', user: '', revision: 0, base: null };
  }
}

export function writeLink(link: Link): void {
  try {
    localStorage.setItem(KEY, JSON.stringify(link));
  } catch {
    // The link still holds for this session.
  }
}

/** A value as text with its fields in a fixed order, so that two copies that differ only in field order read the same. */
const canonical = (value: unknown): string =>
  JSON.stringify(value, (_, v) => (v && typeof v === 'object' && !Array.isArray(v) ? Object.fromEntries(Object.entries(v).sort(([a], [b]) => (a < b ? -1 : a > b ? 1 : 0))) : v));
const same = (a: unknown, b: unknown): boolean => canonical(a) === canonical(b);
const hasId = (list: unknown): list is { id: string }[] => Array.isArray(list) && list.every((x) => x && typeof x === 'object' && typeof (x as { id?: unknown }).id === 'string');

/**
 * Bring this copy's changes since `base` onto `central`. For each element:
 * a change made only here is kept; a change made only centrally is taken; if
 * both changed it, the central one wins and it is counted as a conflict.
 */
export function merge(base: Project, mine: Project, central: Project): { project: Project; taken: number; sent: number; conflicts: string[]; changed: string[] } {
  const out = structuredClone(central) as unknown as Record<string, unknown>;
  const [b, m, c] = [base, mine, central] as unknown as Record<string, unknown>[];
  let [taken, sent] = [0, 0];
  const conflicts: string[] = [];
  /** The ids of the elements others added or changed, for a review of what came in. */
  const changed: string[] = [];
  for (const key of new Set([...Object.keys(m), ...Object.keys(c)])) {
    // Lists of elements are merged element by element; everything else as a whole.
    if (Array.isArray(m[key] ?? c[key]) && hasId(m[key] ?? []) && hasId(c[key] ?? [])) {
      const [bl, ml, cl] = [(b[key] ?? []) as { id: string }[], (m[key] ?? []) as { id: string }[], (c[key] ?? []) as { id: string }[]];
      const find = (list: { id: string }[], id: string) => list.find((x) => x.id === id);
      const result = [...cl];
      for (const item of cl) {
        const [was, here] = [find(bl, item.id), find(ml, item.id)];
        if (!same(was, item)) {
          taken++;
          changed.push(item.id);
        }
        if (was && !here) {
          // Deleted here: it goes, unless someone changed it centrally.
          if (same(was, item)) {
            result.splice(result.indexOf(item), 1);
            sent++;
          } else conflicts.push(item.id);
        } else if (here && !same(here, item) && !same(here, was)) {
          // Changed here: this copy's version stands, unless it changed centrally too.
          if (same(was, item)) {
            result[result.indexOf(item)] = here;
            sent++;
          } else conflicts.push(item.id);
        }
      }
      for (const was of bl) {
        // Deleted centrally: it stays gone, even if it was changed here.
        if (find(cl, was.id)) continue;
        taken++;
        const here = find(ml, was.id);
        if (here && !same(here, was)) conflicts.push(was.id);
      }
      for (const item of ml) {
        // New here.
        if (!find(bl, item.id) && !find(cl, item.id)) {
          result.push(item);
          sent++;
        }
      }
      out[key] = result;
    } else if (same(m[key], b[key])) {
      if (!same(c[key], b[key])) taken++;
    } else {
      // A setting or a list without ids (the name, levels, phasing): this copy's if only it changed.
      if (same(c[key], b[key])) {
        out[key] = structuredClone(m[key]);
        sent++;
      } else if (!same(c[key], m[key])) conflicts.push(key);
    }
  }
  return { project: out as unknown as Project, taken, sent, conflicts, changed };
}

async function call(url: string, init?: RequestInit): Promise<{ status: number; body: { revision?: number; project?: Project | null; user?: string; error?: string; locks?: Record<string, string>; held?: string[] } }> {
  let res: Response;
  try {
    res = await fetch(url, init);
  } catch {
    throw new Error(`The worksharing server at ${new URL(url).origin} did not answer. Start it with "npm run share".`);
  }
  return { status: res.status, body: await res.json().catch(() => ({})) };
}

/** The header that carries the server's password, when there is one. */
const key = (link: Link): Record<string, string> => (link.password ? { Authorization: `Bearer ${link.password}` } : {});
const address = (link: Link, kind: string): string => `${link.server.replace(/\/+$/, '')}/api/${kind}/${encodeURIComponent(link.name)}`;

/** Fetch the central copy. */
export async function fetchCentral(link: Link): Promise<{ revision: number; project: Project; user?: string }> {
  const { status, body } = await call(address(link, 'project'), { headers: key(link) });
  if (status !== 200 || !body.project) throw new Error(body.error ?? 'The central project could not be read.');
  return { revision: body.revision ?? 0, project: body.project, user: body.user };
}

/** Send a project as the central copy, on top of `base`. Resolves false if the central copy has moved on. */
export async function sendCentral(link: Link, project: Project, base: number): Promise<{ ok: boolean; revision: number }> {
  const { status, body } = await call(address(link, 'project'), {
    method: 'PUT',
    headers: { 'Content-Type': 'application/json', ...key(link) },
    body: JSON.stringify({ base, project, user: link.user || 'someone' }),
  });
  if (status === 409) return { ok: false, revision: body.revision ?? 0 };
  if (status !== 200) throw new Error(body.error ?? 'The server refused the project.');
  return { ok: true, revision: body.revision ?? base + 1 };
}

/** Who has checked out what: a key is `workset:` or `element:` and an id, its value the name of who holds it. */
export type Locks = Record<string, string>;

/** Read the project's check-outs. */
export async function fetchLocks(link: Link): Promise<Locks> {
  const { status, body } = await call(address(link, 'locks'), { headers: key(link) });
  if (status !== 200) throw new Error(body.error ?? 'The check-outs could not be read.');
  return body.locks ?? {};
}

/**
 * Check out and give back, under this person's name. All of `take` is taken or none: `held` lists what someone
 * else holds when it is refused.
 */
export async function changeLocks(link: Link, take: string[], give: string[]): Promise<{ ok: boolean; locks: Locks; held: string[] }> {
  const { status, body } = await call(address(link, 'locks'), {
    method: 'PUT',
    headers: { 'Content-Type': 'application/json', ...key(link) },
    body: JSON.stringify({ user: link.user, take, give }),
  });
  if (status !== 200 && status !== 409) throw new Error(body.error ?? 'The server refused the check-out.');
  return { ok: status === 200, locks: body.locks ?? {}, held: body.held ?? [] };
}

/** Who else holds an element: its own check-out, or its workset's. Null if nobody else does. */
export function heldByOther(project: Project, locks: Locks, me: string, id: string): string | null {
  const workset = project.worksetOf?.[id];
  const holder = locks[`element:${id}`] ?? (workset ? locks[`workset:${workset}`] : undefined);
  return holder && holder !== me ? holder : null;
}

/** Listen for others synchronising or checking out. Returns a function that stops listening. */
export function watchCentral(link: Link, onChange: (revision: number, user: string) => void, onLocks?: (user: string) => void): () => void {
  const source = new EventSource(address(link, 'events'));
  source.onmessage = (e) => {
    try {
      const { revision, user, locks } = JSON.parse(e.data);
      if (locks) onLocks?.(user);
      else onChange(revision, user);
    } catch {
      // Not a message for us.
    }
  };
  // A server that is not running is not asked again and again: synchronising starts the listening anew.
  source.onerror = () => source.close();
  return () => source.close();
}
