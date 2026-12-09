import { invoke } from '@tauri-apps/api/core';

let cache: string | null | undefined;
let pending: Promise<string | null> | null = null;

/** 读取当前桌面壁纸（Windows）。失败或非桌面端时返回 null。 */
export async function getDesktopWallpaper(): Promise<string | null> {
  if (cache !== undefined) return cache;
  if (pending) return pending;
  pending = (async () => {
    try {
      const url = await invoke<string | null>('desktop_wallpaper');
      cache = url ?? null;
    } catch {
      cache = null;
    } finally {
      pending = null;
    }
    return cache ?? null;
  })();
  return pending;
}
