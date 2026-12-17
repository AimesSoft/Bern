#!/usr/bin/env node
/**
 * Bern Post-Task Regression Watchdog (Node.js ESM, zero dependencies).
 *
 * Modes:
 * - audit [--repo <path>] [--range <rev..rev>] [--json] [--out <file>] [--no-record] [--fail-on-critical]
 *     Runs the 6-dimension static blast-radius scanner and emits a bilingual
 *     Markdown or JSON report. With --fail-on-critical, exits 1 only when
 *     riskLevel === "CRITICAL" (exits 0 for CLEAN / LOW / MEDIUM / HIGH).
 * - post-tool (PostToolUse):
 *     Tracks whether the current conversation modified Bern source/templates or
 *     executed commit/merge/PR operations on a Bern repo/worktree. Always
 *     outputs {}.
 * - stop (Stop):
 *     On clean idle turn completion (NO_TOOL_CALL, fullyIdle, !continuationActive,
 *     not self-recursive), if Bern was modified and no post-edit watchdog audit
 *     has completed for the current (repoRoot, diffSignature), generates a static
 *     impact report and blocks stop ONCE with
 *     { decision: "continue", reason: "[Bern Watchdog] ..." }.
 *
 * Optional environment variables:
 * - BERN_WATCHDOG_STATE_PATH: override state.json path (for isolated tests).
 * - BERN_WATCHDOG_FORBIDDEN_NAMES: comma-separated extra terms or /regex/flags.
 * - BERN_WATCHDOG_FORBIDDEN_NAMES_FILE: override ~/.config/bern-watchdog/forbidden-names.txt.
 */

import crypto from 'node:crypto';
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const SCRIPT_DIR = path.dirname(fileURLToPath(import.meta.url));
const PROJECT_REPO_ROOT = path.resolve(SCRIPT_DIR, '..');

const DEFAULT_CONFIG = {
  enabled: true,
  enforceOnStop: true,
  trackPostToolUse: true,
  blockDocsOnlyChanges: false,
  defaultBernRepo: PROJECT_REPO_ROOT,
  maxReportSnippetLines: 10,
  maxCallsitesPerSymbol: 12,
};

