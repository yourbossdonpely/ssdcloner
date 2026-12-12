import { useEffect, useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import "./App.css";
import { formatBytes, formatPercent } from "./lib/format";
import { validateClonePlan, validatePartitionClonePlan, type DiskInfo } from "./lib/clonePlan";
import { aggregateActivity, backupHealth, completionNotification, isScheduleDue, planRetention, type BackupJob, type BackupMode, type BackupScope, type Schedule } from "./lib/backupJob";
import { isUpdateAvailable } from "./lib/updater";

type Page = "home" | "backup" | "restore" | "clone" | "reports" | "recovery" | "tools" | "settings" | "about";

const APP_NAME = "SSD Cloner by Don PELY";
const VERSION = "1.2.0";

interface BackupTemplate {
  name: string; scope: BackupScope; mode: BackupMode; dest: string;
  schedule?: Schedule; sources?: string[]; lastRunAt?: string;
}

/** OS device path for a whole disk id (mirrors clone_engine::resolve_disk_device). */
function devicePathForDisk(id: string): string {
  const platform = navigator.platform.toLowerCase();
  if (platform.includes("win")) return `\\\\.\\PhysicalDrive${id}`;
  return `/dev/${id}`;
}

const NOTIFICATIONS_KEY = "ssdcloner.notifications";

/** Send a desktop notification on job completion (only when the user enabled it in Settings). */
async function notifyCompletion(jobName: string, ok: boolean) {
  try {
    if (localStorage.getItem(NOTIFICATIONS_KEY) !== "on") return;
    const { isPermissionGranted, requestPermission, sendNotification } = await import("@tauri-apps/plugin-notification");
    let granted = await isPermissionGranted();
    if (!granted) granted = (await requestPermission()) === "granted";
    if (granted) sendNotification(completionNotification(jobName, ok));
  } catch { /* notifications unavailable (browser preview / denied) — in-app notice still shows */ }
}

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
    id: "sample0", name: "Sample System SSD", sizeBytes: 512 * GB, usedBytes: 380 * GB, isSystem: true, serial: "SAMPLE0",
    partitions: [
      { name: "EFI system partition", sizeBytes: 260 * 1024 ** 2, freeBytes: 180 * 1024 ** 2, driveLetter: null, isSystem: true, devicePath: null },
      { name: "Basic data partition (C:)", sizeBytes: 480 * GB, freeBytes: 100 * GB, driveLetter: "C", isSystem: true, devicePath: "\\\\.\\C:" },
    ],
  },
  {
    id: "sample1", name: "Sample Data Drive", sizeBytes: 2048 * GB, usedBytes: 900 * GB, isSystem: false, serial: "SAMPLE1",
    partitions: [
      { name: "Basic data partition (D:)", sizeBytes: 2047 * GB, freeBytes: 1100 * GB, driveLetter: "D", isSystem: false, devicePath: "\\\\.\\D:" },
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

/** Native folder picker (desktop). Returns null when cancelled/unavailable. */
async function pickFolder(): Promise<string | null> {
  try {
    const { open } = await import("@tauri-apps/plugin-dialog");
    const r = await open({ directory: true, multiple: false });
    return typeof r === "string" ? r : null;
  } catch { return null; }
}

/** Native file picker (desktop). Returns null when cancelled/unavailable. */
async function pickFile(): Promise<string | null> {
  try {
    const { open } = await import("@tauri-apps/plugin-dialog");
    const r = await open({ multiple: false });
    return typeof r === "string" ? r : null;
  } catch { return null; }
}

const AUTO_UPDATE_KEY = "ssdcloner.autoUpdate";
function autoUpdateEnabled(): boolean {
  try { return localStorage.getItem(AUTO_UPDATE_KEY) !== "off"; } catch { return true; }
}

export default function App() {
  const [page, setPage] = useState<Page>("home");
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

  // In-app scheduler: every minute, run any due daily/weekly file-backup
  // template (only while the app is open — labelled as such in the UI).
  useEffect(() => {
    let running = false;
    const tick = async () => {
      if (running) return;
      const now = Date.now();
      const due = templates.filter((t) =>
        t.scope === "files" && t.schedule && t.schedule !== "manual" && (t.sources?.length ?? 0) > 0 &&
        isScheduleDue(t.schedule, t.lastRunAt ? Date.parse(t.lastRunAt) : null, now));
      if (due.length === 0) return;
      running = true;
      for (const t of due) {
        try {
          const summary = await callHost<{ filesCopied: number; bytesCopied: number; manifestPath: string }>(
            "run_file_backup",
            { req: { sources: t.sources, dest: t.dest, mode: t.mode, previousManifest: null } },
          );
          setJobs((prev) => [{
            id: `job-${Date.now()}`, name: t.name, scope: t.scope, mode: t.mode, status: "succeeded",
            destPath: t.dest, bytes: summary.bytesCopied, startedAt: new Date().toISOString(), manifestPath: summary.manifestPath,
          }, ...prev]);
          setTemplates((prev) => prev.map((x) => x.name === t.name && x.dest === t.dest ? { ...x, lastRunAt: new Date().toISOString() } : x));
          setNotice(`Scheduled backup "${t.name}" finished.`);
          void notifyCompletion(t.name, true);
        } catch {
          setNotice(`Scheduled backup "${t.name}" could not run (desktop host or destination unavailable).`);
          void notifyCompletion(t.name, false);
        }
      }
      running = false;
    };
    const interval = window.setInterval(tick, 60000);
    tick();
    return () => window.clearInterval(interval);
  }, [templates]);


  const nav: { id: Page; label: string; icon: string }[] = [
    { id: "home", label: "Home", icon: "home" },
    { id: "backup", label: "Backup", icon: "backup" },
    { id: "restore", label: "Restore", icon: "restore" },
    { id: "clone", label: "Clone & migrate", icon: "clone" },
    { id: "reports", label: "Reports", icon: "reports" },
    { id: "recovery", label: "Recovery", icon: "recovery" },
    { id: "tools", label: "Tools", icon: "tools" },
  ];
  const activeNavIndex = Math.max(0, nav.findIndex((n) => n.id === page));

  return (
    <div className="shell">
      <aside className="sidebar">
        <div className="brand"><img className="brand-icon-img" src="/app-icon.png" alt="SSD Cloner by Don PELY logo" /><span className="brand-name">SSD Cloner<span className="brand-sub">by Don PELY</span></span></div>
        <nav className="nav-list">
          <div className="nav-indicator" style={{ transform: `translateY(${activeNavIndex * 52}px)`, opacity: nav.some((n) => n.id === page) ? 1 : 0 }} />
          {nav.map((n) => (
            <button key={n.id} className={page === n.id ? "nav-item active" : "nav-item"} onClick={() => { setPage(n.id); setNotice(""); }}>
              <img className="nav-icon-img" src={`/icons/${n.icon}.png`} alt="" />
              <span>{n.label}</span>
            </button>
          ))}
        </nav>
        <div className="sidebar-foot">
          <div className="sidebar-version">SSD Cloner by Don PELY · v{VERSION}{previewMode ? " · preview data" : ""}</div>
          <button className={page === "about" ? "nav-item active" : "nav-item"} onClick={() => setPage("about")}><img className="nav-icon-img" src="/icons/about.png" alt="" /><span className="nav-foot-label">About</span></button>
          <button className={page === "settings" ? "nav-item active" : "nav-item"} onClick={() => setPage("settings")}><img className="nav-icon-img" src="/icons/settings.png" alt="" /><span className="nav-foot-label">Settings</span></button>
        </div>
      </aside>

      <main className="main">
        {notice && <div className="notice" role="status">{notice}</div>}

        <div key={page} className="page-wrap">
        {page === "home" && <Home jobs={jobs} disks={disks} templates={templates} go={setPage} />}
        {page === "backup" && <BackupPage disks={disks} jobs={jobs} templates={templates} setTemplates={setTemplates} addJob={(j) => setJobs((p) => [j, ...p])} setNotice={setNotice} />}
        {page === "restore" && <RestorePage jobs={jobs} setNotice={setNotice} addJob={(j) => setJobs((p) => [j, ...p])} />}
        {page === "clone" && <ClonePage disks={disks} setNotice={setNotice} />}
        {page === "reports" && <ReportsPage jobs={jobs} setJobs={setJobs} />}
        {page === "recovery" && <RecoveryPage />}
        {page === "tools" && <ToolsPage disks={disks} jobs={jobs} templates={templates} setTemplates={setTemplates} setNotice={setNotice} goBackup={(t) => { sessionStorage.setItem("ssdcloner.applyTemplate", JSON.stringify(t)); setPage("backup"); }} />}
        {page === "settings" && <SettingsPage setNotice={setNotice} />}
        {page === "about" && <AboutPage />}
        </div>
      </main>
    </div>
  );
}

function SectionTitle({ children }: { children: React.ReactNode }) {
  return <h2 className="section-title">{children}</h2>;
}

/** iOS-style switch (native-feel toggle used across the app). */
function Switch({ checked, onChange, label }: { checked: boolean; onChange: (v: boolean) => void; label: string }) {
  return (
    <span className="switch-row">
      <button type="button" role="switch" aria-checked={checked} aria-label={label}
        className={checked ? "switch on" : "switch"} onClick={() => onChange(!checked)}>
        <span className="switch-knob" />
      </button>
      <span className="switch-label">{label}</span>
    </span>
  );
}

function Home({ jobs, disks, templates, go }: {
  jobs: BackupJob[]; disks: DiskInfo[]; templates: BackupTemplate[];
  go: (p: Page) => void;
}) {
  const last = jobs[0];
  const activity = aggregateActivity(jobs, Date.now(), 14);
  const maxDay = Math.max(1, ...activity.days.flatMap((d) => [d.upBytes, d.downBytes]));
  const peakUp = Math.max(0, ...activity.days.map((d) => d.upBytes));
  const peakDown = Math.max(0, ...activity.days.map((d) => d.downBytes));
  const completed = jobs.filter((j) => j.status === "succeeded").length;
  const scheduledCount = templates.filter((t) => t.schedule && t.schedule !== "manual").length;
  const totalFree = disks.reduce((sum, d) => sum + (d.partitions ?? []).reduce((s, p) => s + p.freeBytes, 0), 0);

  return (
    <div className="home-layout">
      <div className="home-main">
        <section className="chart-card" aria-label="Backup and restore activity, last 14 days">
          <div className="chart-pills">
            <div className="chart-pill up"><span>↑ Backed up</span><span className="total">{formatBytes(activity.upTotal)}</span></div>
            <div className="chart-pill down"><span>↓ Restored</span><span className="total">{formatBytes(activity.downTotal)}</span></div>
          </div>
          <div className="peak-pill up">↑ peak {formatBytes(peakUp)}</div>
          <div className="peak-pill down">↓ peak {formatBytes(peakDown)}</div>
          <div className="mirror-chart" role="img" aria-label={`Backup activity: ${formatBytes(activity.upTotal)} backed up, ${formatBytes(activity.downTotal)} restored over the last 14 days`}>
            {activity.days.map((d) => (
              <div className="mirror-col" key={d.key} title={`${d.key}: ${formatBytes(d.upBytes)} backed up, ${formatBytes(d.downBytes)} restored`}>
                <div className="mirror-track">
                  <div className="mirror-center" />
                  <div className="bar-up" style={{ height: `${(d.upBytes / maxDay) * 48}%` }} />
                  <div className="bar-down" style={{ height: `${(d.downBytes / maxDay) * 48}%` }} />
                </div>
                <div className="mirror-label">{d.weekday}</div>
              </div>
            ))}
          </div>
          <div className="chart-axis"><span>14 days ago</span><span>Today</span></div>
          {jobs.length === 0 && <p className="muted" style={{ margin: "6px 0 0" }}>No jobs yet — run a backup and its size will appear here, mirrored against restores.</p>}
        </section>

        <div>
          <h3 className="sub-title" style={{ marginTop: 2 }}>Back up, clone or restore this PC</h3>
          <div className="card-grid">
            <ActionCard icon="backup-pc" title="Back up your PC" text="Protect your entire PC with a complete system image you can restore anytime." onClick={() => go("backup")} />
            <ActionCard icon="backup-drives" title="Back up drives & partitions" text="Create an image of selected drives and partitions, stored as files for later." onClick={() => go("backup")} />
            <ActionCard icon="clone-migrate" title="Clone & migrate" text="Copy your whole disk one-to-one onto a larger or faster drive. Includes a safety dry-run." onClick={() => go("clone")} />
            <ActionCard icon="recovery-media" title="Prepare recovery media" text="Prepare a way to recover even when your operating system will not start." onClick={() => go("recovery")} />
          </div>
        </div>
      </div>

      <aside className="summary-col">
        <section className="summary-card">
          <h3>Summary</h3>
          <div className="summary-sub">{disks.length} disk{disks.length === 1 ? "" : "s"} · {completed} completed job{completed === 1 ? "" : "s"}</div>
          <div className="stat-row">
            <img className="stat-icon" src="/icons/clock.png" alt="" />
            <span className="stat-text"><strong>Last backup</strong><small>{last ? last.name : "Not run yet"}</small></span>
            <span className="stat-value">{last ? new Date(last.startedAt).toLocaleDateString() : "—"}</span>
          </div>
          <div className="stat-row">
            <img className="stat-icon" src="/icons/reports.png" alt="" />
            <span className="stat-text"><strong>Scheduled</strong><small>While the app is open</small></span>
            <span className="stat-value">{scheduledCount > 0 ? `${scheduledCount} task${scheduledCount === 1 ? "" : "s"}` : "Manual"}</span>
          </div>
          <div className="stat-row">
            <img className="stat-icon" src="/icons/backup-drives.png" alt="" />
            <span className="stat-text"><strong>Free space</strong><small>Across shown partitions</small></span>
            <span className="stat-value">{formatBytes(totalFree)}</span>
          </div>
          {disks.slice(0, 4).map((d) => {
            const free = (d.partitions ?? []).reduce((s, p) => s + p.freeBytes, 0);
            const usedPct = d.sizeBytes > 0 ? Math.round(((d.sizeBytes - free) / d.sizeBytes) * 100) : 0;
            return (
              <div className="stat-row" key={d.id}>
                <span className="stat-text">
                  <strong style={{ fontSize: 13 }}>{d.name}</strong>
                  <span className="mini-bar"><span style={{ width: `${usedPct}%` }} /></span>
                  <small>{formatBytes(free)} free of {formatBytes(d.sizeBytes)}</small>
                </span>
              </div>
            );
          })}
        </section>
        <section className="summary-card">
          <div className="stat-row">
            <img className="stat-icon" src="/icons/about.png" alt="" />
            <span className="stat-text"><strong>{APP_NAME}</strong><small>Version {VERSION} · GPL-3.0</small></span>
          </div>
          <div className="stat-row">
            <img className="stat-icon" src="/icons/lock.png" alt="" />
            <span className="stat-text"><strong>Administrator</strong><small>Release builds run elevated</small></span>
            <span className="stat-value">On</span>
          </div>
        </section>
      </aside>
    </div>
  );
}

function ActionCard({ icon, title, text, onClick }: { icon: string; title: string; text: string; onClick: () => void }) {
  return (
    <button className="action-card" onClick={onClick}>
      <span><img className="action-icon-img" src={`/icons/${icon}.png`} alt="" /></span>
      <span><strong>{title}</strong><small>{text}</small></span>
    </button>
  );
}

function DiskCard({ disk, checked, onToggle, selectedPartitions, onTogglePartition }: {
  disk: DiskInfo; checked: boolean; onToggle?: () => void;
  selectedPartitions?: string[]; onTogglePartition?: (key: string) => void;
}) {
  const used = disk.usedBytes || 0;
  const partitions = disk.partitions ?? [];
  return (
    <div className={`disk-card ${checked ? "selected" : ""}`}>
      <div className="disk-head">
        {onToggle && <input type="checkbox" checked={checked} onChange={onToggle} aria-label={`Select ${disk.name}`} />}
        <img className="disk-head-icon" src="/icons/backup-drives.png" alt="" />
        <strong>{disk.name}</strong>
        <span className="muted">{disk.serial ? `Serial ${disk.serial} · ` : ""}{formatBytes(disk.sizeBytes)} total</span>
        {disk.isSystem && <span className="pill gold">system disk</span>}
      </div>
      <div className="bar"><span style={{ width: `${formatPercent(used, disk.sizeBytes)}%` }} /></div>
      <div className="disk-parts">
        {partitions.map((p, i) => {
          const key = p.devicePath ?? `${disk.id}:${i}`;
          return (
          <div key={i} className={`partition ${(selectedPartitions ?? []).includes(key) ? "selected-tile" : ""}`}>
            <img className="partition-icon" src="/icons/backup-drives.png" alt="" />
            <div className="partition-main">
              <div className="partition-name">
                {onTogglePartition && (
                  <input type="checkbox" checked={(selectedPartitions ?? []).includes(key)} disabled={!p.devicePath}
                    title={p.devicePath ? `Select partition ${p.devicePath}` : "No raw device path exposed for this partition by the OS"}
                    onChange={() => onTogglePartition(key)} />
                )}
                <span>{p.name}{p.driveLetter ? ` (${p.driveLetter}:)` : ""}</span>
              </div>
              <div className="bar thin"><span style={{ width: `${formatPercent(Math.max(0, p.sizeBytes - p.freeBytes), p.sizeBytes)}%` }} /></div>
              <small className="muted">From {formatBytes(p.sizeBytes)}, {formatBytes(p.freeBytes)} free{p.devicePath ? ` · ${p.devicePath}` : ""}</small>
            </div>
          </div>
          );
        })}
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
  const [sourceRows, setSourceRows] = useState<string[]>([""]);
  const [selectedDisks, setSelectedDisks] = useState<string[]>([]);
  const [selectedPartitions, setSelectedPartitions] = useState<string[]>([]);
  const [compression, setCompression] = useState<"none" | "fast" | "standard" | "maximum">("none");
  const [password, setPassword] = useState("");
  const [splitMb, setSplitMb] = useState(0);
  const [schedule, setSchedule] = useState<Schedule>("manual");
  const [baseImage, setBaseImage] = useState(() => jobs.find((j) => j.manifestPath)?.manifestPath ?? "");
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

  const sources = sourceRows.map((s) => s.trim()).filter(Boolean);
  const health = backupHealth(jobs, Date.now());
  const excellent = health.level === "excellent";
  const prevManifest = useMemo(() => {
    const last = jobs.find((j) => j.manifestPath);
    return last?.manifestPath;
  }, [jobs]);

  async function start() {
    setResult("");
    if (!dest.trim()) { setResult("Enter a destination first (folder for file backup, image path or folder for image backup)."); return; }
    const useImage = scope !== "files" || compression !== "none" || password.length > 0 || splitMb > 0;

    if (!useImage) {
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
        void notifyCompletion(name, true);
      } catch (e) {
        setResult(`Backup failed: ${String(e)}. File operations need the desktop app (npm run tauri dev / installed build).`);
        void notifyCompletion(name, false);
      } finally { setBusy(false); }
      return;
    }

    // Image engine (.scimg): files, partitions, whole disks or the system disk.
    const destTrimmed = dest.trim();
    const imagePath = destTrimmed.toLowerCase().endsWith(".scimg")
      ? destTrimmed
      : `${destTrimmed.replace(/[\\/]+$/, "")}/backup-${Date.now()}.scimg`;
    if (mode !== "full" && !baseImage.trim()) {
      setResult(`${mode} image backup needs a base image to chain onto — enter its path below (any .part file works), or switch Mode to Full.`);
      return;
    }
    let rawSources: string[] = [];
    if (scope === "disk") {
      if (selectedDisks.length === 0) { setResult("Select at least one source disk."); return; }
      rawSources = selectedDisks.map(devicePathForDisk);
    } else if (scope === "system") {
      const sys = disks.find((d) => d.isSystem) ?? disks[0];
      if (!sys) { setResult("No system disk found."); return; }
      rawSources = [devicePathForDisk(sys.id)];
    } else if (scope === "partition") {
      if (selectedPartitions.length === 0) { setResult("Select at least one partition with a device path (others have no raw path on this OS)."); return; }
      rawSources = selectedPartitions;
    } else if (sources.length === 0) {
      setResult("Add at least one source file or folder path (one per line)."); return;
    }
    setBusy(true);
    try {
      const summary = await callHost<{ parts: string[]; entries: number; bytesPlain: number; bytesStored: number }>(
        "create_image_cmd",
        { req: { sources: scope === "files" ? sources : [], rawSources, dest: imagePath, compression, password: password || null, splitMb, mode, baseImage: baseImage.trim() || null } },
      );
      addJob({
        id: `job-${Date.now()}`, name, scope, mode, status: "succeeded", destPath: imagePath,
        bytes: summary.bytesPlain, startedAt: new Date().toISOString(), manifestPath: summary.parts[0],
      });
      setResult(
        `Image backup complete: ${summary.entries} entr${summary.entries === 1 ? "y" : "ies"}, ${formatBytes(summary.bytesPlain)} → ${formatBytes(summary.bytesStored)} stored` +
        `${password ? " (encrypted)" : ""}${compression !== "none" ? `, compression: ${compression}` : ""}. ` +
        `Parts: ${summary.parts.join(", ")}` +
        (summary.parts.length > 1 ? `. Keep all parts together — restore/verify can start from any part.` : ".") +
        (mode !== "full" ? ` Chained onto base image ${baseImage}.` : ""),
      );
      setNotice("Image backup finished.");
      void notifyCompletion(name, true);
    } catch (e) {
      setResult(`Image backup failed: ${String(e)}. Disk/partition imaging usually needs administrator/root rights so the raw device can be read.`);
      void notifyCompletion(name, false);
    } finally { setBusy(false); }
  }

  function saveTemplate() {
    if (!name.trim() || !dest.trim()) { setResult("Give the template a name and destination first."); return; }
    setTemplates([...templates, { name: name.trim(), scope, mode, dest: dest.trim(), schedule, sources: scope === "files" ? sources : [] }]);
    setResult(`Template "${name.trim()}" saved${schedule !== "manual" ? ` (schedule: ${schedule}, runs while the app is open)` : ""}.`);
  }

  return (
    <>
      <SectionTitle>Backup</SectionTitle>
      <section className="status-card health-banner" aria-label="Backup health">
        <div className={`health-badge ${excellent ? "good" : "warn"}`}>{excellent ? "✓" : "!"}</div>
        <div className="status-text">
          <h3>{excellent ? "Your backups are in excellent shape" : "Your backups need attention"}</h3>
          <p style={{ margin: "2px 0 0" }}>{health.reason}</p>
          <div className="badge-row" style={{ margin: "8px 0 0" }}>
            <span>Data</span><span className={`pill ${excellent ? "good" : "warn"}`}>{excellent ? "Excellent" : "Check needed"}</span>
            <span>System</span><span className={`pill ${excellent ? "good" : "warn"}`}>{excellent ? "Excellent" : "Check needed"}</span>
          </div>
        </div>
      </section>
      <div className="backup-grid">
      <div className="backup-col">
      <div className="panel">
        <div>
          <div className="field-label">What do you want to back up?</div>
          <div className="segmented" role="group" aria-label="Backup scope">
            {([
              { id: "system", label: "System" },
              { id: "disk", label: "Disk" },
              { id: "partition", label: "Partition" },
              { id: "files", label: "Files & folders" },
            ] as { id: BackupScope; label: string }[]).map((o) => (
              <button key={o.id} type="button" className={scope === o.id ? "seg-btn active" : "seg-btn"} onClick={() => setScope(o.id)}>{o.label}</button>
            ))}
          </div>
        </div>
        <div>
          <div className="field-label">Backup mode</div>
          <div className="segmented" role="group" aria-label="Backup mode">
            {([
              { id: "full", label: "Full" },
              { id: "incremental", label: "Incremental" },
              { id: "differential", label: "Differential" },
            ] as { id: BackupMode; label: string }[]).map((o) => (
              <button key={o.id} type="button" className={mode === o.id ? "seg-btn active" : "seg-btn"} onClick={() => setMode(o.id)}>{o.label}</button>
            ))}
          </div>
          <p className="muted" style={{ margin: "8px 2px 0" }}>
            Full = everything. Incremental = changed since the last backup. Differential = changed since the last full.
          </p>
        </div>
        {mode !== "full" && (
          <label>Base image (incremental/differential chains onto this; use the same password as the base)
            <input value={baseImage} onChange={(e) => setBaseImage(e.target.value)} placeholder="D:\Backups\backup-1700000000000.scimg" />
          </label>
        )}
      </div>

      {scope === "files" && (
        <div className="panel">
          <div className="field-label"><img className="field-icon" src="/icons/folder.png" alt="" /> Files &amp; folders to back up</div>
          {sourceRows.map((v, i) => (
            <div className="source-row" key={i}>
              <input value={v} onChange={(e) => setSourceRows((rows) => rows.map((r, idx) => idx === i ? e.target.value : r))}
                placeholder="C:\Users\you\Documents" aria-label={`Source path ${i + 1}`} />
              <button type="button" className="btn-mini" disabled={sourceRows.length <= 1}
                onClick={() => setSourceRows((rows) => rows.filter((_, idx) => idx !== i))}>Remove</button>
            </div>
          ))}
          <div><button type="button" className="btn-ghost" onClick={() => setSourceRows((rows) => [...rows, ""])}>+ Add path</button></div>
          <p className="muted" style={{ margin: 0 }}>File backup copies these paths and writes a SHA-256 manifest (<code>manifest.json</code>) you can verify and restore from on any OS.</p>
        </div>
      )}

      {scope !== "files" && (
        <>
          <h3 className="sub-title">Source {scope === "partition" ? "partitions" : scope === "system" ? "system disk" : "disks"}</h3>
          <p className="muted">
            {scope === "partition"
              ? "Tick partitions with a raw device path. Imaging reads them byte-for-byte into a .scimg image (administrator rights required)."
              : scope === "system"
                ? "System backup images the whole disk Windows/macOS/Linux booted from (boot + system partitions included)."
                : "Tick whole disks to image byte-for-byte into a .scimg image (administrator rights required)."}
          </p>
          <div className="disk-list">
            {disks.map((d) => (
              <DiskCard key={d.id} disk={d}
                checked={scope === "system" ? d.isSystem : selectedDisks.includes(d.id)}
                onToggle={scope === "partition" ? undefined : () => setSelectedDisks((p) => p.includes(d.id) ? p.filter((x) => x !== d.id) : [...p, d.id])}
                selectedPartitions={scope === "partition" ? selectedPartitions : undefined}
                onTogglePartition={scope === "partition" ? (key) => setSelectedPartitions((p) => p.includes(key) ? p.filter((x) => x !== key) : [...p, key]) : undefined} />
            ))}
          </div>
        </>
      )}

      </div>
      <div className="backup-col">
      <div className="panel">
        <div className="field-label"><img className="field-icon" src="/icons/folder.png" alt="" /> Where should it go?</div>
        <div className="two-col">
          <label>Task name<input value={name} onChange={(e) => setName(e.target.value)} placeholder="e.g. Documents weekly" /></label>
          <div><div className="field-label" style={{ marginBottom: 7 }}>Destination</div>
            <div className="source-row">
              <input value={dest} onChange={(e) => setDest(e.target.value)} placeholder="D:\Backups\my-backup (or …\backup.scimg for images)" aria-label="Destination" />
              <button type="button" className="btn-mini" onClick={async () => { const p = await pickFolder(); if (p) setDest(p); }}>Browse…</button>
            </div>
          </div>
        </div>
        <p className="muted" style={{ margin: 0 }}>Tip: a network share (<code>\\server\backups</code>) or a OneDrive/Google Drive sync folder works as a destination too.</p>
      </div>

      <div className="panel">
        <div className="options-grid">
          <div>
            <div className="field-label"><img className="field-icon" src="/icons/archive.png" alt="" /> Compression <span className="muted">(images)</span></div>
            <div className="segmented" role="group" aria-label="Compression">
              {([["none", "None"], ["fast", "Fast"], ["standard", "Standard"], ["maximum", "Maximum"]] as const).map(([id, label]) => (
                <button key={id} type="button" className={compression === id ? "seg-btn active" : "seg-btn"} onClick={() => setCompression(id)}>{label}</button>
              ))}
            </div>
          </div>
          <div>
            <div className="field-label"><img className="field-icon" src="/icons/clock.png" alt="" /> Schedule</div>
            <div className="segmented" role="group" aria-label="Schedule">
              {([["manual", "Manual"], ["daily", "Daily"], ["weekly", "Weekly"]] as [Schedule, string][]).map(([id, label]) => (
                <button key={id} type="button" className={schedule === id ? "seg-btn active" : "seg-btn"} onClick={() => setSchedule(id)}>{label}</button>
              ))}
            </div>
          </div>
          <label><span className="field-label"><img className="field-icon" src="/icons/lock.png" alt="" /> Encryption password</span>
            <input type="password" value={password} onChange={(e) => setPassword(e.target.value)} placeholder="Images only — AES-256-GCM, remember it!" />
          </label>
          <label><span className="field-label"><img className="field-icon" src="/icons/split.png" alt="" /> Split parts (MB)</span>
            <input type="number" min={0} value={splitMb} onChange={(e) => setSplitMb(Math.max(0, Number(e.target.value) || 0))} placeholder="0 = no splitting" />
          </label>
        </div>
      </div>

      </div>
      </div>

      <div className="action-bar">
        <div className="action-summary">
          <strong>{name || "Backup"}</strong> · {scope} · {mode}{dest ? ` → ${dest}` : " · choose a destination above"}
        </div>
        <div className="row" style={{ margin: 0 }}>
          <button className="btn-ghost" onClick={saveTemplate}>Save as template</button>
          <button className="btn-primary" disabled={busy} onClick={start}>{busy ? "Working…" : scope === "files" && compression === "none" && !password && splitMb === 0 ? "Start backup" : "Start image backup"}</button>
        </div>
      </div>
      {result && <div className="result-box" role="status">{result}</div>}
    </>
  );
}

interface ImageEntryInfo { path: string; kind: string; size: number; sha256: string }

function ImageRestorePanel({ addJob }: { addJob: (j: BackupJob) => void }) {
  const [imagePath, setImagePath] = useState("");
  const [password, setPassword] = useState("");
  const [target, setTarget] = useState("");
  const [overwrite, setOverwrite] = useState(false);
  const [entries, setEntries] = useState<ImageEntryInfo[]>([]);
  const [selectedEntry, setSelectedEntry] = useState("");
  const [rawTarget, setRawTarget] = useState("");
  const [confirmText, setConfirmText] = useState("");
  const [result, setResult] = useState("");
  const [busy, setBusy] = useState(false);

  async function list() {
    setBusy(true);
    try {
      const h = await callHost<{ compression: string; encrypted: boolean; entries: ImageEntryInfo[] }>("list_image_cmd", { path: imagePath.trim() });
      setEntries(h.entries);
      setSelectedEntry(h.entries.find((e) => e.kind === "raw")?.path ?? h.entries[0]?.path ?? "");
      setResult(`Image: compression=${h.compression}, encrypted=${h.encrypted}, ${h.entries.length} entr${h.entries.length === 1 ? "y" : "ies"}.`);
    } catch (e) { setResult(`Cannot list image: ${String(e)}`); }
    finally { setBusy(false); }
  }

  async function verify() {
    setBusy(true);
    try {
      const r = await callHost<{ entries: number; okEntries: number; failedEntries: string[]; bytesChecked: number }>(
        "verify_image_cmd", { path: imagePath.trim(), password: password || null });
      setResult(`Checked ${r.okEntries}/${r.entries} entries (${formatBytes(r.bytesChecked)})` +
        (r.failedEntries.length ? ` — FAILED: ${r.failedEntries.join(", ")}` : " — all OK."));
    } catch (e) { setResult(`Verify failed: ${String(e)}`); }
    finally { setBusy(false); }
  }

  async function restoreFiles() {
    if (!target.trim()) { setResult("Enter a restore target folder."); return; }
    setBusy(true);
    try {
      const r = await callHost<{ written: number; skippedExisting: number; bytesWritten: number }>(
        "extract_image_cmd", { path: imagePath.trim(), password: password || null, targetDir: target.trim(), onlyEntry: null, overwrite });
      setResult(`Restored ${r.written} entries (${formatBytes(r.bytesWritten)}), skipped ${r.skippedExisting} existing.`);
      addJob({ id: `job-${Date.now()}`, name: "Image restore", scope: "restore", mode: "full", status: "succeeded", destPath: target.trim(), bytes: r.bytesWritten, startedAt: new Date().toISOString(), manifestPath: imagePath.trim() });
      void notifyCompletion("Image restore", true);
    } catch (e) { setResult(`Restore failed: ${String(e)}`); void notifyCompletion("Image restore", false); }
    finally { setBusy(false); }
  }

  async function restoreRaw() {
    if (!selectedEntry || !rawTarget.trim()) { setResult("List the image, choose a raw entry and enter the target device/file path."); return; }
    setBusy(true);
    try {
      const n = await callHost<number>("restore_raw_cmd", {
        path: imagePath.trim(), password: password || null, entryPath: selectedEntry,
        targetPath: rawTarget.trim(), confirm: confirmText,
      });
      setResult(`Raw entry restored: ${formatBytes(n)} written to ${rawTarget.trim()}.`);
      addJob({ id: `job-${Date.now()}`, name: "Raw restore", scope: "restore", mode: "full", status: "succeeded", destPath: rawTarget.trim(), bytes: n, startedAt: new Date().toISOString(), manifestPath: imagePath.trim() });
      void notifyCompletion("Raw restore", true);
    } catch (e) { setResult(`Raw restore failed: ${String(e)}`); void notifyCompletion("Raw restore", false); }
    finally { setBusy(false); }
  }

  return (
    <div className="panel">
      <h3>Restore from an image (.scimg)</h3>
      <div><div className="field-label" style={{ marginBottom: 7 }}>Image path</div>
        <div className="source-row">
          <input value={imagePath} onChange={(e) => setImagePath(e.target.value)} placeholder="D:\Backups\backup-1700000000000.scimg.part001" aria-label="Image path" />
          <button type="button" className="btn-mini" onClick={async () => { const p = await pickFile(); if (p) setImagePath(p); }}>Browse…</button>
        </div>
      </div>
      <label>Image password (if encrypted)
        <input type="password" value={password} onChange={(e) => setPassword(e.target.value)} placeholder="Leave empty if unencrypted" /></label>
      <div className="row">
        <button className="btn-ghost" disabled={busy || !imagePath.trim()} onClick={list}>Browse image (mount preview)</button>
        <button className="btn-ghost" disabled={busy || !imagePath.trim()} onClick={verify}>Check image integrity</button>
      </div>
      {entries.length > 0 && (
        <div>
          <div className="field-label">Contents of this image</div>
          <div className="picker-list">
            {entries.map((e) => (
              <button key={e.path} type="button" aria-pressed={selectedEntry === e.path} className={selectedEntry === e.path ? "picker-card selected" : "picker-card"} onClick={() => setSelectedEntry(e.path)}>
                <img className="picker-icon" src="/icons/backup-drives.png" alt="" />
                <span className="picker-text"><strong>{e.path}</strong><small>[{e.kind}] · {formatBytes(e.size)}</small></span>
                <span className="picker-check">✓</span>
              </button>
            ))}
          </div>
        </div>
      )}
      <div><div className="field-label" style={{ marginBottom: 7 }}>Restore files to folder</div>
        <div className="source-row">
          <input value={target} onChange={(e) => setTarget(e.target.value)} placeholder="D:\Restored" aria-label="Restore target folder" />
          <button type="button" className="btn-mini" onClick={async () => { const p = await pickFolder(); if (p) setTarget(p); }}>Browse…</button>
        </div>
      </div>
      <Switch checked={overwrite} onChange={setOverwrite} label="Overwrite existing files" />
      <div className="row"><button className="btn-primary" disabled={busy || !imagePath.trim()} onClick={restoreFiles}>Restore image files</button></div>
      <h3>Restore a raw disk or partition entry</h3>
      <p className="muted">Writes the raw entry byte-for-byte to a target file or device (e.g. <code>\\.\PhysicalDrive1</code> on Windows, <code>/dev/sdb</code> on Linux). Any compatible hardware works — drivers/boot is the restored OS's own first-boot job. Administrator rights required for devices.</p>
      <label>Target device / file path<input value={rawTarget} onChange={(e) => setRawTarget(e.target.value)} placeholder="\\.\PhysicalDrive1" /></label>
      <label>Type CLONE to confirm overwriting the target<input value={confirmText} onChange={(e) => setConfirmText(e.target.value)} placeholder="CLONE" /></label>
      <div className="row"><button className="btn-primary" disabled={busy || confirmText.trim().toUpperCase() !== "CLONE"} onClick={restoreRaw}>Restore raw entry to target</button></div>
      {result && <div className="result-box" role="status">{result}</div>}
    </div>
  );
}

function RestorePage({ jobs, setNotice, addJob }: { jobs: BackupJob[]; setNotice: (s: string) => void; addJob: (j: BackupJob) => void }) {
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
      const r = await callHost<{ restored: number; skippedExisting: number; bytesRestored?: number }>("restore_files", { manifestPath: manifest.trim(), targetDir: target.trim(), overwrite });
      setResult(`Restored ${r.restored} file(s)` + (r.skippedExisting ? `, skipped ${r.skippedExisting} existing (overwrite was off)` : "") + ".");
      addJob({ id: `job-${Date.now()}`, name: "Restore", scope: "restore", mode: "full", status: "succeeded", destPath: target.trim(), bytes: r.bytesRestored ?? 0, startedAt: new Date().toISOString(), manifestPath: manifest.trim() });
      setNotice("Restore finished.");
      void notifyCompletion("Restore", true);
    } catch (e) { setResult(`Restore failed: ${String(e)}`); void notifyCompletion("Restore", false); }
    finally { setBusy(false); }
  }

  return (
    <>
      <SectionTitle>Restore</SectionTitle>
      <div className="restore-grid">
      <div className="backup-col">
      <div className="panel">
        {jobs.some((j) => j.manifestPath) && (
          <div>
            <div className="field-label">Your backup sets</div>
            <div className="picker-list">
              {jobs.filter((j) => j.manifestPath).map((j) => (
                <button key={j.id} type="button" aria-pressed={manifest === j.manifestPath} className={manifest === j.manifestPath ? "picker-card selected" : "picker-card"} onClick={() => setManifest(j.manifestPath ?? "")}>
                  <img className="picker-icon" src="/icons/archive.png" alt="" />
                  <span className="picker-text"><strong>{j.name}</strong><small>{new Date(j.startedAt).toLocaleString()} · {j.scope}/{j.mode}</small></span>
                  <span className="picker-check">✓</span>
                </button>
              ))}
            </div>
          </div>
        )}
        <div><div className="field-label" style={{ marginBottom: 7 }}>Manifest path</div>
          <div className="source-row">
            <input value={manifest} onChange={(e) => setManifest(e.target.value)} placeholder="D:\Backups\my-backup\manifest.json" aria-label="Manifest path" />
            <button type="button" className="btn-mini" onClick={async () => { const p = await pickFile(); if (p) setManifest(p); }}>Browse…</button>
          </div>
        </div>
        <p className="muted">Keep all files of a backup set together — incremental/differential restores need their chain. A checksum match proves integrity; always test-restore one file and open it.</p>
        <div className="row">
          <button className="btn-ghost" disabled={busy || !manifest.trim()} onClick={verify}>Check image integrity</button>
        </div>
        <div><div className="field-label" style={{ marginBottom: 7 }}>Restore target folder</div>
          <div className="source-row">
            <input value={target} onChange={(e) => setTarget(e.target.value)} placeholder="D:\Restored" aria-label="Restore target folder" />
            <button type="button" className="btn-mini" onClick={async () => { const p = await pickFolder(); if (p) setTarget(p); }}>Browse…</button>
          </div>
        </div>
        <Switch checked={overwrite} onChange={setOverwrite} label="Overwrite existing files at the target" />
        <p className="muted">Restoring overwrites only files under the target folder you chose. Your originals are never touched.</p>
        <div className="row"><button className="btn-primary" disabled={busy || !manifest.trim()} onClick={restore}>Restore files</button></div>
      </div>
      {result && <div className="result-box" role="status">{result}</div>}
      </div>
      <div className="backup-col">
      <ImageRestorePanel addJob={addJob} />
      </div>
      </div>
    </>
  );
}

