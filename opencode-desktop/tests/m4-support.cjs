// Shared helpers for M4 packaging and init wiring tests.
'use strict';

const fs = require('node:fs');
const path = require('node:path');
const os = require('node:os');

const DESKTOP_DIR = path.resolve(__dirname, '..');
const GUI_DIR = path.join(DESKTOP_DIR, 'gui');
const MILESTONE_MODULES = ['shell', 'chat', 'review', 'tools'];
const HOST_MODULES = new Set(['@opencode/plugin', '@opencode/ui', '@rune/signal']);
const BUILTIN_NODE_MODULES = new Set([
  'assert', 'async_hooks', 'buffer', 'child_process', 'cluster', 'console', 'constants',
  'crypto', 'dgram', 'diagnostics_channel', 'dns', 'domain', 'events', 'fs', 'http',
  'http2', 'https', 'inspector', 'module', 'net', 'os', 'path', 'perf_hooks', 'process',
  'punycode', 'querystring', 'readline', 'repl', 'stream', 'string_decoder', 'sys',
  'timers', 'tls', 'trace_events', 'tty', 'url', 'util', 'v8', 'vm', 'wasi',
  'worker_threads', 'zlib'
]);
const CONTRIBUTION_METHODS = [
  'AddCommand', 'AddPanel', 'AddSetting', 'AddSettingsPage', 'AddMenuItem',
  'AddLinkHandler', 'AddTitlebarItem', 'AddComposerPill', 'AddCodeBlock',
  'AddCodeBlockAction', 'AddSlot', 'AddTheme', 'AddFileViewer', 'AddServerSource',
  'AddDialog', 'AddPopover', 'AddMcpTool', 'AddWindow', 'AddMentionProvider'
];

function isIdentifierStart(ch) {
  return (ch >= 'A' && ch <= 'Z') || (ch >= 'a' && ch <= 'z') || ch === '_' || ch === '$';
}

function isIdentifierPart(ch) {
  return isIdentifierStart(ch) || (ch >= '0' && ch <= '9');
}

function scanJs(source) {
  let nocomments = '';
  let masked = '';
  let i = 0;
  let last = '';
  const n = source.length;
  const regexKeywords = new Set([
    'return', 'typeof', 'case', 'in', 'of', 'new', 'delete', 'void', 'throw',
    'else', 'do', 'yield', 'await'
  ]);
  const regexChars = '([{,;:=!&|?+-*%^~<>';
  function regexAllowed() {
    if (last === '') return true;
    if (regexChars.includes(last)) return true;
    return regexKeywords.has(last);
  }
  while (i < n) {
    const ch = source[i];
    const next = source[i + 1];
    if (ch === '/' && next === '/') {
      i += 2;
      while (i < n && source[i] !== '\n' && source[i] !== '\r') i += 1;
      continue;
    }
    if (ch === '/' && next === '*') {
      i += 2;
      while (i < n && !(source[i] === '*' && source[i + 1] === '/')) {
        if (source[i] === '\n' || source[i] === '\r') {
          nocomments += source[i];
          masked += source[i];
        }
        i += 1;
      }
      i += 2;
      continue;
    }
    if (ch === '"' || ch === "'") {
      const quote = ch;
      nocomments += ch;
      masked += ch;
      i += 1;
      while (i < n) {
        const c = source[i];
        nocomments += c;
        if (c === '\\') {
          if (i + 1 < n) {
            nocomments += source[i + 1];
            i += 2;
            continue;
          }
          i += 1;
          break;
        }
        if (c === quote) {
          i += 1;
          break;
        }
        if (c === '\n' || c === '\r') masked += c;
        i += 1;
      }
      masked += quote;
      last = 'value';
      continue;
    }
    if (ch === '`') {
      nocomments += ch;
      masked += ch;
      i += 1;
      while (i < n) {
        const c = source[i];
        nocomments += c;
        if (c === '\\') {
          if (i + 1 < n) {
            nocomments += source[i + 1];
            if (source[i + 1] === '\n' || source[i + 1] === '\r') masked += source[i + 1];
            i += 2;
            continue;
          }
          i += 1;
          break;
        }
        if (c === '`') {
          i += 1;
          masked += '`';
          break;
        }
        if (c === '\n' || c === '\r') masked += c;
        i += 1;
      }
      last = 'value';
      continue;
    }
    if (ch === '/' && regexAllowed()) {
      nocomments += '/';
      masked += '/';
      i += 1;
      let inClass = false;
      while (i < n) {
        const c = source[i];
        nocomments += c;
        if (c === '\\') {
          if (i + 1 < n) {
            nocomments += source[i + 1];
            masked += ' ';
            i += 2;
            continue;
          }
          i += 1;
          break;
        }
        if (c === '[') inClass = true;
        else if (c === ']') inClass = false;
        if (c === '/' && !inClass) {
          i += 1;
          masked += '/';
          break;
        }
        if (c === '\n' || c === '\r') {
          masked += c;
          i += 1;
          break;
        }
        masked += ' ';
        i += 1;
      }
      while (i < n && ((source[i] >= 'a' && source[i] <= 'z') || (source[i] >= 'A' && source[i] <= 'Z'))) {
        nocomments += source[i];
        masked += source[i];
        i += 1;
      }
      last = 'value';
      continue;
    }
    if (isIdentifierStart(ch)) {
      let j = i + 1;
      while (j < n && isIdentifierPart(source[j])) j += 1;
      const word = source.slice(i, j);
      nocomments += word;
      masked += word;
      i = j;
      last = regexKeywords.has(word) ? word : 'value';
      continue;
    }
    if (ch >= '0' && ch <= '9') {
      let j = i + 1;
      while (j < n && (isIdentifierPart(source[j]) || source[j] === '.')) j += 1;
      const word = source.slice(i, j);
      nocomments += word;
      masked += word;
      i = j;
      last = 'value';
      continue;
    }
    if ((ch === '+' || ch === '-') && next === ch) {
      nocomments += ch + ch;
      masked += ch + ch;
      i += 2;
      last = 'value';
      continue;
    }
    nocomments += ch;
    masked += ch;
    i += 1;
    if (!/\s/.test(ch)) last = ch;
  }
  return { nocomments, masked };
}

