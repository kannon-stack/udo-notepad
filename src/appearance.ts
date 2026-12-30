export const STORAGE_KEY = "udo-notepad-appearance";

export type ThemeId = "cursor-dark" | "light" | "nord" | "solarized" | "dracula" | "contrast";

export type FontId =
  | "cascadia"
  | "cascadia-mono"
  | "consolas"
  | "jetbrains"
  | "fira"
  | "courier"
  | "lucida";

export type UiFontId = "segoe" | "system" | "cascadia" | "consolas";

export type Appearance = {
  theme: ThemeId;
  font: FontId;
  fontSize: number;
  uiFont: UiFontId;
};

export type TerminalPalette = {
  background: string;
  foreground: string;
  cursor: string;
  cursorAccent: string;
  selectionBackground: string;
  black: string;
  red: string;
  green: string;
  yellow: string;
  blue: string;
  magenta: string;
  cyan: string;
  white: string;
  brightBlack: string;
  brightRed: string;
  brightGreen: string;
  brightYellow: string;
  brightBlue: string;
  brightMagenta: string;
  brightCyan: string;
  brightWhite: string;
};

export type ThemeDef = {
  id: ThemeId;
  label: string;
  monaco: string;
  monacoBase: "vs" | "vs-dark" | "hc-black";
  chrome: {
    bg: string;
    bg2: string;
    bg3: string;
    line: string;
    text: string;
    muted: string;
    accent: string;
    accent2: string;
    hover: string;
    dir: string;
    ok: string;
    warn: string;
    bad: string;
  };
  monacoColors: Record<string, string>;
  terminal: TerminalPalette;
};

export const FONTS: { id: FontId; label: string; stack: string }[] = [
  { id: "cascadia", label: "Cascadia Code", stack: '"Cascadia Code", "Cascadia Mono", Consolas, monospace' },
  { id: "cascadia-mono", label: "Cascadia Mono", stack: '"Cascadia Mono", Consolas, monospace' },
  { id: "consolas", label: "Consolas", stack: "Consolas, \"Cascadia Code\", monospace" },
  { id: "jetbrains", label: "JetBrains Mono", stack: '"JetBrains Mono", "Cascadia Code", Consolas, monospace' },
  { id: "fira", label: "Fira Code", stack: '"Fira Code", "Cascadia Code", Consolas, monospace' },
  { id: "courier", label: "Courier New", stack: '"Courier New", Courier, monospace' },
  { id: "lucida", label: "Lucida Console", stack: '"Lucida Console", Consolas, monospace' },
];

export const UI_FONTS: { id: UiFontId; label: string; stack: string }[] = [
  { id: "segoe", label: "Segoe UI", stack: '"Segoe UI", sans-serif' },
  { id: "system", label: "System UI", stack: "system-ui, sans-serif" },
  { id: "cascadia", label: "Cascadia Code", stack: '"Cascadia Code", Consolas, monospace' },
  { id: "consolas", label: "Consolas", stack: "Consolas, monospace" },
];

const darkAnsi = {
  black: "#1e1e1e",
  red: "#f85149",
  green: "#3fb950",
  yellow: "#d29922",
  blue: "#58a6ff",
  magenta: "#bc8cff",
  cyan: "#39c5cf",
  white: "#d4d4d4",
  brightBlack: "#6e7681",
  brightRed: "#ff7b72",
  brightGreen: "#56d364",
  brightYellow: "#e3b341",
  brightBlue: "#79c0ff",
  brightMagenta: "#d2a8ff",
  brightCyan: "#56d4dd",
  brightWhite: "#f0f6fc",
};