const MAX_CONV_ENTRIES = 200;
const MAX_GLOBAL_AUDITED = 300;
const SELF_RECURSION_RE = /Bern Watchdog Auditor|\[Bern Watchdog\]/i;
const AUDITOR_ROLE_RE = /Bern Watchdog|看门狗/i;
const WATCHDOG_CLI_RE = /\bbern[-_]watchdog\.mjs\b/;
const WATCHDOG_TEST_RE = /\bbern[-_]watchdog\.test\.mjs\b/;
const CREATED_SUBAGENT_RE =
  /Created the following subagent:\s*\{[\s\S]*?"conversationId"\s*:\s*"([0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12})"/gi;
const MESSAGE_SENDER_RE =
  /\[Message\][^\n]*\bsender=([0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12})\b/gi;

const BACKEND_DEFS = [
  { id: 'swiftui', label: 'SwiftUI (macOS/iOS/tvOS/watchOS)', prefixes: ['crates/bern-backend-swiftui/'] },
  { id: 'winui3', label: 'WinUI 3 (Windows)', prefixes: ['crates/bern-backend-winui3/'] },
  { id: 'gtk', label: 'GTK 4 / Libadwaita (Linux)', prefixes: ['crates/bern-backend-gtk/', 'crates/bern-gtk/'] },
  { id: 'qt', label: 'Qt 6 Quick / QML (Linux)', prefixes: ['crates/bern-backend-qt/'] },
  { id: 'gpui', label: 'GPUI (Desktop)', prefixes: ['crates/bern-backend-gpui/', 'crates/bern-gpui/', 'crates/bern-gpui-md3e/'] },
  { id: 'compose', label: 'Jetpack Compose (Android/Wear)', prefixes: ['crates/bern-backend-compose/'] },
  { id: 'web', label: 'Web', prefixes: ['crates/bern-backend-web/'] },
];

const SHARED_CORE_PREFIXES = [
  'crates/bern-ir/',
  'crates/bern-syntax/',
  'crates/bern-target-api/',
  'crates/bern-compiler/',
  'crates/bern-macros/',
  'crates/bern/',
];

const SOURCE_EXTENSIONS = new Set([
  '.inl',
  '.cpp',
  '.cc',
  '.cxx',
  '.h',
  '.hpp',
  '.mm',
  '.swift',
  '.rs',
  '.kt',
  '.kts',
  '.js',
  '.mjs',
  '.ts',
  '.tsx',
  '.css',
]);

// Detector 1: Shared overlay / backdrop / material / theme symbols
const SHARED_SURFACE_SYMBOLS = [
  'ThemedAcrylicBackdrop',
  'PresenterTheme',
  'ThemeMenu',
  'InAppAcrylic',
  'DefaultFlyoutPresenterStyle',
  'DefaultMenuFlyoutPresenterStyle',
  'DesktopAcrylicKind',
  'ApplyProperties',
  'SystemBackdrop',
  'ColorOf',
  'MakePopover',
  'AttachSearchResults',
  'ContextMenuOn',
];

const SHARED_SURFACE_PROPS = [
  'TintOpacity',
  'LuminosityOpacity',
  'TintColor',
  'FallbackColor',
  'AcrylicBrush',
  'MicaBackdrop',
  'DesktopAcrylicBackdrop',
  'NSVisualEffectView',
  'VisualEffectView',
];

// Detector 2: Shared header / titlebar / overlay page / spacing / margin
const HEADER_TITLEBAR_PATTERNS = [
  { name: 'PlaceUnifiedHeader', re: /\bPlaceUnifiedHeader\b/ },
  { name: 'PlaceHeader', re: /\bPlaceHeader\b/ },
  { name: 'FitTitleBarInsets', re: /\bFitTitleBarInsets\b/ },
  { name: 'Header(', re: /\bHeader\s*\(/ },
  { name: 'inTitleBar', re: /\binTitleBar\b/ },
  { name: 'overlayPage', re: /\boverlayPage\b/ },
  { name: 'bar.Margin', re: /\bbar\.Margin\b/ },
  { name: 'tools.Margin', re: /\btools\.Margin\b/ },
  { name: 'leadingTools', re: /\bleadingTools\b/ },
  { name: 'Spacing(0)', re: /\.Spacing\s*\(\s*0(?:\.0)?f?\s*\)/ },
  { name: 'Thickness{0,...}', re: /Thickness\s*\{\s*0(?:\.0)?\s*,/ },
  { name: 'NavigationSplitView', re: /\bNavigationSplitView\b/ },
  { name: 'NSToolbar', re: /\bNSToolbar\b/ },
  { name: 'sidebarToggle', re: /\bsidebarToggle\b/ },
  { name: 'WindowButtons', re: /\bWindowButtons\b/ },
  { name: 'chrome: unified', re: /\bchrome\s*:\s*unified\b|WindowChrome::Unified|\bUnifiedChrome\b/i },
  { name: 'TitleBar', re: /\bTitleBar\b/ },
];

// Detector 3: Window / fullscreen / immersive / focus / wheel / layout writeback
const WINDOW_INPUT_HIGH_PATTERNS = [
  { name: 'FitImmersiveDrag', re: /\bFitImmersiveDrag\b/ },
  { name: 'RestoreTitleBar', re: /\bRestoreTitleBar\b/ },
  { name: 'PassWheel', re: /\bPassWheel\b/ },
  { name: 'TrackIdle', re: /\bTrackIdle\b/ },
  { name: 'ViewChanged', re: /\bViewChanged\b/ },
  { name: 'SetSwapChain', re: /\bSetSwapChain\b/ },
  { name: 'fullscreen', re: /\bfullscreen\b|\bFullScreen\b|\bisFullScreen\b/ },
  { name: 'immersive', re: /\bimmersive\b|\bImmersive\b/ },
];

const WINDOW_INPUT_MEDIUM_PATTERNS = [
  { name: 'FocusState', re: /\bFocusState\b|\bFocusManager\b/ },
  { name: 'Shortcut', re: /\bShortcut\b|\bKeyboardAccelerator\b/ },
  { name: 'DoubleTap', re: /\bDoubleTap(?:ped)?\b/ },
  { name: 'ContextMenu', re: /\bContextMenu(?:On)?\b/ },
];

// Detector 4: Native control boundary heuristics
const NATIVE_BOUNDARY_PATTERNS = [
  { name: 'toolbar = nil', re: /\btoolbar\s*=\s*nil\b/ },
  { name: 'NSThemeFrame', re: /\bNSThemeFrame\b/ },
  { name: 'BernUnified', re: /\bBernUnified\w*/ },
  { name: 'standardWindowButton override', re: /\bstandardWindowButton\s*\(/ },
];

// Detector 6: Local machine absolute path leak checks
const PLACEHOLDER_USERNAMES = new Set([
  'you',
  'yourname',
  'your-name',
  'your_name',
  'user',
  'username',
  'user-name',
  'user_name',
  'alice',
  'bob',
  'example',
  'me',
  'dev',
  'developer',
  'runner',
  'ci',
  'test',
  'tester',
  'foo',
  'bar',
  'placeholder',
  'name',
  'someone',
  'nobody',
  'guest',
  'admin',
  'owner',
]);

const POSIX_HOME_PATH_RE =
  /(?:^|[\s"'`(=:,])(\/(?:Users|home)\/([A-Za-z0-9._-]+)\/[^\s"'`),;]*)/g;
const WIN_USERS_PATH_RE =
  /(?:^|[\s"'`(=:,])([A-Za-z]:(?:\\\\|\\|\/)Users(?:\\\\|\\|\/)([A-Za-z0-9._-]+)(?:\\\\|\\|\/)[^\s"'`),;]*)/gi;
const WIN_BERN_PATH_RE =
  /(?:^|[\s"'`(=:,])([A-Za-z]:(?:\\\\|\\|\/)Bern(?:\\\\|\\|\/|(?=[\s"'`),;]|$))[^\s"'`),;]*)/g;

const bernRepoCache = new Map();

function readStdin() {
  return new Promise((resolve) => {
    let data = '';
    process.stdin.setEncoding('utf8');
    process.stdin.on('data', (chunk) => {
      data += chunk;
    });
    process.stdin.on('end', () => resolve(data));
    process.stdin.on('error', () => resolve(''));
  });
}

function writeJson(obj) {
  process.stdout.write(`${JSON.stringify(obj)}\n`);
}

function getCacheBaseDir() {
  const base = path.join(os.homedir(), '.cache', 'agy-bern-watchdog');
  fs.mkdirSync(base, { recursive: true });
  return base;
}

function getStatePath() {
  const override = process.env.BERN_WATCHDOG_STATE_PATH;
  if (override && override.trim()) {
    return path.resolve(override.trim());
  }
  return path.join(getCacheBaseDir(), 'state.json');
}

function loadState(statePath) {
  try {
    const parsed = JSON.parse(fs.readFileSync(statePath, 'utf8'));
    if (parsed && typeof parsed === 'object' && !Array.isArray(parsed)) {
      return {
        conversations:
          parsed.conversations && typeof parsed.conversations === 'object'
            ? parsed.conversations
            : {},
        globalAudited:
          parsed.globalAudited && typeof parsed.globalAudited === 'object'
            ? parsed.globalAudited
            : {},
      };
    }
  } catch {
    // Fresh state
  }
  return { conversations: {}, globalAudited: {} };
}

function saveState(statePath, state) {
  const convEntries = Object.entries(state.conversations || {});
  if (convEntries.length > MAX_CONV_ENTRIES) {
    convEntries.sort((a, b) => (b[1]?.updatedAt || 0) - (a[1]?.updatedAt || 0));
    state.conversations = Object.fromEntries(convEntries.slice(0, MAX_CONV_ENTRIES));
  }
  const globalEntries = Object.entries(state.globalAudited || {});
  if (globalEntries.length > MAX_GLOBAL_AUDITED) {
    globalEntries.sort((a, b) => (b[1]?.auditedAt || 0) - (a[1]?.auditedAt || 0));
    state.globalAudited = Object.fromEntries(globalEntries.slice(0, MAX_GLOBAL_AUDITED));
  }

  fs.mkdirSync(path.dirname(statePath), { recursive: true });
  const tmpPath = `${statePath}.${process.pid}.${Date.now()}.tmp`;
  try {
    fs.writeFileSync(tmpPath, JSON.stringify(state, null, 2), 'utf8');
    fs.renameSync(tmpPath, statePath);
  } catch {
    try {
      fs.unlinkSync(tmpPath);
    } catch {
      // Ignore cleanup errors
    }
  }
}

function atomicWriteFile(filePath, content) {
  fs.mkdirSync(path.dirname(filePath), { recursive: true });
  const tmpPath = `${filePath}.${process.pid}.${Date.now()}.tmp`;
  try {
    fs.writeFileSync(tmpPath, content, 'utf8');
    fs.renameSync(tmpPath, filePath);
  } catch {
    try {
      fs.unlinkSync(tmpPath);
    } catch {
      // Ignore
    }
    fs.writeFileSync(filePath, content, 'utf8');
  }
}

function unwrapArg(val) {
  if (typeof val !== 'string') return val;
  const trimmed = val.trim();
  if (!trimmed) return val;
  if (
    (trimmed.startsWith('"') && trimmed.endsWith('"')) ||
    (trimmed.startsWith('[') && trimmed.endsWith(']')) ||
    (trimmed.startsWith('{') && trimmed.endsWith('}'))
  ) {
    try {
      return JSON.parse(trimmed);
    } catch {
      return val;
    }
  }
  return val;
}

function hasToolError(payload) {
  const err = payload?.error;
  if (!err) return false;
  if (typeof err === 'string') return err.trim().length > 0;
  if (typeof err === 'object') {
    if (err.message && String(err.message).trim()) return true;
    return Object.keys(err).length > 0;
  }
  return Boolean(err);
}

function toPosixPath(p) {
  return String(p || '').replace(/\\/g, '/');
}

function isExcludedInternalPath(targetPath) {
  if (!targetPath) return true;
  const resolved = path.resolve(targetPath);
  const excludedRoots = [
    path.join(os.homedir(), '.gemini'),
    path.join(os.homedir(), '.cache', 'agy-bern-watchdog'),
  ];
  for (const root of excludedRoots) {
    if (resolved === root || resolved.startsWith(root + path.sep)) {
      return true;
    }
  }
  return false;
}

function isBernRepoRoot(dirPath) {
  if (!dirPath) return false;
  const resolved = path.resolve(dirPath);
  if (bernRepoCache.has(resolved)) {
    return bernRepoCache.get(resolved);
  }

  let result = false;
  try {
    const cargoPath = path.join(resolved, 'Cargo.toml');
    if (fs.existsSync(cargoPath)) {
      const content = fs.readFileSync(cargoPath, 'utf8');
      if (
        content.includes('crates/bern-backend-') ||
        (content.includes('crates/bern-ir') && content.includes('crates/bern-compiler'))
      ) {
        result = true;
      }
    }
    if (!result) {
      if (
        fs.existsSync(path.join(resolved, 'crates', 'bern-backend-swiftui')) ||
        fs.existsSync(path.join(resolved, 'crates', 'bern-backend-winui3')) ||
        (fs.existsSync(path.join(resolved, 'crates', 'bern-ir')) &&
          fs.existsSync(path.join(resolved, 'crates', 'bern-target-api')))
      ) {
        result = true;
      }
    }
  } catch {
    result = false;
  }

  bernRepoCache.set(resolved, result);
  return result;
}

function findBernRepoForPath(targetPath, defaultBernRepo) {
  if (!targetPath || typeof targetPath !== 'string') return null;
  const cleaned = targetPath.trim();
  if (!cleaned) return null;

  const expanded = cleaned.startsWith('~/')
    ? path.join(os.homedir(), cleaned.slice(2))
    : cleaned;
  const resolved = path.resolve(expanded);

  if (isExcludedInternalPath(resolved)) {
    return null;
  }

  let cur = resolved;
  try {
    if (fs.existsSync(cur) && fs.statSync(cur).isFile()) {
      cur = path.dirname(cur);
    } else if (!fs.existsSync(cur)) {
      cur = path.dirname(cur);
    }
  } catch {
    cur = path.dirname(cur);
  }

  const visited = new Set();
  while (cur && !visited.has(cur)) {
    visited.add(cur);
    if (isExcludedInternalPath(cur)) {
      return null;
    }
    if (fs.existsSync(path.join(cur, '.git')) || fs.existsSync(path.join(cur, 'Cargo.toml'))) {
      if (isBernRepoRoot(cur)) {
        return cur;
      }
      if (fs.existsSync(path.join(cur, '.git'))) {
        return null;
      }
    }
    const parent = path.dirname(cur);
    if (parent === cur) break;
    cur = parent;
  }

  if (defaultBernRepo) {
    const defResolved = path.resolve(defaultBernRepo);
    if (
      (resolved === defResolved || resolved.startsWith(defResolved + path.sep)) &&
      isBernRepoRoot(defResolved)
    ) {
      return defResolved;
    }
  }

  return null;
}

function isDocsOnlyRelPath(relPath) {
  const norm = toPosixPath(relPath).replace(/^\.\//, '');
  const lower = norm.toLowerCase();
  if (!norm) return false;
  if (lower.startsWith('docs/')) return true;
  if (lower.endsWith('.md') || lower.endsWith('.mdc')) return true;
  const base = path.posix.basename(lower);
  if (base.startsWith('license') || base.startsWith('changelog')) return true;
  return false;
}

function extractPathsFromCommand(cmd) {
  const candidates = [];
  if (!cmd) return candidates;

  const dirArgRe = /(?:^|[;&|\s])(?:git\s+-C|cd)\s+(?:"([^"]+)"|'([^']+)'|([^\s;&|]+))/g;
  let m;
  while ((m = dirArgRe.exec(cmd)) !== null) {
    const p = m[1] || m[2] || m[3];
    if (p) candidates.push(p);
  }

  const absPathRe = /(?:"([^"\n]*\/[^"\n]*)"|'([^'\n]*\/[^'\n]*)'|(\/[A-Za-z0-9._\-/~]+))/g;
  while ((m = absPathRe.exec(cmd)) !== null) {
    const p = m[1] || m[2] || m[3];
    if (p && p.startsWith('/')) candidates.push(p);
  }

  return candidates;
}

function analyzeCommandForBernMutation(cmd, cwd, defaultBernRepo) {
  if (!cmd || typeof cmd !== 'string') {
    return { isBernWrite: false, isCodeMutation: false, isCommitOrMerge: false, bernRepo: null };
  }

  // Ignore watchdog self-audit CLI or watchdog test invocations
  if (WATCHDOG_CLI_RE.test(cmd) && /\baudit\b/.test(cmd)) {
    return { isBernWrite: false, isCodeMutation: false, isCommitOrMerge: false, bernRepo: null };
  }
  if (WATCHDOG_TEST_RE.test(cmd) && /\bnode\s+--test\b/.test(cmd)) {
    return { isBernWrite: false, isCodeMutation: false, isCommitOrMerge: false, bernRepo: null };
  }

  const segments = cmd
    .split(/&&|\|\||;|\n/)
    .map((s) => s.trim())
    .filter(Boolean);

  let activeDir = cwd ? path.resolve(cwd) : '';
  let matchedRepo = null;
  let isBernWrite = false;
  let isCodeMutation = false;
  let isCommitOrMerge = false;

  const GIT_MUTATION_RE =
    /(?:^|\s)git\b(?:[^;&|\n]*?)(?<![\w-])(commit|cherry-pick|merge|rebase|apply|am|revert|push)(?![\w-])/;
  const GIT_DRY_OR_HELP_RE = /(?:^|\s)(?:--help|-h|--dry-run|-n)(?:\s|$)/;
  const GH_PR_MUTATION_RE = /(?:^|\s)gh\s+pr\s+(create|merge)(?:\s|$)/;
  const FILE_WRITE_CMD_RE =
    /(?:^|\s)(?:patch\s|sed\s+-[^\s]*i|perl\s+-[^\s]*i|git\s+apply\b)/;

  for (const seg of segments) {
    const cdMatch = seg.match(/^cd\s+(?:"([^"]+)"|'([^']+)'|([^\s;&|]+))$/);
    if (cdMatch) {
      const target = cdMatch[1] || cdMatch[2] || cdMatch[3];
      if (target) {
        const expanded = target.startsWith('~/')
          ? path.join(os.homedir(), target.slice(2))
          : target;
        activeDir = path.isAbsolute(expanded)
          ? path.resolve(expanded)
          : activeDir
            ? path.resolve(activeDir, expanded)
            : path.resolve(expanded);
      }
      continue;
    }

    let segRepo = null;
    const segPaths = extractPathsFromCommand(seg);
    for (const p of segPaths) {
      const candidate = path.isAbsolute(p)
        ? p
        : activeDir
          ? path.resolve(activeDir, p)
          : p;
      const r = findBernRepoForPath(candidate, defaultBernRepo);
      if (r) {
        segRepo = r;
        break;
      }
    }
    if (!segRepo && activeDir) {
      segRepo = findBernRepoForPath(activeDir, defaultBernRepo);
    }
    if (
      !segRepo &&
      GH_PR_MUTATION_RE.test(seg) &&
      /AimesSoft\/Bern/i.test(seg) &&
      defaultBernRepo &&
      isBernRepoRoot(defaultBernRepo)
    ) {
      segRepo = path.resolve(defaultBernRepo);
    }

    if (!segRepo) continue;

    const gitMut = seg.match(GIT_MUTATION_RE);
    if (gitMut && !GIT_DRY_OR_HELP_RE.test(seg)) {
      const primaryGitSub = seg.match(
        /(?:^|\s)git\s+(?:(?:-C\s+(?:"[^"]+"|'[^']+'|\S+)|-c\s+\S+|--git-dir(?:=|\s+)\S+|--work-tree(?:=|\s+)\S+|--no-pager)\s+)*([a-zA-Z0-9_-]+)/,
      );
      const actualSub = primaryGitSub ? primaryGitSub[1] : '';
      const validMutSubs = new Set([
        'commit',
        'cherry-pick',
        'merge',
        'rebase',
        'apply',
        'am',
        'revert',
        'push',
      ]);
      const treeMutSubs = new Set(['cherry-pick', 'merge', 'rebase', 'apply', 'am', 'revert']);
      if (validMutSubs.has(actualSub)) {
        isBernWrite = true;
        matchedRepo = segRepo;
        if (treeMutSubs.has(actualSub)) {
          isCodeMutation = true;
        }
        if (actualSub !== 'apply') {
          isCommitOrMerge = true;
        }
        continue;
      }
    }

    if (GH_PR_MUTATION_RE.test(seg) && !GIT_DRY_OR_HELP_RE.test(seg)) {
      isBernWrite = true;
      isCommitOrMerge = true;
      matchedRepo = segRepo;
      continue;
    }

    if (FILE_WRITE_CMD_RE.test(seg) && !seg.includes('.gemini')) {
      isBernWrite = true;
      isCodeMutation = true;
      matchedRepo = segRepo;
    }
  }

  return {
    isBernWrite,
    isCodeMutation,
    isCommitOrMerge,
    bernRepo: matchedRepo,
  };
}

function addUnique(list, item) {
  if (!item) return list;
  if (!list.includes(item)) list.push(item);
  return list;
}

// ---------------------------------------------------------------------------
// Detector 6 Helpers: Local Path Leak & Optional Private Forbidden Terms
// ---------------------------------------------------------------------------

function buildForbiddenMatcher(rawEntry) {
  const entry = String(rawEntry || '').trim();
  if (!entry) return null;

  // Support /pattern/flags syntax
  const regexLiteral = entry.match(/^\/(.+)\/([a-z]*)$/i);
  if (regexLiteral) {
    try {
      const flags = regexLiteral[2].replace(/g/g, '');
      return {
        label: entry,
        re: new RegExp(regexLiteral[1], flags || 'i'),
      };
    } catch {
      return null;
    }
  }

  const escaped = entry.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
  const isLongUnique = entry.length >= 7;
  return {
    label: entry,
    re: isLongUnique
      ? new RegExp(`(?<![A-Za-z0-9])${escaped}`, 'i')
      : new RegExp(`(?<![A-Za-z0-9])${escaped}(?![A-Za-z0-9])`, 'i'),
  };
}

function loadForbiddenMatchers() {
  const rawTerms = [];

  // 1. Optional environment variable: BERN_WATCHDOG_FORBIDDEN_NAMES (comma-separated)
  const envRaw = process.env.BERN_WATCHDOG_FORBIDDEN_NAMES;
  if (envRaw && typeof envRaw === 'string') {
    for (const part of envRaw.split(',')) {
      const t = part.trim();
      if (t) rawTerms.push(t);
    }
  }

  // 2. Optional local file: ~/.config/bern-watchdog/forbidden-names.txt
  const filePath =
    process.env.BERN_WATCHDOG_FORBIDDEN_NAMES_FILE &&
    process.env.BERN_WATCHDOG_FORBIDDEN_NAMES_FILE.trim()
      ? path.resolve(process.env.BERN_WATCHDOG_FORBIDDEN_NAMES_FILE.trim())
      : path.join(os.homedir(), '.config', 'bern-watchdog', 'forbidden-names.txt');

  try {
    if (fs.existsSync(filePath)) {
      const content = fs.readFileSync(filePath, 'utf8');
      for (const line of content.split(/\r?\n/)) {
        const trimmed = line.trim();
        if (!trimmed || trimmed.startsWith('#')) continue;
        rawTerms.push(trimmed);
      }
    }
  } catch {
    // Silent skip if unreadable or missing
  }

  const seen = new Set();
  const matchers = [];
  for (const term of rawTerms) {
    if (seen.has(term)) continue;
    seen.add(term);
    const m = buildForbiddenMatcher(term);
    if (m) matchers.push(m);
  }
  return matchers;
}

function detectMachinePathLeaks(lineText) {
  if (!lineText) return [];
  const hits = [];
  const seen = new Set();

  // Skip lines that are clearly placeholder documentation paths like /path/to/
  const isPlaceholderUser = (user) => {
    const lower = String(user || '').toLowerCase();
    if (!lower) return true;
    if (PLACEHOLDER_USERNAMES.has(lower)) return true;
    if (lower.startsWith('<') || lower.endsWith('>')) return true;
    return false;
  };

  POSIX_HOME_PATH_RE.lastIndex = 0;
  let m;
  while ((m = POSIX_HOME_PATH_RE.exec(lineText)) !== null) {
    const matchedPath = m[1];
    const user = m[2];
    if (isPlaceholderUser(user)) continue;
    if (matchedPath.includes('/path/to/')) continue;
    if (!seen.has(matchedPath)) {
      seen.add(matchedPath);
      hits.push({
        kind: 'machine-path',
        label: matchedPath,
      });
    }
  }

  WIN_USERS_PATH_RE.lastIndex = 0;
  while ((m = WIN_USERS_PATH_RE.exec(lineText)) !== null) {
    const matchedPath = m[1];
    const user = m[2];
    if (isPlaceholderUser(user)) continue;
    if (!seen.has(matchedPath)) {
      seen.add(matchedPath);
      hits.push({
        kind: 'machine-path',
        label: matchedPath,
      });
    }
  }

  WIN_BERN_PATH_RE.lastIndex = 0;
  while ((m = WIN_BERN_PATH_RE.exec(lineText)) !== null) {
    const matchedPath = m[1];
    if (!seen.has(matchedPath)) {
      seen.add(matchedPath);
      hits.push({
        kind: 'machine-path',
        label: matchedPath,
      });
    }
  }

  return hits;
}

// ---------------------------------------------------------------------------
// Transcript Parser (fallback dirty detection, self-recursion guard, audit check)
// ---------------------------------------------------------------------------

function parseTranscript(transcriptPath, cfg) {
  const result = {
    isWatchdogSelf: false,
    bernRepos: new Set(),
    coreTouchedFiles: new Set(),
    docsTouchedFiles: new Set(),
    hadCommitOrMerge: false,
    lastDirtyStepIdx: -1,
    auditorSubagents: [],
    auditCliStepIdxs: [],
  };

  if (!transcriptPath || !fs.existsSync(transcriptPath)) {
    return result;
  }

  let raw = '';
  try {
    raw = fs.readFileSync(transcriptPath, 'utf8');
  } catch {
    return result;
  }

  const lines = raw.split('\n');
  const pendingInvocations = [];
  const subagentsById = new Map();
  let seenInitialUserOrMsg = 0;

  for (let lineIdx = 0; lineIdx < lines.length; lineIdx++) {
    const line = lines[lineIdx];
    if (!line || line[0] !== '{') continue;
    let entry;
    try {
      entry = JSON.parse(line);
    } catch {
      continue;
    }

    const stepIdx = typeof entry.step_index === 'number' ? entry.step_index : lineIdx;
    const content = typeof entry.content === 'string' ? entry.content : '';

    if (seenInitialUserOrMsg < 3 && content) {
      const src = String(entry.source || '').toUpperCase();
      const type = String(entry.type || '').toUpperCase();
      if (src === 'USER' || type === 'USER_INPUT' || (src === 'SYSTEM' && content.includes('[Message]'))) {
        seenInitialUserOrMsg++;
        if (SELF_RECURSION_RE.test(content)) {
          result.isWatchdogSelf = true;
        }
      }
    }

    if (Array.isArray(entry.tool_calls)) {
      for (const tc of entry.tool_calls) {
        const name = tc?.name;
        const args = tc?.args || {};

        if (name === 'edit_file' || name === 'write_file') {
          const targetPath = String(
            unwrapArg(args.Path ?? args.path ?? args.TargetFile ?? '') || '',
          );
          const repo = findBernRepoForPath(targetPath, cfg.defaultBernRepo);
          if (repo) {
            const rel = toPosixPath(path.relative(repo, path.resolve(targetPath)));
            result.bernRepos.add(repo);
            if (isDocsOnlyRelPath(rel)) {
              result.docsTouchedFiles.add(rel);
              if (cfg.blockDocsOnlyChanges) {
                result.lastDirtyStepIdx = Math.max(result.lastDirtyStepIdx, stepIdx);
              }
            } else {
              result.coreTouchedFiles.add(rel);
              result.lastDirtyStepIdx = Math.max(result.lastDirtyStepIdx, stepIdx);
            }
          }
        } else if (name === 'run_command') {
          const cmd = String(
            unwrapArg(args.CommandLine ?? args.commandLine ?? args.command ?? '') || '',
          );
          if (WATCHDOG_CLI_RE.test(cmd) && /\baudit\b/.test(cmd)) {
            result.auditCliStepIdxs.push(stepIdx);
            continue;
          }
          const cwd = String(unwrapArg(args.Cwd ?? args.cwd ?? '') || '');
          const analysis = analyzeCommandForBernMutation(cmd, cwd, cfg.defaultBernRepo);
          if (analysis.isBernWrite && analysis.bernRepo) {
            result.bernRepos.add(analysis.bernRepo);
            if (analysis.isCommitOrMerge) {
              result.hadCommitOrMerge = true;
            }
            if (analysis.isCodeMutation) {
              result.lastDirtyStepIdx = Math.max(result.lastDirtyStepIdx, stepIdx);
            }
          }
        } else if (name === 'invoke_subagent') {
          const role = String(unwrapArg(args.Role ?? '') || '');
          const prompt = String(unwrapArg(args.Prompt ?? '') || '');
          const typeName = String(unwrapArg(args.TypeName ?? '') || '');
          const isAuditor =
            AUDITOR_ROLE_RE.test(role) || /Bern Watchdog Auditor/i.test(prompt);
          pendingInvocations.push({
            role,
            typeName,
            isAuditor,
            stepIdx,
          });
        }
      }
    }

    if (content && content.includes('Created the following subagent:')) {
      CREATED_SUBAGENT_RE.lastIndex = 0;
      let m;
      while ((m = CREATED_SUBAGENT_RE.exec(content)) !== null) {
        const cid = m[1].toLowerCase();
        const inv = pendingInvocations.shift() || {
          role: '',
          typeName: '',
          isAuditor: false,
          stepIdx,
        };
        const rec = {
          id: cid,
          role: inv.role,
          typeName: inv.typeName,
          isAuditor: inv.isAuditor,
          invokedStepIdx: inv.stepIdx,
          replied: false,
          repliedStepIdx: -1,
        };
        subagentsById.set(cid, rec);
        if (rec.isAuditor) {
          result.auditorSubagents.push(rec);
        }
      }
    }

    if (
      content &&
      String(entry.source || '').toUpperCase() === 'SYSTEM' &&
      content.includes('[Message]') &&
      content.includes('sender=')
    ) {
      MESSAGE_SENDER_RE.lastIndex = 0;
      let m;
      while ((m = MESSAGE_SENDER_RE.exec(content)) !== null) {
        const senderId = m[1].toLowerCase();
        const rec = subagentsById.get(senderId);
        if (rec) {
          rec.replied = true;
          rec.repliedStepIdx = stepIdx;
        }
      }
    }
  }

  return result;
}

// ---------------------------------------------------------------------------
// Git & Diff Parsing Helpers
// ---------------------------------------------------------------------------

function execGit(repoRoot, args) {
  try {
    return execFileSync('git', args, {
      cwd: repoRoot,
      encoding: 'utf8',
      maxBuffer: 64 * 1024 * 1024,
      stdio: ['ignore', 'pipe', 'pipe'],
    });
  } catch {
    return '';
  }
}

function getRepoHeadSha(repoRoot) {
  return execGit(repoRoot, ['rev-parse', 'HEAD']).trim();
}

function collectUntrackedDiffs(repoRoot, porcelainOutput) {
  const chunks = [];
  const lines = porcelainOutput.split('\n').filter(Boolean);
  let count = 0;

  for (const line of lines) {
    if (!line.startsWith('?? ')) continue;
    if (count >= 40) break;
    const rel = line.slice(3).trim().replace(/^"(.*)"$/, '$1');
    const abs = path.join(repoRoot, rel);
    try {
      const st = fs.statSync(abs);
      if (!st.isFile() || st.size > 512 * 1024) continue;
      const ext = path.extname(rel).toLowerCase();
      if (
        !SOURCE_EXTENSIONS.has(ext) &&
        ext !== '.md' &&
        ext !== '.mdc' &&
        ext !== '.toml' &&
        ext !== '.json' &&
        ext !== '.yml' &&
        ext !== '.yaml'
      ) {
        continue;
      }
      const content = fs.readFileSync(abs, 'utf8');
      if (content.includes('\u0000')) continue;
      const contentLines = content.split('\n');
      const header = [
        `diff --git a/${rel} b/${rel}`,
        'new file mode 100644',
        '--- /dev/null',
        `+++ b/${rel}`,
        `@@ -0,0 +1,${contentLines.length} @@`,
        ...contentLines.map((l) => `+${l}`),
      ].join('\n');
      chunks.push(header);
      count++;
    } catch {
      // Skip unreadable/binary
    }
  }
  return chunks.join('\n');
}

function getDiffTextForRepo(repoRoot, explicitRange) {
  if (explicitRange) {
    const diffText = execGit(repoRoot, [
      'diff',
      '--unified=3',
      '--no-color',
      explicitRange,
    ]);
    return {
      modeLabel: `git range ${explicitRange}`,
      range: explicitRange,
      diffText,
    };
  }

  const porcelain = execGit(repoRoot, [
    '-c',
    'core.quotepath=false',
    'status',
    '--porcelain',
    '-uall',
  ]);
  if (porcelain.trim()) {
    const trackedDiff = execGit(repoRoot, ['diff', '--unified=3', '--no-color', 'HEAD']);
    const untrackedDiff = collectUntrackedDiffs(repoRoot, porcelain);
    const combined = [trackedDiff, untrackedDiff].filter(Boolean).join('\n');
    return {
      modeLabel: 'working tree vs HEAD',
      range: 'HEAD (working tree)',
      diffText: combined,
    };
  }

  const hasParent = Boolean(execGit(repoRoot, ['rev-parse', '--verify', 'HEAD~1']).trim());
  if (hasParent) {
    const diffText = execGit(repoRoot, [
      'diff',
      '--unified=3',
      '--no-color',
      'HEAD~1..HEAD',
    ]);
    return {
      modeLabel: 'HEAD~1..HEAD',
      range: 'HEAD~1..HEAD',
      diffText,
    };
  }

  const diffText = execGit(repoRoot, ['show', '--format=', '--unified=3', '--no-color', 'HEAD']);
  return {
    modeLabel: 'HEAD (initial commit)',
    range: 'HEAD',
    diffText,
  };
}

function parseUnifiedDiff(diffText) {
  const files = [];
  if (!diffText) return files;

  const lines = diffText.split('\n');
  let curFile = null;
  let curHunk = null;
  let oldLine = 0;
  let newLine = 0;

  for (const line of lines) {
    if (line.startsWith('diff --git ')) {
      const m = line.match(/^diff --git a\/(.+?) b\/(.+)$/);
      const oldPath = m ? m[1] : '';
      const newPath = m ? m[2] : '';
      curFile = {
        path: newPath || oldPath,
        oldPath,
        status: 'M',
        addedLines: [],
        removedLines: [],
        hunks: [],
      };
      files.push(curFile);
      curHunk = null;
      continue;
    }

    if (!curFile) continue;

    if (line.startsWith('new file mode ')) {
      curFile.status = 'A';
      continue;
    }
    if (line.startsWith('deleted file mode ')) {
      curFile.status = 'D';
      continue;
    }
    if (line.startsWith('rename to ')) {
      curFile.status = 'R';
      curFile.path = line.slice('rename to '.length).trim();
      continue;
    }
    if (line.startsWith('+++ b/')) {
      curFile.path = line.slice('+++ b/'.length).trim();
      continue;
    }
    if (line.startsWith('--- ') || line.startsWith('+++ ')) {
      continue;
    }

    const hunkMatch = line.match(/^@@ -(\d+)(?:,\d+)? \+(\d+)(?:,\d+)? @@(.*)$/);
    if (hunkMatch) {
      oldLine = Number(hunkMatch[1]);
      newLine = Number(hunkMatch[2]);
      curHunk = {
        header: hunkMatch[3].trim(),
        oldStart: oldLine,
        newStart: newLine,
        lines: [],
      };
      curFile.hunks.push(curHunk);
      continue;
    }

    if (!curHunk) continue;

    if (line.startsWith('+') && !line.startsWith('+++')) {
      const text = line.slice(1);
      curFile.addedLines.push({ lineNo: newLine, text, hunkHeader: curHunk.header });
      curHunk.lines.push({ type: '+', lineNo: newLine, text });
      newLine++;
    } else if (line.startsWith('-') && !line.startsWith('---')) {
      const text = line.slice(1);
      curFile.removedLines.push({ lineNo: oldLine, text, hunkHeader: curHunk.header });
      curHunk.lines.push({ type: '-', lineNo: oldLine, text });
      oldLine++;
    } else if (line.startsWith(' ')) {
      curHunk.lines.push({ type: ' ', lineNo: newLine, text: line.slice(1) });
      oldLine++;
      newLine++;
    }
  }

  return files;
}

// ---------------------------------------------------------------------------
// Backend File Index & Shared-Symbol Callsite Fan-out Resolver
// ---------------------------------------------------------------------------

function getCrateDirForFile(repoRoot, relPath) {
  const norm = toPosixPath(relPath);
  const m = norm.match(/^(crates\/[^/]+)\//);
  if (m) {
    return path.join(repoRoot, m[1]);
  }
  return repoRoot;
}

function listSourceFiles(dir, out = []) {
  let entries;
  try {
    entries = fs.readdirSync(dir, { withFileTypes: true });
  } catch {
    return out;
  }
  for (const ent of entries) {
    if (
      ent.name === 'target' ||
      ent.name === 'node_modules' ||
      ent.name === '.git' ||
      ent.name === 'tests' ||
      ent.name === 'build'
    ) {
      continue;
    }
    const full = path.join(dir, ent.name);
    if (ent.isDirectory()) {
      listSourceFiles(full, out);
    } else if (ent.isFile()) {
      const ext = path.extname(ent.name).toLowerCase();
      if (SOURCE_EXTENSIONS.has(ext)) {
        out.push(full);
      }
    }
  }
  return out;
}

function extractDeclNameFromLine(line) {
  const trimmed = line.trim();
  if (!trimmed || trimmed.startsWith('//') || trimmed.startsWith('*') || trimmed.startsWith('#')) {
    return null;
  }

  // C++ struct / class
  let m = line.match(/^(?:template\s*<[^>]*>\s*)?(?:struct|class)\s+([A-Za-z_]\w*)\b/);
  if (m) return m[1];

  // C++ top-level function
  m = line.match(
    /^(?:inline\s+|static\s+|virtual\s+|constexpr\s+)*[A-Za-z_][\w:<>,\s*&]+\s+([A-Za-z_]\w*)\s*\(/,
  );
  if (m && !['if', 'for', 'while', 'switch', 'return', 'catch', 'else'].includes(m[1])) {
    return m[1];
  }

  // Rust fn / struct / enum
  m = line.match(/^\s*(?:pub(?:\([^)]*\))?\s+)?(?:async\s+)?fn\s+([A-Za-z_]\w*)\b/);
  if (m) return m[1];
  m = line.match(/^\s*(?:pub(?:\([^)]*\))?\s+)?(?:struct|enum)\s+([A-Za-z_]\w*)\b/);
  if (m) return m[1];

  // Swift func / struct / class / actor / enum
  m = line.match(
    /^\s*(?:public\s+|private\s+|internal\s+|fileprivate\s+|open\s+|static\s+|override\s+|@\w+\s+)*(?:func|struct|class|actor|enum)\s+([A-Za-z_]\w*)\b/,
  );
  if (m) return m[1];

  // Kotlin fun / class / object
  m = line.match(
    /^\s*(?:(?:public|private|internal|override|suspend|inline|@Composable)\s+)*(?:fun|class|object)\s+([A-Za-z_]\w*)\b/,
  );
  if (m) return m[1];

  // JS/TS function / class
  m = line.match(/^\s*(?:export\s+)?(?:async\s+)?(?:function|class)\s+([A-Za-z_]\w*)\b/);
  if (m) return m[1];

  return null;
}

function findEnclosingSymbol(lines, lineIndex) {
  for (let i = lineIndex; i >= Math.max(0, lineIndex - 220); i--) {
    const l = lines[i];
    if (!l || l[0] === ' ' || l[0] === '\t') continue;
    const name = extractDeclNameFromLine(l);
    if (name) return name;
  }
  for (let i = lineIndex; i >= Math.max(0, lineIndex - 120); i--) {
    const name = extractDeclNameFromLine(lines[i]);
    if (name) return name;
  }
  return '(top-level)';
}

function findSymbolCallsites(repoRoot, crateDir, symbolName, maxResults = 12) {
  const files = listSourceFiles(crateDir);
  const symRe = new RegExp(`\\b${symbolName.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')}\\b`);
  const declRe = new RegExp(
    `^\\s*(?:(?:pub(?:\\([^)]*\\))?|inline|static|async|export|public|private|internal|override|explicit)\\s+)*(?:struct|class|enum|fn|func|fun|function|void|auto|[A-Za-z_][\\w:<>,\\s*&]+\\s+)${symbolName}\\s*(?:[:({<]|$)`,
  );

  const hits = [];
  const callers = new Set();

  for (const absFile of files) {
    let content;
    try {
      content = fs.readFileSync(absFile, 'utf8');
    } catch {
      continue;
    }
    if (!content.includes(symbolName)) continue;

    const relFile = toPosixPath(path.relative(repoRoot, absFile));
    const lines = content.split('\n');
    for (let i = 0; i < lines.length; i++) {
      const line = lines[i];
      if (!symRe.test(line)) continue;
      const trimmed = line.trim();
      if (trimmed.startsWith('//') || trimmed.startsWith('/*') || trimmed.startsWith('*')) {
        continue;
      }
      const enclosing = findEnclosingSymbol(lines, i);
      if (enclosing === symbolName || declRe.test(line)) {
        continue;
      }
      callers.add(enclosing);
      if (hits.length < maxResults) {
        hits.push({
          file: relFile,
          line: i + 1,
          caller: enclosing,
          snippet: trimmed.slice(0, 120),
        });
      }
    }
  }

  return {
    totalRefs: hits.length,
    uniqueCallers: [...callers],
    hits,
  };
}

function isTestOrDocsFile(relPath) {
  const norm = toPosixPath(relPath);
  if (isDocsOnlyRelPath(norm)) return true;
  if (/(?:^|\/)tests\//.test(norm)) return true;
  if (/(?:^|\/)tests\.\w+$/.test(norm)) return true;
  if (/_test\.\w+$|\.test\.\w+$/.test(norm)) return true;
  return false;
}

function isWatchdogOwnFile(relPath) {
  const norm = toPosixPath(relPath);
  return norm === 'scripts/bern-watchdog.mjs' || norm === 'scripts/bern-watchdog.test.mjs';
}

function findEnclosingSymbolInHunk(hunk, targetHunkLineIdx) {
  for (let i = targetHunkLineIdx; i >= 0; i--) {
    const hl = hunk.lines[i];
    if (hl.type === '-') continue;
    if (!hl.text || hl.text[0] === ' ' || hl.text[0] === '\t') continue;
    const name = extractDeclNameFromLine(hl.text);
    if (name) return name;
  }
  if (hunk.header) {
    const fromHeader = extractDeclNameFromLine(hunk.header);
    if (fromHeader) return fromHeader;
  }
  return null;
}

// ---------------------------------------------------------------------------
// Core Static Impact Scanner (6 Detectors)
// ---------------------------------------------------------------------------

function runAudit(repoRoot, opts = {}) {
  const cfg = opts.cfg || DEFAULT_CONFIG;
  const resolvedRepo = path.resolve(repoRoot);
  const headSha = getRepoHeadSha(resolvedRepo);
  const { modeLabel, range, diffText } = getDiffTextForRepo(resolvedRepo, opts.range || '');

  const diffSignature = crypto
    .createHash('sha256')
    .update(`${resolvedRepo}\n${headSha}\n${range}\n${diffText}`)
    .digest('hex')
    .slice(0, 16);

  const files = parseUnifiedDiff(diffText);
  const coreFiles = files.filter((f) => !isDocsOnlyRelPath(f.path));
  const docsFiles = files.filter((f) => isDocsOnlyRelPath(f.path));

  const findings = {
    sharedSurface: [],
    headerTitleBar: [],
    windowInputLayout: [],
    nativeBoundary: [],
    backendCoverage: {
      touchedBackends: [],
      untouchedBackends: [],
      touchedCoreCrates: [],
      docsOutOfSync: [],
      severity: 'INFO',
    },
    leaks: [],
  };

  const touchedSharedSymbols = new Map();
  const maxSnippets = Number(cfg.maxReportSnippetLines) || 10;
  const maxCallsites = Number(cfg.maxCallsitesPerSymbol) || 12;
  const forbiddenMatchers = loadForbiddenMatchers();

  const diskLinesCache = new Map();
  function getDiskEnclosingSymbol(relPath, lineNo) {
    const abs = path.join(resolvedRepo, relPath);
    if (!diskLinesCache.has(abs)) {
      try {
        diskLinesCache.set(abs, fs.readFileSync(abs, 'utf8').split('\n'));
      } catch {
        diskLinesCache.set(abs, null);
      }
    }
    const lines = diskLinesCache.get(abs);
    if (!lines || lineNo <= 0 || lineNo > lines.length) return null;
    return findEnclosingSymbol(lines, lineNo - 1);
  }

  for (const file of files) {
    const relPath = toPosixPath(file.path);
    const crateDir = getCrateDirForFile(resolvedRepo, relPath);
    const skipCodeHeuristics = isTestOrDocsFile(relPath) || isWatchdogOwnFile(relPath);

    // --- Detector 6: Local machine path leaks & optional private forbidden names ---
    for (const added of file.addedLines) {
      for (const pathHit of detectMachinePathLeaks(added.text)) {
        findings.leaks.push({
          severity: 'CRITICAL',
          kind: pathHit.kind,
          label: pathHit.label,
          file: relPath,
          line: added.lineNo,
          snippet: added.text.trim().slice(0, 140),
        });
      }
      for (const fm of forbiddenMatchers) {
        if (fm.re.test(added.text)) {
          findings.leaks.push({
            severity: 'CRITICAL',
            kind: 'forbidden-name',
            label: fm.label,
            file: relPath,
            line: added.lineNo,
            snippet: added.text.trim().slice(0, 140),
          });
        }
      }
    }

    if (skipCodeHeuristics) continue;

    // --- Detector 1: Shared overlay / backdrop / material / theme defaults ---
    for (const hunk of file.hunks) {
      for (let hIdx = 0; hIdx < hunk.lines.length; hIdx++) {
        const hl = hunk.lines[hIdx];
        if (hl.type !== '+') continue;
        const trimmed = hl.text.trim();
        if (trimmed.startsWith('//') || trimmed.startsWith('/*') || trimmed.startsWith('*')) {
          continue;
        }

        const matchedSyms = [];
        for (const sym of SHARED_SURFACE_SYMBOLS) {
          if (new RegExp(`\\b${sym}\\b`).test(hl.text)) {
            matchedSyms.push(sym);
          }
        }
        const matchedProps = [];
        for (const prop of SHARED_SURFACE_PROPS) {
          if (new RegExp(`\\b${prop}\\b`).test(hl.text)) {
            matchedProps.push(prop);
          }
        }

        if (matchedSyms.length > 0 || matchedProps.length > 0) {
          let enclosing = findEnclosingSymbolInHunk(hunk, hIdx);
          if (!enclosing && !opts.range) {
            enclosing = getDiskEnclosingSymbol(relPath, hl.lineNo);
          }
          const symbolsToTrack = new Set(matchedSyms);
          if (matchedProps.length > 0 && enclosing && enclosing !== '(top-level)') {
            symbolsToTrack.add(enclosing);
          }
          if (symbolsToTrack.size === 0 && matchedProps.length > 0) {
            symbolsToTrack.add(matchedProps[0]);
          }

          for (const sym of symbolsToTrack) {
            const key = `${crateDir}::${sym}`;
            if (!touchedSharedSymbols.has(key)) {
              touchedSharedSymbols.set(key, {
                crateDir,
                symbol: sym,
                props: new Set(),
                files: new Set(),
                snippets: [],
              });
            }
            const rec = touchedSharedSymbols.get(key);
            rec.files.add(relPath);
            for (const p of matchedProps) rec.props.add(p);
            if (rec.snippets.length < maxSnippets) {
              rec.snippets.push({
                file: relPath,
                line: hl.lineNo,
                text: trimmed.slice(0, 140),
              });
            }
          }
        }
      }
    }

    // --- Detector 2: Shared header / titlebar / overlay page / zeroed margin & spacing ---
    const fileHeaderHits = [];
    for (const hunk of file.hunks) {
      const removedPositiveReceivers = new Set();
      for (const l of hunk.lines) {
        if (l.type !== '-') continue;
        const m = l.text.match(
          /([A-Za-z_][\w.>-]*)\.(?:Margin|Spacing|Padding)\s*\([^)]*[1-9]/,
        );
        if (m) removedPositiveReceivers.add(m[1]);
      }

      for (const hl of hunk.lines) {
        if (hl.type !== '+') continue;
        const trimmed = hl.text.trim();
        if (trimmed.startsWith('//') || trimmed.startsWith('/*') || trimmed.startsWith('*')) {
          continue;
        }

        const matchedTags = [];
        for (const pat of HEADER_TITLEBAR_PATTERNS) {
          if (pat.re.test(hl.text)) {
            matchedTags.push(pat.name);
          }
        }

        const isSpacingZero =
          /\.Spacing\s*\(\s*(?:0(?:\.0)?f?|[^)]*\?\s*0(?:\.0)?\s*:)\s*\)/.test(hl.text);
        const isAllZeroThickness =
          /Thickness\s*\{\s*0(?:\.0)?\s*,\s*0(?:\.0)?\s*,\s*0(?:\.0)?\s*,\s*0(?:\.0)?\s*\}/.test(
            hl.text,
          );
        const isConditionalZeroMargin =
          /\.(?:Margin|Padding)\s*\([^)]*\?\s*0(?:\.0)?\s*:/.test(hl.text);
        const isHeaderBarZeroMargin =
          /\b(?:bar|tools|leadingTools|overlayPage|grid|titleBar)\b[^;\n]*\.Margin\s*\([^)]*Thickness\s*\{\s*0(?:\.0)?\s*,\s*0(?:\.0)?\s*,/.test(
            hl.text,
          );
        const receiverMatch = hl.text.match(
          /([A-Za-z_][\w.>-]*)\.(?:Margin|Spacing|Padding)\s*\(/,
        );
        const receiverZeroedFromPositive = Boolean(
          receiverMatch &&
            removedPositiveReceivers.has(receiverMatch[1]) &&
            /(?:Spacing\s*\(\s*0|Thickness\s*\{[^}]*\b0(?:\.0)?\b|\?\s*0(?:\.0)?\s*:)/.test(
              hl.text,
            ),
        );

        const isZeroedTransition =
          isSpacingZero ||
          isConditionalZeroMargin ||
          isHeaderBarZeroMargin ||
          receiverZeroedFromPositive ||
          (isAllZeroThickness &&
            /\b(?:bar|tools|leadingTools|overlayPage|titleBar|inTitleBar|back|header)\b/i.test(
              hl.text,
            ));

        if (matchedTags.length > 0 || isZeroedTransition) {
          if (
            !isZeroedTransition &&
            matchedTags.length === 1 &&
            matchedTags[0] === 'Thickness{0,...}' &&
            !isAllZeroThickness
          ) {
            continue;
          }

          const isHigh =
            isZeroedTransition ||
            matchedTags.some((t) =>
              [
                'PlaceUnifiedHeader',
                'PlaceHeader',
                'FitTitleBarInsets',
                'inTitleBar',
                'overlayPage',
                'bar.Margin',
                'tools.Margin',
                'leadingTools',
                'Spacing(0)',
                'NavigationSplitView',
                'NSToolbar',
                'sidebarToggle',
                'chrome: unified',
              ].includes(t),
            );

          fileHeaderHits.push({
            severity: isHigh ? 'HIGH' : 'MEDIUM',
            file: relPath,
            line: hl.lineNo,
            tags: matchedTags,
            zeroedMarginOrSpacing: isZeroedTransition,
            snippet: trimmed.slice(0, 140),
          });
        }
      }
    }
    if (fileHeaderHits.length > 0) {
      const zeroHits = fileHeaderHits.filter((h) => h.zeroedMarginOrSpacing);
      const allTags = [...new Set(fileHeaderHits.flatMap((h) => h.tags))];
      const hasHigh = fileHeaderHits.some((h) => h.severity === 'HIGH');
      findings.headerTitleBar.push({
        severity: hasHigh ? 'HIGH' : 'MEDIUM',
        file: relPath,
        tags: allTags,
        zeroedCount: zeroHits.length,
        totalHits: fileHeaderHits.length,
        snippets: [
          ...zeroHits.slice(0, 6),
          ...fileHeaderHits.filter((h) => !h.zeroedMarginOrSpacing).slice(0, 6),
        ].slice(0, maxSnippets),
      });
    }

    // --- Detector 3: Desktop window / fullscreen / immersive / focus / wheel / layout ---
    const winHits = [];
    for (const added of file.addedLines) {
      const trimmed = added.text.trim();
      if (trimmed.startsWith('//') || trimmed.startsWith('/*') || trimmed.startsWith('*')) {
        continue;
      }
      for (const pat of WINDOW_INPUT_HIGH_PATTERNS) {
        if (pat.re.test(added.text)) {
          winHits.push({
            severity: 'HIGH',
            tag: pat.name,
            line: added.lineNo,
            snippet: trimmed.slice(0, 140),
          });
        }
      }
      for (const pat of WINDOW_INPUT_MEDIUM_PATTERNS) {
        if (pat.re.test(added.text)) {
          winHits.push({
            severity: 'MEDIUM',
            tag: pat.name,
            line: added.lineNo,
            snippet: trimmed.slice(0, 140),
          });
        }
      }
    }
    if (winHits.length > 0) {
      const tags = [...new Set(winHits.map((h) => h.tag))];
      const hasHigh = winHits.some((h) => h.severity === 'HIGH');
      findings.windowInputLayout.push({
        severity: hasHigh ? 'HIGH' : 'MEDIUM',
        file: relPath,
        tags,
        totalHits: winHits.length,
        snippets: winHits.slice(0, maxSnippets),
      });
    }

    // --- Detector 4: Native control boundary heuristics ---
    const nativeHits = [];
    for (const added of file.addedLines) {
      const trimmed = added.text.trim();
      if (trimmed.startsWith('//') || trimmed.startsWith('/*') || trimmed.startsWith('*')) {
        continue;
      }
      for (const pat of NATIVE_BOUNDARY_PATTERNS) {
        if (pat.re.test(added.text)) {
          nativeHits.push({
            severity: 'HIGH',
            tag: pat.name,
            line: added.lineNo,
            snippet: trimmed.slice(0, 140),
          });
        }
      }
    }
    if (nativeHits.length > 0) {
      findings.nativeBoundary.push({
        severity: 'HIGH',
        file: relPath,
        tags: [...new Set(nativeHits.map((h) => h.tag))],
        snippets: nativeHits.slice(0, maxSnippets),
      });
    }
  }

  // Finalize Detector 1 with 1-hop & 2-hop callsite fan-out analysis
  for (const rec of touchedSharedSymbols.values()) {
    const cs = findSymbolCallsites(resolvedRepo, rec.crateDir, rec.symbol, maxCallsites);

    const secondHopCallers = new Set();
    for (const caller of cs.uniqueCallers) {
      if (['ThemeMenu', 'MakePopover', 'AttachSearchResults', 'PresenterTheme'].includes(caller)) {
        const subCs = findSymbolCallsites(resolvedRepo, rec.crateDir, caller, 8);
        for (const c2 of subCs.uniqueCallers) {
          if (c2 !== rec.symbol && !cs.uniqueCallers.includes(c2)) {
            secondHopCallers.add(`${caller} -> ${c2}`);
          }
        }
      }
    }

    const isHigh =
      cs.uniqueCallers.length >= 2 ||
      rec.props.size > 0 ||
      SHARED_SURFACE_SYMBOLS.includes(rec.symbol);

    findings.sharedSurface.push({
      severity: isHigh ? 'HIGH' : 'MEDIUM',
      symbol: rec.symbol,
      props: [...rec.props],
      modifiedFiles: [...rec.files],
      callsiteCount: cs.totalRefs,
      uniqueCallers: cs.uniqueCallers,
      secondHopCallers: [...secondHopCallers].slice(0, 8),
      callsites: cs.hits,
      snippets: rec.snippets,
    });
  }
  findings.sharedSurface.sort((a, b) => b.uniqueCallers.length - a.uniqueCallers.length);

  // --- Detector 5: Seven-Backend Coverage Matrix & Bilingual Docs Sync ---
  const backendCounts = new Map();
  for (const b of BACKEND_DEFS) backendCounts.set(b.id, 0);
  const touchedCoreSet = new Set();

  const enDocs = new Set();
  const zhDocs = new Set();

  for (const file of files) {
    const norm = toPosixPath(file.path);
    for (const b of BACKEND_DEFS) {
      if (b.prefixes.some((p) => norm.startsWith(p))) {
        backendCounts.set(b.id, (backendCounts.get(b.id) || 0) + 1);
      }
    }
    for (const p of SHARED_CORE_PREFIXES) {
      if (norm.startsWith(p)) {
        touchedCoreSet.add(p.replace(/^crates\/|\/$/g, ''));
      }
    }
    if (norm.startsWith('Docs/zh-CN/')) {
      zhDocs.add(norm.slice('Docs/zh-CN/'.length));
    } else if (norm.startsWith('Docs/')) {
      enDocs.add(norm.slice('Docs/'.length));
    }
  }

  for (const b of BACKEND_DEFS) {
    const cnt = backendCounts.get(b.id) || 0;
    if (cnt > 0) {
      findings.backendCoverage.touchedBackends.push({ id: b.id, label: b.label, fileCount: cnt });
    } else {
      findings.backendCoverage.untouchedBackends.push({ id: b.id, label: b.label });
    }
  }
  findings.backendCoverage.touchedCoreCrates = [...touchedCoreSet];

  for (const doc of enDocs) {
    if (!zhDocs.has(doc)) {
      findings.backendCoverage.docsOutOfSync.push({
        present: `Docs/${doc}`,
        missing: `Docs/zh-CN/${doc}`,
      });
    }
  }
  for (const doc of zhDocs) {
    if (!enDocs.has(doc)) {
      findings.backendCoverage.docsOutOfSync.push({
        present: `Docs/zh-CN/${doc}`,
        missing: `Docs/${doc}`,
      });
    }
  }

  if (
    (findings.backendCoverage.touchedCoreCrates.length > 0 &&
      findings.backendCoverage.untouchedBackends.length > 0) ||
    findings.backendCoverage.docsOutOfSync.length > 0
  ) {
    findings.backendCoverage.severity = 'MEDIUM';
  }

  // Overall risk level
  let riskLevel = 'CLEAN';
  if (findings.leaks.length > 0) {
    riskLevel = 'CRITICAL';
  } else if (
    findings.sharedSurface.some((x) => x.severity === 'HIGH') ||
    findings.headerTitleBar.some((x) => x.severity === 'HIGH') ||
    findings.windowInputLayout.some((x) => x.severity === 'HIGH') ||
    findings.nativeBoundary.length > 0
  ) {
    riskLevel = 'HIGH';
  } else if (
    findings.sharedSurface.length > 0 ||
    findings.headerTitleBar.length > 0 ||
    findings.windowInputLayout.length > 0 ||
    findings.backendCoverage.severity === 'MEDIUM'
  ) {
    riskLevel = 'MEDIUM';
  } else if (coreFiles.length > 0) {
    riskLevel = 'LOW';
  }

  return {
    repoRoot: resolvedRepo,
    headSha,
    modeLabel,
    range,
    diffSignature,
    generatedAt: new Date().toISOString(),
    riskLevel,
    stats: {
      totalChangedFiles: files.length,
      coreChangedFiles: coreFiles.length,
      docsChangedFiles: docsFiles.length,
      changedFilePaths: files.map((f) => toPosixPath(f.path)),
    },
    findings,
  };
}

// ---------------------------------------------------------------------------
// Bilingual Markdown Report Renderer
// ---------------------------------------------------------------------------

function renderMarkdownReport(report) {
  const lines = [];
  const f = report.findings;

  lines.push('# Bern Watchdog Static Impact Report / Bern 静态影响面审计报告');
  lines.push('');
  lines.push(`- **Diff Range / 对比范围**: \`${report.modeLabel}\` (HEAD: \`${report.headSha.slice(0, 12) || 'unknown'}\`)`);
  lines.push(`- **Diff Signature / 签名**: \`${report.diffSignature}\``);
  lines.push(`- **Overall Risk Level / 综合风险等级**: **${report.riskLevel}**`);
  lines.push(
    `- **Changed Files / 改动统计**: ${report.stats.totalChangedFiles} total (${report.stats.coreChangedFiles} code/templates, ${report.stats.docsChangedFiles} docs)`,
  );
  lines.push(`- **Generated At / 生成时间**: ${report.generatedAt}`);
  lines.push('');

  // Section 6 (Critical first if triggered)
  if (f.leaks.length > 0) {
    lines.push('## [CRITICAL] Local Path & Private Name Leak Check / 本机路径与私有名称泄露检测');
    lines.push('');
    lines.push('The following added lines contain local absolute paths or configured forbidden terms and **must be removed immediately** / 以下新增行检测到本机绝对路径或配置的禁用词，**必须立即清除**：');
    lines.push('');
    for (const hit of f.leaks) {
      lines.push(`- **[${hit.kind}] ${hit.label}** at \`${hit.file}:${hit.line}\`: \`${hit.snippet}\``);
    }
    lines.push('');
  }

  // Section 1: Shared surface/backdrop/theme
  lines.push('## 1. Shared Surface, Backdrop & Theme Defaults / 共享浮层·材质·主题默认参数改动');
  lines.push('');
  if (f.sharedSurface.length === 0) {
    lines.push('- No shared surface/backdrop/theme default mutations detected / 未命中共享浮层/材质/主题默认参数改动。');
  } else {
    for (const item of f.sharedSurface) {
      const callerStr =
        item.uniqueCallers.length > 0
          ? item.uniqueCallers.map((c) => `\`${c}\``).join(', ')
          : '(no other callers in crate / 未在同 crate 检出其他调用点)';
      const propNote =
        item.props.length > 0 ? ` | props / 属性: ${item.props.map((p) => `\`${p}\``).join(', ')}` : '';
      lines.push(
        `- **[${item.severity}] \`${item.symbol}\`** (${item.callsiteCount} refs, callers / 共用调用方: ${callerStr}${propNote})`,
      );
      if (item.secondHopCallers.length > 0) {
        lines.push(
          `  - 2nd-hop callers / 二级波及调用链: ${item.secondHopCallers.map((c) => `\`${c}\``).join(', ')}`,
        );
      }
      lines.push(`  - Modified files / 改动文件: ${item.modifiedFiles.map((m) => `\`${m}\``).join(', ')}`);
      for (const s of item.snippets.slice(0, 6)) {
        lines.push(`  - \`${s.file}:${s.line}\`: \`${s.text}\``);
      }
      if (item.callsites.length > 0) {
        lines.push('  - Key callsites / 关键调用点:');
        for (const c of item.callsites.slice(0, 6)) {
          lines.push(`    - \`${c.caller}\` (\`${c.file}:${c.line}\`): \`${c.snippet}\``);
        }
      }
    }
  }
  lines.push('');

  // Section 2: Header / TitleBar / Zeroed Margin & Spacing
  lines.push('## 2. Shared Header, TitleBar & Zeroed Margin/Spacing / 共享标题栏·覆盖页顶栏·边距间距归零检测');
  lines.push('');
  if (f.headerTitleBar.length === 0) {
    lines.push('- No shared header/titlebar or zeroed margin/spacing mutations detected / 未命中共享标题栏/顶栏或边距间距归零改动。');
  } else {
    for (const item of f.headerTitleBar) {
      const zeroNote =
        item.zeroedCount > 0 ? ` | **zeroed margin/spacing / 边距间距归零: ${item.zeroedCount}**` : '';
      lines.push(
        `- **[${item.severity}] \`${item.file}\`** (tags: ${item.tags.map((t) => `\`${t}\``).join(', ')} | hits: ${item.totalHits}${zeroNote})`,
      );
      for (const s of item.snippets.slice(0, 6)) {
        const prefix = s.zeroedMarginOrSpacing ? '[归零] ' : '';
        lines.push(`  - ${prefix}\`${s.file}:${s.line}\`: \`${s.snippet}\``);
      }
    }
  }
  lines.push('');

  // Section 3: Desktop window / fullscreen / immersive / focus / wheel / layout
  lines.push('## 3. Window, Fullscreen, Immersive, Input & Layout / 桌面窗口·全屏·沉浸·焦点·滚轮·布局写回高危区');
  lines.push('');
  if (f.windowInputLayout.length === 0) {
    lines.push('- No high-risk window/fullscreen/immersive/input/layout hits / 未命中桌面窗口/全屏/沉浸/输入/布局写回高危区。');
  } else {
    for (const item of f.windowInputLayout) {
      lines.push(
        `- **[${item.severity}] \`${item.file}\`** (tags: ${item.tags.map((t) => `\`${t}\``).join(', ')} | hits: ${item.totalHits})`,
      );
      for (const s of item.snippets.slice(0, 5)) {
        lines.push(`  - [${s.tag}] \`${item.file}:${s.line}\`: \`${s.snippet}\``);
      }
    }
  }
  lines.push('');

  // Section 4: Native boundary
  lines.push('## 4. Native Control Boundary Heuristics / 原生控件边界启发式检查');
  lines.push('');
  if (f.nativeBoundary.length === 0) {
    lines.push('- No native-control boundary violations detected / 未命中违反原生控件边界的高危信号。');
  } else {
    for (const item of f.nativeBoundary) {
      lines.push(
        `- **[${item.severity}] \`${item.file}\`** (signals: ${item.tags.map((t) => `\`${t}\``).join(', ')})`,
      );
      for (const s of item.snippets.slice(0, 5)) {
        lines.push(`  - [${s.tag}] \`${item.file}:${s.line}\`: \`${s.snippet}\``);
      }
    }
  }
  lines.push('');

  // Section 5: Backend coverage & docs sync
  const totalBackends = BACKEND_DEFS.length;
  lines.push('## 5. Seven-Backend Coverage Matrix & Bilingual Docs Sync / 七后端覆盖矩阵与双语文档同步');
  lines.push('');
  const bc = f.backendCoverage;
  lines.push(
    `- **Touched Backends / 已改动后端 (${bc.touchedBackends.length}/${totalBackends})**: ${
      bc.touchedBackends.length > 0
        ? bc.touchedBackends.map((b) => `\`${b.id}\` (${b.fileCount} files)`).join(', ')
        : 'none / 无'
    }`,
  );
  lines.push(
    `- **Untouched Backends / 未改动后端 (${bc.untouchedBackends.length}/${totalBackends})**: ${
      bc.untouchedBackends.length > 0
        ? bc.untouchedBackends.map((b) => `\`${b.id}\``).join(', ')
        : `none (all ${totalBackends} covered) / 无（七后端全覆盖）`
    }`,
  );
  if (bc.touchedCoreCrates.length > 0) {
    lines.push(
      `- **Touched Shared Core Crates / 涉及共享核心 Crate**: ${bc.touchedCoreCrates.map((c) => `\`${c}\``).join(', ')}`,
    );
  }
  if (bc.docsOutOfSync.length > 0) {
    lines.push('- **[MEDIUM] Bilingual Docs Out of Sync / 双语文档不同步**:');
    for (const d of bc.docsOutOfSync) {
      lines.push(`  - Changed \`${d.present}\`, missing counterpart \`${d.missing}\``);
    }
  } else {
    lines.push('- Bilingual Docs Sync / 双语文档同步状态: OK (no single-language drift / 无单语遗漏).');
  }
  lines.push('');

  // Section 6 status if clean
  if (f.leaks.length === 0) {
    lines.push('## 6. Local Path & Private Name Leak Check / 本机路径与私有名称泄露检测');
    lines.push('');
    lines.push('- No local absolute path leaks or configured forbidden names detected / 未在新增行中检出本机路径或私有禁用词泄露。');
    lines.push('');
  }

  // Checklist for Bern Watchdog Auditor
  lines.push('## Six-Dimension Blind Audit Checklist / 给 `Bern Watchdog Auditor` 的六维盲审检查清单');
  lines.push('');
  lines.push('1. **Shared Surface & Material Spillover / 共享组件与材质外溢**: If `ThemedAcrylicBackdrop` / `ThemeMenu` / `PresenterTheme` or similar shared helpers changed, inspect every shared caller (Popover, Menu, SearchResults, ContextMenu) in light & dark themes for washed-out tint, opacity loss, or contrast regression.');
  lines.push('2. **Header / Overlay Page / Zeroed Spacing / 标题栏与覆盖页间距回归**: If `inTitleBar` / `overlayPage` / `PlaceHeader` / `FitTitleBarInsets` or zeroed `Margin`/`Spacing` changed, verify normal pages, overlay pages, non-titlebar layouts, and `chrome: unified` alignment.');
  lines.push('3. **Window / Fullscreen / Immersive / Input / 窗口全屏与输入回归**: Check fullscreen enter/exit, immersive drag region restoration, titlebar restoration, wheel pass-through, focus, and shortcuts.');
  lines.push('4. **Native Control Boundary / 原生控件边界**: Confirm system controls (`NSToolbar`, `NavigationSplitView`, WinUI `TitleBar`, etc.) were not replaced with custom-drawn fakes or single-app hacks.');
  lines.push(`5. **Cross-Backend & Bilingual Docs Sync / 跨端覆盖与双语文档同步**: If shared IR/Compiler/TargetAPI changed, confirm all ${totalBackends} backends handle or degrade safely and \`Docs/\` stays in sync with \`Docs/zh-CN/\`.`);
  lines.push('6. **No Leaks & Root-Cause Cleanliness / 零路径与项目名泄露**: Confirm no machine-specific paths, private application names, debug leftovers, or silent workarounds were introduced.');
  lines.push('');

  return `${lines.join('\n')}\n`;
}

