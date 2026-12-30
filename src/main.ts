import { desktopShortcut } from "./desktopFullscreen";
import { TerminalInput } from "./terminalInput";
import {
  FONTS,
  THEMES,
  UI_FONTS,
  applyChrome,
  fontStack,
  loadAppearance,
  normalizeAppearance,
  saveAppearance,
  themeById,
  type Appearance,
} from "./appearance";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { confirm, open, save } from "@tauri-apps/plugin-dialog";
import { Terminal } from "@xterm/xterm";
import { FitAddon } from "@xterm/addon-fit";
import RFB from "@novnc/novnc";
import * as monaco from "monaco-editor";
import editorWorker from "monaco-editor/editor/editor.worker?worker";
import jsonWorker from "monaco-editor/language/json/json.worker?worker";
import cssWorker from "monaco-editor/language/css/css.worker?worker";
import htmlWorker from "monaco-editor/language/html/html.worker?worker";
import tsWorker from "monaco-editor/language/typescript/ts.worker?worker";
import "@xterm/xterm/css/xterm.css";
import "../node_modules/monaco-editor/min/vs/editor/editor.main.css";

self.MonacoEnvironment = {
  getWorker(_: string, label: string) {
    if (label === "json") return new jsonWorker();
    if (label === "css" || label === "scss" || label === "less") return new cssWorker();
    if (label === "html" || label === "handlebars" || label === "razor") return new htmlWorker();
    if (label === "typescript" || label === "javascript") return new tsWorker();
    return new editorWorker();
  },
};

type HostStatus = {
  qemuPath: string | null;
  qemuVersion: string | null;
  accel: string;
  imageReady: boolean;
  warnings: string[];
  freeDiskGb: number;
};

type VmConfig = {
  name: string;
  cpus: number;
  ramMb: number;
  diskGb: number;
  network: boolean;
  clipboard: boolean;
  sharedFolder: string | null;
  usb: boolean;
  gpu: string;
  firmware: string;
  bootOrder: string;
  isoPath: string | null;
  extraNics: number;
  sshForward: boolean;
  provisioned: boolean;
};

type VmSummary = {
  name: string;
  running: boolean;
  config: VmConfig;
  accel: string | null;
  serialReady: boolean;
  desktopWsPort: number | null;
};

type TermTab = {
  id: string;
  title: string;
  kind: "host" | "vm";
  vmName?: string;
  ptyId?: string;
  term: Terminal;
  fit: FitAddon;
  el: HTMLDivElement;
  input: TerminalInput;
};

const encoder = new TextEncoder();


let editor: monaco.editor.IStandaloneCodeEditor;
let currentFile: string | null = null;
let savedVersion = 0;
let desktopName: string | null = null;
let saving = false;
let starting = 0;
const tabs: TermTab[] = [];
let activeTab: TermTab | null = null;
let activeVm: string | null = null;
let desktopRfb: RFB | null = null;
const pendingPty = new Map<string, Uint8Array[]>();
const pendingSerial = new Map<string, Uint8Array[]>();
let appearance: Appearance = loadAppearance();

function bufferBytes(store: Map<string, Uint8Array[]>, key: string, bytes: Uint8Array) {
  const chunks = store.get(key) ?? [];
  chunks.push(bytes);
  store.set(key, chunks);
}

function flushBytes(store: Map<string, Uint8Array[]>, key: string, term: Terminal) {
  const chunks = store.get(key);
  if (!chunks) return;
  for (const chunk of chunks) term.write(chunk);
  store.delete(key);
}

const $ = <T extends HTMLElement>(id: string) => document.getElementById(id) as T;

function b64encode(text: string): string {
  const bytes = encoder.encode(text);
  let bin = "";
  bytes.forEach((b) => (bin += String.fromCharCode(b)));
  return btoa(bin);
}

function b64decode(data: string): Uint8Array {
  const bin = atob(data);
  const bytes = new Uint8Array(bin.length);
  for (let i = 0; i < bin.length; i++) bytes[i] = bin.charCodeAt(i);
  return bytes;
}

