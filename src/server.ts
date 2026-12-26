/**
 * Talking to the organisation server (core/bim-server), when the editor was opened from one. Opened any other
 * way, as from a plain web server, there is none, and everything here says so.
 */

export type Role = 'view' | 'edit' | 'owner';
export interface Status {
  version: string;
  /** Null until the server has been set up. */
  mode: 'individual' | 'organisation' | null;
  organisation: string;
  me: { email: string; name: string; admin: boolean } | null;
  mcp?: { enabled: boolean; port: number | null; url: string };
}
export interface ProjectRow {
  id: string;
  name: string;
  owner: string;
  ownerName: string;
  role: Role;
  /** When it last changed, in seconds. */
  changed: number;
  by: string;
  live: boolean;
  people: number;
}
export interface ProjectDetails {
  id: string;
  name: string;
  owner: string;
  ownerName: string;
  role: Role;
  people: { email: string; name: string; role: Role }[];
  link: Role | null;
  url: string;
  /** Those an email about it did not reach. */
  notTold?: string[];
}

/** An answer that was not what was asked for: why, in words to show, and the status it came with. */
export class ServerError extends Error {
  constructor(message: string, public status: number) {
    super(message);
  }
}

/** How things stand with the server; null when there is none. */
let state: Status | null = null;
export const server = (): Status | null => state;
/** Whether projects can be shared and worked on together here. */
export const forTeams = (): boolean => state?.mode === 'organisation' && !!state.me;

async function call<T>(method: string, path: string, body?: unknown): Promise<T> {
  let res: Response;
  try {
    res = await fetch(`/api/${path}`, { method, headers: method === 'POST' ? { 'Content-Type': 'application/json' } : {}, body: method === 'POST' ? JSON.stringify(body ?? {}) : undefined, credentials: 'same-origin' });
  } catch {
    throw new ServerError('The server did not answer. Check your connection and try again.', 0);
  }
  const answer = await res.json().catch(() => null);
  if (!res.ok) throw new ServerError(answer?.error ?? `The server answered with an error (${res.status}).`, res.status);
  return answer as T;
}
export const get = <T>(path: string): Promise<T> => call('GET', path);
export const post = <T = unknown>(path: string, body?: unknown): Promise<T> => call('POST', path, body);
export const remove = (path: string): Promise<unknown> => call('DELETE', path);

/** Ask how things stand. Null when the editor was not opened from a server of its own. */
export async function refreshStatus(): Promise<Status | null> {
  try {
    const answer = await get<Status & { server?: string }>('status');
    state = answer?.server === 'openbim' ? answer : null;
  } catch {
    state = null;
  }
  return state;
}

/** A time in seconds as people say it. */
export function ago(seconds: number): string {
  if (!seconds) return 'never';
  const s = Date.now() / 1000 - seconds;
  if (s < 60) return 'just now';
  if (s < 3600) return `${Math.floor(s / 60)} min ago`;
  if (s < 86400) return `${Math.floor(s / 3600)} h ago`;
  return new Date(seconds * 1000).toLocaleDateString('en-GB', { day: 'numeric', month: 'short', year: 'numeric' });
}

/** A colour for a person, the same on every screen. */
export function colourOf(email: string): string {
  let n = 0;
  for (const c of email) n = (n * 31 + c.charCodeAt(0)) >>> 0;
  return ['#c2410c', '#7c3aed', '#0f766e', '#be185d', '#1d4ed8', '#4d7c0f', '#b45309', '#0e7490'][n % 8];
}
