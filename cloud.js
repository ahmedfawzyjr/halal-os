// The Files window: files, documents, messages and calls, passwords, backups and the account,
// all kept by the Halal Cloud service (docs/api-cloud.md). Loaded after app.js and cloud-crypto.js.

const cloudT = (en, ar) => (document.documentElement.lang === 'ar' ? ar : en);
const cloudUi = { view: 'files', folder: '', session: null, query: '', stop: null, identity: null, vault: null, call: null, seenCalls: new Set(), object: null };
try { cloudUi.session = JSON.parse(localStorage.getItem('halal_cloud_session')); } catch { /* not signed in */ }

const cloudBase = () => cloudUi.session?.server || 'http://127.0.0.1:8082';

/** One request. Answers the data, or throws with the server's own message. */
async function cloudApi(method, path, body, options = {}) {
  const raw = body instanceof Blob;
  let res;
  try {
    res = await fetch(cloudBase() + '/api/v1' + path, {
      method, signal: options.signal,
      headers: { ...(cloudUi.session && { Authorization: `Bearer ${cloudUi.session.token}` }), ...(body !== undefined && { 'Content-Type': raw ? body.type || 'application/octet-stream' : 'application/json' }), ...options.headers },
      body: body === undefined ? undefined : raw ? body : JSON.stringify(body),
    });
  } catch (e) {
    if (e.name === 'AbortError') throw e;
    throw new Error(cloudT('Halal Cloud does not answer. Is its service running?', 'خدمة السحابة لا تجيب. هل هي تعمل؟'), { cause: e });
  }
  if (options.blob && res.ok) return res.blob();
  const answer = await res.json().catch(() => ({}));
  if (res.status === 401 && cloudUi.session && !/^\/(auth|privacy\/delete)/.test(path)) { cloudForget(); renderCloud(); }
  if (!res.ok) throw Object.assign(new Error(answer.message || `HTTP ${res.status}`), { status: res.status, data: answer.data });
  return answer.data;
}

function cloudForget() {
  cloudUi.stop?.abort();
  cloudUi.session = cloudUi.identity = cloudUi.vault = null;
  localStorage.removeItem('halal_cloud_session');
}

const cloudDate = (at) => new Date(at).toLocaleString(document.documentElement.lang || undefined, { dateStyle: 'medium', timeStyle: 'short' });
const cloudSize = (n) => `\u2068${formatBytes(n)}\u2069`; // kept left to right inside Arabic
const cloudEsc = (v) => escapeHtml(String(v ?? ''));
const cloudButton = (icon, label, act, data = {}, extra = '') => `<button type="button" class="btn btn-sm ${extra}" data-act="${act}" ${Object.entries(data).map(([k, v]) => `data-${k}="${cloudEsc(v)}"`).join(' ')} title="${cloudEsc(label)}" aria-label="${cloudEsc(label)}"><i class="ti ${icon}" aria-hidden="true"></i>${extra.includes('btn-icon') ? '' : ` ${cloudEsc(label)}`}</button>`;
const cloudRow = (icon, title, desc, actions = '', attrs = '') => `<div class="settings-row cloud-row" ${attrs}><i class="ti ${icon}" aria-hidden="true"></i><div class="settings-row-info"><div class="settings-row-title"><bdi>${cloudEsc(title)}</bdi></div><div class="settings-row-desc">${cloudEsc(desc)}</div></div><div class="cloud-row-actions">${actions}</div></div>`;
const cloudField = (name, label, type = 'text', value = '', attrs = '') => `<label class="cloud-field"><span>${cloudEsc(label)}</span><input class="zakat-text-input" name="${name}" type="${type}" value="${cloudEsc(value)}" ${attrs}></label>`;
const cloudEmpty = (text) => `<p class="cloud-empty">${cloudEsc(text)}</p>`;

/** A small form in the window; resolves with its values, or null when cancelled. */
function cloudAsk(title, fields, ok = cloudT('OK', 'موافق')) {
  return new Promise((resolve) => {
    const box = document.createElement('dialog');
    box.className = 'cloud-dialog glass-panel-elevated';
    box.innerHTML = `<form method="dialog"><h3>${cloudEsc(title)}</h3>${fields}<div class="cloud-row-actions"><button type="button" class="btn btn-sm" data-cancel>${cloudT('Cancel', 'إلغاء')}</button><button type="submit" class="btn btn-sm btn-primary" value="ok">${cloudEsc(ok)}</button></div></form>`;
    box.querySelector('[data-cancel]').onclick = () => box.close();
    box.onclose = () => { resolve(box.returnValue === 'ok' ? Object.fromEntries(new FormData(box.querySelector('form'))) : null); box.remove(); };
    document.body.appendChild(box);
    box.showModal();
  });
}

const cloudViews = {
  files: { icon: 'ti-folder', name: () => cloudT('My files', 'ملفاتي') },
  shared: { icon: 'ti-users', name: () => cloudT('Shared with me', 'مشارك معي') },
  documents: { icon: 'ti-file-text', name: () => cloudT('Documents', 'المستندات') },
  messages: { icon: 'ti-message', name: () => cloudT('Messages and calls', 'الرسائل والمكالمات') },
  passwords: { icon: 'ti-lock', name: () => cloudT('Passwords', 'كلمات المرور') },
  backups: { icon: 'ti-history', name: () => cloudT('Backups', 'النسخ الاحتياطي') },
  account: { icon: 'ti-user', name: () => cloudT('Account and privacy', 'الحساب والخصوصية') },
};

function selectCloudView(view) {
  cloudUi.view = view;
  cloudUi.query = '';
  cloudUi.open = null;
  return renderCloud();
}

async function renderCloud(quiet = false) {
  const nav = document.getElementById('cloud-nav'), main = document.getElementById('cloud-main');
  if (!nav || !main) return;
  const flush = cloudUi.flush;
  cloudUi.flush = null;
  if (flush) await flush(); // the document that was being written
  cloudUi.stop?.abort();
  const { signal } = (cloudUi.stop = new AbortController());
  if (cloudUi.object) { URL.revokeObjectURL(cloudUi.object); cloudUi.object = null; }
  nav.innerHTML = Object.entries(cloudViews).map(([id, v]) => `<button type="button" class="files-sidebar-item${id === cloudUi.view ? ' active' : ''}" data-act="view" data-view="${id}"${id === cloudUi.view ? ' aria-current="page"' : ''}><i class="ti ${v.icon}" aria-hidden="true"></i> ${v.name()}</button>`).join('') +
    `<div class="files-disk-widget" id="cloud-usage"></div><button type="button" class="files-sidebar-item" data-act="local"><i class="ti ti-folders" aria-hidden="true"></i> ${cloudT('Files on this computer', 'ملفات هذا الجهاز')}</button>`;
  if (!cloudUi.session) { renderCloudSignIn(main); return; }
  if (cloudUi.link) { const [file, link] = cloudUi.link; cloudUi.link = null; cloudApi('DELETE', `/files/${file}/links/${link}`).catch(() => {}); }
  if (!quiet) main.innerHTML = cloudEmpty(cloudT('Loading…', 'جارٍ التحميل…'));
  try {
    await cloudRender[cloudUi.view](main, signal);
    if (!signal.aborted) await cloudUsage();
  } catch (e) {
    if (e.name !== 'AbortError' && !signal.aborted && cloudUi.session) main.innerHTML = cloudEmpty(e.message) + cloudButton('ti-refresh', cloudT('Try again', 'أعد المحاولة'), 'reload');
  }
}

async function cloudUsage() {
  const { used_bytes: used, quota_bytes: quota } = await cloudApi('GET', '/storage/usage');
  const box = document.getElementById('cloud-usage');
  if (box) box.innerHTML = `<div class="fdw-header"><span>${cloudT('Cloud space', 'مساحة السحابة')}</span><strong>${Math.round((used / quota) * 100)}%</strong></div><progress max="${quota}" value="${used}" aria-label="${cloudT('Space used', 'المساحة المستخدمة')}"></progress><div class="fdw-footer"><bdi>${formatBytes(used)}</bdi> / <bdi>${formatBytes(quota)}</bdi></div>`;
}

