import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { describe, it } from 'node:test';
import { fileURLToPath } from 'node:url';

const SCRIPT_DIR = path.dirname(fileURLToPath(import.meta.url));
const WATCHDOG_SCRIPT = path.join(SCRIPT_DIR, 'bern-watchdog.mjs');

function git(cwd, args) {
  return execFileSync('git', args, {
    cwd,
    encoding: 'utf8',
    stdio: ['ignore', 'pipe', 'pipe'],
  });
}

function makeTempDir(prefix = 'bern-watchdog-test-') {
  return fs.mkdtempSync(path.join(os.tmpdir(), prefix));
}

function createMockBernRepo(rootDir) {
  fs.mkdirSync(path.join(rootDir, 'crates', 'bern-backend-winui3', 'templates', 'cpp'), {
    recursive: true,
  });
  fs.mkdirSync(path.join(rootDir, 'crates', 'bern-backend-swiftui', 'templates'), {
    recursive: true,
  });
  fs.mkdirSync(path.join(rootDir, 'crates', 'bern-ir', 'src'), { recursive: true });
  fs.mkdirSync(path.join(rootDir, 'Docs', 'Reference'), { recursive: true });
  fs.mkdirSync(path.join(rootDir, 'Docs', 'zh-CN', 'Reference'), { recursive: true });

  fs.writeFileSync(
    path.join(rootDir, 'Cargo.toml'),
    [
      '[workspace]',
      'members = [',
      '  "crates/bern-ir",',
      '  "crates/bern-backend-winui3",',
      '  "crates/bern-backend-swiftui",',
      ']',
      '',
    ].join('\n'),
    'utf8',
  );

  fs.writeFileSync(
    path.join(rootDir, 'crates', 'bern-backend-winui3', 'templates', 'cpp', 'bern_ui_widgets.inl'),
    [
      'struct ThemedAcrylicBackdrop {',
      '  void ApplyProperties() {',
      '    TintOpacity(0.5f);',
      '    LuminosityOpacity(0.8f);',
      '  }',
      '};',
      '',
      'inline void ThemeMenu() {',
      '  ThemedAcrylicBackdrop backdrop;',
      '  backdrop.ApplyProperties();',
      '}',
      '',
      'inline void MakePopover() {',
      '  ThemedAcrylicBackdrop backdrop;',
      '  backdrop.ApplyProperties();',
      '}',
      '',
      'inline void ContextMenuOn() {',
      '  ThemeMenu();',
      '}',
      '',
      'inline void PlaceHeader(bool inTitleBar, bool overlayPage) {',
      '  tools.Margin(Thickness{12, 8, 12, 8});',
      '  bar.Spacing(8);',
      '}',
      '',
    ].join('\n'),
    'utf8',
  );

  fs.writeFileSync(
    path.join(rootDir, 'crates', 'bern-backend-swiftui', 'templates', 'Window.swift'),
    ['struct WindowHost {', '  func configure() {}', '}', ''].join('\n'),
    'utf8',
  );

  fs.writeFileSync(
    path.join(rootDir, 'crates', 'bern-ir', 'src', 'spec.rs'),
    'pub struct Spec { pub version: u32 }\n',
    'utf8',
  );

  fs.writeFileSync(
    path.join(rootDir, 'Docs', 'Reference', 'UI.md'),
    '# UI Reference\n',
    'utf8',
  );
  fs.writeFileSync(
    path.join(rootDir, 'Docs', 'zh-CN', 'Reference', 'UI.md'),
    '# UI 参考\n',
    'utf8',
  );

  git(rootDir, ['init']);
  git(rootDir, ['config', 'user.email', 'test@example.com']);
  git(rootDir, ['config', 'user.name', 'Test User']);
  git(rootDir, ['add', '.']);
  git(rootDir, ['commit', '-m', 'initial mock bern repo']);
}