function languageFor(path: string): string {
  if (path.endsWith(".ts")) return "typescript";
  if (path.endsWith(".js")) return "javascript";
  if (path.endsWith(".json")) return "json";
  if (path.endsWith(".css")) return "css";
  if (path.endsWith(".html")) return "html";
  if (path.endsWith(".rs")) return "rust";
  if (path.endsWith(".md")) return "markdown";
  return "plaintext";
}

async function refreshHost(): Promise<HostStatus> {
  const status = await invoke<HostStatus>("host_status");
  if (!status || typeof status !== "object") {
    throw new Error("host_status returned no data");
  }
  const pill = $("status-pill");
  pill.textContent = status.qemuPath
    ? `QEMU ${status.accel.toUpperCase()} · disk ${status.freeDiskGb} GB`
    : "QEMU missing";
  $("status-left").textContent = activeVm ? `vm:${activeVm}` : "notepad";
  return status;
}

async function showFirstRun() {
  const status = await refreshHost();
  const body = $("first-run-body");
  body.textContent = [
    `QEMU: ${status.qemuPath ?? "missing"}`,
    `Version: ${status.qemuVersion ?? "n/a"}`,
    `Accel: ${status.accel}`,
    `Guest image: ${status.imageReady ? "ready" : "missing"}`,
    `Free disk: ${status.freeDiskGb} GB`,
    "",
    ...(status.warnings.length ? status.warnings : ["Host looks ready."]),
    "",
    "Type $udo help in the terminal.",
  ].join("\n");
  if (status.warnings.length) {
    $("first-run").classList.remove("hidden");
  }
}

function dirty() {
  return editor.getModel()!.getAlternativeVersionId() !== savedVersion;
}

async function canReplace() {
  return !saving && (!dirty() || await confirm("Discard unsaved changes?", { kind: "warning" }));
}

let fullscreenChange = Promise.resolve();

function setDesktopFullscreen(enabled: boolean) {
  // Serialize native window changes, including a disconnect during entry.
  fullscreenChange = fullscreenChange.then(async () => {
    const pane = $("desktop-pane");
    if (enabled && (!desktopRfb || pane.classList.contains("hidden"))) return;
    if (pane.classList.contains("fullscreen") === enabled) return;
    await getCurrentWindow().setFullscreen(enabled);
    pane.classList.toggle("fullscreen", enabled);
    document.querySelectorAll<HTMLElement>(".titlebar, .sidebar, .tabs, .terminal-dock, .statusbar").forEach((el) => {
      el.inert = enabled;
    });
    if (!pane.classList.contains("hidden")) desktopRfb?.focus({ preventScroll: true });
    if (!enabled) activeTab?.fit.fit();
  }).catch(report);
}

function showPane(desktop: boolean) {
  if (!desktop) setDesktopFullscreen(false);
  $("editor").classList.toggle("hidden", desktop);
  $("desktop-pane").classList.toggle("hidden", !desktop);
  const bar = $("editor-tabs");
  bar.replaceChildren();
  const code = document.createElement("button");
  code.id = "tab-code";
  code.className = desktop ? "tab" : "tab active";
  code.textContent = currentFile ?? "Untitled";
  code.onclick = () => showPane(false);
  bar.append(code);
  if (desktopName) {
    const screen = document.createElement("button");
    screen.className = desktop ? "tab active" : "tab";
    screen.textContent = `desktop:${desktopName}`;
    screen.onclick = () => showPane(true);
    bar.append(screen);
    if (desktop) {
      const expand = document.createElement("button");
      expand.id = "desktop-expand";
      expand.textContent = "Full screen · F11";
      expand.onclick = () => setDesktopFullscreen(true);
      bar.append(expand);
    }
  }
  if (!desktop) editor.layout();
}

function loadDocument(path: string | null, text: string) {
  currentFile = path;
  editor.setValue(text);
  savedVersion = editor.getModel()!.getAlternativeVersionId();
  monaco.editor.setModelLanguage(editor.getModel()!, languageFor(path ?? ""));
  showPane(false);
  editor.focus();
  report("Ctrl+S to save");
}

async function openFolder() {
  const selected = await open({ directory: true, multiple: false });
  if (!selected || Array.isArray(selected) || !await canReplace()) return;
  await invoke("workspace_set", { path: selected });
  $("workspace-label").textContent = selected;
  loadDocument(null, "");
  await renderTree("");
}

