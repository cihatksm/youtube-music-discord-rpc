const { ipcRenderer } = require('electron')

window.addEventListener('DOMContentLoaded', () => {
    // Media Control Function for MediaSession
    const controlMusic = (action) => {
        switch (action) {
            case 'play':
            case 'pause':
            case 'play-pause':
                document.querySelector('#play-pause-button')?.click();
                break;
            case 'next':
                document.querySelector('.next-button')?.click();
                break;
            case 'previous':
                document.querySelector('.previous-button')?.click();
                break;
        }
    };

    function getMusicDetails() {
        const musicBar = document.getElementsByTagName('ytmusic-player-bar')[0];
        if (!musicBar) return null;

        const progressBarAttr = (x) => musicBar.querySelector('tp-yt-paper-slider[id="progress-bar"]')?.attributes[x]?.value;
        
        const findImageSrc = () => {
            let img = musicBar.querySelector('yt-img-shadow#thumbnail img') || 
                      musicBar.querySelector('#song-image img') || 
                      musicBar.querySelector('.thumbnail img') || 
                      musicBar.querySelector('img.image') || 
                      musicBar.querySelector('yt-img-shadow img') || 
                      musicBar.querySelector('img');
            return img?.src || '';
        };

        // More specific selectors for the actual song info
        const contentInfo = musicBar.querySelector('.content-info-wrapper');
        const name = contentInfo?.querySelector('.title')?.innerText || '';
        let artists = contentInfo?.querySelector('.byline')?.innerText || '';
        
        // Clean up artists: Remove view count, year or album info after the dot
        if (artists.includes('•')) {
            artists = artists.split('•')[0].trim();
        }
        
        const imageUrl = findImageSrc();

        const musicDetails = {
            name: name,
            artists: artists,
            imageUrl: imageUrl,
            songUrl: window.location.href,
            times: {
                musicMin: progressBarAttr('aria-valuemin') || 0,
                musicMax: progressBarAttr('aria-valuemax') || 0,
                musicNow: progressBarAttr('aria-valuenow') || 0
            }
        };

        // Windows SMTC Integration
        if ('mediaSession' in navigator && name) {
            navigator.mediaSession.metadata = new MediaMetadata({
                title: name,
                artist: artists,
                artwork: imageUrl ? [{ src: imageUrl }] : []
            });

            // Action Handlers for Windows Media Controls
            navigator.mediaSession.setActionHandler('play', () => controlMusic('play'));
            navigator.mediaSession.setActionHandler('pause', () => controlMusic('pause'));
            navigator.mediaSession.setActionHandler('previoustrack', () => controlMusic('previous'));
            navigator.mediaSession.setActionHandler('nexttrack', () => controlMusic('next'));

            const playButton = musicBar.querySelector('#play-pause-button');
            const isPlayingStr = playButton?.getAttribute('aria-label') || '';
            const isPlaying = isPlayingStr.toLowerCase().includes('pause') || isPlayingStr.toLowerCase().includes('duraklat');
            
            navigator.mediaSession.playbackState = isPlaying ? 'playing' : 'paused';
        }

        return musicDetails;
    }

    setInterval(() => {
        try {
            const details = getMusicDetails();
            if (details) ipcRenderer.send('music', details);
        } catch (err) {
            // Silently fail to keep interval running
        }
    }, 1000);
});