import { useEffect, useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import "./App.css";
import { formatBytes, formatPercent } from "./lib/format";
import { validateClonePlan, type DiskInfo } from "./lib/clonePlan";
import { backupHealth, planRetention, type BackupJob, type BackupMode, type BackupScope } from "./lib/backupJob";
import { isUpdateAvailable } from "./lib/updater";

type Page = "home" | "backup" | "restore" | "clone" | "reports" | "recovery" | "tools" | "settings" | "about";

const APP_NAME = "SSD Cloner by Don PELY";
const VERSION = "0.1.0";

interface BackupTemplate { name: string; scope: BackupScope; mode: BackupMode; dest: string }

function loadJson<T>(key: string, fallback: T): T {
  try {
    const raw = localStorage.getItem(key);
    return raw ? (JSON.parse(raw) as T) : fallback;
  } catch { return fallback; }
}
function saveJson(key: string, value: unknown) {
  try { localStorage.setItem(key, JSON.stringify(value)); } catch { /* storage unavailable */ }
}

const GB = 1024 ** 3;
const SAMPLE_DISKS: DiskInfo[] = [
  {
    id: "sample0", name: "Sample System SSD (preview)", sizeBytes: 512 * GB, usedBytes: 380 * GB, isSystem: true, serial: "SAMPLE0",
    partitions: [
      { name: "EFI system partition", sizeBytes: 260 * 1024 ** 2, freeBytes: 180 * 1024 ** 2, driveLetter: null, isSystem: true },
      { name: "Basic data partition (C:)", sizeBytes: 480 * GB, freeBytes: 100 * GB, driveLetter: "C", isSystem: true },
    ],
  },
  {
    id: "sample1", name: "Sample Data Drive (preview)", sizeBytes: 2048 * GB, usedBytes: 900 * GB, isSystem: false, serial: "SAMPLE1",
    partitions: [
      { name: "Basic data partition (D:)", sizeBytes: 2047 * GB, freeBytes: 1100 * GB, driveLetter: "D", isSystem: false },
    ],
  },
];

async function callHost<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  return invoke<T>(cmd, args);
}

/**
 * Automatic/manual update flow: check the signed GitHub Releases feed,
 * download + install in-app when a newer version exists.
 * Manual = report every outcome; silent = stay quiet unless an update installed.
 * The maintainer one-time pubkey setup lives in guide/04 — end users do nothing.
 */
async function runUpdateCheck(manual: boolean): Promise<string> {
  try {
    const { check } = await import("@tauri-apps/plugin-updater");
    const update = await check();
    if (!update) return manual ? "You are on the latest version." : "";
    if (!isUpdateAvailable(VERSION, update.version)) {
      return manual ? `Latest published version is ${update.version} (not newer than v${VERSION}).` : "";
    }
    await update.downloadAndInstall();
    return `Update ${update.version} downloaded and installed. Restart ${APP_NAME} to finish updating.`;
  } catch (e) {
    return manual
      ? `Update check unavailable: ${String(e)}. If the maintainer has not set the updater pubkey yet (guide/04), updates stay disabled by design.`
      : "";
  }
}

const AUTO_UPDATE_KEY = "ssdcloner.autoUpdate";
function autoUpdateEnabled(): boolean {
  try { return localStorage.getItem(AUTO_UPDATE_KEY) !== "off"; } catch { return true; }
}