async function renderTree(rel: string, tree = $("file-tree")) {
  tree.replaceChildren();
  const entries = await invoke<Array<{ name: string; path: string; isDir: boolean }>>("list_dir", { rel });
  for (const entry of entries) {
    const item = document.createElement("div");
    item.className = `file-item ${entry.isDir ? "dir" : ""}`;
    item.style.paddingLeft = `${8 + rel.split("/").filter(Boolean).length * 12}px`;
    item.textContent = entry.isDir ? `▸ ${entry.name}` : entry.name;
    tree.append(item);
    if (entry.isDir) {
      const children = document.createElement("div");
      children.hidden = true;
      tree.append(children);
      item.onclick = async () => {
        children.hidden = !children.hidden;
        item.textContent = `${children.hidden ? "▸" : "▾"} ${entry.name}`;
        if (!children.hidden) await renderTree(entry.path, children);
      };
    } else {
      item.onclick = async () => {
        if (entry.path === currentFile) return showPane(false);
        if (await canReplace()) loadDocument(entry.path, await invoke<string>("read_text", { rel: entry.path }));
      };
    }
  }
}

async function saveFile() {
  if (saving) return;
  saving = true;
  try {
    let rel = currentFile;
    if (!rel) {
      const root = await invoke<string | null>("workspace_get");
      const path = await save({ defaultPath: root ? `${root}\\Untitled.txt` : "Untitled.txt" });
      if (!path) return;
      const split = Math.max(path.lastIndexOf("\\"), path.lastIndexOf("/"));
      const folder = path.slice(0, split + 1);
      await invoke("workspace_set", { path: folder });
      $("workspace-label").textContent = folder;
      rel = path.slice(split + 1);
    }
    const version = editor.getModel()!.getAlternativeVersionId();
    await invoke("write_text", { rel, contents: editor.getValue() });
    savedVersion = version;
    if (!currentFile) {
      currentFile = rel;
      monaco.editor.setModelLanguage(editor.getModel()!, languageFor(rel));
      showPane(false);
      await renderTree("");
    }
    report(dirty() ? "Unsaved changes" : `Saved ${rel}`);
  } finally {
    saving = false;
  }
}

function renderTermTabs() {
  const bar = $("terminal-tabs");
  bar.innerHTML = "";
  for (const tab of tabs) {
    const el = document.createElement("div");
    el.className = `tab ${activeTab?.id === tab.id ? "active" : ""}`;
    el.textContent = tab.title;
    el.onclick = () => activateTab(tab);
    bar.appendChild(el);
  }
}

function activateTab(tab: TermTab) {
  activeTab = tab;
  activeVm = tab.kind === "vm" ? tab.vmName ?? null : null;
  $("btn-hw").toggleAttribute("disabled", !activeVm);
  for (const other of tabs) other.el.classList.toggle("active", other.id === tab.id);
  tab.fit.fit();
  tab.term.focus();
  renderTermTabs();
  $("status-left").textContent = activeVm ? `vm:${activeVm}` : "notepad";
}

async function createHostTab() {
  const el = document.createElement("div");
  el.className = "term-view";
  $("terminal-stack").appendChild(el);
  const term = new Terminal(terminalOptions());
  const fit = new FitAddon();
  term.loadAddon(fit);
  term.open(el);
  fit.fit();
  const ptyId = await invoke<string>("pty_spawn", { cols: term.cols, rows: term.rows });
  const tab: TermTab = {
    id: ptyId,
    title: "PowerShell",
    kind: "host",
    ptyId,
    term,
    fit,
    el,
    input: new TerminalInput(),
  };
  tabs.push(tab);
  flushBytes(pendingPty, ptyId, term);
  bindInput(tab);
  term.onResize(({ cols, rows }) => {
    if (tab.ptyId) void invoke("pty_resize", { id: tab.ptyId, cols, rows });
  });
  activateTab(tab);
}

function report(error: unknown) {
  $("status-right").textContent = String(error);
  $("status-right").title = String(error);
  if (!$("hw-modal").classList.contains("hidden")) $("hw-info").textContent = String(error);
}

