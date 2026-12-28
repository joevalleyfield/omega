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
    // The binary is built with omega-md's `test-failures` feature (scripts/check.sh),
    // and reads which Markdown to fail on: a nest of lists whose first item is
    // empty (`- - `) and indented code in a quote on a list marker's line, so the locked-block tests rest on a mark, not a parser bug.
    const env = { ...process.env, OMEGA_TEST_FAILURES: 'swap:- - \n\u001fswap:- - \r\n\u001fswap:- >       ' };
    const child = spawn(binary, [file, '--port', String(port)], { stdio: ['ignore', 'pipe', 'inherit'], env });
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
const test = (name, fn, doc, file) => tests.push({ name, fn, doc, file });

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

// Make the page's text `mine`, let another writer make the file `theirs`, and
// wait for the panel.
const SIDES = `[...document.querySelectorAll('#conflict .place')].map(p => ({
  what: p.querySelector('p b').textContent,
  sides: [...p.querySelectorAll('.side')].map(s => s.querySelector('.pick').textContent.trim() + ': ' + (s.querySelector('pre, .none').textContent)),
  chosen: p.querySelector('input:checked')?.value ?? null }))`;
async function makeConflict(port, file, mine, theirs) {
  await loadPage(port);
  await evaluate(`(async () => { await post('/op', { ids: state.tree.id, op: 'text', text: ${JSON.stringify(mine)} }); state = inPage(await (await fetch('/state')).json()); render(); })()`);
  writeFileSync(file, theirs);
  return conflictShown();
}
const conflictShown = () => waitFor('the conflict panel', () => evaluate(`!document.getElementById('conflict').hidden && ${SIDES}`), 4000);
const choose = (n, pick) => evaluate(`document.querySelectorAll('#conflict .place')[${n}].querySelector('input[value=${pick}]').click()`);
const canSettle = () => evaluate(`!document.getElementById('settle').disabled`);
const settleNow = () => evaluate(`document.getElementById('settle').click()`);
const panelGone = () => waitFor('the panel to go', () => evaluate(`document.getElementById('conflict').hidden && document.getElementById('take').hidden`), 4000);

test('a conflict is settled place by place, Undo brings it back, and saving keeps the file\'s other changes', async ({ port, file }) => {
  const mine = '# Title\n\nFirst paragraph, mine.\n\nAlso mine.\n';
  const theirs = '# Title, theirs\n\nFirst paragraph, theirs.\n\nSecond paragraph, theirs.\n';
  const places = await makeConflict(port, file, mine, theirs);
  assert(places.length === 2 && places.every(p => p.chosen === null), `two places, none chosen: ${JSON.stringify(places)}`);
  assert(places[0].what === '1. You and the file both changed this.', places[0].what);
  assert(places[0].sides[0] === 'Mine: First paragraph, mine.' && places[0].sides[1] === 'The file’s: First paragraph, theirs.', JSON.stringify(places[0]));
  assert(await evaluate(`document.querySelector('#conflict mark').textContent`) === ', mine', 'the words that differ are marked');
  assert(!await canSettle(), 'nothing to settle with before each place has a choice');
  await choose(0, 'mine');
  assert(!await canSettle(), 'one choice is still missing');
  await choose(1, 'file');
  assert(await canSettle(), 'both are chosen');
  // The panel is left alone while nothing changes.
  await sleep(1500);
  assert((await evaluate(SIDES)).map(p => p.chosen).join() === 'mine,file', 'the choices stay');
  await settleNow();
  await panelGone();
  const settled = '# Title, theirs\n\nFirst paragraph, mine.\n\nSecond paragraph, theirs.\n';
  assert(await evaluate(`state.text`) === settled && (await serverState(port)).text === settled, 'the choices and the rest are merged');
  assert(readFileSync(file, 'utf8') === theirs, 'settling writes no file');
  await sleep(1300);
  assert(await evaluate(`document.getElementById('conflict').hidden`), 'it stays settled');
  await clickButton('Undo');
  await waitFor('the page\'s text back', async () => (await serverState(port)).text === mine);
  await conflictShown();
  await choose(0, 'mine'); await choose(1, 'file');
  await settleNow();
  await panelGone();
  await clickButton('Save');
  await waitFor('the save', async () => readFileSync(file, 'utf8') === settled);
});

test('a conflict with a deletion, two additions and hostile text shows them as text', async ({ port, file }) => {
  const evil = '<img src=x onerror="window.ran=1"> <b>mine</b>';
  const places = await makeConflict(port, file,
    `# Title\n\n${evil}\n\nSecond paragraph.\n\nAdded by me.\n`, '# Title\n\nSecond paragraph.\n\nAdded <script>window.ran=2</script> by them.\n\nMore.\n');
  assert(places.length === 2, JSON.stringify(places));
  assert(/You changed this; the file deleted it\./.test(places[0].what) && places[0].sides.length === 2, JSON.stringify(places[0]));
  assert(places[0].sides[0] === 'Mine: ' + evil && places[0].sides[1] === 'The file’s: Delete it.', JSON.stringify(places[0]));
  assert(/each added something here/.test(places[1].what) && places[1].sides[2].startsWith('Both:'), JSON.stringify(places[1]));
  assert(await evaluate(`!document.querySelector('#conflict img, #conflict b b, #conflict script') && window.ran === undefined`), 'nothing in it is markup');
  await choose(0, 'file'); await choose(1, 'both');
  await settleNow();
  await panelGone();
  const text = await evaluate(`state.text`);
  assert(text === '# Title\n\nSecond paragraph.\n\nAdded by me.\n\nAdded <script>window.ran=2</script> by them.\n\nMore.\n', JSON.stringify(text));
});