export default function App() {
  const [page, setPage] = useState<Page>("home");
  const [collapsed, setCollapsed] = useState(false);
  const [disks, setDisks] = useState<DiskInfo[]>(SAMPLE_DISKS);
  const [previewMode, setPreviewMode] = useState(true);
  const [jobs, setJobs] = useState<BackupJob[]>(() => loadJson<BackupJob[]>("ssdcloner.jobs", []));
  const [templates, setTemplates] = useState<BackupTemplate[]>(() => loadJson<BackupTemplate[]>("ssdcloner.templates", []));
  const [notice, setNotice] = useState<string>("");

  useEffect(() => saveJson("ssdcloner.jobs", jobs), [jobs]);
  useEffect(() => saveJson("ssdcloner.templates", templates), [templates]);

  useEffect(() => {
    callHost<DiskInfo[]>("list_disks")
      .then((real) => { if (real.length > 0) { setDisks(real); setPreviewMode(false); } })
      .catch(() => setPreviewMode(true));
  }, []);

  // Automatic updates (Settings toggle, default ON): check shortly after
  // launch, then every 6 hours. Silent unless an update was installed.
  useEffect(() => {
    if (!autoUpdateEnabled()) return;
    const timer = window.setTimeout(() => {
      runUpdateCheck(false).then((msg) => { if (msg) setNotice(msg); }).catch(() => undefined);
    }, 5000);
    const interval = window.setInterval(() => {
      if (autoUpdateEnabled()) {
        runUpdateCheck(false).then((msg) => { if (msg) setNotice(msg); }).catch(() => undefined);
      }
    }, 6 * 60 * 60 * 1000);
    return () => { window.clearTimeout(timer); window.clearInterval(interval); };
  }, []);

  const health = useMemo(() => backupHealth(jobs, Date.now()), [jobs]);

  const nav: { id: Page; label: string; icon: string }[] = [
    { id: "home", label: "Home", icon: "⌂" },
    { id: "backup", label: "Backup", icon: "↓" },
    { id: "restore", label: "Restore", icon: "↑" },
    { id: "clone", label: "Clone & migrate", icon: "⧉" },
    { id: "reports", label: "Reports", icon: "☰" },
    { id: "recovery", label: "Recovery", icon: "✚" },
    { id: "tools", label: "Tools", icon: "⚒" },
  ];

  return (
    <div className={`shell ${collapsed ? "collapsed" : ""}`}>
      <aside className="sidebar">
        <div className="brand"><img className="brand-icon-img" src="/app-icon.png" alt="SSD Cloner by Don PELY logo" />{!collapsed && <span className="brand-name">SSD Cloner<span className="brand-sub">by Don PELY</span></span>}</div>
        <nav>
          {nav.map((n) => (
            <button key={n.id} className={page === n.id ? "nav-item active" : "nav-item"} onClick={() => { setPage(n.id); setNotice(""); }}>
              <span className="nav-icon">{n.icon}</span>{!collapsed && <span>{n.label}</span>}
            </button>
          ))}
        </nav>
        <div className="sidebar-foot">
          <button className={page === "about" ? "nav-item active" : "nav-item"} onClick={() => setPage("about")}><span className="nav-icon">ⓘ</span>{!collapsed && <span>About</span>}</button>
          <button className={page === "settings" ? "nav-item active" : "nav-item"} onClick={() => setPage("settings")}><span className="nav-icon">⚙</span>{!collapsed && <span>Settings</span>}</button>
          <button className="nav-item" onClick={() => setCollapsed(!collapsed)}><span className="nav-icon">{collapsed ? "▶" : "◀"}</span>{!collapsed && <span>Collapse</span>}</button>
        </div>
      </aside>

      <main className="main">
        <header className="topbar">
          <h1>{APP_NAME}</h1>
          <span className="version-pill">v{VERSION}</span>
          {previewMode && <span className="preview-pill" title="Browser preview: showing sample disks. Run the desktop app for real disks.">preview data</span>}
        </header>
        {notice && <div className="notice" role="status">{notice}</div>}

        {page === "home" && <Home health={health} jobs={jobs} go={setPage} onRunNow={() => setPage("backup")} />}
        {page === "backup" && <BackupPage disks={disks} jobs={jobs} templates={templates} setTemplates={setTemplates} addJob={(j) => setJobs((p) => [j, ...p])} setNotice={setNotice} />}
        {page === "restore" && <RestorePage jobs={jobs} setNotice={setNotice} />}
        {page === "clone" && <ClonePage disks={disks} setNotice={setNotice} />}
        {page === "reports" && <ReportsPage jobs={jobs} setJobs={setJobs} />}
        {page === "recovery" && <RecoveryPage />}
        {page === "tools" && <ToolsPage jobs={jobs} templates={templates} setTemplates={setTemplates} setNotice={setNotice} goBackup={(t) => { sessionStorage.setItem("ssdcloner.applyTemplate", JSON.stringify(t)); setPage("backup"); }} />}
        {page === "settings" && <SettingsPage setNotice={setNotice} />}
        {page === "about" && <AboutPage />}
      </main>
    </div>
  );
}

function SectionTitle({ children }: { children: React.ReactNode }) {
  return <h2 className="section-title">{children}</h2>;
}

