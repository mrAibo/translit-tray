<#
Дымовая проверка Translit Tray на этой машине.

Что делает:
  1. Запускает translit-tray.exe --measure (путь можно передать параметром; по умолчанию target\release).
  2. Открывает Блокнот с пустым временным файлом, шлёт Scroll Lock и 12 примеров через keybd_event,
     копирует результат (Ctrl+A, Ctrl+C) и сравнивает с ожидаемым; печатает OK/FAIL по строке.
  3. Проверяет Shift+Scroll Lock на выделенном и возврат буфера обмена.
  4. Закрывает только то, что запустил сам (Блокнот и программу), удаляет временную папку.

Предупреждения:
  - Скрипт ПЕРЕЗАПИСЫВАЕТ буфер обмена (в конце возвращается только текст, если он был).
  - Во время работы не трогайте клавиатуру и мышь; нужна раскладка английская (США).
  - Если Блокнот уже запущен, скрипт останавливается: чужие окна он не закрывает.
  - Окно замера (--measure) при остановке программы не показывается: числа смотрите, закрыв
    программу через меню трея вручную.
  - Сети нет; файлы пишутся только во временную папку.
#>
param([string]$Exe = (Join-Path $PSScriptRoot '..\target\release\translit-tray.exe'))

$ErrorActionPreference = 'Stop'

Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class Native {
    [DllImport("user32.dll")] public static extern void keybd_event(byte vk, byte scan, uint flags, UIntPtr extra);
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr hwnd);
}
'@

function Send-Vk([int]$vk, [bool]$shift = $false, [bool]$ctrl = $false) {
    if ($shift) { [Native]::keybd_event(0x10, 0, 0, [UIntPtr]::Zero) }
    if ($ctrl) { [Native]::keybd_event(0x11, 0, 0, [UIntPtr]::Zero) }
    [Native]::keybd_event([byte]$vk, 0, 0, [UIntPtr]::Zero)
    [Native]::keybd_event([byte]$vk, 0, 2, [UIntPtr]::Zero)
    if ($ctrl) { [Native]::keybd_event(0x11, 0, 2, [UIntPtr]::Zero) }
    if ($shift) { [Native]::keybd_event(0x10, 0, 2, [UIntPtr]::Zero) }
    Start-Sleep -Milliseconds 25
}

# Раскладка США: символ -> (vk, shift).
function Send-Text([string]$text) {
    foreach ($c in $text.ToCharArray()) {
        $s = [string]$c
        if ($s -cmatch '[a-z]') { Send-Vk ([int][char]$s.ToUpper()) }
        elseif ($s -cmatch '[A-Z]') { Send-Vk ([int][char]$s) $true }
        elseif ($s -match '[0-9]') { Send-Vk ([int][char]$s) }
        elseif ($s -eq ' ') { Send-Vk 0x20 }
        elseif ($s -eq '#') { Send-Vk 0x33 $true }
        elseif ($s -eq '!') { Send-Vk 0x31 $true }
        elseif ($s -eq '+') { Send-Vk 0xBB $true }
        elseif ($s -eq "'") { Send-Vk 0xDE }
        else { throw "Символ '$s' не поддержан скриптом" }
    }
}

function Clear-Pad { Send-Vk 0x41 $false $true; Send-Vk 0x2E; Start-Sleep -Milliseconds 100 }
function Read-Pad {
    Set-Clipboard -Value 'smoke-empty'
    Send-Vk 0x41 $false $true; Send-Vk 0x43 $false $true
    Start-Sleep -Milliseconds 300
    $text = Get-Clipboard -Raw
    if ($null -eq $text) { return '' }
    return $text.TrimEnd("`r", "`n")
}

$cases = @(
    @('privet', 'привет'), @('shhuka', 'щука'), @('wuka', 'щука'), @('Zhenya', 'Женя'),
    @('ob#yom', 'объём'), @('s+hema', 'схема'), @('jolka', 'ёлка'), @('mjaso', 'мясо'),
    @("den'", 'день'), @('qbloko', 'яблоко'), @('je', 'э'), @('Moskva 2026!', 'Москва 2026!')
)

$Exe = (Resolve-Path $Exe).Path
if (Get-Process -Name Notepad -ErrorAction SilentlyContinue) { throw 'Блокнот уже запущен: закройте его и повторите.' }
if (Get-Process -Name translit-tray -ErrorAction SilentlyContinue) { throw 'translit-tray уже запущен: закройте его и повторите.' }

$tmp = Join-Path ([IO.Path]::GetTempPath()) ('translit-smoke-' + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $tmp | Out-Null
$pad = Join-Path $tmp 'pad.txt'
New-Item -ItemType File -Path $pad | Out-Null
$savedClip = try { Get-Clipboard -Raw } catch { $null }
$failed = 0
$app = $null
$notepad = $null

try {
    $app = Start-Process -FilePath $Exe -ArgumentList '--measure' -PassThru
    Start-Sleep -Seconds 1
    Start-Process -FilePath notepad.exe -ArgumentList ('"' + $pad + '"') | Out-Null
    for ($i = 0; $i -lt 100 -and -not $notepad; $i++) {
        Start-Sleep -Milliseconds 100
        $notepad = Get-Process -Name Notepad -ErrorAction SilentlyContinue | Where-Object { $_.MainWindowHandle -ne 0 } | Select-Object -First 1
    }
    if (-not $notepad) { throw 'Окно Блокнота не появилось' }
    Start-Sleep -Seconds 1
    [void][Native]::SetForegroundWindow($notepad.MainWindowHandle)
    Start-Sleep -Milliseconds 500

    Send-Vk 0x91 # Scroll Lock: включить режим
    Start-Sleep -Milliseconds 200
    foreach ($case in $cases) {
        Clear-Pad
        Send-Text $case[0]
        Start-Sleep -Milliseconds 200
        $got = Read-Pad
        if ($got -ceq $case[1]) { "OK   $($case[0])" } else { $failed++; "FAIL $($case[0]): ожидалось '$($case[1])', получено '$got'" }
    }

    Send-Vk 0x91 # выключить режим, дальше латиница остаётся латиницей
    Start-Sleep -Milliseconds 200
    Clear-Pad
    Send-Text 'privet'
    Set-Clipboard -Value 'smoke-marker'
    Send-Vk 0x41 $false $true
    Send-Vk 0x91 $true # Shift+Scroll Lock: конвертировать выделенное
    Start-Sleep -Milliseconds 1500
    if ((Get-Clipboard -Raw) -ceq 'smoke-marker') { 'OK   буфер обмена восстановлен' } else { $failed++; 'FAIL буфер обмена не восстановлен' }
    $got = Read-Pad
    if ($got -ceq 'привет') { 'OK   конвертация выделенного' } else { $failed++; "FAIL конвертация выделенного: получено '$got'" }
}
finally {
    # Только то, что запустили мы: Блокнот (проверено, что чужого не было) и свою программу.
    if ($notepad) { Stop-Process -Id $notepad.Id -Force -ErrorAction SilentlyContinue }
    if ($app) { Stop-Process -Id $app.Id -Force -ErrorAction SilentlyContinue }
    if ($null -ne $savedClip) { Set-Clipboard -Value $savedClip }
    Remove-Item -Recurse -Force $tmp -ErrorAction SilentlyContinue
}

if ($failed -eq 0) { 'Итог: всё OK' } else { "Итог: FAIL x$failed"; exit 1 }
