"use strict"

const fs = require('node:fs');
const path = require('node:path');
const packageJson = require("./package.json");
const builder = require("electron-builder");
const Platform = builder.Platform;

const versionFiles = fs.readdirSync("./versions").map(f => f.split('-v')[1].split('-Setup')[0]);
const isThereVersionWithSameMajor = versionFiles.some(v => v.split('.')[0] === packageJson.version.split('.')[0]);

if (isThereVersionWithSameMajor) {
    const latestVersion = versionFiles.reduce((latest, current) => {
        const latestParts = latest.split('.').map(Number);
        const currentParts = current.split('.').map(Number);
        for (let i = 0; i < latestParts.length; i++) {
            if (currentParts[i] > latestParts[i]) {
                return current;
            } else if (currentParts[i] < latestParts[i]) {
                return latest;
            }
        }
        return latest;
    }, "0.0.0");

    let [major, minor, patch] = latestVersion.split('.').map(Number);

    if (patch < 9) {
        patch += 1;
    } else if (minor < 9) {
        patch = 0;
        minor += 1;
    } else {
        patch = 0;
        minor = 0;
        major += 1;
    }

    const nextVersion = `${major}.${minor}.${patch}`;
    if (packageJson.version !== nextVersion) {
        packageJson.version = nextVersion;
        fs.writeFileSync("./package.json", JSON.stringify(packageJson, null, 2));
        console.log(`✨ Version updated to ${packageJson.version}`);
    }
}

/**
* @type {import('electron-builder').Configuration}
* @see https://www.electron.build/configuration
*/
const options = {
    appId: packageJson.name,
    productName: packageJson.longname,
    directories: {
        output: "out",
        buildResources: "assets"
    },
    files: [
        "**/*",
        "!node_modules/*/{test,__tests__}/**",
        "!dist{,/**/*}",
        "!assets{,/**/*}",
        "!versions{,/**/*}"
    ],
    extraResources: [
        {
            from: "assets/",
            to: "assets/",
            filter: ["**/*.ico", "**/*.png"]
        },
        {
            from: "tools/",
            to: "tools/",
            filter: ["**/*"]
        }
    ],
    win: {
        target: "nsis",
        icon: "assets/icon-256.ico",
        executableName: packageJson.name,
        releaseInfo: {
            releaseName: packageJson.longname,
            releaseNotes: packageJson.description,
            releaseNotesFile: "README.md",
            releaseDate: new Date().toLocaleString()
        }
    },
    nsis: {
        oneClick: false,
        perMachine: false,
        allowToChangeInstallationDirectory: true,
        deleteAppDataOnUninstall: true,

        allowElevation: true,
        artifactName: "${productName}-v${version}-Setup.${ext}",
        createDesktopShortcut: true,
        createStartMenuShortcut: true,
        differentialPackage: true,
        installerHeader: "assets/installer-header.bmp",
        installerHeaderIcon: "assets/icon-256.ico",
        installerIcon: "assets/icon-256.ico",
        license: "LICENSE",
        shortcutName: packageJson.longname,
        uninstallDisplayName: packageJson.longname
    },
};

// Note: publisher name is taken from the code signing certificate subject.
// Do not set unknown properties on `options.win` to avoid electron-builder schema errors.

// If a direct certificate path/password are provided via env vars, attach them to options
if (process.env.CERTIFICATE_FILE) {
    options.win = options.win || {};
    options.win.certificateFile = process.env.CERTIFICATE_FILE;
}
if (process.env.CERTIFICATE_PASSWORD) {
    options.win = options.win || {};
    options.win.certificatePassword = process.env.CERTIFICATE_PASSWORD;
}

const buildRawOptions = {
    targets: Platform.WINDOWS.createTarget(),
    config: options
}

// Build öncesi out klasörünü güvenli biçimde temizle
const outDir = path.join(__dirname, 'out');

if (fs.existsSync(outDir)) {
    try {
        fs.rmSync(outDir, { recursive: true, force: true });
        console.log('Output directory cleaned successfully.');
    } catch (error) {
        console.warn('Error occurred while cleaning output directory:', error.message);
    }
}

// Signing info: log if certificate is configured, stay silent otherwise.
const hasCertFileOrLink = !!process.env.CSC_LINK || !!process.env.CERTIFICATE_FILE || !!process.env.CERT_P12 || !!process.env.WINDOWS_CERT_PATH;
const hasCertName = !!process.env.CSC_NAME;
const signingEnvPresent = hasCertFileOrLink || hasCertName;

if (signingEnvPresent) {
    console.log('Code signing configuration detected; electron-builder will attempt to sign artifacts.');
}

builder.build(buildRawOptions).then((result) => {
    const fs = require('fs');
    const path = require('path');
    const outDir = path.join(__dirname, 'out');
    const versionsDir = path.join(__dirname, 'versions');

    const setupFile = fs.readdirSync(outDir).find(f => f.endsWith('Setup.exe'));
    if (setupFile) {
        if (!fs.existsSync(versionsDir)) fs.mkdirSync(versionsDir);

        const src = path.join(outDir, setupFile);
        const dest = path.join(versionsDir, setupFile);
        fs.copyFileSync(src, dest);

        console.log(`Setup file copied to '${dest}'.`);
    } else {
        console.warn('Setup.exe file not found!');
    }
});