export const THEMES: ThemeDef[] = [
  {
    id: "cursor-dark",
    label: "Cursor Dark",
    monaco: "udo-cursor-dark",
    monacoBase: "vs-dark",
    chrome: {
      bg: "#1e1e1e",
      bg2: "#252526",
      bg3: "#2d2d2d",
      line: "#3c3c3c",
      text: "#d4d4d4",
      muted: "#9a9a9a",
      accent: "#0e639c",
      accent2: "#1177bb",
      hover: "#37373d",
      dir: "#9cdcfe",
      ok: "#3fb950",
      warn: "#d29922",
      bad: "#f85149",
    },
    monacoColors: {
      "editor.background": "#1e1e1e",
      "editor.foreground": "#d4d4d4",
      "editorLineNumber.foreground": "#858585",
      "editorCursor.foreground": "#aeafad",
      "editor.selectionBackground": "#264f78",
      "editor.lineHighlightBackground": "#2a2a2a",
    },
    terminal: {
      background: "#1e1e1e",
      foreground: "#d4d4d4",
      cursor: "#aeafad",
      cursorAccent: "#1e1e1e",
      selectionBackground: "#264f78",
      ...darkAnsi,
    },
  },
  {
    id: "light",
    label: "Light",
    monaco: "udo-light",
    monacoBase: "vs",
    chrome: {
      bg: "#ffffff",
      bg2: "#f3f3f3",
      bg3: "#e8e8e8",
      line: "#d0d0d0",
      text: "#1f1f1f",
      muted: "#5f5f5f",
      accent: "#0b6bcb",
      accent2: "#0958a8",
      hover: "#e4e6ea",
      dir: "#0b57d0",
      ok: "#1a7f37",
      warn: "#9a6700",
      bad: "#cf222e",
    },
    monacoColors: {
      "editor.background": "#ffffff",
      "editor.foreground": "#1f1f1f",
      "editorLineNumber.foreground": "#6e6e6e",
      "editorCursor.foreground": "#1f1f1f",
      "editor.selectionBackground": "#add6ff",
      "editor.lineHighlightBackground": "#f5f5f5",
    },
    terminal: {
      background: "#ffffff",
      foreground: "#1f1f1f",
      cursor: "#1f1f1f",
      cursorAccent: "#ffffff",
      selectionBackground: "#add6ff",
      black: "#1f1f1f",
      red: "#cf222e",
      green: "#1a7f37",
      yellow: "#9a6700",
      blue: "#0b57d0",
      magenta: "#8250df",
      cyan: "#1b7c83",
      white: "#6e7781",
      brightBlack: "#57606a",
      brightRed: "#a40e26",
      brightGreen: "#116329",
      brightYellow: "#7d4e00",
      brightBlue: "#0550ae",
      brightMagenta: "#6639ba",
      brightCyan: "#0a6b73",
      brightWhite: "#24292f",
    },
  },
  {
    id: "nord",
    label: "Nord",
    monaco: "udo-nord",
    monacoBase: "vs-dark",
    chrome: {
      bg: "#2e3440",
      bg2: "#3b4252",
      bg3: "#434c5e",
      line: "#4c566a",
      text: "#eceff4",
      muted: "#d8dee9",
      accent: "#5e81ac",
      accent2: "#81a1c1",
      hover: "#434c5e",
      dir: "#88c0d0",
      ok: "#a3be8c",
      warn: "#ebcb8b",
      bad: "#bf616a",
    },
    monacoColors: {
      "editor.background": "#2e3440",
      "editor.foreground": "#eceff4",
      "editorLineNumber.foreground": "#7b88a1",
      "editorCursor.foreground": "#d8dee9",
      "editor.selectionBackground": "#434c5e",
      "editor.lineHighlightBackground": "#3b4252",
    },
    terminal: {
      background: "#2e3440",
      foreground: "#eceff4",
      cursor: "#d8dee9",
      cursorAccent: "#2e3440",
      selectionBackground: "#434c5e",
      black: "#3b4252",
      red: "#bf616a",
      green: "#a3be8c",
      yellow: "#ebcb8b",
      blue: "#81a1c1",
      magenta: "#b48ead",
      cyan: "#88c0d0",
      white: "#e5e9f0",
      brightBlack: "#4c566a",
      brightRed: "#bf616a",
      brightGreen: "#a3be8c",
      brightYellow: "#ebcb8b",
      brightBlue: "#81a1c1",
      brightMagenta: "#b48ead",
      brightCyan: "#8fbcbb",
      brightWhite: "#eceff4",
    },
  },
  {
    id: "solarized",
    label: "Solarized Dark",
    monaco: "udo-solarized",
    monacoBase: "vs-dark",
    chrome: {
      bg: "#002b36",
      bg2: "#073642",
      bg3: "#0b3c49",
      line: "#164854",
      text: "#93a1a1",
      muted: "#839496",
      accent: "#268bd2",
      accent2: "#2aa198",
      hover: "#0b3c49",
      dir: "#2aa198",
      ok: "#859900",
      warn: "#b58900",
      bad: "#dc322f",
    },
    monacoColors: {
      "editor.background": "#002b36",
      "editor.foreground": "#93a1a1",
      "editorLineNumber.foreground": "#586e75",
      "editorCursor.foreground": "#93a1a1",
      "editor.selectionBackground": "#073642",
      "editor.lineHighlightBackground": "#073642",
    },
    terminal: {
      background: "#002b36",
      foreground: "#93a1a1",
      cursor: "#93a1a1",
      cursorAccent: "#002b36",
      selectionBackground: "#073642",
      black: "#073642",
      red: "#dc322f",
      green: "#859900",
      yellow: "#b58900",
      blue: "#268bd2",
      magenta: "#d33682",
      cyan: "#2aa198",
      white: "#eee8d5",
      brightBlack: "#586e75",
      brightRed: "#cb4b16",
      brightGreen: "#859900",
      brightYellow: "#b58900",
      brightBlue: "#268bd2",
      brightMagenta: "#6c71c4",
      brightCyan: "#2aa198",
      brightWhite: "#fdf6e3",
    },
  },
  {
    id: "dracula",
    label: "Dracula",
    monaco: "udo-dracula",
    monacoBase: "vs-dark",
    chrome: {
      bg: "#282a36",
      bg2: "#21222c",
      bg3: "#343746",
      line: "#44475a",
      text: "#f8f8f2",
      muted: "#6272a4",
      accent: "#bd93f9",
      accent2: "#ff79c6",
      hover: "#44475a",
      dir: "#8be9fd",
      ok: "#50fa7b",
      warn: "#f1fa8c",
      bad: "#ff5555",
    },
    monacoColors: {
      "editor.background": "#282a36",
      "editor.foreground": "#f8f8f2",
      "editorLineNumber.foreground": "#6272a4",
      "editorCursor.foreground": "#f8f8f2",
      "editor.selectionBackground": "#44475a",
      "editor.lineHighlightBackground": "#343746",
    },
    terminal: {
      background: "#282a36",
      foreground: "#f8f8f2",
      cursor: "#f8f8f2",
      cursorAccent: "#282a36",
      selectionBackground: "#44475a",
      black: "#21222c",
      red: "#ff5555",
      green: "#50fa7b",
      yellow: "#f1fa8c",
      blue: "#bd93f9",
      magenta: "#ff79c6",
      cyan: "#8be9fd",
      white: "#f8f8f2",
      brightBlack: "#6272a4",
      brightRed: "#ff6e6e",
      brightGreen: "#69ff94",
      brightYellow: "#ffffa5",
      brightBlue: "#d6acff",
      brightMagenta: "#ff92df",
      brightCyan: "#a4ffff",
      brightWhite: "#ffffff",
    },
  },
  {
    id: "contrast",
    label: "High Contrast",
    monaco: "udo-contrast",
    monacoBase: "hc-black",
    chrome: {
      bg: "#000000",
      bg2: "#0a0a0a",
      bg3: "#1a1a1a",
      line: "#ffffff",
      text: "#ffffff",
      muted: "#f0f0f0",
      accent: "#ffff00",
      accent2: "#00ffff",
      hover: "#1f1f1f",
      dir: "#00ffff",
      ok: "#00ff00",
      warn: "#ffff00",
      bad: "#ff0000",
    },
    monacoColors: {
      "editor.background": "#000000",
      "editor.foreground": "#ffffff",
      "editorLineNumber.foreground": "#ffffff",
      "editorCursor.foreground": "#ffff00",
      "editor.selectionBackground": "#0000ff",
      "editor.lineHighlightBackground": "#1a1a1a",
    },
    terminal: {
      background: "#000000",
      foreground: "#ffffff",
      cursor: "#ffff00",
      cursorAccent: "#000000",
      selectionBackground: "#0000ff",
      black: "#000000",
      red: "#ff0000",
      green: "#00ff00",
      yellow: "#ffff00",
      blue: "#00aaff",
      magenta: "#ff00ff",
      cyan: "#00ffff",
      white: "#ffffff",
      brightBlack: "#c0c0c0",
      brightRed: "#ff5555",
      brightGreen: "#55ff55",
      brightYellow: "#ffff55",
      brightBlue: "#55aaff",
      brightMagenta: "#ff55ff",
      brightCyan: "#55ffff",
      brightWhite: "#ffffff",
    },
  },
];

