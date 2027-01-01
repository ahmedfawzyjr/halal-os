// The whole Quran, its translations, tafsir and tajweed marks, and two hadith
// books, read from islamic/data. Sources and terms: islamic/data/NOTICE.md.
// Loaded after app.js, whose player, bookmarks and escapeHtml it uses.

const QURAN_DATA = 'islamic/data/';
const SURAH_DATA = {}; // filled surah by surah, for the player and the bookmarks
const quranFiles = new Map();
const quranView = { translation: null, index: null };

/** Reads a data file once; .gz files are unpacked here. */
function quranFile(name) {
  if (!quranFiles.has(name)) {
    const load = fetch(QURAN_DATA + name).then((res) => {
      if (!res.ok) throw new Error(`${name}: ${res.status}`);
      // Some servers already unpack .gz while sending
      const packed = name.endsWith('.gz') && !res.headers.get('content-encoding');
      return packed ? new Response(res.body.pipeThrough(new DecompressionStream('gzip'))).json() : res.json();
    });
    load.catch(() => quranFiles.delete(name)); // try again next time
    quranFiles.set(name, load);
  }
  return quranFiles.get(name);
}

/** Letters only, so that a search does not depend on vowel signs or hamza forms. */
function foldArabic(text) {
  return text.normalize('NFC').replace(/ٱ/g, 'ا').replace(/[\u0610-\u061a\u064b-\u065f\u0670\u06d6-\u06ed\u08d3-\u08ff\u0640]/g, '')
    .replace(/[أإآ]/g, 'ا').replace(/ى/g, 'ي').replace(/ؤ/g, 'و').replace(/ئ/g, 'ي').replace(/ة/g, 'ه').replace(/\s+/g, ' ').trim();
}
const foldLatin = (text) => text.toLowerCase().normalize('NFD').replace(/[\u0300-\u036f]/g, '').replace(/[’‘ʿʾ`]/g, "'");
const isArabic = (text) => /[\u0600-\u06ff]/.test(text);

// --- tajweed ----------------------------------------------------------------
// The data marks every rule; the reader colours the ones that change a sound.
const TAJWEED_KINDS = [
  ['iqlab', /^iqlab/], ['idgham', /idgham/], ['ikhfa', /ikhfa/], ['qalqalah', /^qalqalah/],
  ['ghunnah', /mushaddadah/], ['madd', /^madd-(lazim|muttasil|munfasil|silah-kubra)/], ['silent', /^(silent|suqut)/],
];
const tajweedKind = (rule) => TAJWEED_KINDS.findIndex(([, pattern]) => pattern.test(rule.hukum));

/** HTML of a verse with its tajweed marks. spans: [start, end, rule] in code points. */
function renderTajweedText(text, spans = [], rules = []) {
  const letters = [...text];
  const best = new Array(letters.length).fill(null);
  for (const [start, end, number] of spans) {
    const kind = tajweedKind(rules[number]);
    if (kind < 0) continue;
    for (let i = start; i < end; i++) if (!best[i] || kind < best[i].kind) best[i] = { kind, rule: rules[number] };
  }
  let html = '';
  for (let i = 0; i < letters.length;) {
    let j = i + 1;
    while (j < letters.length && best[j]?.rule === best[i]?.rule) j++;
    const part = escapeHtml(letters.slice(i, j).join(''));
    html += best[i] ? `<span class="tajweed-${TAJWEED_KINDS[best[i].kind][0]}" title="${escapeHtml(best[i].rule.name_ar)}">${part}</span>` : part;
    i = j;
  }
  return html;
}

// --- reading ----------------------------------------------------------------
/** Puts a surah with the chosen translation into SURAH_DATA. */
async function ensureSurah(id, language = quranView.translation) {
  const [meta, arabic, translation] = await Promise.all([quranFile('quran/meta.json'), quranFile('quran/ar.json'), quranFile(`quran/${language}.json`)]);
  const info = meta.surahs[id - 1];
  SURAH_DATA[id] = {
    id, name_ar: info.name_ar, name_en: info.name_en, type: info.type, language,
    title: `Surah ${info.name_en} (سورة ${info.name_ar})`, attribution: translation.attribution, dir: translation.dir,
    verses: arabic.surahs[id - 1].map((text, i) => ({
      number: i + 1, text_ar: text, text_en: translation.surahs[id - 1][i], note: (translation.notes || {})[`${id}:${i + 1}`] || '',
      sajda: meta.sajda.some(([s, a]) => s === id && a === i + 1),
    })),
  };
  return SURAH_DATA[id];
}

async function loadQuranSurah(surahId, ayah = 1) {
  const id = Math.min(114, Math.max(1, parseInt(surahId, 10) || 1));
  quranPlayerState.currentSurahId = id;
  quranPlayerState.currentVerseIndex = ayah - 1;
  quranPlayerState.searchFilter = '';
  const box = document.getElementById('quran-local-search');
  if (box) box.value = '';
  try {
    const surah = await ensureSurah(id);
    if (quranPlayerState.currentSurahId !== id) return; // another surah was chosen meanwhile
    document.getElementById('quran-chapter-name').textContent = surah.title;
    document.getElementById('quran-surah-select').value = String(id);
    await renderQuranVerses();
    updateQuranPlayerControls();
    localStorage.setItem('halal_quran_position', JSON.stringify([id, ayah]));
    if (ayah > 1) scrollVerseIntoView(id, ayah);
  } catch (e) {
    quranUnavailable(e);
  }
}
function quranUnavailable(error) {
  console.warn(error);
  document.getElementById('quran-verses-container').textContent = 'The Quran text could not be loaded. Check that Halal OS is complete, or connect once to store it.';
}

const quranAction = (icon, label, onclick, on = false) =>
  `<button type="button" class="btn btn-sm btn-icon${on ? ' active' : ''}" onclick="${onclick}" title="${label}" aria-label="${label}"><i class="ti ti-${icon}"></i></button>`;

async function renderQuranVerses() {
  const container = document.getElementById('quran-verses-container');
  const surah = SURAH_DATA[quranPlayerState.currentSurahId];
  if (!container || !surah) return;
  if (quranPlayerState.searchFilter.trim().length > 1) return; // search results stay
  const bookmarks = getSavedBookmarks();
  let tajweed = null, tafsir = null;
  try {
    [tajweed, tafsir] = await Promise.all([quranFile('quran/tajweed.json.gz'), quranPlayerState.showTafsir ? quranFile('quran/tafsir-jalalayn.json.gz') : null]);
  } catch (e) { console.warn(e); } // the text itself is still shown
  if (quranPlayerState.currentSurahId !== surah.id) return;
  container.innerHTML = surah.verses.map((v, i) => {
    const playing = quranPlayerState.isPlaying && quranPlayerState.currentVerseIndex === i;
    const saved = bookmarks.some((b) => b.surah === surah.id && b.ayah === v.number);
    const ref = `${surah.id}:${v.number}`;
    return `<article class="quran-verse${playing ? ' active-verse-playing' : ''}" id="verse-card-${surah.id}-${v.number}" aria-label="${escapeHtml(surah.name_en)} ${ref}">
      <div class="quran-verse-bar"><span class="tag tag-gold">${ref}</span>${v.sajda ? '<span class="tag tag-green">Sajda ۩</span>' : ''}<span style="flex:1"></span>
        ${quranAction(playing ? 'player-pause' : 'volume', 'Listen to this verse', `playAyahAudio(${i})`, playing)}
        ${quranAction(saved ? 'bookmark-filled' : 'bookmark', saved ? 'Remove bookmark' : 'Bookmark', `toggleVerseBookmark(${surah.id}, ${v.number})`, saved)}
        ${quranAction('copy', 'Copy verse', `copyAyahText(${surah.id}, ${v.number})`)}</div>
      <p class="quran-verse-arabic" lang="ar" dir="rtl">${renderTajweedText(v.text_ar, tajweed?.spans[ref], tajweed?.rules)} <span class="quran-verse-end">﴿${v.number.toLocaleString('ar-EG')}﴾</span></p>
      <p class="quran-verse-translation" lang="${surah.language}" dir="${surah.dir}">${escapeHtml(v.text_en)}</p>
      ${v.note ? `<details class="quran-verse-note"><summary>Notes</summary><p>${escapeHtml(v.note)}</p></details>` : ''}
      ${tafsir ? `<p class="quran-verse-tafsir" lang="ar" dir="rtl"><strong>${escapeHtml(tafsir.name)}:</strong> ${escapeHtml(tafsir.surahs[surah.id - 1][i] || '—')}</p>` : ''}
    </article>`;
  }).join('') + `<p class="quran-credit">${escapeHtml(surah.attribution)}<br>Arabic text: King Fahd Glorious Quran Printing Complex. Tajweed: Quranpedia, CC BY 4.0.${tafsir ? ' Tafsir al-Jalalayn: public domain.' : ''}</p>`;
  updateBookmarksBadge();
}

function changeQuranTranslation(language) {
  quranView.translation = language;
  quranView.index = null;
  localStorage.setItem('halal_quran_translation', language);
  loadQuranSurah(quranPlayerState.currentSurahId, quranPlayerState.currentVerseIndex + 1);
}
/** kind: page, juz or hizb. */
async function goToQuranPart(kind, number) {
  const starts = (await quranFile('quran/meta.json'))[kind];
  const at = starts[Math.round(Number(number)) - 1];
  if (!at) return showInsha(`There are ${starts.length} (${kind}).`, 'warning');
  return loadQuranSurah(at[0], at[1]);
}

// --- search -----------------------------------------------------------------
/** Verses that hold every word, whole phrases first. "2:255" goes to one verse. */
async function searchQuran(query, limit = 50) {
  const reference = query.trim().match(/^(\d{1,3})\s*[:：]\s*(\d{1,3})$/);
  const [meta, arabic, plain, translation] = await Promise.all(['quran/meta.json', 'quran/ar.json', 'quran/ar-plain.json', `quran/${quranView.translation}.json`].map(quranFile));
  const verse = (s, a) => ({ surah: s + 1, ayah: a + 1, name: meta.surahs[s].name_en, text_ar: arabic.surahs[s][a], text_en: translation.surahs[s][a] });
  if (reference) {
    const [s, a] = [reference[1] - 1, reference[2] - 1];
    return { total: arabic.surahs[s]?.[a] ? 1 : 0, results: arabic.surahs[s]?.[a] ? [verse(s, a)] : [] };
  }
  const inArabic = isArabic(query);
  const fold = inArabic ? foldArabic : foldLatin;
  const phrase = fold(query);
  const words = phrase.split(' ').filter(Boolean);
  if (!words.length) return { total: 0, results: [] };
  if (!quranView.index) quranView.index = {};
  const index = quranView.index[inArabic] ||= (inArabic ? plain : translation).surahs.map((list, s) => list.map((text, a) => fold(text || arabic.surahs[s][a])));
  const exact = [], loose = [];
  index.forEach((list, s) => list.forEach((text, a) => {
    if (text.includes(phrase)) exact.push([s, a]);
    else if (words.every((w) => text.includes(w))) loose.push([s, a]);
  }));
  const found = [...exact, ...loose];
  return { total: found.length, results: found.slice(0, limit).map(([s, a]) => verse(s, a)) };
}

const verseResults = ({ total, results }, query) => (results.length
  ? `<p class="quran-credit">${total} ${total === 1 ? 'verse' : 'verses'}${total > results.length ? `, the first ${results.length}` : ''}</p>` + results.map((v) => `
    <button type="button" class="quran-result" onclick="openVerse(${v.surah}, ${v.ayah})"><span class="tag tag-gold">${escapeHtml(v.name)} ${v.surah}:${v.ayah}</span>
      <span class="quran-verse-arabic" lang="ar" dir="rtl">${escapeHtml(v.text_ar)}</span><span class="quran-verse-translation">${escapeHtml(v.text_en)}</span></button>`).join('')
  : `<p class="quran-credit">Nothing found for “${escapeHtml(query)}”.</p>`);

function openVerse(surah, ayah) {
  openWindow('window-islamic');
  selectIslamicSubTab('quran');
  loadQuranSurah(surah, ayah);
}

let quranSearchTimer = null;
function searchLocalQuran(query) {
  quranPlayerState.searchFilter = query;
  clearTimeout(quranSearchTimer);
  quranSearchTimer = setTimeout(async () => {
    if (query.trim().length < 2) { renderQuranVerses(); return; }
    try {
      const html = verseResults(await searchQuran(query), query);
      if (quranPlayerState.searchFilter === query) document.getElementById('quran-verses-container').innerHTML = html;
    } catch (e) { quranUnavailable(e); }
  }, 250);
}

// --- hadith -----------------------------------------------------------------
const hadithView = { book: 'bukhari', section: '1', query: '', folded: {} };
const hadithHtml = (book, [number, section, text]) => `
  <article class="quran-verse"><div class="quran-verse-bar"><span class="tag tag-gold">${escapeHtml(book.name_ar)} ${number}</span><span class="tag tag-green">${escapeHtml(book.grade)}</span>
    <span class="settings-row-desc">${escapeHtml(book.sections[section] || '')}</span><span style="flex:1"></span>${quranAction('copy', 'Copy hadith', `copyHadith('${book.id}', ${number})`)}</div>
    <p class="quran-verse-arabic hadith-text" lang="ar" dir="rtl">${escapeHtml(text)}</p></article>`;

async function findHadith(bookId, query, limit = 50) {
  const book = await quranFile(`hadith/${bookId}.json.gz`);
  if (/^\d+$/.test(query.trim())) {
    const results = book.hadiths.filter(([n]) => n === Number(query));
    return { book, total: results.length, results };
  }
  const folded = hadithView.folded[bookId] ||= book.hadiths.map(([, , text]) => foldArabic(text));
  const phrase = foldArabic(query);
  const words = phrase.split(' ').filter(Boolean);
  const exact = [], loose = [];
  if (words.length) folded.forEach((text, i) => { if (text.includes(phrase)) exact.push(i); else if (words.every((w) => text.includes(w))) loose.push(i); });
  const found = [...exact, ...loose];
  return { book, total: found.length, results: found.slice(0, limit).map((i) => book.hadiths[i]) };
}
async function renderHadith() {
  const panel = document.getElementById('hadith-list');
  const { book: id, query } = hadithView;
  panel.textContent = 'Loading…';
  try {
    const book = await quranFile(`hadith/${id}.json.gz`);
    const sections = document.getElementById('hadith-section');
    if (sections.dataset.book !== id) {
      sections.dataset.book = id;
      sections.innerHTML = Object.entries(book.sections).filter(([, name]) => name).map(([n, name]) => `<option value="${n}">${n}. ${escapeHtml(name)}</option>`).join('');
      hadithView.section = sections.value;
    }
    if (query.trim() && !/^\d+$/.test(query.trim()) && !isArabic(query)) {
      panel.innerHTML = '<p class="quran-credit">The books are in Arabic. Search with Arabic words or a hadith number.</p>';
      return;
    }
    const { total, results } = query.trim() ? await findHadith(id, query) : { total: 0, results: book.hadiths.filter(([, s]) => String(s) === hadithView.section) };
    if (hadithView.query !== query || hadithView.book !== id) return;
    panel.innerHTML = (query.trim() ? `<p class="quran-credit">${total} found${total > results.length ? `, the first ${results.length}` : ''}</p>` : '') + results.map((h) => hadithHtml(book, h)).join('');
  } catch (e) {
    console.warn(e);
    panel.textContent = 'The hadith books could not be loaded.';
  }
}
let hadithTimer = null;
function setHadithView(name, value) {
  hadithView[name] = value;
  clearTimeout(hadithTimer);
  hadithTimer = setTimeout(renderHadith, name === 'query' ? 300 : 0);
}
async function copyHadith(id, number) {
  const { book, results } = await findHadith(id, String(number));
  await navigator.clipboard.writeText(`${results[0][2]}\n[${book.name_ar} ${number}]`);
  showInsha('Hadith copied', 'success');
}

/** The search page of the browser window: verses, then hadith for Arabic words. */
async function searchBrowserQuran() {
  const query = document.getElementById('browser-search-input').value.trim();
  const pane = document.getElementById('browser-quran-result-pane');
  if (!query) return;
  pane.textContent = 'Searching…';
  try {
    let html = `<h3>Quran</h3>${verseResults(await searchQuran(query, 20), query)}`;
    if (isArabic(query)) {
      for (const id of ['bukhari', 'muslim']) {
        const { book, total, results } = await findHadith(id, query, 10);
        html += `<h3>${escapeHtml(book.name_en)}: ${total}</h3>${results.map((h) => hadithHtml(book, h)).join('')}`;
      }
    }
    pane.innerHTML = html;
  } catch (e) { console.warn(e); pane.textContent = 'The texts could not be loaded.'; }
}

/** The verse in the side panel changes each day. */
async function showDailyVerse(date = new Date()) {
  const el = document.getElementById('ilm-daily-verse');
  if (!el) return;
  const meta = await quranFile('quran/meta.json');
  const day = Math.floor(date.getTime() / 86400000);
  let at = (day * 2503) % meta.verse_count; // 2503 and 6236 share no factor, so no verse repeats for 17 years
  const surah = meta.surahs.find((s) => at < s.first + s.verses);
  at -= surah.first;
  const { verses } = await ensureSurah(surah.id);
  el.innerHTML = `<p class="quran-verse-arabic" lang="ar" dir="rtl">${escapeHtml(verses[at].text_ar)}</p><p class="quran-verse-translation">${escapeHtml(verses[at].text_en)}</p>
    <button type="button" class="btn btn-sm" onclick="openVerse(${surah.id}, ${at + 1})">${escapeHtml(surah.name_en)} ${surah.id}:${at + 1}</button>`;
}

if (typeof window !== 'undefined') {
  const languages = ['en', 'fr', 'id', 'ur'];
  const wanted = localStorage.getItem('halal_quran_translation') || document.documentElement.lang;
  quranView.translation = languages.includes(wanted) ? wanted : 'en';
  window.addEventListener('DOMContentLoaded', async () => {
    try {
      document.getElementById('quran-translation-select').value = quranView.translation;
      const meta = await quranFile('quran/meta.json');
      document.getElementById('quran-surah-select').innerHTML = meta.surahs.map((s) => `<option value="${s.id}">${s.id}. ${escapeHtml(s.name_en)} (${s.name_ar})</option>`).join('');
      let position = [1, 1];
      try { position = JSON.parse(localStorage.getItem('halal_quran_position')) || position; } catch { /* first visit */ }
      await loadQuranSurah(...position);
      await showDailyVerse();
    } catch (e) { quranUnavailable(e); }
  });
}