function bindInput(tab: TermTab) {
  let queue = Promise.resolve();
  tab.term.onData((data) => {
    const actions = tab.input.accept(data);
    queue = queue.then(async () => {
      for (const action of actions) {
        if (action.type === "echo") tab.term.write(action.text);
        else if (action.type === "run") {
          await runUdo(tab, action.text);
          // Ask the host shell or guest console to reprint a prompt below local output.
          if (tab.vmName) {
            await invoke("vm_serial_write", { name: tab.vmName, data: b64encode("\r") });
          } else if (tab.ptyId) {
            await invoke("pty_write", { id: tab.ptyId, data: b64encode("\r") });
          }
        } else if (tab.vmName) {
          await invoke("vm_serial_write", { name: tab.vmName, data: b64encode(action.text) });
        } else {
          await invoke("pty_write", { id: tab.ptyId, data: b64encode(action.text) });
        }
      }
    }).catch(report);
  });
}

async function runUdo(tab: TermTab, raw: string) {
  const parts = raw.trim().split(/\s+/);
  const cmd = parts[1] ?? "help";
  const arg = parts[2];
  const write = (text: string) => tab.term.writeln(text.replace(/\n/g, "\r\n"));
  try {
    if (cmd === "help") {
      write("$udo help          show commands");
      write("$udo vm [name]     start or open a named VM tab");
      write("$udo desktop       open the guest desktop tab (F11 for full screen)");
      write("$udo desktop install  install XFCE in the guest");
      write("$udo halt          ACPI-stop the current VM");
      write("$udo hardware [name]  configure a running or stopped VM");
      write("$udo image         download/verify the Debian guest image");
      write("$udo ls            list named VMs");
      write("$udo settings      open theme and font settings");
      write("First boot: press Enter, skip or set timezone, then set the root password.");
      write("Then log in as root. Run $udo provision to create user udo and install SSH.");
      return;
    }
    if (cmd === "image") {
      write("ensuring Debian guest image...");
      const path = await invoke<string>("ensure_image");
      write(`image ready: ${path}`);
      await refreshHost();
      return;
    }
    if (cmd === "ls") {
      const vms = await invoke<VmSummary[]>("vm_list");
      if (!vms.length) write("no VMs yet");
      for (const vm of vms) write(`${vm.name}  ${vm.running ? "running" : "stopped"}`);
      return;
    }
    if (cmd === "vm") {
      const name = arg || "default";
      write(`starting VM ${name}...`);
      starting++;
      try {
        const summary = await invoke<VmSummary>("vm_start", { name });
        await attachVmTab(summary);
      } finally {
        starting--;
      }
      return;
    }
    if (cmd === "desktop") {
      if (!tab.vmName) {
        write("open a VM tab first");
        return;
      }
      if (arg === "install") {
        write("installing XFCE in the guest; this needs VM network...");
        await invoke("vm_serial_write", {
          name: tab.vmName,
          data: b64encode("apt-get update && DEBIAN_FRONTEND=noninteractive apt-get install -y xfce4 lightdm dbus-x11\n"),
        });
        return;
      }
      await openDesktop(tab.vmName);
      write("desktop tab opened. If the guest has no GUI yet, run $udo desktop install");
      return;
    }
    if (cmd === "halt") {
      if (!tab.vmName) {
        write("no VM on this tab");
        return;
      }
      await invoke("vm_stop", { name: tab.vmName, force: false });
      write(`Shutdown requested for ${tab.vmName}. Check $udo ls before restarting.`);
      return;
    }
    if (cmd === "provision") {
      if (!tab.vmName) {
        write("open a VM tab and log in as root first");
        return;
      }
      const script = [
        "test \"$(id -u)\" = 0",
        `hostname '${tab.vmName}'`,
        `echo '${tab.vmName}' > /etc/hostname`,
        "mkdir -p /etc/udo-notepad",
        "printf '%s\\n' '$udo-N0tepad guest' > /etc/udo-notepad/release",
        "apt-get update",
        "DEBIAN_FRONTEND=noninteractive apt-get install -y openssh-server sudo cloud-guest-utils",
        "(id udo >/dev/null 2>&1 || useradd -m -s /bin/bash -G sudo udo)",
        "(growpart /dev/vda 1 || true)",
        "resize2fs /dev/vda1",
        "systemctl enable --now ssh",
        "touch /etc/udo-notepad/provisioned",
        "echo 'Setup complete. Run passwd udo to set a password.'",
      ].join(" && ") + " || echo 'Setup failed. Check root login and networking.'\n";
      await invoke("vm_serial_write", { name: tab.vmName, data: b64encode(script) });
      write("provision commands sent; stay logged in as root until they finish");
      return;
    }
    if (cmd === "hardware") {
      const target = arg || tab.vmName;
      if (!target) return write("Specify a VM name or open a VM tab first");
      await openHardware(target);
      return;
    }
    if (cmd === "settings") {
      openSettings();
      write("settings opened");
      return;
    }
    write(`unknown command: ${raw}`);
  } catch (err) {
    write(String(err));
  }
}

