// Finds names that do not exist and code that replaces itself. Run: npx eslint@9 .
const browser = ['window', 'document', 'navigator', 'localStorage', 'sessionStorage', 'fetch', 'AbortSignal', 'AbortController', 'setTimeout', 'clearTimeout',
  'setInterval', 'clearInterval', 'requestAnimationFrame', 'cancelAnimationFrame', 'getComputedStyle', 'innerWidth', 'innerHeight', 'devicePixelRatio', 'console', 'alert', 'confirm', 'prompt', 'location', 'indexedDB', 'RTCPeerConnection', 'CSS',
  'history', 'performance', 'crypto', 'caches', 'self', 'clients', 'URL', 'URLSearchParams', 'Blob', 'File', 'FileReader', 'FormData', 'Audio', 'AudioContext', 'Image', 'Event', 'CustomEvent',
  'MutationObserver', 'IntersectionObserver', 'ResizeObserver', 'Notification', 'MediaRecorder', 'WebSocket', 'EventSource', 'speechSynthesis', 'SpeechSynthesisUtterance', 'TextEncoder', 'TextDecoder',
  'Response', 'Request', 'Headers', 'btoa', 'atob', 'matchMedia', 'DeviceOrientationEvent', 'Node', 'HTMLElement', 'queueMicrotask', 'structuredClone', 'WebTransport', 'CompressionStream', 'DecompressionStream', 'EventTarget', 'screen', 'open', 'print'];
const node = ['require', 'module', 'process', '__dirname', '__filename', 'Buffer', 'exports', 'global', 'setImmediate'];
const names = (list) => Object.fromEntries(list.map((n) => [n, 'readonly']));
const rules = { 'no-undef': 'error', 'no-redeclare': ['error', { builtinGlobals: false }], 'no-dupe-keys': 'error', 'no-unreachable': 'error', 'no-const-assign': 'error', 'no-dupe-else-if': 'error', 'no-self-assign': 'error', 'no-func-assign': 'error' };
const script = (files, extra = []) => ({ files, languageOptions: { ecmaVersion: 2024, sourceType: 'script', globals: names([...browser, ...extra]) }, rules });

module.exports = [
  { ignores: ['dist/**', '**/target/**', 'src-tauri/**', 'node_modules/**'] },
  script(['app.js'], ['event', 'SURAH_DATA', 'loadQuranSurah', 'renderQuranVerses', 'renderHadith', 'renderStudy', 'access', 'notificationAllowed', 'setAccess', 'openNativeSettings', 'protectionText', 'toggleHighContrastMode', 'cycleUiFontScale', 'refreshSystemPanels', 'module']),
  script(['quran.js'], ['escapeHtml', 'showInsha', 'quranPlayerState', 'updateQuranPlayerControls', 'scrollVerseIntoView', 'getSavedBookmarks', 'updateBookmarksBadge', 'openWindow', 'selectIslamicSubTab']),
  script(['system.js'], ['escapeHtml', 'showInsha']),
  script(['access.js'], ['aiApi', 'aminaWav', 'b64', 'closeWindow', 'showInsha', 'settingsRow', 'settingsGroup', 'settingsButton', 'escapeHtml', 'module']),
  script(['cloud-crypto.js']),
  script(['cloud.js'], ['escapeHtml', 'showInsha', 'formatBytes', 'openNativeSettings', 'settingsGroup', 'settingsRow', 'CloudIdentity', 'cloudVault', 'cloudKeep', 'b64', 'unb64', 'utf8']),
  script(['amina.js', 'study.js', 'safa.js'], ['voiceCommand', 'escapeHtml', 'showInsha', 'openNativeSettings', 'openWindow', 'selectIslamicSubTab', 'loadQuranSurah', 'b64', 'cloudT', 'cloudEsc', 'cloudRow', 'cloudField', 'cloudButton', 'cloudEmpty', 'cloudAsk', 'cloudSize', 'cloudDate',
    'aiApi', 'aiForm', 'aiArea', 'aiNumber', 'aiSelect', 'aiCheck', 'aiWire', 'aminaLang', 'OfflineAudioContext', 'TextDecoderStream']),
  script(['sw.js', 'start.js']),
  script(['browser/extension/*.js'], ['chrome', 'importScripts', 'call', 'PROXY', 'AI', 'dayKey', 'screenTime', 'minutes', 'cloudSignIn', 'syncBookmarks', 'localBookmarks']),
  script(['tests/browser_*.test.js'], [...node, 'OffscreenCanvas', 'openWindow', 'closeWindow', 'selectSettingsSubTab', 'setAccess', 'voiceCommand', 'updateSystemCoordinates', 'prayerSchedule', 'setupState', 'showInsha', 'showInshaNotification', 'maximizeWindow', 'selectIslamicSubTab', 'quranPlayerState', 'toggleQuranTafsir', 'goToQuranPart', 'playAyahAudio', 'setHadithView', 'renderSafa', 'launchApp', 'showDailyVerse', 'chrome', 'openReader', 'checkPrayers', 'countMinute', 'screenTime', 'cloudSignIn', 'syncBookmarks', 'localBookmarks', 'selectCloudView', 'cloudUi', 'cloudApi', 'CloudIdentity', 'cloudMerge', 'changeSystemLanguage', 'nativeSettings', 'HTMLAnchorElement', 'aiApi', 'renderAmina', 'renderStudy']),
  script(['desktop-shell.js', 'system-info.js', 'build-dist.js', 'eslint.config.js', 'tests/!(browser_*).js'], node),
];
