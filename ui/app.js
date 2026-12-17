import { api } from './api.js';
import { highlight, langOf } from './highlight.js';

const $ = (id) => document.getElementById(id);
const S = {
  info: null, projects: [], project: null, tree: [], open: null, openKind: null, dirty: false,
  expanded: new Set(['source', 'assets']), aiSince: 0, aiBusy: false, job: null, jobBusy: false,
  lastBuildLog: '', saveTimer: null, hlTimer: null,
};
const esc = (s) => String(s).replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const wide = () => window.matchMedia('(min-width: 901px)').matches;

/* ---------- toast / diálogos ---------- */
let toastTimer;
function toast(msg, isErr = false) {
  const t = $('toast');
  t.textContent = msg; t.className = 'toast' + (isErr ? ' err' : '');
  clearTimeout(toastTimer); toastTimer = setTimeout(() => t.classList.add('hidden'), isErr ? 5000 : 2200);
}
const fail = (e) => toast(e && e.message ? e.message : String(e), true);

function sheet(html) {
  $('sheet').innerHTML = html; $('modal').classList.remove('hidden');
}
function closeSheet() { $('modal').classList.add('hidden'); $('sheet').innerHTML = ''; }
$('modal').addEventListener('pointerdown', (e) => { if (e.target === $('modal')) closeSheet(); });

function ask(title, label, value = '', ok = 'Confirmar') {
  return new Promise((resolve) => {
    sheet(`<h3>${esc(title)}</h3><label class="field"><span>${esc(label)}</span><input id="ask-in" value="${esc(value)}" autocapitalize="off" autocomplete="off" spellcheck="false"></label>
      <div class="actions"><button class="btn ghost" id="ask-no">Cancelar</button><button class="btn primary" id="ask-ok">${esc(ok)}</button></div>`);
    const inp = $('ask-in'); inp.focus(); inp.select();
    const done = (v) => { closeSheet(); resolve(v); };
    $('ask-no').onclick = () => done(null);
    $('ask-ok').onclick = () => done(inp.value.trim());
    inp.onkeydown = (e) => { if (e.key === 'Enter') done(inp.value.trim()); };
  });
}
function confirmBox(title, msg, ok = 'Excluir') {
  return new Promise((resolve) => {
    sheet(`<h3>${esc(title)}</h3><p class="muted">${esc(msg)}</p><div class="actions"><button class="btn ghost" id="c-no">Cancelar</button><button class="btn primary" id="c-ok" style="background:var(--danger);box-shadow:none">${esc(ok)}</button></div>`);
    $('c-no').onclick = () => { closeSheet(); resolve(false); };
    $('c-ok').onclick = () => { closeSheet(); resolve(true); };
  });
}
function menu(title, items) {
  sheet(`<h3>${esc(title)}</h3>` + items.map((it, i) => `<button class="menu-item ${it.danger ? 'danger' : ''}" data-i="${i}"><svg><use href="#${it.icon}"/></svg>${esc(it.label)}</button>`).join(''));
  $('sheet').querySelectorAll('.menu-item').forEach((b) => (b.onclick = () => { closeSheet(); items[+b.dataset.i].run(); }));
}

/* ---------- navegação ---------- */
function setView(view, panel) {
  document.body.dataset.view = view;
  if (panel) document.body.dataset.panel = panel;
  const p = document.body.dataset.panel, v = document.body.dataset.view;
  document.querySelectorAll('#bottom button').forEach((b) => b.classList.toggle('on', b.dataset.view === v && (v !== 'panel' || b.dataset.panel === p)));
  document.querySelectorAll('#ptabs button').forEach((b) => b.classList.toggle('on', b.dataset.panel === p));
}
$('bottom').addEventListener('click', (e) => { const b = e.target.closest('button'); if (b) setView(b.dataset.view, b.dataset.panel); });
$('ptabs').addEventListener('click', (e) => { const b = e.target.closest('button'); if (b) setView('panel', b.dataset.panel); });

function showScreen(name) {
  $('home').classList.toggle('hidden', name !== 'home');
  $('ide').classList.toggle('hidden', name !== 'ide');
}

