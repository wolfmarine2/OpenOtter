// Never serve cached chats, account state or shared pages after access is revoked.
self.addEventListener("fetch", event => {
  if (event.request.mode !== "navigate") return;
  event.respondWith(fetch(event.request).catch(() => new Response(
    '<!doctype html><html lang="zh-CN"><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>OpenOtter</title><h1>OpenOtter</h1><p>暂时无法连接服务器。请检查网络后刷新页面。</p><a href="/">重试</a></html>',
    { status: 503, headers: { "Content-Type": "text/html; charset=utf-8" } }
  )));
});