function renderCloudSignIn(main) {
  main.innerHTML = `<form class="cloud-form" data-form="signin"><h3>${cloudT('Halal Cloud', 'السحابة')}</h3>
    <p class="settings-row-desc">${cloudT('The cloud runs on this computer, or on a server that you choose. Nothing leaves this computer until you change the address.', 'تعمل السحابة على هذا الجهاز، أو على خادم تختاره أنت. لا يخرج شيء من الجهاز ما لم تغيّر العنوان.')}</p>
    ${cloudField('username', cloudT('Name', 'الاسم'), 'text', '', 'required autocomplete="username"')}
    ${cloudField('password', cloudT('Password', 'كلمة المرور'), 'password', '', 'required autocomplete="current-password"')}
    ${cloudField('code', cloudT('Code from your authenticator, if you use one', 'رمز تطبيق المصادقة إن كنت تستخدمه'), 'text', '', 'inputmode="numeric" autocomplete="one-time-code"')}
    ${cloudField('server', cloudT('Server', 'الخادم'), 'url', 'http://127.0.0.1:8082', 'required')}
    <div class="cloud-row-actions"><button class="btn btn-primary" name="go" value="login">${cloudT('Sign in', 'دخول')}</button><button class="btn" name="go" value="register">${cloudT('Create account', 'إنشاء حساب')}</button><button class="btn" type="button" data-act="recover">${cloudT('Forgot password', 'نسيت كلمة المرور')}</button></div></form>`;
}

function cloudServer(value) {
  const address = new URL(value);
  if (address.protocol !== 'https:' && !['127.0.0.1', 'localhost'].includes(address.hostname)) throw new Error(cloudT('Use an https address, so that the password is not sent in the open', 'استخدم عنوان https حتى لا تُرسل كلمة المرور مكشوفة'));
  return address.origin;
}

async function cloudSignInWith({ username, password, code, server, go }) {
  const origin = cloudServer(server);
  cloudUi.session = { server: origin, username, token: '' };
  try {
    if (go === 'register') await cloudApi('POST', '/auth/register', { username, password });
    const { token } = await cloudApi('POST', '/auth/login', { username, password, ...(code && { totp_code: code }) });
    cloudUi.session.token = token;
  } catch (e) { cloudForget(); throw e; }
  localStorage.setItem('halal_cloud_session', JSON.stringify(cloudUi.session));
  listenForCalls();
  await renderCloud();
}

// --- Views ----------------------------------------------------------------------------------------
const cloudIcon = (type) => (type.startsWith('image/') ? 'ti-photo' : type.startsWith('audio/') ? 'ti-music' : type.startsWith('video/') ? 'ti-video' : type === 'application/pdf' ? 'ti-file-type-pdf' : 'ti-file');

function cloudFileRows(files, mine) {
  return files.map((f) => cloudRow(cloudIcon(f.content_type), mine ? f.path.slice(cloudUi.folder.length) : f.path,
    `${cloudSize(f.size)} · ${cloudDate(f.modified_at)}${mine ? '' : ` · ${f.owner}`}`,
    cloudButton('ti-eye', cloudT('Open', 'فتح'), 'open', { id: f.id, type: f.content_type, name: f.path }, 'btn-icon') + cloudButton('ti-download', cloudT('Download', 'تنزيل'), 'download', { id: f.id, name: f.path }, 'btn-icon') +
    (mine ? cloudButton('ti-share', cloudT('Share', 'مشاركة'), 'share', { id: f.id, name: f.path }, 'btn-icon') + cloudButton('ti-pencil', cloudT('Rename or move', 'إعادة تسمية أو نقل'), 'rename', { id: f.id, name: f.path }, 'btn-icon') + cloudButton('ti-trash', cloudT('Delete', 'حذف'), 'delete', { id: f.id, name: f.path }, 'btn-icon') : ''), `data-file="${cloudEsc(f.path)}"`)).join('');
}

const groupEnd = (chat) => (chat.members.some((m) => m.username === cloudUi.session.username && m.role === 'owner') ? cloudButton('ti-trash', cloudT('Delete group', 'حذف المجموعة'), 'group-leave', { id: chat.id, owner: 1 }, 'btn-icon') : cloudButton('ti-logout', cloudT('Leave group', 'مغادرة المجموعة'), 'group-leave', { id: chat.id }, 'btn-icon'));

