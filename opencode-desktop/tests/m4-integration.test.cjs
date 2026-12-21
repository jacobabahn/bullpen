// M4 init wiring and strict typecheck integration tests.
'use strict';

const { test } = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const cp = require('node:child_process');
const support = require('./m4-support.cjs');

function tempBase() {
  return process.env.M4_TMPDIR || require('node:os').tmpdir();
}

function stage(t, options) {
  const opts = Object.assign({}, options || {});
  if (!opts.nodeModules) opts.nodeModules = support.findNodeModules();
  if (!opts.nodeModules) {
    t.skip('typescript and @opencode/plugin node_modules not found; set M4_NODE_MODULES and run: cd opencode-desktop && node --test tests/m4-integration.test.cjs');
    return null;
  }
  const staged = support.stageGui(opts);
  t.after(() => staged.cleanup());
  return staged;
}

function runSetup(staged, ctx, recorder) {
  const loaded = support.loadStagedInit(staged);
  const half = loaded.initModule.default;
  assert.ok(half && typeof half.setup === 'function', 'init must export a defined window half');
  if (recorder) {
    support.withRecorder(recorder, () => half.setup(ctx));
  } else {
    half.setup(ctx);
  }
  return { loaded, half };
}

function makeTypecheckDir(t, files) {
  const dir = fs.mkdtempSync(path.join(tempBase(), 'm4-typecheck-'));
  t.after(() => fs.rmSync(dir, { recursive: true, force: true }));
  return dir;
}

function writeTypecheckConfig(dir, nodeModules) {
  try {
    fs.symlinkSync(nodeModules, path.join(dir, 'node_modules'), 'dir');
  } catch {
    fs.cpSync(nodeModules, path.join(dir, 'node_modules'), { recursive: true });
  }
  fs.writeFileSync(path.join(dir, 'tsconfig.json'), JSON.stringify({
    extends: '@opencode/plugin/gui-experimental/tsconfig.json',
    compilerOptions: { strict: true, noEmit: true, target: 'ES2021' },
    include: ['./*.ts']
  }, null, 2));
}

function runTsc(t, dir, nodeModules) {
  const tsc = path.join(nodeModules, 'typescript', 'bin', 'tsc');
  const result = cp.spawnSync(process.execPath, [tsc, '--noEmit', '-p', path.join(dir, 'tsconfig.json')], {
    cwd: dir,
    encoding: 'utf8',
    timeout: 60000
  });
  assert.equal(result.status, 0, 'tsc strict typecheck failed:\n' + (result.stdout || '') + (result.stderr || '') + (result.error ? String(result.error) : ''));
}

function typecheckPrerequisites(t) {
  const nodeModules = support.findNodeModules();
  if (!nodeModules) {
    t.skip('typescript and @opencode/plugin node_modules not found; set M4_NODE_MODULES and run: cd opencode-desktop && node --test tests/m4-integration.test.cjs');
    return null;
  }
  const pluginPkgPath = path.join(nodeModules, '@opencode', 'plugin', 'package.json');
  const pluginPkg = JSON.parse(fs.readFileSync(pluginPkgPath, 'utf8'));
  assert.equal(pluginPkg.version, '2.6.6', '@opencode/plugin types must be 2.6.6');
  return nodeModules;
}

test('fake window context editor matches the Text, SetText, Version and signal contract', () => {
  const ctx = support.createFakeWindowContext();
  const editor = ctx.CreateEditor('seed');
  assert.equal(editor.Text(), 'seed');
  assert.equal(editor.Version(), 0);
  const changes = [];
  const connection = editor.Changed.Connect(value => changes.push(value));
  editor.SetText('draft');
  assert.equal(editor.Text(), 'draft');
  assert.equal(editor.Version(), 1);
  assert.deepEqual(changes, ['draft']);
  connection.Disconnect();
  editor.SetText('silent');
  assert.equal(editor.Text(), 'silent');
  assert.deepEqual(changes, ['draft']);
  assert.equal(editor.Version(), 2);
  editor.Focus();
  assert.equal(editor.Focused(), true);
  editor.Blur();
  assert.equal(editor.Focused(), false);
  assert.equal(typeof editor.Submitted.Connect, 'function');
  assert.equal(typeof editor.FocusChanged.Connect, 'function');
});

