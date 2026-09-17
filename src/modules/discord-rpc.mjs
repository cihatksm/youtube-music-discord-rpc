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
        this.anchorStartTimestamp = null;
        this.anchorEndTimestamp = null;
        this._rpcCallCount = 0;
        this._rpcErrorCount = 0;
        this._rpcLogTimer = null;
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
        this._rpcCallCount++;

        this.client.user.setActivity({
            ...data,
            type: ActivityType.Listening,
            instance: false,
        }).catch((err) => {
            this._rpcErrorCount++;
            this.log(`setActivity REJECTED #${this._rpcErrorCount}: [${err.code}] ${err.message}`);
        });

        if (!this._rpcLogTimer) {
            this._rpcLogTimer = setInterval(() => {
                if (this._rpcCallCount > 0 || this._rpcErrorCount > 0) {
                    this.log(`[RPC Stats/60s] calls: ${this._rpcCallCount}, rejected: ${this._rpcErrorCount}`);
                    this._rpcCallCount = 0;
                    this._rpcErrorCount = 0;
                }
            }, 60000);
        }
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

        const oldName = normalize(this.oldMusicData?.name);
        const newName = normalize(data.name);
        const oldArtists = normalize(this.oldMusicData?.artists);
        const newArtists = normalize(data.artists);
        const isInitial = !this.oldMusicData;
        const trackChanged = isInitial || oldName !== newName || oldArtists !== newArtists;
        const maxChanged = !trackChanged && this.oldMusicData && this.anchorStartTimestamp && Number(this.oldMusicData.times.musicMax) !== Number(data.times.musicMax);

        if (trackChanged) {
            this.anchorStartTimestamp = Date.now() - (Number(data.times.musicNow) * 1000);
            this.anchorEndTimestamp = this.anchorStartTimestamp + (Number(data.times.musicMax) * 1000);
            this.pauseChecker = 0;
            this.log(`Anchor reset (${isInitial ? 'initial' : 'track changed'}): start=${this.anchorStartTimestamp}, duration=${data.times.musicMax}s`);
        } else if (maxChanged) {
            this.anchorEndTimestamp = this.anchorStartTimestamp + (Number(data.times.musicMax) * 1000);
            this.log(`Anchor end updated (duration changed): ${data.times.musicMax}s`);
        }

        const buildObject = () => ({
            name: data.name,
            details: data.name,
            state: data.artists,
            largeImageKey: data.imageUrl,
            startTimestamp: this.anchorStartTimestamp,
            endTimestamp: this.anchorEndTimestamp,
            buttons: buttons.map(btn => ({ label: btn.label, url: btn.url }))
        });

        // If this is the first music payload, set the actual track immediately
        if (isInitial) {
            this.log('Initial music payload, setting activity');
            this.oldMusicData = data;
            return this.setActivity(buildObject());
        }

        const isEqualDetails = oldName === newName && oldArtists === newArtists;

        if (isEqualDetails) {
            const isPaused = Number(this.oldMusicData.times.musicNow) === Number(data.times.musicNow);

            if (isPaused) {
                this.pauseChecker = this.pauseChecker + 1;
                if (this.pauseChecker === 2) {
                    this.log('Music Paused');
                    this.anchorStartTimestamp = null;
                    this.anchorEndTimestamp = null;
                    const pauseButtons = buttons.filter(btn => btn.pausedSee).map(btn => ({ label: btn.label, url: btn.url }));
                    return this.setActivity({ name: data.name, details: data.name, state: data.artists, largeImageKey: data.imageUrl, buttons: pauseButtons });
                }
                return;
            }

            if (!this.anchorStartTimestamp) {
                this.anchorStartTimestamp = Date.now() - (Number(data.times.musicNow) * 1000);
                this.anchorEndTimestamp = this.anchorStartTimestamp + (Number(data.times.musicMax) * 1000);
                this.log(`Anchor computed (resume): start=${this.anchorStartTimestamp}, duration=${data.times.musicMax}s`);
            }

            this.log('Music Playing');
            this.oldMusicData = data;
            this.pauseChecker = 0;
            return this.setActivity(buildObject());
        }

        this.log('Music Changed');
        this.oldMusicData = data;
        this.pauseChecker = 0;
        return this.setActivity(buildObject());
    }

    log(content) {
        return this.isDev ? console.log('</> '.green, content) : null;
    }

    disconnect() {
        if (this._rpcLogTimer) {
            clearInterval(this._rpcLogTimer);
            this._rpcLogTimer = null;
        }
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