function ClonePage({ disks, setNotice }: { disks: DiskInfo[]; setNotice: (s: string) => void }) {
  const [srcId, setSrcId] = useState(disks[0]?.id ?? "");
  const [dstId, setDstId] = useState(disks[1]?.id ?? "");
  const [cloneMode, setCloneMode] = useState<"disk" | "partition">("disk");
  const [execMode, setExecMode] = useState<"smart" | "exact">("smart");
  const [confirmText, setConfirmText] = useState("");
  const [showConfirm, setShowConfirm] = useState(false);
  const [srcPart, setSrcPart] = useState("");
  const [dstPart, setDstPart] = useState("");
  const [resizeGiB, setResizeGiB] = useState<number | null>(null);
  const [result, setResult] = useState("");
  const [busy, setBusy] = useState(false);

  const GiB = 1024 ** 3;
  const source = disks.find((d) => d.id === srcId) ?? null;
  const target = disks.find((d) => d.id === dstId) ?? null;
  const allPartitions = disks.flatMap((d) => (d.partitions ?? []).filter((p) => p.devicePath).map((p) => ({ disk: d, path: p.devicePath as string, name: p.name, sizeBytes: p.sizeBytes, freeBytes: p.freeBytes })));
  const srcPartObj = allPartitions.find((p) => p.path === srcPart) ?? null;
  const dstPartObj = allPartitions.find((p) => p.path === dstPart) ?? null;

  const srcUsedBytes = srcPartObj ? Math.max(0, srcPartObj.sizeBytes - srcPartObj.freeBytes) : 0;
  const srcSizeGiB = srcPartObj ? srcPartObj.sizeBytes / GiB : 0;
  const minResizeGiB = srcPartObj ? Math.max(0, (srcUsedBytes / GiB) * 1.02) : 0;
  const resizedGiB = resizeGiB ?? srcSizeGiB;
  const resizedBytes = Math.round(resizedGiB * GiB);
  const isResized = srcPartObj ? resizedBytes < srcPartObj.sizeBytes : false;

  const diskErrors = validateClonePlan(source, target);
  const partErrors = validatePartitionClonePlan(
    srcPartObj ? { name: srcPartObj.name, sizeBytes: srcPartObj.sizeBytes, freeBytes: srcPartObj.freeBytes, driveLetter: null, isSystem: false, devicePath: srcPartObj.path } : null,
    dstPartObj ? { name: dstPartObj.name, sizeBytes: dstPartObj.sizeBytes, freeBytes: dstPartObj.freeBytes, driveLetter: null, isSystem: false, devicePath: dstPartObj.path } : null,
    resizedBytes,
  );
  const errors = cloneMode === "disk" ? diskErrors : partErrors;

  async function dryRun() {
    if (cloneMode === "partition") {
      setResult(partErrors.length === 0 && srcPartObj && dstPartObj
        ? `Dry-run OK: ${srcPartObj.name} (${formatBytes(srcPartObj.sizeBytes)}, ${formatBytes(srcUsedBytes)} used) → ${dstPartObj.name} (${formatBytes(dstPartObj.sizeBytes)}) at ${formatBytes(resizedBytes)}${isResized ? " (resized)" : ""}, mode: ${execMode}. Administrator rights required for physical partitions.`
        : `Dry-run found problems:\n${partErrors.join("\n")}`);
      return;
    }
    if (!source || !target) { setResult("Select source and target disks first."); return; }
    try {
      const errs = await callHost<string[]>("validate_clone_plan_cmd", { source, target }).catch(() => diskErrors);
      setResult(errs.length === 0
        ? `Dry-run OK: ${source.name} (${formatBytes(source.sizeBytes)}) → ${target.name} (${formatBytes(target.sizeBytes)}). Serials: ${source.serial ?? "n/a"} → ${target.serial ?? "n/a"}. Press Review & clone to confirm (administrator rights required).`
        : `Dry-run found problems:\n${errs.join("\n")}`);
    } catch (e) { setResult(String(e)); }
  }

  async function execute() {
    setShowConfirm(false);
    setBusy(true);
    try {
      type Summary = { bytesCopied: number; blocksTotal: number; blocksCopied: number; blocksSkippedUnchanged: number; blocksSkippedZero: number };
      if (cloneMode === "partition") {
        if (!srcPartObj || !dstPartObj) { setResult("Choose source and target partitions."); return; }
        const s = await callHost<Summary>("clone_partition", {
          sourceDevice: srcPart, targetDevice: dstPart, confirm: confirmText, mode: execMode,
          resizedBytes, sourceUsed: srcUsedBytes, targetSize: dstPartObj.sizeBytes,
        });
        setResult(
          `Partition cloned (${execMode}): ${formatBytes(s.bytesCopied)} copied, ${s.blocksCopied}/${s.blocksTotal} blocks written ` +
          `(${s.blocksSkippedUnchanged} unchanged + ${s.blocksSkippedZero} zero blocks skipped). ${srcPart} → ${dstPart} at ${formatBytes(resizedBytes)}.` +
          (isResized ? " Resized clone: run your OS disk-check (chkdsk / fsck) on the target partition afterwards." : ""),
        );
        setNotice("Partition clone finished.");
        void notifyCompletion("Partition clone", true);
        return;
      }
      if (!source || !target) return;
      const s = await callHost<Summary>("execute_disk_clone", { source, target, confirm: confirmText, mode: execMode });
      setResult(`Disk cloned (${execMode}): ${formatBytes(s.bytesCopied)} copied, ${s.blocksCopied}/${s.blocksTotal} blocks written (${s.blocksSkippedUnchanged} unchanged + ${s.blocksSkippedZero} zero blocks skipped). ${source.name} → ${target.name}. Verify the target boots / check its partitions before trusting it.`);
      setNotice("Disk clone finished.");
      void notifyCompletion("Disk clone", true);
    } catch (e) {
      setResult(`Clone failed: ${String(e)}. Physical disks/partitions need administrator rights; success is only reported when every required byte was written.`);
      void notifyCompletion(cloneMode === "partition" ? "Partition clone" : "Disk clone", false);
    } finally { setBusy(false); }
  }

  const pickerBtn = (selected: boolean, onClick: () => void, title: string, sub: string) => (
    <button type="button" aria-pressed={selected} className={selected ? "picker-card selected" : "picker-card"} onClick={onClick}>
      <img className="picker-icon" src="/icons/backup-drives.png" alt="" />
      <span className="picker-text"><strong>{title}</strong><small>{sub}</small></span>
      <span className="picker-check">✓</span>
    </button>
  );

  return (
    <>
      <SectionTitle>Clone &amp; migrate</SectionTitle>
      <p className="muted">Copy a whole disk or a single partition onto a larger or faster drive. A partition can be <strong>resized smaller</strong> as long as it stays above the space actually used — e.g. a 703 GiB partition with 400 GiB used fits on a 500 GiB target at 450 GiB. The target is completely wiped. Verify serial numbers, not just sizes. Administrator rights are required for physical devices.</p>
      <div className="panel">
        <div className="field-label">What do you want to clone?</div>
        <div className="segmented" role="group" aria-label="Clone mode">
          <button type="button" className={cloneMode === "disk" ? "seg-btn active" : "seg-btn"} onClick={() => setCloneMode("disk")}>Whole disk</button>
          <button type="button" className={cloneMode === "partition" ? "seg-btn active" : "seg-btn"} onClick={() => setCloneMode("partition")}>Single partition</button>
        </div>
        <div className="field-label" style={{ marginTop: 6 }}>Clone method</div>
        <div className="segmented" role="group" aria-label="Clone method">
          <button type="button" className={execMode === "smart" ? "seg-btn active" : "seg-btn"} onClick={() => setExecMode("smart")}>Smart clone</button>
          <button type="button" className={execMode === "exact" ? "seg-btn active" : "seg-btn"} onClick={() => setExecMode("exact")}>Byte-by-byte</button>
        </div>
        <p className="muted" style={{ margin: 0 }}>
          {execMode === "smart"
            ? "Smart: skips blocks that are already identical on the target and all-zero blocks — much faster for repeat clones."
            : "Byte-by-byte: copies every byte exactly as-is, including empty space. Slowest, most faithful."}
        </p>
      </div>

      {cloneMode === "partition" ? (
        <>
          <div className="picker-grid">
            <div>
              <div className="field-label">Source partition</div>
              <div className="picker-list">
                {allPartitions.map((p) => pickerBtn(srcPart === p.path, () => { setSrcPart(p.path); setResizeGiB(null); }, `${p.name} (${p.path})`, `${formatBytes(p.sizeBytes)} · ${formatBytes(Math.max(0, p.sizeBytes - p.freeBytes))} used · on ${p.disk.name}`))}
              </div>
            </div>
            <div>
              <div className="field-label">Target partition</div>
              <div className="picker-list">
                {allPartitions.map((p) => pickerBtn(dstPart === p.path, () => setDstPart(p.path), `${p.name} (${p.path})`, `${formatBytes(p.sizeBytes)} · on ${p.disk.name}`))}
              </div>
            </div>
          </div>
          {allPartitions.length === 0 && <p className="muted">No partitions with raw device paths were reported by the OS.</p>}

          {srcPartObj && (
            <div className="panel">
              <div className="field-label"><img className="field-icon" src="/icons/split.png" alt="" /> Target size for the cloned partition</div>
              <div className="resize-row">
                <input type="range" min={Math.floor(minResizeGiB * 2) / 2} max={Math.floor(srcSizeGiB)} step={0.5}
                  value={resizedGiB} disabled={srcPartObj.freeBytes <= 0}
                  onChange={(e) => setResizeGiB(Number(e.target.value))} aria-label="Cloned partition size in GiB" />
                <input type="number" min={Math.ceil(minResizeGiB)} max={Math.floor(srcSizeGiB)} step={0.5}
                  value={Number(resizedGiB.toFixed(1))} disabled={srcPartObj.freeBytes <= 0}
                  onChange={(e) => setResizeGiB(Number(e.target.value))} aria-label="Cloned partition size (GiB)" style={{ width: 130 }} />
                <span className="muted">GiB</span>
              </div>
              <p className="muted" style={{ margin: 0 }}>
                Used on source: <strong>{formatBytes(srcUsedBytes)}</strong> · Source: <strong>{formatBytes(srcPartObj.sizeBytes)}</strong>
                {dstPartObj ? <> · Target: <strong>{formatBytes(dstPartObj.sizeBytes)}</strong></> : null}
                {isResized ? <> · Cloning at <strong>{formatBytes(resizedBytes)}</strong> (resized — run disk-check on the target afterwards)</> : " · full size"}
                {srcPartObj.freeBytes <= 0 ? " · No free space reported, so shrinking is unavailable for this partition." : ""}
              </p>
            </div>
          )}
        </>
      ) : (
        <div className="picker-grid">
          <div>
            <div className="field-label">Source disk</div>
            <div className="picker-list">
              {disks.map((d) => pickerBtn(srcId === d.id, () => setSrcId(d.id), d.name, `${formatBytes(d.sizeBytes)}${d.serial ? ` · Serial ${d.serial}` : ""}${d.isSystem ? " · system disk" : ""}`))}
            </div>
          </div>
          <div>
            <div className="field-label">Target disk</div>
            <div className="picker-list">
              {disks.map((d) => pickerBtn(dstId === d.id, () => setDstId(d.id), d.name, `${formatBytes(d.sizeBytes)}${d.serial ? ` · Serial ${d.serial}` : ""}${d.isSystem ? " · system disk" : ""}`))}
            </div>
          </div>
        </div>
      )}

      {errors.length > 0 ? (
        <div className="result-box error" role="alert">{errors.map((e) => <div key={e}>⚠ {e}</div>)}</div>
      ) : (cloneMode === "disk" ? (source && target) : (srcPartObj && dstPartObj)) ? (
        <div className="result-box ok">Plan passes all safety checks.</div>
      ) : null}

      <div className="row">
        <button className="btn-ghost" onClick={dryRun}>Dry-run plan</button>
        <button className="btn-primary" disabled={busy || errors.length > 0 || (cloneMode === "partition" && (!srcPartObj || !dstPartObj))}
          onClick={() => { setConfirmText(""); setShowConfirm(true); }}>
          {busy ? "Cloning…" : "Review & clone…"}
        </button>
      </div>
      {result && <div className="result-box" role="status" style={{ whiteSpace: "pre-line" }}>{result}</div>}

      {showConfirm && (
        <div className="modal-backdrop" role="dialog" aria-modal="true" aria-labelledby="clone-wipe-title" onClick={() => setShowConfirm(false)}>
          <div className="modal-card" onClick={(e) => e.stopPropagation()}>
            <img className="modal-icon" src="/icons/recovery.png" alt="" />
            <h3 id="clone-wipe-title">This will erase the target{cloneMode === "partition" ? " partition" : " disk"}</h3>
            <p>
              Everything on <strong>{cloneMode === "partition" ? `${dstPartObj?.name} (${dstPart})` : `${target?.name} — ${target?.serial ?? ""}`}</strong> will be
              permanently wiped and replaced by {cloneMode === "partition" ? `${srcPartObj?.name} (${srcPart})` : source?.name}. This cannot be undone.
            </p>
            <p className="muted">
              Method: {execMode === "smart" ? "Smart clone, skips unchanged and zero blocks" : "Byte-by-byte exact copy"}
              {cloneMode === "partition" ? ` · Target size: ${formatBytes(resizedBytes)}${isResized ? " (resized — run disk-check on the target afterwards)" : ""}` : ""}.
              {" "}Administrator rights are required for physical devices.
            </p>
            <label>Type CLONE to confirm erasing the target
              <input value={confirmText} onChange={(e) => setConfirmText(e.target.value)} placeholder="CLONE" autoFocus />
            </label>
            <div className="row" style={{ justifyContent: "flex-end" }}>
              <button className="btn-ghost" onClick={() => setShowConfirm(false)}>Cancel</button>
              <button className="btn-primary" disabled={busy || confirmText.trim().toUpperCase() !== "CLONE"} onClick={execute}>Erase &amp; clone</button>
            </div>
          </div>
        </div>
      )}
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
          <div className="table-wrap">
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
          </div>
        </>
      )}
    </>
  );
}