async function attachVmTab(summary: VmSummary) {
  const existing = tabs.find((t) => t.kind === "vm" && t.vmName === summary.name);
  if (existing) {
    activateTab(existing);
    return;
  }
  const el = document.createElement("div");
  el.className = "term-view";
  $("terminal-stack").appendChild(el);
  const term = new Terminal(terminalOptions());
  const fit = new FitAddon();
  term.loadAddon(fit);
  term.open(el);
  fit.fit();
  const tab: TermTab = {
    id: `vm-${summary.name}`,
    title: `vm:${summary.name}`,
    kind: "vm",
    vmName: summary.name,
    term,
    fit,
    el,
    input: new TerminalInput(),
  };
  tabs.push(tab);
  bindInput(tab);
  term.writeln(`$udo-N0tepad VM ${summary.name}  accel=${summary.accel ?? "?"}`);
  term.writeln("serial console attached. $udo desktop | $udo hardware | $udo halt");
  flushBytes(pendingSerial, summary.name, term);
  activateTab(tab);
}

async function openDesktop(name: string) {
  const summary = await invoke<VmSummary>("vm_status", { name });
  if (!summary.desktopWsPort) throw new Error("desktop is not available");
  const pane = $("desktop-screen");
  desktopRfb?.disconnect();
  pane.replaceChildren();
  desktopName = name;
  showPane(true);
  const client = new RFB(pane, `ws://127.0.0.1:${summary.desktopWsPort}`);
  desktopRfb = client;
  client.scaleViewport = true;
  client.addEventListener("connect", () => report(`Connected to ${name}`));
  client.addEventListener("disconnect", () => {
    if (client !== desktopRfb) return;
    desktopRfb = null;
    desktopName = null;
    showPane(false);
    report(`Disconnected from ${name}`);
  });
}

