// Runs straight after the sentence, before the first paint, so nothing
// flashes. Types the sentence in a word at a time, then shows what follows
// it. A key press or a tap on the sentence finishes at once. The greeting
// (.keep) is only typed on the first page of a visit. Without JavaScript, or
// with reduced motion, the page is simply there.
{
  const say = document.currentScript.previousElementSibling;
  const root = document.documentElement;
  const ms = Number(say.dataset.ms) || 0;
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