const cloudRender = {
  async files(main, signal) {
    const { files } = await cloudApi('GET', '/files', undefined, { signal });
    const inside = files.filter((f) => f.path.startsWith(cloudUi.folder));
    const query = cloudUi.query.toLowerCase();
    const folders = new Map(), here = [];
    for (const f of inside) {
      const rest = f.path.slice(cloudUi.folder.length), cut = rest.indexOf('/');
      if (query) { if (rest.toLowerCase().includes(query)) here.push(f); } else if (cut < 0) here.push(f); else folders.set(rest.slice(0, cut), (folders.get(rest.slice(0, cut)) || 0) + 1);
    }
    const crumbs = cloudUi.folder.split('/').filter(Boolean);
    main.innerHTML = `<div class="files-toolbar"><nav class="files-path" aria-label="${cloudT('Folder', 'المجلد')}"><button type="button" class="cloud-crumb" data-act="folder" data-folder="">${cloudT('My files', 'ملفاتي')}</button>${crumbs.map((c, i) => ` / <button type="button" class="cloud-crumb" data-act="folder" data-folder="${cloudEsc(crumbs.slice(0, i + 1).join('/') + '/')}">${cloudEsc(c)}</button>`).join('')}</nav>
      <input type="search" class="files-search-bar" data-input="search" value="${cloudEsc(cloudUi.query)}" placeholder="${cloudT('Find a file', 'ابحث عن ملف')}" aria-label="${cloudT('Find a file', 'ابحث عن ملف')}">
      <label class="btn btn-sm btn-primary"><i class="ti ti-upload" aria-hidden="true"></i> ${cloudT('Upload', 'رفع')}<input type="file" multiple data-input="upload" class="cloud-file-input"></label></div>
      <div class="cloud-list" data-drop>${[...folders].sort().map(([name, n]) => `<button type="button" class="settings-row cloud-row" data-act="folder" data-folder="${cloudEsc(cloudUi.folder + name + '/')}"><i class="ti ti-folder" aria-hidden="true"></i><span class="settings-row-info"><span class="settings-row-title"><bdi>${cloudEsc(name)}</bdi></span><span class="settings-row-desc">${n} ${cloudT('files', 'ملفات')}</span></span></button>`).join('')}${cloudFileRows(here, true)}${folders.size + here.length ? '' : cloudEmpty(query ? cloudT('No file has this name.', 'لا ملف بهذا الاسم.') : cloudT('No files yet. Drop files here or press Upload. A name such as Photos/eid.jpg makes a folder.', 'لا ملفات بعد. أفلت الملفات هنا أو اضغط رفع.'))}</div>`;
    if (cloudUi.focusSearch) { const s = main.querySelector('[data-input="search"]'); s.focus(); s.setSelectionRange(s.value.length, s.value.length); cloudUi.focusSearch = false; }
  },

  async shared(main, signal) {
    const { files } = await cloudApi('GET', '/files?shared=true', undefined, { signal });
    main.innerHTML = `<div class="cloud-list">${cloudFileRows(files, false) || cloudEmpty(cloudT('Nobody has shared a file with you.', 'لم يشاركك أحد ملفًا.'))}</div>`;
  },

  async documents(main, signal) {
    if (cloudUi.open) { await cloudEditor(main, signal); return; }
    const { documents } = await cloudApi('GET', '/documents', undefined, { signal });
    main.innerHTML = `<div class="files-toolbar"><span class="files-path">${cloudViews.documents.name()}</span>${cloudButton('ti-plus', cloudT('New document', 'مستند جديد'), 'doc-new', {}, 'btn-primary')}</div><div class="cloud-list">${documents.map((d) => cloudRow('ti-file-text', d.title || cloudT('Untitled', 'بلا عنوان'), `${d.owner} · ${cloudT('revision', 'مراجعة')} ${d.revision}`,
      cloudButton('ti-pencil', cloudT('Open', 'فتح'), 'doc-open', { id: d.id }) + (d.owner === cloudUi.session.username ? cloudButton('ti-share', cloudT('Share', 'مشاركة'), 'doc-share', { id: d.id }, 'btn-icon') + cloudButton('ti-trash', cloudT('Delete', 'حذف'), 'doc-delete', { id: d.id }, 'btn-icon') : ''))).join('') || cloudEmpty(cloudT('No documents yet.', 'لا مستندات بعد.'))}</div>`;
  },

  async messages(main, signal) {
    const id = await cloudIdentity();
    await receiveMessages(id);
    const [{ chats }, threads] = [await cloudApi('GET', '/chats', undefined, { signal }), (await cloudKeep.get('messages', id.account)) || {}];
    for (const c of chats) threads[`#${c.id}`] ??= [];
    const people = Object.keys(threads).sort((a, b) => (threads[b].at(-1)?.at || '').localeCompare(threads[a].at(-1)?.at || ''));
    const open = cloudUi.open && (threads[cloudUi.open] || !cloudUi.open.startsWith('#')) ? cloudUi.open : people[0];
    cloudUi.open = open;
    const chat = open?.startsWith('#') && chats.find((c) => `#${c.id}` === open);
    const title = (key) => (key.startsWith('#') ? chats.find((c) => `#${c.id}` === key)?.name || cloudT('A group you left', 'مجموعة غادرتها') : key);
    main.innerHTML = `<div class="cloud-chat"><div class="cloud-people">${cloudButton('ti-plus', cloudT('New message', 'رسالة جديدة'), 'msg-new', {}, 'btn-primary')}${cloudButton('ti-users', cloudT('New group', 'مجموعة جديدة'), 'group-new')}
      ${people.map((p) => `<button type="button" class="files-sidebar-item${p === open ? ' active' : ''}" data-act="msg-open" data-id="${cloudEsc(p)}"><i class="ti ${p.startsWith('#') ? 'ti-users' : 'ti-user'}" aria-hidden="true"></i> ${cloudEsc(title(p))}</button>`).join('')}</div>
      <div class="cloud-thread">${open ? `<div class="files-toolbar"><strong>${cloudEsc(title(open))}</strong><span class="cloud-row-actions">${cloudButton('ti-phone', cloudT('Voice call', 'مكالمة صوتية'), 'call', { kind: 'voice' }, 'btn-icon')}${cloudButton('ti-video', cloudT('Video call', 'مكالمة مرئية'), 'call', { kind: 'video' }, 'btn-icon')}${cloudButton('ti-screen-share', cloudT('Share screen', 'مشاركة الشاشة'), 'call', { kind: 'screen' }, 'btn-icon')}${chat ? groupEnd(chat) : cloudButton('ti-fingerprint', cloudT('Check the key', 'تحقق من المفتاح'), 'msg-key', { id: open }, 'btn-icon')}</span></div>
        <div class="cloud-bubbles" role="log" aria-label="${cloudT('Messages', 'الرسائل')}">${threads[open]?.map((m) => `<div class="cloud-bubble${m.mine ? ' mine' : ''}"><div>${m.error ? `<em>${cloudEsc(m.error)}</em>` : cloudEsc(m.text)}</div>${(m.files || []).map((f) => cloudButton('ti-download', f.name, 'msg-file', { id: f.id, message: m.id, chat: chat ? chat.id : '', name: f.name })).join('')}<small>${m.mine || !chat ? '' : `${cloudEsc(m.from)} · `}${cloudDate(m.at)}</small></div>`).join('') || cloudEmpty(cloudT('No messages yet. They are encrypted on this computer; the server cannot read them.', 'لا رسائل بعد. تُشفّر على هذا الجهاز ولا يستطيع الخادم قراءتها.'))}</div>
        <form class="cloud-send" data-form="message"><input class="zakat-text-input" name="text" aria-label="${cloudT('Message', 'الرسالة')}" placeholder="${cloudT('Message', 'الرسالة')}" autocomplete="off"><label class="btn btn-icon" title="${cloudT('Attach a file', 'إرفاق ملف')}"><i class="ti ti-paperclip" aria-hidden="true"></i><input type="file" name="file" class="cloud-file-input" aria-label="${cloudT('Attach a file', 'إرفاق ملف')}"></label><button class="btn btn-primary">${cloudT('Send', 'إرسال')}</button></form>` : cloudEmpty(cloudT('Write to someone who has an account on the same server.', 'اكتب إلى شخص له حساب على الخادم نفسه.'))}</div></div>`;
    const log = main.querySelector('.cloud-bubbles');
    if (log) log.scrollTop = log.scrollHeight;
    const box = main.querySelector('.cloud-send');
    if (box && cloudUi.draft) { box.elements.text.value = cloudUi.draft; box.elements.text.focus(); }
    cloudUi.draft = '';
    cloudWatchMessages(id, signal);
  },

  async passwords(main) {
    if (!cloudUi.vault) {
      const stored = await cloudApi('GET', '/vault').catch((e) => { if (e.status === 404) return null; throw e; });
      main.innerHTML = `<form class="cloud-form" data-form="unlock"><h3>${stored ? cloudT('Open your passwords', 'افتح كلمات المرور') : cloudT('Keep passwords here', 'احفظ كلمات المرور هنا')}</h3><p class="settings-row-desc">${cloudT('They are encrypted on this computer with a passphrase that is never sent. Nobody can recover it for you.', 'تُشفّر على هذا الجهاز بعبارة سر لا تُرسل أبدًا. لا يستطيع أحد استعادتها لك.')}</p>${cloudField('passphrase', cloudT('Passphrase', 'عبارة السر'), 'password', '', 'required minlength="10" autocomplete="off"')}${stored ? '' : cloudField('again', cloudT('The same passphrase again', 'أعد كتابتها'), 'password', '', 'required autocomplete="off"')}<button class="btn btn-primary">${stored ? cloudT('Open', 'فتح') : cloudT('Create', 'إنشاء')}</button></form>`;
      cloudUi.storedVault = stored;
      return;
    }
    const items = cloudUi.vault.data.items;
    main.innerHTML = `<div class="files-toolbar"><span class="files-path">${cloudViews.passwords.name()}</span>${cloudButton('ti-plus', cloudT('Add', 'إضافة'), 'pass-add', {}, 'btn-primary')}${cloudButton('ti-lock', cloudT('Lock', 'قفل'), 'pass-lock')}</div><div class="cloud-list">${items.map((p, i) => cloudRow('ti-key', p.site, p.user, cloudButton('ti-copy', cloudT('Copy password', 'نسخ كلمة المرور'), 'pass-copy', { i }) + cloudButton('ti-pencil', cloudT('Change', 'تعديل'), 'pass-edit', { i }, 'btn-icon') + cloudButton('ti-trash', cloudT('Delete', 'حذف'), 'pass-delete', { i }, 'btn-icon'))).join('') || cloudEmpty(cloudT('No passwords yet.', 'لا كلمات مرور بعد.'))}</div>
      ${settingsGroup(settingsRow(cloudT('Reading places, bookmarks and zakat records', 'مواضع القراءة والعلامات وسجلات الزكاة'), cloudUi.vault.data.desktop ? `${cloudT('Saved', 'حُفظت')} ${cloudDate(cloudUi.vault.data.desktop.at)}` : cloudT('Not saved yet. They are encrypted together with the passwords.', 'لم تُحفظ بعد. تُشفّر مع كلمات المرور.'), `<span class="cloud-row-actions">${cloudButton('ti-cloud-upload', cloudT('Save', 'حفظ'), 'desk-save')}${cloudUi.vault.data.desktop ? cloudButton('ti-cloud-download', cloudT('Bring here', 'استعادة هنا'), 'desk-load') : ''}</span>`))}`;
  },

  async backups(main, signal) {
    const [{ backups, available_targets: targets }, plan] = await Promise.all([cloudApi('GET', '/backups', undefined, { signal }), cloudApi('GET', '/backups/schedule', undefined, { signal })]);
    const options = (chosen) => targets.map((t) => `<option${t === chosen ? ' selected' : ''}>${cloudEsc(t)}</option>`).join('');
    main.innerHTML = `<div class="files-toolbar"><span class="files-path">${cloudViews.backups.name()}</span><select class="files-tag-select" id="cloud-target" aria-label="${cloudT('Where to', 'المكان')}">${options(plan.target)}</select>${cloudButton('ti-refresh', cloudT('Back up now', 'انسخ الآن'), 'backup-now', {}, 'btn-primary')}</div>
      <div class="cloud-list"><form class="cloud-form cloud-inline" data-form="schedule"><label><input type="checkbox" name="enabled"${plan.enabled ? ' checked' : ''}> ${cloudT('Back up by itself', 'نسخ تلقائي')}</label>${cloudField('hours', cloudT('every … hours', 'كل … ساعة'), 'number', Math.round((plan.interval_minutes || 1440) / 60), 'min="1" max="720"')}${cloudField('keep', cloudT('keep the last', 'احتفظ بآخر'), 'number', plan.keep || 7, 'min="1" max="365"')}<button class="btn btn-sm">${cloudT('Save', 'حفظ')}</button>${plan.last_error ? `<em>${cloudEsc(plan.last_error)}</em>` : ''}</form>
      ${[...backups].reverse().map((b) => cloudRow('ti-archive', cloudDate(b.created_at), `${b.target} · ${b.kind === 'full' ? cloudT('full', 'كاملة') : cloudT('incremental', 'تزايدية')}${b.automatic ? ` · ${cloudT('automatic', 'تلقائية')}` : ''}`, cloudButton('ti-history', cloudT('Restore', 'استعادة'), 'backup-restore', { id: b.id }) + cloudButton('ti-trash', cloudT('Delete', 'حذف'), 'backup-delete', { id: b.id }, 'btn-icon'))).join('') || cloudEmpty(cloudT('No backups yet.', 'لا نسخ بعد.'))}</div>`;
  },

  async account(main, signal) {
    const get = (path) => cloudApi('GET', path, undefined, { signal });
    const [profile, settings, { events }, { accounts }, { invitations }] = await Promise.all([get('/profile'), get('/privacy/settings'), get('/privacy/activity'), get('/accounts'), get('/invitations')]);
    const who = (name, label) => `<label class="cloud-field"><span>${label}</span><select class="zakat-text-input" name="${name}">${[['everyone', cloudT('everyone', 'الجميع')], ['accounts', cloudT('my family or organization', 'عائلتي أو مؤسستي')], ['nobody', cloudT('nobody', 'لا أحد')]].map(([v, t]) => `<option value="${v}"${settings[name] === v ? ' selected' : ''}>${t}</option>`).join('')}</select></label>`;
    const check = (name, label) => `<label><input type="checkbox" name="${name}"${settings[name] ? ' checked' : ''}> ${label}</label>`;
    main.innerHTML = `<div class="cloud-list">
      <form class="cloud-form" data-form="profile"><h3>${cloudEsc(cloudUi.session.username)}</h3>${cloudField('display_name', cloudT('Shown name', 'الاسم المعروض'), 'text', profile.profile.display_name)}${cloudField('email', cloudT('Email', 'البريد'), 'email', profile.profile.email)}<div class="cloud-row-actions"><button class="btn btn-sm btn-primary">${cloudT('Save', 'حفظ')}</button>${cloudButton('ti-key', cloudT('Change password', 'تغيير كلمة المرور'), 'password')}${cloudButton('ti-shield-lock', cloudT('Two-step sign-in', 'الدخول بخطوتين'), 'mfa')}${cloudButton('ti-lifebuoy', cloudT('Recovery codes', 'رموز الاستعادة'), 'codes')}${cloudButton('ti-logout', cloudT('Sign out', 'خروج'), 'signout')}</div></form>
      <form class="cloud-form" data-form="privacy"><h3>${cloudT('Privacy', 'الخصوصية')}</h3>${check('discoverable', cloudT('Others can find me by name', 'يمكن للآخرين إيجادي بالاسم'))}${check('show_email', cloudT('Others can see my email', 'يمكن للآخرين رؤية بريدي'))}${check('require_encrypted_sync', cloudT('Refuse sync data that is not encrypted', 'ارفض بيانات المزامنة غير المشفرة'))}${who('allow_messages_from', cloudT('Messages from', 'الرسائل من'))}${who('allow_shares_from', cloudT('Shared files from', 'الملفات المشاركة من'))}${who('allow_invites_from', cloudT('Invitations from', 'الدعوات من'))}${cloudField('message_retention_days', cloudT('Delete messages on the server after (days, 0 = keep)', 'احذف الرسائل من الخادم بعد (أيام، 0 = إبقاء)'), 'number', settings.message_retention_days || 0, 'min="0" max="3650"')}<button class="btn btn-sm btn-primary">${cloudT('Save', 'حفظ')}</button></form>
      <h3>${cloudT('Family and organization', 'العائلة والمؤسسة')}</h3>${invitations.map((i) => cloudRow('ti-mail', i.account_name, `${i.invited_by} · ${i.role}`, cloudButton('ti-check', cloudT('Accept', 'قبول'), 'invite-yes', { id: i.id }) + cloudButton('ti-x', cloudT('Decline', 'رفض'), 'invite-no', { id: i.id }))).join('')}${accounts.map((a) => cloudRow('ti-users', a.name, a.members.map((m) => m.username).join(', '), a.role === 'member' ? '' : cloudButton('ti-plus', cloudT('Invite', 'دعوة'), 'invite', { id: a.id }))).join('')}${cloudButton('ti-plus', cloudT('New family or organization', 'عائلة أو مؤسسة جديدة'), 'team-new')}
      <h3>${cloudT('Your data', 'بياناتك')}</h3><div class="cloud-row-actions">${cloudButton('ti-download', cloudT('Download everything', 'نزّل كل شيء'), 'export')}${cloudButton('ti-trash', cloudT('Delete the account', 'حذف الحساب'), 'erase', {}, 'btn-danger')}</div>
      <details><summary>${cloudT('What happened in this account', 'ما حدث في هذا الحساب')}</summary>${[...events].reverse().slice(0, 50).map((e) => `<div class="settings-row-desc">${cloudDate(e.at)} — ${cloudEsc(e.event)} ${cloudEsc(e.detail)}</div>`).join('')}</details></div>`;
  },
};