// ---------------------------------------------------------------------------
// Stop Reason Formatter
// ---------------------------------------------------------------------------

function buildStopReason(report, reportPath) {
  const f = report.findings;
  const highlights = [];

  if (f.leaks.length > 0) {
    const labels = [...new Set(f.leaks.map((x) => `${x.kind}:${x.label}`))].slice(0, 5).join(', ');
    highlights.push(`[CRITICAL] 新增行检测到本机路径或禁用词泄露: ${labels}`);
  }
  if (f.sharedSurface.length > 0) {
    const top = f.sharedSurface
      .slice(0, 3)
      .map((s) => {
        const callers =
          s.uniqueCallers.length > 0 ? `（共用: ${s.uniqueCallers.slice(0, 4).join(', ')}）` : '';
        return `${s.symbol}${callers}`;
      })
      .join('；');
    highlights.push(`共享浮层/材质/主题参数改动: ${top}`);
  }
  if (f.headerTitleBar.length > 0) {
    const zeroTotal = f.headerTitleBar.reduce((acc, x) => acc + x.zeroedCount, 0);
    const files = f.headerTitleBar
      .slice(0, 3)
      .map((x) => path.posix.basename(x.file))
      .join(', ');
    highlights.push(
      `标题栏/覆盖页顶栏改动（${files}${zeroTotal > 0 ? `，含 ${zeroTotal} 处边距/间距归零` : ''}）`,
    );
  }
  if (f.windowInputLayout.length > 0) {
    const tags = [...new Set(f.windowInputLayout.flatMap((x) => x.tags))].slice(0, 5).join(', ');
    highlights.push(`窗口/全屏/沉浸/输入高危区改动（${tags}）`);
  }
  if (f.nativeBoundary.length > 0) {
    const tags = [...new Set(f.nativeBoundary.flatMap((x) => x.tags))].slice(0, 4).join(', ');
    highlights.push(`原生控件边界信号（${tags}）`);
  }
  if (f.backendCoverage.docsOutOfSync.length > 0) {
    highlights.push(`双语文档不同步（${f.backendCoverage.docsOutOfSync.length} 处）`);
  }

  const touchedB = f.backendCoverage.touchedBackends.map((b) => b.id).join(', ') || '核心/通用';
  const riskSummary =
    highlights.length > 0
      ? `静态扫描命中高危项：${highlights.join(' | ')}。`
      : `静态扫描未命中高危特征（仍需按规范核对回归影响面）。`;

  return (
    `[Bern Watchdog] 检测到本轮任务改动了 Bern 框架（共 ${report.stats.totalChangedFiles} 个文件，涉及后端: ${touchedB}，风险等级: ${report.riskLevel}，签名: ${report.diffSignature}），尚未执行任务完成后看门狗调查。` +
    `${riskSummary}` +
    `完整静态审计报告已写入：${reportPath}（也可手动运行 \`node scripts/bern-watchdog.mjs audit\` 复查）。` +
    `请依据仓库根 \`AGENTS.md\` 与 \`.agents/skills/bern-regression-guard/SKILL.md\` 立即执行以下三步后再结束本轮：\n` +
    `1. 派发独立只读 \`research\` 子代理（\`Role: "Bern Watchdog Auditor"\`）读取上述报告及对应 git diff（范围 \`${report.modeLabel}\`），执行 6 维盲审并输出 \`PASS / WARN / FAIL\`；\n` +
    `2. 若发现真实回归（\`FAIL\`），先修复根因或向用户说明权衡后再结束；若为 \`PASS / WARN\`，关闭该只读子代理；\n` +
    `3. 【重要·保留完整用户汇报】Stop 钩子已拦截你上一条草稿回复，用户通常只能看到本轮放行后的最终回复。审计放行后输出的最终回复必须是面向用户的**完整、自包含答复**（完整说明问题根因、修复改动、影响范围与验证状态），再在末尾附上简明看门狗调查结论；**严禁只回复“看门狗已通过/复核完成”而省略问题根因和主体说明**。`
  );
}

