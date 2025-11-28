import { BrowserWindow, screen, globalShortcut, ipcMain, dialog, app } from 'electron';
import Store from 'electron-store';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const __filename = fileURLToPath(import.meta.url);
const __dirname = path.dirname(__filename);

class WindowManager {
    constructor(widgetManager, getMusicManager = null) {
        this.mainWindow = null;
        this.store = new Store();
        this.widgetManager = widgetManager;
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
        this.mainWindow.on('close', async (event) => {
            if (!this.isQuitting && !app.isQuitting) {
                event.preventDefault();

                // Check if music is playing
                const musicManager = this.getMusicManager ? this.getMusicManager() : null;
                const currentMusic = musicManager ? musicManager.getCurrentMusicData() : null;

                if (currentMusic && currentMusic.isPaused === false) {
                    const response = await dialog.showMessageBox(this.mainWindow, {
                        type: 'question',
                        buttons: ['Send to Background', 'Exit', 'Cancel'],
                        defaultId: 0,
                        title: 'YouTube Music Playing',
                        message: 'Music is currently playing. What would you like to do?',
                        detail: `Playing: ${currentMusic.title || 'Unknown'} - ${currentMusic.artist || 'Unknown'}`
                    });

                    if (response.response === 0) { // Send to Background
                        this.mainWindow.hide();
                        setTimeout(() => this.widgetManager.create(), 500);
                    } else if (response.response === 1) { // Exit
                        app.isQuitting = true;
                        this.isQuitting = true;
                        app.quit();
                    }
                    // Do nothing if Cancel is selected
                } else {
                    // Send to background directly if no music is playing
                    this.mainWindow.hide();
                    setTimeout(() => this.widgetManager.create(), 500);
                }
            }
        });

        this.mainWindow.loadURL('https://music.youtube.com');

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
        if (this.widgetManager.isOpen()) {
            this.widgetManager.close();
        }
    }

    setupGlobalShortcuts(onToggleWidget) {
        globalShortcut.register('Ctrl+Shift+W', () => {
            onToggleWidget();
        });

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
}

export default WindowManager;