function Home({ health, jobs, go, onRunNow }: { health: ReturnType<typeof backupHealth>; jobs: BackupJob[]; go: (p: Page) => void; onRunNow: () => void }) {
  const excellent = health.level === "excellent";
  const last = jobs[0];
  return (
    <>
      <SectionTitle>Home</SectionTitle>
      <section className="status-card">
        <div className={`health-badge ${excellent ? "good" : "warn"}`}>{excellent ? "✓" : "!"}</div>
        <div className="status-text">
          <h3>{excellent ? "Your backups are in excellent shape" : "Your backups need attention"}</h3>
          <p>{health.reason}{last ? ` Last backup: ${new Date(last.startedAt).toLocaleString()} · ${last.name}` : ""}</p>
          <div className="badge-row">
            <span>Data</span><span className={`pill ${excellent ? "good" : "warn"}`}>{excellent ? "Excellent" : "Check needed"}</span>
            <span>System</span><span className={`pill ${excellent ? "good" : "warn"}`}>{excellent ? "Excellent" : "Check needed"}</span>
          </div>
          <div className="row">
            <button className="btn-primary" onClick={onRunNow}>Run backup now</button>
            <button className="btn-ghost" onClick={() => go("reports")}>View reports</button>
          </div>
          {last && <p className="muted">Most recent job writes to {last.destPath} ({formatBytes(last.bytes)}).</p>}
        </div>
      </section>

      <h3 className="sub-title">Back up, clone or restore this PC</h3>
      <div className="card-grid">
        <ActionCard icon="⌂" title="Back up your PC" text="Protect your entire PC with a complete system image you can restore anytime." onClick={() => go("backup")} />
        <ActionCard icon="▭" title="Back up drives & partitions" text="Create an image of selected drives and partitions, stored as files for later." onClick={() => go("backup")} />
        <ActionCard icon="⧉" title="Clone & migrate" text="Copy your whole disk one-to-one onto a larger or faster drive. Includes a safety dry-run." onClick={() => go("clone")} />
        <ActionCard icon="✚" title="Prepare recovery media" text="Prepare a way to recover even when your operating system will not start." onClick={() => go("recovery")} />
      </div>
    </>
  );
}

function ActionCard({ icon, title, text, onClick }: { icon: string; title: string; text: string; onClick: () => void }) {
  return (
    <button className="action-card" onClick={onClick}>
      <span className="action-icon">{icon}</span>
      <span><strong>{title}</strong><small>{text}</small></span>
    </button>
  );
}

function DiskCard({ disk, checked, onToggle }: { disk: DiskInfo; checked: boolean; onToggle?: () => void }) {
  const used = disk.usedBytes || 0;
  const partitions = disk.partitions ?? [];
  return (
    <div className={`disk-card ${checked ? "selected" : ""}`}>
      <div className="disk-head">
        {onToggle && <input type="checkbox" checked={checked} onChange={onToggle} aria-label={`Select ${disk.name}`} />}
        <strong>{disk.name}</strong>
        <span className="muted">{disk.serial ? `Serial ${disk.serial} · ` : ""}{formatBytes(disk.sizeBytes)} total</span>
        {disk.isSystem && <span className="pill gold">system disk</span>}
      </div>
      <div className="bar"><span style={{ width: `${formatPercent(used, disk.sizeBytes)}%` }} /></div>
      <div className="disk-parts">
        {partitions.map((p, i) => (
          <div key={i} className="partition">
            <div className="partition-name">{p.name}{p.driveLetter ? ` (${p.driveLetter}:)` : ""}</div>
            <div className="bar thin"><span style={{ width: `${formatPercent(Math.max(0, p.sizeBytes - p.freeBytes), p.sizeBytes)}%` }} /></div>
            <small className="muted">From {formatBytes(p.sizeBytes)}, {formatBytes(p.freeBytes)} free</small>
          </div>
        ))}
        {partitions.length === 0 && <small className="muted">No partition details reported by the OS.</small>}
      </div>
    </div>
  );
}

