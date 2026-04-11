import { ActivityType } from 'discord-api-types/v10';
import { Client } from '@xhayper/discord-rpc';

class DiscordRPCManager {
    constructor(clientId, isDev = false) {
        this.clientId = clientId;
        this.isDev = isDev;
        this.client = null;
        this.oldMusicData = null;
        this.pauseChecker = 0;
        this.retryTimer = null;
        this.isConnected = false;
    }

    connect() {
        this.client = new Client({ clientId: this.clientId });

        this.client.on('disconnected', () => {
            this.isConnected = false;
            this.log('Discord RPC Disconnected - retrying...');
            this.scheduleReconnect();
        });

        return this.client.login()
            .then(() => {
                this.isConnected = true;
                this.log('Discord RPC Connected');
            })
            .catch((err) => {
                this.log(`Discord RPC connection failed: ${err.message}`);
                this.scheduleReconnect();
            });
    }

    scheduleReconnect() {
        if (this.retryTimer) return;
        this.retryTimer = setTimeout(() => {
            this.retryTimer = null;
            this.log('Retrying Discord RPC connection...');
            this.connect();
        }, 10000);
    }

    setActivity(data) {
        if (!this.client?.user) return;

        this.client.user.setActivity({
            ...data,
            type: ActivityType.Listening,
            instance: false,
        }).catch((err) => this.log(`setActivity error: ${err.message}`));
    }

    setMusicActivity(data) {
        // Skip if no song name (page not loaded yet)
        if (!data.name) return;

        if (!this.oldMusicData) {
            this.oldMusicData = data;
            return this.setActivity({ name: 'Youtube Music', details: 'Youtube Music' });
        }

        const buttons = [
            { label: '🎵 Youtube Music\'te Dinle', url: data.songUrl || 'https://music.youtube.com', pausedSee: false },
            { label: '💖 cihatksm.com', url: 'https://cihatksm.com', pausedSee: true }
        ];

        const object = {
            name: data.name,
            details: data.name,
            state: data.artists,
            largeImageKey: data.imageUrl,
            startTimestamp: Date.now() - (Number(data.times.musicNow) * 1000),
            endTimestamp: Date.now() + (Number(data.times.musicMax) * 1000) - (Number(data.times.musicNow) * 1000),
            buttons: buttons.map(btn => ({ label: btn.label, url: btn.url }))
        };

        const isEqualDetails = this.oldMusicData?.name == data.name && this.oldMusicData?.artists == data.artists;

        if (isEqualDetails) {
            const isPaused = Number(this.oldMusicData.times.musicNow) == Number(data.times.musicNow);

            if (isPaused) {
                this.pauseChecker = this.pauseChecker + 1;
                if (this.pauseChecker == 2) {
                    this.log('Music Paused');
                    const pauseButtons = buttons.filter(btn => btn.pausedSee).map(btn => ({ label: btn.label, url: btn.url }));
                    return this.setActivity({ name: data.name, details: data.name, state: data.artists, largeImageKey: data.imageUrl, buttons: pauseButtons });
                }
                return;
            }

            this.log('Music Playing');
            this.oldMusicData = data;
            this.pauseChecker = 0;
            return this.setActivity(object);
        } else {
            this.log('Music Changed');
            this.oldMusicData = data;
            return this.setActivity(object);
        }
    }

    log(content) {
        return this.isDev ? console.log('</> '.green, content) : null;
    }

    disconnect() {
        if (this.retryTimer) {
            clearTimeout(this.retryTimer);
            this.retryTimer = null;
        }
        if (this.client) {
            this.client.destroy();
            this.client = null;
        }
        this.isConnected = false;
    }
}

export default DiscordRPCManager;