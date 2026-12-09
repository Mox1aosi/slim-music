import { check } from '@tauri-apps/plugin-updater';
import { relaunch } from '@tauri-apps/plugin-process';
import { showToast } from './toast';

let checking = false;

/**
 * 检查 GitHub Releases 上的新版本。
 * silent=true 时失败不打扰用户；发现更新会下载、安装并重启。
 */
export async function checkForUpdates(options: { silent?: boolean } = {}): Promise<void> {
  if (checking) return;
  checking = true;
  try {
    const update = await check();
    if (!update) {
      if (!options.silent) showToast('已是最新版本');
      return;
    }
    showToast(`发现新版本 v${update.version}，正在下载…`, 5000);
    await update.downloadAndInstall((event) => {
      if (event.event === 'Finished') {
        showToast('更新已下载，正在重启…', 3000);
      }
    });
    await new Promise((resolve) => window.setTimeout(resolve, 900));
    await relaunch();
  } catch (error) {
    if (!options.silent) {
      showToast(`检查更新失败：${String(error)}`, 5000);
    }
  } finally {
    checking = false;
  }
}