function BackupPage({ disks, jobs, templates, setTemplates, addJob, setNotice }: {
  disks: DiskInfo[]; jobs: BackupJob[]; templates: BackupTemplate[];
  setTemplates: (t: BackupTemplate[]) => void; addJob: (j: BackupJob) => void; setNotice: (s: string) => void;
}) {
  const [scope, setScope] = useState<BackupScope>("files");
  const [mode, setMode] = useState<BackupMode>("full");
  const [name, setName] = useState("My files backup");
  const [dest, setDest] = useState("");
  const [sourcesText, setSourcesText] = useState("");
  const [selectedDisks, setSelectedDisks] = useState<string[]>([]);
  const [busy, setBusy] = useState(false);
  const [result, setResult] = useState<string>("");

  useEffect(() => {
    try {
      const raw = sessionStorage.getItem("ssdcloner.applyTemplate");
      if (raw) {
        const t = JSON.parse(raw) as BackupTemplate;
        setScope(t.scope); setMode(t.mode); setDest(t.dest); setName(t.name);
        sessionStorage.removeItem("ssdcloner.applyTemplate");
      }
    } catch { /* ignore bad template */ }
  }, []);

  const sources = sourcesText.split("\n").map((s) => s.trim()).filter(Boolean);
  const prevManifest = useMemo(() => {
    const last = jobs.find((j) => j.manifestPath);
    return last?.manifestPath;
  }, [jobs]);

  async function start() {
    setResult("");
    if (!dest.trim()) { setResult("Enter a destination folder first."); return; }
    if (scope !== "files") {
      setResult(
        `Plan ready: ${scope} image, ${mode} mode, destination ${dest}. ` +
        "The disk/system image engine is Phase 2 (gated until physical-device testing — see guide/05). " +
        "Nothing was written. Save this as a template and use File backup now, or run a clone dry-run under Clone & migrate.",
      );
      return;
    }
    if (sources.length === 0) { setResult("Add at least one source file or folder path (one per line)."); return; }
    setBusy(true);
    try {
      const summary = await callHost<{ filesCopied: number; filesSkipped: number; bytesCopied: number; manifestPath: string }>(
        "run_file_backup",
        { req: { sources, dest: dest.trim(), mode, previousManifest: mode === "full" ? null : (prevManifest ?? null) } },
      );
      addJob({
        id: `job-${Date.now()}`, name, scope, mode, status: "succeeded", destPath: dest.trim(),
        bytes: summary.bytesCopied, startedAt: new Date().toISOString(), manifestPath: summary.manifestPath,
      });
      setResult(`Backup complete: ${summary.filesCopied} file(s) copied (${formatBytes(summary.bytesCopied)}), ${summary.filesSkipped} unchanged skipped. Manifest: ${summary.manifestPath}`);
      setNotice("File backup finished.");
    } catch (e) {
      setResult(`Backup failed: ${String(e)}. File operations need the desktop app (npm run tauri dev / installed build).`);
    } finally { setBusy(false); }
  }

  function saveTemplate() {
    if (!name.trim() || !dest.trim()) { setResult("Give the template a name and destination first."); return; }
    setTemplates([...templates, { name: name.trim(), scope, mode, dest: dest.trim() }]);
    setResult(`Template "${name.trim()}" saved.`);
  }

  return (
    <>
      <SectionTitle>Backup</SectionTitle>
      <div className="panel">
        <label>Scope
          <select value={scope} onChange={(e) => setScope(e.target.value as BackupScope)}>
            <option value="system">System backup</option>
            <option value="disk">Disk backup</option>
            <option value="partition">Partition backup</option>
            <option value="files">Files &amp; folders backup</option>
          </select>
        </label>
        <label>Mode
          <select value={mode} onChange={(e) => setMode(e.target.value as BackupMode)}>
            <option value="full">Full</option>
            <option value="incremental">Incremental (changed files only)</option>
            <option value="differential">Differential (changed since last full)</option>
          </select>
        </label>
        <label>Task name<input value={name} onChange={(e) => setName(e.target.value)} placeholder="e.g. Documents weekly" /></label>
        <label>Destination folder<input value={dest} onChange={(e) => setDest(e.target.value)} placeholder="D:\Backups\my-backup" /></label>
        <label>Compression (fast mode)
          <select disabled title="Full compression engine is Phase 2"><option>Standard — Phase 2 engine</option><option>None</option><option>Maximum</option></select>
        </label>
        <label>Encryption password (Phase 2 engine)
          <input type="password" disabled placeholder="Encryption arrives with the Phase-2 image engine" />
        </label>
        <label>Schedule
          <select><option>Manual — run now</option><option>Daily (Phase 2 scheduler)</option><option>Weekly (Phase 2 scheduler)</option></select>
        </label>
      </div>

      {scope === "files" && (
        <div className="panel">
          <label>Source files / folders (one path per line)
            <textarea rows={4} value={sourcesText} onChange={(e) => setSourcesText(e.target.value)} placeholder={"C:\\Users\\you\\Documents\nD:\\Photos"} />
          </label>
          <p className="muted">File backup is fully working: copies files and writes a SHA-256 manifest (<code>manifest.json</code>) you can verify and restore from on any OS.</p>
        </div>
      )}

      {scope !== "files" && (
        <>
          <h3 className="sub-title">Source drive</h3>
          <p className="muted">Select the source. The image engine is Phase 2 — selecting here builds the plan/template.</p>
          <div className="disk-list">
            {disks.map((d) => (
              <DiskCard key={d.id} disk={d} checked={selectedDisks.includes(d.id)}
                onToggle={() => setSelectedDisks((p) => p.includes(d.id) ? p.filter((x) => x !== d.id) : [...p, d.id])} />
            ))}
          </div>
        </>
      )}

      <div className="row">
        <button className="btn-primary" disabled={busy} onClick={start}>{busy ? "Working…" : scope === "files" ? "Start backup" : "Create image plan"}</button>
        <button className="btn-ghost" onClick={saveTemplate}>Save as template</button>
      </div>
      {result && <div className="result-box" role="status">{result}</div>}
    </>
  );
}