async function openHardware(name: string) {
  const data = await invoke<{ summary: VmSummary; live: unknown; rebootRequired: string[] }>(
    "vm_hardware_get",
    { name },
  );
  const cfg = data.summary.config;
  const body = $("hw-body");
  body.innerHTML = `
    <p class="hint" id="hw-info"></p>
    <div class="hw-grid">
      <label>CPUs</label><input id="hw-cpus" type="number" value="${cfg.cpus}" />
      <label>RAM MB</label><input id="hw-ram" type="number" value="${cfg.ramMb}" />
      <label>Disk GB</label><input id="hw-disk" type="number" value="${cfg.diskGb}" />
      <label>GPU</label>
      <select id="hw-gpu"><option ${cfg.gpu === "std" ? "selected" : ""}>std</option><option ${cfg.gpu === "virtio" ? "selected" : ""}>virtio</option><option ${cfg.gpu === "qxl" ? "selected" : ""}>qxl</option></select>
      <label>Firmware</label>
      <select id="hw-fw"><option ${cfg.firmware === "uefi" ? "selected" : ""}>uefi</option><option ${cfg.firmware === "bios" ? "selected" : ""}>bios</option></select>
      <label>Boot order</label><input id="hw-boot" />
      <label>Extra NICs</label><input id="hw-nics" type="number" value="${cfg.extraNics}" />
      <label>ISO path</label><input id="hw-iso" />
      <label>Network</label><input id="hw-net" type="checkbox" ${cfg.network ? "checked" : ""} />
      <label>Clipboard</label><input id="hw-clip" type="checkbox" disabled title="Clipboard sharing is not supported" />
      <label>USB</label><input id="hw-usb" type="checkbox" ${cfg.usb ? "checked" : ""} />
      <label>SSH forward</label><input id="hw-ssh" type="checkbox" ${cfg.sshForward ? "checked" : ""} />
      <label>Shared folder</label><input id="hw-share" />
    </div>
    <details>
      <summary>Live QEMU state</summary>
      <pre id="hw-live" class="hint"></pre>
    </details>
  `;
  $("hw-actions").innerHTML = `
      <button id="hw-save">Save config</button>
      <button id="hw-pause">Pause</button>
      <button id="hw-resume">Resume</button>
      <button id="hw-nic-off">NIC off</button>
      <button id="hw-nic-on">NIC on</button>
      <button id="hw-snap">Snapshot</button>
      <button id="hw-snap-load">Load snap</button>
      <button id="hw-snap-del">Delete snap</button>
      <button id="hw-reset">Reset</button>
      <button id="hw-power">Powerdown</button>
      <button id="hw-force">Force off</button>
      <button id="hw-usb-attach">USB attach</button>
      <button id="hw-iso-live">Attach ISO</button>
  `;
  const running = data.summary.running;
  $("hw-info").textContent = `${name} · ${running ? "Running" : "Stopped"}. Stop the VM before disk growth or snapshots. Saved configuration applies on next start.`;
  $("hw-live").textContent = JSON.stringify(data.live, null, 2);
  $<HTMLInputElement>("hw-iso").value = cfg.isoPath ?? "";
  $<HTMLInputElement>("hw-boot").value = cfg.bootOrder;
  $<HTMLInputElement>("hw-share").value = cfg.sharedFolder ?? "";
  $<HTMLInputElement>("hw-disk").disabled = running;
  for (const button of Array.from($("hw-actions").querySelectorAll<HTMLButtonElement>("button:not(#hw-save)"))) {
    button.disabled = button.id.startsWith("hw-snap") ? running : !running;
  }
  $("hw-modal").classList.remove("hidden");
  $("hw-save").onclick = async () => {
    const patch: VmConfig = {
      ...cfg,
      cpus: Number(($("hw-cpus") as HTMLInputElement).value),
      ramMb: Number(($("hw-ram") as HTMLInputElement).value),
      diskGb: Number(($("hw-disk") as HTMLInputElement).value),
      gpu: ($("hw-gpu") as HTMLSelectElement).value,
      firmware: ($("hw-fw") as HTMLSelectElement).value,
      bootOrder: ($("hw-boot") as HTMLInputElement).value,
      extraNics: Number(($("hw-nics") as HTMLInputElement).value),
      isoPath: ($("hw-iso") as HTMLInputElement).value || null,
      network: ($("hw-net") as HTMLInputElement).checked,
      clipboard: ($("hw-clip") as HTMLInputElement).checked,
      usb: ($("hw-usb") as HTMLInputElement).checked,
      sshForward: ($("hw-ssh") as HTMLInputElement).checked,
      sharedFolder: ($("hw-share") as HTMLInputElement).value || null,
    };
    await invoke("vm_hardware_set", { name, patch });
    $("status-right").textContent = "hardware saved; reboot VM for CPU/RAM/disk/GPU changes";
  };
  const actions: Record<string, string> = {
    pause: "pause", resume: "resume", "nic-off": "nic-down", "nic-on": "nic-up",
    snap: "snapshot-save", "snap-load": "snapshot-load", "snap-del": "snapshot-delete",
    reset: "reset", power: "powerdown",
  };
  for (const [id, action] of Object.entries(actions)) {
    $(`hw-${id}`).onclick = async () => {
      if (action.startsWith("snapshot-") || action === "reset") {
        if (!await confirm(`${action} on ${name}? Snapshots use slot snap0. Current data may be lost.`, { kind: "warning" })) return;
      }
      const message = await invoke<string>("vm_action", { name, action, arg: null });
      report(message || action);
      if (action.startsWith("snapshot-")) await openHardware(name);
    };
  }
  $("hw-force").onclick = async () => {
    if (await confirm(`Force off ${name}? Unsaved guest data may be lost.`, { kind: "warning" })) {
      await invoke("vm_stop", { name, force: true });
      await openHardware(name);
    }
  };
  $("hw-usb-attach").onclick = () => {
    const spec = prompt("USB vendor:product hex, e.g. 046d:c52b");
    if (spec) void invoke("vm_action", { name, action: "usb-attach", arg: spec });
  };
  $("hw-iso-live").onclick = () => {
    const iso = ($("hw-iso") as HTMLInputElement).value;
    if (iso) void invoke("vm_action", { name, action: "iso-attach", arg: iso });
  };
}

