// Shows the article of the page alone. Run again, or press Escape, to go back.
(() => {
  const old = document.getElementById('safa-reader');
  if (old) { old.remove(); document.documentElement.style.overflow = ''; return; }

  // The block whose paragraphs hold the most text, links not counted
  const score = new Map();
  for (const p of document.querySelectorAll('p, pre, blockquote, li')) {
    const text = p.innerText?.trim() || '';
    if (text.length < 40) continue;
    const links = [...p.querySelectorAll('a')].reduce((n, a) => n + a.innerText.length, 0);
    const points = (text.length - 2 * links) * (p.tagName === 'LI' ? 0.3 : 1);
    for (let el = p.parentElement, part = 1; el && el !== document.body && part > 0.2; el = el.parentElement, part *= 0.6) score.set(el, (score.get(el) || 0) + points * part);
  }
  const best = [...score].sort((a, b) => b[1] - a[1])[0]?.[0] || document.querySelector('article, main') || document.body;

  const KEEP = new Set(['P', 'H1', 'H2', 'H3', 'H4', 'H5', 'H6', 'UL', 'OL', 'LI', 'BLOCKQUOTE', 'PRE', 'CODE', 'EM', 'STRONG', 'B', 'I', 'A', 'IMG', 'FIGURE', 'FIGCAPTION', 'TABLE', 'THEAD', 'TBODY', 'TR', 'TD', 'TH', 'BR', 'HR', 'SUP', 'SUB', 'Q', 'CITE', 'TIME']);
  const DROP = new Set(['SCRIPT', 'STYLE', 'NOSCRIPT', 'NAV', 'ASIDE', 'FOOTER', 'FORM', 'BUTTON', 'IFRAME', 'SVG', 'INPUT', 'SELECT', 'TEMPLATE', 'VIDEO', 'AUDIO', 'CANVAS']);
  /** A copy built element by element: no style, script or event handler comes along. */
  const copy = (node, into) => {
    for (const child of node.childNodes) {
      if (child.nodeType === Node.TEXT_NODE) { into.append(child.data); continue; }
      const tag = child.nodeType === Node.ELEMENT_NODE && child.tagName.toUpperCase();
      if (!tag || DROP.has(tag) || child.getAttribute('aria-hidden') === 'true' || getComputedStyle(child).display === 'none') continue;
      if (!KEEP.has(tag)) { copy(child, into); if (getComputedStyle(child).display === 'block') into.append('\n'); continue; }
      const el = document.createElement(tag);
      if (tag === 'A' && /^https?:/.test(child.href)) el.href = child.href;
      if (tag === 'IMG') { if (!/^(https?|data:image)/.test(child.currentSrc || child.src)) continue; el.src = child.currentSrc || child.src; el.alt = child.alt; }
      copy(child, el);
      into.append(el);
    }
  };
  const host = document.createElement('div');
  host.id = 'safa-reader';
  host.style.cssText = 'all:initial;position:fixed;inset:0;z-index:2147483646;overflow:auto;background:#fbf7ec';
  const root = host.attachShadow({ mode: 'open' });
  const style = document.createElement('style');
  style.textContent = 'article{max-width:42rem;margin:0 auto;padding:3rem 1.5rem 6rem;font:19px/1.75 Georgia,"Noto Naskh Arabic",serif;color:#26231c}h1{line-height:1.25}img{max-width:100%;height:auto}a{color:#0d5c44}pre{overflow:auto}button{position:fixed;top:16px;inset-inline-end:16px;padding:8px 14px;font:14px system-ui}@media(prefers-color-scheme:dark){:host{background:#16201c!important}article{color:#e8e4d8}a{color:#7fd1b0}}';
  const article = document.createElement('article');
  article.dir = getComputedStyle(best).direction;
  const close = document.createElement('button');
  close.textContent = 'Close';
  close.onclick = () => { host.remove(); document.documentElement.style.overflow = ''; };
  const body = document.createElement('div');
  copy(best, body);
  if (!body.querySelector('h1')) {
    const title = document.createElement('h1');
    title.textContent = document.querySelector('h1')?.innerText || document.title;
    article.append(title);
  }
  article.append(body);
  root.append(style, close, article);
  host.addEventListener('keydown', (e) => { if (e.key === 'Escape') close.onclick(); });
  document.documentElement.append(host);
  document.documentElement.style.overflow = 'hidden';
  close.focus();
})();
