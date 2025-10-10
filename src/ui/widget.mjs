import { BrowserWindow, screen, ipcMain } from 'electron';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const __filename = fileURLToPath(import.meta.url);
const __dirname = path.dirname(__filename);

class WidgetManager {
    constructor() {
        this.widgetWindow = null;
        this.currentMusicData = null;
        this.widgetTemplatePath = path.join(__dirname, 'templates', 'widget.html');
        this.setupIpcHandlers();
    }

    setupIpcHandlers() {
        ipcMain.on('close-widget', () => {
            this.close();
        });

        ipcMain.on('move-widget', (_, { x, y }) => {
            if (this.widgetWindow && !this.widgetWindow.isDestroyed()) {
                this.widgetWindow.setPosition(x, y);
            }
        });
    }

    create() {
        if (this.widgetWindow && !this.widgetWindow.isDestroyed()) {
            this.widgetWindow.show();
            return;
        }

        const { height: screenHeight, width: screenWidth } = screen.getPrimaryDisplay().workAreaSize;

        const width = 320;
        const height = 100;
        const padding = 40;

        this.widgetWindow = new BrowserWindow({
            width,
            height,
            x: screenWidth - (width + padding),
            y: padding,
            webPreferences: {
                nodeIntegration: true,
                contextIsolation: false
            },
            frame: false,
            alwaysOnTop: true,
            resizable: false,
            skipTaskbar: true,
            transparent: true,
            show: true
        });

        this.widgetWindow.loadFile(this.widgetTemplatePath);

        // Send current music data if available
        if (this.currentMusicData) {
            this.widgetWindow.webContents.once('dom-ready', () => {
                this.updateMusicData(this.currentMusicData);
            });
        }

        this.widgetWindow.on('closed', () => {
            this.widgetWindow = null;
        });
    }

    toggle() {
        if (this.widgetWindow && !this.widgetWindow.isDestroyed()) {
            this.close();
        } else {
            this.create();
        }
    }

    close() {
        if (this.widgetWindow && !this.widgetWindow.isDestroyed()) {
            this.widgetWindow.close();
        }
    }

    updateMusicData(data) {
        this.currentMusicData = data;

        if (this.widgetWindow && !this.widgetWindow.isDestroyed()) {
            this.widgetWindow.webContents.send('music-update', data);
        }
    }

    isOpen() {
        return this.widgetWindow && !this.widgetWindow.isDestroyed();
    }
}

export default WidgetManager;