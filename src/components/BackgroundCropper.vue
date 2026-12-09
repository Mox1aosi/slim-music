<script setup lang="ts">
// 背景裁剪：图片铺满一个「窗口比例」的框，拖动平移 + 滑杆缩放，确定后导出该框内的画面
import { computed, nextTick, onMounted, ref } from 'vue';

const props = defineProps<{ src: string }>();
const emit = defineEmits<{ done: [string]; cancel: [] }>();

const frame = ref<HTMLElement | null>(null);
const nat = ref({ w: 0, h: 0 });
const frameSize = ref({ w: 0, h: 0 });
const zoom = ref(1);
const ox = ref(0);
const oy = ref(0);
const ready = ref(false);
const imgEl = ref<HTMLImageElement | null>(null);

/** 按窗口比例显示框 */
const ratio = computed(() => {
  const w = window.innerWidth || 16;
  const h = Math.max(1, window.innerHeight || 9);
  return w / h;
});

/** 基准缩放：让图片刚好盖满框 */
const baseScale = computed(() => {
  const { w, h } = nat.value;
  if (!w || !h || !frameSize.value.w) return 1;
  return Math.max(frameSize.value.w / w, frameSize.value.h / h);
});

const imgStyle = computed(() => {
  const s = baseScale.value * zoom.value;
  return {
    width: `${nat.value.w * s}px`,
    height: `${nat.value.h * s}px`,
    transform: `translate(${ox.value}px, ${oy.value}px)`,
  };
});

function clamp() {
  const s = baseScale.value * zoom.value;
  const iw = nat.value.w * s;
  const ih = nat.value.h * s;
  const { w, h } = frameSize.value;
  ox.value = Math.min(0, Math.max(w - iw, ox.value));
  oy.value = Math.min(0, Math.max(h - ih, oy.value));
}

function center() {
  const s = baseScale.value * zoom.value;
  const { w, h } = frameSize.value;
  ox.value = (w - nat.value.w * s) / 2;
  oy.value = (h - nat.value.h * s) / 2;
  clamp();
}

function onZoom() {
  // 以框中心为锚点缩放
  const { w, h } = frameSize.value;
  const s0 = baseScale.value;
  const prevZoom = lastZoom || 1;
  const cx = (w / 2 - ox.value) / (s0 * prevZoom);
  const cy = (h / 2 - oy.value) / (s0 * prevZoom);
  const s1 = s0 * zoom.value;
  ox.value = w / 2 - cx * s1;
  oy.value = h / 2 - cy * s1;
  lastZoom = zoom.value;
  clamp();
}
let lastZoom = 1;

let dragging = false;
let sx = 0;
let sy = 0;
function onDown(e: PointerEvent) {
  dragging = true;
  sx = e.clientX;
  sy = e.clientY;
  (e.target as HTMLElement).setPointerCapture?.(e.pointerId);
}
function onMove(e: PointerEvent) {
  if (!dragging) return;
  ox.value += e.clientX - sx;
  oy.value += e.clientY - sy;
  sx = e.clientX;
  sy = e.clientY;
  clamp();
}
function onUp() {
  dragging = false;
}

async function measure() {
  await nextTick();
  const el = frame.value;
  if (!el) return;
  frameSize.value = { w: el.clientWidth, h: el.clientHeight };
  center();
  ready.value = true;
}

function confirm() {
  const im = imgEl.value;
  const el = frame.value;
  if (!im || !el) return;
  const { w, h } = frameSize.value;
  const scale = baseScale.value * zoom.value;
  const outW = Math.min(2400, Math.round(w * 2));
  const outH = Math.round(outW / (w / h));
  const k = outW / w;
  const c = document.createElement('canvas');
  c.width = outW;
  c.height = outH;
  const ctx = c.getContext('2d');
  if (!ctx) return;
  ctx.drawImage(
    im,
    (-ox.value) / scale,
    (-oy.value) / scale,
    w / scale,
    h / scale,
    0,
    0,
    outW,
    outH,
  );
  emit('done', c.toDataURL('image/jpeg', 0.86));
}

function onImgLoad() {
  const im = imgEl.value;
  if (!im) return;
  nat.value = { w: im.naturalWidth, h: im.naturalHeight };
  void measure();
}

onMounted(() => {
  window.addEventListener('resize', () => void measure());
  // 打开时就量一次，图片加载完成后再量一次（大图会晚一点）
  void measure();
});
</script>

<template>
  <div class="mask" @click.self="emit('cancel')">
    <div class="panel">
      <header class="head">
        <h3>裁剪背景</h3>
        <span class="muted">拖动移动 · 滑杆缩放</span>
      </header>

      <div
        ref="frame"
        class="frame"
        :style="{ aspectRatio: String(ratio) }"
        @pointerdown.prevent="onDown"
        @pointermove="onMove"
        @pointerup="onUp"
        @pointercancel="onUp"
      >
        <img
          ref="imgEl"
          :src="src"
          :style="imgStyle"
          draggable="false"
          alt=""
          @load="onImgLoad"
        />
      </div>

      <input
        class="zoom"
        type="range"
        min="1"
        max="3"
        step="0.01"
        v-model.number="zoom"
        @input="onZoom"
      />

      <div class="actions">
        <button @click="emit('cancel')">取消</button>
        <button class="primary" :disabled="!nat.w" @click="confirm">确定</button>
      </div>
    </div>
  </div>
</template>

<style scoped>
.mask {
  position: fixed;
  inset: 0;
  z-index: 500;
  background: rgba(0, 0, 0, 0.6);
  display: grid;
  place-items: center;
  /* 让开手机的状态栏和系统导航条 */
  padding: calc(12px + env(safe-area-inset-top)) 14px calc(12px + env(safe-area-inset-bottom));
}
.panel {
  width: min(560px, 94vw);
  max-height: calc(100dvh - 24px - env(safe-area-inset-top) - env(safe-area-inset-bottom));
  overflow-y: auto;
  background: var(--bg);
  border: 1px solid var(--border);
  border-radius: 14px;
  padding: 14px;
  display: flex;
  flex-direction: column;
  gap: 12px;
  box-shadow: 0 20px 60px rgba(0, 0, 0, 0.45);
  backdrop-filter: blur(20px);
}
.head {
  display: flex;
  align-items: baseline;
  gap: 10px;
}
.head h3 {
  margin: 0;
  font-size: 15px;
}
.head .muted {
  font-size: 12px;
  color: var(--muted);
}
.frame {
  position: relative;
  width: 100%;
  /* 图片区域别把按钮挤出屏幕 */
  max-height: 52dvh;
  overflow: hidden;
  border-radius: 10px;
  background: #000;
  touch-action: none;
  cursor: grab;
}
.frame:active {
  cursor: grabbing;
}
.frame img {
  position: absolute;
  left: 0;
  top: 0;
  max-width: none;
  user-select: none;
  -webkit-user-drag: none;
}
.zoom {
  width: 100%;
}
.actions {
  position: sticky;
  bottom: 0;
  display: flex;
  justify-content: flex-end;
  gap: 10px;
  padding-top: 6px;
  background: var(--bg);
}
.primary {
  background: var(--accent);
  border-color: var(--accent);
  color: #fff;
}
</style>
