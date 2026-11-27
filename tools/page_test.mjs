#!/usr/bin/env node
// Browser-level tests for the block view's page (crates/omega-block-view).
//
// Starts the server on a temporary file, drives the page in headless Chrome
// over the DevTools protocol (Node's own WebSocket, no packages), and checks
// the behaviour that lives in the page: undo steps while typing, the caret
// across a redraw, Add paragraph, Escape. Skips (exit 0) when there is no
// Chrome or Node lacks WebSocket, so a machine without them still passes.
//
// usage: node tools/page_test.mjs PATH-TO-omega-block-view
//        CHROME=/path/to/chrome overrides the browser lookup.

import { spawn, spawnSync } from 'node:child_process';
import { appendFileSync, existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import net from 'node:net';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

const DOC = '# Title\n\nFirst paragraph.\n\nSecond paragraph.\n';
const binary = process.argv[2];
if (!binary || !existsSync(binary)) {
  console.error('usage: page_test.mjs PATH-TO-omega-block-view');
  process.exit(2);
}

function findChrome() {
  const candidates = [
    process.env.CHROME,
    '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',
    '/Applications/Chromium.app/Contents/MacOS/Chromium',
  ].filter(Boolean);
  for (const c of candidates) if (existsSync(c)) return c;
  for (const name of ['google-chrome', 'google-chrome-stable', 'chromium', 'chromium-browser']) {
    const r = spawnSync('which', [name], { encoding: 'utf8' });
    if (r.status === 0) return r.stdout.trim();
  }
  return null;
}

const chromePath = findChrome();
if (!chromePath || typeof WebSocket === 'undefined') {
  console.log('page tests skipped: no Chrome (set CHROME) or no WebSocket in this Node');
  process.exit(0);
}

const sleep = ms => new Promise(r => setTimeout(r, ms));

async function freePort() {
  return new Promise(resolve => {
    const s = net.createServer().listen(0, '127.0.0.1', () => {
      const { port } = s.address();
      s.close(() => resolve(port));
    });
  });
}

// ---- the server under test ----

async function startServer(dir, name, text) {
  const file = join(dir, name);
  writeFileSync(file, text);
  for (let attempt = 0; attempt < 5; attempt++) {
    const port = await freePort();
    const child = spawn(binary, [file, '--port', String(port)], { stdio: ['ignore', 'pipe', 'inherit'] });
    const line = await new Promise(resolve => {
      child.stdout.once('data', d => resolve(String(d)));
      child.once('exit', () => resolve(''));
    });
    if (line.startsWith('serving')) return { child, port, file };
  }
  throw new Error('the server did not start');
}

// ---- the browser ----

async function startChrome(dir) {
  const profile = mkdtempSync(join(dir, 'chrome-'));
  const child = spawn(chromePath, [
    '--headless=new', '--remote-debugging-port=0', '--remote-allow-origins=*',
    `--user-data-dir=${profile}`, '--no-first-run', '--no-default-browser-check',
    '--disable-gpu', 'about:blank',
    // Keep an installed Chrome from running its update and sync machinery for
    // a test profile (macOS App Management objected once; see the task).
    '--disable-background-networking', '--disable-component-update', '--disable-sync',
  ], { stdio: 'ignore' });
  const portFile = join(profile, 'DevToolsActivePort');
  for (let i = 0; i < 100 && !existsSync(portFile); i++) await sleep(100);
  if (!existsSync(portFile)) throw new Error('Chrome did not start');
  const port = readFileSync(portFile, 'utf8').split('\n')[0];
  let target;
  for (let i = 0; i < 50 && !target; i++) {
    try {
      const list = await (await fetch(`http://127.0.0.1:${port}/json/list`)).json();
      target = list.find(t => t.type === 'page');
    } catch { /* not up yet */ }
    if (!target) await sleep(100);
  }
  if (!target) throw new Error('no page target');
  const ws = new WebSocket(target.webSocketDebuggerUrl);
  await new Promise((res, rej) => { ws.onopen = res; ws.onerror = rej; });
  let next = 0;
  const pending = new Map();
  ws.onmessage = ev => {
    const m = JSON.parse(ev.data);
    if (m.id && pending.has(m.id)) {
      const { res, rej } = pending.get(m.id);
      pending.delete(m.id);
      m.error ? rej(new Error(m.error.message)) : res(m.result);
    }
  };
  const send = (method, params = {}) => new Promise((res, rej) => {
    const id = ++next;
    pending.set(id, { res, rej });
    ws.send(JSON.stringify({ id, method, params }));
  });
  await send('Page.enable');
  await send('Runtime.enable');
  // Headless pages are not focused by default; focus events need it.
  await send('Emulation.setFocusEmulationEnabled', { enabled: true });
  return { child, send, profile, ws };
}

// ---- helpers over the page ----

let page;
const evaluate = async expression => {
  const r = await page.send('Runtime.evaluate', { expression, awaitPromise: true, returnByValue: true });
  if (r.exceptionDetails) throw new Error(r.exceptionDetails.exception?.description || r.exceptionDetails.text);
  return r.result.value;
};
const waitFor = async (what, fn, timeout = 6000) => {
  const until = Date.now() + timeout;
  for (;;) {
    const v = await fn();
    if (v) return v;
    if (Date.now() > until) throw new Error('timed out waiting for ' + what);
    await sleep(50);
  }
};
const serverState = port => fetch(`http://127.0.0.1:${port}/state`).then(r => r.json());
const type = text => page.send('Input.insertText', { text });
const key = async (k, code) => {
  await page.send('Input.dispatchKeyEvent', { type: 'keyDown', key: k, code: code || k, windowsVirtualKeyCode: k === 'Escape' ? 27 : 0 });
  await page.send('Input.dispatchKeyEvent', { type: 'keyUp', key: k, code: code || k });
};

// The nth paragraph's editable text (headings are editable too, so count by kind).
const leaf = n => `[...document.querySelectorAll('.tree .block')]
  .filter(b => byId.get(b.dataset.id)?.kind === 'paragraph')
  .map(b => b.querySelector('.text.editable'))[${n}]`;
// Focus a leaf and put the caret at an offset.
const focusLeaf = (n, off) => evaluate(`(() => {
  const el = ${leaf(n)}; el.focus();
  const w = document.createTreeWalker(el, NodeFilter.SHOW_TEXT);
  const t = w.nextNode(); const r = document.createRange();
  r.setStart(t, ${off}); r.collapse(true);
  const s = getSelection(); s.removeAllRanges(); s.addRange(r);
  return true; })()`);
const caretInfo = () => evaluate(`(() => {
  const a = document.activeElement, s = getSelection();
  if (!a || !a.classList.contains('editable')) return null;
  const r = document.createRange(); r.selectNodeContents(a); r.setEnd(s.anchorNode, s.anchorOffset);
  return { id: a.closest('.block').dataset.id, text: a.textContent, offset: r.toString().length,
           selected: s.toString() };
})()`);
const loadPage = async port => {
  await page.send('Page.navigate', { url: `http://127.0.0.1:${port}/` });
  await waitFor('the tree', () => evaluate(`document.querySelectorAll('.tree .text.editable').length >= 2`));
};
const clickButton = label => evaluate(`(() => {
  const b = [...document.querySelectorAll('button')].find(b => b.textContent.trim() === ${JSON.stringify(label)});
  if (!b) return false; b.click(); return true; })()`);

// ---- the tests ----

const tests = [];
const test = (name, fn, doc) => tests.push({ name, fn, doc });

test('typing with pauses in one block is one undo step, another block a second', async ({ port }) => {
  await loadPage(port);
  await focusLeaf(0, 'First paragraph.'.length);
  let typed = '';
  for (const ch of ['a', 'b', 'c']) {
    await type(ch);
    typed += ch;
    await sleep(900); // past the 700 ms pause that commits
    await waitFor('the commit', async () => (await serverState(port)).text.includes('paragraph.' + typed));
  }
  let s = await serverState(port);
  assert(s.undo === 1, `three pauses should be one undo step, got ${s.undo}`);
  await focusLeaf(1, 0);
  await type('!');
  await evaluate('document.activeElement.blur()');
  s = await waitFor('the second commit', async () => { const t = await serverState(port); return t.undo === 2 ? t : null; });
  assert(s.text === '# Title\n\nFirst paragraph.abc\n\n!Second paragraph.\n', `unexpected text ${JSON.stringify(s.text)}`);
  assert(await clickButton('Undo'), 'no Undo button');
  await waitFor('first undo', async () => (await serverState(port)).undo === 1);
  assert(await clickButton('Undo'), 'no Undo button the second time');
  s = await waitFor('second undo', async () => { const t = await serverState(port); return t.undo === 0 ? t : null; });
  assert(s.text === DOC, `two undos should restore the file, got ${JSON.stringify(s.text)}`);
});

test('the caret stays where it was after the redraw that follows a commit', async ({ port }) => {
  await loadPage(port);
  await focusLeaf(0, 5);
  await type('X');
  await waitFor('the commit and redraw', async () => (await serverState(port)).text.includes('FirstX'));
  const c = await waitFor('the caret back in the block', async () => {
    const i = await caretInfo();
    return i && i.text.startsWith('FirstX') && i.offset === 6 ? i : null;
  });
  await type('Y');
  assert((await caretInfo()).text.startsWith('FirstXY'), 'typing after the redraw should continue at the caret');
  await waitFor('the second commit', async () => (await serverState(port)).text.includes('FirstXY'));
  assert(c.id !== undefined, 'the block keeps an id');
});

test('Escape drops an uncommitted edit', async ({ port }) => {
  await loadPage(port);
  await focusLeaf(0, 5);
  await type('Z');
  await key('Escape');
  await sleep(2000); // longer than the pause that would have committed it
  const s = await serverState(port);
  assert(s.text === DOC, `Escape should leave the file alone, got ${JSON.stringify(s.text)}`);
  assert(s.undo === 0, 'nothing should be on the undo list');
  assert((await evaluate(`${leaf(0)}.textContent`)) === 'First paragraph.', 'the block shows its old text again');
});

test('Add paragraph inserts a selected placeholder that typing replaces', async ({ port }) => {
  await loadPage(port);
  await evaluate(`(() => { const b = [...document.querySelectorAll('.tree .block')].find(b => b.querySelector('.text')?.textContent === 'First paragraph.'); b.querySelector('.row').click(); })()`);
  await waitFor('the Add paragraph button', () => clickButton('Add below'));
  const c = await waitFor('the placeholder selected', async () => {
    const i = await caretInfo();
    return i && i.text === '¶' && i.selected === '¶' ? i : null;
  });
  assert(c.selected === '¶', 'the placeholder should be selected');
  await type('Hello');
  await waitFor('the typed text to commit', async () => {
    const s = await serverState(port);
    return s.text.includes('Hello') && !s.text.includes('¶') ? s : null;
  });
  let s = await serverState(port);
  assert(s.undo === 2, `the insert and the typing are two steps, got ${s.undo}`);
  assert(s.text === '# Title\n\nFirst paragraph.\n\nHello\n\nSecond paragraph.\n', `unexpected text ${JSON.stringify(s.text)}`);
  await evaluate('document.activeElement.blur()');
  assert(await clickButton('Undo'), 'no Undo button');
  await waitFor('first undo', async () => (await serverState(port)).undo === 1);
  assert(await clickButton('Undo'), 'no Undo button the second time');
  s = await waitFor('second undo', async () => { const t = await serverState(port); return t.undo === 0 ? t : null; });
  assert(s.text === DOC, `undo should remove the paragraph, got ${JSON.stringify(s.text)}`);
});

test('j and k walk the blocks, and o adds a paragraph in place that typing fills', async ({ port }) => {
  await loadPage(port);
  await key('j'); await key('j');
  const picked = await evaluate(`sel.length === 1 && byId.get(sel[0]).text`);
  assert(picked === 'First paragraph.', `j twice should select the first paragraph, got ${JSON.stringify(picked)}`);
  await key('k'); await key('j');
  assert((await evaluate(`byId.get(sel[0]).text`)) === 'First paragraph.', 'k then j comes back');
  await key('o');
  const c = await waitFor('the placeholder selected', async () => {
    const i = await caretInfo();
    return i && i.text === '¶' && i.selected === '¶' ? i : null;
  });
  assert(c, 'o should leave the placeholder selected for typing');
  await type('Mid');
  await waitFor('the typed text to commit', async () => {
    const t = await serverState(port);
    return t.text.includes('Mid') && !t.text.includes('¶') ? t : null;
  });
  const s = await serverState(port);
  assert(s.text === '# Title\n\nFirst paragraph.\n\nMid\n\nSecond paragraph.\n', `unexpected text ${JSON.stringify(s.text)}`);
});

test('plain keys are held back while an action is in flight, not run as commands', async ({ port }) => {
  await loadPage(port);
  await key('j'); await key('j');
  // `o` starts an action; `x` right after must not delete the new block.
  await key('o'); await key('x');
  await waitFor('the placeholder selected', async () => (await caretInfo())?.text === '¶');
  await sleep(300);
  const s = await serverState(port);
  assert(s.text === '# Title\n\nFirst paragraph.\n\n¶\n\nSecond paragraph.\n', `unexpected text ${JSON.stringify(s.text)}`);
});

test('edits made in one focus are one log entry, and the dock and panes toggle', async ({ port }) => {
  await loadPage(port);
  await focusLeaf(0, 5);
  await type('A');
  await waitFor('the first commit', async () => (await serverState(port)).text.includes('FirstA'));
  await type('B');
  await waitFor('the second commit', async () => (await serverState(port)).text.includes('FirstAB'));
  const log = await evaluate(`({ n: runLog.length, count: runLog[0].count, last: document.getElementById('docklast').textContent })`);
  assert(log.n === 1 && log.count === 2, `one entry for two commits, got ${JSON.stringify(log)}`);
  await evaluate('document.activeElement.blur()');
  await evaluate(`document.getElementById('dockbar').click()`);
  assert(await evaluate(`document.getElementById('dock').classList.contains('open')`), 'the dock opens');
  await evaluate(`document.getElementById('v-text').click()`);
  const panes = await evaluate(`({ text: document.getElementById('p-text').hidden, cols: document.getElementById('panes').style.getPropertyValue('--cols') })`);
  assert(panes.text && panes.cols === '1', `hiding Text leaves one pane, got ${JSON.stringify(panes)}`);
  await evaluate(`document.getElementById('v-preview').click()`);
  assert((await evaluate(`document.querySelectorAll('#rendered .pv').length`)) >= 3, 'the preview renders the blocks');
});

test('the text pane takes in a change to the file even while it has the focus', async ({ port, file }) => {
  await loadPage(port);
  // The caret is in the text pane, as after typing there and sending.
  await evaluate(`(() => { const ta = document.getElementById('text'); ta.focus(); ta.setSelectionRange(3, 3); return true; })()`);
  appendFileSync(file, '\nAppended by a run.\n');
  const text = await waitFor('the text pane to show the append', () => evaluate(`(() => {
    const ta = document.getElementById('text');
    return ta.value.includes('Appended by a run.') ? { value: ta.value, at: ta.selectionStart, focused: document.activeElement === ta } : null; })()`), 4000);
  assert(text.focused, 'the pane keeps the focus');
  assert(text.at === 3, `the caret stays where it was, got ${text.at}`);
  assert(text.value === DOC + '\nAppended by a run.\n', `unexpected text ${JSON.stringify(text.value)}`);
});

test('the text pane follows the end of the file when it was scrolled to the end', async ({ port, file }) => {
  await loadPage(port);
  const many = Array.from({ length: 80 }, (_, i) => `Line ${i}`).join('\n\n') + '\n';
  appendFileSync(file, '\n' + many);
  await waitFor('the long text', () => evaluate(`document.getElementById('text').value.includes('Line 79')`), 4000);
  await evaluate(`(() => { const ta = document.getElementById('text'); ta.scrollTop = ta.scrollHeight; return true; })()`);
  appendFileSync(file, '\nThe newest line.\n');
  await waitFor('the newest line', () => evaluate(`document.getElementById('text').value.includes('The newest line.')`), 4000);
  await sleep(100);
  const bottom = await evaluate(`(() => { const ta = document.getElementById('text'); return ta.scrollHeight - ta.scrollTop - ta.clientHeight; })()`);
  assert(bottom <= 4, `the pane should stay at the end, ${bottom}px short`);
});

test('a reply arriving is read-only text after the document; the pane follows it from the end or from a caret on the closing marker, and a chip says what is below', async ({ port, file }) => {
  await loadPage(port);
  appendFileSync(file, '\n' + Array.from({ length: 60 }, (_, i) => `Line ${i}`).join('\n\n') + '\n');
  await waitFor('the long text', () => evaluate(`document.getElementById('text').value.includes('Line 59')`), 4000);
  const grow = n => evaluate(`(() => { setTail(Array.from({ length: ${n} }, (_, i) => 'reply ' + i).join('\\n')); paintSpan(false); return true; })()`);
  const geo = () => evaluate(`(() => { const ta = document.getElementById('text'); return { top: ta.scrollTop, short: ta.scrollHeight - ta.scrollTop - ta.clientHeight, chip: !document.getElementById('chip').hidden && !document.getElementById('chip').classList.contains('on'), chipText: document.getElementById('chip').textContent, doc: doc().length, value: ta.value }; })()`);
  const docLen = (await geo()).doc;
  await evaluate(`(() => { const ta = document.getElementById('text'); ta.scrollTop = ta.scrollHeight; return true; })()`);
  await sleep(100);
  await grow(10); await sleep(100);
  let g = await geo();
  assert(g.short <= 2 && !g.chip, `pinned to the end while the reply grows: ${JSON.stringify({ ...g, value: '' })}`);
  assert(await evaluate(`(() => { const c = document.getElementById('chip'); return !c.hidden && c.disabled && /following/.test(c.textContent); })()`), 'a following pane shows the following pill');
  await grow(30); await sleep(100);
  g = await geo();
  assert(g.short <= 2, `still pinned at 30 lines: ${g.short}`);
  assert(g.doc === docLen && g.value.includes('>>> arriving') && g.value.endsWith('<<<'), 'the reply is after the document, between markers');
  // A wheel-up at the end holds the pane before the scroll has moved far enough to leave it.
  await evaluate(`(() => { const ta = document.getElementById('text'); ta.setSelectionRange(0, 0); ta.dispatchEvent(new WheelEvent('wheel', { deltaY: -100, bubbles: true })); return true; })()`);
  const held = (await geo()).top;
  await grow(40); await sleep(100);
  g = await geo();
  assert(g.top === held && g.short > 2, `a wheel up holds the pane: top ${g.top} (was ${held}), ${g.short}px short`);
  await evaluate(`document.getElementById('chip').click()`);
  // Scrolled up: nothing moves, a chip counts.
  await evaluate(`(() => { const ta = document.getElementById('text'); ta.setSelectionRange(0, 0); ta.scrollTop = 200; return true; })()`);
  await sleep(100);
  await grow(60); await sleep(100);
  g = await geo();
  assert(g.top === 200, `scrolled up stays put, not ${g.top}`);
  assert(g.chip && /20 new lines/.test(g.chipText), `the chip counts what arrived: ${g.chipText}`);
  // It is read only: an edit that reaches into it is refused, a selection and a copy are not.
  const refused = await evaluate(`(() => { const ta = document.getElementById('text'); ta.focus(); const at = doc().length + 5; ta.setSelectionRange(at, at + 4); const e = new InputEvent('beforeinput', { inputType: 'deleteContentBackward', cancelable: true, bubbles: true }); ta.dispatchEvent(e); return e.defaultPrevented; })()`);
  assert(refused, 'a deletion inside the reply is refused');
  const allowed = await evaluate(`(() => { const ta = document.getElementById('text'); const at = doc().length; ta.setSelectionRange(at - 3, at - 1); const e = new InputEvent('beforeinput', { inputType: 'deleteContentBackward', cancelable: true, bubbles: true }); ta.dispatchEvent(e); return !e.defaultPrevented; })()`);
  assert(allowed, 'an edit in the document, just before the reply, is allowed');
  // A caret on the closing marker resumes following.
  await evaluate(`(() => { const ta = document.getElementById('text'); ta.setSelectionRange(ta.value.length, ta.value.length); ta.scrollTop = 200; return true; })()`);
  await sleep(100);
  await grow(90); await sleep(100);
  g = await geo();
  assert(g.short <= 2, `a caret on the closing marker follows: ${g.short}`);
  await evaluate(`(() => { const ta = document.getElementById('text'); ta.setSelectionRange(0, 0); ta.scrollTop = 200; return true; })()`);
  await sleep(100);
  await evaluate(`document.getElementById('chip').click()`);
  await sleep(100);
  g = await geo();
  assert(g.short <= 2 && !g.chip, `the chip jumps to the end and follows: ${g.short}`);
  await evaluate(`(() => { setTail(null); paintSpan(false); return true; })()`);
  g = await geo();
  assert(g.value.length === docLen && !g.value.includes('arriving'), 'the reply goes when the run ends');
});

test('a reply sent through a block streams in after it, and the document around it is untouched', async ({ port, file }) => {
  await loadPage(port);
  const before = await evaluate(`document.getElementById('text').value`);
  const at = await evaluate(`byId.get(state.tree.children[0].id).to`);
  await evaluate(`(() => { setTail('streamed one\\nstreamed two', ${at}); paintSpan(false); return true; })()`);
  const g = await evaluate(`(() => { const ta = document.getElementById('text'), back = document.getElementById('back'); return { value: ta.value, doc: doc(), tailAt, taH: ta.scrollHeight, backH: back.scrollHeight }; })()`);
  assert(g.doc === before, 'the document text is what it was');
  assert(g.tailAt === at && g.value.slice(at).startsWith('\n>>> arriving') || g.value.slice(at).startsWith('>>> arriving'), `the reply sits right after the first block: ${JSON.stringify(g.value.slice(at - 3, at + 40))}`);
  assert(/<<<\n/.test(g.value) || g.value.slice(at).includes('<<<'), 'a closing marker');
  assert(Math.abs(g.taH - g.backH) <= 2, `the mirror lays out like the textarea: ${g.taH} against ${g.backH}`);
  // The page's own follow would see no run and take the reply away: have the server say there is one.
  await evaluate(`(() => { const orig = post; post = async (u, b) => { const j = await orig(u, b); if (u === '/follow') { j.running = true; j.preview = 'streamed one\\nstreamed two'; } return j; }; return true; })()`);
  // A change to the file elsewhere keeps the reply where it is, relative to its block.
  appendFileSync(file, '\nAppended while it streams.\n');
  await waitFor('the appended text', () => evaluate(`document.getElementById('text').value.includes('Appended while it streams.')`), 4000);
  const h = await evaluate(`({ tailAt, ok: doc() === state.text })`);
  assert(h.ok && h.tailAt === at, `the reply stays where it was: ${h.tailAt} against ${at}`);
  // An edit before it moves it; an edit that reaches into it is refused.
  const moved = await evaluate(`(() => { const ta = document.getElementById('text'); ta.focus(); ta.setSelectionRange(1, 1); const was = tailAt, len = ta.value.length; const ok = document.execCommand('insertText', false, 'XY'); return { moved: tailAt - was, grew: ta.value.length - len, ok, focused: document.activeElement === ta }; })()`);
  assert(moved.moved === 2, `typing before the reply moves it by 2, got ${JSON.stringify(moved)}`);
  const refused = await evaluate(`(() => { const ta = document.getElementById('text'); const a = tailAt + 5; ta.setSelectionRange(a, a + 3); const e = new InputEvent('beforeinput', { inputType: 'deleteContentBackward', cancelable: true, bubbles: true }); ta.dispatchEvent(e); return e.defaultPrevented; })()`);
  assert(refused, 'a deletion inside the reply is refused');
  await evaluate(`(() => { setTail(null); paintSpan(false); return true; })()`);
  assert(await evaluate(`!document.getElementById('text').value.includes('arriving') && document.getElementById('text').value.length === doc().length`), 'the reply goes when the run ends');
});

test('a conflict shows a button that takes the file\'s version, and Undo brings the page\'s back', async ({ port, file }) => {
  await loadPage(port);
  assert(await evaluate(`document.getElementById('take').hidden`), 'no button without a conflict');
  await focusLeaf(0, 'First paragraph.'.length);
  await type(' Mine.');
  await evaluate('document.activeElement.blur()');
  await waitFor('the commit', async () => (await serverState(port)).text.includes('Mine.'));
  const theirs = '# Title\n\nTheirs.\n';
  writeFileSync(file, theirs);
  await waitFor('the button', () => evaluate(`!document.getElementById('take').hidden`), 4000);
  await evaluate(`document.getElementById('take').click()`);
  await waitFor('the file\'s text in the page', () => evaluate(`state.text === ${JSON.stringify(theirs)} && doc() === state.text`), 4000);
  await waitFor('the button to go', () => evaluate(`document.getElementById('take').hidden`), 4000);
  assert(readFileSync(file, 'utf8') === theirs, 'taking changes no file');
  assert(await clickButton('Undo'), 'no Undo button');
  await waitFor('the page\'s text back', async () => (await serverState(port)).text.includes('First paragraph. Mine.'));
});

test('a change to the file keeps the caret in the block being edited', async ({ port, file }) => {
  await loadPage(port);
  await focusLeaf(0, 5);
  appendFileSync(file, '\nAppended by a run.\n');
  await waitFor('the appended block', () => evaluate(`document.querySelectorAll('.tree .block').length >= 4`), 4000);
  await sleep(100);
  const c = await caretInfo();
  assert(c && c.text === 'First paragraph.' && c.offset === 5, `the caret stays in its block at 5, got ${JSON.stringify(c)}`);
});

const mouse = (x, y) => page.send('Input.dispatchMouseEvent', { type: 'mouseMoved', x, y });
const shown = () => evaluate(`[...document.querySelectorAll('.zone.showbar')].map(z => z.dataset.parent + ':' + z.dataset.index)`);

test('one bar shows at a time, nearest the pointer, and it stays on the way to it', async ({ port }) => {
  await loadPage(port);
  // The gap after the first paragraph, and the first paragraph's own box.
  const g = await evaluate(`(() => {
    const block = [...document.querySelectorAll('.tree .block')].find(b => b.querySelector('.text')?.textContent === 'First paragraph.');
    const zone = block.nextElementSibling, bar = zone.firstElementChild;
    const r = bar.getBoundingClientRect(), b = block.getBoundingClientRect();
    const next = [...document.querySelectorAll('.tree .block')].find(b => b.querySelector('.text')?.textContent === 'Second paragraph.').getBoundingClientRect();
    return { x: r.left + 40, line: r.top + r.height / 2, inside: b.top + b.height / 2, away: next.top + next.height / 2, id: zone.dataset.parent + ':' + zone.dataset.index };
  })()`);
  await mouse(g.x, g.inside);
  await sleep(120);
  assert((await shown()).length === 0, `no bar shows with the pointer inside a block, got ${JSON.stringify(await shown())}`);
  await mouse(g.x, g.line - 6);
  await sleep(120);
  let on = await shown();
  assert(on.length === 1 && on[0] === g.id, `the nearest gap shows alone, got ${JSON.stringify(on)}`);
  // A little further away than it took to show it: still there.
  await mouse(g.x, g.line + 11);
  await sleep(120);
  on = await shown();
  assert(on.length === 1 && on[0] === g.id, `the bar stays on the way, got ${JSON.stringify(on)}`);
  await mouse(g.x, g.away);
  await sleep(120);
  assert((await shown()).length === 0, `the bar goes when the pointer is well away, got ${JSON.stringify(await shown())}`);
  // Selecting draws no bar.
  await key('j'); await key('j');
  await sleep(120);
  assert((await shown()).length === 0, 'the selection shows no bar');
});

const SECDOC = '# A\n\n## B\n\nb text\n\n## C\n\nc text\n';

test('the + below a section adds a sibling section, and the kind label lists kinds', async ({ port }) => {
  await loadPage(port);
  await evaluate(`[...document.querySelectorAll('.tree .row')].find(r => r.querySelector('.text').textContent === 'B').click()`);
  await evaluate(`document.querySelector('.tree .block.sel').nextElementSibling.querySelector('.addbar').click()`);
  const s = await waitFor('the new section', async () => {
    const t = await serverState(port);
    return t.text.includes('## ¶') ? t : null;
  });
  assert(s.text === '# A\n\n## B\n\nb text\n\n## ¶\n\n## C\n\nc text\n', `unexpected text ${JSON.stringify(s.text)}`);
  const c = await waitFor('the placeholder selected', async () => (await caretInfo())?.selected === '¶');
  assert(c, 'the new section title should be selected for typing');
  await key('Escape');
  await evaluate(`document.querySelector('.tree .block.sel .kind').click()`);
  const items = await waitFor('the kind menu', () => evaluate(`(() => {
    const m = document.getElementById('kindmenu');
    const b = [...m.querySelectorAll('button')];
    return !m.hidden && b.length === 3 ? b.map(x => x.textContent + (x.disabled ? ' off' : '')) : null; })()`));
  assert(items[0] === 'Paragraph' && /out/.test(items[1]) && /in/.test(items[2]), `a section's kinds are Paragraph, out and in, got ${JSON.stringify(items)}`);
}, SECDOC);

test('O adds the most likely block above the selection', async ({ port }) => {
  await loadPage(port);
  await key('j'); await key('j');
  await key('O');
  const s = await waitFor('the block above', async () => {
    const t = await serverState(port);
    return t.text.includes('¶') ? t : null;
  });
  assert(s.text === '# Title\n\n¶\n\nFirst paragraph.\n\nSecond paragraph.\n', `unexpected text ${JSON.stringify(s.text)}`);
});

// Text that tries to run script from the preview: each payload would set
// `window.ran` if the page read it as markup or followed it as a link.
const HOSTILE = [
  '# Hostile [h](javascript:window.ran=1)',
  '[hover](http://a.invalid/"onmouseover="window.ran=2)',
  '[run](javascript:window.ran=3) [caps](JavaScript:window.ran=4) [data](data:text/html,x) [file](file:///etc/hosts)',
  '<img src=x onerror="window.ran=5"> **<b onclick=x>**',
  '[web](http://a.invalid/p) [tls](https://a.invalid/) [mail](mailto:a@a.invalid) [rel](other.md#part)',
  '**bold [in](x.md)** and *slanted* and `**literal** [no](y.md)` [`code`](z.md)',
].join('\n\n') + '\n';

test('the preview shows hostile text as text: no handlers, no script links, no elements from the document', async ({ port }) => {
  await loadPage(port);
  await evaluate(`document.getElementById('v-preview').click()`);
  await waitFor('the preview', () => evaluate(`document.querySelectorAll('#rendered .pv').length >= 6`));
  const r = await evaluate(`(() => {
    const root = document.getElementById('rendered');
    const els = [...root.querySelectorAll('*')];
    for (const a of root.querySelectorAll('a')) {
      a.dispatchEvent(new MouseEvent('mouseover', { bubbles: true }));
      if (/^\s*(javascript|data|file):/i.test(a.getAttribute('href'))) a.click();
    }
    return {
      handlers: els.flatMap(e => e.getAttributeNames().filter(n => n.startsWith('on'))),
      links: [...root.querySelectorAll('a')].map(a => a.textContent + ' ' + a.getAttribute('href')),
      tags: [...new Set(els.map(e => e.tagName))].sort(),
      strong: [...root.querySelectorAll('strong')].map(e => e.textContent),
      em: [...root.querySelectorAll('em')].map(e => e.textContent),
      code: [...root.querySelectorAll('code')].map(e => e.textContent),
      text: root.textContent,
    };
  })()`);
  await sleep(300); // a javascript: link runs in a later task
  assert((await evaluate('window.ran')) === undefined, `script from the document ran: ${await evaluate('window.ran')}`);
  assert(r.handlers.length === 0, `handler attributes in the preview: ${r.handlers}`);
  const allowed = ['A', 'CODE', 'EM', 'H1', 'P', 'STRONG'];
  assert(r.tags.every(t => allowed.includes(t)), `unexpected elements: ${r.tags}`);
  const want = [
    'hover http://a.invalid/"onmouseover="window.ran=2',
    'web http://a.invalid/p', 'tls https://a.invalid/', 'mail mailto:a@a.invalid', 'rel other.md#part',
    'in x.md', 'code z.md',
  ];
  assert(JSON.stringify(r.links) === JSON.stringify(want), `unexpected links ${JSON.stringify(r.links)}`);
  assert(r.text.includes('[run](javascript:window.ran=3)') && r.text.includes('<img src=x'), `refused links and tags stay as text: ${r.text}`);
  assert(r.strong.includes('bold in') && r.em.includes('slanted'), `marks still render: ${r.strong} / ${r.em}`);
  assert(r.code.includes('**literal** [no](y.md)') && r.code.includes('code'), `code spans keep their text: ${r.code}`);
}, HOSTILE);

// ---- locked blocks (README, "Locked blocks in the page") ----

// The list item above the failing shape is pulled into its lock (a lock can't
// begin between two list items), so the lock is longer than what failed. Both
// lines try to run script if they are read as markup. Beside it, an ordinary
// opaque block.
const LOCK_TEXT = '- item <img src=x onerror="window.ran=1">\n\n- - > quoted <b onclick="window.ran=2">text\n';
const LOCKDOC = '# Title\n\nFirst paragraph.\n\n' + LOCK_TEXT + '\nAfter paragraph.\n\n<div>\nopaque\n</div>\n';

const lockInfo = () => evaluate(`(() => {
  const all = [...document.querySelectorAll('.tree .block.locked')];
  const b = all[0];
  if (!b) return null;
  const text = s => b.querySelector(s)?.textContent ?? null;
  return { n: all.length, kind: text('.kind'), label: text('.locklabel'), why: text('.lockwhy'),
    start: text('.lockstart'), body: text('.locktext'), end: text('.lockend'), note: text('.locknote'),
    open: b.querySelector('details')?.open ?? null, selected: b.classList.contains('sel'),
    tags: [...new Set([...b.querySelectorAll('*')].map(e => e.tagName))].sort(),
    handlers: [...b.querySelectorAll('*')].flatMap(e => e.getAttributeNames().filter(n => n.startsWith('on'))) };
})()`);
const selectLock = () => evaluate(`document.querySelector('.tree .block.locked > .row').click()`);
const toolbarNotice = () => evaluate(`document.querySelector('#toolbar .locknotice')?.textContent ?? null`);

test('a locked block is marked, labelled and explained, shows its whole extent, and reads as text', async ({ port }) => {
  await loadPage(port);
  const l = await lockInfo();
  assert(l && l.n === 1, `one locked block, got ${JSON.stringify(l)}`);
  assert(l.kind === 'locked', `the kind label, got ${l.kind}`);
  assert(/^Locked: /.test(l.label), `a short label, got ${l.label}`);
  assert(/Markdown/.test(l.why) && /may well be valid/.test(l.why), `a plain explanation, got ${l.why}`);
  assert(/line 5\b/.test(l.start), `where it starts, got ${l.start}`);
  assert(/line 7\b/.test(l.end) && /3 lines/.test(l.end) && /bytes/.test(l.end), `where it ends, got ${l.end}`);
  assert(/begin and end at a safe place/.test(l.note), `why it can reach past the failure: ${l.note}`);
  assert(l.body === LOCK_TEXT.replace(/\n$/, ''), `all of the locked text, got ${JSON.stringify(l.body)}`);
  assert(l.open === false, 'details are closed until asked for');
  assert(l.handlers.length === 0 && !l.tags.includes('IMG') && !l.tags.includes('B'), `the text is not read as HTML: ${l.tags} ${l.handlers}`);
  assert((await evaluate('window.ran')) === undefined, 'script from the document ran');
  // The ordinary opaque block is not called locked.
  const other = await evaluate(`(() => { const b = [...document.querySelectorAll('.tree .block.opaque')];
    return { n: b.length, locked: b.some(x => x.classList.contains('locked') || /locked/i.test(x.textContent)) }; })()`);
  assert(other.n === 1 && !other.locked, `one plain opaque block, got ${JSON.stringify(other)}`);
  await evaluate(`document.querySelector('.tree .block.locked .kind').click()`);
  await sleep(200);
  assert(await evaluate(`document.getElementById('kindmenu').hidden`), 'a locked block has no kind menu');
}, LOCKDOC);

test('details give the code, what was found, where the mismatch first appears and the original text', async ({ port }) => {
  await loadPage(port);
  await evaluate(`document.querySelector('.tree .block.locked details summary').click()`);
  const d = await evaluate(`(() => { const d = document.querySelector('.tree .block.locked details');
    return { open: d.open, text: d.textContent, original: d.querySelector('pre.lockoriginal').textContent,
      handlers: [...d.querySelectorAll('*')].some(e => e.getAttributeNames().some(n => n.startsWith('on'))) }; })()`);
  assert(d.open && !d.handlers, 'the details open');
  assert(d.text.includes('lock-print-back') && d.text.includes('Markdown'), `code and reader: ${d.text}`);
  assert(/first appears[^]*line 7, column \d+/.test(d.text), `the position: ${d.text}`);
  assert(/cause may be elsewhere/.test(d.text), 'a position is not presented as the cause');
  assert(d.original === LOCK_TEXT, `the original text, got ${JSON.stringify(d.original)}`);
  // They stay open when the tree is drawn again.
  await evaluate('render()');
  assert(await evaluate(`document.querySelector('.tree .block.locked details').open`), 'the details stay open');
}, LOCKDOC);

test('a report is copied when the user asks, and the page sends it nowhere', async ({ port }) => {
  await loadPage(port);
  await evaluate(`(() => {
    window.copied = []; window.requests = [];
    navigator.clipboard.writeText = async t => { window.copied.push(t); };
    const f = window.fetch;
    window.fetch = (u, o) => { window.requests.push(String(u) + ' ' + String(o?.body ?? '')); return f(u, o); };
    navigator.sendBeacon = (u) => { window.requests.push('beacon ' + u); return true; };
    document.querySelector('.tree .block.locked details summary').click(); return true; })()`);
  assert((await evaluate('window.copied.length')) === 0, 'opening the details copies nothing');
  assert(await clickButton('Copy report (includes the locked text)'), 'no copy button');
  await waitFor('the copy', () => evaluate('window.copied.length === 1'));
  const report = await evaluate('window.copied[0]');
  assert(report.includes('lock-print-back') && report.includes(LOCK_TEXT) && /line 7, column \d+/.test(report), `the report: ${report}`);
  assert(!report.includes('doc.md'), `the report names no file: ${report}`);
  await sleep(1300); // past a follow poll
  const requests = await evaluate('window.requests');
  assert(requests.every(r => r === '/follow '), `only the page's own poll was requested: ${JSON.stringify(requests)}`);
  // Without a clipboard, the report is there to copy by hand.
  await evaluate(`navigator.clipboard.writeText = async () => { throw new Error('denied'); }`);
  await clickButton('Copy report (includes the locked text)');
  const shown = await waitFor('the report shown', () => evaluate(`(() => { const t = document.querySelector('.tree .block.locked textarea.lockreport');
    return t && !t.hidden ? { value: t.value, selected: t.selectionEnd - t.selectionStart, readOnly: t.readOnly } : null; })()`));
  assert(shown.value === report && shown.selected === report.length && shown.readOnly, `selected and read-only: ${JSON.stringify(shown)}`);
}, LOCKDOC);

test('before a delete the page says how much locked text goes, and Undo brings it back', async ({ port }) => {
  await loadPage(port);
  assert((await toolbarNotice()) === null, 'no notice with nothing selected');
  await selectLock();
  let notice = await waitFor('the notice', toolbarNotice);
  assert(/Delete removes/.test(notice) && /3 lines/.test(notice) && /lines 5–7/.test(notice) && /Undo/.test(notice), `the notice: ${notice}`);
  await evaluate('document.activeElement && document.activeElement.blur()');
  await key('x');
  await waitFor('the delete', async () => !(await serverState(port)).text.includes('quoted'));
  let s = await serverState(port);
  assert(s.text === LOCKDOC.replace(LOCK_TEXT + '\n', ''), `the whole lock went, got ${JSON.stringify(s.text)}`);
  const said = await waitFor('what was said', async () => { const t = await evaluate(`document.getElementById('status').textContent`); return /lines 5–7/.test(t) ? t : null; });
  assert(/Undo brings it back/.test(said), `the report of the delete: ${said}`);
  // Headless Chrome's default window is 800px wide.
  const clipped = await evaluate(`(() => { const e = document.getElementById('status'); return e.scrollWidth - e.clientWidth; })()`);
  assert(clipped <= 0, `the whole message shows, ${clipped}px are cut off`);
  assert(await clickButton('Undo'), 'no Undo button');
  s = await waitFor('the undo', async () => { const t = await serverState(port); return t.text === LOCKDOC ? t : null; });
  assert(await waitFor('the lock back', lockInfo), 'the lock is back');
  // A section that holds the lock says so too.
  await evaluate(`document.querySelector('.tree .block > .row').click()`);
  notice = await waitFor('the section notice', toolbarNotice);
  assert(/holds/.test(notice) && /lines 5–7/.test(notice) && /Delete/.test(notice), `the section's notice: ${notice}`);
  // An ordinary block gets none.
  await evaluate(`[...document.querySelectorAll('.tree .row')].find(r => r.querySelector('.text').textContent === 'First paragraph.').click()`);
  assert((await toolbarNotice()) === null, 'no notice for a paragraph');
}, LOCKDOC);

const REPORTED = '- - > quoted text\n\nafter\n' + '\n'.repeat(12);

test('on the reported file, editing the paragraph the page shows leaves line 1 alone', async ({ port }) => {
  await page.send('Page.navigate', { url: `http://127.0.0.1:${port}/` });
  await waitFor('the lock', lockInfo);
  assert((await evaluate(`${leaf(0)}.textContent`)) === 'after', 'the paragraph shows its own text');
  await evaluate(`(() => { const el = ${leaf(0)}; el.focus(); const r = document.createRange(); r.selectNodeContents(el); const s = getSelection(); s.removeAllRanges(); s.addRange(r); return true; })()`);
  await type('uotedZ');
  await evaluate('document.activeElement.blur()');
  const s = await waitFor('the commit', async () => { const t = await serverState(port); return t.text.includes('uotedZ') ? t : null; });
  assert(s.text === REPORTED.replace('after', 'uotedZ'), `only the paragraph changed, got ${JSON.stringify(s.text)}`);
}, REPORTED);

function assert(ok, message) { if (!ok) throw new Error(message); }

// ---- run ----

const dir = mkdtempSync(join(tmpdir(), 'omega-page-'));
let failed = 0;
let chrome;
const servers = [];
try {
  chrome = await startChrome(dir);
  page = chrome;
  for (const t of tests) {
    const { name, fn } = t;
    const server = await startServer(dir, 'doc.md', t.doc ?? DOC);
    servers.push(server);
    try {
      await fn(server);
      console.log('ok   - ' + name);
    } catch (e) {
      failed++;
      console.log('FAIL - ' + name + ': ' + e.message);
    } finally {
      server.child.kill();
    }
  }
} finally {
  for (const s of servers) s.child.kill();
  if (chrome) {
    try { chrome.ws.close(); } catch { /* closed */ }
    const gone = new Promise(r => chrome.child.once('exit', r));
    chrome.child.kill();
    await Promise.race([gone, sleep(3000)]);
  }
  try { rmSync(dir, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 }); } catch { /* temp files */ }
}
console.log(failed ? `${failed} page test(s) failed` : `${tests.length} page tests passed`);
process.exit(failed ? 1 : 0);