// ---------------------------------------------------------------------------
// Mode Handlers
// ---------------------------------------------------------------------------

function handlePostTool(payload, cfg) {
  if (!cfg.enabled || cfg.trackPostToolUse === false) return {};
  if (hasToolError(payload)) return {};

  const conversationId = String(payload.conversationId || '').toLowerCase();
  if (!conversationId) return {};

  const tc = payload.toolCall || {};
  const toolName = String(tc.name || '');
  const args = tc.args || {};
  const stepIdx = typeof payload.stepIdx === 'number' ? payload.stepIdx : -1;

  let dirtyRepo = null;
  let relFile = null;
  let isDocsOnly = false;
  let isCodeMutation = true;
  let hadCommitOrMerge = false;

  if (toolName === 'edit_file' || toolName === 'write_file') {
    const targetPath = String(
      unwrapArg(args.Path ?? args.path ?? args.TargetFile ?? '') || '',
    );
    const repo = findBernRepoForPath(targetPath, cfg.defaultBernRepo);
    if (!repo) return {};
    dirtyRepo = repo;
    relFile = toPosixPath(path.relative(repo, path.resolve(targetPath)));
    isDocsOnly = isDocsOnlyRelPath(relFile);
  } else if (toolName === 'run_command') {
    const cmd = String(
      unwrapArg(args.CommandLine ?? args.commandLine ?? args.command ?? '') || '',
    );
    const cwd = String(payload.cwd || unwrapArg(args.Cwd ?? args.cwd ?? '') || '');
    const analysis = analyzeCommandForBernMutation(cmd, cwd, cfg.defaultBernRepo);
    if (!analysis.isBernWrite || !analysis.bernRepo) return {};
    dirtyRepo = analysis.bernRepo;
    isCodeMutation = Boolean(analysis.isCodeMutation);
    hadCommitOrMerge = analysis.isCommitOrMerge;
  } else {
    return {};
  }

  const statePath = getStatePath();
  const state = loadState(statePath);
  const prev = state.conversations[conversationId] || {
    bernRepos: [],
    touchedFiles: [],
    docsOnlyFiles: [],
    hasCoreChanges: false,
    lastDirtyStepIdx: -1,
    lastDirtyAt: 0,
    hadCommitOrMerge: false,
    lastBlockedSignature: null,
    updatedAt: 0,
  };

  addUnique(prev.bernRepos, dirtyRepo);

  const shouldMarkDirty = isCodeMutation && (!isDocsOnly || Boolean(cfg.blockDocsOnlyChanges));
  if (relFile) {
    if (isDocsOnly) {
      addUnique(prev.docsOnlyFiles, relFile);
    } else {
      addUnique(prev.touchedFiles, relFile);
      prev.hasCoreChanges = true;
    }
  } else {
    prev.hasCoreChanges = true;
  }

  if (hadCommitOrMerge) {
    prev.hadCommitOrMerge = true;
  }

  if (shouldMarkDirty) {
    if (stepIdx >= 0) {
      prev.lastDirtyStepIdx = Math.max(prev.lastDirtyStepIdx ?? -1, stepIdx);
    }
    prev.lastDirtyAt = Date.now();
  }
  prev.updatedAt = Date.now();

  state.conversations[conversationId] = prev;
  saveState(statePath, state);

  return {};
}