test('a block with changes of both is shown put together, and accepting it is one click', async ({ port, file }) => {
  const places = await makeConflict(port, file, '# T\r\n\r\nA\r\nb\r\nc\r\nd\r\n\r\nEnd.\r\n', '# T\r\n\r\na\r\nb\r\nc\r\nD\r\n\r\nEnd.\r\n');
  assert(places.length === 1 && places[0].chosen === 'both', JSON.stringify(places));
  assert(places[0].sides[2] === 'Both changes together: A\nb\nc\nD', JSON.stringify(places[0]));
  const marks = await evaluate(`[...document.querySelectorAll('#conflict .side')].map(s => [...s.querySelectorAll('mark')].map(m => m.textContent).join())`);
  assert(JSON.stringify(marks) === '["A","D","A,D"]', `each line's change is marked on its own: ${JSON.stringify(marks)}`);
  await settleNow();
  await panelGone();
  await clickButton('Save');
  await waitFor('the save, in CRLF', async () => readFileSync(file, 'utf8') === '# T\r\n\r\nA\r\nb\r\nc\r\nD\r\n\r\nEnd.\r\n');
}, '# T\r\n\r\na\r\nb\r\nc\r\nd\r\n\r\nEnd.\r\n');

test('a change to the file while choosing clears the choices it touches and shows the new places', async ({ port, file }) => {
  const mine = '# Title\n\nFirst paragraph, mine.\n\nSecond paragraph, mine.\n';
  await makeConflict(port, file, mine, '# Title\n\nFirst paragraph, theirs.\n\nSecond paragraph, theirs.\n');
  await choose(0, 'mine'); await choose(1, 'file');
  const later = '# Title\n\nFirst paragraph, theirs.\n\nSecond paragraph, theirs again.\n';
  // Pressed before the page has seen the change: the server refuses it.
  await evaluate(`(() => { const orig = post; window.held = true; post = async (u, b) => { while (u === '/follow' && window.held) await new Promise(r => setTimeout(r, 20)); return orig(u, b); }; return true; })()`);
  await sleep(1200);
  writeFileSync(file, later);
  await settleNow();
  await waitFor('the refusal', () => evaluate(`/changed after these choices/.test(document.getElementById('conflict').textContent)`), 3000);
  assert((await serverState(port)).text === mine, 'nothing is applied');
  await evaluate(`window.held = false`);
  const places = await waitFor('the new places', async () => { const p = await evaluate(SIDES); return p[1]?.sides[1].includes('theirs again') && p; }, 4000);
  assert(places[0].chosen === 'mine' && places[1].chosen === null, `the choice at the changed place is gone: ${JSON.stringify(places)}`);
  assert(await evaluate(`/changed again/.test(document.querySelector('#conflict .why').textContent)`), 'the panel says it changed');
  await choose(1, 'file');
  await settleNow();
  await panelGone();
  assert(await evaluate(`state.text`) === '# Title\n\nFirst paragraph, mine.\n\nSecond paragraph, theirs again.\n', 'settled with the new text');
});

test('a conflict with no place says why, and still offers the file\'s version', async ({ port, file }) => {
  await loadPage(port);
  await evaluate(`post('/op', { ids: state.tree.id, op: 'text', text: '* one\\n* two\\n' })`);
  const theirs = '- zero\n- one\n- two\n';
  writeFileSync(file, theirs);
  await waitFor('the panel', () => evaluate(`/no place to choose at/.test(document.getElementById('conflict').textContent) && !document.getElementById('settle')`), 4000);
  await evaluate(`document.getElementById('take').click()`);
  await panelGone();
  assert(await evaluate(`state.text`) === theirs, 'the file\'s text');
}, '- one\n- two\n');

test('an append that would split a changed list says why, and arrives once the edit is undone', async ({ port, file }) => {
  await loadPage(port);
  await evaluate(`(async () => { await post('/op', { ids: state.tree.id, op: 'text', text: 'Intro.\\n\\n* one\\n* two\\n' }); state = inPage(await (await fetch('/state')).json()); render(); })()`);
  appendFileSync(file, '- three\n');
  await waitFor('the panel', () => evaluate(`/near “- three”.*Go on editing/.test(document.getElementById('conflict').textContent)`), 4000);
  assert(await evaluate(`state.text`) === 'Intro.\n\n* one\n* two\n', 'the page is as it was');
  await evaluate(`document.getElementById('undo').click()`);
  await panelGone();
  await waitFor('the appended item', () => evaluate(`state.text === 'Intro.\\n\\n- one\\n- two\\n- three\\n'`), 4000);
}, 'Intro.\n\n- one\n- two\n');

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
const LOCK_TEXT = '- item <img src=x onerror="window.ran=1">\n\n- >       quoted <b onclick="window.ran=2">text\n';
const LOCKDOC = '# Title\n\nFirst paragraph.\n\n' + LOCK_TEXT + '\nAfter paragraph.\n\n<div>\nopaque\n</div>\n';

