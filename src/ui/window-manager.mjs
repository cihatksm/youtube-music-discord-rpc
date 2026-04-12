import { BrowserWindow, screen, globalShortcut, ipcMain, app, nativeImage } from 'electron';
import Store from 'electron-store';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const __filename = fileURLToPath(import.meta.url);
const __dirname = path.dirname(__filename);

class WindowManager {
    constructor(getMusicManager = null) {
        this.mainWindow = null;
        this.store = new Store();
        this.getMusicManager = getMusicManager;
        this.isQuitting = false;
        this.setupIpcHandlers();
    }

    setupIpcHandlers() {
        ipcMain.on('restore-main-window', () => {
            this.showMainWindow();
        });
    }

    create() {
        const { height: screenHeight, width: screenWidth } = screen.getPrimaryDisplay().workAreaSize;

        // Get saved window bounds or use defaults
        const savedBounds = this.store.get('windowBounds', {
            width: screenHeight <= 720 ? screenWidth : screenHeight <= 1080 ? Math.floor(screenWidth / 3 * 2) : Math.floor(screenWidth / 2),
            height: screenHeight <= 720 ? screenHeight : screenHeight <= 1080 ? Math.floor(screenHeight / 3 * 2) : Math.floor(screenHeight / 2),
            x: undefined,
            y: undefined
        });

        this.mainWindow = new BrowserWindow({
            ...savedBounds,
            webPreferences: {
                preload: path.join(__dirname, '../../preload.js')
            },
            icon: path.join(__dirname, '../../assets/icon.png'),
            autoHideMenuBar: true,
            frame: true
        });

        // Save window bounds when window is moved or resized
        this.mainWindow.on('moved', () => {
            this.store.set('windowBounds', this.mainWindow.getBounds());
        });

        this.mainWindow.on('resize', () => {
            this.store.set('windowBounds', this.mainWindow.getBounds());
        });

        // Handle close event - hide to tray instead of quitting
        this.mainWindow.on('close', (event) => {
            if (!this.isQuitting && !app.isQuitting) {
                event.preventDefault();
                this.mainWindow.hide();
            }
        });

        this.mainWindow.loadURL('https://music.youtube.com');

        // Set initial thumbar buttons once page loads
        this.mainWindow.webContents.once('did-finish-load', () => {
            this.updateThumbarButtons(false);
        });

        return this.mainWindow;
    }

    showMainWindow() {
        if (this.mainWindow) {
            if (this.mainWindow.isVisible()) {
                this.mainWindow.focus();
            } else {
                this.mainWindow.show();
                this.mainWindow.focus();
            }
        }
    }

    setupGlobalShortcuts() {
        globalShortcut.register('Ctrl+Shift+M', () => {
            this.showMainWindow();
        });

        // Media control shortcuts
        globalShortcut.register('MediaPlayPause', () => {
            this.executeMusicControl('play-pause');
        });

        globalShortcut.register('MediaNextTrack', () => {
            this.executeMusicControl('next');
        });

        globalShortcut.register('MediaPreviousTrack', () => {
            this.executeMusicControl('previous');
        });
    }

    executeMusicControl(action) {
        if (this.mainWindow && !this.mainWindow.isDestroyed()) {
            let script = '';
            switch (action) {
                case 'play-pause':
                    script = 'document.querySelector("#play-pause-button")?.click();';
                    break;
                case 'next':
                    script = 'document.querySelector(".next-button")?.click();';
                    break;
                case 'previous':
                    script = 'document.querySelector(".previous-button")?.click();';
                    break;
            }

            if (script) {
                this.mainWindow.webContents.executeJavaScript(script).catch(err => {
                    console.error('Error executing music control:', err);
                });
            }
        }
    }

    getMainWindow() {
        return this.mainWindow;
    }

    updateThumbarButtons(isPlaying) {
        if (!this.mainWindow || this.mainWindow.isDestroyed()) return;
        if (process.platform !== 'win32') return;

        const assetsDir = app.isPackaged
            ? path.join(process.resourcesPath, 'assets')
            : path.join(__dirname, '../../assets');
        const icon = (name) => nativeImage.createFromPath(path.join(assetsDir, name));

        this.mainWindow.setThumbarButtons([
            {
                tooltip: 'Önceki',
                icon: icon('thumbar-prev.png'),
                click: () => this.executeMusicControl('previous')
            },
            {
                tooltip: isPlaying ? 'Duraklat' : 'Oynat',
                icon: icon(isPlaying ? 'thumbar-pause.png' : 'thumbar-play.png'),
                click: () => this.executeMusicControl('play-pause')
            },
            {
                tooltip: 'Sonraki',
                icon: icon('thumbar-next.png'),
                click: () => this.executeMusicControl('next')
            }
        ]);
    }
}

export default WindowManager;