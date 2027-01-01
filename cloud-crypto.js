// What the cloud must not be able to read: direct and group messages, and the password vault.
// Messages use the format of halal-sync (cloud/client/messages.go), so the two can write to each other.

const b64 = (bytes) => { let s = ''; for (const b of new Uint8Array(bytes)) s += String.fromCharCode(b); return btoa(s); };
const unb64 = (text) => Uint8Array.from(atob(text || ''), (c) => c.charCodeAt(0));
const utf8 = (text) => new TextEncoder().encode(text);
const joinBytes = (...parts) => {
  const out = new Uint8Array(parts.reduce((n, p) => n + p.length, 0));
  let at = 0;
  for (const p of parts) { out.set(p, at); at += p.length; }
  return out;
};
const sha256 = async (bytes) => new Uint8Array(await crypto.subtle.digest('SHA-256', bytes));
async function prf(key, label) {
  const k = await crypto.subtle.importKey('raw', key, { name: 'HMAC', hash: 'SHA-256' }, false, ['sign']);
  return new Uint8Array(await crypto.subtle.sign('HMAC', k, label));
}

/** Private keys and opened messages of each account, kept only in this browser. */
const cloudKeep = {
  open: () => new Promise((resolve, reject) => {
    const r = indexedDB.open('halal-cloud', 1);
    r.onupgradeneeded = () => { r.result.createObjectStore('identity'); r.result.createObjectStore('messages'); };
    r.onsuccess = () => resolve(r.result);
    r.onerror = () => reject(r.error);
  }),
  async run(store, mode, work) {
    const db = await this.open();
    try {
      return await new Promise((resolve, reject) => {
        const t = db.transaction(store, mode), r = work(t.objectStore(store));
        t.oncomplete = () => resolve(r?.result);
        t.onerror = t.onabort = () => reject(t.error);
      });
    } finally { db.close(); }
  },
  get(store, key) { return this.run(store, 'readonly', (s) => s.get(key)); },
  put(store, key, value) { return this.run(store, 'readwrite', (s) => s.put(value, key)); },
  remove(store, key) { return this.run(store, 'readwrite', (s) => s.delete(key)); },
};

class CloudIdentity {
  /** Opens this browser's identity for an account, or makes one. Private keys cannot be exported. */
  static async open(account) {
    const id = new CloudIdentity();
    id.account = account;
    id.state = await cloudKeep.get('identity', account);
    if (!id.state) {
      id.state = { sign: await crypto.subtle.generateKey('Ed25519', false, ['sign', 'verify']), pre: await crypto.subtle.generateKey('X25519', false, ['deriveBits']), oneTime: {}, peers: {} };
      await id.save();
    }
    id.publicKey = new Uint8Array(await crypto.subtle.exportKey('raw', id.state.sign.publicKey));
    id.preKey = new Uint8Array(await crypto.subtle.exportKey('raw', id.state.pre.publicKey));
    return id;
  }
  save() { return cloudKeep.put('identity', this.account, this.state); }

  /** Public keys for the server; `fresh` one-time keys let each message have its own. */
  async bundle(fresh = 50) {
    const keys = [];
    for (let i = 0; i < fresh; i++) {
      const pair = await crypto.subtle.generateKey('X25519', false, ['deriveBits']);
      const name = b64(await crypto.subtle.exportKey('raw', pair.publicKey));
      this.state.oneTime[name] = pair.privateKey;
      keys.push(name);
    }
    await this.save(); // before publishing, so that no message arrives for a lost key
    return { identity_key: b64(this.publicKey), signed_prekey: b64(this.preKey), signature: b64(await crypto.subtle.sign('Ed25519', this.state.sign.privateKey, this.preKey)), one_time_keys: keys };
  }

  /** Trusts the first key seen for a person and refuses another until the user accepts it. */
  pin(user, key) {
    if (this.state.peers[user] && this.state.peers[user] !== key) throw Object.assign(new Error(`The key of ${user} changed`), { keyChanged: user });
    this.state.peers[user] = key;
  }

  static async transcript(e, from, to, preKey) {
    const parts = [];
    for (const p of [utf8('halal-message-v1'), utf8(from), utf8(to), e.id, e.eph, e.otk, preKey]) {
      const size = new Uint8Array(4);
      new DataView(size.buffer).setUint32(0, p.length);
      parts.push(size, p);
    }
    return sha256(joinBytes(...parts));
  }
  static async cipher(transcript, secrets) {
    return crypto.subtle.importKey('raw', await prf(await prf(transcript, joinBytes(...secrets)), utf8('message-key')), 'AES-GCM', false, ['encrypt', 'decrypt']);
  }
  static async agree(privateKey, publicRaw) {
    const other = await crypto.subtle.importKey('raw', publicRaw, 'X25519', false, []);
    return new Uint8Array(await crypto.subtle.deriveBits({ name: 'X25519', public: other }, privateKey, 256));
  }

