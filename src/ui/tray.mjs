import { Menu, Tray, app, dialog, nativeImage } from 'electron';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import fs from 'node:fs';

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
        let iconPath;
        if (process.platform === 'win32') {
            // Farklı yolları dene
            const possiblePaths = [
                path.join(__dirname, '../../assets/icon-256.ico'),
                path.join(__dirname, '../../assets/icon.ico'),
                path.join(process.resourcesPath, 'assets/icon-256.ico'),
                path.join(process.resourcesPath, 'assets/icon.ico'),
                path.resolve(__dirname, '../../assets/icon-256.ico'),
                path.resolve(__dirname, '../../assets/icon.ico')
            ];

            iconPath = possiblePaths.find(p => fs.existsSync(p)) || possiblePaths[0];
        } else {
            iconPath = path.join(__dirname, '../../assets/icon.png');
        }

        console.log('Tray icon path:', iconPath);
        console.log('Icon exists:', fs.existsSync(iconPath));

        try {
            this.tray = new Tray(iconPath);
        } catch (error) {
            console.error('Tray icon oluşturma hatası:', error);
            // Fallback: 16x16 boş bir icon oluştur
            this.tray = new Tray(nativeImage.createEmpty());
        }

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

        // Windows'ta title ayarlamayalım, sorun çıkarabilir
        if (process.platform !== 'win32') {
            this.tray.setTitle('YTM');
        }

        // Tray icon'unun başarıyla oluşturulduğunu kontrol et
        if (this.tray && !this.tray.isDestroyed()) {
            console.log('Tray icon başarıyla oluşturuldu');
            console.log('Tray bounds:', this.tray.getBounds());

            // Windows bildirim alanında görünür olması için - hata kontrolü ile
            try {
                this.tray.displayBalloon({
                    title: 'YouTube Music Discord RPC',
                    content: 'Uygulama sistem tepsisinde çalışıyor'
                });
            } catch (balloonError) {
                console.log('Balloon notification hatası (normal):', balloonError.message);
            }

            // Tray'e tıklama olayları
            this.tray.on('click', () => {
                console.log('Tray icon tıklandı');
                this.onShowMainWindow();
            });

            this.tray.on('right-click', () => {
                console.log('Tray icon sağ tıklandı');
                this.tray.popUpContextMenu();
            });

        } else {
            console.error('Tray icon oluşturulamadı!');
        }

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