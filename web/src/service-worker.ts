/// <reference lib="webworker" />
import type { Artifact } from "../scripts/english-indexes";
import { CHECK_OFFLINE, OFFLINE_CACHE, openOfflineCache } from "./offline";

declare const self: ServiceWorkerGlobalScope;
declare const __OFFLINE_ASSETS__: Record<string, Artifact>;

const assets = __OFFLINE_ASSETS__;
const entries = Object.values(assets);

self.addEventListener("message", (event) => {
  const port = event.ports[0];
  if (event.data !== CHECK_OFFLINE || !port) {
    return;
  }
  event.waitUntil(
    openOfflineCache()
      .then(({ urls }) => entries.every(({ url }) => urls.has(self.location.origin + url)))
      .then((complete) => port.postMessage(complete))
      .catch(() => port.postMessage(null)),
  );
});

self.addEventListener("install", (event) => {
  event.waitUntil(
    openOfflineCache().then(({ cache, urls }) => {
      const missing = entries.filter(({ url }) => !urls.has(self.location.origin + url));
      // A failed update can leave corrupt immutable responses in the HTTP cache.
      const mode = self.registration.active ? "reload" : "default";
      return cache.addAll(
        missing.map(({ url, integrity }) => new Request(url, { integrity, cache: mode })),
      );
    }),
  );
});

self.addEventListener("activate", (event) => {
  event.waitUntil(
    openOfflineCache()
      .then(async ({ cache, urls }) => {
        const current = new Set(entries.map(({ url }) => self.location.origin + url));
        for (const url of urls) {
          if (!current.has(url)) {
            await cache.delete(url);
          }
        }
      })
      .catch(() => undefined),
  );
});

self.addEventListener("fetch", (event) => {
  const url = new URL(event.request.url);
  if (event.request.method !== "GET" || url.origin !== self.location.origin) {
    return;
  }
  const asset = assets[url.pathname === "/" ? "/index.html" : url.pathname];
  if (!asset) {
    return;
  }
  event.respondWith(serve(event, asset));
});

async function serve(event: FetchEvent, asset: Artifact) {
  const cached = await caches.match(asset.url, { cacheName: OFFLINE_CACHE }).catch(() => undefined);
  if (cached) {
    return cached;
  }

  const response = await fetch(asset.url, { integrity: asset.integrity }).catch(() =>
    fetch(asset.url, { integrity: asset.integrity, cache: "reload" }),
  );
  if (response.ok) {
    const copy = response.clone();
    event.waitUntil(
      caches
        .open(OFFLINE_CACHE)
        .then((cache) => cache.put(asset.url, copy))
        .catch(() => undefined),
    );
  }
  return response;
}
