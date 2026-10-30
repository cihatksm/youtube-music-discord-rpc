import { execFile } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { app } from 'electron';

const __filename = fileURLToPath(import.meta.url);
const __dirname = path.dirname(__filename);

// Playback status values from GlobalSystemMediaTransportControlsSessionPlaybackStatus
const STATUS_PLAYING = 4;
const STATUS_PAUSED = 5;

class SmtcManager {
    constructor(musicManager) {
        this.musicManager = musicManager;
        this.helperPath = this.resolveHelperPath();
        this.timer = null;
        this.urlData = { imageUrl: '', songUrl: '' };
        this.available = !!this.helperPath && fs.existsSync(this.helperPath);
    }

    resolveHelperPath() {
        if (app.isPackaged) {
            return path.join(process.resourcesPath, 'tools', 'smtc-helper.exe');
        }
        // dev: project root /tools
        return path.join(__dirname, '..', '..', 'tools', 'smtc-helper.exe');
    }

    setUrlData(data) {
        if (data) {
            if (data.imageUrl) this.urlData.imageUrl = data.imageUrl;
            if (data.songUrl) this.urlData.songUrl = data.songUrl;
        }
    }

    isAvailable() {
        return this.available;
    }

    pickSession(sessions) {
        if (!Array.isArray(sessions) || sessions.length === 0) return null;
        // Prefer sessions with a title
        const withTitle = sessions.filter(s => s && s.title);
        const pool = withTitle.length ? withTitle : sessions;
        // Prefer playing ones
        const playing = pool.filter(s => s.status === STATUS_PLAYING);
        const candidates = playing.length ? playing : pool;
        // Prefer our own app if possible
        const own = candidates.find(s => (s.aumid || '').toLowerCase().includes('youtube-music-discord-rpc'));
        if (own) return own;
        // Prefer browser sessions that look like YouTube Music
        const yt = candidates.find(s => {
            const a = (s.aumid || '').toLowerCase();
            const t = (s.title || '').toLowerCase();
            return a.includes('edge') || a.includes('chrome') || t.includes('youtube');
        });
        return yt || candidates[0];
    }

    poll() {
        if (!this.available) return;
        execFile(this.helperPath, { timeout: 8000, windowsHide: true }, (err, stdout) => {
            if (err) {
                // helper failed; mark unavailable to avoid spam? keep trying
                return;
            }
            let sessions;
            try {
                sessions = JSON.parse((stdout || '').trim());
            } catch (e) {
                return;
            }
            const s = this.pickSession(sessions);
            if (!s || !s.title) return;

            const isPaused = (s.status === STATUS_PAUSED);
            const data = {
                name: s.title,
                artists: s.artist || '',
                imageUrl: this.urlData.imageUrl || '',
                songUrl: this.urlData.songUrl || 'https://music.youtube.com',
                isPaused,
                times: {
                    musicMin: 0,
                    musicMax: Number(s.duration) || 0,
                    musicNow: Number(s.position) || 0,
                },
            };

            try {
                this.musicManager.updateMusicData(data);
            } catch (e) {
                console.error('[SmtcManager] updateMusicData failed:', e?.message || e);
            }
        });
    }

    start() {
        if (!this.available) {
            console.warn('[SmtcManager] helper not available, SMTC integration disabled');
            return;
        }
        this.poll();
        this.timer = setInterval(() => this.poll(), 2000);
    }

    stop() {
        if (this.timer) {
            clearInterval(this.timer);
            this.timer = null;
        }
    }
}

export default SmtcManager;