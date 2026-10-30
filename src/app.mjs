import { app, BrowserWindow, ipcMain, globalShortcut } from 'electron';
import 'colors'; // For console colors

// Set AppUserModelId for Windows
app.setAppUserModelId('com.cihatksm.youtube-music-discord-rpc');

// Import modules
import DiscordRPCManager from './modules/discord-rpc.mjs';
import TrayManager from './ui/tray.mjs';
import WindowManager from './ui/window-manager.mjs';
import UpdateManager from './utils/update-manager.mjs';
import MusicManager from './modules/music-manager.mjs';
import SmtcManager from './modules/smtc-manager.mjs';
import APP_CONFIG from './utils/config.mjs';

class Application {
    constructor() {
        this.discordRPC = null;
        this.trayManager = null;
        this.windowManager = null;
        this.updateManager = null;
        this.musicManager = null;
        this.smtcManager = null;

        this.isDev = APP_CONFIG.development.isDev;

        this.init();
    }

    init() {
        // Initialize managers
        this.discordRPC = new DiscordRPCManager(APP_CONFIG.discord.clientId, this.isDev);
        this.windowManager = new WindowManager(() => this.musicManager);
        this.musicManager = new MusicManager(this.discordRPC, this.windowManager);
        this.smtcManager = new SmtcManager(this.musicManager);
        this.updateManager = new UpdateManager();

        this.trayManager = new TrayManager(
            () => this.showMainWindow(),
            () => this.musicManager
        );

        this.setupIpcHandlers();
    }

    setupIpcHandlers() {
        // Music data handler
        ipcMain.on('music', (_, data) => {
            // Cache URL/image data for SMTC integration
            if (this.smtcManager) {
                this.smtcManager.setUrlData(data);
            }
            // Fallback: if SMTC helper unavailable, use direct DOM data
            if (!this.smtcManager || !this.smtcManager.isAvailable()) {
                this.musicManager.updateMusicData(data);
            }
        });
    }

    async createWindow() {
        // Check for updates first
        const updateData = await this.updateManager.checkForUpdate();
        if (updateData) {
            const shouldUpdate = await this.updateManager.showUpdateDialog(updateData);
            if (shouldUpdate) return; // Exit if user chose to update
        }

        // Create main window
        const mainWindow = this.windowManager.create();

        // Setup global shortcuts
        this.windowManager.setupGlobalShortcuts();

        // Create system tray (with delay for Windows)
        setTimeout(() => {
            this.trayManager.create();
        }, 1000);

        // Connect to Discord
        await this.discordRPC.connect();

        // Start SMTC integration (Windows media info)
        if (this.smtcManager) {
            this.smtcManager.start();
        }

        return mainWindow;
    }

    showMainWindow() {
        this.windowManager.showMainWindow();
    }

    setupAppEvents() {
        app.whenReady().then(() => {
            this.createWindow();

            app.on('activate', () => {
                if (BrowserWindow.getAllWindows().length === 0) {
                    this.createWindow();
                }
            });
        });

        app.on('window-all-closed', () => {
            // Keep app running in background with tray
            if (process.platform !== 'darwin') {
                // Don't quit, keep running in tray
                return;
            }
        });

        app.on('before-quit', () => {
            app.isQuitting = true;
            this.windowManager.isQuitting = true;
            globalShortcut.unregisterAll();
            if (this.smtcManager) this.smtcManager.stop();
            this.trayManager.destroy();
            this.discordRPC.disconnect();
        });
    }

    start() {
        this.setupAppEvents();
    }
}

// Create and start the application
const application = new Application();
application.start();