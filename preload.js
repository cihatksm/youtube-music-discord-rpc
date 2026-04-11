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

        const musicDetails = {
            name: musicBar.querySelector('yt-formatted-string[class="title style-scope ytmusic-player-bar"]')?.innerText || '',
            artists: musicBar.querySelector('yt-formatted-string[class="byline style-scope ytmusic-player-bar complex-string"]')?.querySelector('a')?.innerText || '',
            imageUrl: findImageSrc(),
            songUrl: window.location.href.includes('/watch') ? window.location.href : '',
            times: {
                musicMin: progressBarAttr('aria-valuemin'),
                musicMax: progressBarAttr('aria-valuemax'),
                musicNow: progressBarAttr('aria-valuenow')
            }
        };

        return musicDetails;
    }

    setInterval(() => ipcRenderer.send('music', getMusicDetails()), 1000);
});