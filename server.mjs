import fs from 'node:fs';
import path from 'node:path';

import { app, BrowserWindow, ipcMain, screen, dialog, shell } from 'electron';
import { ActivityType } from 'discord-api-types/v10';
import { Client } from '@xhayper/discord-rpc';
import { fileURLToPath } from 'node:url';
import Store from 'electron-store';

const __filename = fileURLToPath(import.meta.url);
const __dirname = path.dirname(__filename);

const store = new Store();
let client;

const developerMode = process.env.npm_lifecycle_event === 'dev';
const DevLog = (content) => developerMode ? console.log('</> '.green, content) : null;

function discordConnection() {
    client = new Client({ clientId: "1380509208176365789" });
    client.login().then(() => DevLog('Discord RPC Connected')).catch(console.error);
}

function setActivity(data) {
    if (!client?.user) return;

    client.user?.setActivity({
        ...data,
        type: ActivityType.Listening,
        instance: false,
    });
}

let oldMusicData = null;
let pauseChecker = 0;

function setMusicForActivity(data) {
    if (!oldMusicData) {
        oldMusicData = data;
        return setActivity({ details: 'Youtube Music' });
    }

    const object = {
        details: data.name,
        state: data.artists,
        largeImageKey: data.imageUrl,
        startTimestamp: Date.now() - (Number(data.times.musicNow) * 1000),
        endTimestamp: Date.now() + (Number(data.times.musicMax) * 1000) - (Number(data.times.musicNow) * 1000)
    }

    const isEqualDetails = oldMusicData?.name == data.name && oldMusicData?.artists == data.artists;
    if (isEqualDetails) {
        const isPaused = Number(oldMusicData.times.musicNow) == Number(data.times.musicNow);

        if (isPaused) {
            pauseChecker = pauseChecker + 1;
            if (pauseChecker == 2) {
                DevLog('Music Paused');
                return setActivity({ details: 'Youtube Music' });
            }

            return;
        }

        DevLog('Music Playing');

        oldMusicData = data;
        pauseChecker = 0;
        return setActivity(object);
    } else {
        DevLog('Music Changed');

        oldMusicData = data;
        return setActivity(object);
    }
}

async function checkForNewSetupVersion() {
    const projectPackage = JSON.parse(fs.readFileSync(path.join(__dirname, 'package.json'), 'utf-8'));

    const repositoryUrl = `https://gitlab.com/api/v4/projects/${projectPackage.repository?.name?.replaceAll('/', '%2F')}`;
    const repository = await fetch(repositoryUrl).then(res => res.json());
    if (repository?.path_with_namespace !== projectPackage.repository?.name) {
        console.error('Repository name is not correct!');
        return null;
    }

    const packageApiUrl = repositoryUrl + `/repository/files/package.json?ref=main`;
    const packageFetchData = await fetch(packageApiUrl).then(res => res.text());
    if (!packageFetchData) {
        console.error('Package.json not found!');
        return null;
    }

    const packageData = JSON.parse(packageFetchData);
    const packageContent = Buffer.from(packageData.content, 'base64').toString('utf-8');
    const packageJson = JSON.parse(packageContent);

    const isRequireUpdate = packageJson?.version !== projectPackage?.version;
    if (isRequireUpdate) {
        const setupApiUrl = repositoryUrl + `/repository/files/versions/Youtube Music Discord RPC-v${packageJson?.version}-Setup.exe?ref=main`;
        const setupFetchData = await fetch(setupApiUrl).then(res => res.text());
        if (!setupFetchData) {
            console.error('Setup.exe not found!');
            return null;
        }

        return {
            currentPackage: projectPackage,
            newPackage: packageJson,
            url: `https://gitlab.com/${projectPackage.repository?.name}/-/raw/main/versions/Youtube%20Music%20Discord%20RPC-v${packageJson?.version}-Setup.exe?ref_type=heads&inline=false`
        }
    }

    return null;
}

async function createWindow() {
    const updateData = await checkForNewSetupVersion();
    if (updateData) {
        const result = await dialog.showMessageBox({
            type: 'info',
            title: updateData.currentPackage.longname,
            message: `New version is available!`,
            buttons: ['Download New Version', 'Cancel'],
            defaultId: 0,
            cancelId: 1
        });

        if (result.response === 0) return shell.openExternal(updateData.url);
        return;
    }

    const { height: screenHeight, width: screenWidth } = (screen.getPrimaryDisplay()).workAreaSize;

    // Get saved window bounds or use defaults
    const savedBounds = store.get('windowBounds', {
        width: screenHeight <= 720 ? screenWidth : screenHeight <= 1080 ? Math.floor(screenWidth / 3 * 2) : Math.floor(screenWidth / 2),
        height: screenHeight <= 720 ? screenHeight : screenHeight <= 1080 ? Math.floor(screenHeight / 3 * 2) : Math.floor(screenHeight / 2),
        x: undefined,
        y: undefined
    });

    const window = new BrowserWindow({
        ...savedBounds,
        webPreferences: {
            preload: path.join(__dirname, 'preload.js')
        },
        icon: path.join(__dirname, 'assets/icon.png'),
        autoHideMenuBar: true,
        frame: true
    });

    // Save window bounds when window is moved or resized
    window.on('moved', () => {
        store.set('windowBounds', window.getBounds());
    });

    window.on('resize', () => {
        store.set('windowBounds', window.getBounds());
    });

    window.loadURL('http://music.youtube.com');
    ipcMain.on('music', (_, data) => setMusicForActivity(data));

    discordConnection();
}

app.whenReady().then(() => {
    createWindow();

    app.on('activate', () => {
        if (BrowserWindow.getAllWindows().length === 0) createWindow();
    })
})

app.on('window-all-closed', () => {
    if (process.platform !== 'darwin') app.quit();
});