function clauseIsTypeOnly(clause, typePrefix) {
  if (typePrefix) return true;
  const raw = clause.trim();
  if (/^type\s+/.test(raw)) return true;
  if (raw.startsWith('{') && raw.endsWith('}')) {
    const inner = raw.slice(1, -1).trim();
    if (!inner) return false;
    return inner.split(',').map(part => part.trim()).filter(Boolean).every(part => /^type\s+/.test(part));
  }
  return false;
}

function parseImports(text) {
  const imports = [];
  const fromRe = /\bimport\s+(type\s+)?([A-Za-z0-9_$*{},\s]+?)\s+from\s+['"]([^'"]+)['"]/g;
  let match = fromRe.exec(text);
  while (match) {
    imports.push({
      kind: 'import',
      specifier: match[3],
      typeOnly: clauseIsTypeOnly(match[2], Boolean(match[1]))
    });
    match = fromRe.exec(text);
  }
  const sideRe = /\bimport\s+['"]([^'"]+)['"]/g;
  match = sideRe.exec(text);
  while (match) {
    imports.push({ kind: 'side-effect', specifier: match[1], typeOnly: false });
    match = sideRe.exec(text);
  }
  const exportRe = /\bexport\s+(type\s+)?([A-Za-z0-9_$*{},\s]+?)\s+from\s+['"]([^'"]+)['"]/g;
  match = exportRe.exec(text);
  while (match) {
    imports.push({
      kind: 'export',
      specifier: match[3],
      typeOnly: clauseIsTypeOnly(match[2], Boolean(match[1]))
    });
    match = exportRe.exec(text);
  }
  const dynamicRe = /\bimport\s*\(\s*['"]([^'"]+)['"]\s*\)/g;
  match = dynamicRe.exec(text);
  while (match) {
    imports.push({ kind: 'dynamic', specifier: match[1], typeOnly: false });
    match = dynamicRe.exec(text);
  }
  const requireRe = /\brequire\s*\(\s*['"]([^'"]+)['"]\s*\)/g;
  match = requireRe.exec(text);
  while (match) {
    imports.push({ kind: 'require', specifier: match[1], typeOnly: false });
    match = requireRe.exec(text);
  }
  return imports;
}

