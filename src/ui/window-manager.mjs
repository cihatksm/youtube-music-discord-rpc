import { BrowserWindow, screen, globalShortcut, ipcMain } from 'electron';
import Store from 'electron-store';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const __filename = fileURLToPath(import.meta.url);
const __dirname = path.dirname(__filename);

class WindowManager {
    constructor(widgetManager) {
        this.mainWindow = null;
        this.store = new Store();
        this.widgetManager = widgetManager;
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
            if (!this.isQuitting) {
                event.preventDefault();
                this.mainWindow.hide();
                // Show widget when main window is closed
                setTimeout(() => this.widgetManager.create(), 500); // Small delay for smooth transition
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