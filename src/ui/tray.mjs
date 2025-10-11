import { Menu, Tray, app, dialog } from 'electron';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const __filename = fileURLToPath(import.meta.url);
const __dirname = path.dirname(__filename);

class TrayManager {
    constructor(onShowMainWindow, onToggleWidget, getMusicManager) {
        this.tray = null;
        this.onShowMainWindow = onShowMainWindow;
        this.onToggleWidget = onToggleWidget;
        this.getMusicManager = getMusicManager;
    }

    create() {
        // Windows'ta .ico formatını kullan, diğer platformlarda .png
        const iconPath = process.platform === 'win32'
            ? path.join(__dirname, '../../assets/icon.ico')
            : path.join(__dirname, '../../assets/icon.png');

        this.tray = new Tray(iconPath);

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
                click: async () => {
                    await this.handleExit();
                }
            }
        ]);

        this.tray.setToolTip('YouTube Music Discord RPC - Çalışıyor');
        this.tray.setContextMenu(contextMenu);

        // Tray icon'u görünür kılmak için title da ayarla
        this.tray.setTitle('YTM');

        // Double click to show main window
        this.tray.on('double-click', () => {
            this.onShowMainWindow();
        });
    }

    async handleExit() {
        const musicManager = this.getMusicManager();
        const currentMusic = musicManager ? musicManager.getCurrentMusicData() : null;

        // Eğer müzik çalıyorsa uyarı göster
        if (currentMusic && currentMusic.isPaused === false) {
            const response = await dialog.showMessageBox({
                type: 'question',
                buttons: ['Evet, Çık', 'İptal'],
                defaultId: 1,
                title: 'YouTube Music Çalıyor',
                message: 'Şu anda müzik çalıyor. Uygulamadan çıkmak istediğinizden emin misiniz?',
                detail: `Çalan: ${currentMusic.title || 'Bilinmeyen'} - ${currentMusic.artist || 'Bilinmeyen'}`
            });

            if (response.response === 0) { // Evet, Çık
                app.isQuitting = true;
                app.quit();
            }
            // İptal seçilirse hiçbir şey yapma
        } else {
            // Müzik çalmıyorsa direkt çık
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