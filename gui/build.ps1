param([string]$Output="target\release\BugClipCheck-GUI.exe",[switch]$Smoke)
$ErrorActionPreference="Stop"
$compiler=Join-Path $env:WINDIR "Microsoft.NET\Framework64\v4.0.30319\csc.exe"
if (!(Test-Path -LiteralPath $compiler)) { throw "Windows .NET Framework compiler not found" }
$dest=[IO.Path]::GetFullPath($Output);New-Item -ItemType Directory -Path (Split-Path $dest) -Force|Out-Null
$manifest=Get-Content -LiteralPath (Join-Path $PSScriptRoot '..\Cargo.toml') -Raw
$m=[regex]::Match($manifest,'(?m)^version\s*=\s*"([0-9]+\.[0-9]+\.[0-9]+)"\s*$')
if(-not $m.Success){throw 'Stable numeric package version missing'}
$version=$m.Groups[1].Value
$info=Join-Path (Split-Path $dest) 'BugClipCheckVersion.generated.cs'
$metadata='[assembly:System.Reflection.AssemblyVersion("'+$version+'.0")]'+[char]10+'[assembly:System.Reflection.AssemblyFileVersion("'+$version+'.0")]'+[char]10+'[assembly:System.Reflection.AssemblyInformationalVersion("'+$version+'")]'
[IO.File]::WriteAllText($info,$metadata,[Text.UTF8Encoding]::new($false))
$extra=@()
if($Smoke){$extra += "/define:GUI_SMOKE"}
& $compiler @extra /nologo /target:winexe /platform:x64 /optimize+ /warnaserror+ /utf8output /codepage:65001 /win32manifest:gui\app.manifest "/out:$dest" /r:System.Windows.Forms.dll /r:System.Drawing.dll /r:System.Web.Extensions.dll gui\Program.cs $info
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

if ((Get-Item -LiteralPath $dest).VersionInfo.ProductVersion -ne $version) { throw "GUI package version mismatch" }
