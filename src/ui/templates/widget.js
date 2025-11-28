const { ipcRenderer } = require('electron');

function closeWidget() {
    ipcRenderer.send('close-widget');
}

function updateMusicInfo(data) {
    const container = document.getElementById('widget-content');

    const musicImageElement = container.querySelector('img[name="music-image"]');
    const musicTitleElement = container.querySelector('span[name="music-name"]');
    const musicArtistsElement = container.querySelector('span[name="music-artists"]');
    const musicProgressElement = container.querySelector('div[name="music-progress"]');
    const musicPlayElement = container.querySelector('button[name="music-play"]');
    const musicPauseElement = container.querySelector('button[name="music-pause"]');

    if (!data || Object.keys(data).length === 0) {
        // No music data; clear display
        if (musicImageElement) musicImageElement.style.display = 'none';
        if (musicTitleElement) musicTitleElement.innerText = '';
        if (musicArtistsElement) musicArtistsElement.innerText = '';
        if (musicProgressElement) musicProgressElement.style.width = '0%';
        if (musicPlayElement) musicPlayElement.style.display = 'none';
        if (musicPauseElement) musicPauseElement.style.display = 'none';
        return;
    }

    // Update music image
    if (musicImageElement) {
        musicImageElement.src = data.imageUrl || '';
        musicImageElement.style.display = data.imageUrl ? 'block' : 'none';
    }

    // Update music title
    if (musicTitleElement) {
        musicTitleElement.innerText = data.name || '';
        musicTitleElement.title = data.name || '';
    }

    // Update music artists
    if (musicArtistsElement) {
        musicArtistsElement.innerText = data.artists || '';
        musicArtistsElement.title = data.artists || '';
    }

    // Update music progress
    if (musicProgressElement) {
        const now = Number(data && data.times && data.times.musicNow ? data.times.musicNow : 0);
        const max = Number(data && data.times && data.times.musicMax ? data.times.musicMax : 1);
        const progress = (max > 0) ? (now / max) * 100 : 0;
        musicProgressElement.style.width = `${Math.max(0, Math.min(100, progress))}%`;
    }

    // Update play/pause buttons based on music state
    if (musicPlayElement && musicPauseElement) {
        const isPaused = data.isPaused || false;
        if (isPaused) {
            musicPlayElement.style.display = 'block';
            musicPauseElement.style.display = 'none';
        } else {
            musicPlayElement.style.display = 'none';
            musicPauseElement.style.display = 'block';
        }
    }
}

// Listen for music updates
ipcRenderer.on('music-update', (event, data) => {
    updateMusicInfo(data);
});

// Music control buttons
document.addEventListener('DOMContentLoaded', () => {
    const prevBtn = document.querySelector('button[name="music-previous"]');
    const playBtn = document.querySelector('button[name="music-play"]');
    const pauseBtn = document.querySelector('button[name="music-pause"]');
    const nextBtn = document.querySelector('button[name="music-next"]');

    if (prevBtn) {
        prevBtn.addEventListener('click', (e) => {
            e.stopPropagation();
            ipcRenderer.send('music-control', 'previous');
        });
    }

    const sendPlayPause = (e) => { e.stopPropagation(); ipcRenderer.send('music-control', 'play-pause'); };
    if (playBtn) playBtn.addEventListener('click', sendPlayPause);
    if (pauseBtn) pauseBtn.addEventListener('click', sendPlayPause);

    if (nextBtn) {
        nextBtn.addEventListener('click', (e) => {
            e.stopPropagation();
            ipcRenderer.send('music-control', 'next');
        });
    }
});

// Double click to restore main window
document.body.addEventListener('dblclick', (e) => {
    if (e.target.classList.contains('close-btn')) return;
    ipcRenderer.send('restore-main-window');
});

// Make widget draggable
let isDragging = false;
let startX, startY, startMouseX, startMouseY;

document.body.addEventListener('mousedown', (e) => {
    if (e.target.classList.contains('close-btn')) return;
    isDragging = true;
    startX = window.screenX;
    startY = window.screenY;
    startMouseX = e.screenX;
    startMouseY = e.screenY;
});

document.addEventListener('mousemove', (e) => {
    if (!isDragging) return;
    const newX = startX + (e.screenX - startMouseX);
    const newY = startY + (e.screenY - startMouseY);
    ipcRenderer.send('move-widget', { x: newX, y: newY });
});

document.addEventListener('mouseup', () => {
    isDragging = false;
});