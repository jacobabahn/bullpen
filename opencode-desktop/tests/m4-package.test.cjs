// M4 package metadata and static checks.
'use strict';

const { test } = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const support = require('./m4-support.cjs');

const guiDir = support.GUI_DIR;
function sourceGuiDir() {
  return process.env.M4_REAL_GUI_DIR || guiDir;
}
const privileged = [
  'server-write', 'server-rpc', 'process', 'workspace-write', 'terminal', 'secrets', 'windows'
];

function guiSources() {
  const dir = sourceGuiDir();
  assert.ok(fs.existsSync(dir), 'missing gui source directory');
  const names = fs.readdirSync(dir).filter(name => name.endsWith('.ts')).sort();
  assert.ok(names.includes('init.ts'), 'missing gui init.ts');
  return names.map(name => ({
    name,
    full: path.join(dir, name),
    text: fs.readFileSync(path.join(dir, name), 'utf8')
  }));
}

test('plugin.toml declares bullpen-desktop for contract 1.22 with init.ts and only network and embeds', () => {
  const tomlPath = path.join(guiDir, 'plugin.toml');
  assert.ok(fs.existsSync(tomlPath), 'missing opencode-desktop/gui/plugin.toml');
  const manifest = support.parseTomlSubset(fs.readFileSync(tomlPath, 'utf8'));
  assert.equal(manifest.id, 'bullpen-desktop', 'plugin.toml id');
  assert.equal(manifest.name, 'Bullpen', 'plugin.toml name');
  assert.equal(manifest.version, '0.0.1', 'plugin.toml version');
  assert.equal(manifest.contract, '1.22', 'plugin.toml contract');
  assert.equal(manifest.entry, 'init.ts', 'plugin.toml entry');
  assert.ok(Array.isArray(manifest.capabilities), 'plugin.toml capabilities must be an array');
  const sorted = [...manifest.capabilities].sort();
  assert.deepEqual(sorted, ['embeds', 'network'], 'plugin.toml capabilities must be exactly network and embeds');
  for (const capability of privileged) {
    assert.ok(!manifest.capabilities.includes(capability), 'plugin.toml must not request ' + capability);
  }
  assert.equal(manifest.app, undefined, 'plugin.toml must not declare an app half');
  const entryPath = path.join(guiDir, manifest.entry);
  assert.ok(fs.existsSync(entryPath), 'plugin entry does not exist: ' + manifest.entry);
});

test('parseTomlSubset accepts trailing commas in arrays without adding empty items', () => {
  const parsed = support.parseTomlSubset('id = "x"\ncapabilities = [\n  "network",\n  "embeds",\n]\n');
  assert.equal(parsed.id, 'x');
  assert.deepEqual(parsed.capabilities, ['network', 'embeds']);
  const single = support.parseTomlSubset('capabilities = ["network", "embeds",]\n');
  assert.deepEqual(single.capabilities, ['network', 'embeds']);
});