const lockInfo = () => evaluate(`(() => {
  const all = [...document.querySelectorAll('.tree .block.locked')];
  const b = all[0];
  if (!b) return null;
  const text = s => b.querySelector(s)?.textContent ?? null;
  return { n: all.length, kind: text('.kind'), label: text('.locklabel'), why: text('.lockwhy'),
    start: text('.lockstart'), body: b.querySelector('textarea.locktext')?.value ?? null, end: text('.lockend'), note: text('.locknote'),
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

const REPORTED = '- >       quoted text\n\nafter\n' + '\n'.repeat(12);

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

// The lock's text box, and where the caret is in it.
const BOX = `document.querySelector('.tree .block.locked textarea.locktext, .tree .block.released textarea.locktext')`;
const boxInfo = () => evaluate(`(() => { const b = ${BOX}; return b ? { value: b.value, at: b.selectionStart,
  focused: document.activeElement === b, same: b.marked === true } : null; })()`);
const focusBox = (from, to) => evaluate(`(() => { const b = ${BOX}; b.focus(); b.setSelectionRange(${from}, ${to ?? from}); b.marked = true; return true; })()`);
// The screen position of the line a lock box's caret or a paragraph's caret is on.
const caretTop = () => evaluate(`(() => { const a = document.activeElement; return a && a.classList.contains('editable') ? caretY(a) : null; })()`);
const serverText = async (port, text, what) => waitFor(what, async () => (await serverState(port)).text === text);
const note = () => evaluate(`document.querySelector('.tree .locknow')?.textContent ?? null`);

const PLAIN = '# T\n\nOne.\n\nTwo.\n\nThree.\n\nplain words\n\nLast.\n';

test('typing that locks a paragraph keeps the caret in its text, in place on the screen', async ({ port }) => {
  await loadPage(port);
  await focusLeaf(3, 0);
  const before = await caretTop();
  await type('- >       ');
  await serverText(port, PLAIN.replace('plain', '- >       plain'), 'the commit');
  const b = await waitFor('the caret in the lock box', async () => { const i = await boxInfo(); return i && i.focused ? i : null; });
  assert(b.value === '- >       plain words' && b.at === 10, `same text and caret, got ${JSON.stringify(b)}`);
  const after = await caretTop();
  assert(Math.abs(after - before) <= 3, `the line stays where it was: ${before} then ${after}`);
  await type('X');
  assert((await boxInfo()).value === '- >       Xplain words', 'typing goes on at the caret');
  await serverText(port, PLAIN.replace('plain', '- >       Xplain'), 'the second commit');
}, PLAIN);

const ONE_LOCK = '# T\n\nBefore.\n\n- >       quoted text\n\nAfter.\n';

test('typing in a lock that stays locked leaves the box and caret, and updates what is around them', async ({ port }) => {
  await loadPage(port);
  await focusBox('- >       quoted'.length);
  await type(' more\nand a second line');
  await serverText(port, ONE_LOCK.replace('quoted', 'quoted more\nand a second line'), 'the commit');
  await waitFor('the new extent', async () => /end of line 6: 2 lines/.test((await lockInfo()).end));
  const b = await boxInfo();
  assert(b.same && b.focused && b.value === '- >       quoted more\nand a second line text' && b.at === '- >       quoted more\nand a second line'.length, `the same box and caret: ${JSON.stringify(b)}`);
  assert((await note()) === null, 'nothing to say while it is the same lock');
  assert(/lines 5–6/.test(await toolbarNotice()), 'the toolbar names the new lines');
  assert(await evaluate(`(() => { const b = ${BOX}; return b.scrollHeight <= b.clientHeight + 2; })()`), 'the box shows all of its text');
  // A second pause, then leaving: one undo step for the whole stay.
  await type('!');
  await waitFor('the second commit', async () => (await serverState(port)).text.includes('line! text'));
  await evaluate('document.activeElement.blur()');
  assert((await serverState(port)).undo === 1, 'one undo step');
  assert(await clickButton('Undo'), 'no Undo button');
  await serverText(port, ONE_LOCK, 'the undo');
}, ONE_LOCK);

test('a repair that unlocks keeps the text and caret until the caret leaves, then shows blocks', async ({ port }) => {
  await loadPage(port);
  await focusBox(0, '- >       '.length);
  await type('- > ');
  const repaired = ONE_LOCK.replace('- >       ', '- > ');
  await serverText(port, repaired, 'the repair');
  await waitFor('the note', async () => /no longer locked/.test(await note()));
  let b = await boxInfo();
  assert(b.same && b.focused && b.value === '- > quoted text' && b.at === 4, `the same box and caret: ${JSON.stringify(b)}`);
  assert((await lockInfo()) === null, 'nothing is marked as locked any more');
  assert((await toolbarNotice()) === null, 'and no delete warning');
  // The note under a tall box can be off the screen, so the bar and the status
  // line, which never are, say it too.
  const bars = await evaluate(`({ toolbar: document.getElementById('toolbar').textContent, status: document.getElementById('status').textContent })`);
  assert(/no longer locked/.test(bars.toolbar) && !/Click a block/.test(bars.toolbar), `the toolbar: ${bars.toolbar}`);
  assert(/no longer locked/.test(bars.status), `the status line: ${bars.status}`);
  // Typing goes on in the same box and reaches the file.
  await type('re');
  await serverText(port, repaired.replace('- > ', '- > re'), 'typing after the unlock');
  b = await boxInfo();
  assert(b.same && b.focused && b.value === '- > requoted text' && b.at === 6, `still the same box: ${JSON.stringify(b)}`);
  await type('d');
  await evaluate('document.activeElement.blur()');
  await waitFor('the blocks', () => evaluate(`!document.querySelector('.tree textarea.locktext') && [...document.querySelectorAll('.tree .text.editable')].some(e => e.textContent === 'redquoted text')`));
  assert((await serverState(port)).text === repaired.replace('- > ', '- > red'), 'the file has what was typed');
  assert(await clickButton('Undo'), 'no Undo button');
  await serverText(port, ONE_LOCK, 'one undo takes the repair back');
  assert(await waitFor('the lock back', lockInfo), 'the lock is back');
}, ONE_LOCK);

test('a repair can lock again from the same box, and leaving it for another block keeps the caret there', async ({ port }) => {
  await loadPage(port);
  await focusBox(0, 2);
  await evaluate(`(() => { const b = ${BOX}; b.setSelectionRange(0, 2); document.execCommand('delete'); return true; })()`);
  await serverText(port, ONE_LOCK.replace('- >       ', '>       '), 'the repair');
  await waitFor('the note', async () => /no longer locked/.test(await note()));
  await type('- ');
  await serverText(port, ONE_LOCK, 'the failing shape again');
  await waitFor('locked again', async () => (await note()) === null && (await lockInfo()) !== null);
  const b = await boxInfo();
  assert(b.same && b.focused && b.at === 2, `the same box and caret: ${JSON.stringify(b)}`);
  await evaluate(`(() => { const b = ${BOX}; b.setSelectionRange(0, 2); document.execCommand('delete'); return true; })()`);
  await waitFor('unlocked once more', async () => /no longer locked/.test(await note()));
  // Click into the last paragraph.
  await focusLeaf(1, 3);
  await waitFor('the blocks', () => evaluate(`!document.querySelector('.tree textarea.locktext')`));
  await sleep(200);
  const c = await caretInfo();
  assert(c && c.text === 'After.' && c.offset === 3, `the caret is where it was put: ${JSON.stringify(c)}`);
}, ONE_LOCK);

test('a lock box holds raw text: nothing inside is a block, and Escape drops what was not sent', async ({ port }) => {
  await loadPage(port);
  assert(await evaluate(`document.querySelectorAll('.tree .block.locked .block').length === 0`), 'no blocks inside');
  await focusBox(3);
  const split = await evaluate(`(() => { const b = [...document.querySelectorAll('#toolbar button')].find(b => b.textContent === 'Split at caret'); return b ? b.disabled : null; })()`);
  assert(split === true, 'a locked block can not be split');
  // Plain keys are text here, not commands.
  await key('Escape');
  await focusBox(3);
  await type('ZZ');
  await key('Escape');
  await sleep(2000);
  assert((await serverState(port)).text === ONE_LOCK, 'Escape leaves the file alone');
  assert((await boxInfo()).value === '- >       quoted text', 'the box shows its old text');
  // Enter on the selected lock goes into its box.
  await evaluate('document.activeElement.blur()');
  await selectLock();
  await key('Enter');
  assert((await boxInfo()).focused, 'Enter edits the lock');
}, ONE_LOCK);

test('a change to the file while a lock box has the caret keeps both', async ({ port, file }) => {
  await loadPage(port);
  await focusBox(4);
  appendFileSync(file, '\nAppended by a run.\n');
  await waitFor('the appended block', () => evaluate(`[...document.querySelectorAll('.tree .text.editable')].some(e => e.textContent === 'Appended by a run.')`), 4000);
  await sleep(100);
  const b = await boxInfo();
  assert(b && b.focused && b.at === 4 && b.value === '- >       quoted text', `the caret stays: ${JSON.stringify(b)}`);
}, ONE_LOCK);

test('typing in the Text pane that locks keeps its caret', async ({ port }) => {
  await loadPage(port);
  const at = PLAIN.indexOf('plain');
  await evaluate(`(() => { const ta = document.getElementById('text'); ta.focus(); ta.setSelectionRange(${at}, ${at}); return true; })()`);
  await type('- >       ');
  await waitFor('the lock', lockInfo);
  await sleep(100);
  const t = await evaluate(`(() => { const ta = document.getElementById('text'); return { focused: document.activeElement === ta, at: ta.selectionStart }; })()`);
  assert(t.focused && t.at === at + 10, `the pane keeps the caret: ${JSON.stringify(t)}`);
}, PLAIN);

test('what is typed while the write that locks is under way is kept', async ({ port }) => {
  await loadPage(port);
  await focusLeaf(3, 0);
  // Hold the reply to the first write until more has been typed.
  await evaluate(`(() => { const real = post; window.release = null; post = async (u, b) => { const j = await real(u, b); if (u === '/op' && !window.release) await new Promise(r => { window.release = r; }); return j; }; return true; })()`);
  await type('- >       ');
  await waitFor('the write under way', () => evaluate(`window.release !== null`));
  await type('Q');
  await evaluate(`window.release(), true`);
  await serverText(port, PLAIN.replace('plain', '- >       Qplain'), 'both writes');
  const b = await waitFor('the caret in the lock box', async () => { const i = await boxInfo(); return i && i.focused ? i : null; });
  assert(b.value === '- >       Qplain words' && b.at === 11, `same text and caret, got ${JSON.stringify(b)}`);
}, PLAIN);

test('clicking from a lock box with unsent text into another block keeps the selection and caret there', async ({ port }) => {
  await loadPage(port);
  await focusBox(0, 2);
  await evaluate(`(() => { document.execCommand('delete'); return true; })()`);
  // Leave at once, by a real click at the end of the last paragraph's text.
  const at = await evaluate(`(() => { const el = ${leaf(1)}; el.scrollIntoView({ block: 'center' }); const r = document.createRange(); r.selectNodeContents(el); const q = r.getClientRects()[0]; return { x: q.right - 1, y: q.top + q.height / 2 }; })()`);
  for (const t of ['mousePressed', 'mouseReleased']) await page.send('Input.dispatchMouseEvent', { type: t, x: at.x, y: at.y, button: 'left', clickCount: 1 });
  await serverText(port, ONE_LOCK.replace('- >       ', '>       '), 'the repair');
  await waitFor('the blocks', () => evaluate(`!document.querySelector('.tree textarea.locktext')`));
  await sleep(300);
  const c = await caretInfo();
  assert(c && c.text === 'After.' && c.offset >= 5, `the caret is where it was clicked: ${JSON.stringify(c)}`);
  assert(await evaluate(`sel.length === 1 && byId.get(sel[0])?.text === 'After.'`), 'and that block is the selection');
}, ONE_LOCK);

// The shape typed before a paragraph locks it together with the list above,
// and the paragraph, with the caret, stays open below.
const BELOW = '# T\n\n' + Array.from({ length: 8 }, (_, i) => `Filler ${i}.`).join('\n\n') + '\n\n- one\n- two\n- three\n\nTarget paragraph.\n\nLast.\n';

test('a lock that appears above the caret leaves the caret line where it was', async ({ port }) => {
  await loadPage(port);
  await focusLeaf(11, 0);
  assert((await evaluate('document.activeElement.textContent')) === 'Target paragraph.', 'the caret is in the target');
  await type('- >       quoted text\n\n');
  // Measured once the typing has put its own two lines above the caret.
  const before = await caretTop();
  await serverText(port, BELOW.replace('Target', '- >       quoted text\n\nTarget'), 'the commit');
  await waitFor('the lock', lockInfo);
  await sleep(200);
  const c = await caretInfo();
  assert(c && c.text === 'Target paragraph.' && c.offset === 0, `the caret stays in its text: ${JSON.stringify(c)}`);
  const after = await caretTop();
  assert(Math.abs(after - before) <= 3, `the line stays where it was: ${before} then ${after}`);
}, BELOW);

// A lock much taller than the window: a long list the failing shape is part of.
const TALL = '# T\n\n' + Array.from({ length: 8 }, (_, i) => `Filler ${i}.`).join('\n\n') + '\n\n' +
  Array.from({ length: 60 }, (_, i) => `- item ${i}\n\n`).join('') + '- >       quoted text\n\nLast.\n';

test('in a tall lock, typing and a repair leave the caret line where it was on the screen', async ({ port }) => {
  await loadPage(port);
  const at = await evaluate(`${BOX}.value.length - 'quoted text'.length`);
  await focusBox(at);
  // Bring the caret's line, near the box's end, to the middle of the pane.
  await evaluate(`(() => { const p = document.getElementById('p-blocks'), r = p.getBoundingClientRect(); p.scrollTop += caretY(${BOX}) - (r.top + r.height / 2); return true; })()`);
  await sleep(200);
  const before = await caretTop();
  await type('Q');
  assert(Math.abs((await caretTop()) - before) <= 3, `typing doesn't scroll: ${before} then ${await caretTop()}`);
  await waitFor('the commit', async () => (await serverState(port)).text.includes(' Qquoted'));
  await sleep(300);
  assert(Math.abs((await caretTop()) - before) <= 3, `nor does the write: ${before} then ${await caretTop()}`);
  // Repair: two of the spaces before the quoted text go.
  await evaluate(`(() => { const b = ${BOX}; b.setSelectionRange(${at} - 4, ${at} - 2); document.execCommand('delete'); b.setSelectionRange(${at} - 2, ${at} - 2); return true; })()`);
  await waitFor('unlocked', async () => /no longer locked/.test(await note()));
  await sleep(300);
  const after = await caretTop();
  assert(Math.abs(after - before) <= 3, `nor does the unlock: ${before} then ${after}`);
}, TALL);