/* ---------- home ---------- */
async function loadHome() {
  S.projects = await api('projects_list');
  const g = $('project-grid');
  if (!S.projects.length) {
    g.innerHTML = '<div class="empty-home" style="grid-column:1/-1">Nenhum projeto ainda.<br>Toque em <b>Novo projeto</b> para começar.</div>';
  } else {
    g.innerHTML = S.projects.map((p) => `<div class="pcard" role="button" tabindex="0" data-name="${esc(p.name)}">
      <div class="thumb"><svg><use href="#i-code"/></svg></div><h3>${esc(p.name)}</h3>
      <div class="meta"><span>${new Date(p.modified_ms).toLocaleDateString()}</span>${p.has_build ? '<span class="badge ok">compilado</span>' : ''}</div>
      <button class="icon-btn sm del" data-del="${esc(p.name)}" aria-label="Excluir"><svg><use href="#i-x"/></svg></button></div>`).join('');
  }
  $('ws-path').textContent = 'Pasta: ' + S.info.workspace;
}
$('project-grid').addEventListener('click', async (e) => {
  const del = e.target.closest('[data-del]');
  if (del) {
    e.stopPropagation();
    if (await confirmBox('Excluir projeto', `Apagar “${del.dataset.del}” e todos os arquivos?`)) {
      try { await api('project_delete', { name: del.dataset.del }); await loadHome(); } catch (err) { fail(err); }
    }
    return;
  }
  const c = e.target.closest('.pcard');
  if (c) openProject(c.dataset.name).catch(fail);
});

$('new-project').onclick = () => {
  let tpl = S.info.templates[0].id;
  sheet(`<h3>Novo projeto</h3>
    <label class="field"><span>Nome (letras, números, - e _)</span><input id="np-name" autocapitalize="off" autocomplete="off" placeholder="meu-jogo"></label>
    ${S.info.templates.map((t) => `<div class="opt ${t.id === tpl ? 'on' : ''}" data-t="${t.id}"><div><b>${esc(t.title)}</b><span>${esc(t.description)}</span></div></div>`).join('')}
    <div class="actions"><button class="btn ghost" id="np-no">Cancelar</button><button class="btn primary" id="np-ok">Criar</button></div>`);
  $('np-name').focus();
  $('sheet').querySelectorAll('.opt').forEach((o) => (o.onclick = () => {
    tpl = o.dataset.t; $('sheet').querySelectorAll('.opt').forEach((x) => x.classList.toggle('on', x === o));
  }));
  $('np-no').onclick = closeSheet;
  const go = async () => {
    const name = $('np-name').value.trim();
    try { await api('project_create', { name, template: tpl }); closeSheet(); await openProject(name); } catch (e) { fail(e); }
  };
  $('np-ok').onclick = go;
  $('np-name').onkeydown = (e) => { if (e.key === 'Enter') go(); };
};
$('home-settings').onclick = openSettings;

/* ---------- projeto aberto ---------- */
async function openProject(name) {
  await flushSave();
  S.project = name; S.open = null; S.dirty = false; S.aiSince = 0;
  $('proj-name').textContent = name; $('file-name').textContent = '';
  $('chat').innerHTML = ''; renderChatIntro();
  showScreen('ide'); setView('editor', 'play');
  api('settings_set', { last_project: name }).catch(() => {});
  await refreshTree();
  const first = ['source/PlayState.hx', 'source/Main.hx'].find((p) => S.tree.some((e) => e.path === p));
  if (first) await openFile(first, false); else showEditor(null);
  loadYml(); $('repo-name').value = name;
  await ai.attach();
  const pv = await api('preview_url', { project: name });
  if (pv.has_build) loadGame(pv.url); else showOverlay('empty');
  if (wide()) setView('editor', 'play');
}
$('btn-home').onclick = async () => { await flushSave(); showScreen('home'); loadHome().catch(fail); };