function RecoveryPage() {
  const [checks, setChecks] = useState<boolean[]>([false, false, false, false]);
  const [kitDest, setKitDest] = useState("");
  const [kitResult, setKitResult] = useState("");
  const [kitBusy, setKitBusy] = useState(false);

  async function buildKit() {
    setKitBusy(true);
    try {
      const r = await callHost<{ kitPath: string; exeCopied: string; adkPresent: boolean; files: number }>(
        "build_recovery_kit", { dest: kitDest.trim() });
      setKitResult(
        `Recovery kit built at ${r.kitPath}: app copied (${r.exeCopied}), ${r.files} files hashed in manifest.json. ` +
        `Microsoft ADK detected on this machine: ${r.adkPresent ? "yes — WinPE media can be built with ADK tools" : "no — download the free Windows ADK to build bootable WinPE media (see README-RECOVERY.txt in the kit)"}. ` +
        "Copy the whole kit folder + your .scimg images to the rescue USB.",
      );
    } catch (e) { setKitResult(`Recovery kit failed: ${String(e)}`); }
    finally { setKitBusy(false); }
  }
  const steps = [
    "Create recovery media for this OS (Windows: WinPE via Microsoft ADK Tools → Emergency Disk guidance; Linux: Clonezilla-compatible bootable USB/ISO; macOS: recovery/installer media)",
    "Boot-test the medium on the actual computer",
    "Confirm the recovery environment can see both the backup location and the destination drive",
    "Restore one sample file to a separate location and open it",
  ];
  return (
    <>
      <SectionTitle>Recovery — prepare to recover when Windows won't start</SectionTitle>
      <p className="muted">Build the recovery kit below (portable app copy + instructions + ADK detection), then boot-test it. For Windows, bootable WinPE media is created with Microsoft's ADK tools — the kit tells you whether ADK is installed on this machine. Keep network/storage details outside the affected system.</p>
      <div className="panel">
        {steps.map((s, i) => (
          <label key={s} className="checkline"><input type="checkbox" checked={checks[i]} onChange={(e) => setChecks((p) => p.map((v, idx) => idx === i ? e.target.checked : v))} /> {s}</label>
        ))}
        <p className="muted">{checks.filter(Boolean).length}/4 done. Refresh recovery media whenever drivers, image handling or boot compatibility change.</p>
      </div>
      <div className="panel">
        <h3>Build recovery kit (portable offline rescue copy)</h3>
        <p className="muted">Copies the app into a kit folder with a SHA-256 manifest and per-OS boot instructions (WinPE via Microsoft ADK on Windows, bootable Linux USB, macOS Recovery). The kit detects whether the Windows ADK is installed so the instructions match your machine.</p>
        <label>Kit folder (e.g. a USB drive)<input value={kitDest} onChange={(e) => setKitDest(e.target.value)} placeholder="E:\SSD-Cloner-Recovery" /></label>
        <div className="row"><button className="btn-primary" disabled={kitBusy || !kitDest.trim()} onClick={buildKit}>{kitBusy ? "Building…" : "Build recovery kit"}</button></div>
        {kitResult && <div className="result-box" role="status">{kitResult}</div>}
      </div>
    </>
  );
}

