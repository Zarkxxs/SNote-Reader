const status = document.querySelector('#status');
const previous = document.querySelector('#previous');
const next = document.querySelector('#next');
const theme = document.querySelector('#color');
const layout = document.querySelector('#layout');
const stack = document.querySelector('#vertical');
const paged = document.querySelector('#paged');
const ink = document.querySelector('#ink');
const image = document.querySelector('#page');
const params = new URLSearchParams(location.search);
document.documentElement.dataset.appearance = params.get('appearance') || 'light';

const legacyInk = {original: 100, medium: 150, bold: 200, full: 250};
const inkValue = document.querySelector('#ink-value');
const settingsButton = document.querySelector('#reader-settings');
const settingsPanel = document.querySelector('#settings-panel');
const opening = document.querySelector('#opening');
function setSettings(open) {
  settingsPanel.hidden = !open;
  settingsButton.setAttribute('aria-expanded', String(open));
}
settingsButton.onclick = () => setSettings(settingsPanel.hidden);
document.addEventListener('click', event => {
  if (!settingsPanel.contains(event.target) && !settingsButton.contains(event.target)) setSettings(false);
});
document.addEventListener('keydown', event => {
  if (event.key === 'Escape' && !settingsPanel.hidden) {
    setSettings(false);
    settingsButton.focus();
  }
});
function showInkWidth() { inkValue.value = ink.value + '%'; }
ink.addEventListener('input', showInkWidth);
try {
  const savedTheme = localStorage.getItem('page-theme');
  const savedInk = localStorage.getItem('ink-weight');
  if (['auto', 'dark', 'light'].includes(savedTheme)) theme.value = savedTheme;
  const amount = Number(savedInk);
  if (Object.hasOwnProperty.call(legacyInk, savedInk)) ink.value = legacyInk[savedInk];
  else if (amount >= 50 && amount <= 350) ink.value = amount;
  if (localStorage.getItem('reader-layout') === 'vertical') layout.value = 'vertical';
} catch { }
showInkWidth();

let note;
let index = 0;
let generation = 0;
let pinching = false;
let zoomQuietUntil = 0;
let zoomTimer;
function settleZoom() {
  clearTimeout(zoomTimer);
  zoomTimer = setTimeout(() => {
    if (!pinching) document.body.classList.remove('zooming');
  }, 160);
}
function trackTouches(event) {
  if (pinching || event.touches.length > 1) zoomQuietUntil = performance.now() + 140;
  pinching = event.touches.length > 1;
  if (pinching) document.body.classList.add('zooming');
  settleZoom();
}
for (const type of ['touchstart', 'touchend', 'touchcancel']) {
  document.addEventListener(type, trackTouches, {passive: true});
}
let lastScale = 1;
window.visualViewport?.addEventListener('resize', () => {
  const scale = window.visualViewport.scale;
  if (scale !== lastScale) zoomQuietUntil = performance.now() + 140;
  lastScale = scale;
  settleZoom();
});
const zooming = () => pinching || performance.now() < zoomQuietUntil;
let verticalObserver;
let layoutVersion = 0;
let scrollFrame = 0;

const cache = new Map();
const scrollCache = new Map();
const scrollCacheLimit = 48 * 1024 * 1024;
let scrollCacheBytes = 0;
const nextPaint = () => new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)));

let renderBlob;
async function startRenderer() {
  let thread;
  try {
    thread = new Worker('./page-worker.js', {type: 'module'});
    const pending = new Map();
    let sequence = 0;
    thread.onmessage = ({data}) => {
      const job = pending.get(data.id);
      if (!job) return;
      pending.delete(data.id);
      if (data.error) job.reject(new Error(data.error)); else job.resolve(data.result);
    };
    thread.onerror = () => {
      for (const job of pending.values()) job.reject(new Error('Page worker unavailable'));
      pending.clear();
    };
    const call = args => new Promise((resolve, reject) => {
      const id = ++sequence;
      pending.set(id, {resolve, reject});
      thread.postMessage({id, args});
    });
    const count = await call(null);
    renderBlob = (...args) => call(args);
    return count;
  } catch {
    thread?.terminate();
    const local = await import('./pages.js');
    renderBlob = local.renderPage;
    return local.openPages();
  }
}

function renderKey(page) {
  return [page, theme.value, ink.value].join('/');
}

async function pageImage(page) {
  const key = renderKey(page);
  if (cache.has(key)) return cache.get(key);
  const blob = await renderBlob(page, theme.value, Number(ink.value) / 100);
  if (cache.has(key)) return cache.get(key);
  const url = URL.createObjectURL(blob);
  const decoded = new Image();
  decoded.src = url;
  const item = {url, size: blob.size, decoded, ready: decoded.decode()};
  // A preloaded image may fail before navigation requests it.
  item.ready.catch(() => {});
  cache.set(key, item);
  while (cache.size > 3) {
    const oldest = cache.keys().next().value;
    const evicted = cache.get(oldest);
    if (scrollCache.get(oldest)?.url !== evicted.url) URL.revokeObjectURL(evicted.url);
    cache.delete(oldest);
  }
  return item;
}