function runWatchdog(args, { input = '', env = {} } = {}) {
  const mergedEnv = {
    ...process.env,
    BERN_WATCHDOG_FORBIDDEN_NAMES: '',
    BERN_WATCHDOG_FORBIDDEN_NAMES_FILE: path.join(os.tmpdir(), 'nonexistent-forbidden-names.txt'),
    ...env,
  };
  try {
    const stdout = execFileSync(process.execPath, [WATCHDOG_SCRIPT, ...args], {
      input,
      encoding: 'utf8',
      env: mergedEnv,
      stdio: ['pipe', 'pipe', 'pipe'],
    });
    return { status: 0, stdout, stderr: '' };
  } catch (err) {
    return {
      status: typeof err.status === 'number' ? err.status : 1,
      stdout: String(err.stdout || ''),
      stderr: String(err.stderr || ''),
    };
  }
}

describe('bern-watchdog audit mode', () => {
  it('detects shared backdrop mutation with 1-hop and 2-hop callers', () => {
    const tmp = makeTempDir();
    try {
      createMockBernRepo(tmp);
      const widgetsPath = path.join(
        tmp,
        'crates',
        'bern-backend-winui3',
        'templates',
        'cpp',
        'bern_ui_widgets.inl',
      );
      const updated = fs
        .readFileSync(widgetsPath, 'utf8')
        .replace('TintOpacity(0.5f);', 'TintOpacity(0.2f);');
      fs.writeFileSync(widgetsPath, updated, 'utf8');

      const res = runWatchdog([
        'audit',
        '--repo',
        tmp,
        '--json',
        '--no-record',
        '--fail-on-critical',
      ]);
      assert.equal(res.status, 0, 'HIGH risk must not fail --fail-on-critical');

      const report = JSON.parse(res.stdout);
      assert.equal(report.riskLevel, 'HIGH');
      const hit = report.findings.sharedSurface.find((s) => s.symbol === 'ThemedAcrylicBackdrop');
      assert.ok(hit, 'Expected ThemedAcrylicBackdrop in sharedSurface findings');
      assert.ok(hit.props.includes('TintOpacity'));
      assert.ok(hit.uniqueCallers.includes('ThemeMenu'));
      assert.ok(hit.uniqueCallers.includes('MakePopover'));
      assert.ok(
        hit.secondHopCallers.includes('ThemeMenu -> ContextMenuOn'),
        `Expected 2-hop caller ThemeMenu -> ContextMenuOn, got: ${JSON.stringify(hit.secondHopCallers)}`,
      );
    } finally {
      fs.rmSync(tmp, { recursive: true, force: true });
    }
  });

  it('detects header/titlebar changes and zeroed margin/spacing transitions', () => {
    const tmp = makeTempDir();
    try {
      createMockBernRepo(tmp);
      const widgetsPath = path.join(
        tmp,
        'crates',
        'bern-backend-winui3',
        'templates',
        'cpp',
        'bern_ui_widgets.inl',
      );
      const updated = fs
        .readFileSync(widgetsPath, 'utf8')
        .replace(
          'tools.Margin(Thickness{12, 8, 12, 8});\n  bar.Spacing(8);',
          'tools.Margin(overlayPage ? Thickness{0, 0, 0, 0} : Thickness{12, 8, 12, 8});\n  bar.Spacing(0);',
        );
      fs.writeFileSync(widgetsPath, updated, 'utf8');

      const jsonRes = runWatchdog(['audit', '--repo', tmp, '--json', '--no-record']);
      assert.equal(jsonRes.status, 0);
      const report = JSON.parse(jsonRes.stdout);
      assert.equal(report.riskLevel, 'HIGH');
      assert.equal(report.findings.headerTitleBar.length, 1);
      assert.ok(report.findings.headerTitleBar[0].zeroedCount >= 2);

      const mdRes = runWatchdog(['audit', '--repo', tmp, '--no-record']);
      assert.equal(mdRes.status, 0);
      assert.match(mdRes.stdout, /\[归零\]/);
    } finally {
      fs.rmSync(tmp, { recursive: true, force: true });
    }
  });

  it('detects window/immersive high-risk code and native control boundary violations', () => {
    const tmp = makeTempDir();
    try {
      createMockBernRepo(tmp);
      const swiftPath = path.join(tmp, 'crates', 'bern-backend-swiftui', 'templates', 'Window.swift');
      fs.writeFileSync(
        swiftPath,
        [
          'struct WindowHost {',
          '  func configure() {',
          '    FitImmersiveDrag()',
          '    window.toolbar = nil',
          '    let frame = NSThemeFrame()',
          '  }',
          '}',
          '',
        ].join('\n'),
        'utf8',
      );

      const res = runWatchdog(['audit', '--repo', tmp, '--json', '--no-record']);
      assert.equal(res.status, 0);
      const report = JSON.parse(res.stdout);
      assert.equal(report.riskLevel, 'HIGH');
      assert.ok(
        report.findings.windowInputLayout.some((x) => x.tags.includes('FitImmersiveDrag')),
      );
      assert.ok(report.findings.nativeBoundary.some((x) => x.tags.includes('toolbar = nil')));
      assert.ok(report.findings.nativeBoundary.some((x) => x.tags.includes('NSThemeFrame')));
    } finally {
      fs.rmSync(tmp, { recursive: true, force: true });
    }
  });

  it('detects core-crate partial backend coverage and bilingual docs drift', () => {
    const tmp = makeTempDir();
    try {
      createMockBernRepo(tmp);
      fs.writeFileSync(
        path.join(tmp, 'crates', 'bern-ir', 'src', 'spec.rs'),
        'pub struct Spec { pub version: u32, pub rev: u32 }\n',
        'utf8',
      );
      fs.writeFileSync(
        path.join(tmp, 'Docs', 'Reference', 'UI.md'),
        '# UI Reference\n\nUpdated section.\n',
        'utf8',
      );

      const res = runWatchdog(['audit', '--repo', tmp, '--json', '--no-record']);
      assert.equal(res.status, 0);
      const report = JSON.parse(res.stdout);
      assert.equal(report.riskLevel, 'MEDIUM');
      assert.ok(report.findings.backendCoverage.touchedCoreCrates.includes('bern-ir'));
      assert.equal(report.findings.backendCoverage.untouchedBackends.length, 7);
      assert.ok(report.findings.backendCoverage.untouchedBackends.some((b) => b.id === 'qt'));
      assert.deepEqual(report.findings.backendCoverage.docsOutOfSync, [
        { present: 'Docs/Reference/UI.md', missing: 'Docs/zh-CN/Reference/UI.md' },
      ]);

      const mdRes = runWatchdog(['audit', '--repo', tmp, '--no-record']);
      assert.equal(mdRes.status, 0);
      assert.match(mdRes.stdout, /Seven-Backend Coverage Matrix/);
      assert.match(mdRes.stdout, /\(0\/7\)/);
      assert.match(mdRes.stdout, /\(7\/7\)/);
      assert.match(mdRes.stdout, /all 7 backends/);
    } finally {
      fs.rmSync(tmp, { recursive: true, force: true });
    }
  });

  it('flags local absolute path leaks and optional forbidden names as CRITICAL and fails --fail-on-critical', () => {
    const tmp = makeTempDir();
    try {
      createMockBernRepo(tmp);

      // 1. Placeholder paths must NOT trigger CRITICAL
      const docPath = path.join(tmp, 'Docs', 'Reference', 'UI.md');
      const docZhPath = path.join(tmp, 'Docs', 'zh-CN', 'Reference', 'UI.md');
      const placeholderLines = [
        '# UI Reference',
        `Example macOS path: ${['', 'Users', 'you', 'project'].join('/')}`,
        `Example Linux path: ${['', 'home', 'alice', 'workspace'].join('/')}`,
        `Example Windows path: ${['C:', 'Users', 'you', 'project'].join('\\')}`,
        'Generic path: /path/to/repo',
        '',
      ].join('\n');
      fs.writeFileSync(docPath, placeholderLines, 'utf8');
      fs.writeFileSync(docZhPath, placeholderLines, 'utf8');

      const safeRes = runWatchdog([
        'audit',
        '--repo',
        tmp,
        '--json',
        '--no-record',
        '--fail-on-critical',
      ]);
      assert.equal(safeRes.status, 0);
      const safeReport = JSON.parse(safeRes.stdout);
      assert.equal(safeReport.findings.leaks.length, 0);
      assert.equal(safeReport.riskLevel, 'CLEAN');

      // 2. Real machine-specific paths MUST trigger CRITICAL and exit 1
      const leakedPosix = ['', 'Users', 'localdev', 'private-tree', 'app.rs'].join('/');
      const leakedWin = ['D:', 'Bern', 'local-build'].join('\\');
      fs.writeFileSync(
        docPath,
        `# UI Reference\nNote: ${leakedPosix}\nWin: ${leakedWin}\n`,
        'utf8',
      );

      const leakRes = runWatchdog([
        'audit',
        '--repo',
        tmp,
        '--json',
        '--no-record',
        '--fail-on-critical',
      ]);
      assert.equal(leakRes.status, 1, '--fail-on-critical must exit 1 on CRITICAL');
      const leakReport = JSON.parse(leakRes.stdout);
      assert.equal(leakReport.riskLevel, 'CRITICAL');
      assert.ok(leakReport.findings.leaks.some((x) => x.kind === 'machine-path'));

      // 3. Optional env & local file forbidden names MUST trigger CRITICAL
      fs.writeFileSync(docPath, '# UI Reference\nMentions SampleCodenameAlpha and FileTermBeta.\n', 'utf8');
      fs.writeFileSync(docZhPath, '# UI 参考\n同步文档。\n', 'utf8');
      const forbiddenFile = path.join(tmp, 'forbidden-names.txt');
      fs.writeFileSync(forbiddenFile, '# comment line\n\nFileTermBeta\n', 'utf8');

      const termRes = runWatchdog(
        ['audit', '--repo', tmp, '--json', '--no-record', '--fail-on-critical'],
        {
          env: {
            BERN_WATCHDOG_FORBIDDEN_NAMES: 'SampleCodenameAlpha',
            BERN_WATCHDOG_FORBIDDEN_NAMES_FILE: forbiddenFile,
          },
        },
      );
      assert.equal(termRes.status, 1);
      const termReport = JSON.parse(termRes.stdout);
      assert.equal(termReport.riskLevel, 'CRITICAL');
      const labels = termReport.findings.leaks.map((x) => x.label);
      assert.ok(labels.includes('SampleCodenameAlpha'));
      assert.ok(labels.includes('FileTermBeta'));
    } finally {
      fs.rmSync(tmp, { recursive: true, force: true });
    }
  });

  it('returns CLEAN for empty range and LOW for benign code change with exit code 0', () => {
    const tmp = makeTempDir();
    try {
      createMockBernRepo(tmp);

      const cleanRes = runWatchdog([
        'audit',
        '--repo',
        tmp,
        '--range',
        'HEAD..HEAD',
        '--json',
        '--no-record',
        '--fail-on-critical',
      ]);
      assert.equal(cleanRes.status, 0);
      assert.equal(JSON.parse(cleanRes.stdout).riskLevel, 'CLEAN');

      const swiftPath = path.join(tmp, 'crates', 'bern-backend-swiftui', 'templates', 'Window.swift');
      fs.writeFileSync(
        swiftPath,
        ['struct WindowHost {', '  func configure() {}', '  func helperSum(_ a: Int, _ b: Int) -> Int { a + b }', '}', ''].join('\n'),
        'utf8',
      );
      const lowRes = runWatchdog([
        'audit',
        '--repo',
        tmp,
        '--json',
        '--no-record',
        '--fail-on-critical',
      ]);
      assert.equal(lowRes.status, 0);
      assert.equal(JSON.parse(lowRes.stdout).riskLevel, 'LOW');
    } finally {
      fs.rmSync(tmp, { recursive: true, force: true });
    }
  });

  it('scans untracked files inside newly created subdirectories before git add', () => {
    const tmp = makeTempDir();
    try {
      createMockBernRepo(tmp);

      // Create brand-new untracked subdirectories with .mdc and .rs files (not git-added)
      const cursorDir = path.join(tmp, '.cursor', 'rules');
      fs.mkdirSync(cursorDir, { recursive: true });
      fs.writeFileSync(
        path.join(cursorDir, 'bern-rule.mdc'),
        '---\nalwaysApply: true\n---\nCheck shared defaults.\n',
        'utf8',
      );

      const leakDir = path.join(tmp, 'scripts', 'nested');
      fs.mkdirSync(leakDir, { recursive: true });
      const leakedPosix = ['', 'Users', 'localdev', 'secret-project', 'lib.rs'].join('/');
      fs.writeFileSync(
        path.join(leakDir, 'helper.mjs'),
        `// path: ${leakedPosix}\nexport const ok = true;\n`,
        'utf8',
      );

      const res = runWatchdog([
        'audit',
        '--repo',
        tmp,
        '--json',
        '--no-record',
        '--fail-on-critical',
      ]);
      assert.equal(res.status, 1, 'untracked nested leak must trigger exit 1');
      const report = JSON.parse(res.stdout);
      assert.equal(report.riskLevel, 'CRITICAL');
      assert.ok(
        report.stats.changedFilePaths.includes('.cursor/rules/bern-rule.mdc'),
        'should include untracked .mdc inside new directory',
      );
      assert.ok(
        report.stats.changedFilePaths.includes('scripts/nested/helper.mjs'),
        'should include untracked nested script inside new directory',
      );
      assert.ok(report.findings.leaks.some((x) => x.kind === 'machine-path'));
    } finally {
      fs.rmSync(tmp, { recursive: true, force: true });
    }
  });
});

