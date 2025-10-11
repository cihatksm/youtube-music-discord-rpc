"use strict"

const packageJson = require("./package.json");
const builder = require("electron-builder");
const Platform = builder.Platform;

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

const buildRawOptions = {
    targets: Platform.WINDOWS.createTarget(),
    config: options
}

// Build öncesi out klasörünü güvenli biçimde temizle
const fs = require('fs');
const path = require('path');
const outDir = path.join(__dirname, 'out');

if (fs.existsSync(outDir)) {
    try {
        fs.rmSync(outDir, { recursive: true, force: true });
        console.log('Output directory cleaned successfully.');
    } catch (error) {
        console.warn('Error occurred while cleaning output directory:', error.message);
    }
}

builder.build(buildRawOptions).then((result) => {
    const fs = require('fs');
    const path = require('path');
    const outDir = path.join(__dirname, 'out');
    const versionsDir = path.join(__dirname, 'versions');

    const setupFile = fs.readdirSync(outDir).find(f => f.endsWith('Setup.exe'));
    if (setupFile) {
        if (!fs.existsSync(versionsDir)) {
            fs.mkdirSync(versionsDir);
        }

        const setupFiles = fs.readdirSync(versionsDir).filter(f => f.endsWith('Setup.exe'));
        if (setupFiles.length >= 10) {

            const filesWithStats = setupFiles.map(f => {
                const filePath = path.join(versionsDir, f);
                return { file: f, time: fs.statSync(filePath).mtime.getTime() };
            });

            filesWithStats.sort((a, b) => a.time - b.time); // en eski başta

            const oldest = filesWithStats[0];
            fs.unlinkSync(path.join(versionsDir, oldest.file));

            console.log(`Oldest setup file deleted: ${oldest.file}`);
        }

        const src = path.join(outDir, setupFile);
        const dest = path.join(versionsDir, setupFile);
        fs.copyFileSync(src, dest);

        console.log(`Setup file copied to '${dest}'.`);
    } else {
        console.warn('Setup.exe file not found!');
    }
});