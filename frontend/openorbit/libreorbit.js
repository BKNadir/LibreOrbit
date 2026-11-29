/* LibreOrbit only: this copy of the interface refuses any other server (OpenOrbit's Python panel included).
 * OpenOrbit's panel answers with "Server: DarkOrbitPanel/... Python/..."; LibreOrbit's panel sends no Server header.
 * The page stays hidden until /api/ping has answered from LibreOrbit. */
(function () {
  'use strict';
  const hide = document.createElement('style');
  hide.id = 'libreorbit-guard';
  hide.textContent = 'body{visibility:hidden}';
  document.head.appendChild(hide);
  const refuse = () => {
    window.stop && window.stop();
    document.documentElement.innerHTML =
      '<head><meta charset="utf-8"><title>LibreOrbit</title></head>' +
      '<body style="background:#0b1020;color:#e8ecf5;font:16px/1.5 system-ui,sans-serif;display:flex;' +
      'align-items:center;justify-content:center;height:100vh;margin:0;text-align:center">' +
      '<div><h1 style="font-size:22px">Cette interface ne fonctionne qu’avec LibreOrbit</h1>' +
      '<p>This interface only works with LibreOrbit.</p>' +
      '<p style="opacity:.7">Lancez le panneau de LibreOrbit (<code>libreorbit panel</code> ou ' +
      '<code>libreorbit serve</code>).</p></div></body>';
  };
  if (location.protocol !== 'http:' && location.protocol !== 'https:') { refuse(); return; }
  window.fetch('/api/ping', { cache: 'no-store' }).then((r) => {
    const server = (r.headers.get('server') || '').toLowerCase();
    if (!r.ok || server.includes('python') || server.includes('darkorbitpanel')) { refuse(); return; }
    return r.json().then((j) => {
      if (!j || j.panel !== 'darkorbit') { refuse(); return; }
      hide.remove();
    });
  }).catch(refuse);
})();

/* LibreOrbit adaptation layer for OpenOrbit's panel UI (local copy, not versioned).
 *
 * The Rust panel (lo-panel) serves this interface and only these routes are ported:
 *   GET /api/ping, /api/languages, /api/panel_settings (read), /api/about, /api/log; POST /api/log/clear
 * Everything else is answered here with a clear "not ported" error, and the pages that need it are hidden.
 * The game starts from `libreorbit serve` (or OpenOrbit's panel through tools/openorbit_bridge), not from here yet.
 */
(function () {
  'use strict';
  const SUPPORTED = new Set(['/api/ping', '/api/languages', '/api/panel_settings', '/api/about', '/api/log']);
  const ALLOWED_PAGES = new Set(['play', 'saves', 'server', 'panel']);
  const PAGES_ON = { play: true, friend: false, saves: true, settings: false, world: false, bots: false, events: false,
    calendar: false, client: false, server: true, panel: true };

  const status = () => ({
    processes: {
      servers: { web: { state: 'off', duration_sec: null }, game: { state: 'off', duration_sec: null } },
      client: { state: 'off', duration_sec: null, last: null },
    },
    active: null, save_count: 0, settings_summary: [], events: [], warnings: [],
    play: { running: false, steps: [], error: null, finished: null, server_only: false, images: false },
    client_folder: null, readiness: {},
    friend: { host: false, guest: null, address: '' },
    multi: { clients: [] },
    panel: { version: '1.0', window_closed: false, lang: 'en', platform: 'win32', setup_done: true,
      updated: false, uptime_sec: 0 },
  });

  const json = (body, code) => new Response(JSON.stringify(body), {
    status: code || 200, headers: { 'Content-Type': 'application/json; charset=utf-8' },
  });

  const realFetch = window.fetch.bind(window);
  window.fetch = async function (input, init) {
    const url = typeof input === 'string' ? input : (input && input.url) || '';
    let path = url;
    try { path = new URL(url, location.href).pathname; } catch (e) { /* keep as is */ }
    const method = ((init && init.method) || (input && input.method) || 'GET').toUpperCase();
    if (!path.startsWith('/api/')) return realFetch(input, init);

    // the ported POST endpoint: clearing a log
    if (method === 'POST' && path === '/api/log/clear') return realFetch(input, init);
    const isSettings = path === '/api/panel_settings';
    if (method === 'GET' && (SUPPORTED.has(path) || path.startsWith('/api/log?'))) {
      const r = await realFetch(input, init);
      if (isSettings && r.ok) {
        // the setup wizard needs the client/panel processes, not ported: skip it
        try {
          const d = await r.clone().json();
          d.setup_done = true;
          if (!d.lang) d.lang = 'en';
          return json(d, 200);
        } catch (e) { return r; }
      }
      return r;
    }
    if (method === 'GET' && path === '/api/status') return json(status(), 200);
    if (method === 'GET' && path === '/api/saves') return json({ entries: [], active: null, trash: [], companies: { 1: 'MMO', 2: 'EIC', 3: 'VRU' } }, 200);
    if (method === 'GET' && path === '/api/supporters') return json({ names: [] }, 200);
    if (method === 'GET' && path === '/api/ports') return json([], 200);
    return json({ error: 'Not ported in LibreOrbit yet: ' + path }, 501);
  };

  function decorate() {
    document.title = 'LibreOrbit Panel';
    const brand = document.querySelector('.brand-name');
    if (brand) brand.textContent = 'LIBREORBIT';
    const sub = document.getElementById('brand-sub');
    if (sub) sub.textContent = 'Local panel — partial version';
    const nav = document.getElementById('nav');
    if (nav) {
      nav.querySelectorAll('button[data-page]').forEach(b => {
        if (!PAGES_ON[b.dataset.page]) b.style.display = 'none';
      });
      const game = document.getElementById('nav-game');
      if (game) game.style.display = 'none';
    }
    if (!document.getElementById('lo-banner')) {
      const bar = document.createElement('div');
      bar.id = 'lo-banner';
      bar.textContent = 'Partial LibreOrbit panel: log, settings and about are available; the other pages are not ported yet. Start the game with “libreorbit serve”.';
      bar.style.cssText = 'position:sticky;top:0;z-index:50;background:#3b2b12;color:#ffe6b0;padding:8px 14px;font:13px system-ui;text-align:center';
      document.body.insertBefore(bar, document.body.firstChild);
    }
  }
  document.addEventListener('DOMContentLoaded', function () {
    decorate();
    const nav = document.getElementById('nav');
    if (nav && window.MutationObserver) new MutationObserver(decorate).observe(nav, { childList: true });
    setTimeout(decorate, 500);
  });
})();
