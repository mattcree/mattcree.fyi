// One Worker serves the site from dist/. The CV is being redone, so until it
// returns, cv.mattcree.fyi and the old /cv paths go to the home page.
// (Temporary redirects, so nothing caches them for good.)
export default {
  async fetch(request: Request, env: { ASSETS: { fetch(request: Request): Promise<Response> } }): Promise<Response> {
    const url = new URL(request.url);
    if (url.hostname === 'cv.mattcree.fyi' || url.pathname === '/cv' || url.pathname.startsWith('/cv/')) {
      return Response.redirect('https://mattcree.fyi/', 302);
    }
    return env.ASSETS.fetch(request);
  },
};