// A real click, with the button held a moment, as a hand does.
const realClick = async expression => {
  const at = await evaluate(`(() => { const q = (${expression}).getBoundingClientRect(); return { x: q.left + 20, y: q.top + q.height / 2 }; })()`);
  for (const t of ['mousePressed', 'mouseReleased']) {
    await page.send('Input.dispatchMouseEvent', { type: t, x: at.x, y: at.y, button: 'left', clickCount: 1 });
    await sleep(60);
  }
};
const SUMMARY = `document.querySelector('.tree .block.locked details summary')`;

test('opening the details straight from a lock box, its text sent or not, leaves them open', async ({ port }) => {
  await loadPage(port);
  // With text not yet sent.
  await focusBox('- >       quoted text'.length);
  await type(' more');
  await evaluate(`${SUMMARY}.scrollIntoView({ block: 'center' })`);
  await realClick(SUMMARY);
  await serverText(port, ONE_LOCK.replace('quoted text', 'quoted text more'), 'the commit');
  await sleep(700);
  assert(await evaluate(`${SUMMARY}.parentElement.open`), 'the details are open (unsent text)');
  await realClick(SUMMARY);
  await waitFor('them closed', async () => !(await evaluate(`${SUMMARY}.parentElement.open`)));
  // With its text already sent.
  await focusBox('- >       quoted text more'.length);
  await type('!');
  await serverText(port, ONE_LOCK.replace('quoted text', 'quoted text more!'), 'the second commit');
  await sleep(300);
  await evaluate(`${SUMMARY}.scrollIntoView({ block: 'center' })`);
  await realClick(SUMMARY);
  await sleep(700);
  const d = await evaluate(`(() => { const d = ${SUMMARY}?.parentElement; return d ? { open: d.open, text: d.querySelector('.lockoriginal').textContent } : null; })()`);
  assert(d && d.open, `the details are open (sent text): ${JSON.stringify(d)}`);
  // They describe the text as it is now.
  assert(d.text === (await serverState(port)).text.slice(ONE_LOCK.indexOf('- >       quoted'), ONE_LOCK.indexOf('- >       quoted') + d.text.length) && d.text.includes('more'), `current details: ${JSON.stringify(d.text)}`);
}, ONE_LOCK);