test('scanJs inspects template literal expressions for banned calls', () => {
  const scanned = support.scanJs('const value = `before ${require("fs").readFileSync("x")} after`');
  assert.match(scanned.masked, /\brequire\s*\(/);
  assert.match(scanned.nocomments, /require\("fs"\)/);
  const nested = support.scanJs('const value = `a ${`b ${document.title}`} c`');
  assert.match(nested.masked, /\bdocument\s*\./);
});

test('gui TypeScript uses no #private fields and no static blocks', () => {
  for (const file of guiSources()) {
    const masked = support.scanJs(file.text).masked;
    assert.doesNotMatch(masked, /#[A-Za-z_$][A-Za-z0-9_$]*/, file.name + ' contains a #private identifier');
    assert.doesNotMatch(masked, /\bstatic\s*\{/, file.name + ' contains a static block');
  }
});

test('gui TypeScript does not use Node APIs, DOM globals, React or raw fetch', () => {
  const bannedPatterns = [
    [/\brequire\s*\(/, 'require call'],
    [/\bimport\s*\(/, 'dynamic import'],
    [/\bdocument\s*\./, 'document global'],
    [/\bwindow\s*\./, 'window global'],
    [/\bnavigator\s*\./, 'navigator global'],
    [/\bReact\b/, 'React identifier'],
    [/\bfetch\s*\(/, 'raw fetch call'],
    [/\bXMLHttpRequest\b/, 'XMLHttpRequest'],
    [/\bnew\s+WebSocket\b/, 'WebSocket constructor'],
    [/\bnode:[A-Za-z]/, 'node: module specifier']
  ];
  for (const file of guiSources()) {
    const scanned = support.scanJs(file.text);
    for (const [pattern, label] of bannedPatterns) {
      assert.doesNotMatch(scanned.masked, pattern, file.name + ' uses ' + label);
      if (label.includes('node:')) {
        assert.doesNotMatch(scanned.nocomments, pattern, file.name + ' uses ' + label);
      }
    }
    for (const item of support.parseImports(scanned.nocomments)) {
      const spec = item.specifier;
      const base = spec.startsWith('node:') ? spec.slice(5).split('/')[0] : spec.split('/')[0];
      assert.ok(!spec.startsWith('node:'), file.name + ' imports ' + spec);
      assert.ok(!support.BUILTIN_NODE_MODULES.has(base), file.name + ' imports Node API ' + spec);
      assert.ok(spec !== 'react' && !spec.startsWith('react/'), file.name + ' imports ' + spec);
      assert.ok(spec !== 'react-dom' && !spec.startsWith('react-dom/'), file.name + ' imports ' + spec);
    }
  }
});

function milestoneOf(name) {
  if (name === 'shared.ts') return 'shared';
  if (name === 'init.ts') return 'M4';
  if (/^shell(?:-.*)?\.ts$/.test(name)) return 'M1';
  if (/^chat(?:-.*)?\.ts$/.test(name)) return 'M2';
  if (/^(?:review|tools)(?:-.*)?\.ts$/.test(name)) return 'M3';
  return 'other:' + name.replace(/\.ts$/, '');
}

test('gui imports respect milestone boundaries, type-only shared imports and known local files', () => {
  const sources = guiSources();
  const knownEntries = new Set(['shell', 'chat', 'review', 'tools']);
  const existingStems = new Set(sources.map(file => file.name.replace(/\.ts$/, '')));
  const targetStems = new Set([...existingStems, ...knownEntries, 'shared', 'init']);
  for (const file of sources) {
    const sourceMilestone = milestoneOf(file.name);
    const sourceStem = file.name.replace(/\.ts$/, '');
    const initEntries = new Set();
    const scanned = support.scanJs(file.text);
    for (const item of support.parseImports(scanned.nocomments)) {
      const spec = item.specifier;
      if (spec.startsWith('.')) {
        assert.ok(spec.startsWith('./'), file.name + ' has non-local relative import ' + spec);
        assert.ok(!spec.includes('..'), file.name + ' imports outside gui: ' + spec);
        const base = spec.slice(2).replace(/\.(ts|tsx|js|jsx)$/, '');
        assert.ok(base.length > 0, file.name + ' has empty relative import ' + spec);
        assert.ok(!base.includes('/'), file.name + ' has directory relative import ' + spec);
        if (base === sourceStem) continue;
        assert.ok(targetStems.has(base), file.name + ' imports unknown local module ' + spec);
        if (sourceMilestone === 'shared' && !item.typeOnly) {
          assert.fail('shared.ts must not import runtime local module ' + spec);
        }
        if (base === 'shared') {
          assert.ok(item.typeOnly, file.name + ' must import ./shared as a type-only import');
          continue;
        }
        if (file.name === 'init.ts') {
          assert.ok(knownEntries.has(base), 'init.ts must import only ./shell, ./chat, ./review and ./tools plus type-only ./shared; got ' + spec);
          initEntries.add(base);
          continue;
        }
        const targetMilestone = milestoneOf(base + '.ts');
        if (item.typeOnly) {
          assert.ok(existingStems.has(base), file.name + ' type-only cross-milestone import target must exist: ' + spec);
        } else {
          assert.equal(targetMilestone, sourceMilestone, file.name + ' must not import across milestones: ' + spec);
        }
      } else if (spec.startsWith('/')) {
        assert.fail(file.name + ' imports absolute path ' + spec);
      } else {
        if (sourceMilestone === 'shared' && !item.typeOnly) {
          assert.fail('shared.ts must not import runtime host module ' + spec);
        }
        assert.ok(support.HOST_MODULES.has(spec), file.name + ' imports disallowed module ' + spec);
      }
    }
    if (file.name === 'init.ts') {
      assert.deepEqual(
        [...initEntries].sort(),
        [...knownEntries].sort(),
        'init.ts must import exactly the four entry files shell, chat, review and tools'
      );
    }
  }
});

test('every gui file stays under 2 MiB', () => {
  const dir = sourceGuiDir();
  assert.ok(fs.existsSync(dir), 'missing gui source directory');
  const files = support.listFilesRecursive(dir);
  assert.ok(files.length > 0, 'gui directory has no files');
  for (const file of files) {
    const size = fs.statSync(file).size;
    assert.ok(size < 2 * 1024 * 1024, path.relative(dir, file) + ' is ' + size + ' bytes, over 2 MiB');
  }
});

test('opencode-desktop package.json is private, testable, pinned to @opencode/plugin 2.6.6 and has no runtime deps', () => {
  const pkgPath = path.join(support.DESKTOP_DIR, 'package.json');
  assert.ok(fs.existsSync(pkgPath), 'missing opencode-desktop/package.json');
  const pkg = JSON.parse(fs.readFileSync(pkgPath, 'utf8'));
  assert.equal(pkg.private, true, 'package.json private must be true');
  assert.equal(typeof pkg.scripts, 'object', 'package.json needs scripts');
  assert.equal(typeof pkg.scripts.test, 'string', 'package.json needs scripts.test');
  assert.match(pkg.scripts.test, /\bnode\s+--test\b/, 'scripts.test should run node --test');
  assert.equal(typeof pkg.scripts.typecheck, 'string', 'package.json needs scripts.typecheck');
  assert.match(pkg.scripts.typecheck, /\btsc\b/, 'scripts.typecheck should run tsc');
  assert.match(pkg.scripts.typecheck, /gui\/tsconfig\.json/, 'scripts.typecheck should target gui/tsconfig.json');
  for (const field of ['dependencies', 'optionalDependencies', 'peerDependencies', 'bundledDependencies', 'bundleDependencies']) {
    const value = pkg[field];
    const empty = value === undefined || (value && typeof value === 'object' && Object.keys(value).length === 0);
    assert.ok(empty, 'package.json must not declare runtime/build ' + field);
  }
  assert.equal(typeof pkg.devDependencies, 'object', 'package.json needs devDependencies');
  assert.equal(pkg.devDependencies['@opencode/plugin'], '2.6.6', '@opencode/plugin must be pinned to 2.6.6 in devDependencies');
  assert.equal(typeof pkg.devDependencies.typescript, 'string', 'typescript must be a devDependency');
  assert.ok(pkg.devDependencies.typescript.trim().length > 0, 'typescript devDependency must have a version');
  if (Object.prototype.hasOwnProperty.call(pkg.devDependencies, '@types/node')) {
    assert.equal(typeof pkg.devDependencies['@types/node'], 'string', '@types/node devDependency must have a version');
    assert.ok(pkg.devDependencies['@types/node'].trim().length > 0, '@types/node devDependency must not be empty');
  }
});

test('package-lock.json and .gitignore match the package metadata', () => {
  const lockPath = path.join(support.DESKTOP_DIR, 'package-lock.json');
  assert.ok(fs.existsSync(lockPath), 'missing opencode-desktop/package-lock.json');
  const lock = JSON.parse(fs.readFileSync(lockPath, 'utf8'));
  assert.equal(lock.lockfileVersion, 3, 'package-lock must be lockfileVersion 3');
  assert.ok(lock.packages && lock.packages[''], 'package-lock must have a root package entry');
  const pkg = JSON.parse(fs.readFileSync(path.join(support.DESKTOP_DIR, 'package.json'), 'utf8'));
  const root = lock.packages[''];
  assert.equal(root.name, pkg.name, 'lockfile root name must match package.json');
  assert.equal(root.version, pkg.version, 'lockfile root version must match package.json');
  assert.deepEqual(root.devDependencies, pkg.devDependencies, 'lockfile root devDependencies must match package.json');
  assert.equal(lock.packages['node_modules/@opencode/plugin']?.version, '2.6.6', 'lockfile must pin @opencode/plugin 2.6.6');
  assert.equal(lock.packages['node_modules/typescript']?.version, '5.9.3', 'lockfile must pin typescript 5.9.3');
  const ignore = fs.readFileSync(path.join(support.DESKTOP_DIR, '.gitignore'), 'utf8');
  assert.match(ignore, /(?:^|\n)node_modules\/?(?:\n|$)/, '.gitignore must ignore node_modules');
});

test('gui tsconfig extends the contract 1.22 gui-experimental config and keeps strict mode', () => {
  const tsconfigPath = path.join(guiDir, 'tsconfig.json');
  assert.ok(fs.existsSync(tsconfigPath), 'missing opencode-desktop/gui/tsconfig.json');
  const raw = fs.readFileSync(tsconfigPath, 'utf8');
  let config;
  try {
    config = JSON.parse(raw);
  } catch {
    config = JSON.parse(support.scanJs(raw).nocomments);
  }
  assert.equal(config.extends, '@opencode/plugin/gui-experimental/tsconfig.json', 'tsconfig must extend gui-experimental');
  const options = config.compilerOptions || {};
  assert.notEqual(options.strict, false, 'tsconfig must not disable strict');
  if (options.target !== undefined) {
    assert.equal(String(options.target).toLowerCase(), 'es2021', 'tsconfig target must be ES2021');
  }
  if (options.noEmit !== undefined) {
    assert.equal(options.noEmit, true, 'gui tsconfig should not emit');
  }
});
