// The Amina window, on top of the local AI service (ai/api_routes.py). Nothing here is answered by
// the page itself: when the service cannot do something, its own message is shown.
// Loaded after app.js and cloud.js.

const AI_BASE = 'http://127.0.0.1:8088/api/v1';
const aminaUi = { view: 'chat', mode: 'do', talk: [], stop: null, recorder: null, poll: null };
const aminaLang = () => (document.documentElement.lang === 'ar' ? 'ar' : 'en');
const aiNumber = (v) => (v === '' || v === undefined ? null : Number(v));

/** One request to the AI service. Answers its data, a Blob with `blob`, or the open response with `stream`. */
async function aiApi(method, path, body, { blob, stream, signal } = {}) {
  const query = method !== 'POST' && body ? '?' + new URLSearchParams(Object.entries(body).filter(([, v]) => v !== null && v !== '')) : '';
  let res;
  try {
    res = await fetch(AI_BASE + path + query, { method, signal, ...(method === 'POST' && { headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(body || {}) }) });
  } catch (e) {
    if (e.name === 'AbortError') throw e;
    throw new Error(cloudT('The assistant service does not answer. Is it running?', 'خدمة المساعد لا تجيب. هل هي تعمل؟'), { cause: e });
  }
  if (!res.ok) {
    const problem = await res.json().catch(() => ({}));
    throw Object.assign(new Error(problem.error || `HTTP ${res.status}`), { status: res.status, code: problem.code });
  }
  return stream ? res : blob ? res.blob() : res.json();
}

/** The events of an answer that arrives line by line. */
async function* aiEvents(path, body, signal) {
  const res = await aiApi('POST', path, body, { stream: true, signal });
  const reader = res.body.pipeThrough(new TextDecoderStream()).getReader();
  let rest = '';
  for (;;) {
    const { done, value } = await reader.read();
    rest += value || '';
    const lines = rest.split('\n');
    rest = lines.pop();
    for (const line of lines) if (line.trim()) yield JSON.parse(line);
    if (done) return;
  }
}

const aminaViews = {
  chat: { icon: 'ti-message', name: () => cloudT('Talk', 'المحادثة') },
  text: { icon: 'ti-file-text', name: () => cloudT('Text tools', 'أدوات النصوص') },
  home: { icon: 'ti-home', name: () => cloudT('Home and news', 'البيت والأخبار') },
  models: { icon: 'ti-cpu', name: () => cloudT('Models', 'النماذج') },
  voice: { icon: 'ti-volume', name: () => cloudT('Voice', 'الصوت') },
};
const aminaModes = {
  do: () => cloudT('Commands and Islamic questions', 'أوامر وأسئلة إسلامية'),
  ask: () => cloudT('Answer with sources', 'إجابة بالمصادر'),
  chat: () => cloudT('Free conversation (needs a model)', 'محادثة حرة (تحتاج نموذجًا)'),
};

const aiOption = (value, label, chosen) => `<option value="${cloudEsc(value)}"${value === chosen ? ' selected' : ''}>${cloudEsc(label)}</option>`;
const aiSelect = (name, label, options, chosen) => `<label class="cloud-field"><span>${cloudEsc(label)}</span><select class="zakat-text-input" name="${name}">${options.map(([v, l]) => aiOption(v, l, chosen)).join('')}</select></label>`;
const aiCheck = (name, label, on) => `<label class="ai-check"><input type="checkbox" name="${name}"${on ? ' checked' : ''}> ${cloudEsc(label)}</label>`;
const aiArea = (name, label, value = '', rows = 4) => `<label class="cloud-field"><span>${cloudEsc(label)}</span><textarea class="zakat-text-input" name="${name}" rows="${rows}" dir="auto">${cloudEsc(value)}</textarea></label>`;
const aiForm = (id, title, fields, button) => `<form class="cloud-form ai-form" data-form="${id}"><h3>${cloudEsc(title)}</h3>${fields}<div class="cloud-row-actions"><button class="btn btn-sm btn-primary">${cloudEsc(button)}</button></div></form>`;