// ---- line endings (README "Line endings") ----

// Put the Text pane's caret after the first occurrence of `after`.
const caretInFile = after => evaluate(`(() => {
  const ta = document.getElementById('text'); ta.focus();
  const at = ta.value.indexOf(${JSON.stringify(after)}) + ${JSON.stringify(after)}.length;
  ta.setSelectionRange(at, at); return at; })()`);
const textBecomes = async (port, want, what) => {
  let last;
  try {
    await waitFor(what, async () => (last = (await serverState(port)).text) === want);
  } catch {
    throw new Error(`${what}: wanted ${JSON.stringify(want)}, got ${JSON.stringify(last)}`);
  }
};
const CRLF = '# Title\r\n\r\nFirst paragraph\r\nover two lines.\r\n\r\nSecond paragraph.\r\n';
const MIXED = 'One.\r\n\nTwo.\nThree.\r\n\r\nFour.\n';

test('typing in the Text pane keeps a CRLF file CRLF, in the session and when saved', async ({ port, file }) => {
  await loadPage(port);
  await caretInFile('over two');
  await type('X');
  await evaluate('document.activeElement.blur()');
  const typed = CRLF.replace('over two', 'over twoX');
  await textBecomes(port, typed, 'the edit');
  await caretInFile('Second');
  await type('\nnew line');
  await evaluate('document.activeElement.blur()');
  const added = typed.replace('Second', 'Second\r\nnew line');
  await textBecomes(port, added, 'a new line');
  assert(await clickButton('Save'), 'no Save button');
  await waitFor('the saved bytes', async () => readFileSync(file, 'utf8') === added);
}, CRLF);

