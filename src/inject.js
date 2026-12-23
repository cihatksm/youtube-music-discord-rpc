// Injected by the Rust host application into the YouTube Music webview.
// Communicates scraped player state to the host via wry's IPC bridge.

window.addEventListener('DOMContentLoaded', () => {
    const postToHost = (payload) => {
        try {
            if (window.ipc && typeof window.ipc.postMessage === 'function') {
                window.ipc.postMessage(JSON.stringify(payload));
            }
        } catch (e) {
            // ignore IPC failures
        }
    };
    // Media Control Function for MediaSession
    const controlMusic = (action) => {
        switch (action) {
            case 'play':
            case 'pause':
            case 'play-pause':
                (document.querySelector('#play-pause-button') || document.querySelector('#play-pause-button-mweb') || document.querySelector('.play-pause-button'))?.click();
                break;
            case 'next':
                (document.querySelector('.next-button') || document.querySelector('.next-button.style-scope'))?.click();
                break;
            case 'previous':
                (document.querySelector('.previous-button') || document.querySelector('.previous-button.style-scope'))?.click();
                break;
        }
    };

    const getMainMediaElement = () => {
        try {
            return document.querySelector('video.html5-main-video') ||
                document.querySelector('#movie_player video') ||
                document.querySelector('video') ||
                document.querySelector('audio') || null;
        } catch (e) {
            return null;
        }
    };

    // Never write navigator.mediaSession metadata/state: the site owns it. Read the
    // player's own API as the primary source; DOM scraping is only a fallback.
    const getPlayerApi = () => {
        try {
            return document.querySelector('#movie_player');
        } catch (e) {
            return null;
        }
    };

    const cleanApiText = (value) => (value || '').replace(/\s+/g, ' ').trim();

    const readPlayerApiDetails = () => {
        try {
            const api = getPlayerApi();
            if (!api || typeof api.getPlayerResponse !== 'function') return null;
            const response = api.getPlayerResponse();
            const vd = response && response.videoDetails;
            if (!vd || !vd.videoId) return null;
            const title = cleanApiText(vd.title);
            if (!title) return null;
            const thumbs = vd.thumbnail && vd.thumbnail.thumbnails;
            const artwork = Array.isArray(thumbs) && thumbs.length
                ? (thumbs[thumbs.length - 1] && thumbs[thumbs.length - 1].url) || ''
                : '';
            return {
                name: title,
                artists: cleanApiText(vd.author),
                imageUrl: artwork,
                songUrl: 'https://music.youtube.com/watch?v=' + vd.videoId,
                duration: Number(vd.lengthSeconds) || 0
            };
        } catch (e) {
            return null;
        }
    };

    // Web Audio engine: 10-band EQ + preamp + volume boost + mono + normalization.
    const AUDIO_STORAGE_KEY = 'ytm_rpc_audio_v2';
    const EQ_BAND_DEFS = [
        { type: 'lowshelf', frequency: 31 },
        { type: 'peaking', frequency: 62, Q: 1.1 },
        { type: 'peaking', frequency: 125, Q: 1.1 },
        { type: 'peaking', frequency: 250, Q: 1.1 },
        { type: 'peaking', frequency: 500, Q: 1.1 },
        { type: 'peaking', frequency: 1000, Q: 1.1 },
        { type: 'peaking', frequency: 2000, Q: 1.1 },
        { type: 'peaking', frequency: 4000, Q: 1.1 },
        { type: 'peaking', frequency: 8000, Q: 1.1 },
        { type: 'highshelf', frequency: 16000 }
    ];
    const INITIAL_EQUALIZER = JSON.parse(atob('{{EQUALIZER_INITIAL_B64}}') || '{}');

    const clampNumber = (value, min, max, fallback) => {
        const n = Number(value);
        return Number.isFinite(n) ? Math.max(min, Math.min(max, n)) : fallback;
    };

    const dbToLinear = (db) => Math.pow(10, (Number(db) || 0) / 20);

    const sanitizeEqBands = (bands) => {
        const out = new Array(EQ_BAND_DEFS.length).fill(0);
        if (Array.isArray(bands)) {
            for (let i = 0; i < out.length; i++) {
                out[i] = clampNumber(bands[i], -12, 12, 0);
            }
        }
        return out;
    };

    const normalizeEqConfig = (cfg) => {
        if (!cfg || typeof cfg !== 'object') return null;
        return {
            enabled: !!cfg.enabled,
            preset: typeof cfg.preset === 'string' && cfg.preset ? cfg.preset : 'flat',
            bands: sanitizeEqBands(cfg.bands),
            preamp: clampNumber(cfg.preamp, -12, 12, 0),
            boost: clampNumber(cfg.boost, 1, 2, 1),
            mono: !!cfg.mono,
            normalization: !!cfg.normalization,
            session: typeof cfg.session === 'string' ? cfg.session : null
        };
    };

    const readStoredEq = () => {
        try {
            const raw = localStorage.getItem(AUDIO_STORAGE_KEY);
            if (raw) return normalizeEqConfig(JSON.parse(raw));
        } catch (e) {
            // ignore storage errors
        }
        return null;
    };

    const audioState = {
        enabled: false,
        preset: 'flat',
        bands: new Array(EQ_BAND_DEFS.length).fill(0),
        preamp: 0,
        boost: 1,
        mono: false,
        normalization: false,
        ctx: null,
        filters: [],
        preampGain: null,
        boostGain: null,
        analyser: null,
        analyserBuf: null,
        normalizerGain: null,
        limiter: null,
        sources: new WeakMap(),
        source: null,
        mediaEl: null,
        failed: false,
        normalizerTimer: null
    };

    const applyAudioConfigToState = (normalized) => {
        audioState.enabled = normalized.enabled;
        audioState.preset = normalized.preset;
        audioState.bands = normalized.bands.slice();
        audioState.preamp = normalized.preamp;
        audioState.boost = normalized.boost;
        audioState.mono = normalized.mono;
        audioState.normalization = normalized.normalization;
    };

    const initialFromRust = normalizeEqConfig(INITIAL_EQUALIZER);
    const storedEq = readStoredEq();
    const eqSession = (initialFromRust && initialFromRust.session) || 'local';
    const sameSession = !!(
        storedEq &&
        initialFromRust &&
        storedEq.session &&
        storedEq.session === initialFromRust.session
    );
    const initialEq = sameSession ? storedEq : initialFromRust;
    if (initialEq) applyAudioConfigToState(initialEq);

    const audioNeedsGraph = () => {
        return audioState.enabled || audioState.boost > 1.001 || audioState.mono || audioState.normalization;
    };

    const applyAudioGains = () => {
        if (!audioState.ctx) return;
        const now = audioState.ctx.currentTime;
        for (let i = 0; i < audioState.filters.length; i++) {
            const gain = audioState.enabled ? (audioState.bands[i] || 0) : 0;
            try {
                audioState.filters[i].gain.setTargetAtTime(gain, now, 0.02);
            } catch (e) {
                audioState.filters[i].gain.value = gain;
            }
        }
        try {
            audioState.preampGain.gain.setTargetAtTime(
                audioState.enabled ? dbToLinear(audioState.preamp) : 1,
                now,
                0.02
            );
            audioState.boostGain.gain.setTargetAtTime(
                Math.max(1, audioState.boost),
                now,
                0.02
            );
            const stereoGain = audioState.mono ? 0 : 1;
            const monoGain = audioState.mono ? 0.5 : 0;
            audioState.stereoL.gain.setTargetAtTime(stereoGain, now, 0.02);
            audioState.stereoR.gain.setTargetAtTime(stereoGain, now, 0.02);
            audioState.monoL.gain.setTargetAtTime(monoGain, now, 0.02);
            audioState.monoR.gain.setTargetAtTime(monoGain, now, 0.02);
            if (!audioState.normalization && audioState.normalizerGain) {
                audioState.normalizerGain.gain.setTargetAtTime(1, now, 0.08);
            }
        } catch (e) {
            // ignore
        }
    };

    const updateNormalizer = () => {
        if (!audioState.ctx || !audioState.analyser || !audioState.normalizerGain) return;
        if (!audioState.normalization) return;
        try {
            const buf = audioState.analyserBuf;
            audioState.analyser.getFloatTimeDomainData(buf);
            let sum = 0;
            for (let i = 0; i < buf.length; i++) sum += buf[i] * buf[i];
            const rms = Math.sqrt(sum / buf.length);
            const now = audioState.ctx.currentTime;
            let desired = 1;
            if (rms > 0.0008) {
                desired = clampNumber(0.13 / rms, 0.35, 1.9, 1);
            }
            const current = audioState.normalizerGain.gain.value || 1;
            const next = current + (desired - current) * 0.16;
            audioState.normalizerGain.gain.setTargetAtTime(next, now, 0.12);
        } catch (e) {
            // ignore analyser errors
        }
    };

    const createAudioGraph = () => {
        const Ctx = window.AudioContext || window.webkitAudioContext;
        if (!Ctx) {
            audioState.failed = true;
            return false;
        }
        try {
            const ctx = new Ctx();
            audioState.ctx = ctx;

            const filters = EQ_BAND_DEFS.map((def) => {
                const filter = ctx.createBiquadFilter();
                filter.type = def.type;
                filter.frequency.value = def.frequency;
                if (def.Q) filter.Q.value = def.Q;
                filter.gain.value = 0;
                return filter;
            });
            for (let i = 0; i < filters.length - 1; i++) filters[i].connect(filters[i + 1]);
            audioState.filters = filters;

            const preampGain = ctx.createGain();
            const boostGain = ctx.createGain();
            const normalizerGain = ctx.createGain();
            const analyser = ctx.createAnalyser();
            analyser.fftSize = 2048;
            analyser.smoothingTimeConstant = 0.4;

            const splitter = ctx.createChannelSplitter(2);
            const merger = ctx.createChannelMerger(2);
            const stereoL = ctx.createGain();
            const stereoR = ctx.createGain();
            const monoL = ctx.createGain();
            const monoR = ctx.createGain();
            stereoL.gain.value = 1;
            stereoR.gain.value = 1;
            monoL.gain.value = 0;
            monoR.gain.value = 0;

            const limiter = ctx.createDynamicsCompressor();
            limiter.threshold.value = -1;
            limiter.knee.value = 0;
            limiter.ratio.value = 20;
            limiter.attack.value = 0.003;
            limiter.release.value = 0.25;

            filters[filters.length - 1].connect(preampGain);
            preampGain.connect(boostGain);
            boostGain.connect(normalizerGain);
            boostGain.connect(analyser);
            normalizerGain.connect(splitter);

            splitter.connect(stereoL, 0);
            splitter.connect(stereoR, 1);
            splitter.connect(monoL, 0);
            splitter.connect(monoR, 1);

            stereoL.connect(merger, 0, 0);
            stereoR.connect(merger, 0, 1);
            monoL.connect(merger, 0, 0);
            monoL.connect(merger, 0, 1);
            monoR.connect(merger, 0, 0);
            monoR.connect(merger, 0, 1);

            merger.connect(limiter);
            limiter.connect(ctx.destination);

            audioState.preampGain = preampGain;
            audioState.boostGain = boostGain;
            audioState.normalizerGain = normalizerGain;
            audioState.analyser = analyser;
            audioState.analyserBuf = new Float32Array(analyser.fftSize);
            audioState.limiter = limiter;
            audioState.stereoL = stereoL;
            audioState.stereoR = stereoR;
            audioState.monoL = monoL;
            audioState.monoR = monoR;
            audioState.normalizerTimer = setInterval(updateNormalizer, 120);
            return true;
        } catch (e) {
            audioState.failed = true;
            return false;
        }
    };

    const ensureAudioGraph = () => {
        if (!audioNeedsGraph() || audioState.failed) return;
        const mediaEl = getMainMediaElement();
        if (!mediaEl) return;

        if (!audioState.ctx && !createAudioGraph()) return;

        if (audioState.mediaEl !== mediaEl) {
            let source = audioState.sources.get(mediaEl);
            if (!source) {
                try {
                    source = audioState.ctx.createMediaElementSource(mediaEl);
                    audioState.sources.set(mediaEl, source);
                } catch (e) {
                    return;
                }
            }
            try {
                if (audioState.source) audioState.source.disconnect();
            } catch (e) {
                // ignore
            }
            try {
                source.connect(audioState.filters[0]);
            } catch (e) {
                return;
            }
            audioState.source = source;
            audioState.mediaEl = mediaEl;
            mediaEl.addEventListener('play', () => {
                if (audioNeedsGraph()) ensureAudioGraph();
            });
        }

        try {
            if (audioState.ctx.state === 'suspended') {
                audioState.ctx.resume().catch(() => {});
            }
        } catch (e) {
            // ignore
        }
        applyAudioGains();
    };

    window.applyEqualizer = function (cfg) {
        const normalized = normalizeEqConfig(cfg);
        if (!normalized) return;
        normalized.session = eqSession;
        try {
            localStorage.setItem(AUDIO_STORAGE_KEY, JSON.stringify(normalized));
        } catch (e) {
            // ignore storage errors
        }
        applyAudioConfigToState(normalized);
        if (audioNeedsGraph()) {
            ensureAudioGraph();
        } else if (audioState.ctx) {
            applyAudioGains();
            try {
                if (audioState.ctx.state === 'suspended') {
                    audioState.ctx.resume().catch(() => {});
                }
            } catch (e) {
                // ignore
            }
        }
    };

    function getMusicDetails() {
        const musicBar = document.getElementsByTagName('ytmusic-player-bar')[0];
        if (!musicBar) {
            return null;
        }

        // An ended media element means there is no playing track, even while YouTube Music
        // still leaves the finished track's title in the player bar.
        const currentMedia = getMainMediaElement();
        if (currentMedia && currentMedia.ended) {
            return null;
        }

        const apiDetails = readPlayerApiDetails();

        // Helper: try multiple selectors and return first match
        const qFirst = (selectors, root = musicBar) => {
            for (const sel of selectors) {
                try {
                    const el = root.querySelector(sel);
                    if (el) return el;
                } catch (e) {
                    // ignore invalid selector
                }
            }
            return null;
        };

        // Progress slider (desktop and mweb use same id but may move in DOM)
        const progressSlider = qFirst(['tp-yt-paper-slider#progress-bar', 'tp-yt-paper-slider[id="progress-bar"]', '#progress-bar', 'tp-yt-paper-slider']) || document.querySelector('tp-yt-paper-slider#progress-bar');

        const progressBarAttr = (x) => progressSlider?.getAttribute(x) || progressSlider?.attributes?.[x]?.value || null;

        // Image lookup with several fallbacks (desktop / mweb)
        const findImageSrc = () => {
            const imgSelectors = [
                'yt-img-shadow#thumbnail img',
                '#song-image img',
                '.mweb-thumbnail-image-wrapper img.thumbnail',
                '.thumbnail img',
                '.thumbnail-image-wrapper img',
                '.thumbnail-image-wrapper',
                '.thumbnail-image',
                '.thumbnail',
                '.thumbnail-image-wrapper img',
                '.thumbnail-image img',
                'img.image',
                'yt-img-shadow img',
                'img'
            ];

            const candidates = [];
            for (const sel of imgSelectors) {
                try {
                    const el = musicBar.querySelector(sel) || document.querySelector(sel);
                    if (el) candidates.push(el);
                } catch (e) {
                    // ignore invalid selector
                }
            }

            // also include some wrapper fallbacks
            if (!candidates.length) {
                const wrappers = musicBar.querySelectorAll('.thumbnail-image-wrapper, .mweb-thumbnail-image-wrapper, .thumbnail-wrapper, .thumbnail-image, .image');
                for (const w of wrappers) candidates.push(w);
            }

            const tryImg = (img) => {
                if (!img) return '';
                const src = img.currentSrc || img.src || img.getAttribute && (img.getAttribute('src') || img.getAttribute('data-src') || img.getAttribute('data-thumb') || img.getAttribute('data-thumbnail') || img.getAttribute('data-srcset')) || '';
                if (src) return src;
                const srcset = img.getAttribute && img.getAttribute('srcset');
                if (srcset) {
                    const first = srcset.split(',')[0].trim().split(' ')[0];
                    if (first) return first;
                }
                return '';
            };

            for (const el of candidates) {
                if (!el) continue;
                // If element is img
                if (el.tagName && el.tagName.toLowerCase() === 'img') {
                    const v = tryImg(el);
                    if (v) return v;
                }

                // If element contains an img
                const imgDesc = el.querySelector && el.querySelector('img');
                if (imgDesc) {
                    const v = tryImg(imgDesc);
                    if (v) return v;
                }

                // Check style background-image
                try {
                    const bg = (el.style && el.style.backgroundImage) || (window.getComputedStyle && window.getComputedStyle(el).backgroundImage) || '';
                    if (bg && bg !== 'none') {
                        const m = bg.match(/url\(["']?(.*?)["']?\)/);
                        if (m && m[1]) return m[1];
                    }
                } catch (e) {
                    // ignore
                }

                // Data attributes on wrapper
                const dataSrc = el.getAttribute && (el.getAttribute('data-src') || el.getAttribute('data-thumbnail') || el.getAttribute('data-thumb') || el.getAttribute('data-image'));
                if (dataSrc) return dataSrc;
            }

            // meta og:image or link image_src (never read back navigator.mediaSession:
            // that metadata is written from the DOM here, so it would be stale on track change)
            const meta = document.querySelector('meta[property="og:image"], meta[name="og:image"], link[rel="image_src"]');
            if (meta) return meta.getAttribute('content') || meta.getAttribute('href') || '';

            return '';
        };

        // Collapse any whitespace/newlines (innerText can add line breaks around "&")
        const cleanText = (value) => (value || '').replace(/\s+/g, ' ').trim();

        // Title / artist fallbacks (player API wins; DOM is stale sometimes)
        const nameEl = qFirst(['.content-info-wrapper .title', '.middle-controls .title', '.title', 'yt-formatted-string.title', '.content-info-wrapper yt-formatted-string.title']);
        const name = (apiDetails && apiDetails.name) || cleanText(nameEl?.textContent || nameEl?.innerText) || '';

        let artists = '';
        const artistsEl = qFirst(['.content-info-wrapper .byline', '.byline', '.byline-wrapper .subtitle .byline', '.byline-wrapper', '.content-info-wrapper .subtitle .byline']);
        artists = cleanText(artistsEl?.textContent || artistsEl?.innerText) || '';
        if (!artists) {
            artists = cleanText(musicBar.querySelector('.subtitle')?.textContent || musicBar.querySelector('.subtitle')?.innerText) || '';
        }
        if (artists.includes('•')) artists = cleanText(artists.split('•')[0]);
        if (apiDetails && apiDetails.artists) artists = apiDetails.artists;

        const imageUrl = (apiDetails && apiDetails.imageUrl) || findImageSrc();

        // Times: the HTML5 media element is the source of truth.
        // Never mix DOM slider/time-info values with a media element that is still loading,
        // because during playlist auto-advance those values can still belong to the previous track.
        let musicMin = 0;
        let musicMax = 0;
        let musicNow = 0;

        const media = getMainMediaElement();
        if (media) {
            const validCurrent = Number.isFinite(media.currentTime) && media.currentTime >= 0;
            const mediaReady = validCurrent && (media.readyState > 0 || media.currentTime > 0);
            if (mediaReady) {
                musicNow = Math.floor(media.currentTime);
                if (Number.isFinite(media.duration) && media.duration > 0) {
                    musicMax = Math.round(media.duration);
                }
            }
        } else {
            // Fallback only when there is no media element on the page.
            musicMax = Number(progressBarAttr('aria-valuemax') || progressBarAttr('aria-max') || 0) || 0;
            musicNow = Number(progressBarAttr('aria-valuenow') || progressBarAttr('aria-now') || 0) || 0;
            const timeInfoText = musicBar.querySelector('.time-info')?.innerText || musicBar.querySelector('#hover-time-info')?.innerText || '';
            if ((!musicNow || musicNow <= 0 || !musicMax || musicMax <= 0) && timeInfoText && timeInfoText.includes('/')) {
                const [nowStr, totalStr] = timeInfoText.split('/').map(s => s.trim());
                const toSeconds = (str) => {
                    const parts = str.split(':').map(Number);
                    if (parts.length === 2) return parts[0] * 60 + (parts[1] || 0);
                    if (parts.length === 3) return parts[0] * 3600 + (parts[1] || 0) * 60 + (parts[2] || 0);
                    return Number(str) || 0;
                };
                const parsedNow = toSeconds(nowStr);
                const parsedMax = toSeconds(totalStr);
                if (Number.isFinite(parsedNow) && parsedNow >= 0) musicNow = parsedNow;
                if (Number.isFinite(parsedMax) && parsedMax > 0) musicMax = parsedMax;
            }
        }

        if (apiDetails && apiDetails.duration > 0) musicMax = Math.round(apiDetails.duration);

        if (!Number.isFinite(musicNow) || musicNow < 0) musicNow = 0;
        if (!Number.isFinite(musicMax) || musicMax < 0) musicMax = 0;
        musicNow = Math.floor(musicNow);
        if (musicMax > 0) musicMax = Math.round(musicMax);
        if (musicMax <= 0) {
            musicMax = 0;
            musicNow = 0;
        } else if (musicNow > musicMax) {
            musicNow = musicMax;
        }

        // Try to resolve a canonical song URL from the player DOM
        const findSongUrl = () => {
            if (apiDetails && apiDetails.songUrl) return apiDetails.songUrl;
            try {
                // Collect anchors from the player and the whole document (deduplicated)
                let anchors = [];
                try {
                    if (musicBar) anchors.push(...Array.from(musicBar.querySelectorAll('a[href]')));
                } catch (e) { }
                try {
                    anchors.push(...Array.from(document.querySelectorAll('a[href]')));
                } catch (e) { }

                const seen = new Set();
                const candidates = [];
                for (const a of anchors) {
                    try {
                        const href = a.getAttribute('href');
                        if (!href) continue;
                        const raw = href.toString();
                        if (raw.startsWith('javascript:') || raw === '#') continue;
                        if (seen.has(raw)) continue;
                        seen.add(raw);
                        candidates.push({ href: raw, el: a });
                    } catch (e) { }
                }

                const scoreCandidate = (c) => {
                    const h = (c.href || '').toString().toLowerCase();
                    let score = 0;
                    // Prefer anchors that are part of the player title/channel UI
                    try {
                        if (c.el && c.el.classList && (c.el.classList.contains('ytp-title-link') || c.el.classList.contains('ytp-title-channel') || c.el.classList.contains('ytmusic-player-bar__title'))) {
                            score += 10;
                        }
                    } catch (e) { }

                    if (h.includes('mpre')) score += 8;
                    if (h.includes('watch')) score += 7;
                    if (h.includes('v=')) score += 6;
                    if (h.includes('browse')) score += 5;
                    if (h.includes('/music') || h.includes('music.youtube')) score += 5;
                    if (h.includes('video')) score += 4;
                    if (h.includes('playlist')) score += 1;
                    if (h.includes('channel') || h.includes('user')) score -= 2;
                    return score;
                };

                let best = null;
                let bestScore = -Infinity;
                for (const c of candidates) {
                    try {
                        const s = scoreCandidate(c);
                        if (s > bestScore) {
                            bestScore = s;
                            best = c;
                        }
                    } catch (e) { }
                }

                if (best && best.href) {
                    try {
                        return new URL(best.href, window.location.origin).href;
                    } catch (e) {
                        return best.href;
                    }
                }

                // fallback: canonical link
                const canonical = document.querySelector('link[rel="canonical"]');
                if (canonical && canonical.href) return canonical.href;

                // fallback: meta og:url
                const og = document.querySelector('meta[property="og:url"], meta[name="og:url"]');
                if (og) return og.getAttribute('content') || '';

                return window.location.href;
            } catch (e) {
                return window.location.href;
            }
        };

        // Read shuffle and repeat state from the player bar (desktop + mweb fallbacks)
        const readPlaybackModes = () => {
            let shuffleOn = false;
            let repeatMode = 'NONE';
            try {
                const bar = musicBar || document.querySelector('ytmusic-player-bar');
                if (!bar) return { shuffleOn: false, repeatMode: 'NONE' };

                if (typeof bar.shuffleOn === 'boolean') {
                    shuffleOn = bar.shuffleOn;
                } else {
                    const shuffleBtn = bar.querySelector('.shuffle button') || bar.querySelector('.shuffle');
                    const pressed = (shuffleBtn?.getAttribute('aria-pressed') || '').toString().toLowerCase();
                    const cls = (shuffleBtn?.getAttribute('class') || '').toString().toLowerCase();
                    shuffleOn = pressed === 'true' || cls.includes('active');
                }

                if (typeof bar.repeatMode === 'string') {
                    const mode = bar.repeatMode.trim().toUpperCase();
                    if (mode === 'ONE' || mode === 'SINGLE') repeatMode = 'ONE';
                    else if (mode === 'ALL' || mode === 'LIST' || mode === 'PLAYLIST') repeatMode = 'ALL';
                    else repeatMode = 'NONE';
                } else {
                    const repeatEl = bar.querySelector('.repeat button') || bar.querySelector('.repeat');
                    const label = (
                        (repeatEl?.getAttribute('aria-label') || '') + ' ' +
                        (repeatEl?.getAttribute('title') || '') + ' ' +
                        (repeatEl?.textContent || '')
                    ).toLowerCase();
                    if (/one|single|bir şarkı|tek şarkı/.test(label)) repeatMode = 'ONE';
                    else if (/all|playlist|tümünü|liste/.test(label)) repeatMode = 'ALL';
                    else repeatMode = 'NONE';
                }
            } catch (e) {
                // ignore mode detection failures
            }
            return { shuffleOn, repeatMode };
        };

        // Read actual playback state from the HTML5 media element (language-independent)
        const readPlaybackState = () => {
            try {
                const media = getMainMediaElement();
                if (media) {
                    return !media.paused && !media.ended;
                }
            } catch (e) {
                // ignore
            }
            try {
                const api = getPlayerApi();
                if (api && typeof api.getPlayerState === 'function') {
                    const state = api.getPlayerState();
                    if (state === 1 || state === 3) return true;
                    if (state === 0 || state === 2) return false;
                }
            } catch (e) {
                // ignore
            }
            try {
                const state = navigator.mediaSession && navigator.mediaSession.playbackState;
                if (state === 'playing') return true;
                if (state === 'paused') return false;
            } catch (e) {
                // ignore
            }
            try {
                const playButton = (musicBar || document.querySelector('ytmusic-player-bar'))?.querySelector('#play-pause-button, #play-pause-button-mweb, .play-pause-button');
                const inner = playButton?.querySelector('button');
                const label = [
                    playButton?.getAttribute('title'),
                    playButton?.getAttribute('aria-label'),
                    inner?.getAttribute('aria-label')
                ].filter(Boolean).join(' ').toLowerCase();
                if (/pause|duraklat|pausa|pausieren|pauze|pausar|arrêt|arret/.test(label)) return true;
                if (playButton?.getAttribute('aria-pressed') === 'true' || playButton?.classList?.contains('playing')) return true;
            } catch (e) {
                // ignore
            }
            return false;
        };

        const playbackModes = readPlaybackModes();
        const isPlaying = readPlaybackState();

        const musicDetails = {
            name: name,
            artists: artists,
            imageUrl: imageUrl,
            songUrl: findSongUrl() || window.location.href,
            shuffleOn: playbackModes.shuffleOn,
            repeatMode: playbackModes.repeatMode,
            isPlaying: isPlaying,
            times: {
                musicMin: musicMin,
                musicMax: musicMax,
                musicNow: musicNow
            }
        };

        // Keep media-key handlers wired, but leave metadata/playbackState to the site itself.
        if ('mediaSession' in navigator) {
            try {
                navigator.mediaSession.setActionHandler('play', () => controlMusic('play'));
                navigator.mediaSession.setActionHandler('pause', () => controlMusic('pause'));
                navigator.mediaSession.setActionHandler('previoustrack', () => controlMusic('previous'));
                navigator.mediaSession.setActionHandler('nexttrack', () => controlMusic('next'));
            } catch (e) {
                // ignore
            }
        }

        return musicDetails;
    }

    // Deduplicated sender: only send when payload changes
    let lastSentHash = null;
    const hashDetails = (d) => {
        try {
            return [d?.name || '', d?.artists || '', d?.imageUrl || '', d?.songUrl || '', Number(d?.times?.musicNow) || 0, Number(d?.times?.musicMax) || 0, d?.shuffleOn ? '1' : '0', d?.repeatMode || 'NONE', d?.isPlaying ? '1' : '0'].join('|');
        } catch (e) {
            return JSON.stringify(d || {});
        }
    };

    const sendIfChanged = (details, force = false) => {
        if (!details || !details.name) return;
        const h = hashDetails(details);
        if (h === lastSentHash && !force) return;
        lastSentHash = h;
        postToHost(details);
    };

    // No playing track (paused-to-empty, track ended, player bar missing, or a non-music
    // page): tell the host explicitly so the old Discord presence and its timer are cleared.
    const sendNoTrack = () => {
        lastSentHash = null;
        postToHost({
            name: '',
            artists: '',
            imageUrl: '',
            songUrl: '',
            shuffleOn: false,
            repeatMode: 'NONE',
            isPlaying: false,
            times: { musicMin: 0, musicMax: 0, musicNow: 0 }
        });
    };

    const pushCurrentDetails = (force = false) => {
        const details = getMusicDetails();
        if (details && details.name) {
            sendIfChanged(details, force);
        } else if (force) {
            sendNoTrack();
        }
    };

    let attachedPlayerApi = null;
    const attachPlayerEvents = () => {
        try {
            const api = getPlayerApi();
            if (!api || api === attachedPlayerApi || typeof api.addEventListener !== 'function') return;
            attachedPlayerApi = api;
            const onChange = () => setTimeout(() => pushCurrentDetails(true), 120);
            api.addEventListener('videodatachange', onChange);
            api.addEventListener('onStateChange', onChange);
        } catch (e) {
            // ignore
        }
    };

    // Attach listeners to every HTML5 media element (video on desktop, audio on mweb).
    // New elements can appear after track changes or layout switches, so attach incrementally.
    const attachAudioListeners = () => {
        try {
            const mediaEls = Array.from(document.querySelectorAll('video, audio'));
            if (!mediaEls.length) return;

            const updateFromAudio = (force = false) => {
                pushCurrentDetails(force);
            };

            let attachedAny = false;
            for (const media of mediaEls) {
                if (!media || media._rpcAttached) continue;
                media._rpcAttached = true;
                attachedAny = true;

                const throttled = (() => {
                    let last = 0;
                    return (fn, min = 800) => {
                        const now = Date.now();
                        if (now - last > min) {
                            last = now;
                            fn();
                        }
                    };
                })();

                media.addEventListener('timeupdate', () => throttled(() => updateFromAudio(false), 800));
                media.addEventListener('play', () => {
                    setTimeout(() => updateFromAudio(true), 120);
                    if (audioNeedsGraph()) ensureAudioGraph();
                });
                media.addEventListener('playing', () => setTimeout(() => updateFromAudio(true), 120));
                media.addEventListener('pause', () => setTimeout(() => updateFromAudio(true), 120));
                media.addEventListener('ended', () => setTimeout(() => updateFromAudio(true), 120));
                media.addEventListener('seeked', () => updateFromAudio(true));
                media.addEventListener('durationchange', () => updateFromAudio(true));
                media.addEventListener('loadedmetadata', () => updateFromAudio(true));
                media.addEventListener('ratechange', () => updateFromAudio(true));
                media.addEventListener('emptied', () => updateFromAudio(true));
            }

            if (attachedAny) {
                updateFromAudio(false);
                if (audioNeedsGraph()) setTimeout(ensureAudioGraph, 80);
            }
        } catch (e) {
            // ignore
        }
    };

    // Observe ytmusic-player-bar for structural changes (layout switch between fullscreen/mweb)
    const observePlayerBar = () => {
        try {
            const waitAndObserve = () => {
                const bar = document.getElementsByTagName('ytmusic-player-bar')[0];
                if (!bar) return;

                const mo = new MutationObserver((mutations) => {
                    sendIfChanged(getMusicDetails());
                    // Also ensure audio/player listeners attached
                    attachAudioListeners();
                    attachPlayerEvents();
                });

                mo.observe(bar, { attributes: true, childList: true, subtree: true });

                // Also attach once at observe start
                sendIfChanged(getMusicDetails());

                attachAudioListeners();
                attachPlayerEvents();
            };

            // If bar not yet present, observe body for it
            if (!document.getElementsByTagName('ytmusic-player-bar')[0]) {
                const bodyObserver = new MutationObserver((mutations, obs) => {
                    if (document.getElementsByTagName('ytmusic-player-bar')[0]) {
                        obs.disconnect();
                        waitAndObserve();
                    }
                });
                bodyObserver.observe(document.body, { childList: true, subtree: true });
            } else {
                waitAndObserve();
            }
        } catch (e) {
            // ignore
        }
    };

    // Start observers and keep a light interval fallback (only sends on change)
    observePlayerBar();
    attachAudioListeners();
    attachPlayerEvents();

    const fallbackInterval = setInterval(() => {
        try {
            pushCurrentDetails(true);
            attachAudioListeners();
            attachPlayerEvents();
            if (audioNeedsGraph()) ensureAudioGraph();
        } catch (err) {
            // Silently fail to keep interval running
        }
    }, 1500);
    if (audioNeedsGraph()) ensureAudioGraph();
});
