# Capture en lecture seule des réponses LCU utilisées par les profils joueurs.
# Usage (client LoL ouvert) :
#   powershell -ExecutionPolicy Bypass -File scripts\capture-lcu.ps1 -RiotId "Nom#TAG"
# Parties ARAM passées, pour régler la note ARAM (aram-games.json, sans pseudo ni puuid) :
#   powershell -ExecutionPolicy Bypass -File scripts\capture-lcu.ps1 -Aram
# Les autres fichiers JSON contiennent des puuid et des pseudos : ne pas les committer.
param(
  [string]$Lockfile = "C:\Riot Games\League of Legends\lockfile",
  [string]$RiotId = "",
  [switch]$Aram,
  [string]$Out = (Join-Path $PSScriptRoot "..\lcu-captures")
)
$ErrorActionPreference = "Stop"

$parts = (Get-Content -Raw $Lockfile).Trim().Split(":")
$base = "https://127.0.0.1:$($parts[2])"
$auth = "riot:$($parts[3])"
New-Item -ItemType Directory -Force -Path $Out | Out-Null

function Get-Lcu([string]$Path, [string]$Name) {
  $file = Join-Path $Out "$Name.json"
  Write-Host (& curl.exe -sk -u $auth "$base$Path" -o $file -w "%{http_code}  $Name")
  try { return Get-Content -Raw $file | ConvertFrom-Json } catch { return $null }
}

if ($Aram) {
  $aramQueues = 450, 2400
  $history = Get-Lcu "/lol-match-history/v1/products/lol/current-summoner/matches?begIndex=0&endIndex=199" "aram-history"
  $ids = @($history.games.games | Where-Object { $aramQueues -contains $_.queueId } | ForEach-Object { $_.gameId })
  $games = @(foreach ($id in $ids) {
    $game = & curl.exe -sk -u $auth "$base/lol-match-history/v1/games/$id" | ConvertFrom-Json
    if (@($game.participants).Count -eq 10) {
      $game | Select-Object gameId, queueId, gameDuration, gameVersion, participants
    }
    Start-Sleep -Milliseconds 200
  })
  Remove-Item (Join-Path $Out "aram-history.json")
  ConvertTo-Json -InputObject $games -Depth 8 -Compress | Set-Content -Encoding UTF8 (Join-Path $Out "aram-games.json")
  Write-Host "$($games.Count) parties ARAM lues sur $($ids.Count) dans $Out\aram-games.json"
  exit
}

$me = Get-Lcu "/lol-summoner/v1/current-summoner" "current-summoner"
Get-Lcu "/lol-ranked/v1/ranked-stats/$($me.puuid)" "ranked-stats" | Out-Null
Get-Lcu "/lol-match-history/v1/products/lol/$($me.puuid)/matches?begIndex=0&endIndex=19" "match-history" | Out-Null

if ($RiotId) {
  $name, $tag = $RiotId.Split("#", 2)
  Get-Lcu "/lol-summoner/v1/summoners?name=$([uri]::EscapeDataString($RiotId))" "lookup-summoners" | Out-Null
  Get-Lcu "/player-account/aliases/v1/lookup?gameName=$([uri]::EscapeDataString($name))&tagLine=$([uri]::EscapeDataString($tag))" "lookup-aliases" | Out-Null
}

Get-Lcu "/lol-gameflow/v1/session" "gameflow-session" | Out-Null
Write-Host "Captures dans $Out"