function RestorePage({ jobs, setNotice }: { jobs: BackupJob[]; setNotice: (s: string) => void }) {
  const [manifest, setManifest] = useState("");
  const [target, setTarget] = useState("");
  const [overwrite, setOverwrite] = useState(false);
  const [result, setResult] = useState("");
  const [busy, setBusy] = useState(false);

  async function verify() {
    setBusy(true);
    try {
      const r = await callHost<{ checked: number; ok: number; missing: string[]; mismatched: string[] }>("verify_backup", { manifestPath: manifest.trim() });
      setResult(`Check complete: ${r.ok}/${r.checked} file(s) OK` +
        (r.missing.length ? ` · missing: ${r.missing.join(", ")}` : "") +
        (r.mismatched.length ? ` · checksum mismatch: ${r.mismatched.join(", ")}` : "") + ".");
      if (r.ok === r.checked && r.checked > 0) setNotice("Backup integrity verified.");
    } catch (e) { setResult(`Verify failed: ${String(e)}`); }
    finally { setBusy(false); }
  }

  async function restore() {
    if (!target.trim()) { setResult("Enter a restore target folder first."); return; }
    setBusy(true);
    try {
      const r = await callHost<{ restored: number; skippedExisting: number }>("restore_files", { manifestPath: manifest.trim(), targetDir: target.trim(), overwrite });
      setResult(`Restored ${r.restored} file(s)` + (r.skippedExisting ? `, skipped ${r.skippedExisting} existing (overwrite was off)` : "") + ".");
      setNotice("Restore finished.");
    } catch (e) { setResult(`Restore failed: ${String(e)}`); }
    finally { setBusy(false); }
  }

  return (
    <>
      <SectionTitle>Restore</SectionTitle>
      <div className="panel">
        {jobs.some((j) => j.manifestPath) && (
          <label>Backup set from history
            <select value={manifest} onChange={(e) => setManifest(e.target.value)}>
              <option value="">Choose a manifest…</option>
              {jobs.filter((j) => j.manifestPath).map((j) => <option key={j.id} value={j.manifestPath}>{j.name} — {new Date(j.startedAt).toLocaleString()}</option>)}
            </select>
          </label>
        )}
        <label>Manifest (manifest.json) path<input value={manifest} onChange={(e) => setManifest(e.target.value)} placeholder="D:\Backups\my-backup\manifest.json" /></label>
        <p className="muted">Keep all files of a backup set together — incremental/differential restores need their chain. A checksum match proves integrity; always test-restore one file and open it.</p>
        <div className="row">
          <button className="btn-ghost" disabled={busy || !manifest.trim()} onClick={verify}>Check image integrity</button>
        </div>
        <label>Restore target folder<input value={target} onChange={(e) => setTarget(e.target.value)} placeholder="D:\Restored" /></label>
        <label className="checkline"><input type="checkbox" checked={overwrite} onChange={(e) => setOverwrite(e.target.checked)} /> Overwrite existing files at the target (off = skip existing)</label>
        <p className="muted">Restoring overwrites only files under the target folder you chose. Your originals are never touched.</p>
        <div className="row"><button className="btn-primary" disabled={busy || !manifest.trim()} onClick={restore}>Restore files</button></div>
      </div>
      {result && <div className="result-box" role="status">{result}</div>}
    </>
  );
}