/** Shows new messages while the thread is open, and keeps what the person is writing. */
async function cloudWatchMessages(id, signal) {
  let waiting = false;
  while (!signal.aborted) {
    await new Promise((resolve) => setTimeout(resolve, 3000));
    if (signal.aborted || !document.getElementById('cloud-main').getClientRects().length) continue;
    try { waiting = (await receiveMessages(id)) || waiting; } catch { continue; }
    const form = document.querySelector('#cloud-main .cloud-send');
    if (!waiting || signal.aborted || document.querySelector('.cloud-dialog') || form?.elements.file.files.length) continue;
    cloudUi.draft = form?.elements.text.value || '';
    renderCloud(true);
    return;
  }
}

// --- Documents that several people write at once -----------------------------------------------------
/** The smallest single replacement that turns `a` into `b`, in UTF-8 bytes as the server counts. */
function cloudEdit(a, b) {
  const x = [...a], y = [...b];
  let start = 0, end = 0;
  while (start < x.length && start < y.length && x[start] === y[start]) start++;
  while (end < x.length - start && end < y.length - start && x[x.length - 1 - end] === y[y.length - 1 - end]) end++;
  return { start, removed: x.length - start - end, inserted: y.slice(start, y.length - end), x, y };
}
/** Applies what we changed since `base` to the newer text of someone else. */
function cloudMerge(base, mine, theirs) {
  const e = cloudEdit(base, mine), t = cloudEdit(base, theirs);
  const shift = t.start + t.removed <= e.start ? t.inserted.length - t.removed : 0;
  const overlap = !(t.start + t.removed <= e.start || e.start + e.removed <= t.start);
  const at = e.start + shift, out = [...theirs];
  out.splice(at, overlap ? 0 : e.removed, ...e.inserted); // where both changed the same words, both stay
  return out.join('');
}

async function cloudEditor(main, signal) {
  const id = cloudUi.open;
  let doc = await cloudApi('GET', `/documents/${id}`, undefined, { signal });
  main.innerHTML = `<div class="files-toolbar">${cloudButton('ti-arrow-left', cloudT('Documents', 'المستندات'), 'doc-close')}<input class="files-search-bar" id="cloud-doc-title" aria-label="${cloudT('Title', 'العنوان')}" value="${cloudEsc(doc.title)}"><span class="settings-row-desc" id="cloud-doc-state" role="status"></span>${cloudButton('ti-history', cloudT('Older versions', 'نسخ أقدم'), 'doc-history', { id })}</div><textarea id="cloud-doc-text" class="cloud-editor" dir="auto" aria-label="${cloudT('Document', 'المستند')}"></textarea>`;
  const text = main.querySelector('textarea'), title = main.querySelector('#cloud-doc-title'), state = main.querySelector('#cloud-doc-state');
  text.value = doc.content;
  let timer = 0, saving = false, running = Promise.resolve();
  const show = (t) => { state.textContent = t; };
  const take = (newer) => {
    const mine = text.value, at = text.selectionStart;
    if (mine !== newer.content) {
      text.value = mine === doc.content ? newer.content : cloudMerge(doc.content, mine, newer.content);
      const moved = cloudEdit(doc.content, newer.content);
      const shift = [...mine.slice(0, at)].length >= moved.start ? moved.inserted.join('').length - moved.x.slice(moved.start, moved.start + moved.removed).join('').length : 0;
      if (document.activeElement === text) text.setSelectionRange(Math.max(0, at + shift), Math.max(0, at + shift));
    }
    if (title.value === doc.title) title.value = newer.title;
    doc = newer;
  };
  const save = () => (running = running.then(send));
  const send = async () => {
    if (signal.aborted || (text.value === doc.content && title.value === doc.title)) return;
    saving = true;
    const sent = { content: text.value, title: title.value };
    try {
      const saved = await cloudApi('PUT', `/documents/${id}`, { base_revision: doc.revision, ...sent });
      doc = { ...doc, ...sent, revision: saved.revision };
      show(cloudT('Saved', 'حُفظ'));
    } catch (e) {
      if (e.status === 409 && e.data) take(e.data); else { show(e.message); saving = false; return; }
    }
    saving = false;
    if (text.value !== doc.content || title.value !== doc.title) timer = setTimeout(save, 300);
  };
  cloudUi.flush = () => { clearTimeout(timer); return save(); }; // never rejects: errors are shown
  const later = () => { show(cloudT('Writing…', 'يُكتب…')); clearTimeout(timer); timer = setTimeout(save, 700); };
  text.oninput = title.oninput = later;
  if (!doc.permission || doc.permission !== 'read') text.focus(); else text.readOnly = title.readOnly = true;
  (async () => {
    while (!signal.aborted) {
      try {
        const newer = await cloudApi('GET', `/documents/${id}?after=${doc.revision}&wait=25`, undefined, { signal });
        if (newer.revision > doc.revision && !saving) { take(newer); show(`${cloudT('Changed by', 'عدّله')} ${newer.author || newer.owner}`); } else if (saving) await new Promise((r) => setTimeout(r, 200));
      } catch (e) { if (signal.aborted || !cloudUi.session) return; show(e.message); await new Promise((r) => setTimeout(r, 5000)); }
    }
  })();
}