// Keep a bounded raster layer ready for the compositor during a fast pinch.
function prepareZoomLayer(img) {
  const slot = img.parentElement;
  const src = img.src;
  const prepare = () => {
    if (!slot?.isConnected || img.parentElement !== slot || img.src !== src || zooming() ||
        !img.naturalWidth || slot.querySelector('canvas')) return;
    const scale = Math.min(1, 960 / Math.max(img.naturalWidth, img.naturalHeight));
    const layer = document.createElement('canvas');
    layer.width = Math.max(1, Math.round(img.naturalWidth * scale));
    layer.height = Math.max(1, Math.round(img.naturalHeight * scale));
    layer.getContext('2d').drawImage(img, 0, 0, layer.width, layer.height);
    layer.setAttribute('aria-hidden', 'true');
    slot.append(layer);
    slot.classList.add('zoom-ready');
  };
  img.decode().then(() => {
    if (window.requestIdleCallback) requestIdleCallback(prepare);
    else setTimeout(prepare, 120);
  }).catch(() => {});
}
function clearZoomLayer(slot) {
  slot.querySelector('canvas')?.remove();
  slot.classList.remove('zoom-ready');
}

function preload(page, request) {
  const work = () => {
    if (!zooming() && layout.value === 'paged' && request === generation && page < note.page_count) {
      pageImage(page).catch(() => {});
    }
  };
  if (window.requestIdleCallback) requestIdleCallback(work);
  else setTimeout(work, 80);
}

async function show(page) {
  const request = ++generation;
  clearZoomLayer(paged);
  index = page;
  previous.disabled = page === 0;
  next.disabled = page + 1 === note.page_count;
  if (!cache.has(renderKey(page))) {
    image.hidden = true;
    status.textContent = 'Loading page ' + (page + 1) + '…';
    await nextPaint();
  }
  if (request !== generation) return;
  try {
    const item = await pageImage(page);
    // A cached page can still be decoding.
    if (!item.decoded.complete) {
      image.hidden = true;
      status.textContent = 'Loading page ' + (page + 1) + '…';
    }
    await item.ready;
    if (request !== generation) return;
    clearZoomLayer(paged);
    image.src = item.url;
    image.hidden = false;
    status.textContent = (page + 1) + ' / ' + note.page_count;
    prepareZoomLayer(image);
    preload(page + 1, request);
  } catch (error) {
    if (request !== generation) return;
    image.hidden = true;
    status.textContent = error.message || 'Could not render page';
  }
}

function cachedScrollPage(page) {
  const key = renderKey(page);
  const result = scrollCache.get(key);
  if (!result) return null;
  scrollCache.delete(key);
  scrollCache.set(key, result);
  return result.url;
}

function cacheScrollPage(key, item) {
  if (item.size > scrollCacheLimit || scrollCache.has(key)) return;
  while (scrollCacheBytes + item.size > scrollCacheLimit) {
    const oldest = scrollCache.keys().next().value;
    const entry = scrollCache.get(oldest);
    scrollCacheBytes -= entry.size;
    if (cache.get(oldest)?.url !== entry.url) URL.revokeObjectURL(entry.url);
    scrollCache.delete(oldest);
  }
  scrollCache.set(key, {url: item.url, size: item.size});
  scrollCacheBytes += item.size;
}

function attachScrollPage(slot, page, url) {
  const frame = document.createElement('img');
  frame.alt = 'Page ' + (page + 1);
  frame.src = url;
  slot.append(frame);
  prepareZoomLayer(frame);
  slot.firstElementChild.hidden = true;
}

function position(page) {
  index = page;
  previous.disabled = page <= 0;
  next.disabled = page + 1 >= note.page_count;
  status.textContent = (page + 1) + ' / ' + note.page_count;
}