/* ---------- árvore de arquivos ---------- */
async function refreshTree() {
  S.tree = await api('tree', { project: S.project });
  renderTree();
}
function buildNodes() {
  const root = { children: new Map(), path: '' };
  for (const e of S.tree) {
    const parts = e.path.split('/');
    let n = root;
    parts.forEach((p, i) => {
      const path = parts.slice(0, i + 1).join('/');
      if (!n.children.has(p)) n.children.set(p, { name: p, path, is_dir: i < parts.length - 1 || e.is_dir, size: 0, children: new Map() });
      n = n.children.get(p);
      if (i === parts.length - 1) { n.is_dir = e.is_dir; n.size = e.size; }
    });
  }
  return root;
}
function renderTree() {
  const out = [];
  (function rec(node, depth) {
    const kids = [...node.children.values()].sort((a, b) => (b.is_dir - a.is_dir) || a.name.localeCompare(b.name));
    for (const k of kids) {
      const open = S.expanded.has(k.path);
      const ext = k.is_dir ? '' : (k.name.includes('.') ? k.name.split('.').pop().slice(0, 3) : '·');
      out.push(`<div class="node ${S.open === k.path ? 'active' : ''}" data-path="${esc(k.path)}" data-dir="${k.is_dir ? 1 : 0}" style="padding-left:${8 + depth * 14}px">
        ${k.is_dir ? `<svg class="twist ${open ? 'open' : ''}"><use href="#i-chev"/></svg>` : `<span class="ext">${esc(ext)}</span>`}
        <span class="name">${esc(k.name)}</span>
        <button class="icon-btn sm more" data-more="${esc(k.path)}" aria-label="Opções"><svg><use href="#i-more"/></svg></button></div>`);
      if (k.is_dir && open) rec(k, depth + 1);
    }
  })(buildNodes(), 0);
  $('tree').innerHTML = out.join('') || '<p class="muted small" style="padding:12px">Projeto vazio.</p>';
}
$('tree').addEventListener('click', (e) => {
  const more = e.target.closest('[data-more]');
  if (more) { e.stopPropagation(); nodeMenu(more.dataset.more); return; }
  const n = e.target.closest('.node');
  if (!n) return;
  if (n.dataset.dir === '1') { const p = n.dataset.path; S.expanded.has(p) ? S.expanded.delete(p) : S.expanded.add(p); renderTree(); }
  else openFile(n.dataset.path).catch(fail);
});
function dirOf(path) {
  const e = S.tree.find((x) => x.path === path);
  if (e && e.is_dir) return path;
  return path.includes('/') ? path.slice(0, path.lastIndexOf('/')) : '';
}
function nodeMenu(path) {
  const base = dirOf(path);
  menu(path, [
    { label: 'Novo arquivo aqui', icon: 'i-file-plus', run: () => newEntry(false, base) },
    { label: 'Nova pasta aqui', icon: 'i-folder-plus', run: () => newEntry(true, base) },
    { label: 'Renomear / mover', icon: 'i-more', run: async () => {
      const to = await ask('Renomear', 'Novo caminho', path); if (!to || to === path) return;
      try { await flushSave(); await api('file_rename', { project: S.project, from: path, to }); if (S.open === path) S.open = to; await refreshTree(); if (S.open === to) $('file-name').textContent = to; } catch (e) { fail(e); }
    } },
    { label: 'Excluir', icon: 'i-x', danger: true, run: async () => {
      if (!(await confirmBox('Excluir', `Apagar “${path}”?`))) return;
      try { await api('file_delete', { project: S.project, path }); if (S.open === path || (S.open || '').startsWith(path + '/')) showEditor(null); await refreshTree(); } catch (e) { fail(e); }
    } },
  ]);
}
async function newEntry(isDir, base = 'source') {
  const prefix = base ? base + '/' : '';
  const path = await ask(isDir ? 'Nova pasta' : 'Novo arquivo', 'Caminho', prefix + (isDir ? '' : 'NovoArquivo.hx'));
  if (!path) return;
  try {
    await api('file_create', { project: S.project, path, is_dir: isDir });
    if (base) S.expanded.add(base);
    const parts = path.split('/'); for (let i = 1; i < parts.length; i++) S.expanded.add(parts.slice(0, i).join('/'));
    await refreshTree();
    if (!isDir) await openFile(path);
  } catch (e) { fail(e); }
}
$('t-newfile').onclick = () => newEntry(false, S.open ? dirOf(S.open) : 'source');
$('t-newdir').onclick = () => newEntry(true, 'assets');
$('t-refresh').onclick = () => refreshTree().catch(fail);
$('t-upload').onclick = () => $('upload-input').click();
$('upload-input').onchange = async (e) => {
  for (const f of e.target.files) {
    try {
      const b64 = await new Promise((res, rej) => { const r = new FileReader(); r.onload = () => res(r.result.split(',')[1] || ''); r.onerror = rej; r.readAsDataURL(f); });
      await api('file_write_b64', { project: S.project, path: 'assets/' + f.name.replace(/[^\w.\- ]/g, '_'), b64 });
      toast('Adicionado: assets/' + f.name);
    } catch (err) { fail(err); }
  }
  e.target.value = ''; S.expanded.add('assets'); refreshTree().catch(fail);
};

