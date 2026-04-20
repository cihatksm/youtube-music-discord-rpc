import YouTubeSR from 'youtube-sr';
const YouTube = YouTubeSR.default || YouTubeSR;

class MusicManager {
    constructor(discordRPC, windowManager) {
        this.discordRPC = discordRPC;
        this.windowManager = windowManager;
        this.currentMusicData = null;
        this.thumbnailCache = new Map(); // Simple cache to avoid redundant searches
    }

    async updateMusicData(data) {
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

        // Fetch thumbnail if missing, invalid, or obviously a placeholder
        const hasValidImage = data.imageUrl && 
                             !data.imageUrl.includes('data:image') && 
                             !data.imageUrl.includes('empty') &&
                             (data.imageUrl.includes('http') || data.imageUrl.includes('https'));

        if (!hasValidImage) {
            const cacheKey = `${data.name}-${data.artists}`;
            
            // Try to resolve thumbnail from songUrl first (most accurate)
            let resolvedThumbnail = null;
            if (data.songUrl) {
                try {
                    const url = new URL(data.songUrl);
                    const videoId = url.searchParams.get('v') || url.pathname.split('/').pop();
                    if (videoId && videoId.length === 11) { // Basic check for YT video ID length
                        resolvedThumbnail = `https://img.youtube.com/vi/${videoId}/hqdefault.jpg`;
                    }
                } catch (e) {
                    // ignore URL parsing errors
                }
            }

            if (resolvedThumbnail) {
                data.imageUrl = resolvedThumbnail;
            } else if (this.thumbnailCache.has(cacheKey)) {
                data.imageUrl = this.thumbnailCache.get(cacheKey);
            } else {
                try {
                    // Fallback to youtube-sr search
                    const query = data.songUrl || `${data.name} ${data.artists} official audio`;
                    const results = await YouTube.search(query, { limit: 1, type: 'video' });
                    if (results && results.length > 0) {
                        const thumbnail = results[0].thumbnail?.url;
                        if (thumbnail) {
                            data.imageUrl = thumbnail;
                            this.thumbnailCache.set(cacheKey, thumbnail);
                        }
                    }
                } catch (error) {
                    console.error('[MusicManager] Failed to fetch thumbnail from youtube-sr:', error);
                }
            }
        }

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