function renderVertical(page) {
  const version = ++layoutVersion;
  const nearby = new Set();
  let busy = false;
  const slots = [];
  const fragment = document.createDocumentFragment();
  for (let i = 0; i < note.page_count; i += 1) {
    const slot = document.createElement('section');
    slot.className = 'page-slot';
    slot.setAttribute('aria-label', 'Page ' + (i + 1));
    slot.dataset.page = i;
    const label = document.createElement('span');
    label.textContent = 'Page ' + (i + 1);
    slot.append(label);
    slots.push(slot);
    fragment.append(slot);
  }
  stack.replaceChildren(fragment);
  stack.scrollTop = Math.max(0, slots[page].offsetTop - slots[0].offsetTop);
  position(page);

  async function fillNext() {
    if (busy || version !== layoutVersion) return;
    const choices = [...nearby].filter(slot => !slot.querySelector('img') && !slot.dataset.failed);
    choices.sort((a, b) => Math.abs(Number(a.dataset.page) - index) - Math.abs(Number(b.dataset.page) - index));
    const slot = choices[0];
    if (!slot) return;
    busy = true;
    while (zooming() && version === layoutVersion) await new Promise(resolve => setTimeout(resolve, 80));
    await nextPaint();
    if (version !== layoutVersion) return;
    const number = Number(slot.dataset.page);
    try {
      if (nearby.has(slot)) {
        const cached = cachedScrollPage(number);
        if (cached) {
          attachScrollPage(slot, number, cached);
        } else {
          const key = renderKey(number);
          const item = await pageImage(number);
          await item.ready;
          if (version !== layoutVersion) return;
          cacheScrollPage(key, item);
          if (nearby.has(slot) && !slot.querySelector('img')) attachScrollPage(slot, number, item.url);

        }
      }
    } catch {
      if (version === layoutVersion) {
        slot.dataset.failed = 'true';
        slot.firstElementChild.textContent = 'Page ' + (number + 1) + ' unavailable';
      }
    }
    busy = false;
    fillNext();
  }

  verticalObserver = new IntersectionObserver(entries => {
    for (const entry of entries) {
      const slot = entry.target;
      if (entry.isIntersecting) {
        nearby.add(slot);
        const pageNumber = Number(slot.dataset.page);
        const cached = cachedScrollPage(pageNumber);
        if (cached && !slot.querySelector('img')) attachScrollPage(slot, pageNumber, cached);
      } else {
        nearby.delete(slot);
        slot.querySelector('img')?.remove();
        clearZoomLayer(slot);
        slot.firstElementChild.hidden = false;
      }
    }
    fillNext();
  }, {root: stack, rootMargin: '45% 0px'});
  slots.forEach(slot => verticalObserver.observe(slot));
  stack.onscroll = () => {
    if (scrollFrame) return;
    scrollFrame = requestAnimationFrame(() => {
      scrollFrame = 0;
      if (version !== layoutVersion || slots.length < 2) return;
      if (stack.scrollTop > 0 && stack.scrollHeight - stack.clientHeight - stack.scrollTop <= 2) {
        position(slots.length - 1);
        return;
      }
      const step = slots[1].offsetTop - slots[0].offsetTop;
      if (step) position(Math.min(slots.length - 1, Math.floor((stack.scrollTop +
          Math.min(step * .45, stack.clientHeight / 3)) / step)));
    });
  };
}

function applyLayout() {
  ++generation;
  ++layoutVersion;
  verticalObserver?.disconnect();
  stack.onscroll = null;
  if (scrollFrame) cancelAnimationFrame(scrollFrame);
  scrollFrame = 0;
  const vertical = layout.value === 'vertical';
  paged.hidden = vertical;
  stack.hidden = !vertical;
  if (vertical) {
    clearZoomLayer(paged);
    image.removeAttribute('src');
    image.hidden = true;
    renderVertical(index);
  } else {
    stack.replaceChildren();
    show(index);
  }
}

function updateSetting(key, value) {
  try { localStorage.setItem(key, value); } catch { }
  applyLayout();
}

function navigate(page) {
  if (!note || page < 0 || page >= note.page_count) return;
  if (layout.value === 'vertical') {
    const slot = stack.children[page];
    stack.scrollTop = slot.offsetTop - stack.children[0].offsetTop;
    position(page);
  } else {
    show(page);
  }
}

layout.addEventListener('change', () => updateSetting('reader-layout', layout.value));
theme.addEventListener('change', () => updateSetting('page-theme', theme.value));
ink.addEventListener('change', () => updateSetting('ink-weight', ink.value));
let swipeStart;
paged.addEventListener('touchstart', event => {
  swipeStart = event.touches.length === 1 && (window.visualViewport?.scale || 1) <= 1.01
    ? {x: event.touches[0].clientX, y: event.touches[0].clientY} : null;
}, {passive: true});
paged.addEventListener('touchcancel', () => { swipeStart = null; }, {passive: true});
paged.addEventListener('touchend', event => {
  const start = swipeStart;
  swipeStart = null;
  if (!start || event.touches.length || zooming() || (window.visualViewport?.scale || 1) > 1.01) return;
  const touch = event.changedTouches[0];
  const dx = touch.clientX - start.x;
  const dy = touch.clientY - start.y;
  if (Math.abs(dx) >= 48 && Math.abs(dx) > 1.5 * Math.abs(dy)) navigate(index + (dx < 0 ? 1 : -1));
}, {passive: true});

previous.addEventListener('click', () => navigate(index - 1));
next.addEventListener('click', () => navigate(index + 1));

try {
  note = {page_count: await startRenderer()};
  if (!note.page_count) throw new Error('This note has no visible pages');
  theme.disabled = false;
  ink.disabled = false;
  layout.disabled = false;
  applyLayout();
} catch (error) {
  status.textContent = error.message || 'Could not open this note';
} finally {
  opening.hidden = true;
}