/* ---------- editor ---------- */
const ta = $('ta'), hl = $('hl'), gutter = $('gutter');
function showEditor(kind) {
  $('editor-empty').classList.toggle('hidden', kind !== null);
  $('editor-wrap').classList.toggle('hidden', kind !== 'text');
  $('asset-view').classList.toggle('hidden', kind !== 'binary');
  S.openKind = kind;
  if (kind === null) { S.open = null; $('file-name').textContent = ''; renderTree(); }
}
function paint() {
  const lang = langOf(S.open || '');
  hl.innerHTML = highlight(ta.value, lang);
  const n = ta.value.split('\n').length;
  if (gutter.dataset.n !== String(n)) { gutter.dataset.n = n; gutter.textContent = Array.from({ length: n }, (_, i) => i + 1).join('\n'); }
}
function syncScroll() { hl.scrollTop = ta.scrollTop; hl.scrollLeft = ta.scrollLeft; gutter.scrollTop = ta.scrollTop; }
ta.addEventListener('scroll', syncScroll);
ta.addEventListener('input', () => {
  S.dirty = true; $('save-state').textContent = 'Editando…';
  clearTimeout(S.hlTimer); S.hlTimer = setTimeout(() => { paint(); syncScroll(); }, ta.value.length > 150000 ? 250 : 0);
  clearTimeout(S.saveTimer); S.saveTimer = setTimeout(() => flushSave(), 900);
});
ta.addEventListener('keydown', (e) => {
  if ((e.ctrlKey || e.metaKey) && e.key === 's') { e.preventDefault(); flushSave(); return; }
  if (e.key === 'Tab') { e.preventDefault(); insertText('\t'); return; }
  if (e.key === 'Enter') {
    const v = ta.value, pos = ta.selectionStart;
    const lineStart = v.lastIndexOf('\n', pos - 1) + 1;
    const line = v.slice(lineStart, pos);
    let indent = (line.match(/^[ \t]*/) || [''])[0];
    const before = v.slice(0, pos).trimEnd();
    const extra = before.endsWith('{') ? '\t' : '';
    const closing = v[pos] === '}' && extra ? '\n' + indent : '';
    e.preventDefault();
    insertText('\n' + indent + extra + closing);
    if (closing) { const p = ta.selectionStart - closing.length; ta.setSelectionRange(p, p); }
  }
});
function insertText(t) {
  ta.focus();
  const s = ta.selectionStart, e = ta.selectionEnd;
  if (!document.execCommand || !document.execCommand('insertText', false, t)) {
    ta.setRangeText(t, s, e, 'end'); ta.dispatchEvent(new Event('input'));
  }
}
const SYMS = ['⇥', '{', '}', '(', ')', '[', ']', ';', '"', "'", '.', ',', '=', ':', '<', '>', '!', '+', '-', '*', '/', '_', '#', '@', '&', '|'];
$('symbols').innerHTML = SYMS.map((s) => `<button data-s="${esc(s)}" aria-label="${esc(s)}">${esc(s)}</button>`).join('');
$('symbols').addEventListener('pointerdown', (e) => {
  const b = e.target.closest('button'); if (!b) return;
  e.preventDefault(); // mantém o foco (e o teclado) no editor
  insertText(b.dataset.s === '⇥' ? '\t' : b.dataset.s);
});

