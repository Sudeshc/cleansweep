# CleanSweep — Windows 11 System Cleaner & Optimizer

A native Windows 11 desktop application built with **Rust + Tauri v2 + React + TypeScript + Tailwind CSS (Windows 11 Fluent Design)** that replicates the full functionality of CCleaner.

## Features

- **Health Check**: Unified PC Health Score across **Privacy**, **Space**, **Speed**, and **Security** (`winget`) with one-click **Make it Better** optimization.
- **Custom Clean**: Granular **Windows** & **Applications** cleaning with **Analyze** preview and **Run Cleaner** across Edge, Chrome, Firefox, Brave, Opera, Vivaldi, IE/WinINet, Explorer MRUs/Thumbnails/Jump Lists, Recycle Bin (Win32 API), Clipboard (Win32 API), Temp files, Memory Dumps, Chkdsk fragments, Windows Logs, WER, DNS Cache, Font Cache, Prefetch, Event Logs, Windows Update Cache, GPU Shader Caches, Store/Teams/Discord/VS Code/Steam/Spotify/Package Manager caches, SQLite `VACUUM` database compaction, and Custom Include paths.
- **Performance Optimizer**: Detects active startup apps and third-party background services, displays RAM impact, puts apps to sleep (with reversible snapshot storage), and wakes them up on demand.
- **Driver Updater**: Enumerates installed PnP hardware drivers via WMI/CIM, flags error codes or aging drivers, queries Windows Update COM API for driver updates, exports OEM driver backups via `pnputil`, and links directly to Windows 11 Optional Driver Updates.
- **Registry Cleaner**: Scans all 15 Windows Registry integrity categories (Missing Shared DLLs, Unused File Extensions, ActiveX/CLSID, Type Libraries, Applications, Fonts, App Paths, Help Files, Installer, Obsolete Software, Run At Startup, Start Menu Ordering, MUI Cache, Sound Events, Windows Services) and **automatically exports a standard `.reg` backup** before fixing, with a built-in Backups Manager to restore `.reg` files.
- **Tools**:
  - **Uninstall**: Lists Win32 & Microsoft Store (UWP/MSIX) apps with Uninstall, Repair, Rename, Delete Entry, and Save to Text.
  - **Software Updater**: Checks and upgrades outdated apps silently via `winget`.
  - **Startup**: Manages Windows Registry Run/Startup folders, Scheduled Tasks, Explorer Context Menu handlers, and Windows Services (Enable / Disable / Delete / Export).
  - **Browser Plugins**: Inspects and manages Edge, Chrome, Brave, Vivaldi, and Firefox extensions.
  - **Disk Analyzer**: Categorized disk scan (Pictures, Music, Documents, Video, Compressed, Email, Everything) with interactive donut chart, largest subfolders, and largest files actions.
  - **Duplicate Finder**: Fast 2-stage size + partial hash + full SHA-256 duplicate detection with ignore rules, auto-select duplicates, and Recycle Bin / permanent deletion.
  - **System Restore**: Lists Windows VSS restore points (locking the latest for safety), creates checkpoints, and removes older restore points via `srclient.dll`.
  - **Drive Wiper**: Free Space Only or Entire Drive (OS drive protected) with 1-pass Simple, 3-pass DOD 5220.22-M, 7-pass NSA, and 35-pass Gutmann overwrite modes, live progress, and cancel support.
- **Options & Safety**:
  - **Dry-Run Mode** toggle right in the top bar (OFF by default; toggle ON to safely simulate all destructive actions).
  - **UAC Administrator** detection + one-click **Run as Admin** elevation.
  - **Cookies Manager** with dual-pane Keep/Delete lists and **Intelligent Scan**.
  - **Include / Exclude** files, folders, and registry keys with native Windows file/folder pickers.
  - **Scheduling** wired directly to Windows Task Scheduler (`CleanSweepAutoClean`).
  - **Smart Cleaning** settings + Windows 11 System Tray Quick Clean menu.
  - **Windows 11 Light / Dark / System Theme** switcher.

## Development & Build

```powershell
# Install frontend dependencies
npm install

# Run in development mode (launches native Windows 11 Tauri window)
npm run tauri dev

# Build production Windows 11 executable & MSI/NSIS installers
npm run tauri build
```