function ClonePage({ disks, setNotice }: { disks: DiskInfo[]; setNotice: (s: string) => void }) {
  const [srcId, setSrcId] = useState(disks[0]?.id ?? "");
  const [dstId, setDstId] = useState(disks[1]?.id ?? "");
  const [confirm, setConfirm] = useState(false);
  const [result, setResult] = useState("");
  const [busy, setBusy] = useState(false);

  const source = disks.find((d) => d.id === srcId) ?? null;
  const target = disks.find((d) => d.id === dstId) ?? null;
  const errors = validateClonePlan(source, target);

  async function dryRun() {
    if (!source || !target) { setResult("Select source and target disks first."); return; }
    try {
      const errs = await callHost<string[]>("validate_clone_plan_cmd", { source, target }).catch(() => errors);
      setResult(errs.length === 0
        ? `Dry-run OK: ${source.name} (${formatBytes(source.sizeBytes)}) → ${target.name} (${formatBytes(target.sizeBytes)}). Serials: ${source.serial ?? "n/a"} → ${target.serial ?? "n/a"}. The raw clone engine is Phase 2 and gated — nothing was written.`
        : `Dry-run found problems:\n${errs.join("\n")}`);
    } catch (e) { setResult(String(e)); }
  }

  async function execute() {
    if (!source || !target) return;
    setBusy(true);
    try {
      const msg = await callHost<string>("execute_disk_clone", { source, target });
      setResult(msg);
    } catch (e) {
      // Expected while the engine is gated: the host explains nothing was written.
      setResult(String(e));
      setNotice("Clone execute is gated (Phase 2). Dry-run plan remains available.");
    } finally { setBusy(false); }
  }

  const opts = (sel: string) => disks.map((d) => <option key={d.id} value={d.id}>{d.name} — {formatBytes(d.sizeBytes)}{d.id === sel ? "" : ""}</option>);

  return (
    <>
      <SectionTitle>Clone &amp; migrate</SectionTitle>
      <p className="muted">Copy your whole disk one-to-one onto a larger or faster drive. Cloning writes directly to the target — verify serial numbers, not just sizes (two drives can share a model name).</p>
      <div className="panel two-col">
        <label>Source disk<select value={srcId} onChange={(e) => setSrcId(e.target.value)}>{opts(srcId)}</select></label>
        <label>Target disk<select value={dstId} onChange={(e) => setDstId(e.target.value)}>{opts(dstId)}</select></label>
      </div>
      {source && <DiskCard disk={source} checked={false} />}
      {target && <DiskCard disk={target} checked={false} />}
      {errors.length > 0 ? (
        <div className="result-box error" role="alert">{errors.map((e) => <div key={e}>⚠ {e}</div>)}</div>
      ) : source && target ? (
        <div className="result-box ok">Plan passes all safety checks: different disks, target capacity sufficient, target is not the running system disk.</div>
      ) : null}
      <label className="checkline"><input type="checkbox" checked={confirm} onChange={(e) => setConfirm(e.target.checked)} /> I understand the target disk will be overwritten when the Phase-2 engine runs</label>
      <div className="row">
        <button className="btn-ghost" onClick={dryRun}>Dry-run plan</button>
        <button className="btn-primary" disabled={busy || errors.length > 0 || !confirm} onClick={execute}>{busy ? "Working…" : "Clone disk (gated Phase 2)"}</button>
      </div>
      {result && <div className="result-box" role="status" style={{ whiteSpace: "pre-line" }}>{result}</div>}
    </>
  );
}

