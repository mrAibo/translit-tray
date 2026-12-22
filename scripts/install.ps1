<#
Собирает Translit Tray и ставит его в отдельную папку, чтобы запущенная программа не мешала пересборке.

  1. Закрывает работающую программу (как «Выход» в меню).
  2. cargo build --release.
  3. Копирует exe в %LOCALAPPDATA%\Programs\translit-tray.
  4. Если автозапуск включён, исправляет в нём путь.
  5. Запускает установленную копию.

Прав администратора не нужно. Настройки в %APPDATA%\translit-tray не трогает. Повторный запуск обновляет.
#>
$ErrorActionPreference = 'Stop'

Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class InstallNative {
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindow(string cls, string title);
    [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr hwnd, uint msg, IntPtr w, IntPtr l);
}
'@

$root = Split-Path $PSScriptRoot -Parent
$dir = Join-Path $env:LOCALAPPDATA 'Programs\translit-tray'
$exe = Join-Path $dir 'translit-tray.exe'
$runKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'

# Просим закрыться только установленную копию: 0.1.0 на WM_CLOSE теряет иконку, но продолжает работать.
$running = @(Get-Process -Name translit-tray -ErrorAction SilentlyContinue)
if ($running | Where-Object { $_.Path -ne $exe }) {
    throw 'Работает другая копия Translit Tray: выберите «Выход» в её меню и повторите.'
}
if ($running) {
    $window = [InstallNative]::FindWindow('TranslitTrayWindow', $null)
    [void][InstallNative]::PostMessage($window, 0x10, [IntPtr]::Zero, [IntPtr]::Zero) # WM_CLOSE
    if (-not $running[0].WaitForExit(5000)) { throw 'translit-tray не закрылся: выберите «Выход» в его меню и повторите.' }
}

Push-Location $root
try {
    cargo build --release --locked
    if ($LASTEXITCODE -ne 0) { throw 'Сборка не удалась' }
}
finally { Pop-Location }

New-Item -ItemType Directory -Force -Path $dir | Out-Null
Copy-Item -Force (Join-Path $root 'target\release\translit-tray.exe') $exe

if (Get-ItemProperty -Path $runKey -Name TranslitTray -ErrorAction SilentlyContinue) {
    Set-ItemProperty -Path $runKey -Name TranslitTray -Value ('"' + $exe + '"')
}

Start-Process -FilePath $exe
"Готово: $exe"
