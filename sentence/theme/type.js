// Runs straight after the sentence, before the first paint, so nothing
// flashes. Types the sentence in a word at a time, then shows what follows
// it. A key press or a tap on the sentence finishes at once. The greeting
// (.keep) is only typed on the first page of a visit. Only the first sentence
// someone sees is typed at the site's pace; after that, on any page or a
// later visit, typing runs at a quarter of it, just enough to show the
// movement. Without JavaScript, or with reduced motion, the page is simply
// there.
{
  const say = document.currentScript.previousElementSibling;
  const root = document.documentElement;
  const pace = Number(say.dataset.ms) || 0;
  let typedBefore = root.classList.contains('seen');
  try { typedBefore ||= localStorage.getItem('typed') === '1'; } catch {}
  const ms = typedBefore ? Math.round(pace / 4) : pace;
  const words = [];
  let timer = 0;
  let finished = false;

  // Runs once, whether typing ends by itself or a key or tap cuts it short.
  const done = () => {
    if (finished) return;
    finished = true;
    clearInterval(timer);
    removeEventListener('keydown', done);
    say.removeEventListener('pointerdown', done);
    for (const w of words) w.className = 'w';
    const caret = document.createElement('span');
    caret.className = 'caret';
    caret.setAttribute('aria-hidden', 'true');
    (say.lastElementChild || say).append(caret);
    root.classList.add('typed');
    try { localStorage.setItem('typed', '1'); } catch {}
  };

  root.classList.add('t');
  // Leave this page's colours for the next page to fade from.
  try {
    const style = getComputedStyle(root);
    sessionStorage.setItem('colours', JSON.stringify({
      ground: style.getPropertyValue('--ground').trim(),
      muted: style.getPropertyValue('--muted').trim(),
    }));
  } catch {}

  if (!ms || matchMedia('(prefers-reduced-motion: reduce)').matches) {
    done();
  } else {
    const keepStill = root.classList.contains('seen');
    const walker = document.createTreeWalker(say, NodeFilter.SHOW_TEXT);
    const texts = [];
    while (walker.nextNode()) texts.push(walker.currentNode);
    for (const text of texts) {
      if (keepStill && text.parentElement.closest('.keep')) continue;
      const frag = document.createDocumentFragment();
      for (const part of text.textContent.split(/(\s+)/)) {
        if (!part) continue;
        if (!part.trim()) { frag.append(part); continue; }
        const span = document.createElement('span');
        span.className = 'w hid';
        span.textContent = part;
        words.push(span);
        frag.append(span);
      }
      text.replaceWith(frag);
    }
    let i = 0;
    timer = setInterval(() => {
      if (i > 0) words[i - 1].className = 'w';
      if (i < words.length) words[i++].className = 'w cur';
      else done();
    }, ms);
    addEventListener('keydown', done);
    say.addEventListener('pointerdown', done);
  }
}

// A full-screen button on each photograph, once the page is parsed. The
// photo asks for a larger file while it's full screen.
addEventListener('DOMContentLoaded', () => {
  const icon = '<svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" aria-hidden="true"><path d="M1 5V1h4M11 1h4v4M15 11v4h-4M5 15H1v-4"/></svg>';
  for (const figure of document.querySelectorAll('.photo figure, .reel figure')) {
    const img = figure.querySelector('img');
    if (!img || !img.requestFullscreen) continue;
    const button = document.createElement('button');
    button.className = 'full';
    button.type = 'button';
    button.setAttribute('aria-label', 'View full screen');
    button.innerHTML = icon;
    const sizes = img.sizes;
    img.addEventListener('fullscreenchange', () => {
      if (!document.fullscreenElement) img.sizes = sizes;
    });
    button.addEventListener('click', () => {
      img.sizes = '100vw';
      img.requestFullscreen().catch(() => { img.sizes = sizes; });
    });
    figure.append(button);
  }

  // A reel: rows of photos that fill the width exactly, like a justified
  // paragraph. Photos are added to a row until it fits the room left on
  // screen below the sentence, so the first row fills the window and each
  // after it is about a screenful. A row that can't fill the width at that
  // height (the last, or one of small old photos) stays that height instead.
  const narrow = matchMedia('(max-width: 40rem)');
  const lay = (reel) => {
    const imgs = [...reel.querySelectorAll('figure img')];
    if (narrow.matches) {
      for (const img of imgs) img.removeAttribute('style');
      return;
    }
    const width = reel.clientWidth;
    const gap = parseFloat(getComputedStyle(reel).columnGap) || 0;
    const top = reel.getBoundingClientRect().top + scrollY;
    const room = Math.max(320, Math.min(innerHeight - Math.min(top, innerHeight / 2) - 24, innerHeight * 0.92));
    // The width and height attributes are the photo's own size, not as shown.
    const size = (i, name) => Number(i.getAttribute(name)) || 1;
    const aspect = imgs.map((i) => size(i, 'width') / size(i, 'height'));
    const most = imgs.map((i) => size(i, 'height') * 1.25);
    const set = (from, to, height) => {
      for (let i = from; i < to; i++) {
        const h = Math.min(height, most[i]);
        const img = imgs[i];
        img.style.height = h + 'px';
        img.style.width = aspect[i] * h + 'px';
        img.sizes = Math.ceil(aspect[i] * h) + 'px';
      }
    };
    let start = 0;
    let sum = 0;
    for (let i = 0; i < imgs.length; i++) {
      sum += aspect[i];
      const height = (width - gap * (i - start)) / sum;
      if (height <= room) {
        set(start, i + 1, height);
        start = i + 1;
        sum = 0;
      }
    }
    if (start < imgs.length) set(start, imgs.length, room);
  };
  const reels = [...document.querySelectorAll('.reel')];
  const layAll = () => reels.forEach(lay);
  layAll();
  let pending = 0;
  addEventListener('resize', () => { cancelAnimationFrame(pending); pending = requestAnimationFrame(layAll); });
  if (document.fonts) document.fonts.ready.then(layAll);

  // The page sits in the colours of the photo most in view (worked out from
  // each photo when the site is built), fading as you scroll. The next page
  // fades from wherever this one ended up.
  const root = document.documentElement;
  for (const reel of reels) {
    const figures = [...reel.querySelectorAll('figure')];
    if (figures.length < 2 || !('IntersectionObserver' in window)) continue;
    const seen = new Map();
    let current = figures[0];
    const show = () => {
      const best = Math.max(...figures.map((f) => seen.get(f) || 0));
      const figure = figures.find((f) => (seen.get(f) || 0) >= best - 0.01);
      if (!figure || figure === current) return;
      current = figure;
      for (const name of ['ground', 'muted', 'plate']) root.style.setProperty('--' + name, figure.dataset[name]);
      try {
        sessionStorage.setItem('colours', JSON.stringify({ ground: figure.dataset.ground, muted: figure.dataset.muted }));
      } catch {}
    };
    const watch = new IntersectionObserver((changes) => {
      for (const c of changes) seen.set(c.target, c.intersectionRatio);
      show();
    }, { threshold: [0, 0.25, 0.5, 0.75, 0.95, 1] });
    for (const f of figures) watch.observe(f);
  }
});