function ReportsPage({ jobs, setJobs }: { jobs: BackupJob[]; setJobs: (j: BackupJob[]) => void }) {
  function exportJson() {
    const blob = new Blob([JSON.stringify(jobs, null, 2)], { type: "application/json" });
    const url = URL.createObjectURL(blob);
    const a = document.createElement("a");
    a.href = url; a.download = "ssd-cloner-report.json"; a.click();
    URL.revokeObjectURL(url);
  }
  return (
    <>
      <SectionTitle>Reports</SectionTitle>
      {jobs.length === 0 ? <p className="muted">No jobs yet. Run a file backup and it will appear here with its manifest path.</p> : (
        <>
          <div className="row"><button className="btn-ghost" onClick={exportJson}>Export report (JSON)</button>
          <button className="btn-ghost" onClick={() => setJobs([])}>Clear history</button></div>
          <table className="report-table">
            <thead><tr><th>When</th><th>Name</th><th>Scope / mode</th><th>Status</th><th>Size</th><th>Destination</th><th /></tr></thead>
            <tbody>
              {jobs.map((j) => (
                <tr key={j.id}>
                  <td>{new Date(j.startedAt).toLocaleString()}</td><td>{j.name}</td><td>{j.scope} / {j.mode}</td>
                  <td><span className={`pill ${j.status === "succeeded" ? "good" : "warn"}`}>{j.status}</span></td>
                  <td>{formatBytes(j.bytes)}</td><td className="mono">{j.destPath}</td>
                  <td><button className="btn-mini" onClick={() => setJobs(jobs.filter((x) => x.id !== j.id))}>Delete</button></td>
                </tr>
              ))}
            </tbody>
          </table>
        </>
      )}
    </>
  );
}

function RecoveryPage() {
  const [checks, setChecks] = useState<boolean[]>([false, false, false, false]);
  const steps = [
    "Create recovery media for this OS (Windows: WinPE via Microsoft ADK Tools → Emergency Disk guidance; Linux: Clonezilla-compatible bootable USB/ISO; macOS: recovery/installer media)",
    "Boot-test the medium on the actual computer",
    "Confirm the recovery environment can see both the backup location and the destination drive",
    "Restore one sample file to a separate location and open it",
  ];
  return (
    <>
      <SectionTitle>Recovery — prepare to recover when Windows won't start</SectionTitle>
      <p className="muted">The media builder is Phase 2 (per-OS, needs external toolkits like Microsoft ADK on Windows). Use this checklist now, and keep network/storage details outside the affected system.</p>
      <div className="panel">
        {steps.map((s, i) => (
          <label key={s} className="checkline"><input type="checkbox" checked={checks[i]} onChange={(e) => setChecks((p) => p.map((v, idx) => idx === i ? e.target.checked : v))} /> {s}</label>
        ))}
        <p className="muted">{checks.filter(Boolean).length}/4 done. Refresh recovery media whenever drivers, image handling or boot compatibility change.</p>
      </div>
    </>
  );
}

function ToolsPage({ jobs, templates, setTemplates, setNotice, goBackup }: {
  jobs: BackupJob[]; templates: BackupTemplate[]; setTemplates: (t: BackupTemplate[]) => void;
  setNotice: (s: string) => void; goBackup: (t: BackupTemplate) => void;
}) {
  const [protectPath, setProtectPath] = useState("");
  const [result, setResult] = useState("");
  const [keepAtLeast, setKeepAtLeast] = useState(2);
  const [incomingGiB, setIncomingGiB] = useState(5);
  const [freeGiB, setFreeGiB] = useState(20);

  async function protect(on: boolean) {
    try {
      const n = await callHost<number>("protect_backup", { path: protectPath.trim(), protect: on });
      setResult(`${on ? "Protected" : "Unprotected"} ${n} file(s) (read-only ${on ? "on" : "off"}).`);
      setNotice("Image protection updated.");
    } catch (e) { setResult(`Image protection needs the desktop app: ${String(e)}`); }
  }

  const deletable = planRetention(jobs, { keepAtLeast, destFreeBytes: freeGiB * GB, incomingBytes: incomingGiB * GB });
  const deletableJobs = jobs.filter((j) => deletable.includes(j.id));

  return (
    <>
      <SectionTitle>Tools</SectionTitle>
      <div className="panel">
        <h3>Backup templates</h3>
        {templates.length === 0 ? <p className="muted">No templates yet — save one from the Backup page.</p> : templates.map((t, i) => (
          <div key={i} className="row spread">
            <span>{t.name} — {t.scope}/{t.mode} → {t.dest}</span>
            <span className="row">
              <button className="btn-mini" onClick={() => goBackup(t)}>Apply</button>
              <button className="btn-mini" onClick={() => setTemplates(templates.filter((_, idx) => idx !== i))}>Delete</button>
            </span>
          </div>
        ))}
      </div>
      <div className="panel">
        <h3>Image protection</h3>
        <p className="muted">Mark a backup set read-only so it cannot be accidentally (or casually) modified. Keep an independent copy for real disaster plans.</p>
        <label>Backup folder / manifest folder<input value={protectPath} onChange={(e) => setProtectPath(e.target.value)} placeholder="D:\Backups\my-backup" /></label>
        <div className="row">
          <button className="btn-ghost" disabled={!protectPath.trim()} onClick={() => protect(true)}>Protect (read-only)</button>
          <button className="btn-ghost" disabled={!protectPath.trim()} onClick={() => protect(false)}>Remove protection</button>
        </div>
      </div>
      <div className="panel">
        <h3>Retention planner — remove old versions when storage is low</h3>
        <div className="two-col">
          <label>Keep at least (newest sets)<input type="number" min={1} value={keepAtLeast} onChange={(e) => setKeepAtLeast(Number(e.target.value))} /></label>
          <label>Incoming backup (GiB)<input type="number" min={0} value={incomingGiB} onChange={(e) => setIncomingGiB(Number(e.target.value))} /></label>
          <label>Destination free now (GiB)<input type="number" min={0} value={freeGiB} onChange={(e) => setFreeGiB(Number(e.target.value))} /></label>
        </div>
        <p className="muted">{deletableJobs.length === 0
          ? "Nothing needs to be removed for this incoming backup."
          : `Would remove oldest set(s) first: ${deletableJobs.map((j) => `${j.name} (${new Date(j.startedAt).toLocaleDateString()})`).join(", ")}`}</p>
      </div>
      {result && <div className="result-box" role="status">{result}</div>}
    </>
  );
}

