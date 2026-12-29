# Searches sources in a DOS code page for a text with accented letters. The
# search of VS Code cannot do it: ripgrep does not know code page 852.
param(
    [Parameter(Mandatory = $true)][string]$Folder,
    [Parameter(Mandatory = $true)][string]$Text,
    [int]$CodePage = 852
)
$ErrorActionPreference = "Stop"
[Console]::OutputEncoding = New-Object System.Text.UTF8Encoding $false
if ($PSVersionTable.PSVersion.Major -ge 6) {
    [System.Text.Encoding]::RegisterProvider([System.Text.CodePagesEncodingProvider]::Instance)
}
$encoding = [System.Text.Encoding]::GetEncoding($CodePage)
$found = 0
Get-ChildItem -LiteralPath $Folder -Recurse -File |
    Where-Object { @(".prg", ".ch", ".chl") -contains $_.Extension.ToLowerInvariant() } |
    ForEach-Object {
        $number = 0
        foreach ($line in [System.IO.File]::ReadAllLines($_.FullName, $encoding)) {
            $number++
            $at = $line.IndexOf($Text, [System.StringComparison]::OrdinalIgnoreCase)
            if ($at -ge 0) {
                $found++
                "{0}:{1}:{2}: {3}" -f $_.FullName, $number, ($at + 1), $line.Trim()
            }
        }
    }
"$found lines found"