async function renderAmina(view = aminaUi.view) {
  aminaUi.view = view;
  clearTimeout(aminaUi.poll);
  const nav = document.getElementById('amina-nav'), main = document.getElementById('amina-main');
  nav.innerHTML = Object.entries(aminaViews).map(([id, v]) => `<button type="button" class="amina-suggestion-chip${id === view ? ' active' : ''}" data-view="${id}"${id === view ? ' aria-current="page"' : ''}><i class="ti ${v.icon}" aria-hidden="true"></i> ${v.name()}</button>`).join('');
  document.getElementById('amina-chat').hidden = view !== 'chat';
  main.hidden = view === 'chat';
  if (view === 'chat') { renderAminaChat(); return; }
  main.innerHTML = cloudEmpty(cloudT('Loading…', 'جارٍ التحميل…'));
  try { await aminaPages[view](main); } catch (e) { main.innerHTML = cloudEmpty(e.message) + cloudButton('ti-refresh', cloudT('Try again', 'أعد المحاولة'), 'again'); }
}

// --- Conversation -------------------------------------------------------------------------------

function renderAminaChat() {
  const mode = document.getElementById('amina-mode');
  mode.innerHTML = Object.entries(aminaModes).map(([id, name]) => aiOption(id, name(), aminaUi.mode)).join('');
  const history = document.getElementById('amina-chat-history');
  if (!history.children.length) {
    aminaSay(cloudT('Peace be upon you. I run on this computer. I can control sound, brightness and networks, search the Quran and hadith, work out zakat, and tell prayer times.', 'السلام عليكم. أعمل على هذا الجهاز. أستطيع التحكم في الصوت والسطوع والشبكات، والبحث في القرآن والحديث، وحساب الزكاة، وذكر مواقيت الصلاة.'));
  }
  const chips = document.getElementById('amina-suggestion-chips');
  chips.replaceChildren(...[cloudT('What time is Fajr?', 'متى صلاة الفجر؟'), cloudT('Hadith of the day', 'حديث اليوم'), cloudT('Open files', 'افتح الملفات'), cloudT('Set the volume to 40', 'اجعل الصوت 40')].map((text) => {
    const chip = Object.assign(document.createElement('button'), { type: 'button', className: 'amina-suggestion-chip', textContent: text });
    chip.onclick = () => aminaSend(text);
    return chip;
  }));
}

/** Adds a bubble. Text is always set as text, so an answer or a question can never become markup. */
function aminaSay(text, who = 'assistant') {
  const history = document.getElementById('amina-chat-history');
  const bubble = Object.assign(document.createElement('div'), { className: `amina-bubble ${who}`, dir: 'auto' });
  const words = document.createElement('div');
  words.className = 'amina-words';
  words.textContent = text;
  bubble.append(words);
  history.append(bubble);
  history.scrollTop = history.scrollHeight;
  if (who === 'assistant' && text) aminaBubbleActions(bubble);
  return bubble;
}

function aminaBubbleActions(bubble, note = '', sources = []) {
  if (sources.length) {
    const list = document.createElement('details');
    list.innerHTML = `<summary>${cloudT('Sources', 'المصادر')} (${sources.length})</summary>` +
      sources.map((s, i) => `<p dir="auto"><strong>[${i + 1}] ${cloudEsc((aminaLang() === 'ar' && s.title_ar) || s.title)}</strong><br>${cloudEsc(s.ar || '')}${aminaLang() !== 'ar' && s.text && s.text !== s.ar ? `<br>${cloudEsc(s.text)}` : ''}</p>`).join('');
    bubble.append(list);
  }
  if (note) bubble.append(Object.assign(document.createElement('small'), { className: 'amina-note', textContent: note, dir: 'auto' }));
  const actions = document.createElement('div');
  actions.className = 'amina-bubble-actions';
  const words = () => bubble.querySelector('.amina-words').textContent;
  for (const [icon, label, act] of [
    ['ti-copy', cloudT('Copy', 'نسخ'), () => navigator.clipboard.writeText(words())],
    ['ti-volume', cloudT('Speak', 'انطق'), () => aminaSpeak(words())],
  ]) {
    const button = Object.assign(document.createElement('button'), { type: 'button', className: 'amina-action-btn', innerHTML: `<i class="ti ${icon}" aria-hidden="true"></i> ${label}` });
    button.onclick = () => act().catch((e) => showInsha(e.message, 'danger'));
    actions.append(button);
  }
  bubble.append(actions);
}