function ToolsPage({ disks, jobs, templates, setTemplates, setNotice, goBackup }: {
  disks: DiskInfo[]; jobs: BackupJob[]; templates: BackupTemplate[]; setTemplates: (t: BackupTemplate[]) => void;
  setNotice: (s: string) => void; goBackup: (t: BackupTemplate) => void;
}) {
  const [protectPath, setProtectPath] = useState("");
  const [vhdDiskId, setVhdDiskId] = useState(disks[0]?.id ?? "");
  const [vhdDest, setVhdDest] = useState("");
  const [vhdxDest, setVhdxDest] = useState("");
  const [mountPath, setMountPath] = useState("");
  const [cloudUrl, setCloudUrl] = useState("");
  const [cloudUser, setCloudUser] = useState("");
  const [cloudPass, setCloudPass] = useState("");
  const [cloudFile, setCloudFile] = useState("");
  const [shadowVolume, setShadowVolume] = useState("C:");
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

  async function exportVhd() {
    try {
      const n = await callHost<number>("export_vhd_from_disk", { diskId: vhdDiskId, destPath: vhdDest.trim() });
      setResult(`Fixed VHD written to ${vhdDest.trim()}: ${formatBytes(n)} raw bytes + footer. Mountable as a virtual disk by Windows/Hyper-V tooling.`);
      setNotice("VHD export finished.");
    } catch (e) { setResult(`VHD export failed: ${String(e)} (administrator rights are required to read a physical disk)`); }
  }

  async function exportVhdx() {
    try {
      const n = await callHost<number>("export_vhdx_from_disk", { diskId: vhdDiskId, destPath: vhdxDest.trim() });
      setResult(`Dynamic VHDX written to ${vhdxDest.trim()}: ${formatBytes(n)} raw bytes (sparse — the file itself grows only as blocks are used).`);
      setNotice("VHDX export finished.");
    } catch (e) { setResult(`VHDX export failed: ${String(e)}`); }
  }

  async function mountVhd(mount: boolean) {
    try {
      if (mount) {
        const letters = await callHost<string[]>("mount_image", { path: mountPath.trim() });
        setResult(letters.length ? `Mounted. Drive letter(s): ${letters.join(", ")} — browse it in Explorer.` : "Mounted with no drive letter assigned (check Disk Management).");
      } else {
        await callHost("dismount_image", { path: mountPath.trim() });
        setResult("Dismounted.");
      }
      setNotice(mount ? "Image mounted." : "Image dismounted.");
    } catch (e) { setResult(`${mount ? "Mount" : "Dismount"} failed: ${String(e)}`); }
  }

  async function cloudUpload() {
    try {
      const n = await callHost<number>("upload_cloud", { url: cloudUrl.trim(), username: cloudUser, password: cloudPass, filePath: cloudFile.trim() });
      setResult(`Uploaded ${formatBytes(n)} to ${cloudUrl.trim()}.`);
      setNotice("Cloud upload finished.");
    } catch (e) { setResult(`Cloud upload failed: ${String(e)}`); }
  }

  async function createShadow() {
    try {
      const p = await callHost<string>("create_shadow_copy", { volume: shadowVolume.trim() });
      setResult(`Shadow copy created: ${p} — use this path as a quiesced imaging/clone source (CLI: clone-partition --source).`);
      setNotice("Shadow copy created.");
    } catch (e) { setResult(`Shadow copy failed: ${String(e)}`); }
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
      <div className="panel">
        <h3>Export disk to VHD (fixed virtual disk)</h3>
        <p className="muted">Streams a whole physical disk into a standard fixed-format VHD file (raw bytes + 512-byte footer) for virtual machines and archival. Administrator rights required.</p>
        <div>
          <div className="field-label">Source disk</div>
          <div className="picker-list">
            {disks.map((d) => (
              <button key={d.id} type="button" aria-pressed={vhdDiskId === d.id} className={vhdDiskId === d.id ? "picker-card selected" : "picker-card"} onClick={() => setVhdDiskId(d.id)}>
                <img className="picker-icon" src="/icons/backup-drives.png" alt="" />
                <span className="picker-text"><strong>{d.name}</strong><small>{formatBytes(d.sizeBytes)}{d.serial ? ` · Serial ${d.serial}` : ""}</small></span>
                <span className="picker-check">✓</span>
              </button>
            ))}
          </div>
        </div>
        <label>Destination .vhd path<input value={vhdDest} onChange={(e) => setVhdDest(e.target.value)} placeholder="D:\Images\disk0.vhd" /></label>
        <div className="row"><button className="btn-ghost" disabled={!vhdDest.trim() || !vhdDiskId} onClick={exportVhd}>Export fixed VHD</button></div>
        <label>Destination .vhdx path (dynamic — uses Windows Convert-VHD, administrator required)
          <input value={vhdxDest} onChange={(e) => setVhdxDest(e.target.value)} placeholder="D:\Images\disk0.vhdx" /></label>
        <div className="row"><button className="btn-ghost" disabled={!vhdxDest.trim() || !vhdDiskId} onClick={exportVhdx}>Export dynamic VHDX</button></div>
      </div>
      <div className="panel">
        <h3>Mount an image with the OS</h3>
        <p className="muted">Mounts a VHD, VHDX, or ISO file as a real drive (Windows Mount-DiskImage). Administrator rights required. For `.scimg` images use Browse image in Restore instead.</p>
        <div><div className="field-label" style={{ marginBottom: 7 }}>Image file</div>
          <div className="source-row">
            <input value={mountPath} onChange={(e) => setMountPath(e.target.value)} placeholder="D:\Images\disk0.vhd" aria-label="Image file to mount" />
            <button type="button" className="btn-mini" onClick={async () => { const p = await pickFile(); if (p) setMountPath(p); }}>Browse…</button>
          </div>
        </div>
        <div className="row">
          <button className="btn-ghost" disabled={!mountPath.trim()} onClick={() => void mountVhd(true)}>Mount</button>
          <button className="btn-ghost" disabled={!mountPath.trim()} onClick={() => void mountVhd(false)}>Dismount</button>
        </div>
      </div>
      <div className="panel">
        <h3>Upload to cloud destination</h3>
        <p className="muted">Uploads one image file over HTTPS to a WebDAV folder (Nextcloud or any WebDAV server) with your credentials. For very large images, a sync folder path (OneDrive, Google Drive, SMB) in Backup is faster.</p>
        <label>WebDAV URL<input value={cloudUrl} onChange={(e) => setCloudUrl(e.target.value)} placeholder="https://nas.example.com/remote.php/dav/files/you/Backups" /></label>
        <div className="two-col">
          <label>Username<input value={cloudUser} onChange={(e) => setCloudUser(e.target.value)} autoComplete="username" /></label>
          <label>Password<input type="password" value={cloudPass} onChange={(e) => setCloudPass(e.target.value)} autoComplete="current-password" /></label>
        </div>
        <div><div className="field-label" style={{ marginBottom: 7 }}>File to upload</div>
          <div className="source-row">
            <input value={cloudFile} onChange={(e) => setCloudFile(e.target.value)} placeholder="D:\Backups\backup-1700000000000.scimg" aria-label="File to upload" />
            <button type="button" className="btn-mini" onClick={async () => { const p = await pickFile(); if (p) setCloudFile(p); }}>Browse…</button>
          </div>
        </div>
        <div className="row"><button className="btn-primary" disabled={!cloudUrl.trim() || !cloudFile.trim()} onClick={() => void cloudUpload()}>Upload to cloud</button></div>
      </div>
      <div className="panel">
        <h3>VSS shadow copy</h3>
        <p className="muted">Creates a point-in-time snapshot of a Windows volume so imaging reads a consistent view while the live volume keeps changing. Administrator rights required; use the returned path with the CLI clone/image commands.</p>
        <div className="source-row">
          <input value={shadowVolume} onChange={(e) => setShadowVolume(e.target.value)} placeholder="C:" aria-label="Volume for shadow copy" />
          <button type="button" className="btn-ghost" disabled={!shadowVolume.trim()} onClick={() => void createShadow()}>Create shadow copy</button>
        </div>
      </div>
      {result && <div className="result-box" role="status">{result}</div>}
    </>
  );
}

