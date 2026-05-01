import { Menu, Tray, app, dialog, nativeImage } from 'electron';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import fs from 'node:fs';
import Store from 'electron-store';
import APP_CONFIG from '../utils/config.mjs';

const __filename = fileURLToPath(import.meta.url);
const __dirname = path.dirname(__filename);

class TrayManager {
    constructor(onShowMainWindow, getMusicManager) {
        this.tray = null;
        this.onShowMainWindow = onShowMainWindow;
        this.getMusicManager = getMusicManager;
        this.store = new Store();
    }

    create() {
        // Windows'ta .ico formatını kullan, diğer platformlarda .png
        let iconPath;
        let iconImage;

        if (process.platform === 'win32') {
            // Farklı yolları dene
            const possiblePaths = [
                // Production (packaged app) için extraResources yolu
                path.join(process.resourcesPath, 'assets/icon-256.ico'),
                path.join(process.resourcesPath, 'assets/icon.ico'),
                // Development için
                path.join(__dirname, '../../assets/icon-256.ico'),
                path.join(__dirname, '../../assets/icon.ico'),
                path.resolve(__dirname, '../../assets/icon-256.ico'),
                path.resolve(__dirname, '../../assets/icon.ico'),
                // Build edilmiş uygulama için absolute path
                path.join(process.cwd(), 'assets/icon-256.ico'),
                path.join(process.cwd(), 'assets/icon.ico')
            ];

            iconPath = possiblePaths.find(p => fs.existsSync(p));

            if (!iconPath) {
                console.error('Icon dosyası bulunamadı. Denenen yollar:', possiblePaths);
                // Son çare olarak boş icon oluştur
                iconImage = nativeImage.createEmpty();
            } else {
                iconImage = nativeImage.createFromPath(iconPath);
                // Windows tray için uygun boyut (16x16 standart)
                if (!iconImage.isEmpty()) {
                    iconImage = iconImage.resize({
                        width: 16,
                        height: 16,
                        quality: 'best'
                    });
                }
            }
        } else {
            // macOS ve Linux için
            const possiblePaths = [
                path.join(process.resourcesPath, 'assets/icon.png'),
                path.join(__dirname, '../../assets/icon.png')
            ];

            iconPath = possiblePaths.find(p => fs.existsSync(p));

            if (iconPath) {
                iconImage = nativeImage.createFromPath(iconPath);
                iconImage = iconImage.resize({ width: 16, height: 16 });
            } else {
                console.error('PNG icon file not found:', possiblePaths);
                iconImage = nativeImage.createEmpty();
            }
        }

        if (APP_CONFIG.development.isDev) {
            console.log('Tray icon path:', iconPath);
            console.log('Icon exists:', iconPath ? fs.existsSync(iconPath) : false);
            console.log('Icon image empty:', iconImage.isEmpty());
            console.log('Icon image size:', iconImage.getSize());
        }

        try {
            this.tray = new Tray(iconImage);
            if (APP_CONFIG.development.isDev) console.log('Tray icon created successfully');
        } catch (error) {
            console.error('Tray icon creation error:', error);
            // Fallback: create empty icon
            this.tray = new Tray(nativeImage.createEmpty());
            if (APP_CONFIG.development.isDev) console.log('Fallback tray icon created');
        }

        const showAdButton = this.store.get('showAdButton', true);
        const showMusicButton = this.store.get('showMusicButton', true);

        const refreshPresence = () => {
            try {
                const maybe = typeof this.getMusicManager === 'function' ? this.getMusicManager() : this.getMusicManager;
                const musicManager = maybe;
                if (musicManager && musicManager.discordRPC && typeof musicManager.getCurrentMusicData === 'function') {
                    const data = musicManager.getCurrentMusicData();
                    if (data) musicManager.discordRPC.setMusicActivity(data);
                }
            } catch (e) {
                // ignore
            }
        };

        const contextMenu = Menu.buildFromTemplate([
            {
                label: 'Open Main Window',
                type: 'normal',
                click: () => {
                    this.onShowMainWindow();
                }
            },
            { type: 'separator' },
            {
                label: 'Shortcuts',
                submenu: [
                    {
                        label: 'Main Window: Ctrl+Shift+M',
                        enabled: false
                    }
                ]
            },
            { type: 'separator' },
            {
                label: 'Show Youtube Music Button',
                type: 'checkbox',
                checked: !!showMusicButton,
                click: (menuItem) => {
                    try {
                        this.store.set('showMusicButton', !!menuItem.checked);
                        refreshPresence();
                    } catch (e) {
                        console.error('Failed to toggle showMusicButton', e);
                    }
                }
            },
            {
                label: 'Show Ad Button',
                type: 'checkbox',
                checked: !!showAdButton,
                click: (menuItem) => {
                    try {
                        this.store.set('showAdButton', !!menuItem.checked);
                        refreshPresence();
                    } catch (e) {
                        console.error('Failed to toggle showAdButton', e);
                    }
                }
            },
            { type: 'separator' },
            {
                label: 'Exit',
                type: 'normal',
                click: async () => {
                    await this.handleExit();
                }
            }
        ]);

        this.tray.setToolTip('YouTube Music Discord RPC - Running');
        this.tray.setContextMenu(contextMenu);

        // Don't set title on Windows, it can cause issues
        if (process.platform !== 'win32') {
            this.tray.setTitle('YTM');
        }

        // Check if tray icon was created successfully
        if (this.tray && !this.tray.isDestroyed()) {
            if (APP_CONFIG.development.isDev) {
                console.log('Tray icon created successfully');
                console.log('Tray bounds:', this.tray.getBounds());
            }

            // Tray click events
            this.tray.on('click', () => {
                if (APP_CONFIG.development.isDev) console.log('Tray icon clicked');
                this.onShowMainWindow();
            });

            this.tray.on('right-click', () => {
                if (APP_CONFIG.development.isDev) console.log('Tray icon right-clicked');
                this.tray.popUpContextMenu();
            });

        } else {
            console.error('Tray icon could not be created!');
        }

        // Double click to show main window
        this.tray.on('double-click', () => {
            this.onShowMainWindow();
        });
    }

    async handleExit() {
        const musicManager = this.getMusicManager();
        const currentMusic = musicManager ? musicManager.getCurrentMusicData() : null;

        // Show warning if music is playing
        if (currentMusic && currentMusic.isPaused === false) {
            const response = await dialog.showMessageBox({
                type: 'question',
                buttons: ['Yes, Exit', 'Cancel'],
                defaultId: 1,
                title: 'YouTube Music Playing',
                message: 'Music is currently playing. Are you sure you want to exit the application?',
                detail: `Playing: ${currentMusic.title || 'Unknown'} - ${currentMusic.artist || 'Unknown'}`
            });

            if (response.response === 0) { // Yes, Exit
                app.isQuitting = true;
                app.quit();
            }
            // Do nothing if Cancel is selected
        } else {
            // Exit directly if no music is playing
            app.isQuitting = true;
            app.quit();
        }
    }

    destroy() {
        if (this.tray) {
            this.tray.destroy();
            this.tray = null;
        }
    }
}

export default TrayManager;