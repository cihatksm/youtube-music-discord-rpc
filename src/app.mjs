import { app, BrowserWindow, ipcMain, globalShortcut } from 'electron';
import 'colors'; // For console colors

// Import modules
import DiscordRPCManager from './modules/discord-rpc.mjs';
import WidgetManager from './ui/widget.mjs';
import TrayManager from './ui/tray.mjs';
import WindowManager from './ui/window-manager.mjs';
import UpdateManager from './utils/update-manager.mjs';
import MusicManager from './modules/music-manager.mjs';
import APP_CONFIG from './utils/config.mjs';

class Application {
    constructor() {
        this.discordRPC = null;
        this.widgetManager = null;
        this.trayManager = null;
        this.windowManager = null;
        this.updateManager = null;
        this.musicManager = null;

        this.isDev = APP_CONFIG.development.isDev;

        this.init();
    }

    init() {
        // Initialize managers
        this.discordRPC = new DiscordRPCManager(APP_CONFIG.discord.clientId, this.isDev);
        this.windowManager = new WindowManager(null, () => this.musicManager);
        this.widgetManager = new WidgetManager(this.windowManager);
        this.windowManager.widgetManager = this.widgetManager;
        this.musicManager = new MusicManager(this.discordRPC, this.widgetManager);
        this.updateManager = new UpdateManager();

        this.trayManager = new TrayManager(
            () => this.showMainWindow(),
            () => this.toggleWidget(),
            () => this.musicManager
        );

        this.setupIpcHandlers();
    }

    setupIpcHandlers() {
        // Music data handler
        ipcMain.on('music', (_, data) => {
            this.musicManager.updateMusicData(data);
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
        this.windowManager.setupGlobalShortcuts(() => this.toggleWidget());

        // Create system tray (with delay for Windows)
        setTimeout(() => {
            this.trayManager.create();
        }, 1000);

        // Connect to Discord
        await this.discordRPC.connect();

        return mainWindow;
    }

    showMainWindow() {
        this.windowManager.showMainWindow();
    }

    toggleWidget() {
        this.widgetManager.toggle();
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