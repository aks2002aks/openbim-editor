# Contributing to OpenBIM Editor

Thank you for helping. This page says how to get a change in.

## The rule for `main`

`main` is protected. Nobody pushes to it directly, the maintainer included:

1. Fork the repository, or make a branch if you have write access.
2. Make your change and open a pull request against `main`.
3. A maintainer reviews it. A pull request is merged only after an approving review.

## Getting set up

```bash
npm install
```

```bash
npm run dev
```

Rust is only needed if you change anything under `core/`. Then you need the `wasm32-unknown-unknown` target and `wasm-bindgen-cli` 0.2.118.

## Where a change goes

- **Modelling logic** (what an element is, how it is edited, its geometry, export) goes in `core/bim-core`, in Rust, with a test beside it.
- **What is on screen** (ribbon, panels, dialogs, painting the views) goes in `src/`, in TypeScript.
- If you change the core, run `npm run build:core` and commit the rebuilt `core/pkg*` folders with your change, so the editor still runs for people without Rust.

## Before you open a pull request

```bash
npm run typecheck
```

```bash
npm test
```

```bash
npm run build
```

and, if you touched `core/`:

```bash
npm run build:core
```

All of these must pass.

## What makes a pull request easy to merge

- One subject per pull request. Small is good.
- Say what changed and how you checked it. For anything visible, add a screenshot.
- New behaviour in the core comes with a test.
- Update [ROADMAP.md](ROADMAP.md) if you finish, start or limit a feature listed there.
- Units are metres inside the model. Words on screen are plain English.

## Originality

This is original software. Do not copy code, icons, artwork or text from Autodesk products or any other proprietary program, and do not contribute anything obtained by breaking a licence. Describing how a file format behaves, from your own observation of files you are allowed to use, is fine.

## Reporting bugs and asking for features

Use the issue templates. For a bug, say what you did, what you expected and what happened, and attach a small file that shows it if you can share one.

## Licence of contributions

By opening a pull request you agree that your contribution is licensed under [Apache-2.0](LICENSE), the licence of the project.
