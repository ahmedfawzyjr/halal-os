// Keeps the browser's bookmarks in step with the person's own Halal Cloud account.
// storage.local.cloud: { server, username, token }, and .marks: { revision, items: { cloudId: { local, version, url, title, folder } } }

const ROOTS = { 1: 'bar', 2: 'other', 3: 'mobile' }; // Chromium's fixed folders
const segment = (name) => name.replace(/%/g, '%25').replace(/\//g, '%2F');
const same = (a, b) => a.url === b.url && a.title === b.title && a.folder === b.folder;

async function cloudCall(cloud, path, body) {
  const res = await fetch(`${cloud.server}/api/v1${path}`, {
    method: body ? 'POST' : 'GET',
    headers: { 'Content-Type': 'application/json', ...(cloud.token && { Authorization: `Bearer ${cloud.token}` }) },
    body: body && JSON.stringify(body), signal: AbortSignal.timeout(20000),
  });
  const reply = await res.json().catch(() => ({}));
  if (!res.ok) throw Object.assign(new Error(reply.message || `HTTP ${res.status}`), { status: res.status });
  return reply.data;
}

async function cloudSignIn({ server, username, password, code }) {
  const address = new URL(server);
  const local = ['127.0.0.1', 'localhost'].includes(address.hostname);
  if (address.protocol !== 'https:' && !local) throw new Error('Use an https address, so that the password is not sent in the open');
  const cloud = { server: address.origin, username };
  cloud.token = (await cloudCall(cloud, '/auth/login', { username, password, ...(code && { totp_code: code }) })).token;
  const { cloud: before } = await chrome.storage.local.get('cloud');
  // Another account has other bookmarks: start comparing from nothing
  if (before?.server !== cloud.server || before?.username !== username) await chrome.storage.local.remove('marks');
  await chrome.storage.local.set({ cloud });
}

/** Map of local id -> { url, title, folder } for every web bookmark. */
async function localBookmarks() {
  const found = new Map();
  const walk = (node, folder) => {
    for (const child of node.children || []) {
      if (child.url) { if (/^https?:/.test(child.url)) found.set(child.id, { url: child.url, title: child.title, folder }); } else walk(child, folder ? `${folder}/${segment(child.title)}` : ROOTS[child.id] || 'other');
    }
  };
  walk((await chrome.bookmarks.getTree())[0], '');
  return found;
}
async function folderId(path) {
  const [root, ...names] = path.split('/');
  let id = Object.keys(ROOTS).find((key) => ROOTS[key] === root) || '2';
  for (const name of names.map(decodeURIComponent)) {
    const child = (await chrome.bookmarks.getChildren(id)).find((c) => !c.url && c.title === name);
    id = (child || await chrome.bookmarks.create({ parentId: id, title: name })).id;
  }
  return id;
}

let syncing = null;
function syncBookmarks(asked = false) {
  syncing ||= runSync(asked).finally(() => { syncing = null; });
  return syncing;
}
async function runSync(asked) {
  const { cloud, marks = { revision: 0, items: {} } } = await chrome.storage.local.get(['cloud', 'marks']);
  if (!cloud) { if (asked) throw new Error('Sign in to Halal Cloud first'); return ''; }
  const save = () => chrome.storage.local.set({ marks });
  try {
    await pull(cloud, marks);
    await save();
    // Pulling again moves the revision past our own changes; from 0 the server leaves deletions out
    if (await push(cloud, marks)) await pull(cloud, marks);
    await save();
  } catch (e) {
    await save();
    if (e.status === 401) await chrome.storage.local.remove('cloud');
    throw e;
  }
  return `${Object.keys(marks.items).length} bookmarks are in step`;
}

async function pull(cloud, marks) {
  const { revision, bookmarks } = await cloudCall(cloud, `/bookmarks?since=${marks.revision}`);
  const local = await localBookmarks();
  const linked = new Set(Object.values(marks.items).map((i) => i.local));
  for (const mark of bookmarks) {
    const known = marks.items[mark.id];
    if (known?.version >= mark.version) continue;
    const here = known && local.get(known.local);
    if (mark.deleted) {
      if (here && same(here, known)) { await chrome.bookmarks.remove(known.local); local.delete(known.local); }
      delete marks.items[mark.id]; // one that was edited here meanwhile is sent again as new
      continue;
    }
    const fields = { url: mark.url, title: mark.title || '', folder: mark.folder || 'other' };
    if (known && !here) { marks.items[mark.id] = { ...known, ...fields, version: mark.version }; continue; } // deleted here: push() says so
    let id = known?.local;
    if (!known) {
      id = [...local].find(([key, b]) => !linked.has(key) && b.url === fields.url && b.folder === fields.folder)?.[0]
        || (await chrome.bookmarks.create({ parentId: await folderId(fields.folder), title: fields.title, url: fields.url })).id;
      linked.add(id);
    } else if (same(here, known)) { // not edited here: take over what changed elsewhere
      await chrome.bookmarks.update(id, { title: fields.title, url: fields.url });
      if (fields.folder !== known.folder) await chrome.bookmarks.move(id, { parentId: await folderId(fields.folder) });
    }
    marks.items[mark.id] = { local: id, version: mark.version, ...fields };
  }
  marks.revision = Math.max(marks.revision, revision);
}

async function push(cloud, marks) {
  const local = await localBookmarks();
  const changes = [], sent = {};
  const linked = new Set();
  for (const [id, item] of Object.entries(marks.items)) {
    linked.add(item.local);
    const now = local.get(item.local);
    if (now && same(now, item)) continue;
    changes.push(now ? { id, ...now, base_version: item.version } : { id, deleted: true, base_version: item.version });
    sent[id] = now && { local: item.local, ...now };
  }
  for (const [key, now] of local) {
    if (linked.has(key)) continue;
    const id = crypto.randomUUID();
    changes.push({ id, ...now, base_version: 0 });
    sent[id] = { local: key, ...now };
  }
  for (let i = 0; i < changes.length; i += 500) {
    const { applied } = await cloudCall(cloud, '/bookmarks/sync', { changes: changes.slice(i, i + 500) });
    for (const mark of applied) {
      if (mark.deleted) delete marks.items[mark.id]; else marks.items[mark.id] = { ...sent[mark.id], version: mark.version };
    }
    // Refused ones were changed elsewhere: the next pull brings them
  }
  return changes.length;
}