async function flushSave() {
  clearTimeout(S.saveTimer);
  if (!S.dirty || !S.open || S.openKind !== 'text') return;
  S.dirty = false;
  try { await api('file_write', { project: S.project, path: S.open, text: ta.value }); $('save-state').textContent = 'Salvo ✓'; }
  catch (e) { S.dirty = true; $('save-state').textContent = 'Erro ao salvar'; fail(e); }
}
async function openFile(path, switchView = true, line = 0) {
  await flushSave();
  const r = await api('file_read', { project: S.project, path });
  S.open = path; $('file-name').textContent = path;
  if (r.kind === 'text') {
    showEditor('text'); ta.value = r.text; S.dirty = false; $('save-state').textContent = '';
    paint(); ta.scrollTop = 0; ta.scrollLeft = 0; syncScroll();
    if (line > 0) {
      const lines = ta.value.split('\n'); let off = 0;
      for (let i = 0; i < line - 1 && i < lines.length; i++) off += lines[i].length + 1;
      ta.setSelectionRange(off, off + (lines[line - 1] || '').length);
      ta.scrollTop = Math.max(0, (line - 4) * 20); syncScroll();
    }
  } else {
    showEditor('binary');
    const isImg = /\.(png|jpe?g|gif|webp|bmp)$/i.test(path) && r.b64;
    $('asset-view').innerHTML = (isImg ? `<img alt="" src="data:image/${path.split('.').pop().toLowerCase().replace('jpg', 'jpeg')};base64,${r.b64}">` : '') +
      `<div><b>${esc(path)}</b><br><span class="small">arquivo binário · ${r.size} bytes</span></div>`;
  }
  renderTree();
  if (switchView && !wide()) setView('editor');
}
async function reloadOpenFile() {
  if (S.open && !S.dirty && S.openKind === 'text') {
    try { const r = await api('file_read', { project: S.project, path: S.open }); if (r.kind === 'text' && r.text !== ta.value) { ta.value = r.text; paint(); } } catch { /* removido */ }
  }
}

/* ---------- jobs (Termux) ---------- */
function linkify(text) {
  return esc(text).replace(/((?:source|assets)\/[\w\/.\-]+\.\w+):(\d+):/g, (m, f, l) => `<a data-file="${f}" data-line="${l}">${f}:${l}:</a>`);
}
document.addEventListener('click', (e) => {
  const a = e.target.closest('a[data-file]');
  if (a) { openFile(a.dataset.file, true, +a.dataset.line).catch(fail); if (wide()) setView('editor'); }
});
function setBadge(cls, text) { const b = $('job-badge'); b.className = 'badge ' + cls; b.textContent = text; }

async function runJob(payload, { title = 'Log', onLog } = {}) {
  if (S.jobBusy) throw new Error('Já existe uma tarefa em andamento.');
  S.jobBusy = true; $('log-title').textContent = title; $('log').textContent = 'Aguardando o Termux…'; setBadge('run', 'em andamento');
  document.querySelectorAll('#btn-setup,#btn-build,#btn-push,#btn-runs,#btn-download,#btn-run').forEach((b) => (b.disabled = true));
  try {
    const { id } = await api('job_start', payload);
    let st, waited = 0;
    for (;;) {
      await sleep(900);
      st = await api('job_status', { id });
      const logEl = $('log'), near = logEl.scrollHeight - logEl.scrollTop - logEl.clientHeight < 40;
      logEl.innerHTML = linkify(st.log || (st.state === 'queued' ? 'Na fila — aguardando o agente do Termux…' : ''));
      if (near) logEl.scrollTop = logEl.scrollHeight;
      if (onLog) onLog(st);
      if (st.state === 'done') break;
      if (st.state === 'queued' && (waited += 0.9) > 25 && !S.info.agent_connected) throw new Error('O Termux não respondeu. Inicie o agente (aba Build) e tente de novo.');
    }
    setBadge(st.exit === 0 ? 'ok' : 'err', st.exit === 0 ? 'concluído' : 'falhou (' + st.exit + ')');
    return st;
  } catch (e) { setBadge('err', 'erro'); throw e; }
  finally {
    S.jobBusy = false;
    document.querySelectorAll('#btn-setup,#btn-build,#btn-push,#btn-runs,#btn-download,#btn-run').forEach((b) => (b.disabled = false));
    pollInfo();
  }
}