/** Speaks with the voice that was chosen in the service, so that it works without the browser's voices. */
async function aminaSpeak(text) {
  const sound = await aiApi('POST', '/voice/synthesize', { text: text.slice(0, 2000) }, { blob: true });
  aminaUi.sound?.pause();
  aminaUi.sound = new Audio(URL.createObjectURL(sound));
  aminaUi.sound.onended = () => URL.revokeObjectURL(aminaUi.sound.src);
  await aminaUi.sound.play();
}

/** Windows of this desktop that can be opened by name, before the service is asked. */
const aminaWindows = [
  [/^(open|افتح) (the )?(files?|file manager|(ال)?ملفات)$/i, () => openWindow('window-files')],
  [/^(open|افتح) (the )?(settings|(ال)?[إا]عدادات)$/i, () => openWindow('window-settings')],
  [/^(open|افتح) (the )?(browser|(ال)?متصفح)$/i, () => openWindow('window-browser')],
  [/^(open|افتح) (the )?(store|(ال)?متجر)$/i, () => openWindow('window-store')],
  [/^(open|افتح) (the )?(quran|(ال)?قر[آا]ن|(ال)?مصحف)$/i, () => { openWindow('window-islamic'); selectIslamicSubTab('quran'); }],
];

async function aminaSend(text) {
  const question = text.trim();
  if (!question) return;
  aminaUi.stop?.abort();
  aminaSay(question, 'user');
  const opened = aminaWindows.find(([pattern]) => pattern.test(question));
  if (opened) { opened[1](); aminaSay(cloudT('Opened.', 'فُتح.')); return; }
  const bubble = aminaSay('');
  const words = bubble.querySelector('.amina-words');
  words.innerHTML = '<span class="typing-indicator"><span class="typing-dot"></span><span class="typing-dot"></span><span class="typing-dot"></span></span>';
  try { await aminaAnswer[aminaUi.mode](question, bubble, words); } catch (e) {
    if (e.name === 'AbortError') { if (words.querySelector('.typing-indicator')) bubble.remove(); return; }
    words.textContent = e.message;
    bubble.classList.add('failed');
  }
  const history = document.getElementById('amina-chat-history');
  history.scrollTop = history.scrollHeight;
}

/** Shows an answer of the command engine; the person's own session does what the service may not. */
function aminaShowCommand(answer, bubble, words) {
  words.textContent = answer.response || cloudT('I did not understand that.', 'لم أفهم ذلك.');
  const link = answer.data?.open;
  if (typeof link === 'string' && link.startsWith('halal-settings:')) openNativeSettings(link.slice('halal-settings:'.length));
  aminaBubbleActions(bubble, answer.source ? `${cloudT('Source', 'المصدر')}: ${answer.source}` : '');
}