function stripTomlComment(line) {
  let out = '';
  let inString = false;
  let quote = '';
  let escaped = false;
  for (let i = 0; i < line.length; i += 1) {
    const ch = line[i];
    if (inString) {
      out += ch;
      if (escaped) {
        escaped = false;
      } else if (ch === '\\' && quote === '"') {
        escaped = true;
      } else if (ch === quote) {
        inString = false;
      }
    } else if (ch === '#') {
      break;
    } else if (ch === '"' || ch === "'") {
      inString = true;
      quote = ch;
      out += ch;
    } else {
      out += ch;
    }
  }
  return out;
}

function splitTomlItems(raw) {
  const items = [];
  let current = '';
  let inString = false;
  let quote = '';
  let escaped = false;
  let depth = 0;
  for (let i = 0; i < raw.length; i += 1) {
    const ch = raw[i];
    if (inString) {
      current += ch;
      if (escaped) {
        escaped = false;
      } else if (ch === '\\' && quote === '"') {
        escaped = true;
      } else if (ch === quote) {
        inString = false;
      }
      continue;
    }
    if (ch === '"' || ch === "'") {
      inString = true;
      quote = ch;
      current += ch;
      continue;
    }
    if (ch === '[') depth += 1;
    if (ch === ']') depth -= 1;
    if (ch === ',' && depth === 0) {
      items.push(current);
      current = '';
      continue;
    }
    current += ch;
  }
  if (current.trim()) items.push(current);
  return items;
}

function parseTomlValue(raw) {
  const value = raw.trim();
  if (value.startsWith('"') && value.endsWith('"')) {
    try {
      return JSON.parse(value);
    } catch {
      return value.slice(1, -1);
    }
  }
  if (value.startsWith("'") && value.endsWith("'")) return value.slice(1, -1);
  if (value.startsWith('[') && value.endsWith(']')) {
    const inner = value.slice(1, -1);
    return splitTomlItems(inner).map(parseTomlValue);
  }
  if (value === 'true') return true;
  if (value === 'false') return false;
  if (/^[+-]?\d+$/.test(value)) return Number(value);
  if (/^[+-]?\d+\.\d+$/.test(value)) return Number(value);
  return value;
}

function parseTomlSubset(text) {
  const result = {};
  const lines = text.split(/\r?\n/);
  let table = '';
  for (let i = 0; i < lines.length; i += 1) {
    let line = stripTomlComment(lines[i]).trim();
    if (!line) continue;
    const header = line.match(/^\[([^\]]+)\]$/);
    if (header) {
      table = header[1].trim();
      continue;
    }
    const eq = line.indexOf('=');
    if (eq < 0) continue;
    const key = line.slice(0, eq).trim();
    let rawValue = line.slice(eq + 1).trim();
    if (rawValue.startsWith('[')) {
      let balance = 0;
      let inString = false;
      let quote = '';
      let escaped = false;
      const countBrackets = chunk => {
        for (const ch of chunk) {
          if (inString) {
            if (escaped) escaped = false;
            else if (ch === '\\' && quote === '"') escaped = true;
            else if (ch === quote) inString = false;
          } else if (ch === '"' || ch === "'") {
            inString = true;
            quote = ch;
          } else if (ch === '[') {
            balance += 1;
          } else if (ch === ']') {
            balance -= 1;
          }
        }
      };
      countBrackets(rawValue);
      while (balance > 0 && i + 1 < lines.length) {
        i += 1;
        line = stripTomlComment(lines[i]).trim();
        rawValue += ' ' + line;
        countBrackets(line);
      }
    }
    if (table) continue;
    result[key] = parseTomlValue(rawValue);
  }
  return result;
}

function findNodeModules() {
  const candidates = [
    process.env.M4_NODE_MODULES,
    path.join(DESKTOP_DIR, 'node_modules')
  ].filter(Boolean);
  for (const dir of candidates) {
    if (fs.existsSync(path.join(dir, 'typescript', 'package.json')) &&
        fs.existsSync(path.join(dir, '@opencode', 'plugin', 'package.json'))) {
      return dir;
    }
  }
  return null;
}

function findSharedSource() {
  const candidates = [
    process.env.M4_SHARED_TS,
    path.join(GUI_DIR, 'shared.ts')
  ].filter(Boolean);
  for (const candidate of candidates) {
    if (fs.existsSync(candidate)) return candidate;
  }
  return null;
}