function resolveReportPath(payload, conversationId) {
  if (payload.artifactDirectoryPath && typeof payload.artifactDirectoryPath === 'string') {
    return path.join(payload.artifactDirectoryPath, 'scratch', 'bern_watchdog_report.md');
  }
  const txPath = String(payload.transcriptPath || '');
  if (txPath && txPath.includes(`${path.sep}.system_generated${path.sep}logs${path.sep}`)) {
    const convDir = path.resolve(path.dirname(txPath), '..', '..');
    return path.join(convDir, 'scratch', 'bern_watchdog_report.md');
  }
  const safeId = (conversationId || 'unknown').replace(/[^a-zA-Z0-9_-]/g, '_');
  const stateDir = path.dirname(getStatePath());
  return path.join(stateDir, 'reports', `${safeId}.md`);
}

function handleStop(payload, cfg) {
  if (!cfg.enabled || !cfg.enforceOnStop) return {};

  if (payload.continuationActive === true) return {};
  if (payload.terminationReason && payload.terminationReason !== 'NO_TOOL_CALL') return {};
  if (payload.fullyIdle === false) return {};

  if (typeof payload.lastUserInput === 'string' && SELF_RECURSION_RE.test(payload.lastUserInput)) {
    return {};
  }

  const conversationId = String(payload.conversationId || '').toLowerCase();
  const transcriptPath = String(payload.transcriptPath || '');

  const statePath = getStatePath();
  const state = loadState(statePath);
  const convState = conversationId ? state.conversations[conversationId] || null : null;

  const tx = parseTranscript(transcriptPath, cfg);
  if (tx.isWatchdogSelf) {
    return {};
  }

  const hasCoreChanges = Boolean(
    convState?.hasCoreChanges ||
      convState?.hadCommitOrMerge ||
      tx.coreTouchedFiles.size > 0 ||
      tx.hadCommitOrMerge,
  );
  const hasDocsChanges = Boolean(
    (convState?.docsOnlyFiles?.length || 0) > 0 || tx.docsTouchedFiles.size > 0,
  );
  const isDirty = hasCoreChanges || (Boolean(cfg.blockDocsOnlyChanges) && hasDocsChanges);

  if (!isDirty) {
    return {};
  }

  const repoSet = new Set();
  for (const r of convState?.bernRepos || []) {
    if (isBernRepoRoot(r)) repoSet.add(path.resolve(r));
  }
  for (const r of tx.bernRepos) {
    if (isBernRepoRoot(r)) repoSet.add(path.resolve(r));
  }
  if (repoSet.size === 0) {
    const fallbackDirs = [
      payload.cwd,
      ...(Array.isArray(payload.workspacePaths) ? payload.workspacePaths : []),
    ].filter(Boolean);
    for (const d of fallbackDirs) {
      const r = findBernRepoForPath(String(d), cfg.defaultBernRepo);
      if (r) repoSet.add(r);
    }
  }
  if (repoSet.size === 0) {
    return {};
  }

  const primaryRepo = [...repoSet][0];
  const effectiveLastDirtyStepIdx = Math.max(
    convState?.lastDirtyStepIdx ?? -1,
    tx.lastDirtyStepIdx ?? -1,
  );

  const report = runAudit(primaryRepo, { cfg });
  const globalKey = `${report.repoRoot}::${report.diffSignature}`;

  const auditorCompletedAfterDirty = tx.auditorSubagents.some(
    (sub) =>
      sub.replied &&
      (effectiveLastDirtyStepIdx < 0 ||
        sub.invokedStepIdx > effectiveLastDirtyStepIdx ||
        sub.repliedStepIdx > effectiveLastDirtyStepIdx),
  );
  if (auditorCompletedAfterDirty) {
    state.globalAudited[globalKey] = {
      auditedAt: Date.now(),
      conversationId,
      via: 'auditor-subagent',
    };
    saveState(statePath, state);
    return {};
  }

  const auditCliRanAfterDirty = tx.auditCliStepIdxs.some(
    (idx) => effectiveLastDirtyStepIdx < 0 || idx > effectiveLastDirtyStepIdx,
  );
  if (auditCliRanAfterDirty && state.globalAudited[globalKey]) {
    return {};
  }

  if (convState?.lastBlockedSignature === report.diffSignature) {
    return {};
  }
  if (state.globalAudited[globalKey]) {
    return {};
  }

  if (report.stats.totalChangedFiles === 0) {
    return {};
  }
  if (
    report.stats.coreChangedFiles === 0 &&
    !cfg.blockDocsOnlyChanges &&
    report.riskLevel !== 'CRITICAL'
  ) {
    return {};
  }

  const reportPath = resolveReportPath(payload, conversationId);
  const md = renderMarkdownReport(report);
  try {
    atomicWriteFile(reportPath, md);
  } catch {
    // Non-fatal
  }

  if (conversationId) {
    const nextConv = {
      bernRepos: [...repoSet],
      touchedFiles: convState?.touchedFiles || [...tx.coreTouchedFiles],
      docsOnlyFiles: convState?.docsOnlyFiles || [...tx.docsTouchedFiles],
      hasCoreChanges,
      lastDirtyStepIdx: effectiveLastDirtyStepIdx,
      lastDirtyAt: convState?.lastDirtyAt || Date.now(),
      hadCommitOrMerge: Boolean(convState?.hadCommitOrMerge || tx.hadCommitOrMerge),
      lastBlockedSignature: report.diffSignature,
      updatedAt: Date.now(),
    };
    state.conversations[conversationId] = nextConv;
    saveState(statePath, state);
  }

  return {
    decision: 'continue',
    reason: buildStopReason(report, reportPath),
  };
}

