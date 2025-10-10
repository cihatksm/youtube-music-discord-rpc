class MusicManager {
    constructor(discordRPC, widgetManager) {
        this.discordRPC = discordRPC;
        this.widgetManager = widgetManager;
        this.currentMusicData = null;
    }

    updateMusicData(data) {
        // Store current music data
        this.currentMusicData = data;

        // Update Discord RPC
        if (this.discordRPC) {
            this.discordRPC.setMusicActivity(data);
        }

        // Update widget
        if (this.widgetManager) {
            this.widgetManager.updateMusicData(data);
        }
    }

    getCurrentMusicData() {
        return this.currentMusicData;
    }
}

export default MusicManager;