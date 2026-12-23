import { test } from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import vm from 'node:vm';

const source = fs
  .readFileSync(new URL('../src/inject.js', import.meta.url), 'utf8')
  .replace('{{EQUALIZER_INITIAL_B64}}', Buffer.from('{}').toString('base64'));

function makeElement(tag, attrs = {}) {
  return {
    tagName: tag.toUpperCase(),
    textContent: '',
    innerText: '',
    src: '',
    currentSrc: '',
    style: {},
    classList: { contains: () => false },
    _attrs: { ...attrs },
    getAttribute(name) {
      return Object.prototype.hasOwnProperty.call(this._attrs, name)
        ? this._attrs[name]
        : null;
    },
    querySelector() {
      return null;
    },
    querySelectorAll() {
      return [];
    },
    addEventListener() {},
  };
}

function makeHarness(options = {}) {
  const playerApiMode = options.playerApiMode || 'full';
  const posted = [];
  const intervals = [];
  const media = {
    tagName: 'VIDEO',
    paused: false,
    ended: false,
    currentTime: 12.3,
    duration: 200,
    readyState: 4,
    _listeners: new Map(),
    addEventListener(event, fn) {
      const list = this._listeners.get(event) || [];
      list.push(fn);
      this._listeners.set(event, list);
    },
    getAttribute() {
      return null;
    },
    querySelector() {
      return null;
    },
  };
  const title = makeElement('yt-formatted-string');
  title.textContent = 'Song A';
  const byline = makeElement('yt-formatted-string');
  byline.textContent = 'Artist A • Album A • 2024';
  const img = makeElement('img');
  img.src = 'https://img.example/a.jpg';
  const songLink = makeElement('a', { href: 'watch?v=aaaaaaaaaaa' });
  songLink.classList = { contains: (name) => name === 'ytmusic-player-bar__title' };

  const musicBar = makeElement('ytmusic-player-bar');
  musicBar.shuffleOn = false;
  musicBar.repeatMode = 'NONE';
  musicBar.querySelectorAll = (selector) => {
    if (selector === 'a[href]') return [songLink];
    return [];
  };
  musicBar.querySelector = (selector) => {
    if (selector.includes('progress-bar')) return null;
    if (selector.includes('.title')) return title;
    if (selector.includes('.byline')) return byline;
    if (selector.includes('img')) return img;
    if (selector.includes('.time-info')) return null;
    return null;
  };

  const playerListeners = new Map();
  const playerApi = {
    response: null,
    getPlayerResponse() {
      return this.response;
    },
    addEventListener(event, fn) {
      const list = playerListeners.get(event) || [];
      list.push(fn);
      playerListeners.set(event, list);
    },
  };

  const document = {
    body: makeElement('body'),
    _barPresent: true,
    getElementsByTagName(tag) {
      if (tag === 'ytmusic-player-bar') return this._barPresent ? [musicBar] : [];
      return [];
    },
    querySelector(selector) {
      if (selector === 'video.html5-main-video' || selector === '#movie_player video' || selector === 'video') {
        return media;
      }
      if (selector === '#movie_player') {
        if (playerApiMode === 'missing') return null;
        if (playerApiMode === 'noresponse') return {};
        return playerApi;
      }
      if (selector === 'audio') return null;
      if (selector.includes('.title')) return title;
      if (selector.includes('.byline')) return byline;
      if (selector.includes('img')) return img;
      if (selector.includes('progress-bar')) return null;
      if (selector.includes('time-info')) return null;
      if (selector.includes('meta') || selector.includes('canonical')) return null;
      return null;
    },
    querySelectorAll(selector) {
      if (selector === 'a[href]') return [songLink];
      if (selector === 'video, audio') return [media];
      return [];
    },
  };

  class MediaMetadata {
    constructor(init) {
      Object.assign(this, init);
    }
  }
  const mediaSession = {
    metadata: null,
    playbackState: 'none',
    setActionHandler() {},
  };
  const navigator = { mediaSession };

  let domReady = null;
  const window = {
    ipc: { postMessage: (message) => posted.push(JSON.parse(message)) },
    addEventListener(event, fn) {
      if (event === 'DOMContentLoaded') domReady = fn;
    },
    location: {
      origin: 'https://music.youtube.com',
      href: 'https://music.youtube.com/',
    },
    getComputedStyle: () => ({ backgroundImage: 'none' }),
  };

  class MutationObserver {
    constructor(callback) {
      this.callback = callback;
    }
    observe() {}
    disconnect() {}
  }

  const sandbox = {
    window,
    document,
    navigator,
    localStorage: { getItem: () => null, setItem: () => {} },
    MediaMetadata,
    MutationObserver,
    URL,
    console,
    atob: globalThis.atob,
    setInterval: (fn, delay) => {
      intervals.push({ fn, delay });
      return intervals.length;
    },
    clearInterval: () => {},
    setTimeout: (fn) => {
      fn();
      return 0;
    },
    clearTimeout: () => {},
  };
  vm.createContext(sandbox);
  vm.runInContext(source, sandbox);
  assert.equal(typeof domReady, 'function', 'DOMContentLoaded listener registered');
  domReady();

  return {
    posted,
    document,
    media,
    title,
    byline,
    img,
    songLink,
    mediaSession,
    intervals,
    setPlayerResponse(videoDetails) {
      playerApi.response = videoDetails ? { videoDetails } : null;
    },
    firePlayerEvent(event, ...args) {
      for (const fn of playerListeners.get(event) || []) fn(event, ...args);
    },
    runFallback() {
      for (const entry of intervals) entry.fn();
    },
  };
}