/* ---------- jogar ---------- */
function loadGame(url) { $('play-overlay').classList.remove('on'); $('game').src = url + '?t=' + Date.now(); $('play-state').textContent = ''; S.gameUrl = url; }
function showOverlay(kind, data = {}) {
  const o = $('play-overlay'); o.classList.add('on');
  if (kind === 'empty') o.innerHTML = '<p class="muted">Nenhuma versão compilada ainda.</p><button class="btn primary" id="ov-run"><svg><use href="#i-play"/></svg>Compilar e jogar</button>';
  if (kind === 'noenv') o.innerHTML = '<p><b>Ambiente Haxe ainda não instalado.</b></p><p class="muted small">Conecte o Termux e instale o ambiente na aba Build (uma vez só).</p><button class="btn primary" id="ov-build">Abrir Build</button>';
  if (kind === 'compiling') o.innerHTML = '<div class="spinner"></div><p>Compilando…</p><pre id="ov-log"></pre>';
  if (kind === 'error') o.innerHTML = `<p><b>O build falhou.</b></p><pre>${linkify(data.log || '')}</pre><div class="row wrap" style="justify-content:center"><button class="btn primary" id="ov-fix"><svg><use href="#i-spark"/></svg>Pedir à IA para corrigir</button><button class="btn" id="ov-retry">Tentar de novo</button></div>`;
  const on = (id, fn) => { const b = $(id); if (b) b.onclick = fn; };
  on('ov-run', compileAndPlay); on('ov-retry', compileAndPlay); on('ov-build', () => setView('panel', 'build'));
  on('ov-fix', () => { setView('panel', 'ai'); ai.send('O build HTML5 falhou com este log. Corrija os erros no código e compile de novo:\n\n' + (data.log || '').slice(-3500)); });
}
async function compileAndPlay() {
  if (!S.project) return;
  setView('panel', 'play');
  await flushSave();
  await pollInfo();
  if (!S.info.agent_connected) { showOverlay('noenv'); $('play-overlay').insertAdjacentHTML('afterbegin', '<p><b>Termux desconectado.</b></p>'); return; }
  if (!S.info.env_ready) { showOverlay('noenv'); return; }
  showOverlay('compiling');
  try {
    const st = await runJob({ kind: 'build_html5', project: S.project }, { title: 'Build HTML5', onLog: (s) => { const l = $('ov-log'); if (l) { l.textContent = (s.log || '').split('\n').slice(-6).join('\n'); } } });
    S.lastBuildLog = st.log;
    if (st.exit === 0) { const pv = await api('preview_url', { project: S.project }); loadGame(pv.url); } else showOverlay('error', { log: st.log });
  } catch (e) { showOverlay('error', { log: e.message }); }
}
$('btn-run').onclick = () => compileAndPlay().catch(fail);
$('play-reload').onclick = () => { if (S.gameUrl) loadGame(S.gameUrl); else compileAndPlay(); };
$('play-full').onclick = () => { const s = $('stage'); (s.requestFullscreen || s.webkitRequestFullscreen || (() => toast('Tela cheia indisponível'))).call(s); };