function SettingsPage({ setNotice }: { setNotice: (s: string) => void }) {
  const [msg, setMsg] = useState("");
  const [busy, setBusy] = useState(false);
  const [auto, setAuto] = useState(autoUpdateEnabled());

  function toggleAuto(on: boolean) {
    setAuto(on);
    try { localStorage.setItem(AUTO_UPDATE_KEY, on ? "on" : "off"); } catch { /* ignore */ }
    setMsg(on ? "Automatic updates on: the app checks on launch and every 6 hours, then downloads and installs in the background." : "Automatic updates off. You can still check manually below.");
  }

  async function checkUpdates() {
    setBusy(true);
    setMsg("Checking for updates…");
    const result = await runUpdateCheck(true);
    setMsg(result);
    if (result.startsWith("Update ")) setNotice(result);
    setBusy(false);
  }

  return (
    <>
      <SectionTitle>Settings</SectionTitle>
      <div className="panel">
        <h3>Updates</h3>
        <p className="muted">Current version v{VERSION}. Updates are signed and fetched automatically from this project's GitHub Releases — no downloads to find, no reinstalling. An installed update only asks you to restart the app.</p>
        <label className="checkline"><input type="checkbox" checked={auto} onChange={(e) => toggleAuto(e.target.checked)} /> Automatic updates (check on launch + every 6 hours)</label>
        <div className="row"><button className="btn-primary" disabled={busy} onClick={checkUpdates}>{busy ? "Checking…" : "Check for updates now"}</button></div>
        {msg && <div className="result-box" role="status">{msg}</div>}
      </div>
      <div className="panel">
        <h3>Theme</h3>
        <p className="muted">Gold on black (fixed brand theme). Accent <span className="gold-swatch">#D4AF37</span> on near-black.</p>
      </div>
      <div className="panel">
        <h3>About this machine</h3>
        <p className="muted">Platform: {navigator.userAgent}</p>
      </div>
    </>
  );
}

function AboutPage() {
  return (
    <>
      <SectionTitle>About</SectionTitle>
      <div className="panel">
        <img className="about-logo" src="/app-icon.png" alt="SSD Cloner by Don PELY logo — gold drive with clock" />
        <h3>{APP_NAME}</h3>
        <p>Version {VERSION} · GPL-3.0 · Built with Tauri 2 (Rust host + React UI) for Windows, macOS and Linux.</p>
        <p className="muted">An original clean-room app inspired by the feature sets of modern backup suites (system/disk/partition/file backup, full/incremental/differential modes, integrity checking, cloning and recovery media). No proprietary code, screenshots or artwork from any vendor are included. Disk-write engines are gated until they pass physical-device safety testing — see the project guide in the repository.</p>
        <p className="muted">© 2026 Don PELY contributors. Free software under the GNU GPL v3 — you may run, study, share and modify it under those terms.</p>
      </div>
    </>
  );
}
