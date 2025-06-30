"use strict"

const packageJson = require("./package.json");
const builder = require("electron-builder");
const Platform = builder.Platform;

// Let's get that intellisense working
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
    win: {
        target: "nsis",
        icon: "assets/new-icon.ico",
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
        installerHeader: "assets/installerHeader.bmp",
        installerHeaderIcon: "assets/new-icon.ico",
        installerIcon: "assets/new-icon.ico",
        license: "LICENSE",
        shortcutName: packageJson.longname,
        uninstallDisplayName: packageJson.longname
    },
};

builder.build({
    targets: Platform.WINDOWS.createTarget(),
    config: options
})
    .then((result) => {
        console.log(JSON.stringify(result))
        // Build tamamlandığında setup dosyasını 'versions' klasörüne kopyala
        const fs = require('fs');
        const path = require('path');
        const outDir = path.join(__dirname, 'out');
        const versionsDir = path.join(__dirname, 'versions');
        // Setup dosyasının adını bul
        const setupFile = fs.readdirSync(outDir).find(f => f.endsWith('Setup.exe'));
        if (setupFile) {
            if (!fs.existsSync(versionsDir)) {
                fs.mkdirSync(versionsDir);
            }
            // versions klasöründeki setup dosyalarını kontrol et
            const setupFiles = fs.readdirSync(versionsDir).filter(f => f.endsWith('Setup.exe'));
            if (setupFiles.length >= 10) {
                // En eski dosyayı bul ve sil
                const filesWithStats = setupFiles.map(f => {
                    const filePath = path.join(versionsDir, f);
                    return { file: f, time: fs.statSync(filePath).mtime.getTime() };
                });
                filesWithStats.sort((a, b) => a.time - b.time); // en eski başta
                const oldest = filesWithStats[0];
                fs.unlinkSync(path.join(versionsDir, oldest.file));
                console.log(`En eski setup dosyası silindi: ${oldest.file}`);
            }
            const src = path.join(outDir, setupFile);
            const dest = path.join(versionsDir, setupFile);
            fs.copyFileSync(src, dest);
            console.log(`Setup dosyası '${dest}' konumuna kopyalandı.`);
        } else {
            console.warn('Setup .exe dosyası bulunamadı!');
        }
    })
    .catch((error) => {
        console.error(error)
    })