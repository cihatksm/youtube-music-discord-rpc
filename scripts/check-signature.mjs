#!/usr/bin/env node
import { execSync } from 'child_process';
import fs from 'fs';
import path from 'path';

function findExeFiles(dir) {
    const results = [];
    if (!fs.existsSync(dir)) return results;
    const entries = fs.readdirSync(dir, { withFileTypes: true });
    for (const e of entries) {
        const p = path.join(dir, e.name);
        if (e.isDirectory()) results.push(...findExeFiles(p));
        else if (e.isFile() && e.name.toLowerCase().endsWith('.exe')) results.push(p);
    }
    return results;
}

const outDir = path.join(process.cwd(), 'out');
if (!fs.existsSync(outDir)) {
    console.error('Error: out/ directory not found. Run `npm run build` first.');
    process.exit(2);
}

const exeFiles = findExeFiles(outDir);
if (!exeFiles.length) {
    console.error('Error: No .exe files found under out/. Ensure the build produced artifacts.');
    process.exit(2);
}

function hasCommand(cmd) {
    try {
        if (process.platform === 'win32') {
            execSync(`where ${cmd}`, { stdio: 'ignore' });
        } else {
            execSync(`command -v ${cmd}`, { stdio: 'ignore' });
        }
        return true;
    } catch (e) {
        return false;
    }
}

const osslsigncodeAvailable = hasCommand('osslsigncode');

// Try to locate signtool: honor SIGNTOOL_PATH env var, then PATH, then common Windows Kits locations.
let signtoolAvailable = false;
let signtoolPath = process.env.SIGNTOOL_PATH || null;
if (signtoolPath) {
    if (fs.existsSync(signtoolPath)) {
        signtoolAvailable = true;
    } else {
        console.warn(`SIGNTOOL_PATH is set but not found: ${signtoolPath}`);
        signtoolPath = null;
    }
}

if (!signtoolAvailable) {
    if (hasCommand('signtool')) {
        signtoolAvailable = true; // will call `signtool` from PATH
        signtoolPath = null;
    } else if (process.platform === 'win32') {
        // Search common Windows Kits locations for signtool.exe
        const programFilesCandidates = [process.env['ProgramFiles(x86)'], process.env['ProgramFiles']].filter(Boolean);
        for (const pf of programFilesCandidates) {
            const kitsRoot = path.join(pf, 'Windows Kits');
            if (!fs.existsSync(kitsRoot)) continue;
            try {
                const kits = fs.readdirSync(kitsRoot);
                for (const kit of kits) {
                    const binRoot = path.join(kitsRoot, kit, 'bin');
                    if (!fs.existsSync(binRoot)) continue;
                    const versions = fs.readdirSync(binRoot);
                    for (const v of versions) {
                        const candidate = path.join(binRoot, v, 'x64', 'signtool.exe');
                        if (fs.existsSync(candidate)) {
                            signtoolPath = candidate;
                            signtoolAvailable = true;
                            break;
                        }
                        const candidate2 = path.join(binRoot, 'x64', 'signtool.exe');
                        if (fs.existsSync(candidate2)) {
                            signtoolPath = candidate2;
                            signtoolAvailable = true;
                            break;
                        }
                    }
                    if (signtoolAvailable) break;
                }
            } catch (e) {
                // ignore and continue searching
            }
            if (signtoolAvailable) break;
        }
    }
}

// If we don't have signtool or osslsigncode, check for a PowerShell fallback on Windows.
if (!signtoolAvailable && !osslsigncodeAvailable) {
    if (process.platform === 'win32') {
        const pwsh = hasCommand('pwsh');
        const powershell = hasCommand('powershell');
        if (!pwsh && !powershell) {
            console.warn('No signing verification tool (signtool or osslsigncode) found in PATH, and PowerShell not available.');
            console.warn('On Windows install the Windows SDK (provides signtool).');
            console.warn('On Linux/macOS install osslsigncode.');
            process.exit(3);
        } else {
            console.log('No signtool/osslsigncode found in PATH; will use PowerShell Get-AuthenticodeSignature as a fallback.');
        }
    } else {
        console.warn('No signing verification tool (signtool or osslsigncode) found in PATH.');
        console.warn('On Windows install the Windows SDK (provides signtool).');
        console.warn('On Linux/macOS install osslsigncode.');
        process.exit(3);
    }
}

let allSigned = true;
for (const file of exeFiles) {
    let signed = false;
    try {
        if (signtoolAvailable) {
            try {
                const cmd = signtoolPath ? `"${signtoolPath}" verify /pa /v "${file}"` : `signtool verify /pa /v "${file}"`;
                const out = execSync(cmd, { encoding: 'utf8', stdio: ['pipe', 'pipe', 'pipe'] });
                console.log(`Signed: ${file} (signtool${signtoolPath ? ' via ' + signtoolPath : ''})`);
                if (out && out.trim()) console.log(out.trim());
                signed = true;
            } catch (e) {
                console.warn(`signtool verification failed for ${file} (exitCode=${e.status ?? 'unknown'})`);
                if (e.stdout) console.warn(String(e.stdout));
                if (e.stderr) console.warn(String(e.stderr));
                if (!e.stdout && !e.stderr) console.warn(String(e));
            }
        } else if (osslsigncodeAvailable) {
            try {
                const out = execSync(`osslsigncode verify -in "${file}"`, { encoding: 'utf8', stdio: ['pipe', 'pipe', 'pipe'] });
                console.log(`Signed: ${file} (osslsigncode)`);
                if (out && out.trim()) console.log(out.trim());
                signed = true;
            } catch (e) {
                console.warn(`osslsigncode verification failed for ${file} (exitCode=${e.status ?? 'unknown'})`);
                if (e.stdout) console.warn(String(e.stdout));
                if (e.stderr) console.warn(String(e.stderr));
                if (!e.stdout && !e.stderr) console.warn(String(e));
            }
        } else if (process.platform === 'win32') {
            // PowerShell fallback using Get-AuthenticodeSignature (verbose)
            try {
                const shell = hasCommand('pwsh') ? 'pwsh' : 'powershell';
                const safePath = file.replace(/'/g, "''");
                const out = execSync(`${shell} -NoProfile -Command "Get-AuthenticodeSignature -FilePath '${safePath}' | Format-List * -Force"`, { encoding: 'utf8', stdio: ['pipe', 'pipe', 'pipe'] });
                const statusMatch = out.match(/Status\s*:\s*(\w+)/);
                const status = statusMatch ? statusMatch[1] : null;
                if (status === 'Valid') {
                    signed = true;
                    console.log(`Signed: ${file} (PowerShell Get-AuthenticodeSignature)`);
                    if (out && out.trim()) console.log(out.trim());
                } else {
                    console.warn(`Not signed or verification failed: ${file} (PowerShell status=${status})`);
                    if (out && out.trim()) console.warn(out.trim());
                }
            } catch (e) {
                console.warn(`PowerShell verification failed for ${file}`);
                if (e.stdout) console.warn(String(e.stdout));
                if (e.stderr) console.warn(String(e.stderr));
                if (!e.stdout && !e.stderr) console.warn(String(e));
            }
        }
    } catch (e) {
        console.warn(`Not signed or verification failed: ${file}`);
    }
    if (!signed) allSigned = false;
}

if (!allSigned) {
    console.error('One or more artifacts are not signed or failed verification.');
    process.exit(1);
}

console.log('All artifacts appear signed.');
process.exit(0);
