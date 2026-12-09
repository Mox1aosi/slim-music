<script setup lang="ts">
// 私信面板：会话列表 -> 点进去看聊天记录，底部可以直接回复
import { onMounted, ref } from 'vue';
import { api } from '../lib/api';
import { coverSrc } from '../lib/format';
import type { MsgItem, MsgSession } from '../lib/types';
import Icon from './Icon.vue';

const emit = defineEmits<{ close: [] }>();

const sessions = ref<MsgSession[]>([]);
const items = ref<MsgItem[]>([]);
const active = ref<MsgSession | null>(null);
const loading = ref(false);
const threadLoading = ref(false);
const err = ref('');
const threadEl = ref<HTMLElement | null>(null);
const draft = ref('');
const sending = ref(false);

function fmtTime(ms: number): string {
  if (!ms) return '';
  const d = new Date(ms);
  const p = (n: number) => String(n).padStart(2, '0');
  return `${p(d.getMonth() + 1)}-${p(d.getDate())} ${p(d.getHours())}:${p(d.getMinutes())}`;
}

async function loadSessions() {
  loading.value = true;
  err.value = '';
  try {
    sessions.value = await api.msgSessions();
  } catch (e) {
    err.value = String(e);
  } finally {
    loading.value = false;
  }
}

async function openSession(s: MsgSession) {
  active.value = s;
  items.value = [];
  threadLoading.value = true;
  try {
    const h = await api.msgHistory(s.userId);
    items.value = h.items;
    setTimeout(() => threadEl.value?.scrollTo({ top: threadEl.value.scrollHeight }), 60);
  } catch (e) {
    err.value = String(e);
  } finally {
    threadLoading.value = false;
  }
}

async function send() {
  const text = draft.value.trim();
  const to = active.value;
  if (!text || !to || sending.value) return;
  sending.value = true;
  try {
    await api.msgSend(to.userId, text);
    items.value.push({
      id: Date.now(),
      fromMe: true,
      content: text,
      time: Date.now(),
    });
    draft.value = '';
    setTimeout(() => threadEl.value?.scrollTo({ top: threadEl.value.scrollHeight, behavior: 'smooth' }), 30);
  } catch (e) {
    alert(String(e));
  } finally {
    sending.value = false;
  }
}

onMounted(loadSessions);
</script>

<template>
  <div class="mask" @click.self="emit('close')">
    <div class="panel">
      <header class="head">
        <button v-if="active" class="icon" title="返回" @click="active = null">
          <Icon name="back" :size="16" />
        </button>
        <h3>{{ active ? active.nickname : '私信' }}</h3>
        <button class="icon" title="关闭" @click="emit('close')">
          <svg width="14" height="14" viewBox="0 0 12 12" aria-hidden="true">
            <line x1="2.4" y1="2.4" x2="9.6" y2="9.6" stroke="currentColor" stroke-width="1.2" />
            <line x1="9.6" y1="2.4" x2="2.4" y2="9.6" stroke="currentColor" stroke-width="1.2" />
          </svg>
        </button>
      </header>

      <!-- 会话列表 -->
      <div v-if="!active" class="body list">
        <p v-if="loading" class="muted pad">加载中…</p>
        <p v-else-if="err" class="muted pad">{{ err }}</p>
        <p v-else-if="!sessions.length" class="muted pad">还没有私信</p>
        <div v-for="s in sessions" :key="s.userId" class="row" @click="openSession(s)">
          <img v-if="s.avatar" class="avatar" :src="coverSrc(s.avatar, '80y80')" alt="" />
          <span v-else class="avatar ph">{{ s.nickname.slice(0, 1) }}</span>
          <div class="who">
            <div class="nick">{{ s.nickname }}</div>
            <div class="last">{{ s.lastMsg || '（暂无消息）' }}</div>
          </div>
          <span v-if="s.unread" class="unread">{{ s.unread }}</span>
          <span class="time">{{ fmtTime(s.time) }}</span>
        </div>
      </div>

      <!-- 聊天记录 -->
      <div v-else class="body thread" ref="threadEl">
        <p v-if="threadLoading" class="muted pad">加载中…</p>
        <p v-else-if="!items.length" class="muted pad">还没有聊过</p>
        <div
          v-for="m in items"
          :key="m.id"
          class="bubble"
          :class="{ me: m.fromMe }"
        >
          <div class="text">{{ m.content }}</div>
          <div class="t">{{ fmtTime(m.time) }}</div>
        </div>
      </div>

      <!-- 回复框（只在聊天记录里出现） -->
      <div v-if="active" class="composer">
        <input
          v-model="draft"
          type="text"
          placeholder="回复私信…"
          :disabled="sending"
          @keydown.enter="send"
        />
        <button class="send" :disabled="!draft.trim() || sending" @click="send">
          {{ sending ? '发送中' : '发送' }}
        </button>
      </div>
    </div>
  </div>
