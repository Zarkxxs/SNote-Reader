const pages = document.querySelector('#pdf-pages');
const status = document.querySelector('#status');
const prev = document.querySelector('#prev');
const next = document.querySelector('#next');
const layout = document.querySelector('#pdf-layout');
const opening = document.querySelector('#pdf-opening');
document.documentElement.dataset.appearance = new URLSearchParams(location.search).get('appearance');
try { layout.value = localStorage.getItem('pdf-layout') || 'vertical'; } catch { }
if (!layout.value) layout.value = 'vertical';

let index = 0, timer, frame = 0;
const slots = [];
const nearby = new Set();

function showPosition(number) {
  index = number;
  prev.disabled = index === 0;
  next.disabled = index === slots.length - 1;
  status.textContent = (index + 1) + ' / ' + slots.length;
}

function load(slot) {
  const width = Math.min(2400, Math.max(320, Math.ceil(slot.clientWidth *
    devicePixelRatio * (window.visualViewport?.scale || 1) / 160) * 160));
  const url = '/pdf-page/' + slot.dataset.page + '/' + width;
  if (slot.dataset.url === url) return;
  slot.dataset.url = url;
  const image = new Image();
  image.alt = 'Page ' + (Number(slot.dataset.page) + 1);
  image.onload = () => {
    if (slot.dataset.url !== url) return;
    slot.replaceChildren(image);
    opening.hidden = true;
  };
  image.onerror = () => {
    if (slot.dataset.url !== url) return;
    if (!slot.querySelector('img')) slot.textContent = image.alt + ' unavailable';
    opening.hidden = true;
  };
  image.src = url;
}

const observer = new IntersectionObserver(entries => {
  for (const entry of entries) {
    const slot = entry.target;
    if (entry.isIntersecting) {
      nearby.add(slot);
      load(slot);
    } else {
      nearby.delete(slot);
      delete slot.dataset.url;
      slot.replaceChildren();
    }
  }
}, {root: pages, rootMargin: '20%'});

function go(number) {
  if (!slots[number]) return;
  const slot = slots[number];
  pages.scrollTo({top: slot.offsetTop, left: slot.offsetLeft});
  showPosition(number);
}
function applyLayout() {
  pages.dataset.layout = layout.value;
  go(index);
}
layout.onchange = () => {
  try { localStorage.setItem('pdf-layout', layout.value); } catch { }
  applyLayout();
};
prev.onclick = () => go(index - 1);
next.onclick = () => go(index + 1);
pages.onscroll = () => {
  if (frame) return;
  frame = requestAnimationFrame(() => {
    frame = 0;
    if (!slots.length) return;
    const horizontal = layout.value === 'horizontal';
    const step = horizontal ? pages.clientWidth : pages.clientHeight;
    if (!step) return;
    const offset = horizontal ? pages.scrollLeft : pages.scrollTop;
    showPosition(Math.min(slots.length - 1, Math.max(0, Math.round(offset / step))));
  });
};
window.visualViewport?.addEventListener('resize', () => {
  clearTimeout(timer);
  timer = setTimeout(() => nearby.forEach(load), 250);
});

try {
  const count = Number(await (await fetch('/pdf-count')).text());
  if (!Number.isSafeInteger(count) || count < 1) throw Error();
  applyLayout();
  const fragment = document.createDocumentFragment();
  for (let i = 0; i < count; i++) {
    const slot = document.createElement('section');
    slot.className = 'pdf-sheet';
    slot.dataset.page = i;
    slots.push(slot);
    fragment.append(slot);
    observer.observe(slot);
  }
  pages.append(fragment);
  go(0);
  layout.disabled = false;
} catch {
  status.textContent = 'Could not open PDF';
  opening.hidden = true;
}