function isPlaceholderStub(text) {
  const cleaned = scanJs(text).masked;
  const lines = cleaned.split(/\r?\n/).map(line => line.trim()).filter(Boolean);
  if (text.length < 200) return true;
  if (lines.length <= 6) return true;
  if (/void\s+ctx\s*;\s*void\s+bridge/.test(cleaned)) return true;
  return false;
}

function listFilesRecursive(dir) {
  const out = [];
  const entries = fs.readdirSync(dir, { withFileTypes: true }).sort((a, b) => a.name.localeCompare(b.name));
  for (const entry of entries) {
    const full = path.join(dir, entry.name);
    if (entry.isDirectory()) out.push(...listFilesRecursive(full));
    else if (entry.isFile()) out.push(full);
  }
  return out;
}

function checkRealModules(guiDir, sharedSource) {
  const missing = [];
  const placeholders = [];
  const required = ['init.ts', ...MILESTONE_MODULES.map(name => name + '.ts')];
  for (const file of required) {
    const full = path.join(guiDir, file);
    if (!fs.existsSync(full)) {
      missing.push(file);
      continue;
    }
    const text = fs.readFileSync(full, 'utf8');
    if (file !== 'init.ts' && isPlaceholderStub(text)) placeholders.push(file);
  }
  const ownShared = path.join(guiDir, 'shared.ts');
  const shared = fs.existsSync(ownShared) ? ownShared : sharedSource;
  if (!shared || !fs.existsSync(shared)) missing.push('shared.ts');
  return {
    ready: missing.length === 0 && placeholders.length === 0,
    missing,
    placeholders,
    message: 'real sibling modules are not ready in ' + guiDir +
      ' (missing: ' + (missing.join(', ') || 'none') +
      '; placeholder stubs: ' + (placeholders.join(', ') || 'none') +
      '); point M4_REAL_GUI_DIR at a directory with substantive shell/chat/review/tools modules'
  };
}

function makeSignal() {
  const listeners = new Set();
  let version = 0;
  function connect(fn, once) {
    const entry = { fn, once, conn: null };
    const conn = {
      Connected: true,
      Disconnect() {
        if (!conn.Connected) return;
        conn.Connected = false;
        listeners.delete(entry);
      }
    };
    entry.conn = conn;
    listeners.add(entry);
    return conn;
  }
  return {
    Connect(fn) { return connect(fn, false); },
    Once(fn) { return connect(fn, true); },
    Wait() {
      return new Promise(resolve => {
        const conn = connect((...args) => {
          conn.Disconnect();
          resolve(args.length <= 1 ? args[0] : args);
        }, true);
      });
    },
    Fire(...args) {
      version += 1;
      for (const entry of [...listeners]) {
        entry.fn(...args);
        if (entry.once) entry.conn.Disconnect();
      }
    },
    Version() { return version; }
  };
}

function createFakeWindowContext(options) {
  const opts = options && options.options ? options.options : {};
  const serviceCache = new Map();
  const calls = [];
  function getService(name) {
    if (!serviceCache.has(name)) {
      const base = function () { return undefined; };
      const proxy = new Proxy(base, {
        get(_target, prop) {
          if (prop === 'then') return undefined;
          if (prop === Symbol.toStringTag) return 'Service:' + String(name);
          if (typeof prop !== 'string') return undefined;
          if (prop === 'Available' || prop === 'Supported' || prop === 'IsAvailable') {
            return function () { return false; };
          }
          if (prop.endsWith('Async')) return async function () { return null; };
          return function () { return undefined; };
        },
        apply() { return undefined; }
      });
      serviceCache.set(name, proxy);
    }
    return serviceCache.get(name);
  }
  const ctx = {
    id: 'bullpen-desktop',
    half: 'window',
    contract: '1.22',
    options: Object.freeze(Object.assign({}, opts)),
    CreateSignal() { return makeSignal(); },
    CreateEditor(initial) {
      let value = initial || '';
      return {
        Value() { return value; },
        Set(next) { value = String(next); },
        Focus() {},
        Blur() {}
      };
    },
    BindHotState(save, load) { void save; void load; },
    GetService(name) { return getService(name); },
    Disposing: makeSignal(),
    FocusChanged: makeSignal(),
    services: new Proxy({}, {
      get(_target, prop) {
        if (typeof prop !== 'string') return undefined;
        return getService(prop);
      }
    })
  };
  for (const method of CONTRIBUTION_METHODS) {
    ctx[method] = function (spec) {
      const handle = {
        Withdrawn: false,
        Withdraw() { handle.Withdrawn = true; },
        Refresh() {}
      };
      calls.push({ kind: method, spec, handle });
      return handle;
    };
  }
  Object.defineProperty(ctx, '__calls', { value: calls, enumerable: false });
  return ctx;
}

