export const OFFLINE_CACHE = "spell-offline";
export const CHECK_OFFLINE = "check-offline";

export async function openOfflineCache() {
  const cache = await caches.open(OFFLINE_CACHE);
  const urls = new Set((await cache.keys()).map((request) => request.url));
  return { cache, urls };
}
