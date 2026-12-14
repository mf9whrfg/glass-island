$ErrorActionPreference = "Stop"

$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH"
$root = $PSScriptRoot
Set-Location $root

Write-Host "[1/5] Stopping running GlassIsland instances..."
Get-Process -Name "glass-island","GlassIsland" -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
Start-Sleep -Milliseconds 900

Write-Host "[2/5] Running tests and release build..."
cargo test --quiet
if ($LASTEXITCODE -ne 0) { throw "cargo test failed" }
cargo build --release
if ($LASTEXITCODE -ne 0) { throw "cargo build --release failed" }

$releaseExe = Join-Path $root "target\release\glass-island.exe"
$icoPath = Join-Path $root "assets\icon.ico"
$desktopDir = [Environment]::GetFolderPath("Desktop")
$desktopExe = Join-Path $desktopDir "GlassIsland.exe"

if (Test-Path $icoPath) {
    Write-Host "[3/5] Embedding icon into release binary..."
    Add-Type @"
using System;
using System.IO;
using System.Runtime.InteropServices;

public static class PeIconEmbedder {
    [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    private static extern IntPtr BeginUpdateResourceW(string pFileName, bool bDeleteExistingResources);

    [DllImport("kernel32.dll", SetLastError = true)]
    private static extern bool UpdateResourceW(IntPtr hUpdate, IntPtr lpType, IntPtr lpName, ushort wLanguage, byte[] lpData, uint cbData);

    [DllImport("kernel32.dll", SetLastError = true)]
    private static extern bool EndUpdateResourceW(IntPtr hUpdate, bool fDiscard);

    [DllImport("shell32.dll")]
    private static extern void SHChangeNotify(uint wEventId, uint uFlags, IntPtr dwItem1, IntPtr dwItem2);

    public static void Embed(string exePath, string icoPath) {
        byte[] ico = File.ReadAllBytes(icoPath);
        using (var ms = new MemoryStream(ico))
        using (var br = new BinaryReader(ms)) {
            ushort reserved = br.ReadUInt16();
            ushort type = br.ReadUInt16();
            ushort count = br.ReadUInt16();
            if (reserved != 0 || type != 1 || count == 0) {
                throw new InvalidDataException("Invalid ICO header");
            }

            var grpStream = new MemoryStream();
            var bw = new BinaryWriter(grpStream);
            bw.Write((ushort)0);
            bw.Write((ushort)1);
            bw.Write(count);

            IntPtr hUpdate = BeginUpdateResourceW(exePath, false);
            if (hUpdate == IntPtr.Zero) {
                throw new InvalidOperationException("BeginUpdateResourceW failed: " + Marshal.GetLastWin32Error());
            }

            try {
                for (ushort i = 0; i < count; i++) {
                    byte w = br.ReadByte();
                    byte h = br.ReadByte();
                    byte cc = br.ReadByte();
                    byte res = br.ReadByte();
                    ushort planes = br.ReadUInt16();
                    ushort bpp = br.ReadUInt16();
                    uint size = br.ReadUInt32();
                    uint offset = br.ReadUInt32();

                    byte[] img = new byte[size];
                    Buffer.BlockCopy(ico, (int)offset, img, 0, (int)size);

                    ushort iconId = (ushort)(i + 1);
                    if (!UpdateResourceW(hUpdate, (IntPtr)3, (IntPtr)iconId, 0, img, size)) {
                        throw new InvalidOperationException("UpdateResourceW RT_ICON failed: " + Marshal.GetLastWin32Error());
                    }

                    bw.Write(w);
                    bw.Write(h);
                    bw.Write(cc);
                    bw.Write(res);
                    bw.Write(planes);
                    bw.Write(bpp);
                    bw.Write(size);
                    bw.Write(iconId);
                }

                byte[] grpBytes = grpStream.ToArray();
                if (!UpdateResourceW(hUpdate, (IntPtr)14, (IntPtr)1, 0, grpBytes, (uint)grpBytes.Length)) {
                    throw new InvalidOperationException("UpdateResourceW RT_GROUP_ICON failed: " + Marshal.GetLastWin32Error());
                }

                if (!EndUpdateResourceW(hUpdate, false)) {
                    throw new InvalidOperationException("EndUpdateResourceW failed: " + Marshal.GetLastWin32Error());
                }
            } catch {
                EndUpdateResourceW(hUpdate, true);
                throw;
            }
        }
    }

    public static void RefreshShell() {
        SHChangeNotify(0x08000000, 0x0000, IntPtr.Zero, IntPtr.Zero);
    }
}
"@
    [PeIconEmbedder]::Embed($releaseExe, $icoPath)
}

Write-Host "[4/5] Publishing to Desktop: $desktopExe"
Copy-Item -Path $releaseExe -Destination $desktopExe -Force
if (Get-Member -InputObject ([PeIconEmbedder]) -Name "RefreshShell" -ErrorAction SilentlyContinue) {
    [PeIconEmbedder]::RefreshShell()
}

# Sync autostart registry entry to Desktop executable if autostart is enabled in config
$cfgPath = Join-Path $env:APPDATA "GlassIsland\config.json"
$autostartEnabled = $true
if (Test-Path $cfgPath) {
    try {
        $cfg = Get-Content $cfgPath -Raw | ConvertFrom-Json
        if ($null -ne $cfg.autostart) { $autostartEnabled = [bool]$cfg.autostart }
    } catch {}
}
if ($autostartEnabled) {
    Set-ItemProperty -Path "HKCU:\Software\Microsoft\Windows\CurrentVersion\Run" -Name "GlassIsland" -Value "`"$desktopExe`""
}

Write-Host "[5/5] Launching GlassIsland from Desktop..."
$proc = Start-Process -FilePath $desktopExe -PassThru
Start-Sleep -Seconds 2
$live = Get-Process -Id $proc.Id -ErrorAction SilentlyContinue
if ($live) {
    $priv = [math]::Round($live.PrivateMemorySize64 / 1MB, 2)
    $ws = [math]::Round($live.WorkingSet64 / 1MB, 2)
    Write-Host "OK: GlassIsland.exe running (PID=$($live.Id), PrivateMB=$priv, WorkingSetMB=$ws)"
} else {
    throw "GlassIsland.exe failed to stay running"
}
