/* AkarZygisk WebUI. Three tabs: Status (is it working, and why not), Modules (loaded
   Zygisk + detected ZN API modules), Settings (anonymous memory, log export, theme,
   language, links). Plain JS, no build step; talks to the root manager through `ksu`. */
(function () {
  'use strict';
  const I = window.I18n;
  const t = I.t;

  const MOD = '/data/adb/modules/akar-zygisk';
  const DATA = '/data/adb/akar-zygisk';
  const CONFIG = DATA + '/config';
  const AKAR = MOD + '/akar.sh';
  const THEME_KEY = 'akar_theme';
  const REPO_URL = 'https://github.com/Najip/AkarZygisk';
  const USER_URL = 'https://github.com/Najip';
  const RELEASES_URL = REPO_URL + '/releases';

  const state = {
    bridge: true, loaded: false,
    device: {}, monitor: {}, config: {},
    version: '', root: '', rootOk: false, umountOwner: 'none', susfs: false, susfsVersion: '', ksuMode: '',
    zygisk: [], zn: [],
    upd: { checked: false, busy: false, latest: null, newer: false, url: '' }
  };

  // ---------- shell bridge (exec: blocking, for quick reads/writes) ----------
  function sh(cmd) {
    return new Promise((resolve) => {
      if (typeof ksu === 'undefined' || !ksu.exec) { resolve({ ok: false, out: '', err: t('err.noBridge') }); return; }
      const cb = 'cb_' + Date.now() + '_' + Math.random().toString(36).slice(2);
      window[cb] = (errno, stdout, stderr) => { delete window[cb]; resolve({ ok: Number(errno) === 0, code: Number(errno), out: stdout || '', err: stderr || '' }); };
      try { ksu.exec(cmd, '{}', cb); } catch (e) { delete window[cb]; resolve({ ok: false, out: '', err: String(e) }); }
    });
  }
  const q = (p) => "'" + String(p).replace(/'/g, "'\\''") + "'";
  const b64 = (s) => btoa(unescape(encodeURIComponent(s)));

  function openExternal(url) {
    const u = String(url).replace(/'/g, '%27');
    return sh("am start -a android.intent.action.VIEW -d '" + u + "' >/dev/null 2>&1 || true")
      .then((r) => { if (!r.ok) { try { window.open(u, '_blank'); } catch (e) { /* ignore */ } } });
  }

  // ---------- dom + toast ----------
  function h(tag, attrs) {
    const el = document.createElement(tag);
    if (attrs) for (const k in attrs) {
      if (k === 'class') el.className = attrs[k];
      else if (k.startsWith('on')) el.addEventListener(k.slice(2), attrs[k]);
      else if (attrs[k] !== undefined && attrs[k] !== null) el.setAttribute(k, attrs[k]);
    }
    for (let i = 2; i < arguments.length; i++) { const c = arguments[i]; if (c === null || c === undefined || c === false) continue; el.appendChild(typeof c === 'string' ? document.createTextNode(c) : c); }
    return el;
  }
  let toastTimer;
  function toast(msg, bad, ms) {
    if (typeof ksu !== 'undefined' && typeof ksu.toast === 'function') { try { ksu.toast(msg); return; } catch (e) { /* fall through */ } }
    const el = document.getElementById('toast');
    el.textContent = msg; el.className = 'show' + (bad ? ' bad' : '');
    clearTimeout(toastTimer); toastTimer = setTimeout(() => { el.className = ''; }, ms || 3200);
  }

  // ---------- theme ----------
  function applyTheme(theme) {
    const valid = ['system', 'light', 'dark', 'amoled'];
    const chosen = valid.includes(theme) ? theme : 'system';
    document.documentElement.setAttribute('data-theme', chosen);
    try { localStorage.setItem(THEME_KEY, chosen); } catch (e) { /* ignore */ }
    return chosen;
  }

  // ---------- load everything (one shell round-trip) ----------
  function parseStatus(out) {
    const d = {}, mon = {}, cfg = {};
    let zygisk = [], zn = [], version = '', root = '', rootOk = false, section = '';
    let umountOwner = 'none', susfs = false, susfsVersion = '', ksuMode = '';
    String(out || '').split('\n').forEach((raw) => {
      const line = raw.replace(/\r$/, '');
      if (line.startsWith('@@')) { section = line; return; }
      const eq = line.indexOf('=');
      if (eq < 0) return;
      const k = line.slice(0, eq), v = line.slice(eq + 1);
      if (section === '@@DEVICE@@') d[k] = v;
      else if (section === '@@MONITOR@@') mon[k] = v;
      else if (section === '@@CONFIG@@') cfg[k] = v;
      else { // an ABI report block
        if (k === 'version') version = v;
        else if (k === 'root') root = v;
        else if (k === 'root_ok') rootOk = rootOk || v === '1';
        else if (k === 'umount_owner') { if (v && v !== 'none') umountOwner = v; }
        else if (k === 'susfs') { if (v === '1') susfs = true; }
        else if (k === 'susfs_version') susfsVersion = v;
        else if (k === 'ksu_mode') ksuMode = v;
        else if (k === 'zygisk') { if (zygisk.indexOf(v) < 0) zygisk.push(v); }
        else if (k === 'zn') {
          const [name, targets, companion] = v.split('|');
          if (!zn.some((z) => z.name === name)) zn.push({ name, targets: targets || '', companion: companion === '1' });
        }
      }
    });
    return { device: d, monitor: mon, config: cfg, zygisk, zn, version, root, rootOk, umountOwner, susfs, susfsVersion, ksuMode };
  }

  async function loadCore() {
    const r = await sh('sh ' + q(AKAR) + ' status');
    state.bridge = r.ok || !!r.out;
    if (typeof ksu === 'undefined' || !ksu.exec) state.bridge = false;
    const p = parseStatus(r.out);
    // Keep update state across refreshes.
    const upd = state.upd;
    Object.assign(state, p);
    state.upd = upd;
    state.loaded = true;
  }

  // ---------- Status tab ----------
  const GLYPH = {
    ok: '<svg viewBox="0 0 24 24"><path d="M5 12.5l4.5 4.5L19 7.5" fill="none" stroke="currentColor" stroke-width="3.2" stroke-linecap="round" stroke-linejoin="round"/></svg>',
    bad: '<svg viewBox="0 0 24 24"><path d="M7 7l10 10M17 7L7 17" fill="none" stroke="currentColor" stroke-width="3.2" stroke-linecap="round"/></svg>',
    warn: '<svg viewBox="0 0 24 24"><path d="M12 5v9" fill="none" stroke="currentColor" stroke-width="3.2" stroke-linecap="round"/><circle cx="12" cy="19" r="1.9" fill="currentColor"/></svg>'
  };

  // Which ABIs the monitor knows about.
  const abis = () => ['64', '32'].filter((a) => state.monitor['abi' + a] === '1');

  function heroInfo() {
    if (!state.bridge) return { kind: '', glyph: 'warn', label: t('hero.checking'), sub: t('hero.subNoBridge') };
    const mon = state.monitor.monitor;
    const list = abis();
    if (!mon || list.length === 0) return { kind: 'warn', glyph: 'warn', label: t('hero.partial'), sub: t('hero.subChecking') };
    if (mon !== 'tracing') {
      return { kind: 'bad', glyph: 'bad', label: t('hero.problem'),
        sub: state.monitor.reason ? t('hero.subReason', { reason: state.monitor.reason }) : t('hero.subStopped') };
    }
    const allDaemon = list.every((a) => state.monitor['daemon' + a] === '1');
    const allZygote = list.every((a) => state.monitor['zygote' + a] === '1');
    if (allDaemon && allZygote) return { kind: 'ok', glyph: 'ok', label: t('hero.working'), sub: t('hero.subWorking') };
    if (!allDaemon) {
      const err = list.map((a) => state.monitor['daemon' + a + '_error']).find(Boolean);
      return { kind: 'bad', glyph: 'bad', label: t('hero.problem'), sub: err ? t('hero.subReason', { reason: err }) : t('hero.subStopped') };
    }
    // daemon up, zygote not injected yet (just after a zygote restart)
    return { kind: 'warn', glyph: 'warn', label: t('hero.partial'), sub: t('hero.subChecking') };
  }

  function heroCard() {
    const info = heroInfo();
    const g = h('span', { class: 'hero-glyph', 'aria-hidden': 'true' });
    g.innerHTML = GLYPH[info.glyph] || GLYPH.warn;
    return h('div', { class: ('status-hero ' + info.kind).trim() },
      h('div', { class: 'hero-text' }, h('div', { class: 'hero-label' }, info.label), h('div', { class: 'hero-sub' }, info.sub)), g);
  }

  const row = (k, v, cls) => h('div', { class: 'info-row' }, h('span', { class: 'info-k' }, k), h('span', { class: 'info-v' + (cls ? ' ' + cls : '') }, v));

  function tabStatus() {
    const wrap = h('div');
    wrap.appendChild(heroCard());
    if (!state.bridge) { wrap.appendChild(h('div', { class: 'card' }, h('p', { class: 'note' }, t('hero.subNoBridge')))); return wrap; }

    // On a device with both a 64- and 32-bit zygote, show one Active/Error line each so a
    // half-working state is visible; with one ABI the hero already says it.
    const list = abis();
    if (list.length > 1) {
      const live = h('div', { class: 'info-rows' });
      list.forEach((a) => {
        const active = state.monitor.monitor === 'tracing' && state.monitor['daemon' + a] === '1' && state.monitor['zygote' + a] === '1';
        live.appendChild(row(t('status.abi', { abi: a }), active ? t('hero.working') : t('hero.problem'), active ? 'ok' : 'bad'));
      });
      wrap.appendChild(h('div', { class: 'card' }, h('div', { class: 'card-title' }, t('status.env')), live));
    }

    if (list.length && !state.rootOk) wrap.appendChild(h('div', { class: 'card' }, h('p', { class: 'note bad' }, t('status.rootUnusable'))));

    // Environment
    const env = h('div', { class: 'info-rows' });
    env.appendChild(row(t('status.root'), state.root || '—', state.rootOk ? 'ok' : (state.root ? 'warn' : '')));
    if (state.version) env.appendChild(row(t('status.version'), state.version));
    if (state.device.model) env.appendChild(row(t('status.device'), state.device.model));
    if (state.device.android) env.appendChild(row(t('status.android'), state.device.android + (state.device.abi ? ' · ' + state.device.abi : '')));
    if (state.ksuMode) env.appendChild(row(t('status.mode'), t('status.mode.' + state.ksuMode)));
    if (state.susfs) env.appendChild(row(t('status.susfs'), state.susfsVersion || t('status.detected')));
    wrap.appendChild(h('div', { class: 'card' }, h('div', { class: 'card-title' }, t('status.device')), env));
    return wrap;
  }

  // ---------- Modules tab ----------
  function modItem(name, badges, meta) {
    const bwrap = h('div', { class: 'mod-badges' });
    badges.forEach((b) => bwrap.appendChild(h('span', { class: 'pill ' + b.cls }, b.text)));
    const el = h('div', { class: 'mod-item' }, h('div', { class: 'mod-head' }, h('div', { class: 'mod-name' }, name), bwrap));
    if (meta) el.appendChild(meta);
    return el;
  }

  function tabModules() {
    const wrap = h('div');
    if (!state.bridge) { wrap.appendChild(h('div', { class: 'card' }, h('p', { class: 'note' }, t('hero.subNoBridge')))); return wrap; }

    const zCard = h('div', { class: 'card' },
      h('div', { class: 'card-title' }, t('mod.zygiskTitle') + ' · ' +
        (state.zygisk.length === 1 ? t('mod.count', { n: 1 }) : t('mod.countPlural', { n: state.zygisk.length }))));
    if (state.zygisk.length === 0) zCard.appendChild(h('p', { class: 'empty' }, t('mod.none')));
    else state.zygisk.forEach((name) => zCard.appendChild(modItem(name, [{ cls: 'accent', text: 'Zygisk' }], null)));
    wrap.appendChild(zCard);

    const znCard = h('div', { class: 'card' },
      h('div', { class: 'card-title' }, t('mod.znTitle') + ' · ' +
        (state.zn.length === 1 ? t('mod.count', { n: 1 }) : t('mod.countPlural', { n: state.zn.length }))));
    znCard.appendChild(h('p', { class: 'note' }, t('mod.znNote')));
    if (state.zn.length === 0) znCard.appendChild(h('p', { class: 'empty' }, t('mod.znNone')));
    else state.zn.forEach((m) => {
      const badges = [{ cls: 'info', text: 'ZN API' }];
      if (m.companion) badges.push({ cls: 'warn', text: t('mod.companion') });
      const meta = m.targets ? h('div', { class: 'mod-meta' }, t('mod.targets', { t: '' }), h('span', { class: 'mono' }, m.targets)) : null;
      znCard.appendChild(modItem(m.name, badges, meta));
    });
    wrap.appendChild(znCard);
    return wrap;
  }

  // ---------- Settings tab ----------
  async function writeConfig() {
    const body = Object.keys(state.config).map((k) => k + '=' + state.config[k]).join('\n') + '\n';
    // Write into the existing file when present so its mode/label are kept.
    const r = await sh('mkdir -p ' + q(DATA) + ' && chmod 700 ' + q(DATA) + "; echo '" + b64(body) + "' | base64 -d > " + q(CONFIG + '.new') +
      ' && cat ' + q(CONFIG + '.new') + ' > ' + q(CONFIG) + '; rc=$?; rm -f ' + q(CONFIG + '.new') + '; chmod 600 ' + q(CONFIG) + ' 2>/dev/null; (exit $rc)');
    if (!r.ok) toast(t('toast.saveFailed', { err: (r.err || '').split('\n').pop() || r.code }), true);
    return r.ok;
  }

  const MIRAGE_SVG = '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round"><path d="M2 7q2.5 -3 5 0t5 0t5 0t5 0"/><path d="M2 12q2.5 -3 5 0t5 0t5 0t5 0" opacity=".6"/><path d="M2 17q2.5 -3 5 0t5 0t5 0t5 0" opacity=".32"/></svg>';
  function memCard() {
    const on = state.config.memory_type === 'anonymous';
    const sw = h('input', { type: 'checkbox', 'aria-label': t('set.memTitle') });
    sw.checked = on;
    const stateEl = h('div', { class: 'feature-state' }, on ? t('set.memOn') : t('set.memOff'));
    const glyph = h('div', { class: 'feature-glyph' });
    glyph.innerHTML = MIRAGE_SVG;
    const card = h('div', { class: 'card feature-card mirage' + (on ? ' is-on' : '') },
      h('div', { class: 'feature-haze' }),
      h('div', { class: 'feature-head' },
        glyph,
        h('div', { class: 'feature-titles' },
          h('div', { class: 'feature-name' }, t('set.memTitle'), h('span', { class: 'pill signature' }, t('set.memTag'))),
          stateEl),
        h('label', { class: 'switch glow' }, sw, h('span', { class: 'slider' }))),
      h('div', { class: 'feature-desc' }, t('set.memDesc')));
    sw.addEventListener('change', async () => {
      const want = sw.checked;
      state.config.memory_type = want ? 'anonymous' : 'default';
      const ok = await writeConfig();
      if (ok === false) { sw.checked = !want; state.config.memory_type = want ? 'default' : 'anonymous'; return; }
      card.classList.toggle('is-on', want);
      stateEl.textContent = want ? t('set.memOn') : t('set.memOff');
    });
    return card;
  }

  function umountCard() {
    const owned = state.umountOwner !== 'none';
    const on = state.config.module_umount === 'on' && !owned;
    const sw = h('input', { type: 'checkbox', 'aria-label': t('set.umountTitle') });
    sw.checked = on; sw.disabled = owned;
    sw.addEventListener('change', async () => {
      state.config.module_umount = sw.checked ? 'on' : 'default';
      await writeConfig();
    });
    const desc = owned
      ? t('set.umountOwned', { owner: t('owner.' + state.umountOwner) })
      : t('set.umountDesc');
    return h('div', { class: 'card' },
      h('div', { class: 'setting-row' },
        h('div', { class: 'text' }, h('div', { class: 'setting-title' }, t('set.umountTitle')), h('div', { class: 'setting-desc' }, desc)),
        h('label', { class: 'switch' }, sw, h('span', { class: 'slider' }))));
  }

  // ---------- update check (public releases, release channel) ----------
  function verParts(v) {
    const m = /v?(\d+)\.(\d+)(?:\.(\d+))?/.exec(String(v || ''));
    return m ? [+m[1], +m[2], +(m[3] || 0)] : null;
  }
  function isNewer(cur, latest) {
    const a = verParts(cur), b = verParts(latest);
    if (!a || !b) return false;
    for (let i = 0; i < 3; i++) { if (a[i] !== b[i]) return a[i] < b[i]; }
    return false;
  }
  async function checkUpdate() {
    if (state.upd.busy) return;
    state.upd.busy = true; if (active === 'settings') render();
    try {
      const r = await fetch('https://api.github.com/repos/Najip/AkarZygisk/releases?per_page=20', { headers: { Accept: 'application/vnd.github+json' } });
      if (!r.ok) throw new Error('http ' + r.status);
      const list = await r.json();
      const rel = (list || []).find((x) => x && !x.draft && !x.prerelease && !/-/.test(String(x.tag_name || '')));
      state.upd.latest = rel ? String(rel.tag_name) : null;
      state.upd.url = rel ? (rel.html_url || RELEASES_URL) : RELEASES_URL;
      state.upd.newer = rel ? isNewer(state.version, rel.tag_name) : false;
      state.upd.checked = true;
    } catch (e) {
      state.upd.checked = true; state.upd.latest = null; toast(t('upd.failed'), true);
    } finally {
      state.upd.busy = false; if (active === 'settings') render();
    }
  }
  function updateCard() {
    const u = state.upd;
    const rows = h('div', { class: 'info-rows' });
    rows.appendChild(row(t('upd.installed'), state.version ? state.version.split('-')[0] : '—'));
    if (u.checked) rows.appendChild(row(t('upd.latest'), u.latest || t('upd.none'), u.newer ? 'warn' : (u.latest ? 'ok' : '')));
    const acts = h('div', { class: 'actions', style: 'margin-top:0' });
    const checkBtn = h('button', { class: 'btn', onclick: () => checkUpdate() }, u.busy ? '' : t('upd.check'));
    if (u.busy) { checkBtn.appendChild(h('span', { class: 'mini-spin' })); checkBtn.disabled = true; }
    acts.appendChild(checkBtn);
    if (u.checked && u.newer && u.url) acts.appendChild(h('button', { class: 'btn primary', onclick: () => openExternal(u.url) }, t('upd.open', { tag: u.latest })));
    return h('div', { class: 'card' },
      h('div', { class: 'card-title' }, t('upd.title')),
      h('p', { class: 'note' }, t('upd.desc')), rows, acts);
  }

  function logCard() {
    const outBox = h('div', { class: 'log-box' });
    const btn = h('button', { class: 'btn primary' }, t('set.logBtn'));
    btn.addEventListener('click', async () => {
      btn.disabled = true; outBox.textContent = '';
      outBox.appendChild(h('span', { class: 'mini-spin' })); outBox.appendChild(document.createTextNode(' ' + t('set.collecting')));
      const r = await sh('sh ' + q(AKAR) + ' log');
      const f = ((r.out || '').match(/^LOG=(.*)$/m) || [])[1];
      outBox.textContent = '';
      if (f) { const shown = f.replace(/^\/(sdcard|storage\/emulated\/0)\//, ''); toast(t('set.logSaved', { f: shown })); outBox.textContent = t('set.logSaved', { f: shown }); }
      else { toast(t('set.logFail'), true); outBox.textContent = (r.err || t('set.logFail')); }
      btn.disabled = false;
    });
    return h('div', { class: 'card' },
      h('div', { class: 'card-title' }, t('set.logTitle')),
      h('p', { class: 'note' }, t('set.logDesc')),
      h('div', { class: 'actions', style: 'margin-top:0' }, btn), outBox);
  }

  function tabSettings() {
    const wrap = h('div');
    if (state.bridge) { wrap.appendChild(updateCard()); wrap.appendChild(memCard()); wrap.appendChild(umountCard()); wrap.appendChild(logCard()); }

    const langGrid = h('div', { class: 'theme-grid' });
    [['system', 'swatch swatch-system'], ['en'], ['zh'], ['id']].forEach(([code, swatch]) => {
      const b = h('button', { type: 'button', class: 'theme-opt' + (I.getMode() === code ? ' active' : '') }, swatch ? h('span', { class: swatch }) : null, h('span', {}, t('lang.' + code)));
      b.addEventListener('click', () => { I.setMode(code); applyStaticI18n(); render(); toast(t('toast.langUpdated')); });
      langGrid.appendChild(b);
    });
    wrap.appendChild(h('div', { class: 'card' }, h('div', { class: 'card-title' }, t('set.langCard')), langGrid));

    const current = document.documentElement.getAttribute('data-theme') || 'system';
    const themeGrid = h('div', { class: 'theme-grid' });
    ['system', 'light', 'dark', 'amoled'].forEach((code) => {
      const b = h('button', { type: 'button', class: 'theme-opt' + (current === code ? ' active' : '') }, h('span', { class: 'swatch swatch-' + code }), h('span', {}, t('theme.' + code)));
      b.addEventListener('click', () => { applyTheme(code); themeGrid.querySelectorAll('.theme-opt').forEach((x) => x.classList.remove('active')); b.classList.add('active'); toast(t('toast.themeUpdated')); });
      themeGrid.appendChild(b);
    });
    wrap.appendChild(h('div', { class: 'card' }, h('div', { class: 'card-title' }, t('set.themeCard')), themeGrid));

    wrap.appendChild(h('div', { class: 'card' }, h('div', { class: 'card-title' }, t('set.linksCard')),
      h('p', { class: 'note' }, t('set.linksDesc')),
      h('div', { class: 'actions', style: 'margin-top:0' },
        h('button', { class: 'btn primary', onclick: () => openExternal(REPO_URL) }, t('link.repo')),
        h('button', { class: 'btn', onclick: () => openExternal(RELEASES_URL) }, t('link.releases')),
        h('button', { class: 'btn', onclick: () => openExternal(USER_URL) }, t('link.profile')))));
    return wrap;
  }

  // ---------- shell: nav + render ----------
  const TABS = [['status', tabStatus], ['modules', tabModules], ['settings', tabSettings]];
  let active = 'status';

  function applyStaticI18n() {
    document.title = t('app.title');
    document.querySelectorAll('[data-i18n]').forEach((n) => { n.textContent = t(n.getAttribute('data-i18n')); });
  }

  function render() {
    const nav = document.getElementById('nav');
    const main = document.getElementById('main');
    const keepX = nav.scrollLeft;
    nav.textContent = '';
    TABS.forEach(([id]) => nav.appendChild(h('button', { class: id === active ? 'on' : '', onclick: () => { active = id; render(); } }, t('tab.' + id))));
    nav.scrollLeft = keepX;
    main.textContent = '';
    main.appendChild(TABS.find((x) => x[0] === active)[1]());
    const on = nav.querySelector('.on');
    if (on && on.scrollIntoView) { try { on.scrollIntoView({ block: 'nearest', inline: 'center' }); } catch (e) { /* ignore */ } }
  }

  (async function init() {
    I.init();
    let theme = 'system';
    try { theme = localStorage.getItem(THEME_KEY) || 'system'; } catch (e) { /* ignore */ }
    applyTheme(theme);
    applyStaticI18n();
    try { await loadCore(); } finally { const boot = document.getElementById('boot'); if (boot && boot.parentNode) boot.parentNode.removeChild(boot); }
    render();
    const hs = document.getElementById('hstat');
    if (hs && state.version) { hs.textContent = ''; const pre = state.version.indexOf('-') >= 0 && !/^v?\d+\.\d+\.\d+-\d+-/.test(state.version); hs.appendChild(h('span', { class: 'pill ' + (pre ? 'warn' : 'info') }, state.version.split('-')[0])); }
    // Refresh the live status a few times: the monitor may still be settling right after boot.
    let ticks = 0;
    const timer = setInterval(async () => {
      ticks++;
      await loadCore();
      if (active === 'status' || active === 'modules') render();
      if (ticks >= 5) clearInterval(timer);
    }, 2000);
  })();
})();