async function aminaStream(path, body, bubble, words) {
  const { signal } = (aminaUi.stop = new AbortController());
  const stop = Object.assign(document.createElement('button'), { type: 'button', className: 'amina-action-btn', textContent: cloudT('Stop', 'إيقاف') });
  stop.onclick = () => aminaUi.stop.abort();
  bubble.append(stop);
  let text = '', sources = [], end = {}, disclaimer = '';
  const history = document.getElementById('amina-chat-history');
  try {
    for await (const event of aiEvents(path, body, signal)) {
      if (event.error) throw new Error(event.error);
      if (event.sources) ({ sources, disclaimer } = event);
      if (event.delta) { text += event.delta; words.textContent = text; history.scrollTop = history.scrollHeight; }
      if (event.done) end = event;
    }
  } finally { stop.remove(); }
  if (!text && path === '/chat/stream') throw new Error(cloudT('No language model is installed. Choose one under Models.', 'لا يوجد نموذج لغوي مثبت. اختر واحدًا من صفحة النماذج.'));
  if (!text) words.textContent = sources.length ? cloudT('These sources speak about it:', 'هذه مصادر تتحدث عن ذلك:') : cloudT('I found nothing about this in the Quran and hadith on this computer.', 'لم أجد شيئًا عن هذا في القرآن والحديث على هذا الجهاز.');
  const unsure = end.used_model && end.grounded === false ? cloudT('The model named no source: do not rely on this answer. ', 'لم يذكر النموذج مصدرًا: لا تعتمد على هذه الإجابة. ') : '';
  aminaBubbleActions(bubble, [unsure, disclaimer, end.used_model].filter(Boolean).join(' · '), sources);
  return text;
}

const aminaAnswer = {
  do: async (text, bubble, words) => aminaShowCommand(await aiApi('POST', '/voice/command', { text, push_to_talk: true }), bubble, words),
  ask: (question, bubble, words) => aminaStream('/ask/stream', { question, lang: aminaLang() }, bubble, words),
  chat: async (content, bubble, words) => {
    const messages = [...aminaUi.talk, { role: 'user', content }].slice(-40);
    const answer = await aminaStream('/chat/stream', { messages }, bubble, words);
    aminaUi.talk = [...messages, { role: 'assistant', content: answer }];
  },
};

// --- Microphone -----------------------------------------------------------------------------------

/** 16 kHz mono WAV, which every speech engine reads. */
async function aminaWav(recording) {
  const probe = new AudioContext();
  const sound = await probe.decodeAudioData(await recording.arrayBuffer()).finally(() => probe.close());
  const rate = 16000, offline = new OfflineAudioContext(1, Math.max(1, Math.ceil(sound.duration * rate)), rate);
  const source = offline.createBufferSource();
  source.buffer = sound;
  source.connect(offline.destination);
  source.start();
  const samples = (await offline.startRendering()).getChannelData(0);
  const view = new DataView(new ArrayBuffer(44 + samples.length * 2));
  const word = (at, s) => [...s].forEach((c, i) => view.setUint8(at + i, c.charCodeAt(0)));
  word(0, 'RIFF'); view.setUint32(4, 36 + samples.length * 2, true); word(8, 'WAVEfmt ');
  view.setUint32(16, 16, true); view.setUint16(20, 1, true); view.setUint16(22, 1, true);
  view.setUint32(24, rate, true); view.setUint32(28, rate * 2, true); view.setUint16(32, 2, true); view.setUint16(34, 16, true);
  word(36, 'data'); view.setUint32(40, samples.length * 2, true);
  samples.forEach((s, i) => view.setInt16(44 + i * 2, Math.max(-1, Math.min(1, s)) * 32767, true));
  return new Uint8Array(view.buffer);
}

async function toggleAminaVoice() {
  const mic = document.getElementById('amina-mic'), wave = document.getElementById('amina-voice-wave');
  if (aminaUi.recorder) { aminaUi.recorder.stop(); return; }
  let stream;
  try { stream = await navigator.mediaDevices.getUserMedia({ audio: true }); } catch { showInsha(cloudT('The microphone is not available.', 'الميكروفون غير متاح.'), 'danger'); return; }
  const parts = [], recorder = (aminaUi.recorder = new MediaRecorder(stream));
  recorder.ondataavailable = (e) => parts.push(e.data);
  const limit = setTimeout(() => recorder.stop(), 30000);
  recorder.onstop = async () => {
    clearTimeout(limit);
    stream.getTracks().forEach((t) => t.stop());
    aminaUi.recorder = null;
    mic.classList.remove('active');
    mic.setAttribute('aria-pressed', 'false');
    wave.style.display = 'none';
    try {
      const heard = (await aiApi('POST', '/voice/transcribe', { audio: b64(await aminaWav(new Blob(parts, { type: recorder.mimeType }))) })).text.trim();
      if (heard) { if (!voiceCommand(heard)) await aminaSend(heard); } else showInsha(cloudT('I heard nothing.', 'لم أسمع شيئًا.'), 'info');
    } catch (e) { aminaSay(e.message).classList.add('failed'); }
  };
  recorder.start();
  mic.classList.add('active');
  mic.setAttribute('aria-pressed', 'true');
  wave.style.display = 'flex';
}

