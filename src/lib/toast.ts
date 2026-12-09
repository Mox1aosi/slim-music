// 轻量全局提示：底部浮出一个小胶囊，自动淡出
import { ref } from 'vue';

export const toastText = ref('');
let timer: number | undefined;

export function showToast(msg: string, ms = 2200) {
  toastText.value = msg;
  if (timer) window.clearTimeout(timer);
  timer = window.setTimeout(() => {
    toastText.value = '';
  }, ms);
}