test('fallback polling keeps presence sync within the two-second budget', () => {
  const h = makeHarness();
  assert.ok(h.intervals.length > 0, 'fallback interval registered');
  for (const entry of h.intervals) {
    assert.ok(Number.isFinite(entry.delay) && entry.delay > 0 && entry.delay <= 1500);
  }
});

test('playing track reports current metadata and playback position', () => {
  const h = makeHarness();
  const last = h.posted.at(-1);
  assert.ok(last, 'initial payload posted');
  assert.equal(last.name, 'Song A');
  assert.equal(last.artists, 'Artist A');
  assert.equal(last.imageUrl, 'https://img.example/a.jpg');
  assert.equal(last.isPlaying, true);
  assert.equal(last.times.musicNow, 12);
  assert.equal(last.times.musicMax, 200);
  assert.equal(last.songUrl, 'https://music.youtube.com/watch?v=aaaaaaaaaaa');
});

test('paused media is reported as not playing with unchanged position', () => {
  const h = makeHarness();
  h.media.paused = true;
  h.runFallback();
  const last = h.posted.at(-1);
  assert.equal(last.isPlaying, false);
  assert.equal(last.times.musicNow, 12);
});

test('track change posts the new track metadata', () => {
  const h = makeHarness();
  h.title.textContent = 'Song B';
  h.byline.textContent = 'Artist B • Album B • 2025';
  h.img.src = 'https://img.example/b.jpg';
  h.songLink._attrs.href = 'watch?v=bbbbbbbbbbb';
  h.media.currentTime = 0.4;
  h.media.duration = 190;
  h.runFallback();
  const last = h.posted.at(-1);
  assert.equal(last.name, 'Song B');
  assert.equal(last.artists, 'Artist B');
  assert.equal(last.imageUrl, 'https://img.example/b.jpg');
  assert.equal(last.songUrl, 'https://music.youtube.com/watch?v=bbbbbbbbbbb');
  assert.equal(last.times.musicNow, 0);
  assert.equal(last.times.musicMax, 190);
});

test('track change without cover does not keep the previous artwork', () => {
  const h = makeHarness();
  h.title.textContent = 'Song B';
  h.byline.textContent = 'Artist B';
  h.img.src = '';
  h.media.currentTime = 0.4;
  h.media.duration = 180;
  h.runFallback();
  const last = h.posted.at(-1);
  assert.equal(last.name, 'Song B');
  assert.equal(last.imageUrl, '', 'a new track without artwork must not inherit the old cover');
});