// --- Encrypted messages ---------------------------------------------------------------------------------
async function cloudIdentity() {
  const account = `${cloudUi.session.username} ${cloudUi.session.server}`;
  if (cloudUi.identity?.account !== account) {
    const id = await CloudIdentity.open(account);
    await cloudApi('PUT', '/keys', await id.bundle());
    cloudUi.identity = id;
  }
  return cloudUi.identity;
}

const sealFor = async (id, to, text) => id.seal(to, text, await cloudApi('GET', `/users/${encodeURIComponent(to)}/keys`));
const packText = (text, files) => (files.length ? `\u0001${JSON.stringify({ text, files })}` : text);
const unpackText = (raw) => { if (raw[0] === '\u0001') { try { const m = JSON.parse(raw.slice(1)); return { text: String(m.text), files: m.files.map((f) => ({ id: String(f.id), name: String(f.name) })) }; } catch { /* plain text */ } } return { text: raw, files: [] }; };

let receiving = null;
/** Opens what is new and stores it here; every message can be opened only once. */
function receiveMessages(id) {
  return (receiving ??= (async () => {
    const threads = (await cloudKeep.get('messages', id.account)) || {}, me = cloudUi.session.username;
    let added = false;
    const add = async (key, m, sealed) => {
      const list = (threads[key] ??= []);
      if (list.some((x) => x.id === m.id)) return;
      let body;
      try { body = unpackText(await id.open(m.from, sealed)); } catch (e) { body = { error: e.message || cloudT('This message could not be opened', 'تعذر فتح الرسالة'), keyChanged: e.keyChanged }; }
      list.push({ id: m.id, from: m.from, at: m.sent_at, ...body });
      added = true;
      list.sort((a, b) => a.at.localeCompare(b.at));
      await cloudKeep.put('messages', id.account, threads); // the key is gone now, so keep the text at once
    };
    for (const m of (await cloudApi('GET', '/messages/inbox')).messages) if (m.to === me && m.from !== me) await add(m.from, m, m.ciphertext);
    for (const c of (await cloudApi('GET', '/chats')).chats) {
      const last = (threads[`#${c.id}`] || []).reduce((n, m) => Math.max(n, m.id), 0);
      if (c.last_message_id <= last) continue;
      for (const m of (await cloudApi('GET', `/chats/${c.id}/messages?after=${last}`)).messages) {
        let mine = '';
        try { mine = JSON.parse(new TextDecoder().decode(unb64(m.ciphertext)))[me] || ''; } catch { /* another client */ }
        if (m.from !== me) await add(`#${c.id}`, m, mine);
      }
    }
    return added;
  })().finally(() => { receiving = null; }));
}

async function sendMessage(to, text, file) {
  const id = await cloudIdentity(), files = [];
  if (file?.size) {
    const stored = await cloudApi('PUT', `/files?path=${encodeURIComponent(`Sent/${Date.now()}-${file.name}`)}`, file);
    files.push({ id: stored.id, name: file.name });
  }
  const body = packText(text, files), attachments = files.map((f) => f.id);
  let sent;
  if (to.startsWith('#')) {
    const chat = (await cloudApi('GET', '/chats')).chats.find((c) => `#${c.id}` === to);
    const sealed = {};
    for (const m of chat.members.map((x) => x.username)) if (m !== cloudUi.session.username) sealed[m] = (await sealFor(id, m, body)).ciphertext;
    sent = await cloudApi('POST', `/chats/${chat.id}/messages`, { key_epoch: chat.key_epoch, ciphertext: b64(utf8(JSON.stringify(sealed))), nonce: b64(crypto.getRandomValues(new Uint8Array(12))), attachments });
  } else {
    sent = await cloudApi('POST', '/messages/send', { to, ...(await sealFor(id, to, body)), attachments });
  }
  await receiving;
  const threads = (await cloudKeep.get('messages', id.account)) || {};
  (threads[to] ??= []).push({ id: sent?.id ?? Date.now(), from: cloudUi.session.username, mine: true, text, files, at: sent?.sent_at || new Date().toISOString() });
  await cloudKeep.put('messages', id.account, threads);
}

// --- Calls: WebRTC between the people, signalled by the server ----------------------------------------------
async function callMedia(kind) {
  const wanted = { audio: true, video: kind === 'video' };
  if (kind !== 'screen') return navigator.mediaDevices.getUserMedia(wanted);
  const screenStream = await navigator.mediaDevices.getDisplayMedia({ video: true });
  try { (await navigator.mediaDevices.getUserMedia({ audio: true })).getAudioTracks().forEach((t) => screenStream.addTrack(t)); } catch { /* a screen without a voice */ }
  return screenStream;
}

async function startCall(room, media) {
  const { ice_servers: iceServers } = await cloudApi('GET', '/calls/ice-servers');
  const call = (cloudUi.call = { room, media, peers: new Map(), stop: new AbortController() });
  const box = document.createElement('div');
  box.className = 'cloud-call glass-panel-elevated';
  box.setAttribute('role', 'dialog');
  box.setAttribute('aria-label', cloudT('Call', 'مكالمة'));
  box.innerHTML = `<div class="cloud-call-videos"><video autoplay playsinline muted data-me></video></div><div class="cloud-row-actions"><span role="status">${cloudT('Waiting for an answer…', 'بانتظار الرد…')}</span><button type="button" class="btn btn-sm" data-mute aria-pressed="false">${cloudT('Mute', 'كتم')}</button><button type="button" class="btn btn-sm btn-danger" data-end>${cloudT('End call', 'إنهاء')}</button></div>`;
  box.querySelector('[data-me]').srcObject = media;
  box.querySelector('[data-end]').onclick = () => endCall();
  box.querySelector('[data-mute]').onclick = (e) => { const on = e.target.getAttribute('aria-pressed') !== 'true'; media.getAudioTracks().forEach((t) => { t.enabled = !on; }); e.target.setAttribute('aria-pressed', String(on)); };
  document.body.appendChild(box);
  call.box = box;
  const signal = (to, type, payload) => cloudApi('POST', `/calls/${room.id}/signals`, { to, type, payload: JSON.stringify(payload) }).catch(() => {});
  const peer = (name) => {
    if (call.peers.has(name)) return call.peers.get(name);
    const pc = new RTCPeerConnection({ iceServers });
    call.peers.set(name, pc);
    pc.waiting = [];
    media.getTracks().forEach((t) => pc.addTrack(t, media));
    pc.onicecandidate = (e) => e.candidate && signal(name, 'ice', e.candidate);
    pc.ontrack = (e) => {
      let v = box.querySelector(`[data-who="${CSS.escape(name)}"]`);
      if (!v) { v = document.createElement('video'); v.autoplay = v.playsInline = true; v.dataset.who = name; v.title = name; box.querySelector('.cloud-call-videos').appendChild(v); }
      v.srcObject = e.streams[0];
    };
    pc.onconnectionstatechange = () => {
      if (pc.connectionState === 'connected') box.querySelector('[role="status"]').textContent = cloudT('Connected', 'متصل');
      if (pc.connectionState === 'failed') { box.querySelector('[role="status"]').textContent = cloudT('No direct connection was possible. Calls across networks need a TURN server.', 'تعذر الاتصال المباشر. المكالمات بين الشبكات تحتاج خادم TURN.'); }
    };
    return pc;
  };
  const drop = (name) => { call.peers.get(name)?.close(); call.peers.delete(name); box.querySelector(`[data-who="${CSS.escape(name)}"]`)?.remove(); };
  (async () => {
    let after = 0;
    while (cloudUi.call === call) {
      let signals;
      try { ({ signals } = await cloudApi('GET', `/calls/${room.id}/signals?after=${after}&wait=25`, undefined, { signal: call.stop.signal })); } catch { break; }
      for (const s of signals) {
        after = Math.max(after, s.id);
        try {
          const data = s.payload ? JSON.parse(s.payload) : null;
          if (s.type === 'join') { // whoever was here first offers
            const pc = peer(s.from);
            await pc.setLocalDescription(await pc.createOffer());
            await signal(s.from, 'offer', pc.localDescription);
          } else if (s.type === 'leave') drop(s.from);
          else {
            const pc = peer(s.from);
            if (s.type === 'ice') { if (pc.remoteDescription) await pc.addIceCandidate(data); else pc.waiting.push(data); } else {
              await pc.setRemoteDescription(data);
              for (const c of pc.waiting.splice(0)) await pc.addIceCandidate(c);
              if (s.type === 'offer') { await pc.setLocalDescription(await pc.createAnswer()); await signal(s.from, 'answer', pc.localDescription); }
            }
          }
        } catch (e) { console.warn('call signal', e); }
      }
      if (signals.some((s) => s.type === 'leave') && !call.peers.size) break;
    }
    if (cloudUi.call === call) endCall();
  })();
}

