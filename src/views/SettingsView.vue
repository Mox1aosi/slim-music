<script setup lang="ts">
import { isAndroid, openExternal, saveImage } from '../lib/native';
import { computed, onMounted, onUnmounted, ref } from 'vue';
import { open } from '@tauri-apps/plugin-dialog';
import { api } from '../lib/api';
import { refreshProfile, saveSettings, session } from '../lib/session';
import { coverSrc } from '../lib/format';
import { clearLyricMemory } from '../lib/lyrics';
import { bgDataUrl, setBgDataUrl } from '../lib/background';
import { checkForUpdates } from '../lib/updater';
import BackgroundCropper from '../components/BackgroundCropper.vue';
import Icon from '../components/Icon.vue';
import { QUALITY_LABELS, type CacheStats, type Quality } from '../lib/types';

const qrSvg = ref('');
const qrUrl = ref('');
const qrMsg = ref('');
let timer: number | undefined;

function stopPoll() {
  if (timer) clearInterval(timer);
  timer = undefined;
}

async function startLogin() {
  stopPoll();
  const { key, svg } = await api.loginQrKey();
  qrSvg.value = svg;
  qrSaved.value = false;
  qrUrl.value = `https://music.163.com/login?codekey=${key}`;
  qrMsg.value = '请用网易云音乐 App 扫码';
  timer = window.setInterval(async () => {
    const code = await api.loginQrCheck(key).catch(() => -1);
    if (code === 802) qrMsg.value = '已扫码，请在手机上确认';
    else if (code === 800) {
      qrMsg.value = '二维码已过期，请重新获取';
      stopPoll();
    } else if (code === 803) {
      stopPoll();
      qrSvg.value = '';
      qrMsg.value = '登录成功';
      await refreshProfile();
    }
  }, 2000);
}
onUnmounted(stopPoll);

async function logout() {
  await api.logout();
  session.profile = null;
}

async function addFolder() {
  const dir = await open({ directory: true, multiple: false });
  if (typeof dir === 'string' && !session.settings.localFolders.includes(dir)) {
    session.settings.localFolders.push(dir);
    await saveSettings();
  }
}
async function removeFolder(i: number) {
  session.settings.localFolders.splice(i, 1);
  await saveSettings();
}
const qualities = Object.keys(QUALITY_LABELS) as Quality[];
const stats = ref<CacheStats | null>(null);
const cacheBusy = ref(false);

function fmtBytes(n: number) {
  if (n < 1024) return n + ' B';
  if (n < 1024 * 1024) return (n / 1024).toFixed(1) + ' KB';
  if (n < 1024 * 1024 * 1024) return (n / 1024 / 1024).toFixed(1) + ' MB';
  return (n / 1024 / 1024 / 1024).toFixed(2) + ' GB';
}

async function refreshStats() {
  try {
    stats.value = await api.cacheStats();
  } catch {
    stats.value = null;
  }
}

async function clearCache() {
  if (!confirm('确定清空歌单、歌词与音频缓存？本地音乐文件不受影响。')) return;
  cacheBusy.value = true;
  try {
    stats.value = await api.cacheClear();
    clearLyricMemory();
  } catch (e) {
    alert(String(e));
  } finally {
    cacheBusy.value = false;
  }
}

const bgFileEl = ref<HTMLInputElement | null>(null);
/** 选中的原图（等裁剪） */
const cropSrc = ref('');
const cropOpen = ref(false);

function pickBg() {
  bgFileEl.value?.click();
}

/** 读图 -> 缩到 1920 以内 -> 转 data URL（手机选图拿到的是 content:// 路径，必须这样转） */
function readImage(file: File): Promise<string> {
  return new Promise((resolve, reject) => {
    const img = new Image();
    const src = URL.createObjectURL(file);
    img.onload = () => {
      const max = 1920;
      const scale = Math.min(1, max / Math.max(img.width, img.height));
      const c = document.createElement('canvas');
      c.width = Math.max(1, Math.round(img.width * scale));
      c.height = Math.max(1, Math.round(img.height * scale));
      const ctx = c.getContext('2d');
      if (!ctx) return reject(new Error('canvas 不可用'));
      ctx.drawImage(img, 0, 0, c.width, c.height);
      URL.revokeObjectURL(src);
      resolve(c.toDataURL('image/jpeg', 0.85));
    };
    img.onerror = (e) => {
      URL.revokeObjectURL(src);
      reject(e);
    };
    img.src = src;
  });
}

async function onBgFile(e: Event) {
  const input = e.target as HTMLInputElement;
  const f = input.files?.[0];
  input.value = '';
  if (!f) return;
  try {
    // 先读原图，交给裁剪组件处理
    cropSrc.value = await new Promise<string>((resolve, reject) => {
      const fr = new FileReader();
      fr.onload = () => resolve(String(fr.result));
      fr.onerror = reject;
      fr.readAsDataURL(f);
    });
    cropOpen.value = true;
  } catch (err) {
    alert(String(err));
  }
}

async function onCropped(url: string) {
  cropOpen.value = false;
  cropSrc.value = '';
  setBgDataUrl(url);
  // 老版本的路径式背景一并清掉，避免两个叠着
  if (session.settings.backgroundImage) {
    session.settings.backgroundImage = null;
    await saveSettings();
  }
}

async function clearBg() {
  setBgDataUrl('');
  session.settings.backgroundImage = null;
  await saveSettings();
}

onMounted(refreshStats);

const qrSaved = ref(false);
const updateBusy = ref(false);

async function onCheckUpdates() {
  updateBusy.value = true;
  try {
    await checkForUpdates();
  } finally {
    updateBusy.value = false;
  }
}