function SettingsPage({ setNotice }: { setNotice: (s: string) => void }) {
  const [msg, setMsg] = useState("");
  const [busy, setBusy] = useState(false);
  const [auto, setAuto] = useState(autoUpdateEnabled());
  const [notificationsOn, setNotificationsOn] = useState(() => { try { return localStorage.getItem(NOTIFICATIONS_KEY) === "on"; } catch { return false; } });

  async function toggleNotifications(on: boolean) {
    setNotificationsOn(on);
    try { localStorage.setItem(NOTIFICATIONS_KEY, on ? "on" : "off"); } catch { /* ignore */ }
    if (on) {
      try {
        const { requestPermission } = await import("@tauri-apps/plugin-notification");
        const perm = await requestPermission();
        setMsg(perm === "granted"
          ? "Desktop notifications on — you'll be notified when backups and clones finish."
          : "Notifications permission was not granted by the OS; in-app notices still show.");
      } catch {
        setMsg("Desktop notifications need the installed desktop app (they are unavailable in browser preview).");
      }
    } else {
      setMsg("Desktop notifications off.");
    }
  }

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
        <Switch checked={auto} onChange={(v) => toggleAuto(v)} label="Automatic updates" />
        <div className="row"><button className="btn-primary" disabled={busy} onClick={checkUpdates}>{busy ? "Checking…" : "Check for updates now"}</button></div>
        {msg && <div className="result-box" role="status">{msg}</div>}
      </div>
      <div className="panel">
        <h3>Notifications</h3>
        <Switch checked={notificationsOn} onChange={(v) => void toggleNotifications(v)} label="Desktop notifications when a backup or clone finishes" />
        <p className="muted">Uses your OS notification center. Off by default; the in-app status notice always shows regardless.</p>
      </div>
      <div className="panel">
        <h3>Theme</h3>
        <p className="muted">Frosted glass (NetMonitor theme-design system): translucent white cards on a soft pastel field, blue primary actions, pink-up / blue-down chart accents. System fonts on every OS.</p>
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