  /** Encrypts text for one person whose published keys are `b`. */
  async seal(to, text, b) {
    const theirs = unb64(b.identity_key), preKey = unb64(b.signed_prekey), otk = unb64(b.one_time_key);
    const verifier = await crypto.subtle.importKey('raw', theirs, 'Ed25519', false, ['verify']);
    if (!await crypto.subtle.verify('Ed25519', verifier, unb64(b.signature), preKey)) throw new Error('The published keys are not signed by their owner');
    this.pin(to, b.identity_key);
    const eph = await crypto.subtle.generateKey('X25519', false, ['deriveBits']);
    const secrets = [await CloudIdentity.agree(eph.privateKey, preKey)];
    if (otk.length) secrets.push(await CloudIdentity.agree(eph.privateKey, otk));
    const e = { id: this.publicKey, eph: new Uint8Array(await crypto.subtle.exportKey('raw', eph.publicKey)), otk, n: crypto.getRandomValues(new Uint8Array(12)) };
    const ts = await CloudIdentity.transcript(e, this.account.split(' ')[0], to, preKey);
    const key = await CloudIdentity.cipher(ts, secrets);
    e.box = new Uint8Array(await crypto.subtle.encrypt({ name: 'AES-GCM', iv: e.n, additionalData: ts }, key, utf8(text)));
    const sig = await crypto.subtle.sign('Ed25519', this.state.sign.privateKey, joinBytes(ts, e.n, await sha256(e.box)));
    await this.save();
    const raw = JSON.stringify({ v: 1, id: b64(e.id), eph: b64(e.eph), ...(otk.length && { otk: b64(otk) }), n: b64(e.n), box: b64(e.box), sig: b64(sig) });
    return { ciphertext: b64(utf8(raw)), nonce: b64(e.n) };
  }

  /** Opens a message once: its one-time key is destroyed afterwards. */
  async open(from, ciphertext) {
    let raw;
    try { raw = JSON.parse(new TextDecoder().decode(unb64(ciphertext))); } catch { raw = {}; }
    if (raw.v !== 1) throw new Error('This message was not made by a Halal OS client');
    const e = { id: unb64(raw.id), eph: unb64(raw.eph), otk: unb64(raw.otk), n: unb64(raw.n), box: unb64(raw.box) };
    const ts = await CloudIdentity.transcript(e, from, this.account.split(' ')[0], this.preKey);
    const verifier = await crypto.subtle.importKey('raw', e.id, 'Ed25519', false, ['verify']);
    if (!await crypto.subtle.verify('Ed25519', verifier, unb64(raw.sig), joinBytes(ts, e.n, await sha256(e.box)))) throw new Error('The signature is wrong');
    const secrets = [await CloudIdentity.agree(this.state.pre.privateKey, e.eph)];
    if (e.otk.length) {
      const mine = this.state.oneTime[raw.otk];
      if (!mine) throw new Error('This message was opened before, or was meant for another device');
      secrets.push(await CloudIdentity.agree(mine, e.eph));
    }
    const plain = await crypto.subtle.decrypt({ name: 'AES-GCM', iv: e.n, additionalData: ts }, await CloudIdentity.cipher(ts, secrets), e.box);
    this.pin(from, raw.id);
    delete this.state.oneTime[raw.otk];
    await this.save();
    return new TextDecoder().decode(plain);
  }

  /** What two people compare in person to rule out a server that swaps keys. */
  static async fingerprint(key) {
    return [...(await sha256(key)).slice(0, 16)].map((b) => b.toString(16).padStart(2, '0')).join('').match(/.{4}/g).join(' ');
  }
}

/** The password vault: AES-256-GCM under a key from a passphrase that is never sent. */
const cloudVault = {
  async key(passphrase, kdf) {
    const base = await crypto.subtle.importKey('raw', utf8(passphrase.normalize('NFKC')), 'PBKDF2', false, ['deriveKey']);
    return crypto.subtle.deriveKey({ name: 'PBKDF2', hash: 'SHA-256', salt: unb64(kdf.salt), iterations: kdf.iterations }, base, { name: 'AES-GCM', length: 256 }, false, ['encrypt', 'decrypt']);
  },
  newKdf: () => ({ name: 'pbkdf2-sha256', iterations: 600000, salt: b64(crypto.getRandomValues(new Uint8Array(16))) }),
  async seal(key, value) {
    const iv = crypto.getRandomValues(new Uint8Array(12));
    return b64(joinBytes(iv, new Uint8Array(await crypto.subtle.encrypt({ name: 'AES-GCM', iv }, key, utf8(JSON.stringify(value))))));
  },
  async open(key, blob) {
    const raw = unb64(blob);
    return JSON.parse(new TextDecoder().decode(await crypto.subtle.decrypt({ name: 'AES-GCM', iv: raw.slice(0, 12) }, key, raw.slice(12))));
  },
};