/* ---------- build ---------- */
async function loadYml() {
  try { const r = await api('build_yml_get', { project: S.project }); $('yml').value = r.text; S.ymlExample = r.example; } catch (e) { fail(e); }
}
$('yml-save').onclick = () => api('build_yml_set', { project: S.project, text: $('yml').value }).then(() => toast('build.yml salvo')).catch(fail);
$('yml-example').onclick = () => { if ($('yml').value && !confirm('Substituir o conteúdo atual pelo exemplo?')) return; $('yml').value = S.ymlExample || ''; };
$('btn-build').onclick = () => compileAndPlay().then(() => {}).catch(fail);
$('btn-setup').onclick = () => runJob({ kind: 'setup' }, { title: 'Instalando ambiente Haxe' }).then((st) => toast(st.exit === 0 ? 'Ambiente instalado!' : 'A instalação falhou — veja o log', st.exit !== 0)).catch(fail);
$('btn-push').onclick = async () => {
  const repo = $('repo-name').value.trim();
  try {
    await flushSave();
    await api('build_yml_set', { project: S.project, text: $('yml').value });
    const st = await runJob({ kind: 'git_push', project: S.project, repo, visibility: $('repo-vis').value, message: $('commit-msg').value }, { title: 'Enviando para o GitHub' });
    toast(st.exit === 0 ? 'Enviado ao GitHub!' : 'Falhou — veja o log', st.exit !== 0);
  } catch (e) { fail(e); }
};
$('btn-runs').onclick = () => runJob({ kind: 'gh_runs', project: S.project }, { title: 'Builds no GitHub' }).catch(fail);
$('btn-download').onclick = () => runJob({ kind: 'gh_download', project: S.project }, { title: 'Baixando build' }).catch(fail);
$('copy-cmd').onclick = async () => {
  try { await navigator.clipboard.writeText($('agent-cmd').textContent); toast('Comando copiado'); }
  catch { const r = document.createRange(); r.selectNodeContents($('agent-cmd')); getSelection().removeAllRanges(); getSelection().addRange(r); toast('Selecione e copie o comando'); }
};

async function pollInfo() {
  try {
    S.info = await api('info');
    const on = S.info.agent_connected;
    $('agent-chip').classList.toggle('on', on);
    $('agent-chip').querySelector('span').textContent = on ? 'Termux conectado' : 'Termux offline';
    const b = $('env-badge'); b.className = 'badge ' + (on && S.info.env_ready ? 'ok' : on ? 'run' : 'err');
    b.textContent = !on ? 'Termux offline' : S.info.env_ready ? 'pronto' : 'Termux conectado · ambiente não instalado';
  } catch { /* ignora */ }
}
$('agent-chip').onclick = () => setView('panel', 'build');

/* ---------- IA ---------- */
function mdLite(t) {
  const parts = String(t).split(/```/);
  return parts.map((p, i) => (i % 2 ? `<pre>${esc(p.replace(/^\w*\n/, ''))}</pre>` : esc(p).replace(/`([^`\n]+)`/g, '<code>$1</code>').replace(/\*\*([^*\n]+)\*\*/g, '<b>$1</b>').split(/\n{2,}/).map((x) => `<p>${x.replace(/\n/g, '<br>')}</p>`).join(''))).join('');
}
const QUICK = ['Compile e corrija os erros', 'Adicione pulo e gravidade ao jogador', 'Crie um menu inicial com botão Jogar', 'Adicione inimigos que perseguem o jogador', 'Explique o código do PlayState'];
function renderChatIntro() {
  $('quick').innerHTML = QUICK.map((q) => `<button>${esc(q)}</button>`).join('');
  $('chat').innerHTML = '<div class="msg"><p>Oi! Eu leio e edito os arquivos do seu projeto e posso compilar para testar. O que vamos fazer?</p></div>';
}
$('quick').addEventListener('click', (e) => { const b = e.target.closest('button'); if (b) { $('ai-input').value = b.textContent; $('ai-form').requestSubmit(); } });
const ai = {
  async attach() { // retoma uma sessão que ainda esteja rodando
    const p = await api('ai_poll', { project: S.project, since: 0 });
    if (p.total > 0) { $('chat').innerHTML = ''; this.apply(p.events); S.aiSince = p.total; if (p.busy) this.loop(); }
  },
  add(html, cls = '') { const d = document.createElement('div'); d.className = cls; d.innerHTML = html; $('chat').appendChild(d); $('chat').scrollTop = 1e9; return d; },
  apply(events) {
    document.querySelectorAll('#chat .typing').forEach((x) => x.remove());
    let touched = false;
    for (const ev of events) {
      if (ev.kind === 'user') this.add(`<p>${esc(ev.text).replace(/\n/g, '<br>')}</p>`, 'msg user');
      else if (ev.kind === 'assistant') this.add(mdLite(ev.text), 'msg');
      else if (ev.kind === 'tool') { this.add(esc(ev.text), 'toolchip'); if (/^(write_file|delete_file)/.test(ev.text)) touched = true; }
      else if (ev.kind === 'error') this.add(`<p>${esc(ev.text)}</p>`, 'msg error');
    }
    if (touched) { refreshTree().catch(() => {}); reloadOpenFile(); }
    if (S.aiBusy) this.add('<div class="spinner"></div>IA trabalhando…', 'typing');
  },
  async loop() {
    S.aiBusy = true; $('ai-send').disabled = true; this.apply([]);
    try {
      for (;;) {
        await sleep(700);
        const p = await api('ai_poll', { project: S.project, since: S.aiSince });
        S.aiSince = p.total; S.aiBusy = p.busy; this.apply(p.events);
        if (!p.busy) break;
      }
    } catch (e) { fail(e); }
    S.aiBusy = false; $('ai-send').disabled = false; this.apply([]);
    refreshTree().catch(() => {}); reloadOpenFile(); pollInfo();
  },
  async send(msg) {
    if (!msg.trim() || S.aiBusy) return;
    await flushSave();
    try { await api('ai_send', { project: S.project, message: msg }); } catch (e) { fail(e); if (/chave/i.test(e.message)) openSettings(); return; }
    this.loop();
  },
};
$('ai-form').onsubmit = (e) => { e.preventDefault(); const v = $('ai-input').value; $('ai-input').value = ''; autosize(); ai.send(v); };
$('ai-input').addEventListener('input', autosize);
$('ai-input').addEventListener('keydown', (e) => { if (e.key === 'Enter' && !e.shiftKey && wide()) { e.preventDefault(); $('ai-form').requestSubmit(); } });
function autosize() { const t = $('ai-input'); t.style.height = 'auto'; t.style.height = Math.min(140, t.scrollHeight) + 'px'; }
$('ai-clear').onclick = async () => { await api('ai_clear', { project: S.project }); S.aiSince = 0; renderChatIntro(); };