test('compiled init calls plugin.defineWindow once and exports the window half', (t) => {
  const staged = stage(t);
  if (!staged) return;
  const loaded = support.loadStagedInit(staged);
  assert.equal(loaded.mockPlugin.contract, '1.22');
  assert.equal(loaded.mockPlugin.__state.windows.length, 1, 'defineWindow must be called exactly once on import');
  assert.equal(loaded.mockPlugin.__state.apps.length, 0, 'init must not define an app half');
  const half = loaded.initModule.default;
  assert.strictEqual(half, loaded.mockPlugin.__state.windows[0], 'default export must be the defineWindow half');
  assert.equal(half.kind, 'window');
  assert.equal(typeof half.setup, 'function');
});

test('setup installs shell first and passes the exact shell bridge to chat, review and tools', (t) => {
  const staged = stage(t);
  if (!staged) return;
  const loaded = support.loadStagedInit(staged);
  const half = loaded.initModule.default;
  const ctx = support.createFakeWindowContext({ options: { origin: 'https://box.tail1234.ts.net' } });
  const recorder = support.makeRecorder();
  support.withRecorder(recorder, () => half.setup(ctx));
  const names = recorder.calls.map(call => call.name);
  assert.deepEqual(names, ['shell', 'chat', 'review', 'tools'], 'install order must be shell, chat, review, tools');
  for (const call of recorder.calls) {
    assert.strictEqual(call.ctx, ctx, call.name + ' must receive the setup context');
    assert.strictEqual(call.bridge, recorder.bridge, call.name + ' must receive the exact shell bridge');
    assert.ok(call.bridge && typeof call.bridge === 'object', call.name + ' bridge must be defined');
  }
});

test('setup runs shell again with fresh bridge state for each window', (t) => {
  const staged = stage(t);
  if (!staged) return;
  const loaded = support.loadStagedInit(staged);
  const half = loaded.initModule.default;
  const recorder = support.makeRecorder();
  const ctxOne = support.createFakeWindowContext();
  const ctxTwo = support.createFakeWindowContext();
  support.withRecorder(recorder, () => half.setup(ctxOne));
  support.withRecorder(recorder, () => half.setup(ctxTwo));
  assert.deepEqual(recorder.calls.map(call => call.name), ['shell', 'chat', 'review', 'tools', 'shell', 'chat', 'review', 'tools']);
  const first = recorder.calls.slice(0, 4);
  const second = recorder.calls.slice(4);
  const bridgeOne = first[0].bridge;
  const bridgeTwo = second[0].bridge;
  assert.notStrictEqual(bridgeOne, bridgeTwo, 'each setup should install shell and use its returned bridge');
  for (const call of first) {
    assert.strictEqual(call.ctx, ctxOne);
    assert.strictEqual(call.bridge, bridgeOne);
  }
  for (const call of second) {
    assert.strictEqual(call.ctx, ctxTwo);
    assert.strictEqual(call.bridge, bridgeTwo);
  }
});

test('errors thrown by shell, chat, review or tools propagate out of setup', (t) => {
  const staged = stage(t);
  if (!staged) return;
  const loaded = support.loadStagedInit(staged);
  const half = loaded.initModule.default;
  const expectedPrefixes = {
    shell: ['shell'],
    chat: ['shell', 'chat'],
    review: ['shell', 'chat', 'review'],
    tools: ['shell', 'chat', 'review', 'tools']
  };
  for (const name of ['shell', 'chat', 'review', 'tools']) {
    const recorder = support.makeRecorder({ failOn: name });
    const ctx = support.createFakeWindowContext();
    assert.throws(
      () => support.withRecorder(recorder, () => half.setup(ctx)),
      error => error instanceof Error && error.message.includes(name + ' double failure')
    );
    assert.deepEqual(recorder.calls.map(call => call.name), expectedPrefixes[name], 'calls before ' + name + ' failure');
  }
  const custom = new Error('custom feature failure');
  const recorder = support.makeRecorder({ failOn: 'chat', failError: custom });
  let caught = null;
  try {
    support.withRecorder(recorder, () => half.setup(support.createFakeWindowContext()));
  } catch (error) {
    caught = error;
  }
  assert.strictEqual(caught, custom, 'the exact feature error must surface unchanged');
});

test('an undefined shell bridge surfaces as an error from the first feature double instead of passing silently', (t) => {
  const staged = stage(t);
  if (!staged) return;
  const loaded = support.loadStagedInit(staged);
  const half = loaded.initModule.default;
  const recorder = support.makeRecorder({ forceUndefinedBridge: true });
  const ctx = support.createFakeWindowContext();
  assert.throws(
    () => support.withRecorder(recorder, () => half.setup(ctx)),
    /chat received missing bridge/
  );
  assert.deepEqual(recorder.calls.map(call => call.name), ['shell', 'chat']);
});

