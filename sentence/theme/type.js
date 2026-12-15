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
  // Leave this page's colours for the next page to fade from. On leaving,
  // save the ones on screen instead, in case this page's own fade is only
  // partway, so the next page doesn't start with a jump.
  const keep = (ground, muted) => {
    try { sessionStorage.setItem('colours', JSON.stringify({ ground, muted })); } catch {}
  };
  const style = getComputedStyle(root);
  keep(style.getPropertyValue('--ground').trim(), style.getPropertyValue('--muted').trim());
  addEventListener('pagehide', () => keep(style.backgroundColor, style.color));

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

// A click on a photo shows it filling the window, on a deep shade of its own
// colour, worked out from it when the site is built. The left and right
// thirds of the window, or the arrow keys, move through the page's photos,
// one fading into the next once it has loaded. A click on the photo zooms into that spot,
// and moving the pointer looks around it (on a touch screen, a finger drags
// the photo instead); another click zooms out. Esc, the close button or a
// click beside the photo closes it. The address follows
// the photo open (#against-the-door), so a link can open it directly.
// Opening a photo is a step in the browser's history: Back closes it, and
// moving between photos replaces that step rather than adding more.
addEventListener('DOMContentLoaded', () => {
  const photos = [...document.querySelectorAll('.after figure img')];
  if (!photos.length || !window.HTMLDialogElement) return;
  const svg = (d) => `<svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" aria-hidden="true"><path d="${d}"/></svg>`;
  const box = document.createElement('dialog');
  box.className = 'lightbox';
  box.innerHTML = `<figure><img alt=""><figcaption></figcaption></figure>
    <button type="button" class="lb close" aria-label="Close">${svg('M3 3l10 10M13 3 3 13')}</button>
    <button type="button" class="lb back" aria-label="Previous photo">${svg('M10 3 5 8l5 5')}</button>
    <button type="button" class="lb next" aria-label="Next photo">${svg('M6 3l5 5-5 5')}</button>`;
  document.body.append(box);
  const big = box.querySelector('img');
  // Opening focuses the photo, not the close button, so nothing lights up.
  big.tabIndex = -1;
  big.autofocus = true;
  const caption = box.querySelector('figcaption');
  const [close, back, next] = box.querySelectorAll('button');
  const root = getComputedStyle(document.documentElement);
  let at = 0;
  // Zoom: the photo is scaled from the point under the pointer, and asks for
  // a file large enough to stay sharp at that size.
  let zoomed = false;
  let area = null;
  let scale = 1;
  // Where the photo is scaled from, as fractions of its width and height.
  let ox = 0.5;
  let oy = 0.5;
  const unzoom = () => {
    zoomed = false;
    box.classList.remove('zoomed');
    big.classList.remove('zoomed');
    big.style.transform = '';
  };

  const clamp = (v) => Math.min(1, Math.max(0, v));
  const look = (x, y) => {
    ox = clamp(x);
    oy = clamp(y);
    big.style.transformOrigin = `${ox * 100}% ${oy * 100}%`;
  };
  const aim = (e) => {
    if (area) look((e.clientX - area.left) / area.width, (e.clientY - area.top) / area.height);
  };
  const zoom = (e) => {
    area = big.getBoundingClientRect();
    scale = Math.min(4, Math.max(2.5, big.naturalWidth / area.width));
    big.sizes = Math.ceil(area.width * scale) + 'px';
    aim(e);
    big.style.transform = `scale(${scale})`;
    big.classList.add('zoomed');
    box.classList.add('zoomed');
    zoomed = true;
  };
  const show = (i) => {
    unzoom();
    at = (i + photos.length) % photos.length;
    const img = photos[at];
    const figure = img.closest('figure');
    for (const name of ['srcset', 'src', 'alt', 'width', 'height']) {
      const v = img.getAttribute(name);
      if (v === null) big.removeAttribute(name); else big.setAttribute(name, v);
    }
    big.sizes = '100vw';
    big.style.setProperty('--a', (Number(img.getAttribute('width')) || 1) / (Number(img.getAttribute('height')) || 1));
    const text = figure.querySelector('figcaption');
    caption.textContent = text ? text.textContent : '';
    caption.hidden = !text;
    box.classList.toggle('captioned', !!text);
    if (figure.id && box.open) history.replaceState({ photo: true }, '', '#' + figure.id);
    box.style.setProperty('--lb-ground', figure.dataset.deep || '#1c1a17');
    box.style.setProperty('--lb-text', figure.dataset.ground || root.getPropertyValue('--ground'));
    // Fetch the photos either side, so moving to them is instant.
    for (const d of [1, -1]) {
      const near = photos[(at + d + photos.length) % photos.length];
      const pre = new Image();
      pre.sizes = '100vw';
      pre.srcset = near.getAttribute('srcset') || '';
      pre.src = near.getAttribute('src');
    }
  };
  // Moving: the photo fades out, the next is put in its place and decoded,
  // then fades in. A quick run of presses only shows the last.
  // Quick presses add up: each moves the target on, and only the last shows.
  let turn = 0;
  let target = 0;
  const move = async (d) => {
    const mine = ++turn;
    if (!big.classList.contains('out')) target = at;
    target += d;
    big.classList.add('out');
    await new Promise((r) => setTimeout(r, 140));
    if (mine !== turn) return;
    show(target);
    try { await big.decode(); } catch {}
    if (mine === turn) big.classList.remove('out');
  };
  const many = photos.length > 1;
  back.hidden = next.hidden = !many;
  // Opening adds a history step for Back to undo.
  const open = (i) => {
    show(i); // before showModal, so it doesn't rewrite the page's own entry
    box.showModal();
    const id = photos[at].closest('figure').id;
    history.pushState({ photo: true }, '', id ? '#' + id : location.href);
  };
  photos.forEach((img, i) => {
    img.classList.add('opens');
    img.addEventListener('click', () => open(i));
  });
  back.addEventListener('click', () => move(-1));
  next.addEventListener('click', () => move(1));
  close.addEventListener('click', () => box.close());
  big.addEventListener('click', (e) => (zoomed ? unzoom() : zoom(e)));
  // Nor should the browser start dragging the photo away.
  big.addEventListener('dragstart', (e) => e.preventDefault());
  box.addEventListener('mousedown', (e) => { if (e.detail > 1) e.preventDefault(); });
  // A mouse looks around: the view goes towards the pointer. A finger drags
  // the photo instead, like a map, so it moves the other way: by exactly as
  // far as the finger, however far the photo is zoomed. A drag isn't a tap,
  // so it neither zooms out nor moves to another photo.
  let held = null;
  let dragged = false;
  box.addEventListener('pointerdown', (e) => {
    if (held) return;
    dragged = false;
    if (!zoomed || e.pointerType !== 'touch') return;
    held = { id: e.pointerId, x: e.clientX, y: e.clientY, ox, oy };
    big.classList.add('held');
  });
  box.addEventListener('pointermove', (e) => {
    if (!zoomed) return;
    if (e.pointerType !== 'touch') return aim(e);
    if (!held || e.pointerId !== held.id) return;
    const dx = e.clientX - held.x;
    const dy = e.clientY - held.y;
    if (Math.hypot(dx, dy) > 8) dragged = true;
    look(held.ox - dx / (area.width * (scale - 1)), held.oy - dy / (area.height * (scale - 1)));
  });
  const release = (e) => {
    if (!held || e.pointerId !== held.id) return;
    held = null;
    big.classList.remove('held');
  };
  box.addEventListener('pointerup', release);
  box.addEventListener('pointercancel', release);
  // The click that ends a drag is swallowed before anything else sees it.
  box.addEventListener('click', (e) => {
    if (!dragged) return;
    dragged = false;
    e.stopPropagation();
  }, true);
  // However it's closed (Esc, the button, a click beside it), closing takes
  // back the step opening added, unless Back itself did the closing.
  box.addEventListener('close', () => {
    unzoom();
    if (history.state && history.state.photo) history.back();
  });
  const fromAddress = () => {
    const id = decodeURIComponent(location.hash.slice(1));
    return id ? photos.findIndex((img) => img.closest('figure').id === id) : -1;
  };
  // Back and Forward open and close photos to match the address.
  addEventListener('popstate', () => {
    const i = fromAddress();
    if (i >= 0) {
      if (!box.open) box.showModal();
      show(i);
    } else if (box.open) {
      box.close();
    }
  });
  // A link to a photo opens it, with the page itself one step back.
  const linked = fromAddress();
  if (linked >= 0) {
    history.replaceState(null, '', location.pathname + location.search);
    open(linked);
  }
  // A click on the ground around the photo, not on it or a button, closes.
  box.addEventListener('click', (e) => { if (e.target === box || e.target.tagName === 'FIGURE') box.close(); });
  // Listened for on the page, so the keys work however the photo was opened.
  addEventListener('keydown', (e) => {
    if (!box.open) return;
    if (e.key === 'ArrowRight' && many) { e.preventDefault(); move(1); }
    if (e.key === 'ArrowLeft' && many) { e.preventDefault(); move(-1); }
  });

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
    // Room below the sentence, less the space the page keeps at its foot,
    // so a page of one row fits the window without a scroll bar.
    const top = reel.getBoundingClientRect().top + scrollY;
    const main = reel.closest('main');
    const foot = main ? parseFloat(getComputedStyle(main).paddingBottom) || 0 : 0;
    // After a long sentence the photos still get most of a screen; then the
    // page scrolls, as it would anyway.
    const room = Math.max(320, innerHeight - Math.min(top, innerHeight * 0.3) - foot - 2);
    // The width and height attributes are the photo's own size, not as shown.
    const size = (i, name) => Number(i.getAttribute(name)) || 1;
    const aspect = imgs.map((i) => size(i, 'width') / size(i, 'height'));
    const most = imgs.map((i) => size(i, 'height') * 1.25);
    const set = (from, to, height) => {
      for (let i = from; i < to; i++) {
        const h = Math.min(height, most[i]);
        const img = imgs[i];
        // Width only: the height follows from the photo's own shape, so it can
        // never be stretched, even while the window is being resized.
        img.style.width = aspect[i] * h + 'px';
        img.style.height = 'auto';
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

});

