# How the checks tell what they're doing. Each one says its name before it starts, and then
# how it went and how long it took. The names are read from the script that uses this, so
# there's nothing to number: `. "$PSScriptRoot\checks.ps1"`, then Start-Checks right before
# the first of them, Check for each, and Stop-Checks at the end, which returns how many failed.
# What $checks.gone returns is why it can't go on, if anything: it's asked after each check.
$tty = -not $env:CI -and -not [Console]::IsOutputRedirected
try { [Console]::OutputEncoding = [Text.Encoding]::UTF8 } catch { }
if (Get-Variable PSStyle -ErrorAction SilentlyContinue) { $PSStyle.OutputRendering = "Ansi" }
$marks = @{ next = [char]0x25B8; ok = [char]0x2713; failed = [char]0x2717; full = [string][char]0x2588; left = [string][char]0x2591 }
$checks = @{ title = ""; file = ""; plan = @(); at = -1; said = $false; done = @(); tried = @(); gone = $null; since = [DateTime]::Now; began = [DateTime]::Now }

function Paint($text, $how) {
  $code = @{ green = 32; red = "1;31"; dim = 90; bold = 1; yellow = 33 }[$how]
  if ($env:NO_COLOR) { "$text" } else { "$([char]27)[${code}m$text$([char]27)[0m" }
}
function Lasted($span) {
  $s = $span.TotalSeconds
  if ($s -lt 60) { return $s.ToString("0.0", [cultureinfo]::InvariantCulture) + " s" }
  "{0} min {1:00} s" -f [Math]::Floor($s / 60), [Math]::Floor($s % 60)
}
function Bar($part, $cells = 12) {
  $full = [int][Math]::Floor([Math]::Min(1.0, $part) * $cells)
  ($marks.full * $full) + ($marks.left * ($cells - $full))
}

# Every check in a script: its name and where it's written. `$as` has the words for those that
# only pass on a part of them, and `$part` leaves out what's in `if (Trying "another")`.
function Find-Checks($file, $as, $part) {
  $tree = [Management.Automation.Language.Parser]::ParseFile($file, [ref]$null, [ref]$null)
  $calls = $tree.FindAll({ param($n) $n -is [Management.Automation.Language.CommandAst] }, $true)
  foreach ($c in $calls) {
    if (-not $as.ContainsKey("$($c.GetCommandName())")) { continue }
    $here = $true
    for ($up = $c.Parent; $up; $up = $up.Parent) {
      if ($up -is [Management.Automation.Language.FunctionDefinitionAst]) { $here = $false }
      if ($part -and $up -is [Management.Automation.Language.IfStatementAst] -and "$($up.Clauses[0].Item1)" -match '^Trying "(\w+)"$' -and $Matches[1] -ne $part) { $here = $false }
    }
    if (-not $here) { continue }
    $name = $c.CommandElements[1]; $name = if ($name.Value) { $name.Value } else { "$name" }
    $name = $name -replace '\$\(.*\)|\$\w+', "$([char]0x2026)"
    # one for each round, if it's plain to see how many there are: foreach ($f in "a", "b")
    $rounds = 1
    for ($up = $c.Parent; $up; $up = $up.Parent) {
      if ($up -isnot [Management.Automation.Language.ForEachStatementAst]) { continue }
      $all = $up.Condition.PipelineElements[0].Expression
      if ($all -is [Management.Automation.Language.ArrayLiteralAst]) { $rounds *= $all.Elements.Count }
    }
    foreach ($i in 1..$rounds) { @{ name = $as[$c.GetCommandName()] -f $name; from = $c.Extent.StartOffset; to = $c.Extent.EndOffset } }
  }
}

function Start-Checks($title, $as = @{ Check = "{0}" }, $part = "") {
  $checks.title = $title; $checks.file = (Get-PSCallStack)[1].ScriptName
  $checks.plan = @(Find-Checks $checks.file $as $part)
  $checks.since = $checks.began = [DateTime]::Now
  Write-Host "$(Paint $title bold), $($checks.plan.Count) checks"
  Show-Next 0
}

# says which one is on its way
function Show-Next($i, $name) {
  $many = $checks.plan.Count
  $checks.at = $i; $checks.said = $i -lt $many -or $name
  if (-not $checks.said) { return }
  if (-not $name) { $name = $checks.plan[$i].name }
  if ($tty) { Write-Progress -Activity $checks.title -Status "$($i + 1) of $many`: $name" -PercentComplete ([Math]::Min(100, 100 * $i / [Math]::Max(1, $many))) }
  else { Write-Host "$(Paint $marks.next dim) $(Paint "$(Bar ($i / [Math]::Max(1, $many))) $("$($i + 1)".PadLeft("$many".Length))/$many" dim)  $name" }
}