function writeMockPlugin(tempDir) {
  const root = path.join(tempDir, 'node_modules', '@opencode', 'plugin');
  fs.mkdirSync(root, { recursive: true });
  fs.writeFileSync(path.join(root, 'package.json'), JSON.stringify({
    name: '@opencode/plugin',
    version: '2.6.6',
    main: 'index.js'
  }, null, 2));
  const lines = [
    "'use strict';",
    "var state = { contract: '1.22', windows: [], apps: [] };",
    'function defineWindow(setup) {',
    "  var half = { __opencodeBrand: 'PluginHalf', kind: 'window', setup: setup };",
    '  state.windows.push(half);',
    '  return half;',
    '}',
    'function defineApp(setup) {',
    "  var half = { __opencodeBrand: 'PluginHalf', kind: 'app', setup: setup };",
    '  state.apps.push(half);',
    '  return half;',
    '}',
    'module.exports = {',
    '  contract: state.contract,',
    '  defineWindow: defineWindow,',
    '  defineApp: defineApp,',
    '  __state: state',
    '};',
    ''
  ];
  fs.writeFileSync(path.join(root, 'index.js'), lines.join('\n'));
}

function writeFeatureDouble(guiOut, name, exportName) {
  const lines = [
    "'use strict';",
    'exports.' + exportName + ' = function (ctx, bridge) {',
    '  var r = globalThis.__M4_RECORDER__;',
    "  if (!r) throw new Error('m4 recorder missing');",
    '  r.calls.push({ name: ' + JSON.stringify(name) + ', ctx: ctx, bridge: bridge });',
    '  if (r.failOn === ' + JSON.stringify(name) + ') {',
    "    throw r.failError || new Error(" + JSON.stringify(name + ' double failure') + ');',
    '  }',
    '  if (bridge === undefined || bridge === null) {',
    "    throw new Error(" + JSON.stringify(name + ' received missing bridge') + ');',
    '  }',
    '};',
    ''
  ];
  fs.writeFileSync(path.join(guiOut, name + '.js'), lines.join('\n'));
}

function writeDoubles(guiOut) {
  const shellLines = [
    "'use strict';",
    'module.exports = { installShell: function (ctx) {',
    '  var r = globalThis.__M4_RECORDER__;',
    "  if (!r) throw new Error('m4 recorder missing');",
    "  var call = { name: 'shell', ctx: ctx, bridge: undefined };",
    '  r.calls.push(call);',
    "  if (r.failOn === 'shell') {",
    "    throw r.failError || new Error('shell double failure');",
    '  }',
    "  var bridge = r.forceUndefinedBridge ? undefined : { __m4Bridge: true, owner: 'shell' };",
    '  call.bridge = bridge;',
    '  r.bridge = bridge;',
    '  return bridge;',
    '} };',
    ''
  ];
  fs.writeFileSync(path.join(guiOut, 'shell.js'), shellLines.join('\n'));
  writeFeatureDouble(guiOut, 'chat', 'installChat');
  writeFeatureDouble(guiOut, 'review', 'installReview');
  writeFeatureDouble(guiOut, 'tools', 'installTools');
}