test('shared.ts strict typechecks against @opencode/plugin 2.6.6 GUI types', (t) => {
  const nodeModules = typecheckPrerequisites(t);
  if (!nodeModules) return;
  const shared = support.findSharedSource();
  if (!shared) {
    t.skip('shared.ts not found in gui/; set M4_SHARED_TS=<path> and M4_NODE_MODULES=<node_modules> and run: cd opencode-desktop && node --test tests/m4-integration.test.cjs');
    return;
  }
  const dir = makeTypecheckDir(t, ['shared.ts']);
  writeTypecheckConfig(dir, nodeModules);
  fs.copyFileSync(shared, path.join(dir, 'shared.ts'));
  fs.writeFileSync(path.join(dir, 'tsconfig.json'), JSON.stringify({
    extends: '@opencode/plugin/gui-experimental/tsconfig.json',
    compilerOptions: { strict: true, noEmit: true, target: 'ES2021' },
    include: ['./shared.ts']
  }, null, 2));
  runTsc(t, dir, nodeModules);
});

test('init.ts and shared.ts strict typecheck with typed shell, chat, review and tools doubles', (t) => {
  const nodeModules = typecheckPrerequisites(t);
  if (!nodeModules) return;
  const shared = support.findSharedSource();
  if (!shared) {
    t.skip('shared.ts not found in gui/; set M4_SHARED_TS=<path> and M4_NODE_MODULES=<node_modules>');
    return;
  }
  const dir = makeTypecheckDir(t, ['init.ts', 'shared.ts']);
  writeTypecheckConfig(dir, nodeModules);
  fs.copyFileSync(shared, path.join(dir, 'shared.ts'));
  fs.copyFileSync(path.join(support.GUI_DIR, 'init.ts'), path.join(dir, 'init.ts'));
  const doubles = {
    'shell.ts': [
      'import type { Bridge } from "./shared"',
      'export function installShell(ctx: WindowContext): Bridge {',
      '  void ctx',
      '  throw new Error("typecheck double")',
      '}',
      ''
    ].join('\n'),
    'chat.ts': [
      'import type { Bridge } from "./shared"',
      'export function installChat(ctx: WindowContext, bridge: Bridge): void { void ctx; void bridge; throw new Error("typecheck double") }',
      ''
    ].join('\n'),
    'review.ts': [
      'import type { Bridge } from "./shared"',
      'export function installReview(ctx: WindowContext, bridge: Bridge): void { void ctx; void bridge; throw new Error("typecheck double") }',
      ''
    ].join('\n'),
    'tools.ts': [
      'import type { Bridge } from "./shared"',
      'export function installTools(ctx: WindowContext, bridge: Bridge): void { void ctx; void bridge; throw new Error("typecheck double") }',
      ''
    ].join('\n')
  };
  for (const name of Object.keys(doubles)) {
    fs.writeFileSync(path.join(dir, name), doubles[name]);
  }
  runTsc(t, dir, nodeModules);
});

test('real sibling modules smoke harness runs when substantive modules are present', (t) => {
  const nodeModules = support.findNodeModules();
  if (!nodeModules) {
    t.skip('typescript and @opencode/plugin node_modules not found; set M4_NODE_MODULES and run: cd opencode-desktop && node --test tests/m4-integration.test.cjs');
    return;
  }
  const candidates = process.env.M4_REAL_GUI_DIR ? [process.env.M4_REAL_GUI_DIR] : [support.GUI_DIR];
  const sharedSource = support.findSharedSource();
  const statuses = candidates.map(dir => ({ dir, status: support.checkRealModules(dir, sharedSource) }));
  const ready = statuses.find(item => item.status.ready);
  if (!ready) {
    const detail = statuses.map(item =>
      'missing: ' + (item.status.missing.join(', ') || 'none') +
      '; placeholder stubs: ' + (item.status.placeholders.join(', ') || 'none') +
      '; unresolved local imports: ' + ((item.status.unresolved || []).join(', ') || 'none')
    ).join(' | ');
    t.skip('no candidate directory has substantive modules (' + detail + '); stage the four milestones into a temp dir and rerun with M4_REAL_GUI_DIR=<gui dir>');
    return;
  }
  const harness = support.runRealModuleHarness(ready.dir, {
    nodeModules,
    sharedSource,
    options: { origin: 'https://box.tail1234.ts.net' }
  });
  t.after(() => harness.cleanup());
  assert.equal(harness.loaded.mockPlugin.__state.windows.length, 1, 'real init must call defineWindow once');
  assert.strictEqual(harness.loaded.initModule.default, harness.loaded.mockPlugin.__state.windows[0]);
});
