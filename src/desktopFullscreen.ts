// Reserve plain F11 only while the desktop is visible. Escape belongs to Linux.
export function desktopShortcut(event: KeyboardEvent, visible: boolean, fullscreen: boolean): boolean | undefined {
  if (!visible || event.key !== "F11" || event.altKey || event.ctrlKey || event.shiftKey || event.metaKey) {
    return undefined;
  }
  return !fullscreen;
}