// --- Other pages ------------------------------------------------------------------------------------

const AMINA_LANGUAGES = [['ar', 'العربية'], ['en', 'English'], ['fr', 'Français'], ['ur', 'اردو'], ['id', 'Bahasa Indonesia'], ['tr', 'Türkçe'], ['ms', 'Bahasa Melayu']];
const aminaTasks = {
  translate: { name: () => cloudT('Translate', 'ترجمة'), fields: () => aiSelect('target_lang', cloudT('Into', 'إلى'), AMINA_LANGUAGES, aminaLang() === 'ar' ? 'en' : 'ar'), field: 'text', show: (a) => a.translated },
  summarize: { name: () => cloudT('Summarise', 'تلخيص'), fields: () => cloudField('max_sentences', cloudT('Sentences', 'عدد الجمل'), 'number', 3, 'min="1" max="20"'), field: 'text', show: (a) => a.summary },
  code: { name: () => cloudT('Explain or fix code', 'شرح أو إصلاح كود'), path: '/code/assist', fields: () => cloudField('language', cloudT('Language', 'اللغة'), 'text', 'python') + cloudField('instruction', cloudT('What should be done?', 'ما المطلوب؟')), field: 'code', show: (a) => a.answer || a.analysis || a.suggestions },
  email: { name: () => cloudT('Reply to an email', 'الرد على رسالة'), path: '/email/reply', fields: () => cloudField('subject', cloudT('Subject', 'الموضوع')) + aiSelect('tone', cloudT('Tone', 'الأسلوب'), [['formal', cloudT('Formal', 'رسمي')], ['friendly', cloudT('Friendly', 'ودّي')]], 'formal'), field: 'body', show: (a) => a.suggestions },
};
/** Any answer as plain lines. */
const aminaLines = (v) => (Array.isArray(v) ? v.map(aminaLines).join('\n\n') : v && typeof v === 'object' ? Object.entries(v).map(([k, x]) => `${k}: ${aminaLines(x)}`).join('\n') : String(v ?? ''));