test('typing in the Text pane keeps each ending of a mixed file', async ({ port }) => {
  await loadPage(port);
  await caretInFile('Two');
  await type('!');
  await evaluate('document.activeElement.blur()');
  await textBecomes(port, MIXED.replace('Two', 'Two!'), 'the edit');
  await caretInFile('Three.');
  await type('\nmore');
  await evaluate('document.activeElement.blur()');
  await textBecomes(port, MIXED.replace('Two', 'Two!').replace('Three.\r\n', 'Three.\r\nmore\r\n'), 'a new line');
}, MIXED);

test('editing a block of several lines in a CRLF file keeps its endings', async ({ port }) => {
  await loadPage(port);
  await focusLeaf(0, 'First'.length);
  await type('!');
  await evaluate('document.activeElement.blur()');
  await textBecomes(port, CRLF.replace('First', 'First!'), 'the block edit');
  // A new line, in a block of one line, which has no ending of its own.
  await loadPage(port);
  await focusLeaf(1, 'Second'.length);
  await type('\n');
  await evaluate('document.activeElement.blur()');
  await textBecomes(port, CRLF.replace('First', 'First!').replace('Second ', 'Second\r\n '), 'a new line in a block');
}, CRLF);

test('Split in a CRLF block cuts where the caret is', async ({ port }) => {
  await loadPage(port);
  await focusLeaf(0, 'First paragraph\nover '.length);
  assert(await clickButton('Split at caret'), 'no Split button');
  await waitFor('the split', async () => (await serverState(port)).undo === 1);
  const text = (await serverState(port)).text;
  assert(/over ?(\r?\n){2}two lines\./.test(text), `cut elsewhere: ${JSON.stringify(text)}`);
}, CRLF);

