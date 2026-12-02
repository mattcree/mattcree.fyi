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
  for (const figure of document.querySelectorAll('.photo figure')) {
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

  // Several photos: a small one, chosen, takes the main place, and the page
  // moves into its colours (worked out from the photo when the site is built).
  // The next page fades from wherever this one ended up.
  const root = document.documentElement;
  const colour = (link) => {
    for (const name of ['ground', 'muted', 'plate']) {
      if (link.dataset[name]) root.style.setProperty('--' + name, link.dataset[name]);
    }
    try {
      sessionStorage.setItem('colours', JSON.stringify({ ground: link.dataset.ground, muted: link.dataset.muted }));
    } catch {}
  };
  for (const viewer of document.querySelectorAll('.viewer')) {
    const figure = viewer.querySelector('figure');
    const main = figure.querySelector('img');
    for (const link of viewer.querySelectorAll('.strip a')) {
      link.addEventListener('click', (event) => {
        event.preventDefault();
        const small = link.querySelector('img');
        for (const name of ['srcset', 'src', 'alt', 'width', 'height']) main.setAttribute(name, small.getAttribute(name));
        let caption = figure.querySelector('figcaption');
        const text = link.dataset.caption;
        if (text) {
          if (!caption) { caption = document.createElement('figcaption'); figure.querySelector('img').after(caption); }
          caption.textContent = text;
        } else if (caption) {
          caption.remove();
        }
        for (const other of viewer.querySelectorAll('.strip a')) other.removeAttribute('aria-current');
        link.setAttribute('aria-current', 'true');
        colour(link);
      });
    }
  }
});

