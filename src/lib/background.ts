// 自定义背景：统一存在 localStorage 的 data URL，桌面和手机都能用（手机选图拿到的是 content:// 路径，转不成 src）
import { ref } from 'vue';

const KEY = 'slimmusic.bg';

export const bgDataUrl = ref(typeof localStorage !== 'undefined' ? localStorage.getItem(KEY) ?? '' : '');

export function setBgDataUrl(url: string) {
  bgDataUrl.value = url;
  try {
    if (url) localStorage.setItem(KEY, url);
    else localStorage.removeItem(KEY);
  } catch {
    /* 存储满了就只在内存里生效 */
  }
}
