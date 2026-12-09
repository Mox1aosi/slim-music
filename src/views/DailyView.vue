<script setup lang="ts">
import { onMounted, ref, watch } from 'vue';
import { refreshTick } from '../lib/nav';
import { api } from '../lib/api';
import { playList } from '../lib/player';
import type { Track } from '../lib/types';
import TrackList from '../components/TrackList.vue';

const tracks = ref<Track[]>([]);
const err = ref('');
const loading = ref(false);

async function load() {
  loading.value = true;
  err.value = '';
  try {
    tracks.value = await api.daily();
  } catch (e) {
    err.value = String(e) + '（每日推荐需要登录）';
  } finally {
    loading.value = false;
  }
}
onMounted(load);
// 顶栏刷新
watch(refreshTick, () => void load());
</script>

<template>
  <section>
    <header class="head">
      <h2>每日推荐</h2>
      <button :disabled="!tracks.length" @click="playList(tracks, 0, '每日推荐')">播放全部</button>
    </header>
    <div v-if="loading" class="skeleton" aria-hidden="true">
      <div v-for="i in 8" :key="i" class="sk-row">
        <span class="sk-idx"></span>
        <span class="sk-cover"></span>
        <span class="sk-main"><i></i><i></i></span>
        <span class="sk-album"></span>
        <span class="sk-dur"></span>
      </div>
    </div>
    <p v-if="err" class="error">{{ err }}</p>
    <TrackList :tracks="tracks" />
  </section>
</template>

<style scoped>
.skeleton {
  display: flex;
  flex-direction: column;
  gap: 4px;
  margin-top: 4px;
}
.sk-row {
  display: grid;
  grid-template-columns: 36px 40px minmax(0, 1fr) minmax(0, 22%) 48px;
  gap: 10px;
  align-items: center;
  padding: 7px 10px;
}
.sk-row > span {
  height: 10px;
  border-radius: 5px;
  background: var(--hover);
  animation: sk-pulse 1.4s ease-in-out infinite;
}
.sk-idx {
  width: 18px;
  justify-self: center;
}
.sk-cover {
  width: 40px;
  height: 40px !important;
  border-radius: 8px !important;
}
.sk-main {
  display: flex;
  flex-direction: column;
  gap: 7px;
  background: none !important;
  animation: none !important;
}
.sk-main i {
  display: block;
  height: 11px;
  border-radius: 5px;
  background: var(--hover);
  animation: sk-pulse 1.4s ease-in-out infinite;
}
.sk-main i:first-child {
  width: 46%;
}
.sk-main i:last-child {
  width: 28%;
  height: 9px;
}
.sk-album {
  width: 70%;
}
.sk-dur {
  width: 32px;
  justify-self: end;
}
@keyframes sk-pulse {
  0%,
  100% {
    opacity: 0.45;
  }
  50% {
    opacity: 0.9;
  }
}
@media (max-width: 700px) {
  .sk-row {
    grid-template-columns: 44px minmax(0, 1fr) 40px;
    padding: 8px 4px;
  }
  .sk-idx,
  .sk-album {
    display: none;
  }
}
</style>
