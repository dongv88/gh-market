$repos = @(
  "astral-sh/ruff", "reviewdog/reviewdog",
  "nektos/act", "coollabsio/coolify", "woodpecker-ci/woodpecker",
  "aquasecurity/trivy", "gitleaks/gitleaks",
  "makeplane/plane", "plankanban/planka", "kanboard/kanboard",
  "actions/labeler", "nextcloud/server",
  "getsentry/sentry", "ossf/scorecard",
  "ollama/ollama", "langgenius/dify"
)
$out = @()
foreach ($r in $repos) {
  $url = "https://gh-proxy.com/https://api.github.com/repos/$r"
  try {
    $j = Invoke-RestMethod -Uri $url -TimeoutSec 30 -Headers @{ "User-Agent" = "gh-market" }
    $out += [ordered]@{
      full_name = $j.full_name
      name = $j.name
      owner = $j.owner.login
      description = $j.description
      stars = $j.stargazers_count
      forks = $j.forks_count
      language = $j.language
      topics = @($j.topics)
      license = $(if ($j.license) { $j.license.spdx_id } else { $null })
      pushed_at = $j.pushed_at
      html_url = $j.html_url
      avatar_url = $j.owner.avatar_url
      open_issues = $j.open_issues_count
      homepage = $j.homepage
    }
    Write-Output ("OK  {0}  stars={1}" -f $j.full_name, $j.stargazers_count)
  } catch {
    Write-Output ("ERR {0} -> {1}" -f $r, $_.Exception.Message)
  }
  Start-Sleep -Milliseconds 400
}
$json = $out | ConvertTo-Json -Depth 6
[System.IO.File]::WriteAllText("C:\Users\Administrator\gh-market\tools\seed-raw.json", $json, (New-Object System.Text.UTF8Encoding($false)))
Write-Output ("saved {0} repos" -f $out.Count)