test('ended media with the title still in the player bar reports no-track', () => {
  const h = makeHarness();
  h.media.paused = true;
  h.media.ended = true;
  h.runFallback();
  const last = h.posted.at(-1);
  assert.equal(last.name, '', 'an ended track must clear the presence even if its title remains in the DOM');
});

test('player API metadata wins over a stale DOM title', () => {
  const h = makeHarness();
  h.title.textContent = 'Brau - Old Stale Title';
  h.byline.textContent = 'GAZ LIVE';
  h.img.src = 'https://img.example/old.jpg';
  h.setPlayerResponse({
    videoId: 'bbbbbbbbbbb',
    title: 'Daha Çok Var',
    author: 'Wegh',
    lengthSeconds: 164,
    thumbnail: { thumbnails: [{ url: 'https://img.example/new.jpg' }] },
  });
  h.runFallback();
  const last = h.posted.at(-1);
  assert.equal(last.name, 'Daha Çok Var');
  assert.equal(last.artists, 'Wegh');
  assert.equal(last.imageUrl, 'https://img.example/new.jpg');
  assert.equal(last.songUrl, 'https://music.youtube.com/watch?v=bbbbbbbbbbb');
  assert.equal(last.times.musicMax, 164);
});

test('videodatachange posts the new track immediately without waiting for polling', () => {
  const h = makeHarness();
  h.setPlayerResponse({
    videoId: 'aaaaaaaaaaa',
    title: 'Song A',
    author: 'Artist A',
    lengthSeconds: 200,
    thumbnail: { thumbnails: [{ url: 'https://img.example/a.jpg' }] },
  });
  h.title.textContent = 'Song B';
  h.byline.textContent = 'Artist B';
  h.setPlayerResponse({
    videoId: 'bbbbbbbbbbb',
    title: 'Song B',
    author: 'Artist B',
    lengthSeconds: 190,
    thumbnail: { thumbnails: [{ url: 'https://img.example/b.jpg' }] },
  });
  h.firePlayerEvent('videodatachange', 'dataupdated', { videoId: 'bbbbbbbbbbb' });
  const last = h.posted.at(-1);
  assert.equal(last.name, 'Song B');
  assert.equal(last.artists, 'Artist B');
});

test('DOM fallback still works when the player API is missing or incomplete', () => {
  for (const playerApiMode of ['missing', 'noresponse']) {
    const h = makeHarness({ playerApiMode });
    assert.equal(h.posted.at(-1).name, 'Song A');
    h.title.textContent = 'Song B';
    h.byline.textContent = 'Artist B • Album B';
    h.img.src = 'https://img.example/b.jpg';
    h.songLink._attrs.href = 'watch?v=bbbbbbbbbbb';
    h.media.currentTime = 0.4;
    h.media.duration = 190;
    h.runFallback();
    const last = h.posted.at(-1);
    assert.equal(last.name, 'Song B');
    assert.equal(last.artists, 'Artist B');
    assert.equal(last.imageUrl, 'https://img.example/b.jpg');
    assert.equal(last.songUrl, 'https://music.youtube.com/watch?v=bbbbbbbbbbb');
  }
});

test('missing DOM title never mixes stale media session metadata with new timing', () => {
  const h = makeHarness();
  h.title.textContent = '';
  h.byline.textContent = '';
  h.img.src = '';
  h.media.currentTime = 1.2;
  h.media.duration = 180;
  h.runFallback();
  const last = h.posted.at(-1);
  assert.equal(last.name, '', 'missing title is reported as no-track, not the previous track');
});

test('missing player bar reports a no-track signal instead of keeping the old track', () => {
  const h = makeHarness();
  h.document._barPresent = false;
  h.runFallback();
  const last = h.posted.at(-1);
  assert.equal(last.name, '', 'missing player bar clears the previous track');
});
