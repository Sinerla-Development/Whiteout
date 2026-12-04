(() => {
  const tld = window.tld;
  const C = (n) => (Math.abs(n) < 10 ? n.toFixed(1) : String(Math.round(n))).replace(/^-0(\.0)?$/, '0').replace('-', '\u2212') + ' \u00b0C';
  const pretty = (name) => String(name || '').replace(/([a-z])([A-Z])/g, '$1 $2').replace(/ ([A-Z])/g, (m, c) => ' ' + c.toLowerCase());
  const ROWS = [
    { section: 'Player' },
    { path: 'player.health', label: 'Health', type: 'bar' },
    { path: 'player.calories', label: 'Calories', type: 'bar', unit: ' kcal', raw: true },
    { path: 'player.thirst', label: 'Thirst', type: 'inv' },
    { path: 'player.fatigue', label: 'Fatigue', type: 'inv' },
    { path: 'player.freezing', label: 'Cold', type: 'inv' },
    { path: 'player.position', label: 'Position', type: 'vec' },
    { section: 'World' },
    { path: 'world.weather', label: 'Weather', type: 'text', text: (v) => pretty(v.name || v.value) },
    { path: 'world.temperature', label: 'Temperature', type: 'text', text: (v) => C(v.value) },
    { path: 'world.wind_mph', label: 'Wind', type: 'text', text: (v) => Math.round(v.value * 1.609) + ' km/h' },
    { path: 'world.windchill', label: 'Wind chill', type: 'text', text: (v) => C(v.value) },
  ];
  const ERRORS = {
    not_in_game: 'Not in a game',
    not_ready: 'Game is loading',
    unsupported: 'Not supported in this game version',
    unknown_path: 'Unknown value',
    bad_value: 'Unreadable value',
  };
  const CHIP = {
    unsupported: { text: 'Live off', title: 'Live support is only available on Windows for now' },
    off: { text: 'Live off', title: 'No connection to the game. Live support needs the Whiteout bridge in the game folder and the game running.' },
    on: { text: 'Live on', title: 'Connected to the running game' },
    old: { text: 'Live old', title: 'Update the live bridge: it does not match this Whiteout version' },
  };
  const S = { status: { state: 'off', features: {} }, values: {}, at: 0, mapKey: '' };
  const $ = (s) => document.querySelector(s);

  function fmt(n) {
    if (typeof n !== 'number' || !isFinite(n)) return '–';
    return Math.abs(n) >= 100 ? String(Math.round(n)) : n.toFixed(1).replace(/\.0$/, '');
  }

  function el(tag, cls, text) {
    const e = document.createElement(tag);
    if (cls) e.className = cls;
    if (text != null) e.textContent = text;
    return e;
  }

  function build() {
    const panel = $('#livePanel');
    if (!panel || panel.dataset.built) return;
    panel.dataset.built = '1';
    const actions = el('div', 'livepanel-actions');
    const save = el('button', 'livepanel-save', 'Save game now');
    save.type = 'button';
    save.addEventListener('click', () => saveNow('button'));
    const add = el('button', 'livepanel-add', 'Add item…');
    add.type = 'button';
    add.addEventListener('click', openItems);
    actions.append(save, add);
    panel.append(el('p', 'livepanel-status', ''), el('ul', 'livepanel-rows'), el('p', 'livepanel-foot', ''), actions);
    const ul = panel.querySelector('.livepanel-rows');
    for (const r of ROWS) {
      if (r.section) { ul.append(el('li', 'livesection', r.section)); continue; }
      const li = el('li', 'liverow');
      li.dataset.path = r.path;
      const head = el('div', 'liverow-head');
      head.append(el('span', 'liverow-label', r.label), el('span', 'liverow-value', '\u2013'));
      li.append(head);
      if (r.type === 'bar' || r.type === 'inv') {
        const bar = el('div', 'liverow-bar');
        bar.append(el('span', 'liverow-fill'));
        li.append(bar);
      } else li.classList.add('liverow-vec');
      ul.append(li);
    }
  }

  function statusLine() {
    const st = S.status;
    if (st.state === 'unsupported') return 'Live support is only available on Windows for now.';
    if (st.state === 'old') return st.error || 'Update the live bridge.';
    if (st.state !== 'on') {
      const i = S.install;
      if (i && i.supported && i.state === 'not_installed') return 'Live support is not installed. Install it in Settings, Live.';
      if (i && i.supported && i.state === 'outdated') return 'Not connected. An older bridge is installed, update it in Settings, Live.';
      if (i && i.state === 'foreign') return 'Not connected. Another mod loader uses winhttp.dll in the game folder.';
      return i && i.supported && i.state === 'installed' ? 'Not connected. Start the game to see it live.' : 'Not connected. Start the game with the Whiteout bridge installed.';
    }
    if (st.error) return 'Connected, but: ' + st.error;
    if (!st.ready) return 'Connected · waiting for the game to start';
    return 'Connected · bridge ' + (st.bridge || '?') + (st.game ? ' · TLD ' + st.game : '');
  }

  function render() {
    const st = S.status;
    const chip = $('#liveChip');
    if (chip) {
      const c = CHIP[st.state] || CHIP.off;
      chip.hidden = st.state === 'unsupported';
      chip.dataset.state = st.state;
      chip.title = c.title;
      $('#liveChipText').textContent = c.text;
    }
    const panel = $('#livePanel');
    if (!panel || panel.hidden) return;
    build();
    panel.querySelector('.livepanel-status').textContent = statusLine();
    const live = st.state === 'on' && !inMenu();
    for (const r of ROWS) {
      if (r.section) continue;
      const li = panel.querySelector('[data-path="' + r.path + '"]');
      const v = live ? S.values[r.path] : null;
      const value = li.querySelector('.liverow-value');
      const fill = li.querySelector('.liverow-fill') || { style: {} };
      const key = r.path.split('.')[1];
      const feature = (st.features || {})[key];
      const off = (title) => { li.dataset.state = 'off'; li.title = title || ''; value.textContent = '\u2013'; fill.style.width = '0%'; };
      if (live && feature === 'unsupported') { off(ERRORS.unsupported); continue; }
      if (!v || v.error) { off(v && v.error ? (ERRORS[v.error] || v.error) : ''); continue; }
      if (r.type === 'vec') {
        if (!Array.isArray(v.value) || v.value.length !== 3) { off(); continue; }
        li.dataset.state = 'on';
        li.title = 'x ' + v.value[0] + ', y ' + v.value[1] + ', z ' + v.value[2];
        value.textContent = 'X ' + fmt(v.value[0]) + ' · Z ' + fmt(v.value[2]);
        continue;
      }
      if (r.type === 'text') {
        if (v.value == null) { off(); continue; }
        li.dataset.state = 'on';
        li.title = '';
        value.textContent = r.text(v);
        continue;
      }
      if (typeof v.value !== 'number' || !(v.max > 0)) { off(); continue; }
      const share = r.type === 'inv' ? (v.max - v.value) / v.max : v.value / v.max;
      const pct = Math.max(0, Math.min(100, share * 100));
      li.dataset.state = 'on';
      li.title = r.type === 'inv' ? r.label + ' ' + fmt(v.value) + ' / ' + fmt(v.max) + ' (0 is best)' : '';
      value.textContent = r.raw ? fmt(v.value) + ' / ' + fmt(v.max) + (r.unit || '') : fmt(share * 100) + ' %';
      fill.style.width = pct.toFixed(1) + '%';
    }
    const connected = st.state === 'on';
    const scene = connected && S.values['game.scene'] && S.values['game.scene'].value;
    const err = connected && (inMenu() ? 'not_in_game' : S.values['player.health'] && S.values['player.health'].error);
    const btn = panel.querySelector('.livepanel-save');
    const canSave = canSaveNow();
    btn.disabled = !canSave;
    btn.title = canSave ? 'The game saves itself' + (shortcutText() ? ' · ' + shortcutText() : '') : st.state !== 'on' ? 'Needs a connection to the game' : (st.features || {}).save === 'unsupported' ? ERRORS.unsupported : 'Load a game first';
    const addBtn = panel.querySelector('.livepanel-add');
    const canAdd = canAddNow();
    addBtn.disabled = !canAdd;
    addBtn.title = canAdd ? 'Add items to your backpack while you play' : st.state !== 'on' ? 'Needs a connection to the game' : (st.features || {}).add_item === 'unsupported' ? ERRORS.unsupported : 'Load a game first';
    const sleeping = live && S.values['player.sleeping'] && S.values['player.sleeping'].value === true;
    const indoors = live && S.values['world.indoors'] && S.values['world.indoors'].name;
    panel.querySelector('.livepanel-foot').textContent =
      !connected ? 'Values update twice a second when connected.'
        : err ? (inMenu() ? 'In the main menu' : (ERRORS[err] || err) + (scene ? ' · scene ' + scene : ''))
          : 'Scene ' + (scene || '?') + (indoors === 'Indoors' ? ' · indoors' : indoors === 'Outdoors' ? ' · outdoors' : '') + (sleeping ? ' · sleeping' : '');
  }

  function place() {
    const chip = $('#liveChip'), panel = $('#livePanel');
    if (!chip || !panel) return;
    const r = chip.getBoundingClientRect();
    const w = panel.offsetWidth || 288;
    panel.style.top = Math.round(r.bottom + 8) + 'px';
    panel.style.left = Math.round(Math.max(8, Math.min(window.innerWidth - w - 8, r.right - w))) + 'px';
  }

  function toggle(open) {
    const chip = $('#liveChip'), panel = $('#livePanel');
    if (!chip || !panel) return;
    const next = open == null ? panel.hidden : open;
    panel.hidden = !next;
    chip.setAttribute('aria-expanded', String(next));
    if (next) { build(); render(); place(); }
  }

  async function start() {
    await tld.ready;
    if (document.readyState === 'loading') await new Promise((r) => document.addEventListener('DOMContentLoaded', r, { once: true }));
    const chip = $('#liveChip');
    if (!chip) return;
    chip.addEventListener('click', (e) => { e.stopPropagation(); toggle(); });
    document.addEventListener('click', (e) => {
      const panel = $('#livePanel');
      if (panel && !panel.hidden && !panel.contains(e.target)) toggle(false);
    });
    document.addEventListener('keydown', (e) => { if (e.key === 'Escape') toggle(false); });
    addEventListener('resize', () => { if (!$('#livePanel').hidden) place(); });
    wireSettings();
    wireItems();
    wireInstall();
    if (!tld.inTauri) { S.status = { state: 'unsupported', features: {} }; render(); return; }
    applySaveKey();
    applyIngame();
    refreshInstall(true);
    addEventListener('focus', () => refreshInstall(true));
    setInterval(() => { if (!document.hidden) refreshInstall(true); }, INSTALL_POLL_MS);
    await tld.listen('live-save', (ev) => saved(ev.payload || {}));
    await tld.listen('saves-changed', () => {
      if (S.saveAt && (Date.now() - S.saveAt < SAVE_CHECK_MS || !S.saveTimer)) { S.saveAt = 0; clearTimeout(S.saveTimer); toast('Game saved'); }
    });
    try { S.status = await tld.invoke('live_status'); } catch (e) { S.status = { state: 'off', features: {} }; }
    render();
    await tld.listen('live-status', (ev) => {
      const before = S.status.state;
      S.status = ev.payload || { state: 'off', features: {} };
      if (before === 'on' && S.status.state !== 'on') setTimeout(() => refreshInstall(true), 3000);
      if (S.status.state !== 'on') S.values = {};
      render();
      nudgeMap();
    });
    await tld.listen('live-values', (ev) => {
      S.values = ev.payload || {};
      S.at = Date.now();
      render();
      nudgeMap();
    });
  }

  const vec = (v) => (v && Array.isArray(v.value) && v.value.length === 3 && v.value.every((n) => typeof n === 'number' && isFinite(n)) && v.value.some((n) => n !== 0) ? v.value : null);

  function here() {
    if (S.status.state !== 'on' || inMenu()) return null;
    const hp = S.values['player.health'];
    if (!hp || typeof hp.value !== 'number') return null;
    const sc = S.values['game.scene'];
    if (!sc || typeof sc.value !== 'string' || !sc.value) return null;
    const pos = vec(S.values['player.position']) || vec(S.values['player.save_position']);
    return pos ? { scene: sc.value, pos: pos.slice() } : null;
  }

  function nudgeMap() {
    const L = here();
    const key = L ? L.scene + '|' + L.pos.map((n) => Math.round(n * 2) / 2).join(',') : '';
    if (key === S.mapKey) return;
    S.mapKey = key;
    if (window.tldMode && typeof tldMode.live === 'function') {
      try { tldMode.live(); } catch (e) { console.error('Live map update failed', e); }
    }
  }

  const SAVE_KEY = 'Ctrl+Alt+S';
  const INSTALL_POLL_MS = 60000;
  const MENU_SCENES = ['MainMenu', 'Boot', 'Empty'];
  const SAVE_CHECK_MS = 20000;
  const SAVE_ERRORS = {
    not_connected: 'No connection to the game. Is the Whiteout bridge installed and the game running?',
    not_in_game: 'Load a game first, then save.',
    not_ready: 'The game is still loading.',
    unsupported: 'Saving is not supported in this game version.',
    bridge_outdated: 'Update the live bridge to save from Whiteout.',
    timeout: 'The game did not answer.',
  };
  const settings = () => (tld.settings ? tld.settings() : {});
  const shortcutText = () => (settings().liveSave !== false ? (settings().liveSaveKey || SAVE_KEY) : '');

  function inMenu() {
    const sc = S.values['game.scene'];
    return !!(sc && typeof sc.value === 'string' && MENU_SCENES.includes(sc.value));
  }

  function canSaveNow() {
    const st = S.status;
    if (st.state !== 'on' || !st.ready || inMenu() || (st.features || {}).save === 'unsupported') return false;
    const hp = S.values['player.health'];
    return !!(hp && typeof hp.value === 'number');
  }

  function canAddNow() {
    return canSaveNow() && (S.status.features || {}).add_item === 'ok';
  }

  const ADD_ERRORS = {
    unknown_item: 'The game does not know this item.',
    no_main_thread: 'The game has not started running yet. Try again in a moment.',
  };

  function items() {
    const list = (typeof DATA !== 'undefined' && DATA.items) || [];
    return list.filter((i) => !i.hide && /^GEAR_[A-Za-z0-9_]+$/.test(i.id));
  }

  function findItem(text) {
    const t = String(text || '').trim().toLowerCase();
    if (!t) return null;
    const all = items();
    return all.find((i) => i.id.toLowerCase() === t || i.id.toLowerCase() === 'gear_' + t)
      || all.find((i) => i.name.toLowerCase() === t)
      || all.find((i) => (i.name + ' (' + i.id + ')').toLowerCase() === t)
      || null;
  }

  function itemStatus(msg, bad) {
    const n = $('#itemStatus');
    n.textContent = msg || '';
    n.classList.toggle('bad', !!bad);
  }

  function openItems() {
    const dlg = $('#itemDlg');
    if (!dlg) return;
    const dl = $('#itemList');
    if (!dl.childElementCount) {
      const seen = new Set();
      for (const i of items().sort((a, b) => a.name.localeCompare(b.name))) {
        const o = document.createElement('option');
        o.value = seen.has(i.name) ? i.name + ' (' + i.id + ')' : i.name;
        seen.add(i.name);
        dl.append(o);
      }
    }
    itemStatus('');
    toggle(false);
    dlg.showModal();
    $('#itemName').focus();
  }

  async function addItem(e) {
    e.preventDefault();
    const item = findItem($('#itemName').value);
    if (!item) { itemStatus('Pick an item from the list.', true); return; }
    const count = Math.max(1, Math.min(999, Math.round(Number($('#itemCount').value) || 1)));
    const cond = Math.max(1, Math.min(100, Math.round(Number($('#itemCond').value) || 100)));
    const btn = $('#itemAdd');
    btn.disabled = true;
    itemStatus('Adding ' + count + ' × ' + item.name + '…');
    try {
      const r = await tld.invoke('live_add_item', { item: item.id, count, condition: cond / 100 });
      itemStatus(r && r.queued
        ? count + ' × ' + item.name + ' will be added when you switch back to the game.'
        : 'Added ' + count + ' × ' + item.name + ' to your backpack.');
    } catch (err) {
      const k = String(err).replace(/^.*?:\s*/, '');
      itemStatus('Could not add ' + item.name + ': ' + (ADD_ERRORS[k] || SAVE_ERRORS[k] || k), true);
    } finally {
      btn.disabled = false;
    }
  }

  function saved(result) {
    if (!result || !result.ok) {
      const e = String((result && result.error) || 'failed').replace(/^.*?:\s*/, '');
      toast('Could not save the game: ' + (SAVE_ERRORS[e] || e), 'err');
      return;
    }
    S.saveAt = Date.now();
    clearTimeout(S.saveTimer);
    if (result.queued) {
      toast('The game will save when you switch back to it.');
      S.saveTimer = 0;
      return;
    }
    toast('Saving the game…');
    S.saveTimer = setTimeout(() => {
      if (!S.saveAt) return;
      S.saveAt = 0;
      toast('The game did not save. It may not allow saving right now, for example during a struggle.', 'warn');
    }, SAVE_CHECK_MS);
  }

  async function saveNow(source) {
    try { const r = await tld.invoke('live_save'); saved({ ok: true, queued: !!(r && r.queued), source }); }
    catch (e) { saved({ ok: false, error: String(e), source }); }
  }

  function note(msg, bad) {
    const n = $('#liveSaveNote');
    if (!n) return;
    n.textContent = msg || 'Click the box and press the keys you want. Use Ctrl or Alt with a letter or a function key.';
    n.classList.toggle('bad', !!bad);
  }

  async function applySaveKey() {
    const s = settings();
    try {
      await tld.invoke('live_save_key', { accel: s.liveSave !== false ? (s.liveSaveKey || SAVE_KEY) : null });
      note();
      return true;
    } catch (e) {
      note('Could not reserve ' + (s.liveSaveKey || SAVE_KEY) + ': another program may already use it. Choose a different shortcut.', true);
      return false;
    }
  }

  async function applyIngame() {
    try { await tld.invoke('live_config', { ingameSave: settings().liveIngameSave !== false, background: settings().liveBackground !== false }); } catch (e) { }
  }

  async function set(patch) {
    try { await tld.saveSettings(patch); return true; } catch (e) { toast('Could not save the setting: ' + e, 'err'); return false; }
  }

  function fill() {
    const s = settings();
    renderInstall();
    refreshInstall(false);
    if (!$('#liveSaveChk')) return;
    $('#liveSaveChk').checked = s.liveSave !== false;
    $('#liveSaveKey').value = s.liveSaveKey || SAVE_KEY;
    $('#liveSaveKey').disabled = s.liveSave === false;
    $('#liveIngameChk').checked = s.liveIngameSave !== false;
    $('#liveBgChk').checked = s.liveBackground !== false;
  }

  async function chooseKey(key) {
    const before = settings().liveSaveKey || SAVE_KEY;
    await set({ liveSaveKey: key });
    if (!(await applySaveKey()) && key !== before) {
      await set({ liveSaveKey: before });
      const ok = await applySaveKey();
      note(key + ' is already used by another program. ' + (ok ? 'Kept ' + before + '.' : 'The shortcut is off until you choose another.'), true);
    }
    fill();
    render();
  }

  function wireItems() {
    const f = $('#itemForm');
    if (f) f.addEventListener('submit', addItem);
  }

  function wireSettings() {
    if (!$('#liveSaveChk')) return;
    $('#liveSaveChk').addEventListener('change', async (e) => { await set({ liveSave: e.target.checked }); await applySaveKey(); fill(); render(); });
    $('#liveIngameChk').addEventListener('change', async (e) => { await set({ liveIngameSave: e.target.checked }); applyIngame(); });
    $('#liveBgChk').addEventListener('change', async (e) => { await set({ liveBackground: e.target.checked }); applyIngame(); });
    $('#liveSaveReset').addEventListener('click', () => chooseKey(SAVE_KEY));
    $('#liveSaveKey').addEventListener('keydown', (e) => {
      if (e.key === 'Tab' || e.key === 'Escape') return;
      e.preventDefault();
      e.stopPropagation();
      const k = window.tldAccelOf ? tldAccelOf(e) : null;
      if (!k) { if (!['Control', 'Alt', 'Shift', 'Meta'].includes(e.key)) note('Use Ctrl or Alt together with a letter or a function key.', true); return; }
      chooseKey(k);
    });
  }

  const INSTALL_ERRORS = {
    game_running: 'Close the game first. Windows keeps the file in use while the game runs.',
    foreign: 'Another mod loader already uses winhttp.dll in the game folder, so Whiteout leaves it alone.',
    no_game: 'The Long Dark was not found. Choose the game folder.',
    not_bundled: 'This build of Whiteout has no bridge inside.',
    windows_only: 'Live support is only available on Windows for now.',
    verify_failed: 'The file was copied but does not match. Try again.',
  };
  function installError(e) {
    const t = String(e || 'failed');
    if (/^permission/.test(t)) return 'Whiteout may not write to the game folder. Run it once as administrator, or copy winhttp.dll by hand.';
    const k = t.replace(/^.*?:\s*/, '');
    return INSTALL_ERRORS[t] || INSTALL_ERRORS[k] || t;
  }
  const STATE_TEXT = {
    installed: ['Installed', (i) => 'Version ' + (i.installedVersion || '?') + '.'],
    outdated: ['Update available', (i) => 'Installed ' + (i.installedVersion === 'older' ? 'an older version' : i.installedVersion) + ', this Whiteout has ' + (i.bundledVersion || '?') + '.'],
    not_installed: ['Not installed', () => 'Whiteout puts winhttp.dll next to tld.exe.'],
    foreign: ['Another mod loader', () => 'A winhttp.dll that is not Whiteout\'s is in the game folder.'],
    no_game: ['Game not found', () => 'Choose the folder that has tld.exe.'],
  };

  function installNote(msg, bad) {
    const n = $('#liveInstallNote');
    if (!n) return;
    n.textContent = msg || '';
    n.classList.toggle('bad', !!bad);
  }

  function renderInstall() {
    const i = S.install;
    const btn = $('#liveInstallBtn');
    if (!btn) return;
    const auto = $('#liveAutoChk');
    if (auto) auto.checked = settings().liveAutoInstall === true;
    if (!i || !i.supported) {
      $('#liveInstallState').textContent = !i ? 'Checking…' : 'Not available';
      $('#liveInstallText').textContent = i ? installError(i.reason) : '';
      $('#liveInstallPath').textContent = '';
      ['#liveInstallBtn', '#liveRemoveBtn', '#liveFolderBtn', '#liveAutoFindBtn'].forEach((q) => { $(q).disabled = true; });
      if (auto) auto.disabled = true;
      return;
    }
    if (auto) auto.disabled = false;
    const [title, text] = STATE_TEXT[i.state] || [i.state, () => ''];
    $('#liveInstallState').textContent = title;
    $('#liveInstallText').textContent = text(i) + (i.otherLoader ? ' Also found ' + i.otherLoader + ' from another mod loader.' : '');
    $('#liveInstallPath').textContent = i.gameDir ? i.gameDir + (i.foundBy === 'custom' ? ' (chosen by you)' : ' (found through Steam)') : '';
    btn.textContent = i.state === 'outdated' ? 'Update' : i.state === 'installed' ? 'Installed' : 'Install';
    btn.disabled = S.installing || !(i.state === 'not_installed' || i.state === 'outdated');
    $('#liveRemoveBtn').disabled = S.installing || !(i.state === 'installed' || i.state === 'outdated');
    $('#liveFolderBtn').disabled = S.installing;
    $('#liveAutoFindBtn').disabled = S.installing || !settings().liveGameDir;
    if (i.gameRunning && (i.state === 'not_installed' || i.state === 'outdated') && !S.installNoteSet) installNote('Waiting for the game to close before installing.');
  }

  function askBar(show) {
    const bar = $('#liveAskBar');
    if (bar) bar.hidden = !show;
  }

  async function refreshInstall(auto) {
    if (!tld.inTauri) return;
    try { S.install = await tld.invoke('live_install_status', { dir: settings().liveGameDir || null }); } catch (e) { S.install = null; }
    renderInstall();
    render();
    if (auto) maybeAuto();
  }

  function maybeAuto() {
    const i = S.install;
    if (!i || !i.supported || !i.gameDir) { askBar(false); return; }
    const needs = i.state === 'not_installed' || i.state === 'outdated';
    if (!needs) { askBar(false); return; }
    const pref = settings().liveAutoInstall;
    if (pref === true) { askBar(false); if (!i.gameRunning) install('auto'); return; }
    askBar(pref == null);
  }

  async function install(source) {
    if (S.installing) return;
    const was = S.install && S.install.state;
    S.installing = true;
    S.installNoteSet = false;
    renderInstall();
    try {
      S.install = await tld.invoke('live_install', { dir: settings().liveGameDir || null });
      installNote('');
      if (S.install.state === 'installed') toast(was === 'outdated' ? 'Live support updated to ' + (S.install.installedVersion || 'the new version') + '.' : 'Live support installed. Start the game to see it live.');
    } catch (e) {
      const msg = installError(e);
      S.installNoteSet = true;
      installNote(msg, true);
      if (source !== 'auto' || !/game_running/.test(String(e))) toast('Could not install live support: ' + msg, 'err');
    } finally {
      S.installing = false;
      renderInstall();
      render();
    }
  }

  async function uninstall() {
    if (S.installing) return;
    S.installing = true;
    renderInstall();
    try {
      S.install = await tld.invoke('live_uninstall', { dir: settings().liveGameDir || null });
      if (settings().liveAutoInstall === true) await set({ liveAutoInstall: false });
      installNote('Removed. Turn on "Keep live support installed" to put it back automatically.');
      toast('Live support removed from the game folder.');
    } catch (e) {
      installNote(installError(e), true);
      toast('Could not remove live support: ' + installError(e), 'err');
    } finally {
      S.installing = false;
      renderInstall();
      render();
    }
  }

  async function chooseFolder() {
    if (!tld.dialog || !tld.dialog.open) return;
    const p = await tld.dialog.open({ directory: true, multiple: false, title: 'Choose The Long Dark folder (the one with tld.exe)', defaultPath: (S.install && S.install.gameDir) || undefined }).catch(() => null);
    if (!p) return;
    await set({ liveGameDir: String(p) });
    await refreshInstall(false);
    if (S.install && S.install.state === 'no_game') installNote('That folder has no tld.exe.', true); else installNote('');
  }

  function wireInstall() {
    if (!$('#liveInstallBtn')) return;
    $('#liveInstallBtn').addEventListener('click', () => install('button'));
    $('#liveRemoveBtn').addEventListener('click', uninstall);
    $('#liveFolderBtn').addEventListener('click', chooseFolder);
    $('#liveAutoFindBtn').addEventListener('click', async () => { await set({ liveGameDir: null }); installNote(''); refreshInstall(false); });
    $('#liveAutoChk').addEventListener('change', async (e) => { await set({ liveAutoInstall: e.target.checked }); refreshInstall(true); });
    $('#liveAskYes').addEventListener('click', async () => { askBar(false); await set({ liveAutoInstall: true }); install('ask'); });
    $('#liveAskNo').addEventListener('click', async () => { askBar(false); await set({ liveAutoInstall: false }); renderInstall(); });
  }

  window.tldLive = { state: () => S, render, toggle, here, fill, saveNow, openItems, findItem, refreshInstall };
  start();
})();