describe('bern-watchdog post-tool and stop hook protocol', () => {
  it('skips non-Bern repos cleanly', () => {
    const tmp = makeTempDir();
    const statePath = path.join(tmp, 'state.json');
    const nonBernRepo = path.join(tmp, 'other-repo');
    try {
      fs.mkdirSync(path.join(nonBernRepo, 'src'), { recursive: true });
      git(nonBernRepo, ['init']);
      const targetFile = path.join(nonBernRepo, 'src', 'main.rs');
      fs.writeFileSync(targetFile, 'fn main() {}\n', 'utf8');

      const postRes = runWatchdog(['post-tool'], {
        input: JSON.stringify({
          conversationId: 'conv-non-bern',
          stepIdx: 1,
          toolCall: { name: 'edit_file', args: { Path: targetFile } },
        }),
        env: { BERN_WATCHDOG_STATE_PATH: statePath },
      });
      assert.equal(postRes.status, 0);
      assert.deepEqual(JSON.parse(postRes.stdout), {});

      const stopRes = runWatchdog(['stop'], {
        input: JSON.stringify({
          conversationId: 'conv-non-bern',
          terminationReason: 'NO_TOOL_CALL',
          fullyIdle: true,
          continuationActive: false,
          cwd: nonBernRepo,
        }),
        env: { BERN_WATCHDOG_STATE_PATH: statePath },
      });
      assert.equal(stopRes.status, 0);
      assert.deepEqual(JSON.parse(stopRes.stdout), {});
    } finally {
      fs.rmSync(tmp, { recursive: true, force: true });
    }
  });

  it('blocks once on Bern change, prevents loops on same signature, honors continuationActive and self-recursion guards', () => {
    const tmp = makeTempDir();
    const statePath = path.join(tmp, 'cache', 'state.json');
    const repoDir = path.join(tmp, 'bern-repo');
    const artifactDir = path.join(tmp, 'artifacts');
    try {
      createMockBernRepo(repoDir);
      const widgetsPath = path.join(
        repoDir,
        'crates',
        'bern-backend-winui3',
        'templates',
        'cpp',
        'bern_ui_widgets.inl',
      );
      fs.writeFileSync(
        widgetsPath,
        fs.readFileSync(widgetsPath, 'utf8').replace('TintOpacity(0.5f);', 'TintOpacity(0.25f);'),
        'utf8',
      );

      // 1. PostToolUse records Bern mutation
      const postRes = runWatchdog(['post-tool'], {
        input: JSON.stringify({
          conversationId: 'conv-bern-1',
          stepIdx: 5,
          toolCall: { name: 'edit_file', args: { Path: widgetsPath } },
        }),
        env: { BERN_WATCHDOG_STATE_PATH: statePath },
      });
      assert.equal(postRes.status, 0);
      assert.deepEqual(JSON.parse(postRes.stdout), {});

      // 2. continuationActive: true must pass through without blocking
      const contRes = runWatchdog(['stop'], {
        input: JSON.stringify({
          conversationId: 'conv-bern-1',
          terminationReason: 'NO_TOOL_CALL',
          fullyIdle: true,
          continuationActive: true,
          artifactDirectoryPath: artifactDir,
          cwd: repoDir,
        }),
        env: { BERN_WATCHDOG_STATE_PATH: statePath },
      });
      assert.deepEqual(JSON.parse(contRes.stdout), {});

      // 3. Self-recursion guard on lastUserInput must pass through
      const selfRes = runWatchdog(['stop'], {
        input: JSON.stringify({
          conversationId: 'conv-bern-1',
          terminationReason: 'NO_TOOL_CALL',
          fullyIdle: true,
          continuationActive: false,
          lastUserInput: '[Bern Watchdog] Please run blind audit as Bern Watchdog Auditor',
          artifactDirectoryPath: artifactDir,
          cwd: repoDir,
        }),
        env: { BERN_WATCHDOG_STATE_PATH: statePath },
      });
      assert.deepEqual(JSON.parse(selfRes.stdout), {});

      // 4. First clean Stop must block ONCE and reference in-repo paths
      const stop1 = runWatchdog(['stop'], {
        input: JSON.stringify({
          conversationId: 'conv-bern-1',
          terminationReason: 'NO_TOOL_CALL',
          fullyIdle: true,
          continuationActive: false,
          artifactDirectoryPath: artifactDir,
          cwd: repoDir,
        }),
        env: { BERN_WATCHDOG_STATE_PATH: statePath },
      });
      const out1 = JSON.parse(stop1.stdout);
      assert.equal(out1.decision, 'continue');
      assert.match(out1.reason, /\[Bern Watchdog\]/);
      assert.match(out1.reason, /node scripts\/bern-watchdog\.mjs audit/);
      assert.match(out1.reason, /AGENTS\.md/);
      assert.match(out1.reason, /\.agents\/skills\/bern-regression-guard\/SKILL\.md/);
      assert.match(out1.reason, /完整、自包含答复/);
      assert.ok(fs.existsSync(path.join(artifactDir, 'scratch', 'bern_watchdog_report.md')));

      // 5. Second Stop with the exact same diffSignature must allow stop (anti-loop)
      const stop2 = runWatchdog(['stop'], {
        input: JSON.stringify({
          conversationId: 'conv-bern-1',
          terminationReason: 'NO_TOOL_CALL',
          fullyIdle: true,
          continuationActive: false,
          artifactDirectoryPath: artifactDir,
          cwd: repoDir,
        }),
        env: { BERN_WATCHDOG_STATE_PATH: statePath },
      });
      assert.deepEqual(JSON.parse(stop2.stdout), {});

      // 6. After CLI audit records globalAudited for (repoRoot, diffSignature), a new conversation must not re-block
      const cliAudit = runWatchdog(['audit', '--repo', repoDir], {
        env: { BERN_WATCHDOG_STATE_PATH: statePath },
      });
      assert.equal(cliAudit.status, 0);

      runWatchdog(['post-tool'], {
        input: JSON.stringify({
          conversationId: 'conv-bern-2',
          stepIdx: 2,
          toolCall: { name: 'edit_file', args: { Path: widgetsPath } },
        }),
        env: { BERN_WATCHDOG_STATE_PATH: statePath },
      });
      const stopOtherConv = runWatchdog(['stop'], {
        input: JSON.stringify({
          conversationId: 'conv-bern-2',
          terminationReason: 'NO_TOOL_CALL',
          fullyIdle: true,
          continuationActive: false,
          artifactDirectoryPath: artifactDir,
          cwd: repoDir,
        }),
        env: { BERN_WATCHDOG_STATE_PATH: statePath },
      });
      assert.deepEqual(JSON.parse(stopOtherConv.stdout), {});
    } finally {
      fs.rmSync(tmp, { recursive: true, force: true });
    }
  });

  it('ignores downstream apps whose Cargo.toml depends on AimesSoft/Bern', () => {
    const tmp = makeTempDir();
    const statePath = path.join(tmp, 'state.json');
    const appRepo = path.join(tmp, 'downstream-app');
    try {
      fs.mkdirSync(path.join(appRepo, 'src'), { recursive: true });
      git(appRepo, ['init']);
      git(appRepo, ['config', 'user.email', 'test@example.com']);
      git(appRepo, ['config', 'user.name', 'Test User']);
      const cargoToml = path.join(appRepo, 'Cargo.toml');
      fs.writeFileSync(
        cargoToml,
        [
          '[workspace]',
          'members = ["src"]',
          '[workspace.dependencies]',
          'bern = { git = "https://github.com/AimesSoft/Bern.git", rev = "0000000000000000000000000000000000000000" }',
          '',
        ].join('\n'),
        'utf8',
      );
      git(appRepo, ['add', '.']);
      git(appRepo, ['commit', '-m', 'init']);

      // Update Bern rev in downstream app Cargo.toml
      fs.writeFileSync(
        cargoToml,
        fs
          .readFileSync(cargoToml, 'utf8')
          .replace(
            '0000000000000000000000000000000000000000',
            '1111111111111111111111111111111111111111',
          ),
        'utf8',
      );

      const postEdit = runWatchdog(['post-tool'], {
        input: JSON.stringify({
          conversationId: 'conv-downstream',
          stepIdx: 1,
          toolCall: { name: 'edit_file', args: { Path: cargoToml } },
        }),
        env: { BERN_WATCHDOG_STATE_PATH: statePath },
      });
      assert.equal(postEdit.status, 0);
      assert.deepEqual(JSON.parse(postEdit.stdout), {});

      const postCommit = runWatchdog(['post-tool'], {
        input: JSON.stringify({
          conversationId: 'conv-downstream',
          stepIdx: 2,
          cwd: appRepo,
          toolCall: {
            name: 'run_command',
            args: { CommandLine: `git -C ${appRepo} commit -m "bump AimesSoft/Bern"` },
          },
        }),
        env: { BERN_WATCHDOG_STATE_PATH: statePath },
      });
      assert.equal(postCommit.status, 0);
      assert.deepEqual(JSON.parse(postCommit.stdout), {});

      const stopRes = runWatchdog(['stop'], {
        input: JSON.stringify({
          conversationId: 'conv-downstream',
          terminationReason: 'NO_TOOL_CALL',
          fullyIdle: true,
          continuationActive: false,
          cwd: appRepo,
        }),
        env: { BERN_WATCHDOG_STATE_PATH: statePath },
      });
      assert.equal(stopRes.status, 0);
      assert.deepEqual(JSON.parse(stopRes.stdout), {});
    } finally {
      fs.rmSync(tmp, { recursive: true, force: true });
    }
  });

  it('does not invalidate a completed auditor after publish-only git commit/push/pr merge', () => {
    const tmp = makeTempDir();
    const statePath = path.join(tmp, 'cache', 'state.json');
    const repoDir = path.join(tmp, 'bern-repo');
    const artifactDir = path.join(tmp, 'artifacts');
    const transcriptPath = path.join(tmp, 'transcript.jsonl');
    const auditorId = '11111111-2222-3333-4444-555555555555';
    try {
      createMockBernRepo(repoDir);
      const widgetsPath = path.join(
        repoDir,
        'crates',
        'bern-backend-winui3',
        'templates',
        'cpp',
        'bern_ui_widgets.inl',
      );
      fs.writeFileSync(
        widgetsPath,
        fs.readFileSync(widgetsPath, 'utf8').replace('TintOpacity(0.5f);', 'TintOpacity(0.35f);'),
        'utf8',
      );
      git(repoDir, ['add', '.']);
      git(repoDir, ['commit', '-m', 'fix widget']);

      const transcriptLines = [
        JSON.stringify({
          step_index: 5,
          tool_calls: [{ name: 'edit_file', args: { Path: widgetsPath } }],
        }),
        JSON.stringify({
          step_index: 10,
          tool_calls: [
            {
              name: 'invoke_subagent',
              args: { Role: 'Bern Watchdog Auditor', TypeName: 'research', Prompt: 'audit' },
            },
          ],
        }),
        JSON.stringify({
          step_index: 11,
          content: `Created the following subagent:\n{"conversationId": "${auditorId}"}`,
        }),
        JSON.stringify({
          step_index: 12,
          source: 'SYSTEM',
          content: `[Message] sender=${auditorId} content=PASS`,
        }),
        JSON.stringify({
          step_index: 15,
          tool_calls: [
            {
              name: 'run_command',
              args: {
                CommandLine: `git -C ${repoDir} commit -m "fix" && git -C ${repoDir} push && gh pr merge 99 --repo AimesSoft/Bern --squash`,
              },
            },
          ],
        }),
      ];
      fs.writeFileSync(transcriptPath, `${transcriptLines.join('\n')}\n`, 'utf8');

      // Record post-tool for both edit (step 5) and publish-only commit/push (step 15)
      runWatchdog(['post-tool'], {
        input: JSON.stringify({
          conversationId: 'conv-audited-commit',
          stepIdx: 5,
          toolCall: { name: 'edit_file', args: { Path: widgetsPath } },
        }),
        env: { BERN_WATCHDOG_STATE_PATH: statePath },
      });
      runWatchdog(['post-tool'], {
        input: JSON.stringify({
          conversationId: 'conv-audited-commit',
          stepIdx: 15,
          cwd: repoDir,
          toolCall: {
            name: 'run_command',
            args: {
              CommandLine: `git -C ${repoDir} commit -m "fix" && git -C ${repoDir} push && gh pr merge 99 --repo AimesSoft/Bern --squash`,
            },
          },
        }),
        env: { BERN_WATCHDOG_STATE_PATH: statePath },
      });

      const stopRes = runWatchdog(['stop'], {
        input: JSON.stringify({
          conversationId: 'conv-audited-commit',
          transcriptPath,
          terminationReason: 'NO_TOOL_CALL',
          fullyIdle: true,
          continuationActive: false,
          artifactDirectoryPath: artifactDir,
          cwd: repoDir,
        }),
        env: { BERN_WATCHDOG_STATE_PATH: statePath },
      });
      assert.equal(stopRes.status, 0);
      assert.deepEqual(JSON.parse(stopRes.stdout), {});
    } finally {
      fs.rmSync(tmp, { recursive: true, force: true });
    }
  });
});
