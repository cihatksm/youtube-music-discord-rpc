import { Menu, Tray, app } from 'electron';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const __filename = fileURLToPath(import.meta.url);
const __dirname = path.dirname(__filename);

class TrayManager {
    constructor(onShowMainWindow, onToggleWidget) {
        this.tray = null;
        this.onShowMainWindow = onShowMainWindow;
        this.onToggleWidget = onToggleWidget;
    }

    create() {
        this.tray = new Tray(path.join(__dirname, '../../assets/icon.png'));

        const contextMenu = Menu.buildFromTemplate([
            {
                label: 'Ana Pencereyi Aç',
                type: 'normal',
                click: () => {
                    this.onShowMainWindow();
                }
            },
            {
                label: 'Widget\'ı Aç/Kapat',
                type: 'normal',
                click: () => {
                    this.onToggleWidget();
                }
            },
            { type: 'separator' },
            {
                label: 'Kısayollar',
                submenu: [
                    {
                        label: 'Widget: Ctrl+Shift+W',
                        enabled: false
                    },
                    {
                        label: 'Ana Pencere: Ctrl+Shift+M',
                        enabled: false
                    }
                ]
            },
            { type: 'separator' },
            {
                label: 'Çıkış',
                type: 'normal',
                click: () => {
                    app.isQuitting = true;
                    app.quit();
                }
            }
        ]);

        this.tray.setToolTip('YouTube Music Discord RPC');
        this.tray.setContextMenu(contextMenu);

        // Double click to show main window
        this.tray.on('double-click', () => {
            this.onShowMainWindow();
        });
    }

    destroy() {
        if (this.tray) {
            this.tray.destroy();
            this.tray = null;
        }
    }
}

export default TrayManager;