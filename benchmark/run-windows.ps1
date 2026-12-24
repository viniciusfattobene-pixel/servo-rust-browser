param(
    [Parameter(Mandatory = $true)][string]$Url,
    [int]$Runs = 3,
    [string]$WorkDir = (Join-Path $PSScriptRoot '..\target\benchmark-work'),
    [string]$OutputPath = (Join-Path $PSScriptRoot '..\target\benchmark-results.csv'),
    [string]$ServoExe = ''
)

$ErrorActionPreference = 'Stop'
if ($Runs -lt 1 -or $Runs -gt 20) { throw 'Runs deve estar entre 1 e 20' }
if (-not $Url.StartsWith('http://127.0.0.1:') -and -not $Url.StartsWith('http://localhost:')) {
    throw 'Use uma URL local para comparar a mesma página sem depender da rede.'
}
New-Item -ItemType Directory -Force -Path $WorkDir | Out-Null

$browsers = @(
    @{ Name = 'Chrome'; Path = 'C:\Program Files\Google\Chrome\Application\chrome.exe' },
    @{ Name = 'Edge'; Path = 'C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe' },
    @{ Name = 'Opera'; Path = (Join-Path $env:LOCALAPPDATA 'Programs\Opera\opera.exe') }
)
if ($ServoExe -and (Test-Path -LiteralPath $ServoExe)) {
    $browsers += @{ Name = 'Servo Rust Browser'; Path = $ServoExe }
}

$results = @()
foreach ($browser in $browsers) {
    if (-not (Test-Path -LiteralPath $browser.Path)) { continue }
    $version = (Get-Item -LiteralPath $browser.Path).VersionInfo.ProductVersion
    for ($run = 1; $run -le $Runs; $run++) {
        $prefix = Join-Path $WorkDir ($browser.Name.Replace(' ', '-') + '-' + $run)
        $stdout = $prefix + '.out.txt'
        $stderr = $prefix + '.err.txt'
        $profile = $prefix + '-profile'
        if ($browser.Name -eq 'Servo Rust Browser') {
            $oldDataDir = $env:SERVO_BROWSER_DATA_DIR
            $env:SERVO_BROWSER_DATA_DIR = $profile
            try {
                $process = Start-Process -FilePath $browser.Path -ArgumentList @($Url) -WindowStyle Hidden -PassThru -RedirectStandardOutput $stdout -RedirectStandardError $stderr
            } finally {
                $env:SERVO_BROWSER_DATA_DIR = $oldDataDir
            }
        } else {
            $arguments = @(
                '--headless=new', '--dump-dom', '--disable-gpu', '--disable-background-networking',
                '--disable-component-update', '--disable-sync', '--disable-extensions',
                '--disable-crash-reporter', '--disable-breakpad', '--no-crash-upload',
                '--no-first-run', '--no-default-browser-check',
                ('--user-data-dir=' + $profile), $Url
            )
            $process = Start-Process -FilePath $browser.Path -ArgumentList $arguments -WindowStyle Hidden -PassThru -RedirectStandardOutput $stdout -RedirectStandardError $stderr
        }

        $limit = [DateTime]::UtcNow.AddSeconds(30)
        do {
            Start-Sleep -Milliseconds 250
            $output = if (Test-Path -LiteralPath $stdout) { Get-Content -LiteralPath $stdout -Raw -ErrorAction SilentlyContinue } else { '' }
            if ($null -eq $output) { $output = '' }
            $match = [regex]::Match($output, 'BENCH_RESULT:([0-9]+(?:\.[0-9]+)?)')
            $errorMatch = [regex]::Match($output, 'BENCH_ERROR:([^<\r\n]+)')
            $process.Refresh()
        } while (-not $match.Success -and -not $errorMatch.Success -and [DateTime]::UtcNow -lt $limit)

        if (-not $process.HasExited) {
            Stop-Process -Id $process.Id -Force -ErrorAction SilentlyContinue
        }
        Get-CimInstance Win32_Process |
            Where-Object { $_.Name -in @('chrome.exe', 'msedge.exe', 'opera.exe', 'servo-rust-browser.exe') -and $_.CommandLine -and $_.CommandLine.Contains($profile) } |
            ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }
        $milliseconds = if ($match.Success) { [double]::Parse($match.Groups[1].Value, [cultureinfo]::InvariantCulture) } else { $null }
        $status = if ($match.Success) { 'ok' } elseif ($errorMatch.Success) { 'error' } else { 'timeout-or-unsupported' }
        $results += [pscustomobject]@{
            Browser = $browser.Name
            Version = $version
            Run = $run
            Milliseconds = $milliseconds
            Status = $status
        }
        Write-Host "$($browser.Name) run $run : $status $milliseconds ms"
    }
}

New-Item -ItemType Directory -Force -Path (Split-Path -Parent $OutputPath) | Out-Null
$results | Export-Csv -LiteralPath $OutputPath -Encoding UTF8
Write-Host "Resultados: $OutputPath"
foreach ($group in ($results | Where-Object Status -eq 'ok' | Group-Object Browser)) {
    $times = @($group.Group | ForEach-Object Milliseconds | Sort-Object)
    $median = $times[[math]::Floor($times.Count / 2)]
    Write-Host "Mediana $($group.Name): $median ms ($($times.Count) rodadas)"
}
