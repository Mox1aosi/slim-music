<script setup lang="ts">
import { onMounted, ref, watch } from 'vue';
import { api } from '../lib/api';
import { searchQuery } from '../lib/nav';
import type { Track } from '../lib/types';
import TrackList from '../components/TrackList.vue';

const kw = ref(searchQuery.value);
const tracks = ref<Track[]>([]);
const err = ref('');
const loading = ref(false);

// 顶栏搜索框回车后切到本页，这里接住关键词并直接搜
watch(searchQuery, (q) => {
  if (!q || q === kw.value) return;
  kw.value = q;
  void run();
});

// 从顶栏搜索框跳过来时，组件是刚挂载的，直接把关键词搜掉
onMounted(() => {
  if (kw.value.trim()) void run();
});

async function run(more = false) {
  if (!kw.value.trim()) return;
  loading.value = true;
  err.value = '';
  try {
    const res = await api.search(kw.value.trim(), more ? tracks.value.length : 0);
    tracks.value = more ? [...tracks.value, ...res] : res;
  } catch (e) {
    err.value = String(e);
  } finally {
    loading.value = false;
  }
}
</script>

<template>
  <section>
    <header class="head">
      <h2>搜索</h2>
      <input v-model="kw" class="grow" placeholder="歌名 / 歌手 / 专辑" @keydown.enter="run()" />
      <button @click="run()">搜索</button>
    </header>
    <p v-if="err" class="error">{{ err }}</p>
    <TrackList :tracks="tracks" />
    <button v-if="tracks.length" :disabled="loading" @click="run(true)">{{ loading ? '加载中…' : '加载更多' }}</button>
  </section>
</template>
