import { ActivityType } from 'discord-api-types/v10';
import { Client } from '@xhayper/discord-rpc';

class DiscordRPCManager {
    constructor(clientId, isDev = false) {
        this.clientId = clientId;
        this.isDev = isDev;
        this.client = null;
        this.oldMusicData = null;
        this.pauseChecker = 0;
    }

    connect() {
        this.client = new Client({ clientId: this.clientId });
        return this.client.login()
            .then(() => this.log('Discord RPC Connected'))
            .catch(console.error);
    }

    setActivity(data) {
        if (!this.client?.user) return;

        this.client.user?.setActivity({
            ...data,
            type: ActivityType.Listening,
            instance: false,
        });
    }

    setMusicActivity(data) {
        if (!this.oldMusicData) {
            this.oldMusicData = data;
            return this.setActivity({ details: 'Youtube Music' });
        }

        const object = {
            details: data.name,
            state: data.artists,
            largeImageKey: data.imageUrl,
            startTimestamp: Date.now() - (Number(data.times.musicNow) * 1000),
            endTimestamp: Date.now() + (Number(data.times.musicMax) * 1000) - (Number(data.times.musicNow) * 1000)
        };

        const isEqualDetails = this.oldMusicData?.name == data.name && this.oldMusicData?.artists == data.artists;

        if (isEqualDetails) {
            const isPaused = Number(this.oldMusicData.times.musicNow) == Number(data.times.musicNow);

            if (isPaused) {
                this.pauseChecker = this.pauseChecker + 1;
                if (this.pauseChecker == 2) {
                    this.log('Music Paused');
                    return this.setActivity({ details: 'Youtube Music' });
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
        if (this.client) {
            this.client.destroy();
            this.client = null;
        }
    }
}

export default DiscordRPCManager;