const aminaPages = {
  async text(main) {
    const task = aminaTasks[aminaUi.task] ? aminaUi.task : 'translate';
    main.innerHTML = aiForm('task', cloudT('Text tools', 'أدوات النصوص'),
      aiSelect('task', cloudT('Task', 'المهمة'), Object.entries(aminaTasks).map(([id, t]) => [id, t.name()]), task) + aminaTasks[task].fields() + aiArea('input', cloudT('Text', 'النص'), '', 6), cloudT('Go', 'نفّذ')) +
      `<output class="amina-output" id="amina-output" dir="auto"></output>` +
      aiForm('image', cloudT('Describe a picture', 'وصف صورة'), `<input type="file" name="image" accept="image/png,image/jpeg,image/gif,image/webp" aria-label="${cloudT('Picture', 'الصورة')}" required>` + cloudField('question', cloudT('Question (optional)', 'سؤال (اختياري)')), cloudT('Describe', 'صف'));
    main.querySelector('[name="task"]').onchange = (e) => { aminaUi.task = e.target.value; renderAmina(); };
  },

  async models(main) {
    const [status, market, hardware, { jobs }] = await Promise.all([aiApi('GET', '/ollama/status'), aiApi('GET', '/models/market'), aiApi('GET', '/hardware'), aiApi('GET', '/ollama/jobs')]);
    const gigabytes = (n) => cloudSize(n || 0);
    let html = `<div class="cloud-list">` + cloudRow('ti-cpu', status.running ? `Ollama ${status.version}` : cloudT('Ollama is not running', 'برنامج Ollama لا يعمل'),
      [hardware.summary, `${cloudT('Memory', 'الذاكرة')}: ${gigabytes(hardware.memory?.total)}`, `${cloudT('Model in use', 'النموذج المستخدم')}: ${status.chat_model || cloudT('none', 'لا يوجد')}`].join(' · '));
    html += jobs.filter((j) => j.state === 'running' || Date.now() / 1000 - j.finished_at < 600).map((j) => cloudRow('ti-download', j.model, j.error || `${j.status} · ${j.percent}%`, j.state === 'running' ? `<progress max="100" value="${Number(j.percent)}" aria-label="${cloudEsc(j.model)}"></progress>` + cloudButton('ti-x', cloudT('Cancel', 'إلغاء'), 'cancel', { id: j.id }, 'btn-icon') : '')).join('');
    if (status.running) {
      const { models } = await aiApi('GET', '/ollama/models');
      html += models.map((m) => cloudRow('ti-check', m.name, gigabytes(m.size_bytes ?? m.size), (m.name === status.chat_model ? `<span class="tag tag-green">${cloudT('In use', 'مستخدم')}</span>` : cloudButton('ti-check', cloudT('Use', 'استخدم'), 'use', { name: m.name })) + cloudButton('ti-trash', cloudT('Delete', 'حذف'), 'delete', { name: m.name }, 'btn-icon'))).join('');
    }
    html += `<h3 class="ai-title">${cloudT('Models you can add', 'نماذج يمكنك إضافتها')}</h3>` + market.models.filter((m) => !m.installed).map((m) => cloudRow('ti-sparkles', m.name, `${m.description} · ${gigabytes(m.approx_size_bytes)} · ${m.license}${m.fits_in_memory === false ? ` · ${cloudT('too big for this computer', 'أكبر من ذاكرة هذا الجهاز')}` : ''}`, status.running ? cloudButton('ti-download', cloudT('Download', 'تنزيل'), 'pull', { name: m.name }) : '')).join('') + '</div>';
    main.innerHTML = html;
    if (jobs.some((j) => j.state === 'running')) aminaUi.poll = setTimeout(() => { if (aminaUi.view === 'models') renderAmina(); }, 1500);
  },

  async home(main) {
    const [feeds, home] = await Promise.all([aiApi('GET', '/feeds/settings'), aiApi('GET', '/home')]);
    const list = [];
    if (feeds.weather.enabled) {
      const w = await aiApi('GET', '/weather').catch((e) => ({ error: e.message }));
      list.push(cloudRow('ti-cloud', w.error || `${w.temperature_c}° ${(aminaLang() === 'ar' ? w.description_ar : w.description_en) || ''}`, cloudT('Weather', 'الطقس')));
    }
    if (feeds.news.enabled) {
      const news = await aiApi('GET', '/news').catch((e) => ({ sources: [], error: e.message }));
      if (news.error) list.push(cloudEmpty(news.error));
      for (const failed of news.errors || []) list.push(cloudRow('ti-alert-triangle', failed.url, failed.error));
      for (const source of news.sources) {
        list.push(`<h3 class="ai-title"><bdi>${cloudEsc(source.title || source.url)}</bdi></h3>` + source.items.map((i) => cloudRow('ti-file-text', i.title, i.published, i.link ? `<a class="btn btn-sm" target="_blank" rel="noopener noreferrer" href="${cloudEsc(i.link)}">${cloudT('Read', 'اقرأ')}</a>` : '')).join(''));
      }
    }
    if (home.configured) {
      const { devices } = await aiApi('GET', '/home/devices').catch((e) => { list.push(cloudEmpty(e.message)); return { devices: [] }; });
      list.push(`<h3 class="ai-title">${cloudT('Home', 'البيت')}</h3>` + devices.map((d) => cloudRow('ti-bulb', d.name, d.state, (d.actions || []).filter((a) => a !== 'set_temperature').map((a) => cloudButton('ti-player-play', a.replaceAll('_', ' '), 'device', { id: d.id, do: a })).join(''))).join(''));
    }
    main.innerHTML = `<div class="cloud-list">${list.join('')}</div>` +
      aiForm('feeds', cloudT('Weather and news', 'الطقس والأخبار'),
        `<p class="settings-row-desc">${cloudT('Both are off at first. Once on, this computer asks the services below; your position is sent as you write it, so leave weather off if you do not want to share it.', 'الاثنان متوقفان في البداية. عند تشغيلهما يسأل الجهاز الخدمات أدناه، ويُرسل موقعك كما تكتبه، فأوقف الطقس إن لم ترد مشاركته.')}</p>` +
        aiCheck('weather', cloudT('Weather from open-meteo.com', 'الطقس من open-meteo.com'), feeds.weather.enabled) +
        cloudField('lat', cloudT('Latitude', 'خط العرض'), 'number', feeds.weather.lat ?? '', 'step="any"') + cloudField('lon', cloudT('Longitude', 'خط الطول'), 'number', feeds.weather.lon ?? '', 'step="any"') +
        aiCheck('news', cloudT('News from these feeds', 'الأخبار من هذه المصادر'), feeds.news.enabled) + aiArea('feeds', cloudT('RSS or Atom addresses, one per line', 'عناوين RSS أو Atom، واحد في كل سطر'), feeds.news.feeds.join('\n'), 3), cloudT('Save', 'حفظ')) +
      (home.configured ? cloudButton('ti-unlink', cloudT('Disconnect Home Assistant', 'افصل Home Assistant'), 'unhome')
        : aiForm('home', cloudT('Connect Home Assistant', 'وصل Home Assistant'), cloudField('url', cloudT('Address', 'العنوان'), 'url', 'http://homeassistant.local:8123', 'required') + cloudField('token', cloudT('Long-lived access token', 'رمز وصول طويل الأمد'), 'password', '', 'required autocomplete="off"'), cloudT('Connect', 'وصل')));
  },

  async voice(main) {
    const v = await aiApi('GET', '/voice/settings');
    main.innerHTML = aiForm('voice', cloudT('Voice', 'الصوت'),
      `<p class="settings-row-desc">${cloudT('Speaks with', 'ينطق بـ')}: <bdi>${cloudEsc(v.tts)}</bdi> · ${cloudT('Understands speech with', 'يفهم الكلام بـ')}: ${v.stt === 'text-input-only' ? cloudT('nothing installed yet, so the microphone cannot be used', 'لا شيء مثبت بعد، فلا يمكن استخدام الميكروفون') : `<bdi>${cloudEsc(v.stt)}</bdi>`}</p>` +
      aiSelect('voice', cloudT('Voice', 'الصوت'), [['', cloudT('By language', 'حسب اللغة')], ...v.voices.map((x) => [x.id, `${x.name} (${x.language})`])], v.settings.voice) +
      cloudField('rate', cloudT('Speed (words a minute)', 'السرعة (كلمة في الدقيقة)'), 'number', v.settings.rate, 'min="80" max="450"') +
      cloudField('pitch', cloudT('Pitch', 'الطبقة'), 'number', v.settings.pitch, 'min="0" max="99"'), cloudT('Save', 'حفظ')) +
      cloudButton('ti-volume', cloudT('Listen', 'استمع'), 'sample');
  },
};

