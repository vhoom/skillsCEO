
<#
.SYNOPSIS
Regenerates the project skill index embedded in AGENTS.md.

.PARAMETER ProjectRoot
Directory containing the skills folder and AGENTS.md.

.PARAMETER SkillsDirectory
Project-relative folder that contains skill definitions.

.PARAMETER AgentsFile
Project-relative Markdown file receiving the generated index.
#>
[CmdletBinding()]
param(
    [string]$ProjectRoot = "",
    [string]$SkillsDirectory = "skills",
    [string]$AgentsFile = "AGENTS.md"
)

$ErrorActionPreference = "Stop"
if (-not $ProjectRoot) { $ProjectRoot = Split-Path -Parent $PSScriptRoot }
$skillsPath = Join-Path $ProjectRoot $SkillsDirectory
$agentsPath = Join-Path $ProjectRoot $AgentsFile

# 自动生成区域标记
$startMarker = "<!-- AUTO-GENERATED-SKILLS-INDEX:START -->"
$endMarker = "<!-- AUTO-GENERATED-SKILLS-INDEX:END -->"

if (-not (Test-Path $skillsPath -PathType Container)) {
    throw "技能目录不存在：$skillsPath"
}

if (-not (Test-Path $agentsPath -PathType Leaf)) {
    throw "AGENTS.md 不存在：$agentsPath"
}

<#
.SYNOPSIS
Reads one scalar value from a skill's YAML front matter.

.PARAMETER Content
Complete Markdown file content.

.PARAMETER Field
Front matter key to read.
#>
function Get-FrontmatterValue {
    param(
        [string]$Content,
        [string]$Field
    )

    $pattern = "(?m)^$([regex]::Escape($Field)):\s*(.*)$"
    $match = [regex]::Match($Content, $pattern)

    if (-not $match.Success) {
        return ""
    }

    $value = $match.Groups[1].Value.Trim()

    if ($value.Length -ge 2) {
        if (
            ($value.StartsWith('"') -and $value.EndsWith('"')) -or
            ($value.StartsWith("'") -and $value.EndsWith("'"))
        ) {
            $value = $value.Substring(1, $value.Length - 2)
        }
    }

    return $value.Trim()
}

$results = [System.Collections.Generic.List[object]]::new()

# 扫描 skills 下的一级目录
$directories = Get-ChildItem -Path $skillsPath -Directory |
Sort-Object Name

foreach ($directory in $directories) {

    $skillFile = Join-Path $directory.FullName "SKILL.md"

    if (-not (Test-Path $skillFile -PathType Leaf)) {
        Write-Warning "跳过：$($directory.Name)，未找到 SKILL.md"
        continue
    }

    $content = Get-Content -Path $skillFile -Raw -Encoding UTF8

    if ($content -notmatch '(?s)^---\s*\r?\n(.*?)\r?\n---(?:\r?\n|$)') {
        Write-Warning "跳过：$($directory.Name)，Frontmatter 无效"
        continue
    }

    $frontmatter = $Matches[1]

    $name = Get-FrontmatterValue $frontmatter "name"
    $description = Get-FrontmatterValue $frontmatter "description"

    if ([string]::IsNullOrWhiteSpace($name) -or
        [string]::IsNullOrWhiteSpace($description)) {
        Write-Warning "跳过：$($directory.Name)，缺少 name 或 description"
        continue
    }

    $results.Add([PSCustomObject]@{
            Name        = $name
            Description = $description
            Path        = "$SkillsDirectory/$($directory.Name)/SKILL.md"
        })
}

# 生成索引区块
$lines = [System.Collections.Generic.List[string]]::new()

$lines.Add($startMarker)
$lines.Add("## Available Skills")
$lines.Add("")
$lines.Add("> 以下内容由脚本自动生成，请勿手动修改此区域。")
$lines.Add("你将根据用户的需求，选择合适的技能来完成任务，并且在docs/used/下记录关键信息与记忆。")
$lines.Add("技能总数：$($results.Count)")
$lines.Add("")

foreach ($skill in $results) {
    $lines.Add("### $($skill.Name)")
    $lines.Add("")
    $lines.Add("- Description: $($skill.Description)")
    $lines.Add("- Path: ``$($skill.Path)``")
    $lines.Add("")
}

$lines.Add($endMarker)

$generatedContent = $lines -join "`n"

# 读取原有 AGENTS.md
$originalContent = [System.IO.File]::ReadAllText($agentsPath)

# 删除旧的自动生成区域
$markerPattern = "(?s)\r?\n?<!-- AUTO-GENERATED-SKILLS-INDEX:START -->.*?<!-- AUTO-GENERATED-SKILLS-INDEX:END -->"

$originalContent = [regex]::Replace(
    $originalContent,
    $markerPattern,
    ""
).TrimEnd()

# 追加新索引
$newContent = $originalContent + "`n`n" + $generatedContent + "`n"

$utf8NoBom = [System.Text.UTF8Encoding]::new($false)

[System.IO.File]::WriteAllText(
    $agentsPath,
    $newContent,
    $utf8NoBom
)

Write-Host "AGENTS.md 更新完成！" -ForegroundColor Green
Write-Host "技能数量：$($results.Count)"
Write-Host "文件位置：$agentsPath"
