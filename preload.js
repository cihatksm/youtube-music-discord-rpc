const { ipcRenderer } = require('electron')

window.addEventListener('DOMContentLoaded', () => {
    function getMusicDetails() {
        const musicBar = document.getElementsByTagName('ytmusic-player-bar')[0];
        const progressBarAttr = (x) => musicBar.querySelector('tp-yt-paper-slider[id="progress-bar"]')?.attributes[x]?.value;
        // Robust image selector: try multiple DOM locations observed in player markup
        const findImageSrc = () => {
            // Preferred: yt-img-shadow with id thumbnail
            let img = musicBar.querySelector('yt-img-shadow#thumbnail img');
            // Fallbacks: specific container, common class, any yt-img-shadow, then any img
            img = img || musicBar.querySelector('#song-image img');
            img = img || musicBar.querySelector('.thumbnail img');
            img = img || musicBar.querySelector('img.image');
            img = img || musicBar.querySelector('yt-img-shadow img');
            img = img || musicBar.querySelector('img');
            return img?.src || '';
        };

        const name = musicBar.querySelector('yt-formatted-string[class="title style-scope ytmusic-player-bar"]')?.innerText || '';
        const artists = musicBar.querySelector('yt-formatted-string[class="byline style-scope ytmusic-player-bar complex-string"]')?.querySelector('a')?.innerText || '';
        const imageUrl = findImageSrc();

        const musicDetails = {
            name: name,
            artists: artists,
            imageUrl: imageUrl,
            songUrl: window.location.href.includes('/watch') ? window.location.href : '',
            times: {
                musicMin: progressBarAttr('aria-valuemin'),
                musicMax: progressBarAttr('aria-valuemax'),
                musicNow: progressBarAttr('aria-valuenow')
            }
        };

        // Update Windows System Media Transport Controls (SMTC)
        if ('mediaSession' in navigator) {
            navigator.mediaSession.metadata = new MediaMetadata({
                title: name,
                artist: artists,
                artwork: imageUrl ? [{ src: imageUrl }] : []
            });

            // Check play button state for Windows SMTC
            const playButton = musicBar.querySelector('#play-pause-button');
            const isPlayingStr = playButton?.getAttribute('aria-label');
            // Check for localized 'Pause' or 'Duraklat'
            const isPlaying = isPlayingStr && (
                isPlayingStr.toLowerCase().includes('pause') || 
                isPlayingStr.toLowerCase().includes('duraklat')
            );
            
            navigator.mediaSession.playbackState = isPlaying ? 'playing' : 'paused';
        }

        return musicDetails;
    }

    setInterval(() => ipcRenderer.send('music', getMusicDetails()), 1000);
});