const aminaActs = {
  again: () => renderAmina(),
  cancel: ({ id }) => aiApi('DELETE', '/ollama/jobs', { id }),
  use: ({ name }) => aiApi('POST', '/assistant/settings', { model: name, use_model: true }),
  pull: ({ name }) => aiApi('POST', '/ollama/pull', { name }),
  delete: async ({ name }) => { if (await cloudAsk(cloudT(`Delete ${name}?`, `حذف ${name}؟`), '', cloudT('Delete', 'حذف'))) await aiApi('DELETE', '/ollama/model', { name }); },
  device: ({ id, do: action }) => aiApi('POST', '/home/action', { entity_id: id, action }),
  unhome: () => aiApi('DELETE', '/home/settings'),
  sample: async () => { await aminaSpeak(cloudT('Peace be upon you', 'السلام عليكم ورحمة الله')); return 'stay'; },
};

const aminaForms = {
  async task(v) {
    const task = aminaTasks[v.task], out = document.getElementById('amina-output');
    const { task: id, input, ...rest } = v;
    if (rest.max_sentences) rest.max_sentences = Number(rest.max_sentences);
    out.textContent = cloudT('Working…', 'جارٍ العمل…');
    try {
      const answer = await aiApi('POST', task.path || `/${id}`, { ...rest, ...(id === 'email' && { lang: aminaLang() }), [task.field]: input });
      out.textContent = [aminaLines(task.show(answer) ?? answer), answer.note, answer.used_model].filter(Boolean).join('\n\n');
    } catch (e) { out.textContent = ''; throw e; }
    return 'stay';
  },
  async image({ image, question }) {
    const answer = await aiApi('POST', '/image/describe', { image: b64(new Uint8Array(await image.arrayBuffer())), question });
    document.getElementById('amina-output').textContent = answer.description || answer.note;
    return 'stay';
  },
  feeds: (v) => aiApi('POST', '/feeds/settings', { weather: { enabled: Boolean(v.weather), lat: aiNumber(v.lat), lon: aiNumber(v.lon) }, news: { enabled: Boolean(v.news), feeds: v.feeds.split('\n').map((l) => l.trim()).filter(Boolean) } }),
  home: (v) => aiApi('POST', '/home/settings', v),
  voice: (v) => aiApi('POST', '/voice/settings', { voice: v.voice, rate: Number(v.rate), pitch: Number(v.pitch) }),
};

