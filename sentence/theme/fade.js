// Runs in <head>, before anything is drawn. Starts this page in the colours of
// the page before it (the `arrive` animation in style.css fades them into this
// page's own), and marks a visit that isn't the first so the greeting stays
// still instead of being typed again. Storage can be blocked; then the page
// simply appears in its own colours.
{
  const root = document.documentElement;
  try {
    const from = JSON.parse(sessionStorage.getItem('colours') || 'null');
    if (from && from.ground && from.muted) {
      root.style.setProperty('--from-ground', from.ground);
      root.style.setProperty('--from-muted', from.muted);
      root.classList.add('seen');
    }
  } catch {}
}