export const DEFAULT_APPEARANCE: Appearance = {
  theme: "cursor-dark",
  font: "cascadia",
  fontSize: 14,
  uiFont: "segoe",
};

const THEME_IDS = new Set(THEMES.map((theme) => theme.id));
const FONT_IDS = new Set(FONTS.map((font) => font.id));
const UI_FONT_IDS = new Set(UI_FONTS.map((font) => font.id));

export function themeById(id: string): ThemeDef {
  return THEMES.find((theme) => theme.id === id) ?? THEMES[0];
}

export function fontStack(id: string): string {
  return FONTS.find((font) => font.id === id)?.stack ?? FONTS[0].stack;
}

export function uiFontStack(id: string): string {
  return UI_FONTS.find((font) => font.id === id)?.stack ?? UI_FONTS[0].stack;
}

export function clampFontSize(value: unknown): number {
  const size = typeof value === "number" ? value : Number(value);
  if (!Number.isFinite(size)) return DEFAULT_APPEARANCE.fontSize;
  return Math.min(24, Math.max(10, Math.round(size)));
}

export function normalizeAppearance(raw: unknown): Appearance {
  const value = raw && typeof raw === "object" ? raw as Record<string, unknown> : {};
  return {
    theme: THEME_IDS.has(value.theme as ThemeId) ? value.theme as ThemeId : DEFAULT_APPEARANCE.theme,
    font: FONT_IDS.has(value.font as FontId) ? value.font as FontId : DEFAULT_APPEARANCE.font,
    fontSize: clampFontSize(value.fontSize ?? DEFAULT_APPEARANCE.fontSize),
    uiFont: UI_FONT_IDS.has(value.uiFont as UiFontId) ? value.uiFont as UiFontId : DEFAULT_APPEARANCE.uiFont,
  };
}