function stageGui(options) {
  const opts = options || {};
  const nodeModules = opts.nodeModules || findNodeModules();
  if (!nodeModules) {
    throw new Error('typescript and @opencode/plugin node_modules not found; set M4_NODE_MODULES');
  }
  const ts = require(path.join(nodeModules, 'typescript'));
  const sourceGui = opts.guiDir || GUI_DIR;
  const baseTmp = process.env.M4_TMPDIR || os.tmpdir();
  const tempDir = fs.mkdtempSync(path.join(baseTmp, 'm4-test-'));
  const guiOut = path.join(tempDir, 'gui');
  fs.mkdirSync(guiOut, { recursive: true });
  const files = {};
  const sourceEntries = fs.readdirSync(sourceGui).filter(name => name.endsWith('.ts')).sort();
  for (const name of sourceEntries) {
    files[name] = fs.readFileSync(path.join(sourceGui, name), 'utf8');
  }
  if (!files['shared.ts']) {
    const shared = opts.sharedSource || findSharedSource();
    if (shared) files['shared.ts'] = fs.readFileSync(shared, 'utf8');
  }
  for (const name of Object.keys(files).sort()) {
    const source = files[name];
    fs.writeFileSync(path.join(guiOut, name), source);
    const result = ts.transpileModule(source, {
      fileName: name,
      reportDiagnostics: true,
      compilerOptions: {
        target: ts.ScriptTarget.ES2021,
        module: ts.ModuleKind.CommonJS,
        esModuleInterop: true,
        moduleResolution: ts.ModuleResolutionKind.Node10
      }
    });
    const errors = (result.diagnostics || []).filter(d => d.category === ts.DiagnosticCategory.Error);
    if (errors.length) {
      const message = errors.map(d => ts.flattenDiagnosticMessageText(d.messageText, '\n')).join('; ');
      throw new Error('transpile failed for ' + name + ': ' + message);
    }
    fs.writeFileSync(path.join(guiOut, name.replace(/\.ts$/, '.js')), result.outputText);
  }
  writeMockPlugin(tempDir);
  if (!opts.useRealModules) writeDoubles(guiOut);
  return {
    tempDir,
    guiOut,
    nodeModules,
    cleanup() {
      fs.rmSync(tempDir, { recursive: true, force: true });
    }
  };
}

function loadStagedInit(staged) {
  const initPath = path.join(staged.guiOut, 'init.js');
  const mockPlugin = require(path.join(staged.tempDir, 'node_modules', '@opencode', 'plugin'));
  const initModule = require(initPath);
  return { initPath, mockPlugin, initModule };
}

function makeRecorder(overrides) {
  return Object.assign({
    calls: [],
    bridge: undefined,
    failOn: null,
    failError: null,
    forceUndefinedBridge: false
  }, overrides || {});
}

function withRecorder(recorder, fn) {
  const previous = globalThis.__M4_RECORDER__;
  globalThis.__M4_RECORDER__ = recorder;
  try {
    return fn();
  } finally {
    if (previous === undefined) delete globalThis.__M4_RECORDER__;
    else globalThis.__M4_RECORDER__ = previous;
  }
}

function runRealModuleHarness(guiDir, options) {
  const opts = options || {};
  const nodeModules = opts.nodeModules || findNodeModules();
  const sharedSource = opts.sharedSource || findSharedSource();
  const status = checkRealModules(guiDir || GUI_DIR, sharedSource);
  if (!status.ready) throw new Error(status.message);
  const staged = stageGui({
    guiDir: guiDir || GUI_DIR,
    nodeModules,
    sharedSource,
    useRealModules: true
  });
  const loaded = loadStagedInit(staged);
  const ctx = createFakeWindowContext({ options: opts.options || {} });
  const half = loaded.initModule && loaded.initModule.default;
  if (!half || typeof half.setup !== 'function') {
    staged.cleanup();
    throw new Error('compiled init did not export a window half with setup');
  }
  try {
    half.setup(ctx);
  } catch (error) {
    staged.cleanup();
    throw error;
  }
  return {
    staged,
    loaded,
    ctx,
    cleanup() { staged.cleanup(); }
  };
}

module.exports = {
  DESKTOP_DIR,
  GUI_DIR,
  MILESTONE_MODULES,
  HOST_MODULES,
  BUILTIN_NODE_MODULES,
  scanJs,
  parseImports,
  parseTomlSubset,
  findNodeModules,
  findSharedSource,
  isPlaceholderStub,
  listFilesRecursive,
  checkRealModules,
  createFakeWindowContext,
  stageGui,
  loadStagedInit,
  makeRecorder,
  withRecorder,
  runRealModuleHarness
};
