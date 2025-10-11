const { ipcRenderer } = require('electron');

function closeWidget() {
    ipcRenderer.send('close-widget');
}

function updateMusicInfo(data) {
    const container = document.getElementById('widget-content');

    if (!data || !data.name) {
        container.innerHTML = '<div class="no-music">No music playing</div>';
        return;
    }

    const progress = (Number(data.times.musicNow) / Number(data.times.musicMax)) * 100;

    container.innerHTML = `
        <div class="container">
            <img src="${data.imageUrl}" alt="Music" class="music-image" onerror="this.style.display='none'">
            <div class="music-info">
                <div class="music-title" title="${data.name}">${data.name}</div>
                <div class="music-artist" title="${data.artists}">${data.artists}</div>
                <div class="progress-container">
                    <div class="progress-bar" style="width: ${progress}%"></div>
                </div>
            </div>
        </div>
    `;
}

// Listen for music updates
ipcRenderer.on('music-update', (event, data) => {
    updateMusicInfo(data);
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