export function loadAppearance(storage: Pick<Storage, "getItem"> = localStorage): Appearance {
  try {
    const raw = storage.getItem(STORAGE_KEY);
    return raw ? normalizeAppearance(JSON.parse(raw)) : { ...DEFAULT_APPEARANCE };
  } catch {
    return { ...DEFAULT_APPEARANCE };
  }
}

export function saveAppearance(appearance: Appearance, storage: Pick<Storage, "setItem"> = localStorage) {
  storage.setItem(STORAGE_KEY, JSON.stringify(normalizeAppearance(appearance)));
}

export function applyChrome(appearance: Appearance, root: HTMLElement = document.documentElement) {
  const theme = themeById(appearance.theme);
  root.dataset.theme = theme.id;
  root.style.setProperty("--bg", theme.chrome.bg);
  root.style.setProperty("--bg-2", theme.chrome.bg2);
  root.style.setProperty("--bg-3", theme.chrome.bg3);
  root.style.setProperty("--line", theme.chrome.line);
  root.style.setProperty("--text", theme.chrome.text);
  root.style.setProperty("--muted", theme.chrome.muted);
  root.style.setProperty("--accent", theme.chrome.accent);
  root.style.setProperty("--accent-2", theme.chrome.accent2);
  root.style.setProperty("--hover", theme.chrome.hover);
  root.style.setProperty("--dir", theme.chrome.dir);
  root.style.setProperty("--ok", theme.chrome.ok);
  root.style.setProperty("--warn", theme.chrome.warn);
  root.style.setProperty("--bad", theme.chrome.bad);
  root.style.setProperty("--mono", fontStack(appearance.font));
  root.style.setProperty("--ui", uiFontStack(appearance.uiFont));
  root.style.setProperty("--editor-size", `${appearance.fontSize}px`);
}