function endCall() {
  const call = cloudUi.call;
  if (!call) return;
  cloudUi.call = null;
  call.stop.abort();
  call.peers.forEach((pc) => pc.close());
  call.media.getTracks().forEach((t) => t.stop());
  call.box.remove();
  cloudApi('POST', `/calls/${call.room.id}/leave`).catch(() => {});
}

let callListener = null;
/** Waits for incoming calls while signed in. */
function listenForCalls() {
  callListener?.abort();
  const { signal } = (callListener = new AbortController());
  (async () => {
    while (!signal.aborted && cloudUi.session) {
      try {
        const { calls } = await cloudApi('GET', '/calls?wait=25', undefined, { signal });
        for (const c of calls) {
          if (c.joined.includes(cloudUi.session.username) || cloudUi.seenCalls.has(c.id) || cloudUi.call) continue;
          cloudUi.seenCalls.add(c.id);
          answerCall(c);
        }
        if (calls.length) await new Promise((r) => setTimeout(r, 2000)); // the answer is immediate while a call exists
      } catch { if (!signal.aborted) await new Promise((r) => setTimeout(r, 15000)); }
    }
  })();
}
async function answerCall(c) {
  const yes = await cloudAsk(`${c.owner} ${cloudT('is calling you', 'يتصل بك')}`, '', cloudT('Answer', 'رد'));
  if (!yes) { cloudApi('POST', `/calls/${c.id}/leave`).catch(() => {}); return; }
  try {
    const media = await callMedia(c.kind === 'video' ? 'video' : 'voice');
    await startCall(await cloudApi('POST', `/calls/${c.id}/join`), media);
  } catch (e) { cloudApi('POST', `/calls/${c.id}/leave`).catch(() => {}); showInsha(e.message, 'danger'); }
}