test('in a CRLF file the Text pane marks the selected block and its caret selects one', async ({ port }) => {
  await loadPage(port);
  await caretInFile('Second');
  await evaluate(`document.getElementById('text').click()`);
  const selected = await waitFor('the selection', () => evaluate(`sel.length === 1 && byId.get(sel[0])?.text`));
  assert(selected === 'Second paragraph.', `selected ${JSON.stringify(selected)}`);
  await evaluate('document.activeElement.blur()');
  await evaluate(`(() => { const n = [...byId.values()].find(n => n.text.startsWith('First')); sel = [n.id]; applySel(true); })()`);
  const marked = await evaluate(`[...document.querySelectorAll('#back mark')].map(m => m.textContent).join('')`);
  assert(marked.trim() === 'First paragraph\nover two lines.', `marked ${JSON.stringify(marked)}`);
  assert((await serverState(port)).undo === 0, 'looking changed nothing');
}, CRLF);

test('a streamed reply with CRLF line endings stays out of the document text', async ({ port }) => {
  await loadPage(port);
  const same = await evaluate(`(() => { setTail('a\\r\\nb\\r\\n', undefined); return doc() === state.text; })()`);
  assert(same, 'the text without the reply is the document');
}, CRLF);

const CRLF_LOCK = 'Before.\r\n\r\n- >       quoted text\r\n\r\nAfter.\r\n';

test('a lock box in a CRLF file keeps its endings, and typing that locks and repairs does too', async ({ port }) => {
  await loadPage(port);
  const box = `document.querySelector('.tree textarea.lockedit')`;
  await waitFor('the lock', () => evaluate(`!!${box}`));
  await evaluate(`(() => { const b = ${box}; b.focus(); b.setSelectionRange(b.value.indexOf('text') + 4, b.value.indexOf('text') + 4); })()`);
  await type('!');
  await evaluate('document.activeElement.blur()');
  const edited = CRLF_LOCK.replace('text', 'text!');
  await textBecomes(port, edited, 'the box edit');
  // Typing a failing shape into the last paragraph, then taking it out again.
  await loadPage(port);
  await focusLeaf(1, 0);
  await type('- >       ');
  await waitFor('the second lock', async () => (await serverState(port)).text === edited.replace('After.', '- >       After.'));
  await waitFor('its box', () => evaluate(`document.activeElement?.tagName === 'TEXTAREA' && document.activeElement.value.includes('After.')`));
  await evaluate(`(() => { const b = document.activeElement, at = b.value.indexOf('- >       After.'); b.setSelectionRange(at, at + 10); })()`);
  await page.send('Input.dispatchKeyEvent', { type: 'keyDown', key: 'Backspace', code: 'Backspace', windowsVirtualKeyCode: 8 });
  await page.send('Input.dispatchKeyEvent', { type: 'keyUp', key: 'Backspace', code: 'Backspace' });
  await evaluate('document.activeElement.blur()');
  await textBecomes(port, edited, 'the repair');
}, CRLF_LOCK);

const status = () => evaluate(`document.getElementById('status').textContent`);
const PROSE = '# T\n\nplain words\n\nLast.\n';

test('typing that changes a block\'s kind says what it became', async ({ port }) => {
  await loadPage(port);
  await focusLeaf(0, 0);
  await type('## ');
  await serverText(port, PROSE.replace('plain', '## plain'), 'the commit');
  await waitFor('the note', async () => (await status()) === 'This paragraph is now a heading.');
}, PROSE);

const FENCED = '# T\n\n```\nab\n```\n\nAfter.\n';

test('a same-kind edit that would change the text around it is refused and put back', async ({ port }) => {
  await loadPage(port);
  const box = `[...document.querySelectorAll('.tree .text.editable')].find(e => e.textContent.startsWith('\u0060\u0060\u0060'))`;
  await evaluate(`(() => { const el = ${box}; el.focus(); el.textContent = '\u0060\u0060\u0060\\nab'; el.dispatchEvent(new InputEvent('input', { bubbles: true })); })()`);
  await waitFor('the refusal', async () => (await status()).includes('Nothing changed'));
  assert((await serverState(port)).text === FENCED, 'the file is as it was');
  assert(await evaluate(`document.activeElement.textContent === '\u0060\u0060\u0060\\nab'`), 'the typing is kept in the box');
  await evaluate('document.activeElement.blur()');
  await waitFor('the put back', async () => (await status()).startsWith('Put back what it was'));
  assert(await evaluate(`!!${box} && ${box}.textContent.endsWith('\u0060\u0060\u0060')`), 'the box shows the block again');
  assert((await serverState(port)).text === FENCED, 'the file is still as it was');
}, FENCED);

// A real Enter: with `text`, Chrome does its own insertion unless the page
// takes the key over.
const enter = async () => {
  await page.send('Input.dispatchKeyEvent', { type: 'keyDown', key: 'Enter', code: 'Enter', windowsVirtualKeyCode: 13, text: '\r', unmodifiedText: '\r' });
  await page.send('Input.dispatchKeyEvent', { type: 'keyUp', key: 'Enter', code: 'Enter', windowsVirtualKeyCode: 13 });
};
const ITEMS = '- One.\n- Two.\n';
const boxText = () => evaluate(`document.activeElement.textContent`);

