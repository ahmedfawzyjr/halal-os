// The browser's start page: Quran and hadith search, the next prayer and news from feeds the person chose.
(() => {
  const AI = 'http://127.0.0.1:8088/api/v1';
  const $ = (id) => document.getElementById(id);
  const make = (tag, text = '', props = {}) => Object.assign(document.createElement(tag), { textContent: text, ...props });

  async function call(path, body) {
    const res = await fetch(AI + path, body ? { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(body) } : {});
    const reply = await res.json();
    if (!res.ok) throw Object.assign(new Error(reply.error || `HTTP ${res.status}`), { code: reply.code });
    return reply;
  }

  function passage(reference, arabic, translation) {
    const article = make('article');
    article.append(make('span', reference, { className: 'note' }), make('p', arabic, { className: 'ar', dir: 'rtl', lang: 'ar' }));
    if (translation) article.append(make('p', translation));
    return article;
  }

  async function search(query) {
    const box = $('results');
    box.textContent = 'Searching…';
    const q = encodeURIComponent(query);
    const [quran, hadith] = await Promise.allSettled([call(`/quran/text/search?q=${q}&limit=20&lang=en`), call(`/hadith/text/search?q=${q}&limit=20`)]);
    box.textContent = '';
    const list = (title, outcome, show) => {
      box.append(make('h2', outcome.status === 'fulfilled' ? `${title}: ${outcome.value.total}` : title));
      if (outcome.status === 'rejected') box.append(make('p', `The search service did not answer (${outcome.reason.message}).`));
      else box.append(...outcome.value.results.map(show));
    };
    list('Quran', quran, (r) => passage(`${r.surah_name_en} ${r.key}`, r.ar, Object.values(r.tr || {})[0]));
    if (quran.status === 'fulfilled' && quran.value.results.length) box.append(make('p', 'Translation: Saheeh International, QuranEnc.com', { className: 'note' }));
    list('Hadith', hadith, (r) => passage(`${r.book} ${r.ref} · ${r.grade}`, r.ar, r.en));
  }

  $('search').onsubmit = (event) => {
    event.preventDefault();
    const query = $('q').value.trim();
    if (!query) return;
    if ($('where').value === 'web') { location.href = `https://duckduckgo.com/?kp=1&q=${encodeURIComponent(query)}`; return; }
    history.replaceState(null, '', `?q=${encodeURIComponent(query)}`);
    search(query);
  };

  async function showNext() {
    const { reminders } = await call('/reminders/upcoming?limit=10');
    const next = reminders.find((r) => r.kind === 'adhan');
    if (next) $('next').append(make('span', next.title, { lang: 'ar', dir: 'auto' }), ` · ${new Date(next.due_at).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' })}`);
  }

  // --- news ---
  async function showNews() {
    const box = $('news');
    const { news: settings } = await call('/feeds/settings');
    $('feed-list').replaceChildren(...settings.feeds.map((url) => {
      const li = make('li', `${url} `);
      li.append(make('button', 'Remove', { type: 'button', onclick: () => saveFeeds(settings.feeds.filter((f) => f !== url)) }));
      return li;
    }));
    if (!settings.enabled || !settings.feeds.length) { box.textContent = 'No news source is chosen. Nothing is fetched until you add one.'; return; }
    box.textContent = 'Loading…';
    const { sources, errors } = await call('/news?limit=8');
    box.textContent = '';
    for (const source of sources) {
      box.append(make('h3', source.title || source.url));
      for (const item of source.items) {
        const p = make('p');
        p.append(/^https?:/.test(item.link || '') ? make('a', item.title, { href: item.link, rel: 'noreferrer' }) : make('span', item.title));
        box.append(p);
      }
    }
    for (const error of errors) box.append(make('p', `${error.url}: ${error.error}`, { className: 'note' }));
  }
  const report = (id) => (e) => { $(id).textContent = e.message; };
  const saveFeeds = (feeds) => call('/feeds/settings', { news: { enabled: feeds.length > 0, feeds } }).then(showNews).catch(report('news'));
  $('feeds').onsubmit = async (event) => {
    event.preventDefault();
    try {
      const { news } = await call('/feeds/settings');
      await saveFeeds([...new Set([...news.feeds, $('feed').value])]);
      $('feed').value = '';
    } catch (e) { report('news')(e); }
  };

  const query = new URLSearchParams(location.search).get('q');
  if (query) { $('q').value = query; search(query); }
  showNext().catch(() => {});
  showNews().catch(report('news'));
})();