// --- Passwords ------------------------------------------------------------------------------------------------
async function saveVault() {
  const v = cloudUi.vault;
  const { version } = await cloudApi('PUT', '/vault', { base_version: v.version, blob: await cloudVault.seal(v.key, v.data), kdf: v.kdf });
  v.version = version;
}
const DESKTOP_KEYS = ['halal_quran_bookmarks', 'halal_quran_position', 'halal_quran_translation', 'halal_zakat_ledger'];
const newPassword = () => b64(crypto.getRandomValues(new Uint8Array(15))).replace(/\+/g, '-').replace(/\//g, '_');

// --- What the buttons do -----------------------------------------------------------------------------------------
const wordUser = () => cloudField('username', cloudT('Name of the person', 'اسم الشخص'), 'text', '', 'required autocomplete="off"');
const wordWrite = () => `<label><input type="checkbox" name="write"> ${cloudT('May change it', 'يمكنه التعديل')}</label>`;
const saveAs = (blob, name) => { const a = document.createElement('a'); a.href = URL.createObjectURL(blob); a.download = name.split('/').pop(); a.click(); setTimeout(() => URL.revokeObjectURL(a.href), 60000); };
const cloudSecond = () => cloudField('totp_code', cloudT('Code from your authenticator, if you use one', 'رمز تطبيق المصادقة إن كنت تستخدمه'), 'text', '', 'inputmode="numeric" autocomplete="one-time-code"');
const sure = (text, ok) => cloudAsk(text, '', ok);

const cloudActs = {
  view: (d) => selectCloudView(d.view),
  reload: () => renderCloud(),
  local: () => openNativeSettings('files'),
  folder(d) { cloudUi.folder = d.folder; cloudUi.query = ''; return renderCloud(); },
  async open(d) {
    const main = document.getElementById('cloud-main'), type = d.type;
    let body;
    if (/^(audio|video)\//.test(type)) { // streamed in parts through a link that is removed afterwards
      const link = await cloudApi('POST', `/files/${d.id}/links`, { expires_in: 3600 }).catch(() => null);
      if (link) cloudUi.link = [d.id, link.id];
      const src = link ? cloudBase() + link.path : (cloudUi.object = URL.createObjectURL(await cloudApi('GET', `/files/${d.id}/content`, undefined, { blob: true })));
      body = type.startsWith('audio/') ? `<audio controls src="${cloudEsc(src)}"></audio>` : `<video controls src="${cloudEsc(src)}"></video>`;
    } else if (type === 'application/pdf' || /^image\/(png|jpeg|gif|webp|avif|bmp)$/.test(type)) { // never SVG or HTML: they could run scripts here
      cloudUi.object = URL.createObjectURL(new Blob([await cloudApi('GET', `/files/${d.id}/content`, undefined, { blob: true })], { type }));
      body = type === 'application/pdf' ? `<iframe src="${cloudUi.object}" title="${cloudEsc(d.name)}"></iframe>` : `<img src="${cloudUi.object}" alt="${cloudEsc(d.name)}">`;
    } else if (/^text\/|json|xml|javascript/.test(type)) {
      body = `<pre dir="auto">${cloudEsc((await (await cloudApi('GET', `/files/${d.id}/content`, undefined, { blob: true, headers: { Range: 'bytes=0-1048575' } })).text()))}</pre>`;
    } else body = cloudEmpty(cloudT('This kind of file cannot be shown here. Download it to open it.', 'لا يمكن عرض هذا النوع هنا. نزّله لفتحه.'));
    main.innerHTML = `<div class="files-toolbar">${cloudButton('ti-arrow-left', cloudT('Back', 'رجوع'), 'reload')}<strong class="files-path">${cloudEsc(d.name)}</strong>${cloudButton('ti-download', cloudT('Download', 'تنزيل'), 'download', { id: d.id, name: d.name })}</div><div class="cloud-preview">${body}</div>`;
  },
  download: async (d) => saveAs(await cloudApi('GET', `/files/${d.id}/content`, undefined, { blob: true }), d.name),
  async rename(d) {
    const v = await cloudAsk(cloudT('Rename or move', 'إعادة تسمية أو نقل'), cloudField('path', cloudT('Folder and name', 'المجلد والاسم'), 'text', d.name, 'required'));
    if (v) { await cloudApi('PATCH', `/files/${d.id}`, { path: v.path }); await renderCloud(); }
  },
  async delete(d) { if (await sure(`${cloudT('Delete', 'حذف')} ${d.name}?`, cloudT('Delete', 'حذف'))) { await cloudApi('DELETE', `/files/${d.id}`); await renderCloud(); } },
  async share(d) {
    const v = await cloudAsk(`${cloudT('Share', 'مشاركة')} ${d.name}`, `${cloudField('username', cloudT('With a person (leave empty for a link)', 'مع شخص (اتركه فارغًا لإنشاء رابط)'), 'text', '', 'autocomplete="off"')}${wordWrite()}${cloudField('days', cloudT('A link ends after (days)', 'ينتهي الرابط بعد (أيام)'), 'number', 7, 'min="1" max="365"')}${cloudField('password', cloudT('Password of the link (optional)', 'كلمة مرور الرابط (اختياري)'), 'password', '', 'autocomplete="new-password"')}`, cloudT('Share', 'مشاركة'));
    if (!v) return;
    if (v.username) { await cloudApi('POST', `/files/${d.id}/shares`, { username: v.username, permission: v.write ? 'write' : 'read' }); showInsha(`${d.name} → ${v.username}`, 'success'); return; }
    const link = await cloudApi('POST', `/files/${d.id}/links`, { expires_in: v.days * 86400, ...(v.password && { password: v.password }) });
    await cloudAsk(cloudT('The link is shown only now', 'يظهر الرابط الآن فقط'), cloudField('link', cloudT('Link', 'الرابط'), 'text', cloudBase() + link.path, 'readonly onfocus="this.select()"'));
  },
  async 'doc-new'() { cloudUi.open = (await cloudApi('POST', '/documents', { title: cloudT('New document', 'مستند جديد'), content: '' })).id; return renderCloud(); },
  'doc-open'(d) { cloudUi.open = d.id; return renderCloud(); },
  async 'doc-close'() { await cloudUi.flush?.(); cloudUi.open = null; return renderCloud(); },
  async 'doc-delete'(d) { if (await sure(cloudT('Delete this document?', 'حذف هذا المستند؟'), cloudT('Delete', 'حذف'))) { await cloudApi('DELETE', `/documents/${d.id}`); await renderCloud(); } },
  async 'doc-share'(d) { const v = await cloudAsk(cloudT('Share', 'مشاركة'), wordUser() + wordWrite()); if (v) { await cloudApi('POST', `/documents/${d.id}/shares`, { username: v.username, permission: v.write ? 'write' : 'read' }); showInsha(cloudT('Shared', 'تمت المشاركة'), 'success'); } },
  async 'doc-history'(d) {
    await cloudUi.flush?.();
    const { revisions } = await cloudApi('GET', `/documents/${d.id}/revisions`);
    const v = await cloudAsk(cloudT('Older versions', 'نسخ أقدم'), `<label class="cloud-field"><span>${cloudT('Go back to', 'ارجع إلى')}</span><select class="zakat-text-input" name="n">${[...revisions].sort((a, b) => b.revision - a.revision).map((r) => `<option value="${r.revision}">${r.revision} · ${cloudEsc(r.author)} · ${cloudDate(r.at)}</option>`).join('')}</select></label>`);
    if (!v) return;
    const old = await cloudApi('GET', `/documents/${d.id}/revisions/${v.n}`), now = await cloudApi('GET', `/documents/${d.id}`);
    await cloudApi('PUT', `/documents/${d.id}`, { base_revision: now.revision, title: old.title, content: old.content });
    await renderCloud();
  },
  'msg-open'(d) { cloudUi.open = d.id; return renderCloud(); },
  async 'msg-new'() {
    const v = await cloudAsk(cloudT('New message', 'رسالة جديدة'), wordUser());
    if (!v) return;
    await cloudApi('GET', `/users/${encodeURIComponent(v.username)}/keys`); // says so at once when this person cannot be reached
    const id = await cloudIdentity(), threads = (await cloudKeep.get('messages', id.account)) || {};
    threads[v.username] ??= [];
    await cloudKeep.put('messages', id.account, threads);
    cloudUi.open = v.username;
    await renderCloud();
  },
  async 'group-new'() {
    const v = await cloudAsk(cloudT('New group', 'مجموعة جديدة'), cloudField('name', cloudT('Name of the group', 'اسم المجموعة'), 'text', '', 'required') + cloudField('members', cloudT('People, separated by commas', 'الأشخاص، تفصل بينهم فاصلة'), 'text', '', 'required'));
    if (v) { const c = await cloudApi('POST', '/chats', { name: v.name, members: v.members.split(/[,،]/).map((m) => m.trim()).filter(Boolean) }); cloudUi.open = `#${c.id}`; await renderCloud(); }
  },
  async 'group-leave'(d) { if (await sure(d.owner ? cloudT('Delete this group for everyone?', 'حذف المجموعة للجميع؟') : cloudT('Leave this group?', 'مغادرة المجموعة؟'), d.owner ? cloudT('Delete', 'حذف') : cloudT('Leave', 'مغادرة'))) { await cloudApi('DELETE', d.owner ? `/chats/${d.id}` : `/chats/${d.id}/members/${encodeURIComponent(cloudUi.session.username)}`); cloudUi.open = null; await renderCloud(); } },
  async 'msg-key'(d) {
    const id = await cloudIdentity(), theirs = id.state.peers[d.id];
    const now = (await cloudApi('GET', `/users/${encodeURIComponent(d.id)}/keys`)).identity_key;
    const changed = theirs && theirs !== now;
    const show = async (label, key) => `<p>${cloudEsc(label)}<br><code>${await CloudIdentity.fingerprint(key)}</code></p>`;
    const v = await cloudAsk(cloudT('Compare these numbers in person', 'قارنا هذه الأرقام وجهًا لوجه'), await show(cloudT('You', 'أنت'), id.publicKey) + await show(d.id, unb64(now)) + (changed ? `<strong>${cloudT('This key changed. Accept it only after you compared it.', 'تغيّر هذا المفتاح. لا تقبله إلا بعد المقارنة.')}</strong>` : ''), changed ? cloudT('Accept the new key', 'قبول المفتاح الجديد') : undefined);
    if (v && changed) { id.state.peers[d.id] = now; await id.save(); }
  },
  async 'msg-file'(d) { saveAs(await cloudApi('GET', `${d.chat ? `/chats/${d.chat}/attachments/` : `/messages/${d.message}/attachments/`}${d.id}`, undefined, { blob: true }).catch(() => cloudApi('GET', `/files/${d.id}/content`, undefined, { blob: true })), d.name); },
  async call(d) {
    if (cloudUi.call) return;
    const media = await callMedia(d.kind), to = cloudUi.open;
    try { await startCall(await cloudApi('POST', '/calls', { kind: d.kind, ...(to.startsWith('#') ? { chat_id: to.slice(1) } : { participants: [to] }) }), media); } catch (e) { media.getTracks().forEach((t) => t.stop()); throw e; }
  },
  async 'pass-add'() { await cloudActs['pass-edit']({ i: -1 }); },
  async 'pass-edit'({ i }) {
    const items = cloudUi.vault.data.items, p = items[i] || { site: '', user: '', password: newPassword(), notes: '' };
    const v = await cloudAsk(cloudT('Password', 'كلمة مرور'), cloudField('site', cloudT('Site or app', 'الموقع أو التطبيق'), 'text', p.site, 'required') + cloudField('user', cloudT('Name', 'الاسم'), 'text', p.user, 'autocomplete="off"') + cloudField('password', cloudT('Password', 'كلمة المرور'), 'text', p.password, 'required autocomplete="off"') + cloudField('notes', cloudT('Notes', 'ملاحظات'), 'text', p.notes), cloudT('Save', 'حفظ'));
    if (!v) return;
    const before = [...items];
    if (items[i]) items[i] = v; else items.push(v);
    items.sort((a, b) => a.site.localeCompare(b.site));
    try { await saveVault(); } catch (e) { cloudUi.vault.data.items = before; throw e; }
    await renderCloud();
  },
  async 'pass-copy'({ i }) {
    const { password } = cloudUi.vault.data.items[i];
    await navigator.clipboard.writeText(password);
    showInsha(cloudT('Copied for 30 seconds', 'نُسخت لمدة 30 ثانية'), 'success');
    setTimeout(async () => { if (await navigator.clipboard.readText().catch(() => password) === password) navigator.clipboard.writeText('').catch(() => {}); }, 30000);
  },
  async 'pass-delete'({ i }) {
    const items = cloudUi.vault.data.items;
    if (!await sure(`${cloudT('Delete', 'حذف')} ${items[i].site}?`, cloudT('Delete', 'حذف'))) return;
    const [gone] = items.splice(i, 1);
    try { await saveVault(); } catch (e) { items.splice(i, 0, gone); throw e; }
    await renderCloud();
  },
  'pass-lock'() { cloudUi.vault = null; return renderCloud(); },
  async 'desk-save'() { cloudUi.vault.data.desktop = { at: new Date().toISOString(), values: Object.fromEntries(DESKTOP_KEYS.map((k) => [k, localStorage.getItem(k)]).filter(([, v]) => v !== null)) }; await saveVault(); await renderCloud(); },
  async 'desk-load'() { if (await sure(cloudT('Replace what is on this computer?', 'استبدال ما على هذا الجهاز؟'), cloudT('Replace', 'استبدال'))) { for (const k of DESKTOP_KEYS) { const v = cloudUi.vault.data.desktop.values[k]; if (typeof v === 'string') localStorage.setItem(k, v); } window.location.reload(); } },
  async 'backup-now'() { await cloudApi('POST', '/backups', { target: document.getElementById('cloud-target').value }); showInsha(cloudT('Backup finished', 'اكتمل النسخ'), 'success'); await renderCloud(); },
  async 'backup-restore'(d) { const v = await cloudAsk(cloudT('Put this backup back? Newer versions of its files are replaced.', 'استعادة هذه النسخة؟ ستُستبدل النسخ الأحدث من ملفاتها.'), `<label><input type="checkbox" name="extra"> ${cloudT('Also remove files that are not in it', 'احذف أيضًا ما ليس فيها')}</label>`, cloudT('Restore', 'استعادة')); if (v) { const r = await cloudApi('POST', `/backups/${d.id}/restore`, { delete_extra: Boolean(v.extra) }); showInsha(`${cloudT('Files restored', 'ملفات مستعادة')}: ${r.files_restored}`, 'success'); } },
  async 'backup-delete'(d) { if (await sure(cloudT('Delete this backup?', 'حذف هذه النسخة؟'), cloudT('Delete', 'حذف'))) { await cloudApi('DELETE', `/backups/${d.id}`); await renderCloud(); } },
  async recover() {
    const v = await cloudAsk(cloudT('Recover the account', 'استعادة الحساب'), cloudField('username', cloudT('Name', 'الاسم'), 'text', '', 'required') + cloudField('code', cloudT('One of your recovery codes', 'أحد رموز الاستعادة'), 'text', '', 'required') + cloudField('new_password', cloudT('New password', 'كلمة مرور جديدة'), 'password', '', 'required autocomplete="new-password"'));
    if (v) { await cloudApi('POST', '/auth/recovery', v); showInsha(cloudT('Sign in with the new password', 'ادخل بكلمة المرور الجديدة'), 'success'); }
  },
  async password() { const v = await cloudAsk(cloudT('Change password', 'تغيير كلمة المرور'), cloudField('password', cloudT('Current password', 'كلمة المرور الحالية'), 'password', '', 'required autocomplete="current-password"') + cloudSecond() + cloudField('new_password', cloudT('New password', 'الجديدة'), 'password', '', 'required autocomplete="new-password"')); if (v) { cloudUi.session.token = (await cloudApi('POST', '/auth/password', v)).token; localStorage.setItem('halal_cloud_session', JSON.stringify(cloudUi.session)); showInsha(cloudT('Changed. Other devices were signed out.', 'تم التغيير. سُجل خروج الأجهزة الأخرى.'), 'success'); } },
  async mfa() {
    const s = await cloudApi('POST', '/auth/mfa/setup', {});
    const v = await cloudAsk(cloudT('Two-step sign-in', 'الدخول بخطوتين'), cloudField('secret', cloudT('Enter this key in your authenticator app', 'أدخل هذا المفتاح في تطبيق المصادقة'), 'text', s.secret, 'readonly') + cloudField('code', cloudT('The code it shows', 'الرمز الذي يظهر'), 'text', '', 'required inputmode="numeric"'));
    if (v) { await cloudApi('POST', '/auth/mfa/verify', { totp_code: v.code, code: v.code }); showInsha(cloudT('Two-step sign-in is on', 'الدخول بخطوتين مفعّل'), 'success'); }
  },
  async codes() { const v = await cloudAsk(cloudT('New recovery codes replace the old ones', 'الرموز الجديدة تلغي القديمة'), cloudField('password', cloudT('Current password', 'كلمة المرور الحالية'), 'password', '', 'required autocomplete="current-password"') + cloudSecond()); if (!v) return; const r = await cloudApi('POST', '/auth/recovery/codes', v); await cloudAsk(cloudT('Write these down; they are shown only now', 'اكتبها الآن فلن تظهر مرة أخرى'), `<pre>${(r.codes || []).map(cloudEsc).join('\n')}</pre>`); },
  async signout() { await cloudApi('POST', '/auth/logout').catch(() => {}); callListener?.abort(); endCall(); cloudForget(); await renderCloud(); },
  async 'team-new'() { const v = await cloudAsk(cloudT('New family or organization', 'عائلة أو مؤسسة جديدة'), cloudField('name', cloudT('Name', 'الاسم'), 'text', '', 'required') + `<label class="cloud-field"><span>${cloudT('Kind', 'النوع')}</span><select class="zakat-text-input" name="kind"><option value="family">${cloudT('Family', 'عائلة')}</option><option value="organization">${cloudT('Organization', 'مؤسسة')}</option></select></label>`); if (v) { await cloudApi('POST', '/accounts', v); await renderCloud(); } },
  async invite(d) { const v = await cloudAsk(cloudT('Invite', 'دعوة'), wordUser()); if (v) { await cloudApi('POST', `/accounts/${d.id}/invitations`, { username: v.username, role: 'member' }); showInsha(cloudT('Invited', 'أُرسلت الدعوة'), 'success'); } },
  async 'invite-yes'(d) { await cloudApi('POST', `/invitations/${d.id}/accept`); await renderCloud(); },
  async 'invite-no'(d) { await cloudApi('POST', `/invitations/${d.id}/decline`); await renderCloud(); },
  export: async () => saveAs(await cloudApi('GET', '/privacy/export', undefined, { blob: true }), 'halal-cloud.zip'),
  async erase() {
    const v = await cloudAsk(cloudT('This deletes the account and everything in it, for good', 'سيُحذف الحساب وكل ما فيه نهائيًا'), cloudField('confirm', cloudT('Type your account name', 'اكتب اسم حسابك'), 'text', '', 'required autocomplete="off"') + cloudField('password', cloudT('Current password', 'كلمة المرور الحالية'), 'password', '', 'required autocomplete="current-password"') + cloudSecond(), cloudT('Delete for good', 'حذف نهائي'));
    if (!v) return;
    await cloudApi('POST', '/privacy/delete-account', v);
    const account = `${cloudUi.session.username} ${cloudUi.session.server}`;
    await cloudKeep.remove('identity', account);
    await cloudKeep.remove('messages', account);
    cloudForget();
    await renderCloud();
  },
};

const cloudForms = {
  signin: (v) => cloudSignInWith(v),
  async message(v, form) { if (v.text.trim() || v.file?.size) { await sendMessage(cloudUi.open, v.text.trim(), v.file); form.reset(); await renderCloud(true); document.querySelector('#cloud-main [name="text"]')?.focus(); } },
  async unlock(v) {
    const stored = cloudUi.storedVault;
    if (!stored && v.passphrase !== v.again) throw new Error(cloudT('The two passphrases differ', 'العبارتان مختلفتان'));
    const kdf = stored ? stored.kdf : cloudVault.newKdf(), key = await cloudVault.key(v.passphrase, kdf);
    let data = { items: [] };
    if (stored) { try { data = await cloudVault.open(key, stored.blob); } catch { throw new Error(cloudT('That passphrase does not open it', 'هذه العبارة لا تفتحها')); } }
    cloudUi.vault = { key, kdf, data, version: stored?.version || 0 };
    if (!stored) { try { await saveVault(); } catch (e) { cloudUi.vault = null; throw e; } }
    await renderCloud();
  },
  async schedule(v) { await cloudApi('PUT', '/backups/schedule', { enabled: Boolean(v.enabled), interval_minutes: v.hours * 60, keep: Number(v.keep), target: document.getElementById('cloud-target').value }); showInsha(cloudT('Saved', 'حُفظ'), 'success'); },
  async profile(v) { await cloudApi('PATCH', '/profile', v); showInsha(cloudT('Saved', 'حُفظ'), 'success'); },
  async privacy(v) { await cloudApi('PATCH', '/privacy/settings', { ...v, discoverable: Boolean(v.discoverable), show_email: Boolean(v.show_email), require_encrypted_sync: Boolean(v.require_encrypted_sync), message_retention_days: Number(v.message_retention_days) }); showInsha(cloudT('Saved', 'حُفظ'), 'success'); },
};

async function cloudUpload(files) {
  for (const file of files) {
    showInsha(`${cloudT('Uploading', 'جارٍ رفع')} ${file.name}`, 'info');
    const path = `/files?path=${encodeURIComponent(cloudUi.folder + file.name)}`;
    try { await cloudApi('PUT', path, file, { headers: { 'If-None-Match': '*' } }); } catch (e) {
      if (e.status !== 412) throw e;
      if (await sure(`${file.name}: ${cloudT('there is such a file already. Replace it?', 'يوجد ملف بهذا الاسم. هل تستبدله؟')}`, cloudT('Replace', 'استبدال'))) await cloudApi('PUT', path, file);
    }
  }
  await renderCloud();
}

if (typeof window !== 'undefined') {
  const guard = async (work) => { try { await work(); } catch (e) { if (e.name !== 'AbortError') showInsha(e.message || String(e), 'danger'); } };
  window.addEventListener('DOMContentLoaded', () => {
    const box = document.getElementById('cloud-layout');
    box.addEventListener('click', (e) => { const b = e.target.closest('[data-act]'); if (b) guard(() => cloudActs[b.dataset.act](b.dataset)); });
    box.addEventListener('submit', (e) => {
      e.preventDefault();
      const values = Object.fromEntries(new FormData(e.target, e.submitter));
      e.submitter.disabled = true;
      guard(() => cloudForms[e.target.dataset.form](values, e.target)).finally(() => { e.submitter.disabled = false; });
    });
    box.addEventListener('change', (e) => { if (e.target.dataset.input === 'upload') guard(() => cloudUpload([...e.target.files])); });
    box.addEventListener('input', (e) => { if (e.target.dataset.input === 'search') { clearTimeout(cloudUi.searchTimer); cloudUi.searchTimer = setTimeout(() => { cloudUi.query = e.target.value; cloudUi.focusSearch = true; renderCloud(); }, 250); } });
    box.addEventListener('dragover', (e) => { if (e.target.closest('[data-drop]')) e.preventDefault(); });
    box.addEventListener('drop', (e) => { if (e.target.closest('[data-drop]')) { e.preventDefault(); guard(() => cloudUpload([...e.dataTransfer.files])); } });
    renderCloud();
    new MutationObserver(() => renderCloud()).observe(document.documentElement, { attributes: true, attributeFilter: ['lang'] });
    if (cloudUi.session) listenForCalls();
  });
}