test('Enter in an rST list item starts the new line with the item\'s indent', async ({ port }) => {
  await loadPage(port);
  await focusLeaf(0, 4);
  await enter();
  assert((await boxText()) === 'One.\n  ', `indented, got ${JSON.stringify(await boxText())}`);
  // A pause before going on must not take the new line away.
  await sleep(2000);
  await type('More.');
  await serverText(port, '- One.\n  More.\n- Two.\n', 'the second line');
  assert(!(await status()).includes('Refused'), await status());
}, ITEMS, 'doc.rst');

test('two Enters in an rST list item leave an empty line and start a paragraph in the item', async ({ port }) => {
  await loadPage(port);
  await focusLeaf(0, 4);
  await enter();
  await enter();
  await type('Next.');
  await serverText(port, '- One.\n\n  Next.\n- Two.\n', 'the new paragraph');
}, ITEMS, 'doc.rst');

test('Enter in the middle of a line indents the rest once', async ({ port }) => {
  await loadPage(port);
  await focusLeaf(0, 3);
  await enter();
  await serverText(port, '- One\n  two.\n- Two.\n', 'the split line');
}, '- One two.\n- Two.\n', 'doc.rst');

test('Enter just before an indented line keeps one indent on it', async ({ port }) => {
  await loadPage(port);
  await focusLeaf(0, 4);
  await enter();
  assert((await boxText()) === 'One\n\n  two.', `one indent, got ${JSON.stringify(await boxText())}`);
}, '- One\n  two.\n- Two.\n', 'doc.rst');

test('Enter in a Markdown list item adds nothing, since the line carries on as it is', async ({ port }) => {
  await loadPage(port);
  await focusLeaf(0, 4);
  await enter();
  await type('More.');
  await serverText(port, '- One.\nMore.\n- Two.\n', 'the second line');
}, ITEMS);

const TABLE = '===  =====\nA    Said\n===  =====\none  two\n     lines\n===  =====\n';

test('a table shows its cells, in the preview as a table, and a cell is edited in place', async ({ port }) => {
  await loadPage(port);
  await evaluate(`document.getElementById('v-preview').click()`);
  await waitFor('the cells', () => evaluate(`document.querySelectorAll('#rendered table tr:nth-child(2) td').length === 2`));
  const said = await evaluate(`[...document.querySelectorAll('#rendered td')].map(c => c.textContent)`);
  assert(JSON.stringify(said) === '["A","Said","one","two lines"]', `the cells, got ${JSON.stringify(said)}`);
  await evaluate(`(() => {
    const cells = [...document.querySelectorAll('.tree .block')].filter(b => byId.get(b.dataset.id)?.kind === 'cell');
    cells[2].querySelector('.text.editable').focus();
    document.execCommand('selectAll');
  })()`);
  await type('1');
  await serverText(port, TABLE.replace('one', '1  '), 'the cell in its column');
}, TABLE, 'doc.rst');

const ADMONITIONS = '.. warning:: Mind it.\n\n.. admonition:: By the way\n\n   One.\n';

test('the preview shows an admonition with its kind or its title, and a title is edited in place', async ({ port }) => {
  await loadPage(port);
  await evaluate(`document.getElementById('v-preview').click()`);
  await waitFor('the admonitions', () => evaluate(`document.querySelectorAll('#rendered aside').length === 2`));
  const said = await evaluate(`[...document.querySelectorAll('#rendered aside > p')].map(p => p.textContent)`);
  assert(JSON.stringify(said) === '["Warning","Mind it.","By the way","One."]', `what they say, got ${JSON.stringify(said)}`);
  await evaluate(`(() => {
    const title = [...document.querySelectorAll('.tree .block')].find(b => byId.get(b.dataset.id)?.kind === 'title');
    title.querySelector('.text.editable').focus();
    document.execCommand('selectAll');
  })()`);
  await type('Also');
  await serverText(port, ADMONITIONS.replace('By the way', 'Also'), 'the title');
}, ADMONITIONS, 'doc.rst');

const IMAGES = '![A window](win.png)\n\nSee [![b](b.svg)](http://x.test) and ![g](g.png)<!-- omega:image width="3" -->.\n';

test('the preview shows an image as its text, and fetches nothing for it', async ({ port }) => {
  await loadPage(port);
  await evaluate(`document.getElementById('v-preview').click()`);
  await waitFor('the images', () => evaluate(`document.querySelectorAll('#rendered .image').length === 3`));
  const said = await evaluate(`[...document.querySelectorAll('#rendered p')].map(p => p.textContent)`);
  assert(JSON.stringify(said) === '["A window","See b and g."]', `what they say, got ${JSON.stringify(said)}`);
  assert(await evaluate(`document.querySelector('#rendered a > .image').textContent === 'b' && !document.querySelector('#rendered img')`), 'the badge is in its link, and nothing is an img');
}, IMAGES, 'doc.md');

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
    const server = await startServer(dir, t.file ?? 'doc.md', t.doc ?? DOC);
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