</template>

<style scoped>
.mask {
  position: fixed;
  inset: 0;
  z-index: 200;
  background: rgba(0, 0, 0, 0.45);
  display: grid;
  place-items: center;
}
.panel {
  width: min(480px, 90vw);
  height: min(600px, 82vh);
  display: flex;
  flex-direction: column;
  background: var(--bg);
  border: 1px solid var(--border);
  border-radius: 14px;
  overflow: hidden;
  box-shadow: 0 24px 60px rgba(0, 0, 0, 0.45);
}
.head {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 12px 14px;
  border-bottom: 1px solid var(--border);
  flex-shrink: 0;
}
.head h3 {
  margin: 0;
  font-size: 15px;
  flex: 1;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.icon {
  width: 30px;
  height: 30px;
  border: 0;
  border-radius: 9px;
  background: none;
  color: inherit;
  display: grid;
  place-items: center;
  cursor: pointer;
}
.icon:hover {
  background: var(--hover);
}
.body {
  flex: 1;
  min-height: 0;
  overflow-y: auto;
}
.pad {
  padding: 20px;
  text-align: center;
}
.row {
  display: flex;
  align-items: center;
  gap: 12px;
  padding: 12px 14px;
  cursor: pointer;
}
.row:hover {
  background: var(--hover);
}
.avatar {
  width: 42px;
  height: 42px;
  border-radius: 50%;
  object-fit: cover;
  flex-shrink: 0;
  background: var(--hover);
}
.avatar.ph {
  display: grid;
  place-items: center;
  color: var(--muted);
}
.who {
  flex: 1;
  min-width: 0;
}
.nick {
  font-size: 14px;
  font-weight: 600;
}
.last {
  font-size: 12px;
  color: var(--muted);
  margin-top: 4px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.unread {
  min-width: 18px;
  height: 18px;
  padding: 0 5px;
  border-radius: 9px;
  background: var(--accent);
  color: #fff;
  font-size: 11px;
  display: grid;
  place-items: center;
}
.time {
  font-size: 11px;
  color: var(--muted);
  flex-shrink: 0;
}
.thread {
  padding: 14px;
  display: flex;
  flex-direction: column;
  gap: 10px;
}
.bubble {
  max-width: 76%;
  align-self: flex-start;
  background: var(--hover);
  border-radius: 12px;
  padding: 8px 12px;
}
.bubble.me {
  align-self: flex-end;
  background: var(--accent);
  color: #fff;
}
.bubble .text {
  font-size: 13px;
  line-height: 1.5;
  word-break: break-word;
  white-space: pre-wrap;
}
.composer {
  display: flex;
  gap: 8px;
  padding: 10px 12px;
  border-top: 1px solid var(--border);
  flex-shrink: 0;
}
.composer input {
  flex: 1;
  min-width: 0;
  height: 34px;
  border-radius: 10px;
}
.composer .send {
  height: 34px;
  padding: 0 16px;
  border: 0;
  border-radius: 10px;
  background: var(--accent);
  color: #fff;
  cursor: pointer;
}
.composer .send:disabled {
  opacity: 0.5;
  cursor: default;
}
.bubble .t {
  font-size: 10px;
  opacity: 0.6;
  margin-top: 4px;
  text-align: right;
}
</style>