function terminalOptions() {
  const theme = themeById(appearance.theme);
  return {
    convertEol: true,
    fontFamily: fontStack(appearance.font),
    fontSize: appearance.fontSize,
    theme: theme.terminal,
  };
}

function registerThemes() {
  for (const theme of THEMES) {
    monaco.editor.defineTheme(theme.monaco, {
      base: theme.monacoBase,
      inherit: true,
      rules: [],
      colors: theme.monacoColors,
    });
  }
}

function applyAppearance(next: Appearance) {
  appearance = normalizeAppearance(next);
  saveAppearance(appearance);
  applyChrome(appearance);
  const theme = themeById(appearance.theme);
  monaco.editor.setTheme(theme.monaco);
  if (editor) {
    editor.updateOptions({
      fontFamily: fontStack(appearance.font),
      fontSize: appearance.fontSize,
    });
  }
  for (const tab of tabs) {
    tab.term.options.fontFamily = fontStack(appearance.font);
    tab.term.options.fontSize = appearance.fontSize;
    tab.term.options.theme = theme.terminal;
    tab.fit.fit();
  }
  renderSettings();
}

function renderSettings() {
  const list = $("theme-list");
  list.replaceChildren();
  for (const theme of THEMES) {
    const button = document.createElement("button");
    button.type = "button";
    button.className = `theme-card${theme.id === appearance.theme ? " active" : ""}`;
    button.dataset.theme = theme.id;
    const swatch = document.createElement("div");
    swatch.className = "theme-swatch";
    for (const color of [theme.chrome.bg, theme.chrome.bg2, theme.chrome.accent, theme.chrome.text]) {
      const chip = document.createElement("span");
      chip.style.background = color;
      swatch.appendChild(chip);
    }
    const label = document.createElement("span");
    label.textContent = theme.label;
    button.append(swatch, label);
    button.onclick = () => applyAppearance({ ...appearance, theme: theme.id });
    list.appendChild(button);
  }
  const font = $("settings-font") as HTMLSelectElement;
  if (!font.options.length) {
    for (const item of FONTS) font.add(new Option(item.label, item.id));
  }
  font.value = appearance.font;
  const uiFont = $("settings-ui-font") as HTMLSelectElement;
  if (!uiFont.options.length) {
    for (const item of UI_FONTS) uiFont.add(new Option(item.label, item.id));
  }
  uiFont.value = appearance.uiFont;
  const size = $("settings-size") as HTMLInputElement;
  size.value = String(appearance.fontSize);
  $("settings-size-value").textContent = String(appearance.fontSize);
}

function openSettings() {
  renderSettings();
  $("settings-modal").classList.remove("hidden");
}

