import { ActivityType } from 'discord-api-types/v10';
import { Client } from '@xhayper/discord-rpc';
import Store from 'electron-store';
import APP_CONFIG from '../utils/config.mjs';

const store = new Store();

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
        const normalize = (s) => (s || '').toString().trim().toLowerCase();

        const showAdButton = store.get('showAdButton', true);
        const showMusicButton = store.get('showMusicButton', true);
        const buttons = [];

        if (showMusicButton) {
            buttons.push({ label: '🎵 Youtube Music', url: data.songUrl || APP_CONFIG.music.url || 'https://music.youtube.com', pausedSee: false });
        }

        if (showAdButton) {
            buttons.push({ label: 'music 💖 cihatksm.com', url: 'https://cihatksm.com', pausedSee: true });
        }

        const object = {
            name: data.name,
            details: data.name,
            state: data.artists,
            largeImageKey: data.imageUrl,
            startTimestamp: Date.now() - (Number(data.times.musicNow) * 1000),
            endTimestamp: Date.now() + (Number(data.times.musicMax) * 1000) - (Number(data.times.musicNow) * 1000),
            buttons: buttons.map(btn => ({ label: btn.label, url: btn.url }))
        };

        // If this is the first music payload, set the actual track immediately
        if (!this.oldMusicData) {
            this.log('Initial music payload, setting activity');
            this.oldMusicData = data;
            return this.setActivity(object);
        }
        const oldName = normalize(this.oldMusicData?.name);
        const newName = normalize(data.name);
        const oldArtists = normalize(this.oldMusicData?.artists);
        const newArtists = normalize(data.artists);

        const isEqualDetails = oldName === newName && oldArtists === newArtists;

        if (isEqualDetails) {
            const isPaused = Number(this.oldMusicData.times.musicNow) === Number(data.times.musicNow);

            if (isPaused) {
                this.pauseChecker = this.pauseChecker + 1;
                if (this.pauseChecker === 2) {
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
        }

        this.log('Music Changed');
        this.oldMusicData = data;
        return this.setActivity(object);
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