async function openInNcm() {
  if (!qrUrl.value) return;
  // 优先网易云 App 的 orpheus 协议，失败再交给系统（App Links / 浏览器）
  const deep = `orpheus://open?url=${encodeURIComponent(qrUrl.value)}`;
  if (!(await openExternal(deep).catch(() => false))) await openExternal(qrUrl.value).catch(() => false);
}

async function saveQr() {
  const svg = qrSvg.value;
  if (!svg) return;
  const img = new Image();
  img.src = 'data:image/svg+xml;charset=utf-8,' + encodeURIComponent(svg);
  await img.decode();
  const size = 720;
  const canvas = document.createElement('canvas');
  canvas.width = canvas.height = size;
  const ctx = canvas.getContext('2d')!;
  ctx.fillStyle = '#fff';
  ctx.fillRect(0, 0, size, size);
  ctx.drawImage(img, 0, 0, size, size);
  await saveImage(canvas.toDataURL('image/png'), `slimmusic-login-${Date.now()}.png`);
  qrSaved.value = true;
}
</script>

<template>
  <section class="settings">
    <h2>设置</h2>

    <h3>网易云账号</h3>
    <div v-if="session.profile" class="row">
      <img v-if="session.profile.avatar" :src="coverSrc(session.profile.avatar)" class="avatar" />
      <span>{{ session.profile.nickname }}</span>
      <button @click="logout">退出登录</button>
    </div>
    <div v-else>
      <button @click="startLogin">扫码登录</button>
      <!-- 正方白底 + 居中 SVG，避免 inline SVG 基线空隙造成参差白边 -->
      <div v-if="qrSvg" class="qr" v-html="qrSvg"></div>
      <div v-if="qrSvg && isAndroid" class="row qr-actions">
        <button @click="openInNcm">在网易云音乐中打开</button>
        <button @click="saveQr">{{ qrSaved ? '已保存到相册' : '保存二维码' }}</button>
      </div>
      <p class="muted">{{ qrMsg }}</p>
    </div>

    <h3>音质（网易云）</h3>
    <select v-model="session.settings.quality" @change="saveSettings">
      <option v-for="q in qualities" :key="q" :value="q">{{ QUALITY_LABELS[q] }}</option>
    </select>
    <p class="muted">无损 / Hi-Res 需要对应会员；拿不到时网易云会返回较低音质或空地址。</p>

    <template v-if="!isAndroid">
    <h3>本地音乐文件夹</h3>
    <div v-for="(f, i) in session.settings.localFolders" :key="f" class="row">
      <code>{{ f }}</code>
      <button @click="removeFolder(i)">移除</button>
    </div>
    <button @click="addFolder">添加文件夹</button>
    </template>

    <h3>背景图片</h3>
    <p class="muted">选一张本地图片作为应用背景；不选就用系统磨砂背景。</p>
    <div class="row">
      <button @click="pickBg">选择图片</button>
      <button v-if="bgDataUrl || session.settings.backgroundImage" @click="clearBg">
        恢复默认
      </button>
    </div>
    <input
      ref="bgFileEl"
      type="file"
      accept="image/*"
      style="display: none"
      @change="onBgFile"
    />
    <BackgroundCropper
      v-if="cropOpen"
      :src="cropSrc"
      @done="onCropped"
      @cancel="cropOpen = false; cropSrc = ''"
    />

    <h3>本地缓存</h3>
    <label class="row">
      <input
        type="checkbox"
        v-model="session.settings.cacheEnabled"
        @change="saveSettings"
      />
      启用歌单与音频缓存（默认开）
    </label>
    <div class="row">
      <span>音频缓存上限</span>
      <input
        type="number"
        min="100"
        step="100"
        style="width: 100px"
        v-model.number="session.settings.audioCacheMaxMb"
        @change="saveSettings"
      />
      <span>MB</span>
    </div>
    <p class="muted" v-if="stats">
      已用 {{ fmtBytes(stats.totalBytes) }}（元数据 {{ fmtBytes(stats.metaBytes) }} /
      音频 {{ fmtBytes(stats.audioBytes) }}，{{ stats.audioFiles }} 个文件）
    </p>
    <div class="row">
      <button class="icon-btn" title="刷新用量" :disabled="cacheBusy" @click="refreshStats">
        <Icon name="refresh" :size="16" />
      </button>
      <button :disabled="cacheBusy" @click="clearCache">清空缓存</button>
    </div>

    <template v-if="!isAndroid">
      <h3>关于与更新</h3>
      <p class="muted">SlimMusic 0.1.2 · 自动检查 GitHub Releases 更新</p>
      <div class="row">
        <button :disabled="updateBusy" @click="onCheckUpdates">
          {{ updateBusy ? '检查中…' : '检查更新' }}
        </button>
      </div>
    </template>
  </section>
</template>

<style scoped>
.settings h3 {
  margin-top: 24px;
}
.row {
  display: flex;
  gap: 10px;
  align-items: center;
  margin: 6px 0;
}
.avatar {
  width: 32px;
  height: 32px;
  border-radius: 50%;
}
.qr {
  width: 204px;
  height: 204px;
  margin-top: 12px;
  padding: 12px;
  box-sizing: border-box;
  background: #fff;
  border-radius: 12px;
  display: flex;
  align-items: center;
  justify-content: center;
  overflow: hidden;
  line-height: 0;
}
.icon-btn {
  width: 36px;
  height: 36px;
  padding: 0;
  border: 0;
  border-radius: 10px;
  background: var(--hover);
  display: grid;
  place-items: center;
  cursor: pointer;
}
.qr :deep(svg) {
  display: block;
  width: 100%;
  height: 100%;
  max-width: 100%;
  max-height: 100%;
}
</style>