async function boot() {
  appearance = loadAppearance();
  applyChrome(appearance);
  registerThemes();
  editor = monaco.editor.create($("editor"), {
    value: "# $udo-N0tepad\n\nOpen a folder, edit files, then type `$udo vm work` in the terminal.\n",
    language: "markdown",
    theme: themeById(appearance.theme).monaco,
    automaticLayout: true,
    minimap: { enabled: false },
    fontFamily: fontStack(appearance.font),
    fontSize: appearance.fontSize,
  });
  window.addEventListener("unhandledrejection", (event) => report(event.reason));
  savedVersion = editor.getModel()!.getAlternativeVersionId();
  showPane(false);
  editor.onDidChangeModelContent(() => report(dirty() ? "Unsaved changes" : "Saved"));
  editor.addCommand(monaco.KeyMod.CtrlCmd | monaco.KeyCode.KeyS, () => void saveFile());
  $("btn-new").onclick = async () => {
    if (await canReplace()) loadDocument(null, "");
  };
  $("desktop-exit").onclick = () => setDesktopFullscreen(false);
  // Capture before noVNC forwards the shortcut to the Linux session.
  window.addEventListener("keydown", (event) => {
    const pane = $("desktop-pane");
    const visible = !pane.classList.contains("hidden") && !document.querySelector(".modal:not(.hidden)");
    const target = desktopShortcut(event, visible, pane.classList.contains("fullscreen"));
    if (target === undefined) return;
    event.preventDefault();
    event.stopImmediatePropagation();
    if (!event.repeat) setDesktopFullscreen(target);
  }, true);
  $("btn-open").onclick = () => void openFolder();
  $("btn-save").onclick = () => void saveFile();
  $("btn-term").onclick = () => void createHostTab();
  $("btn-hw").onclick = () => activeVm && void openHardware(activeVm);
  $("btn-settings").onclick = () => openSettings();
  $("settings-close").onclick = () => $("settings-modal").classList.add("hidden");
  $("settings-font").onchange = () => applyAppearance({ ...appearance, font: ($("settings-font") as HTMLSelectElement).value as Appearance["font"] });
  $("settings-ui-font").onchange = () => applyAppearance({ ...appearance, uiFont: ($("settings-ui-font") as HTMLSelectElement).value as Appearance["uiFont"] });
  $("settings-size").oninput = () => applyAppearance({ ...appearance, fontSize: Number(($("settings-size") as HTMLInputElement).value) });
  $("hw-close").onclick = () => $("hw-modal").classList.add("hidden");
  $("first-run-close").onclick = () => $("first-run").classList.add("hidden");
  $("btn-download-image").onclick = async () => {
    $("first-run-body").textContent += "\nDownloading guest image...";
    try {
      const path = await invoke<string>("ensure_image");
      $("first-run-body").textContent += `\nReady: ${path}`;
      await refreshHost();
    } catch (err) {
      $("first-run-body").textContent += `\n${String(err)}`;
    }
  };

  try {
    await getCurrentWindow().onCloseRequested(async (event) => {
      if (starting || saving) {
        event.preventDefault();
        report("Wait for startup or saving to finish before closing.");
        return;
      }
      if (!await canReplace()) return event.preventDefault();
      const running = (await invoke<VmSummary[]>("vm_list")).filter((vm) => vm.running);
      if (running.length && !await confirm(`Force off ${running.map(vm => vm.name).join(", ")} and exit? Unsaved guest data may be lost. Cancel and use $udo halt for a clean shutdown.`, { kind: "warning" })) {
        event.preventDefault();
      }
    });
    await listen<{ name: string; running: boolean }>("vm-state", ({ payload }) => {
      if (payload.running) return;
      const tab = tabs.find(t => t.vmName === payload.name);
      tab?.term.writeln(`\r\n${payload.name} stopped. Restart with $udo vm ${payload.name}`);
      if (desktopName === payload.name) desktopRfb?.disconnect();
      if (activeVm === payload.name && !$("hw-modal").classList.contains("hidden")) void openHardware(payload.name);
    });
    await listen<{ id: string; data: string }>("pty-data", (event) => {
      const bytes = b64decode(event.payload.data);
      const tab = tabs.find((t) => t.ptyId === event.payload.id);
      if (tab) tab.term.write(bytes);
      else bufferBytes(pendingPty, event.payload.id, bytes);
    });
    await listen<{ name: string; data: string }>("serial-data", (event) => {
      const bytes = b64decode(event.payload.data);
      const tab = tabs.find((t) => t.vmName === event.payload.name);
      if (tab) tab.term.write(bytes);
      else bufferBytes(pendingSerial, event.payload.name, bytes);
    });
  } catch {
    $("status-pill").textContent = "open the desktop app for terminals and VMs";
  }

  window.addEventListener("resize", () => activeTab?.fit.fit());
  try {
    await createHostTab();
  } catch (err) {
    const el = document.createElement("div");
    el.className = "term-view active";
    el.textContent = String(err);
    $("terminal-stack").appendChild(el);
  }
  try {
    await showFirstRun();
  } catch {
    $("first-run-body").textContent = "Host checks run inside the $udo-N0tepad desktop window.";
    $("first-run").classList.remove("hidden");
  }
}

if (document.readyState === "loading") {
  window.addEventListener("DOMContentLoaded", () => void boot());
} else {
  void boot();
}