# which of them the script is at
function Find-Here {
  foreach ($f in Get-PSCallStack) {
    if ($f.ScriptName -ne $checks.file) { continue }
    $here = @(for ($i = 0; $i -lt $checks.plan.Count; $i++) {
      $p = $checks.plan[$i]
      if ($f.Position.StartOffset -lt $p.to -and $f.Position.EndOffset -gt $p.from) { $i }
    })
    # in a loop the first round that's still to come, or the last if there are more than it said
    $left = @($here | Where-Object { $_ -notin $checks.tried })
    if ($left.Count) { return $left[0] }
    if ($here.Count) { return $here[-1] }
  }
  $checks.at
}

function Check($what, $ok, $saw) {
  $i = Find-Here; $took = [DateTime]::Now - $checks.since; $saw = "$saw".Trim()
  # some are only there now and then, so it can be another one than it looked like
  if (-not $tty -and ($i -ne $checks.at -or -not $checks.said)) { Show-Next $i $what }
  $checks.done += @{ name = $what; ok = [bool]$ok; took = $took; saw = $saw }; $checks.tried += $i
  $time = (Lasted $took).PadLeft(7)
  # what it's about in full, if that wasn't known before
  $vague = $i -lt $checks.plan.Count -and $checks.plan[$i].name -match [char]0x2026
  $name = if ($tty -or -not $ok -or $vague) { "  $what" } else { "" }
  if ($ok) { Write-Host "  $(Paint "$($marks.ok) ok    " green) $time$name  $(Paint $saw dim)" }
  else { Write-Host "  $(Paint "$($marks.failed) FAILED" red) $time$(Paint $name red)  saw: $saw" }
  $checks.since = [DateTime]::Now
  # nothing after that says anything if the program isn't there any more
  $gone = if ($checks.gone) { & $checks.gone }
  if ($gone) { $checks.done += @{ name = $gone; ok = $false; took = [TimeSpan]::Zero; saw = "after: $what" }; throw $gone }
  Show-Next ($i + 1)
}

# a word on what takes its time, between two checks
function Note($text) { Write-Host "    $(Paint $text dim)" }
# something long that has to happen first
function Step($what, $do) {
  Write-Host "$(Paint $marks.next dim) $what"; $from = [DateTime]::Now
  & $do
  Write-Host "  $(Paint "$($marks.ok) done  " green) $((Lasted ([DateTime]::Now - $from)).PadLeft(7))"
  $checks.since = [DateTime]::Now
}

function Stop-Checks {
  if ($tty) { Write-Progress -Activity $checks.title -Completed }
  $bad = @($checks.done | Where-Object { -not $_.ok }); $fine = $checks.done.Count - $bad.Count
  $never = @(0..$checks.plan.Count | Where-Object { $_ -lt $checks.plan.Count -and $_ -notin $checks.tried } | ForEach-Object { $checks.plan[$_].name })
  # an error ended it all: nothing after that one was tried
  $broke = $checks.said -and $checks.at -lt $checks.plan.Count -and $checks.plan[$checks.at].name -in $never
  $sum = "$fine ok, $($bad.Count) failed$(if ($never) { ", $($never.Count) not tried" }) in $(Lasted ([DateTime]::Now - $checks.began))"
  $slow = @($checks.done | Sort-Object { $_.took } -Descending | Select-Object -First 5)
  Write-Host ""
  Write-Host "$(Paint $checks.title bold): $(Paint $sum $(if ($bad -or $broke) { 'red' } else { 'green' }))"
  foreach ($b in $bad) {
    # GitHub shows these on the pull request as well
    if ($env:GITHUB_ACTIONS) { Write-Host "::error title=$($checks.title)::$("$($b.name) (saw: $($b.saw))" -replace '%', '%25' -replace '\s+', ' ')" }
    else { Write-Host "  $(Paint "$($marks.failed) $($b.name)" red)  saw: $($b.saw)" }
  }
  if ($broke) { Write-Host "  $(Paint "$($marks.failed) stopped on the way to: $($checks.plan[$checks.at].name)" red)" }
  elseif ($never) { Write-Host "  $(Paint "not tried: $($never -join ', ')" yellow)" }
  Write-Host "  $(Paint "longest: $(($slow | ForEach-Object { "$($_.name) $(Lasted $_.took)" }) -join ', ')" dim)"
  if ($env:GITHUB_STEP_SUMMARY) {
    $text = @("### $($checks.title)", "$(if ($bad -or $broke) { ':x:' } else { ':white_check_mark:' }) $sum", "")
    if ($broke) { $text += "Stopped on the way to **$($checks.plan[$checks.at].name)**", "" }
    if ($bad) { $text += "| Failed | Saw |", "| --- | --- |"; $text += $bad | ForEach-Object { "| $($_.name) | $($_.saw -replace '\|', '\|' -replace '\s+', ' ') |" }; $text += "" }
    $text += "| Longest | |", "| --- | --- |"; $text += $slow | ForEach-Object { "| $($_.name) | $(Lasted $_.took) |" }; $text += ""
    Add-Content $env:GITHUB_STEP_SUMMARY ($text -join "`n") -Encoding utf8
  }
  $bad.Count
}
