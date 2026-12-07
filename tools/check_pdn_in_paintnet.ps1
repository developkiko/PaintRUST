# Открывает файл .pdn в установленном paint.net и проверяет по заголовку главного окна,
# что программа его загрузила. Кликать никуда не нужно: paint.net закрывается сам.
#
#   powershell -File tools\check_pdn_in_paintnet.ps1 -PdnFile image.pdn [-Screenshot shot.png]
#
# Код возврата: 0 — файл загружен, 1 — paint.net его не открыл, 2 — paint.net не найден.
# Проверка локален: paint.net не входит в репозиторий, поэтому на CI не запускается.
param(
    [Parameter(Mandatory = $true)][string]$PdnFile,
    [string]$PaintNet = '',
    [string]$Screenshot = '',
    [int]$TimeoutSeconds = 120,
    # Сколько секунд заголовок должен оставаться прежним, чтобы решение стало окончательным.
    [int]$SettleSeconds = 15
)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing
Add-Type @"
using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
public static class PdnCheckWin32 {
    [StructLayout(LayoutKind.Sequential)] public struct RECT { public int Left, Top, Right, Bottom; }
    public delegate bool EnumProc(IntPtr hWnd, IntPtr lParam);
    [DllImport("user32.dll")] public static extern bool EnumWindows(EnumProc callback, IntPtr lParam);
    [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr hWnd, out uint processId);
    [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr hWnd);
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr hWnd, out RECT rect);
    [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr hWnd, IntPtr hdc, uint flags);
    [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr hWnd, int cmd);
    [DllImport("user32.dll")] public static extern bool IsIconic(IntPtr hWnd);
    [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetWindowText(IntPtr hWnd, System.Text.StringBuilder text, int count);

    public static List<IntPtr> WindowsOf(uint pid) {
        var result = new List<IntPtr>();
        EnumWindows((hWnd, lParam) => {
            uint owner;
            GetWindowThreadProcessId(hWnd, out owner);
            if (owner == pid && IsWindowVisible(hWnd)) { result.Add(hWnd); }
            return true;
        }, IntPtr.Zero);
        return result;
    }
    public static string Title(IntPtr h) {
        var sb = new System.Text.StringBuilder(512);
        GetWindowText(h, sb, 512);
        return sb.ToString();
    }
}
"@
[void][PdnCheckWin32]::SetProcessDPIAware()

$file = (Resolve-Path $PdnFile).Path
$name = [System.IO.Path]::GetFileName($file)
if (-not $PaintNet) {
    $candidates = @(
        (Join-Path $env:ProgramFiles 'paint.net\paintdotnet.exe'),
        (Join-Path ${env:ProgramFiles(x86)} 'paint.net\paintdotnet.exe')
    )
    $PaintNet = $candidates | Where-Object { Test-Path $_ } | Select-Object -First 1
}
if (-not $PaintNet -or -not (Test-Path $PaintNet)) {
    Write-Output "paint.net is not found; pass -PaintNet <path to paintdotnet.exe>"
    exit 2
}

$process = Start-Process -FilePath $PaintNet -ArgumentList ('"' + $file + '"') -PassThru
$verdict = 1
try {
    # Главным считается самое большое окно процесса, в заголовке которого есть название продукта.
    $lastTitle = ''
    $stable = 0
    foreach ($second in 1..$TimeoutSeconds) {
        Start-Sleep -Seconds 1
        if ($process.HasExited) { break }
        $best = [IntPtr]::Zero
        $bestArea = 0
        foreach ($window in [PdnCheckWin32]::WindowsOf([uint32]$process.Id)) {
            $title = [PdnCheckWin32]::Title($window)
            if (-not $title.Contains('Paint.NET')) { continue }
            $rect = New-Object PdnCheckWin32+RECT
            [void][PdnCheckWin32]::GetWindowRect($window, [ref]$rect)
            $area = ($rect.Right - $rect.Left) * ($rect.Bottom - $rect.Top)
            if ($area -gt $bestArea) { $bestArea = $area; $best = $window }
        }
        $title = if ($best -eq [IntPtr]::Zero) { '' } else { [PdnCheckWin32]::Title($best) }
        if ($title.StartsWith($name, [System.StringComparison]::OrdinalIgnoreCase)) {
            $verdict = 0
            Write-Output ("loaded after " + $second + " s: window title '" + $title + "'")
            break
        }
        if ($title -eq $lastTitle) { $stable++ } else { $lastTitle = $title; $stable = 0 }
        if ($best -ne [IntPtr]::Zero -and $title -and $stable -ge $SettleSeconds) {
            Write-Output ("not loaded: window title stayed '" + $title + "' for " + $stable + " s")
            break
        }
    }
    if ($verdict -ne 0 -and $lastTitle -eq '') {
        Write-Output "not loaded: paint.net showed no window within the timeout"
    }

    if ($Screenshot) {
        foreach ($window in [PdnCheckWin32]::WindowsOf([uint32]$process.Id)) {
            if ([PdnCheckWin32]::IsIconic($window)) { [void][PdnCheckWin32]::ShowWindow($window, 9) }
        }
        Start-Sleep -Seconds 2
        $best = [IntPtr]::Zero
        $bestRect = New-Object PdnCheckWin32+RECT
        $bestArea = 0
        foreach ($window in [PdnCheckWin32]::WindowsOf([uint32]$process.Id)) {
            $rect = New-Object PdnCheckWin32+RECT
            [void][PdnCheckWin32]::GetWindowRect($window, [ref]$rect)
            $area = ($rect.Right - $rect.Left) * ($rect.Bottom - $rect.Top)
            if ($area -gt $bestArea) { $bestArea = $area; $best = $window; $bestRect = $rect }
        }
        if ($best -ne [IntPtr]::Zero) {
            $bitmap = New-Object System.Drawing.Bitmap(($bestRect.Right - $bestRect.Left), ($bestRect.Bottom - $bestRect.Top))
            $graphics = [System.Drawing.Graphics]::FromImage($bitmap)
            $hdc = $graphics.GetHdc()
            [void][PdnCheckWin32]::PrintWindow($best, $hdc, 2)
            $graphics.ReleaseHdc($hdc)
            $bitmap.Save($Screenshot, [System.Drawing.Imaging.ImageFormat]::Png)
            $graphics.Dispose(); $bitmap.Dispose()
            Write-Output ("screenshot: " + $Screenshot)
        }
    }
}
finally {
    if (-not $process.HasExited) { Stop-Process -Id $process.Id }
}
exit $verdict
