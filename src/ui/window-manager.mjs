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

                // Müzik çalıyor mu kontrol et
                const musicManager = this.getMusicManager ? this.getMusicManager() : null;
                const currentMusic = musicManager ? musicManager.getCurrentMusicData() : null;

                if (currentMusic && currentMusic.isPaused === false) {
                    const response = await dialog.showMessageBox(this.mainWindow, {
                        type: 'question',
                        buttons: ['Arka Plana Gönder', 'Çıkış Yap', 'İptal'],
                        defaultId: 0,
                        title: 'YouTube Music Çalıyor',
                        message: 'Şu anda müzik çalıyor. Ne yapmak istiyorsunuz?',
                        detail: `Çalan: ${currentMusic.title || 'Bilinmeyen'} - ${currentMusic.artist || 'Bilinmeyen'}`
                    });

                    if (response.response === 0) { // Arka Plana Gönder
                        this.mainWindow.hide();
                        setTimeout(() => this.widgetManager.create(), 500);
                    } else if (response.response === 1) { // Çıkış Yap
                        app.isQuitting = true;
                        this.isQuitting = true;
                        app.quit();
                    }
                    // İptal seçilirse hiçbir şey yapma
                } else {
                    // Müzik çalmıyorsa direkt arka plana gönder
                    this.mainWindow.hide();
                    setTimeout(() => this.widgetManager.create(), 500);
                }
            }
        });

        this.mainWindow.loadURL('http://music.youtube.com');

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
    }

    getMainWindow() {
        return this.mainWindow;
    }
}

export default WindowManager;