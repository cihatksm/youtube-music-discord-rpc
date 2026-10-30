const fs = require('node:fs');
const path = require('node:path');
const { execFileSync } = require('node:child_process');

const root = path.join(__dirname, '..');
const src = path.join(__dirname, 'smtc-helper.cs');
const outDir = path.join(root, 'tools');
const outExe = path.join(outDir, 'smtc-helper.exe');

if (!fs.existsSync(src)) {
    console.error('smtc-helper.cs not found at', src);
    process.exit(1);
}
if (!fs.existsSync(outDir)) fs.mkdirSync(outDir, { recursive: true });

// Locate csc.exe
const cscCandidates = [
    'C:\\Windows\\Microsoft.NET\\Framework64\\v4.0.30319\\csc.exe',
    'C:\\Windows\\Microsoft.NET\\Framework\\v4.0.30319\\csc.exe',
];
const csc = cscCandidates.find(p => fs.existsSync(p));
if (!csc) {
    console.error('csc.exe not found. Install .NET Framework developer tools.');
    process.exit(1);
}

const refs = [
    '/r:C:\\Windows\\System32\\WinMetadata\\Windows.Media.winmd',
    '/r:C:\\Windows\\System32\\WinMetadata\\Windows.Foundation.winmd',
    '/r:C:\\Windows\\Microsoft.NET\\Framework64\\v4.0.30319\\System.Runtime.dll',
];

const args = [`/out:${outExe}`, ...refs, src];
try {
    execFileSync(csc, args, { stdio: 'inherit' });
    console.log('Built', outExe);
} catch (e) {
    console.error('Build failed:', e.message);
    process.exit(1);
}