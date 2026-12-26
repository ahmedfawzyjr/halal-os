'use strict';

class ABLoopState {
  constructor() {
    this.a = null;
    this.b = null;
    this.enabled = false;
  }
  setA(timeSec) {
    this.a = Math.max(0, Number(timeSec) || 0);
    if (this.b !== null && this.b <= this.a) this.b = null;
    this.enabled = this.a !== null && this.b !== null;
  }
  setB(timeSec) {
    const t = Math.max(0, Number(timeSec) || 0);
    if (this.a === null) this.a = 0;
    if (t > this.a) {
      this.b = t;
      this.enabled = true;
    }
  }
  clear() {
    this.a = null;
    this.b = null;
    this.enabled = false;
  }
  nextTime(currentSec) {
    if (this.enabled && this.a !== null && this.b !== null && currentSec >= this.b) {
      return this.a;
    }
    return null;
  }
}

function clampPlaybackRate(rate) {
  const n = Number(rate) || 1.0;
  return Math.max(0.5, Math.min(2.0, Math.round(n * 100) / 100));
}

if (typeof window !== 'undefined' && typeof document !== 'undefined') {
  const audio = document.getElementById('audioEl');
  const loop = new ABLoopState();
  const tracks = [];

  function updateLoopText() {
    const el = document.getElementById('loopStatus');
    el.textContent = loop.enabled
      ? `التكرار (A-B): مفعل من ${loop.a.toFixed(1)}ث إلى ${loop.b.toFixed(1)}ث`
      : `التكرار (A-B): غير مفعل${loop.a !== null ? ' (A=' + loop.a.toFixed(1) + 'ث)' : ''}`;
  }

  function renderPlaylist() {
    document.getElementById('playlist').innerHTML = tracks.map((t, idx) =>
      `<div class="playlist-item" role="button" tabindex="0" onclick="window.__playTrack(${idx})"><span>${t.name}</span><span>▶</span></div>`
    ).join('');
  }

  window.__playTrack = (idx) => {
    const t = tracks[idx];
    if (!t) return;
    audio.src = t.url;
    audio.play().catch(() => {});
    document.getElementById('nowPlaying').textContent = `جاري التشغيل: ${t.name}`;
  };

  document.getElementById('fileInput').addEventListener('change', (e) => {
    for (const file of e.target.files) {
      tracks.push({ name: file.name, url: URL.createObjectURL(file) });
    }
    renderPlaylist();
    if (tracks.length === e.target.files.length && tracks.length > 0) window.__playTrack(0);
  });

  document.getElementById('speedSel').addEventListener('change', (e) => {
    audio.playbackRate = clampPlaybackRate(e.target.value);
  });
  document.getElementById('markABtn').addEventListener('click', () => { loop.setA(audio.currentTime); updateLoopText(); });
  document.getElementById('markBBtn').addEventListener('click', () => { loop.setB(audio.currentTime); updateLoopText(); });
  document.getElementById('clearABBtn').addEventListener('click', () => { loop.clear(); updateLoopText(); });

  audio.addEventListener('timeupdate', () => {
    const jump = loop.nextTime(audio.currentTime);
    if (jump !== null) audio.currentTime = jump;
  });

  document.addEventListener('keydown', (e) => {
    if (['INPUT', 'SELECT'].includes(e.target.tagName)) return;
    if (e.code === 'Space') { e.preventDefault(); audio.paused ? audio.play().catch(() => {}) : audio.pause(); }
    else if (e.code === 'ArrowRight') audio.currentTime = Math.min(audio.duration || 0, audio.currentTime + 5);
    else if (e.code === 'ArrowLeft') audio.currentTime = Math.max(0, audio.currentTime - 5);
    else if (e.key.toLowerCase() === 'l') { loop.enabled = !loop.enabled && loop.a !== null && loop.b !== null; updateLoopText(); }
  });
}

if (typeof module !== 'undefined' && module.exports) {
  module.exports = { ABLoopState, clampPlaybackRate };
}