function handleAuditCli(argv, cfg) {
  let repoArg = '';
  let rangeArg = '';
  let outArg = '';
  let asJson = false;
  let noRecord = false;
  let failOnCritical = false;

  for (let i = 0; i < argv.length; i++) {
    const tok = argv[i];
    if (tok === '--repo' && argv[i + 1]) {
      repoArg = argv[++i];
    } else if (tok.startsWith('--repo=')) {
      repoArg = tok.slice('--repo='.length);
    } else if (tok === '--range' && argv[i + 1]) {
      rangeArg = argv[++i];
    } else if (tok.startsWith('--range=')) {
      rangeArg = tok.slice('--range='.length);
    } else if (tok === '--out' && argv[i + 1]) {
      outArg = argv[++i];
    } else if (tok.startsWith('--out=')) {
      outArg = tok.slice('--out='.length);
    } else if (tok === '--json') {
      asJson = true;
    } else if (tok === '--no-record') {
      noRecord = true;
    } else if (tok === '--fail-on-critical') {
      failOnCritical = true;
    }
  }

  let repoRoot = '';
  if (repoArg) {
    const resolved = path.resolve(repoArg);
    repoRoot = findBernRepoForPath(resolved, cfg.defaultBernRepo) || resolved;
  } else {
    repoRoot = isBernRepoRoot(PROJECT_REPO_ROOT)
      ? PROJECT_REPO_ROOT
      : findBernRepoForPath(process.cwd(), cfg.defaultBernRepo) || PROJECT_REPO_ROOT;
  }

  if (!fs.existsSync(repoRoot)) {
    process.stderr.write(`[bern-watchdog] Repo not found: ${repoRoot}\n`);
    process.exitCode = 1;
    return;
  }

  const report = runAudit(repoRoot, { range: rangeArg, cfg });

  if (!noRecord && !rangeArg) {
    try {
      const statePath = getStatePath();
      const state = loadState(statePath);
      const globalKey = `${report.repoRoot}::${report.diffSignature}`;
      state.globalAudited[globalKey] = {
        auditedAt: Date.now(),
        conversationId: 'cli',
        via: 'audit-cli',
      };
      saveState(statePath, state);
    } catch {
      // Ignore state persistence failure in CLI mode
    }
  }

  const output = asJson ? `${JSON.stringify(report, null, 2)}\n` : renderMarkdownReport(report);

  if (outArg) {
    const outPath = path.resolve(outArg);
    atomicWriteFile(outPath, output);
    process.stdout.write(
      `Report written to ${outPath} (risk=${report.riskLevel}, sig=${report.diffSignature})\n`,
    );
  } else {
    process.stdout.write(output);
  }

  if (failOnCritical && report.riskLevel === 'CRITICAL') {
    process.exitCode = 1;
  }
}

async function main() {
  const mode = (process.argv[2] || '').trim();
  const cfg = { ...DEFAULT_CONFIG };

  if (mode === 'audit') {
    handleAuditCli(process.argv.slice(3), cfg);
    return;
  }

  if (mode !== 'post-tool' && mode !== 'stop') {
    writeJson({});
    return;
  }

  const rawInput = await readStdin();
  if (!rawInput.trim()) {
    writeJson({});
    return;
  }

  let payload;
  try {
    payload = JSON.parse(rawInput);
  } catch {
    writeJson({});
    return;
  }

  if (mode === 'post-tool') {
    const res = handlePostTool(payload, cfg);
    writeJson(res || {});
    return;
  }

  if (mode === 'stop') {
    const res = handleStop(payload, cfg);
    writeJson(res || {});
  }
}

main().catch((err) => {
  const mode = (process.argv[2] || '').trim();
  if (mode === 'audit') {
    process.stderr.write(`[bern-watchdog] Error: ${err?.message || err}\n`);
    process.exitCode = 1;
  } else {
    writeJson({});
  }
});
