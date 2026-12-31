param([string]$Output="target\release\BugClipCheck-GUI.exe",[switch]$Smoke)
$ErrorActionPreference="Stop"
$compiler=Join-Path $env:WINDIR "Microsoft.NET\Framework64\v4.0.30319\csc.exe"
if (!(Test-Path -LiteralPath $compiler)) { throw "Windows .NET Framework compiler not found" }
$dest=[IO.Path]::GetFullPath($Output);New-Item -ItemType Directory -Path (Split-Path $dest) -Force|Out-Null
$extra=@()
if($Smoke){$extra += "/define:GUI_SMOKE"}
& $compiler @extra /nologo /target:winexe /platform:x64 /optimize+ /warnaserror+ /win32manifest:gui\app.manifest "/out:$dest" /r:System.Windows.Forms.dll /r:System.Drawing.dll /r:System.Web.Extensions.dll gui\Program.cs
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