/* ---------- configurações ---------- */
async function openSettings() {
  const st = await api('settings_get');
  sheet(`<h3>Configurações</h3>
    <p class="muted small">O assistente usa o <b>OpenRouter</b> com a <b>sua</b> chave (openrouter.ai/keys). Ela fica guardada só neste aparelho.</p>
    <label class="field"><span>Chave do OpenRouter ${st.key_set ? '(já salva — deixe em branco para manter)' : ''}</span><input id="s-key" type="password" autocomplete="off" placeholder="${st.key_set ? '••••••••••••' : 'sk-or-v1-…'}"></label>
    <label class="field"><span>Modelo</span><input id="s-model" list="models" value="${esc(st.model)}" autocapitalize="off" autocomplete="off"></label>
    <datalist id="models"><option value="anthropic/claude-sonnet-4.5"><option value="anthropic/claude-opus-4.1"><option value="openai/gpt-5"><option value="google/gemini-2.5-pro"><option value="deepseek/deepseek-chat-v3.1"><option value="qwen/qwen3-coder"></datalist>
    <div class="actions"><button class="btn ghost" id="s-no">Fechar</button><button class="btn primary" id="s-ok">Salvar</button></div>`);
  $('s-no').onclick = closeSheet;
  $('s-ok').onclick = async () => {
    const args = { model: $('s-model').value };
    if ($('s-key').value.trim()) args.openrouter_key = $('s-key').value;
    try { await api('settings_set', args); closeSheet(); toast('Configurações salvas'); await pollInfo(); refreshModelLabel(); } catch (e) { fail(e); }
  };
}
async function refreshModelLabel() { await pollInfo(); $('ai-model').textContent = S.info.key_set ? S.info.model : 'sem chave — abra as configurações'; }
$('ai-model').onclick = openSettings;

/* ---------- boot ---------- */
async function boot() {
  try {
    S.info = await api('info');
    const cmd = await api('agent_install');
    $('agent-cmd').textContent = cmd.command;
    await pollInfo(); refreshModelLabel();
    setInterval(pollInfo, 3000);
    await loadHome();
    showScreen('home');
    const last = S.info.last_project;
    if (last && S.projects.some((p) => p.name === last)) await openProject(last);
  } catch (e) { fail(e); }
}
setView('editor', 'play');
boot();
window.addEventListener('beforeunload', () => { flushSave(); });
document.addEventListener('visibilitychange', () => { if (document.hidden) flushSave(); });
