<script setup lang="ts">
// 自绘标题栏用的「最小化 / 最大化 / 关闭」三连。顶栏和播放页共用。
import { onMounted, onUnmounted, ref } from 'vue';
import { getCurrentWindow } from '@tauri-apps/api/window';

const isMax = ref(false);
const win = getCurrentWindow();
let unlisten: (() => void) | undefined;

const minimize = () => void win.minimize().catch(() => {});
async function toggleMax() {
  await win.toggleMaximize().catch(() => {});
  isMax.value = await win.isMaximized().catch(() => false);
}
const close = () => void win.close().catch(() => {});

onMounted(async () => {
  isMax.value = await win.isMaximized().catch(() => false);
  unlisten = await win
    .onResized(async () => {
      isMax.value = await win.isMaximized().catch(() => false);
    })
    .catch(() => undefined);
});
onUnmounted(() => unlisten?.());
</script>

<template>
  <div class="win-btns">
    <button class="wb" title="最小化" @click="minimize">
      <svg width="14" height="14" viewBox="0 0 12 12" aria-hidden="true">
        <line x1="2" y1="6" x2="10" y2="6" stroke="currentColor" stroke-width="1.1" />
      </svg>
    </button>
    <button class="wb" :title="isMax ? '还原' : '最大化'" @click="toggleMax">
      <svg v-if="!isMax" width="14" height="14" viewBox="0 0 12 12" aria-hidden="true">
        <rect x="2.4" y="2.4" width="7.2" height="7.2" rx="1" fill="none" stroke="currentColor" stroke-width="1.1" />
      </svg>
      <svg v-else width="14" height="14" viewBox="0 0 12 12" aria-hidden="true">
        <rect x="2" y="3.6" width="6.4" height="6.4" rx="1" fill="none" stroke="currentColor" stroke-width="1.1" />
        <path d="M4 3.6V2.6a1 1 0 0 1 1-1h4.4a1 1 0 0 1 1 1v4.4a1 1 0 0 1-1 1h-1" fill="none" stroke="currentColor" stroke-width="1.1" />
      </svg>
    </button>
    <button class="wb close" title="关闭到托盘" @click="close">
      <svg width="14" height="14" viewBox="0 0 12 12" aria-hidden="true">
        <line x1="2.4" y1="2.4" x2="9.6" y2="9.6" stroke="currentColor" stroke-width="1.1" />
        <line x1="9.6" y1="2.4" x2="2.4" y2="9.6" stroke="currentColor" stroke-width="1.1" />
      </svg>
    </button>
  </div>
</template>

<style scoped>
.win-btns {
  display: flex;
  height: 100%;
}
.wb {
  width: 52px;
  height: 100%;
  padding: 0;
  border: 0;
  border-radius: 0;
  background: none;
  color: var(--muted);
  display: grid;
  place-items: center;
  cursor: pointer;
}
.wb:hover {
  background: var(--hover);
  border-radius: 8px;
  color: inherit;
}
.wb.close:hover {
  background: #e81123;
  color: #fff;
}
</style>
