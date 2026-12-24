#!/usr/bin/env node
// The worksharing server: it keeps each shared project's central copy and
// tells the editors working on it when someone has synchronised.
//
// It uses only what comes with Node. By default it listens on this machine
// alone (127.0.0.1). To let other machines on the network reach it, start it
// with HOST=0.0.0.0 and a PASSWORD: without one, anyone who can reach the
// port can read and replace the shared projects. The password travels
// unencrypted unless the server is put behind HTTPS.
//
//   node server/share.mjs            (or: npm run share)
//   PORT=5185 HOST=127.0.0.1 DATA=server/data PASSWORD=... node server/share.mjs

import { createServer } from 'node:http';
import { timingSafeEqual } from 'node:crypto';
import { mkdir, readFile, rename, writeFile } from 'node:fs/promises';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const HOST = process.env.HOST ?? '127.0.0.1';
const PORT = Number(process.env.PORT ?? 5185);
const DATA = resolve(process.env.DATA ?? join(dirname(fileURLToPath(import.meta.url)), 'data'));
const MAX_BYTES = 50 * 1024 * 1024;
// With PASSWORD set, reading and writing projects needs it. The stream that only says "someone synchronised" does not.
const PASSWORD = process.env.PASSWORD ?? '';

/** Whether a request carries the password, compared without leaking where it differs. */
function allowed(req) {
  if (!PASSWORD) return true;
  const given = Buffer.from((req.headers.authorization ?? '').replace(/^Bearer /, ''));
  const wanted = Buffer.from(PASSWORD);
  return given.length === wanted.length && timingSafeEqual(given, wanted);
}
/** A project's name on the server: letters, digits, dashes and underscores, so that it is a safe file name. */
const NAME = /^[A-Za-z0-9_-]{1,64}$/;

/** The editors listening for each project, by name. */
const listeners = new Map();

const fileOf = (name) => join(DATA, `${name}.json`);

async function read(name) {
  try {
    return JSON.parse(await readFile(fileOf(name), 'utf8'));
  } catch (err) {
    if (err.code === 'ENOENT') return null;
    throw err;
  }
}

async function write(name, central) {
  await mkdir(DATA, { recursive: true });
  // Written beside and moved into place, so that a crash never leaves half a file.
  const temporary = `${fileOf(name)}.${process.pid}.tmp`;
  await writeFile(temporary, JSON.stringify(central));
  await rename(temporary, fileOf(name));
}

/** Only pages served from this machine may call the server from a browser, unless ORIGINS lists others. */
function allowedOrigin(origin) {
  if (!origin) return null;
  const extra = (process.env.ORIGINS ?? '').split(',').map((s) => s.trim()).filter(Boolean);
  if (extra.includes(origin)) return origin;
  try {
    const { hostname } = new URL(origin);
    return hostname === 'localhost' || hostname === '127.0.0.1' || hostname === '[::1]' ? origin : null;
  } catch {
    return null;
  }
}

function send(res, status, body, headers = {}) {
  res.writeHead(status, { 'Content-Type': 'application/json', 'Cache-Control': 'no-store', ...headers });
  res.end(JSON.stringify(body));
}

async function body(req) {
  const chunks = [];
  let size = 0;
  for await (const chunk of req) {
    size += chunk.length;
    if (size > MAX_BYTES) throw Object.assign(new Error('The project is larger than this server accepts.'), { status: 413 });
    chunks.push(chunk);
  }
  try {
    return JSON.parse(Buffer.concat(chunks).toString('utf8'));
  } catch {
    throw Object.assign(new Error('The request was not JSON.'), { status: 400 });
  }
}

const server = createServer(async (req, res) => {
  const origin = allowedOrigin(req.headers.origin);
  const cors = origin ? { 'Access-Control-Allow-Origin': origin, Vary: 'Origin', 'Access-Control-Allow-Methods': 'GET, PUT, OPTIONS', 'Access-Control-Allow-Headers': 'Content-Type, Authorization' } : {};
  if (req.headers.origin && !origin) return send(res, 403, { error: 'This page may not use the worksharing server.' });
  if (req.method === 'OPTIONS') {
    res.writeHead(204, cors);
    return res.end();
  }
  const [, api, kind, name] = new URL(req.url, 'http://x').pathname.split('/');
  try {
    if (api !== 'api' || !NAME.test(name ?? '')) return send(res, 404, { error: 'Not found. A project name is letters, digits, dashes and underscores.' }, cors);

    if (kind === 'events' && req.method === 'GET') {
      // A stream that says when the central copy changes.
      res.writeHead(200, { 'Content-Type': 'text/event-stream', 'Cache-Control': 'no-store', Connection: 'keep-alive', ...cors });
      res.write(': connected\n\n');
      const set = listeners.get(name) ?? new Set();
      listeners.set(name, set.add(res));
      const beat = setInterval(() => res.write(': still here\n\n'), 25000);
      req.on('close', () => {
        clearInterval(beat);
        set.delete(res);
      });
      return;
    }

    if (kind === 'project' && !allowed(req)) return send(res, 401, { error: 'This server needs its password. Give it in the Worksharing dialog.' }, cors);

    if (kind === 'project' && req.method === 'GET') {
      const central = await read(name);
      return central ? send(res, 200, central, cors) : send(res, 404, { error: `There is no shared project called ${name}.` }, cors);
    }

    if (kind === 'project' && req.method === 'PUT') {
      const { base, project, user } = await body(req);
      if (!project || typeof project !== 'object' || !Array.isArray(project.levels)) return send(res, 400, { error: 'That is not a project.' }, cors);
      const central = await read(name);
      const revision = central?.revision ?? 0;
      // Someone else synchronised first: the sender must take their work in before sending its own.
      if (base !== revision) return send(res, 409, central ?? { revision: 0, project: null }, cors);
      const next = { revision: revision + 1, project, user: String(user ?? 'someone').slice(0, 80), saved: new Date().toISOString() };
      await write(name, next);
      for (const listener of listeners.get(name) ?? []) listener.write(`data: ${JSON.stringify({ revision: next.revision, user: next.user })}\n\n`);
      return send(res, 200, { revision: next.revision }, cors);
    }

    send(res, 405, { error: 'Not supported.' }, cors);
  } catch (err) {
    send(res, err.status ?? 500, { error: err.status ? err.message : 'The server could not do that.' }, cors);
    if (!err.status) console.error(err);
  }
});

server.listen(PORT, HOST, () => {
  console.log(`Worksharing server on http://${HOST}:${PORT}, projects kept in ${DATA}`);
  if (HOST !== '127.0.0.1' && HOST !== 'localhost') console.log(PASSWORD ? 'It is reachable from other machines; projects need the password.' : 'It is reachable from other machines and has no password: set PASSWORD to require one.');
});
