class MusicManager {
    constructor(discordRPC, windowManager) {
        this.discordRPC = discordRPC;
        this.windowManager = windowManager;
        this.currentMusicData = null;
    }

    updateMusicData(data) {
        // Determine paused state by comparing with previous music time
        let isPaused = false;
        if (this.currentMusicData) {
            const sameTrack = this.currentMusicData.name === data.name && this.currentMusicData.artists === data.artists;
            if (sameTrack && Number(this.currentMusicData.times.musicNow) === Number(data.times.musicNow)) {
                isPaused = true;
            }
        }

        // Attach computed paused state to the data object
        data.isPaused = isPaused;

        // Store current music data
        this.currentMusicData = data;

        // Update Discord RPC
        if (this.discordRPC) {
            this.discordRPC.setMusicActivity(data);
        }

        // Update Windows thumbar buttons
        if (this.windowManager) {
            this.windowManager.updateThumbarButtons(!isPaused);
        }
    }

    getCurrentMusicData() {
        return this.currentMusicData;
    }
}

export default MusicManager;