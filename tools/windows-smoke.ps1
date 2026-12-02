[CmdletBinding()]
param(
    [string]$Executable = (Join-Path $PSScriptRoot "..\target\release\JarBrowser.exe"),
    [string]$ReportPath = (Join-Path $PSScriptRoot "..\target\release\smoke-report.txt"),
    [ValidateRange(1, 90)]
    [int]$TimeoutSeconds = 90
)

$ErrorActionPreference = "Stop"
$process = $null
$exitCode = 1
try {
    if ($env:OS -ne "Windows_NT") { throw "This smoke test requires Windows and a live GUI desktop." }
    foreach ($name in @("WEBVIEW2_USER_DATA_FOLDER", "WEBVIEW2_BROWSER_EXECUTABLE_FOLDER", "WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS")) {
        if ([Environment]::GetEnvironmentVariable($name)) {
            throw "Remove $name for this test: WebView2 overrides can invalidate profile isolation or runtime discovery."
        }
    }
    $Executable = [System.IO.Path]::GetFullPath($Executable)
    $ReportPath = [System.IO.Path]::GetFullPath($ReportPath)
    if (-not (Test-Path -LiteralPath $Executable -PathType Leaf)) {
        throw "Release executable not found: $Executable. Build and integrate --self-test dispatch first."
    }
    $versions = @()
    foreach ($hive in @([Microsoft.Win32.RegistryHive]::LocalMachine, [Microsoft.Win32.RegistryHive]::CurrentUser)) {
        foreach ($view in @([Microsoft.Win32.RegistryView]::Registry32, [Microsoft.Win32.RegistryView]::Registry64)) {
            $base = [Microsoft.Win32.RegistryKey]::OpenBaseKey($hive, $view)
            try {
                $clients = $base.OpenSubKey("SOFTWARE\Microsoft\EdgeUpdate\Clients")
                if ($null -eq $clients) { continue }
                try {
                    foreach ($id in $clients.GetSubKeyNames()) {
                        $client = $clients.OpenSubKey($id)
                        if ($null -eq $client) { continue }
                        try {
                            $name = [string]$client.GetValue("name", "")
                            $version = [string]$client.GetValue("pv", "")
                            if ($name -like "*WebView2*" -and $version -match "^\d+\.\d+\.\d+\.\d+$" -and $version -ne "0.0.0.0") {
                                $versions += "$name $version ($hive/$view)"
                            }
                        } finally { $client.Dispose() }
                    }
                } finally { $clients.Dispose() }
            } finally { $base.Dispose() }
        }
    }
    if ($versions.Count -eq 0) {
        throw "No installed Microsoft Edge WebView2 Evergreen Runtime found in HKLM/HKCU (32/64-bit registry). Install the runtime before running this test."
    }
    Write-Output ("WebView2 runtime: " + (($versions | Select-Object -Unique) -join "; "))
    $parent = [System.IO.Path]::GetDirectoryName($ReportPath)
    [System.IO.Directory]::CreateDirectory($parent) | Out-Null
    if (Test-Path -LiteralPath $ReportPath) { Remove-Item -LiteralPath $ReportPath -Force }
    Write-Output "Launching real native windows; report: $ReportPath"
    $process = Start-Process -FilePath $Executable -ArgumentList @("--self-test", ("`"{0}`"" -f $ReportPath)) -PassThru
    if (-not $process.WaitForExit($TimeoutSeconds * 1000)) {
        & taskkill.exe /PID $process.Id /T /F 2>&1 | Out-Host
        throw "Self-test exceeded $TimeoutSeconds seconds; its process tree was terminated."
    }
    $process.WaitForExit()
    if (-not (Test-Path -LiteralPath $ReportPath -PathType Leaf)) {
        throw "Self-test produced no report (dispatch missing or native startup failed). Exit code: $($process.ExitCode)"
    }
    $report = Get-Content -LiteralPath $ReportPath -Raw
    Write-Output $report
    if ($process.ExitCode -ne 0) { throw "Self-test failed with exit code $($process.ExitCode)." }
    if ($report -notmatch "(?m)^PASS: All real-runtime checks passed\r?$" -or $report -match "(?m)^FAIL:") {
        throw "Report does not confirm the complete real-runtime test; refusing a false success."
    }
    $exitCode = 0
} catch {
    [Console]::Error.WriteLine($_.Exception.Message)
    if ($process -and -not $process.HasExited) {
        & taskkill.exe /PID $process.Id /T /F 2>&1 | Out-Host
    }
    if ($ReportPath -and (Test-Path -LiteralPath $ReportPath -PathType Leaf)) {
        Write-Output (Get-Content -LiteralPath $ReportPath -Raw)
    }
} finally {
    if ($process) { $process.Dispose() }
}
exit $exitCode
