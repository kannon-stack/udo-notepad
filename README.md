# $udo-N0tepad

Cursor-style notepad that can turn a terminal tab into a persistent QEMU Linux VM.

## Run

```powershell
npm install
npm run tauri dev
```

For a standalone Windows executable, run `npm run tauri build -- --no-bundle` and open `src-tauri\target\release\udo-notepad.exe`. The executable embeds the editor, not QEMU or Debian. Windows needs WebView2, QEMU and qemu-img for VM use. `npm run dev` alone serves the interface without native commands.

Use New File for a blank note and Ctrl+S to save. Saving an untitled file opens its folder in Explorer. Open Folder switches workspaces; expand a folder to see files. The app asks before discarding unsaved edits.

Settings holds the theme and fonts. Choose Cursor Dark, Light, Nord, Solarized Dark, Dracula, or High Contrast, then set the editor font, font size, and interface font. The choice is saved on this machine. `$udo settings` opens the same dialog.

## Commands

Enter commands at the start of a fresh line in the app terminal, not in Cursor. `$udo help` lists them. Ordinary commands go to PowerShell or the selected VM's serial console.

- `$udo vm [name]` start or open a named VM
- `$udo desktop` show the VM display alongside the editor; this does not install a GUI. With the desktop visible, click Full screen or press F11. Press F11 again or move the pointer to the top center and click Exit full screen to return. Escape still goes to Linux.
- `$udo desktop install` send the XFCE install command to a root shell with networking
- `$udo hardware [name]` manage a running or stopped VM. Use a name from PowerShell to manage a stopped disk.
- `$udo halt` request a normal shutdown. Wait for the stopped message or check `$udo ls`. If first boot ignores it, Hardware → Force off cuts power and may lose data.
- `$udo provision` send the setup commands after logging in as root
- `$udo image` download the Debian guest image
- `$udo ls` list VMs
- `$udo settings` open theme and font settings

Default isolation: NAT only, no host folder share, clipboard off.

Guest disks live in `%LOCALAPPDATA%\udo-N0tepad\vms\<name>\`.

QEMU is discovered from `%LOCALAPPDATA%\udo-N0tepad\qemu-official\`, then Program Files, `%LOCALAPPDATA%\udo-N0tepad\qemu\`, then PATH.

Debian 13 nocloud first boot asks for timezone and a root password on the serial console. After login as root, `$udo provision` creates user `udo`, installs SSH, brands the guest, and attempts to expand the filesystem. Set a private password with `passwd udo` in the root shell when setup finishes. Provisioning no longer sets a shared password or changes existing passwords. Change any old default credentials before enabling SSH forwarding.

Disk growth and snapshot operations require the VM to be stopped. The hardware dialog uses one disk snapshot slot, `snap0`. It does not preserve memory. CPU and RAM changes take effect at the next start.

## Verification

Use Node 22.18+ or 24+ for native TypeScript tests. Run `npm test`, `npm run build`, `cargo test --locked --manifest-path src-tauri/Cargo.toml`, and `python -m unittest discover -s tests`. Use a disposable VM for first-boot and snapshot tests, not a disk containing work.