/** Buttons with data-act and forms with data-form inside `root`; the page is drawn again unless 'stay' is answered. */
function aiWire(root, acts, forms, redraw) {
  const run = async (work, button) => {
    if (button) button.disabled = true;
    try { if ((await work()) !== 'stay') await redraw(); } catch (e) { showInsha(e.message, 'danger'); } finally { if (button) button.disabled = false; }
  };
  root.addEventListener('click', (e) => { const b = e.target.closest('[data-act]'); if (b && acts[b.dataset.act]) run(() => acts[b.dataset.act](b.dataset), b); });
  root.addEventListener('submit', (e) => { const f = e.target.closest('[data-form]'); if (!f) return; e.preventDefault(); const values = Object.fromEntries(new FormData(f)); run(() => forms[f.dataset.form](values), f.querySelector('button:not([type])')); });
}

document.addEventListener('DOMContentLoaded', () => {
  aiWire(document.getElementById('amina-main'), aminaActs, aminaForms, () => renderAmina());
  document.getElementById('amina-nav').onclick = (e) => { const b = e.target.closest('[data-view]'); if (b) renderAmina(b.dataset.view); };
  document.getElementById('amina-mode').onchange = (e) => { aminaUi.mode = e.target.value; };
  document.getElementById('amina-form').onsubmit = (e) => { e.preventDefault(); const input = document.getElementById('amina-text-input'); aminaSend(input.value); input.value = ''; };
  document.getElementById('amina-mic').onclick = toggleAminaVoice;
  renderAmina();
  new MutationObserver(() => { document.getElementById('amina-chat-history').replaceChildren(); renderAmina(); }).observe(document.documentElement, { attributes: true, attributeFilter: ['lang'] });
});
window.renderAmina = renderAmina;
