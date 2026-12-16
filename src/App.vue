<script setup lang="ts">
import { invoke } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { disable as disableAutostart, enable as enableAutostart, isEnabled as isAutostartEnabled } from "@tauri-apps/plugin-autostart";
import { isPermissionGranted, requestPermission, sendNotification } from "@tauri-apps/plugin-notification";
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from "vue";

type Theme = "light" | "dark";
interface Todo { id: string; text: string; completed: boolean; createdAt: number; dueAt?: number; notified?: boolean; completedAt?: number; archivedAt?: number; }
interface SavedState { theme: Theme; fontSize: number; todos: Todo[]; archivedTodos: Todo[]; }

const legacyStorageKey = "desktop-todo.state.v1";
const defaultState: SavedState = { theme: "light", fontSize: 16, todos: [
  { id: crypto.randomUUID(), text: "欢迎使用 DesktopTodo", completed: false, createdAt: Date.now() },
  { id: crypto.randomUUID(), text: "点击任务即可编辑内容", completed: false, createdAt: Date.now() },
] , archivedTodos: [] };
function readLegacyState(): SavedState | null {
  try { const saved = localStorage.getItem(legacyStorageKey); return saved ? { ...defaultState, ...JSON.parse(saved) } : null; } catch { return null; }
}
const todos = ref<Todo[]>(defaultState.todos);
const archivedTodos = ref<Todo[]>(defaultState.archivedTodos);
const theme = ref<Theme>(defaultState.theme);
const fontSize = ref(defaultState.fontSize);
const draft = ref("");
const now = ref(Date.now());
const draggingId = ref<string | null>(null);
const contextMenu = ref<{ todoId: string; x: number; y: number } | null>(null);
const hydrated = ref(false);
const timerTodoId = ref<string | null>(null);
const timerMinutes = ref("25");
const timerHour = ref(new Date().getHours());
const timerMinute = ref(new Date().getMinutes());
const timerError = ref("");
const timePickerOpen = ref(false);
const settingsOpen = ref(false);
const autostartEnabled = ref(false);
const canConfigureAutostart = !import.meta.env.DEV;
const reminderKind = ref<"minutes" | "time">("minutes");
const hourPicker = ref<HTMLElement | null>(null);
const minutePicker = ref<HTMLElement | null>(null);
const pickerDrag = ref<{ kind: "hour" | "minute"; startY: number; startScrollTop: number; moved: boolean } | null>(null);
const hours = Array.from({ length: 24 }, (_, value) => value);
const minutes = Array.from({ length: 60 }, (_, value) => value);
let pickerAnimationFrame: number | undefined;
const activeCount = computed(() => todos.value.filter((todo) => !todo.completed).length);
const completedCount = computed(() => todos.value.length - activeCount.value);
const visibleTodos = computed(() => [
  ...todos.value.filter((todo) => !todo.completed),
  ...todos.value.filter((todo) => todo.completed).sort((a, b) => (a.completedAt ?? 0) - (b.completedAt ?? 0)),
]);

async function persist() {
  if (!hydrated.value) return;
  await invoke("save_app_state", { state: { theme: theme.value, fontSize: fontSize.value, todos: todos.value, archivedTodos: archivedTodos.value } });
}
async function hydrate() {
  const saved = await invoke<SavedState | null>("load_app_state");
  const state = saved ?? readLegacyState();
  if (state) {
    todos.value = state.todos;
    archivedTodos.value = state.archivedTodos ?? [];
    theme.value = state.theme;
    fontSize.value = state.fontSize;
  }
  hydrated.value = true;
  if (!saved && state) {
    await persist();
    localStorage.removeItem(legacyStorageKey);
  }
}
function addTodo() {
  const text = draft.value.trim(); if (!text) return;
  todos.value.unshift({ id: crypto.randomUUID(), text, completed: false, createdAt: Date.now() }); draft.value = "";
}
function autoResize(event: Event) {
  const input = event.target as HTMLTextAreaElement;
  input.style.height = "auto";
  input.style.height = `${input.scrollHeight}px`;
}
function removeTodo(id: string) { todos.value = todos.value.filter((todo) => todo.id !== id); }
function archiveCompleted() {
  const archivedAt = Date.now();
  const completed = todos.value.filter((todo) => todo.completed).map((todo) => ({ ...todo, archivedAt }));
  archivedTodos.value.push(...completed);
  todos.value = todos.value.filter((todo) => !todo.completed);
}
function toggleCompleted(todo: Todo) {
  todo.completed = !todo.completed;
  todo.completedAt = todo.completed ? Date.now() : undefined;
  if (todo.completed) { todo.dueAt = undefined; todo.notified = false; }
}
function openContextMenu(event: MouseEvent, todo: Todo) {
  contextMenu.value = { todoId: todo.id, x: event.clientX, y: event.clientY };
}
function deleteContextTodo() {
  if (contextMenu.value) removeTodo(contextMenu.value.todoId);
  contextMenu.value = null;
}
function openTimer(todo: Todo) {
  if (todo.completed) return;
  timerTodoId.value = todo.id;
  timerError.value = "";
  timerMinutes.value = todo.dueAt ? String(Math.max(1, Math.ceil((todo.dueAt - Date.now()) / 60_000))) : "25";
  if (todo.dueAt) {
    const due = new Date(todo.dueAt);
    timerHour.value = due.getHours();
    timerMinute.value = due.getMinutes();
  } else {
    const current = new Date();
    timerHour.value = current.getHours();
    timerMinute.value = current.getMinutes();
  }
  timePickerOpen.value = false;
  reminderKind.value = "minutes";
}
function closeTimer() { timerTodoId.value = null; timerError.value = ""; }
function selectedTimerTodo() { return todos.value.find((todo) => todo.id === timerTodoId.value); }
function applyMinutesTimer() {
  const minutes = Number(timerMinutes.value);
  if (!Number.isFinite(minutes) || minutes <= 0) { timerError.value = "请输入大于 0 的分钟数。"; return; }
  const todo = selectedTimerTodo();
  if (!todo) return;
  todo.dueAt = Date.now() + Math.round(minutes * 60_000); todo.notified = false;
}
function applyTodayTimer() {
  const due = new Date(); due.setHours(timerHour.value, timerMinute.value, 0, 0);
  if (due.getTime() <= Date.now()) { timerError.value = "请选择今天稍后的时间。"; return; }
  const todo = selectedTimerTodo();
  if (!todo) return;
  todo.dueAt = due.getTime(); todo.notified = false;
}
function confirmTimer() {
  timerError.value = "";
  if (reminderKind.value === "minutes") applyMinutesTimer(); else applyTodayTimer();
  if (!timerError.value) closeTimer();
}
async function openTimePicker() {
  reminderKind.value = "time";
  timePickerOpen.value = true;
  await nextTick();
  centerPickerValue("hour", timerHour.value, "auto");
  centerPickerValue("minute", timerMinute.value, "auto");
}
function confirmTimePicker() { timePickerOpen.value = false; }
function cancelTimer() {
  const todo = selectedTimerTodo();
  if (todo) { todo.dueAt = undefined; todo.notified = false; }
  closeTimer();
}
function pickerElement(kind: "hour" | "minute") { return kind === "hour" ? hourPicker.value : minutePicker.value; }
function pickerValue(kind: "hour" | "minute") { return kind === "hour" ? timerHour.value : timerMinute.value; }
function setPickerValue(kind: "hour" | "minute", value: number, behavior: ScrollBehavior = "smooth") {
  if (kind === "hour") timerHour.value = value; else timerMinute.value = value;
  centerPickerValue(kind, value, behavior);
}
function centerPickerValue(kind: "hour" | "minute", value: number, behavior: ScrollBehavior) {
  pickerElement(kind)?.querySelector<HTMLElement>(`[data-time-value="${value}"]`)?.scrollIntoView({ block: "center", behavior });
}
function syncPickerValue(kind: "hour" | "minute") {
  const picker = pickerElement(kind);
  if (!picker) return;
  const center = picker.getBoundingClientRect().top + picker.clientHeight / 2;
  const nearest = Array.from(picker.querySelectorAll<HTMLElement>("[data-time-value]")).reduce<HTMLElement | null>((closest, option) => {
    if (!closest) return option;
    const optionDistance = Math.abs(option.getBoundingClientRect().top + option.offsetHeight / 2 - center);
    const closestDistance = Math.abs(closest.getBoundingClientRect().top + closest.offsetHeight / 2 - center);
    return optionDistance < closestDistance ? option : closest;
  }, null);
  if (!nearest) return;
  const value = Number(nearest.dataset.timeValue);
  if (kind === "hour") timerHour.value = value; else timerMinute.value = value;
}
function queuePickerSync(kind: "hour" | "minute") {
  if (pickerAnimationFrame !== undefined) window.cancelAnimationFrame(pickerAnimationFrame);
  pickerAnimationFrame = window.requestAnimationFrame(() => syncPickerValue(kind));
}
function startPickerDrag(event: PointerEvent, kind: "hour" | "minute") {
  const picker = pickerElement(kind);
  if (!picker) return;
  picker.setPointerCapture(event.pointerId);
  pickerDrag.value = { kind, startY: event.clientY, startScrollTop: picker.scrollTop, moved: false };
}
function dragPicker(event: PointerEvent, kind: "hour" | "minute") {
  const drag = pickerDrag.value;
  const picker = pickerElement(kind);
  if (!drag || drag.kind !== kind || !picker) return;
  const distance = event.clientY - drag.startY;
  if (Math.abs(distance) > 3) drag.moved = true;
  picker.scrollTop = drag.startScrollTop - distance;
}
function stopPickerDrag(event: PointerEvent, kind: "hour" | "minute") {
  const drag = pickerDrag.value;
  if (!drag || drag.kind !== kind) return;
  pickerElement(kind)?.releasePointerCapture(event.pointerId);
  pickerDrag.value = null;
  syncPickerValue(kind);
  centerPickerValue(kind, pickerValue(kind), "smooth");
}
function timerLabel(todo: Todo) {
  if (todo.completed || !todo.dueAt) return "";
  const remaining = todo.dueAt - now.value; if (remaining <= 0) return "已到期";
  const seconds = Math.ceil(remaining / 1000); const hours = Math.floor(seconds / 3600); const minutes = Math.floor((seconds % 3600) / 60);
  return hours > 0 ? `${hours}:${String(minutes).padStart(2, "0")}:${String(seconds % 60).padStart(2, "0")}` : `${minutes}:${String(seconds % 60).padStart(2, "0")}`;
}
async function notifyDueTasks() {
  for (const todo of todos.value) {
    if (!todo.completed && todo.dueAt && todo.dueAt <= now.value && !todo.notified) {
      todo.notified = true;
      try {
        await Promise.all([
          sendNotification({ title: "任务期限已到", body: todo.text }),
          invoke("play_notification_sound"),
        ]);
      } catch (error) { console.error("无法发送提醒通知", error); }
    }
  }
}
async function requestNotifications() {
  if (!(await isPermissionGranted())) await requestPermission();
}
function toggleTheme() { theme.value = theme.value === "light" ? "dark" : "light"; }
async function toggleAutostart() {
  if (!canConfigureAutostart) return;
  try {
    if (autostartEnabled.value) await disableAutostart(); else await enableAutostart();
    autostartEnabled.value = !autostartEnabled.value;
  } catch (error) { console.error("无法更新开机自启动设置", error); }
}
function closeApp() { void invoke("hide_main_window"); }
function closeTransientMenus(event: MouseEvent) {
  const target = event.target as HTMLElement;
  if (!target.closest(".settings-menu") && !target.closest(".settings-button")) settingsOpen.value = false;
}
function startDrag(event: MouseEvent) {
  if ((event.target as HTMLElement).closest("button")) return;
  void getCurrentWindow().startDragging();
}
function dragStart(todo: Todo) { if (!todo.completed) draggingId.value = todo.id; }
function dropOn(targetId: string) {
  const sourceId = draggingId.value; draggingId.value = null; if (!sourceId || sourceId === targetId) return;
  const sourceIndex = todos.value.findIndex((todo) => todo.id === sourceId); const targetIndex = todos.value.findIndex((todo) => todo.id === targetId);
  if (sourceIndex < 0 || targetIndex < 0) return;
  const [source] = todos.value.splice(sourceIndex, 1); todos.value.splice(targetIndex, 0, source);
}
let ticker: number | undefined;
let persistTimer: number | undefined;
onMounted(async () => {
  try { await hydrate(); } catch (error) { console.error("无法读取 DesktopTodo 数据", error); hydrated.value = true; }
  if (canConfigureAutostart) {
    try { autostartEnabled.value = await isAutostartEnabled(); } catch (error) { console.error("无法读取开机自启动状态", error); }
  }
  requestNotifications();
  ticker = window.setInterval(() => { now.value = Date.now(); void notifyDueTasks(); }, 1000);
  window.addEventListener("mousedown", closeTransientMenus);
});
onBeforeUnmount(() => { window.clearInterval(ticker); window.clearTimeout(persistTimer); window.removeEventListener("mousedown", closeTransientMenus); });
watch([todos, archivedTodos, theme, fontSize], () => {
  if (!hydrated.value) return;
  window.clearTimeout(persistTimer);
  persistTimer = window.setTimeout(() => { void persist().catch((error) => console.error("无法保存 DesktopTodo 数据", error)); }, 250);
}, { deep: true });
</script>

<template>
  <main :class="['app', theme]" :style="{ '--todo-font-size': `${fontSize}px` }">
    <div class="panel">
      <header class="titlebar" title="拖动此处可移动窗口" @mousedown.left="startDrag">
        <div class="brand"><span>DesktopTodo</span></div>
        <div class="toolbar">
          <button class="icon-button settings-button" title="设置" @click="settingsOpen = !settingsOpen"><svg class="svg-icon" viewBox="0 0 16 16" fill="none" stroke="currentColor" aria-hidden="true"><path d="m13.258 8.354l.904.805a.91.91 0 0 1 .196 1.169l-1.09 1.862a.94.94 0 0 1-.35.341a1 1 0 0 1-.478.125a1 1 0 0 1-.306-.046l-1.157-.382q-.304.195-.632.349l-.243 1.173a.93.93 0 0 1-.339.544a.97.97 0 0 1-.618.206H6.888a.97.97 0 0 1-.618-.206a.93.93 0 0 1-.338-.544l-.244-1.173a6 6 0 0 1-.627-.35L3.9 12.61a1 1 0 0 1-.306.046a1 1 0 0 1-.477-.125a.94.94 0 0 1-.35-.34l-1.129-1.863a.91.91 0 0 1 .196-1.187L2.737 8v-.354l-.904-.805a.91.91 0 0 1-.196-1.169L2.766 3.81a.94.94 0 0 1 .35-.341a1 1 0 0 1 .477-.125a1 1 0 0 1 .306.028l1.138.4q.305-.195.632-.349l.244-1.173a.93.93 0 0 1 .338-.544a.97.97 0 0 1 .618-.206h2.238a.97.97 0 0 1 .618.206c.175.137.295.33.338.544l.244 1.173q.325.155.627.35l1.162-.382a.98.98 0 0 1 .784.078c.145.082.265.2.35.34l1.128 1.863a.91.91 0 0 1-.182 1.187l-.918.782z" /><path d="M10.5 8a2.5 2.5 0 1 1-5 0a2.5 2.5 0 0 1 5 0Z" /></svg></button>
          <button class="icon-button close-button" title="隐藏到系统托盘" aria-label="隐藏到系统托盘" @click="closeApp">×</button>
        </div>
        <div v-if="settingsOpen" class="settings-menu" @mousedown.stop><div class="setting-row"><span>主题</span><button @click="toggleTheme">{{ theme === "dark" ? "深色" : "浅色" }}</button></div><div class="setting-row"><span>字体大小</span><div><button :disabled="fontSize <= 13" @click="fontSize -= 1">−</button><span>{{ fontSize }}</span><button :disabled="fontSize >= 24" @click="fontSize += 1">+</button></div></div><div v-if="canConfigureAutostart" class="setting-row"><span>开机自启动</span><button :class="['switch', { on: autostartEnabled }]" :aria-pressed="autostartEnabled" @click="toggleAutostart"><span></span></button></div></div>
      </header>
      <form class="add-form" @submit.prevent="addTodo"><textarea v-model="draft" aria-label="新待办" placeholder="添加一项待办…" maxlength="300" rows="1" @input="autoResize"></textarea><button type="submit" class="add-button" :disabled="!draft.trim()">添加</button><button type="button" class="archive-button" :disabled="!completedCount" @click="archiveCompleted">归档</button></form>
      <ul class="todo-list" aria-label="待办列表">
        <li v-for="todo in visibleTodos" :key="todo.id" :class="['todo', { completed: todo.completed, overdue: todo.dueAt && todo.dueAt <= now && !todo.completed }]" :draggable="!todo.completed" @dragstart="dragStart(todo)" @dragover.prevent="!todo.completed" @drop="!todo.completed && dropOn(todo.id)" @contextmenu.prevent="openContextMenu($event, todo)">
          <span :class="['drag-handle', { placeholder: todo.completed }]" :title="todo.completed ? undefined : '拖动排序'">⠿</span><textarea v-model="todo.text" class="todo-text" aria-label="待办内容" maxlength="300" rows="1" @input="autoResize"></textarea>
          <time v-if="todo.completedAt" class="completed-at" :datetime="new Date(todo.completedAt).toISOString()">{{ new Date(todo.completedAt).toLocaleString("zh-CN", { hour12: false }) }}</time><button v-else class="timer" :title="todo.dueAt ? `倒计时：${timerLabel(todo)}` : '设置倒计时'" @click="openTimer(todo)"><span v-if="todo.dueAt">{{ timerLabel(todo) }}</span><svg v-else class="svg-icon time-icon" viewBox="0 0 16 16" fill="none" stroke="currentColor" aria-hidden="true"><path d="M8 4v4l3 3m3.5-3a6.5 6.5 0 1 1-13 0a6.5 6.5 0 0 1 13 0Z" /></svg></button><input :checked="todo.completed" class="check" type="checkbox" :aria-label="`完成：${todo.text}`" @change="toggleCompleted(todo)" />
        </li>
      </ul>
    </div>
    <svg class="icon-sprite" aria-hidden="true"><symbol id="icon-time" viewBox="0 0 16 16"><path d="M8 15c-3.86 0-7-3.14-7-7s3.14-7 7-7s7 3.14 7 7s-3.14 7-7 7M8 2C4.69 2 2 4.69 2 8s2.69 6 6 6s6-2.69 6-6s-2.69-6-6-6" /><path d="M10 10.5c-.09 0-.18-.02-.26-.07l-2.5-1.5A.5.5 0 0 1 7 8.5v-4c0-.28.22-.5.5-.5s.5.22.5.5v3.72l2.26 1.35a.502.502 0 0 1-.26.93" /></symbol><symbol id="icon-setting" viewBox="0 0 16 16"><path d="M9.15 1.1 9.6 2.45c.5.2.95.46 1.35.78l1.38-.28.9 1.56-.94 1.04c.05.27.08.55.08.83s-.03.56-.08.83l.94 1.04-.9 1.56-1.38-.28c-.4.32-.85.58-1.35.78l-.45 1.35h-1.8L6.4 9.72a4.2 4.2 0 0 1-1.35-.78l-1.38.28-.9-1.56.94-1.04A4.5 4.5 0 0 1 3.63 5.8c0-.28.03-.56.08-.83l-.94-1.04.9-1.56 1.38.28c.4-.32.85-.58 1.35-.78L6.85 1.1h1.8ZM8 5.45a2.35 2.35 0 1 0 0 4.7 2.35 2.35 0 0 0 0-4.7Zm0 1.35a1 1 0 1 1 0 2 1 1 0 0 1 0-2Z" /></symbol></svg>
    <div v-if="contextMenu" class="context-menu" :style="{ left: `${contextMenu.x}px`, top: `${contextMenu.y}px` }"><button @click="deleteContextTodo">删除任务</button></div>
    <div v-if="timerTodoId" class="modal-backdrop" @mousedown.self="closeTimer">
      <section class="timer-dialog" role="dialog" aria-modal="true" aria-labelledby="timer-title">
        <header><h2 id="timer-title">设置提醒</h2><button class="dialog-close" title="关闭" @click="closeTimer">×</button></header>
        <p class="timer-task">{{ selectedTimerTodo()?.text }}</p>
        <div class="timer-option"><label for="timer-minutes">倒计时</label><div><input id="timer-minutes" v-model="timerMinutes" min="1" step="1" type="number" @input="reminderKind = 'minutes'" /><span>分钟后</span></div></div>
        <div class="timer-option time-option"><label>今天时间</label><div class="time-field"><button class="choose-time" @click="openTimePicker">{{ String(timerHour).padStart(2, "0") }}:{{ String(timerMinute).padStart(2, "0") }}</button><div v-if="timePickerOpen" class="time-popover" @mousedown.stop><div class="popover-arrow"></div><div class="popover-header"><span>拖动选择时间</span><button @click="confirmTimePicker">完成</button></div><div class="popover-wheels" aria-label="拖动选择小时和分钟"><div ref="hourPicker" :class="['popover-values', { 'is-dragging': pickerDrag?.kind === 'hour' }]" @pointerdown="startPickerDrag($event, 'hour')" @pointermove="dragPicker($event, 'hour')" @pointerup="stopPickerDrag($event, 'hour')" @pointercancel="stopPickerDrag($event, 'hour')" @scroll="queuePickerSync('hour')"><button v-for="hour in hours" :key="hour" :class="{ selected: timerHour === hour }" :data-time-value="hour" @click="setPickerValue('hour', hour)">{{ String(hour).padStart(2, "0") }}</button></div><span>:</span><div ref="minutePicker" :class="['popover-values', { 'is-dragging': pickerDrag?.kind === 'minute' }]" @pointerdown="startPickerDrag($event, 'minute')" @pointermove="dragPicker($event, 'minute')" @pointerup="stopPickerDrag($event, 'minute')" @pointercancel="stopPickerDrag($event, 'minute')" @scroll="queuePickerSync('minute')"><button v-for="minute in minutes" :key="minute" :class="{ selected: timerMinute === minute }" :data-time-value="minute" @click="setPickerValue('minute', minute)">{{ String(minute).padStart(2, "0") }}</button></div></div></div></div></div>
        <p v-if="timerError" class="timer-error">{{ timerError }}</p>
        <footer><button class="cancel-timer" @click="cancelTimer">取消提醒</button><button class="cancel-dialog" @click="confirmTimer">确认</button></footer>
      </section>
    </div>
  </main>
</template>

<style>
:root { font-family: "Sarasa Mono SC", "Cascadia Mono", "Microsoft YaHei", ui-monospace, monospace; color: #20252d; background: transparent; font-synthesis: none; } * { box-sizing: border-box; } body { margin: 0; min-width: 320px; min-height: 100vh; } button, input, textarea { font: inherit; } button { cursor: pointer; } button:disabled { cursor: default; opacity: .42; }
.app { min-height: 100vh; background: transparent; } .panel { min-height: calc(100vh); overflow: hidden; border: 1px solid #dce2ea; border-radius: 16px; background: rgba(252, 253, 255, .97); box-shadow: 0 12px 34px rgba(21, 31, 44, .13); } .titlebar { height: 48px; display: flex; align-items: center; justify-content: space-between; padding: 0 12px 0 16px; border-bottom: 1px solid #e8edf3; user-select: none; } .brand { display: flex; align-items: center; gap: 8px; font-size: 14px; font-weight: 720; letter-spacing: .15px; } .brand-mark { display: grid; width: 21px; height: 21px; place-items: center; border-radius: 7px; background: #3b77ef; color: white; font-size: 14px; } .toolbar { display: flex; gap: 3px; } .icon-button, .timer, .remove { border: 0; border-radius: 7px; background: transparent; color: #687586; } .icon-button { min-width: 29px; height: 28px; font-size: 12px; } .icon-button:hover, .timer:hover, .remove:hover { background: #edf2f8; color: #2d3b4e; }
.summary { display: flex; justify-content: space-between; padding: 18px 18px 11px; font-size: 15px; font-weight: 700; } .count { color: #778496; font-size: 12px; font-weight: 500; } .add-form { display: flex; gap: 8px; padding: 14px 12px; } .add-form textarea { flex: 1; min-width: 0; resize: none; overflow: hidden; scrollbar-width: none; border: 1px solid #d8e0ea; border-radius: 9px; outline: none; background: white; padding: 9px 11px; color: inherit; font-size: 13px; line-height: 1.4; } .add-form textarea::-webkit-scrollbar { display: none; } .add-form textarea:focus { border-color: #6794ed; box-shadow: 0 0 0 3px #dbe8ff; } .add-button, .archive-button { border: 0; border-radius: 9px; padding: 0 13px; background: #3b77ef; color: white; font-size: 13px; font-weight: 650; } .archive-button { background: #eaf0f7; color: #536477; }
.todo-list { display: grid; gap: 3px; max-height: calc(100vh - 174px); overflow: auto; margin: 0; padding: 0 10px; list-style: none; } .todo { display: flex; align-items: flex-start; gap: 7px; min-height: 39px; padding: 6px 5px; border: 1px solid transparent; border-radius: 9px; } .todo:hover { border-color: #e5ebf3; background: #f6f8fb; } .drag-handle { flex: none; width: 17px; margin-top: 5px; color: #aab4c0; font-size: 17px; line-height: 1; cursor: grab; } .check { appearance: none; flex: none; width: 18px; height: 18px; margin-top: 4px; border: 1px solid #626262; border-radius: 4px; background: #292929; cursor: pointer; } .check:checked { border-color: #ededed; background-color: #ededed; background-image: url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24'%3E%3Cpath d='M4 12.5 9.2 18 20 6' fill='none' stroke='%23111' stroke-width='3.4' stroke-linecap='round' stroke-linejoin='round'/%3E%3C/svg%3E"); background-size: 17px; background-position: center; background-repeat: no-repeat; } .todo-text { flex: 1; width: 0; min-width: 0; min-height: 24px; resize: none; overflow: hidden; border: 0; outline: 0; background: transparent; color: inherit; font-size: var(--todo-font-size); line-height: 1.45; } .completed .todo-text { color: #96a0ad; text-decoration: line-through; } .completed-at { flex: none; align-self: flex-start; margin-top: 5px; color: #9aa5b2; font-size: 11px; white-space: nowrap; } .timer { flex: none; min-width: 38px; height: 27px; padding: 0 6px; font-size: 11px; white-space: nowrap; } .overdue .timer { background: #fff0ec; color: #d85137; }
.footer { display: flex; align-items: center; justify-content: flex-start; min-height: 38px; margin-top: 8px; padding: 8px 15px; border-top: 1px solid #e8edf3; color: #8490a0; font-size: 12px; } .context-menu { position: fixed; z-index: 20; min-width: 96px; overflow: hidden; border: 1px solid #d6dee8; border-radius: 8px; background: #fff; box-shadow: 0 7px 20px rgba(29, 42, 58, .2); } .context-menu button { width: 100%; border: 0; padding: 8px 11px; background: transparent; color: #c84235; text-align: left; font-size: 12px; } .context-menu button:hover { background: #fff0ee; }
.close-button { font-size: 19px; line-height: 1; } .close-button:hover { background: #e95040; color: white; }
.modal-backdrop { position: fixed; inset: 0; z-index: 5; display: grid; place-items: center; padding: 20px; background: rgba(24, 31, 42, .25); } .timer-dialog { width: min(330px, 100%); border: 1px solid #dce2ea; border-radius: 13px; background: #fff; box-shadow: 0 18px 50px rgba(20, 27, 38, .24); color: #20252d; } .timer-dialog header { display: flex; align-items: center; justify-content: space-between; padding: 15px 16px 10px; } .timer-dialog h2 { margin: 0; font-size: 15px; } .dialog-close { width: 27px; height: 27px; border: 0; border-radius: 7px; background: transparent; color: #6d7989; font-size: 19px; line-height: 1; } .dialog-close:hover { background: #edf2f8; } .timer-task { overflow: hidden; margin: 0 16px 14px; color: #718094; font-size: 12px; text-overflow: ellipsis; white-space: nowrap; } .timer-option { display: grid; grid-template-columns: 76px 1fr; align-items: center; gap: 8px; padding: 9px 16px; } .timer-option > label { color: #586779; font-size: 13px; } .timer-option > div { display: flex; align-items: center; gap: 6px; } .timer-option input { min-width: 0; height: 32px; border: 1px solid #d8e0ea; border-radius: 7px; padding: 0 7px; outline: 0; color: inherit; } .timer-option input[type="number"] { width: 70px; } .timer-option span { color: #718094; font-size: 12px; white-space: nowrap; } .timer-option button { height: 32px; border: 0; border-radius: 7px; padding: 0 9px; background: #eaf1ff; color: #2d66d5; font-size: 12px; } .timer-error { margin: 7px 16px; color: #d85137; font-size: 12px; } .timer-dialog footer { display: flex; justify-content: space-between; margin-top: 11px; padding: 11px 16px; border-top: 1px solid #e8edf3; } .timer-dialog footer button { border: 0; border-radius: 7px; padding: 6px 9px; background: transparent; font-size: 12px; } .cancel-timer { color: #d85137; } .cancel-timer:hover { background: #fff0ec; } .cancel-dialog { color: #687586; } .cancel-dialog:hover { background: #edf2f8; }
.time-option { position: relative; align-items: start; } .time-field { position: relative; display: flex; width: 100%; } .choose-time { flex: 1; height: 34px; border: 1px solid #d8e0ea; border-radius: 8px; padding: 0 9px; background: #fff !important; color: #2e3d4f !important; text-align: left; font-variant-numeric: tabular-nums; font-weight: 650; letter-spacing: .5px; } .time-field > button:last-of-type { margin-left: 6px; } .time-popover { position: absolute; z-index: 10; top: 41px; left: 0; width: 184px; overflow: hidden; border: 1px solid #cbd7e6; border-radius: 9px; background: #fff; box-shadow: 0 9px 24px rgba(28, 42, 61, .22); } .popover-arrow { position: absolute; top: -5px; left: 18px; width: 9px; height: 9px; border-top: 1px solid #cbd7e6; border-left: 1px solid #cbd7e6; background: #fff; transform: rotate(45deg); } .popover-header { display: flex; align-items: center; justify-content: space-between; height: 32px; padding: 0 9px; border-bottom: 1px solid #e8edf3; color: #7c8998; font-size: 11px; } .popover-header button { height: 24px !important; padding: 0 5px !important; background: transparent !important; color: #3974df !important; font-size: 12px !important; font-weight: 650; } .popover-wheels { position: relative; display: flex; align-items: center; justify-content: center; height: 145px; overflow: hidden; background: #fbfcfe; } .popover-wheels::before { position: absolute; z-index: 1; top: 51px; right: 8px; left: 8px; height: 42px; border-top: 1px solid #d1dff3; border-bottom: 1px solid #d1dff3; background: #edf4ff; content: ""; pointer-events: none; } .popover-wheels > span { position: relative; z-index: 3; margin: 0 -3px; color: #77879b; font-size: 17px; font-weight: 700; } .popover-values { position: relative; z-index: 2; width: 70px; height: 145px; overflow-y: auto; padding: 51px 0; scroll-snap-type: y mandatory; scrollbar-width: none; touch-action: none; } .popover-values.is-dragging { scroll-snap-type: none; cursor: grabbing; } .popover-values::-webkit-scrollbar { display: none; } .popover-values button { display: block; width: 100%; height: 42px; padding: 0 !important; scroll-snap-align: center; border: 0; border-radius: 0 !important; background: transparent !important; color: #98a4b2 !important; font-size: 16px !important; font-variant-numeric: tabular-nums; } .popover-values button.selected { color: #2867d1 !important; font-size: 18px !important; font-weight: 750; }
.dark .modal-backdrop { background: rgba(0, 0, 0, .45); } .dark .timer-dialog { border-color: #465363; background: #252e39; color: #edf1f5; } .dark .dialog-close, .dark .cancel-dialog { color: #b6c1ce; } .dark .dialog-close:hover, .dark .cancel-dialog:hover { background: #364354; } .dark .timer-task, .dark .timer-option > label, .dark .timer-option span { color: #a7b3c0; } .dark .timer-option input { border-color: #465363; background: #1c232c; color: #edf1f5; } .dark .timer-option button { background: #293f68; color: #9fc0ff; } .dark .timer-dialog footer { border-color: #354150; }
.dark .choose-time { border-color: #465363; background: #1c232c !important; color: #ecf1f7 !important; } .dark .time-popover { border-color: #485768; background: #252e39; box-shadow: 0 9px 24px rgba(0, 0, 0, .42); } .dark .popover-arrow { border-color: #485768; background: #252e39; } .dark .popover-header { border-color: #354150; color: #a1adba; } .dark .popover-header button { color: #9cc1ff !important; } .dark .popover-wheels { background: #1d252f; } .dark .popover-wheels::before { border-color: #49628d; background: #2a4169; } .dark .popover-wheels > span { color: #a7b7ca; } .dark .popover-values button { color: #7f8d9d !important; } .dark .popover-values button.selected { color: #acd0ff !important; }
.dark { color: #ebeff5; } .dark .panel { border-color: #354150; background: rgba(30, 37, 47, .98); box-shadow: 0 12px 34px rgba(0, 0, 0, .3); } .dark .titlebar, .dark .footer { border-color: #354150; } .dark .brand-mark { background: #5d91fb; } .dark .summary .count, .dark .footer { color: #9ba8b7; } .dark .icon-button, .dark .timer, .dark .remove, .dark .clear { color: #aeb9c6; } .dark .icon-button:hover, .dark .timer:hover, .dark .remove:hover { background: #364354; color: #f0f4f8; } .dark .add-form input { border-color: #465363; background: #252e39; color: #edf1f5; } .dark .add-form input:focus { border-color: #6c99ef; box-shadow: 0 0 0 3px #293f68; } .dark .todo:hover { border-color: #3e4b5c; background: #28323e; } .dark .completed .todo-text { color: #788696; } .dark .overdue .timer { background: #4b302f; color: #ff9f8d; }
@media (max-width: 430px) { .app { padding: 5px; } .panel { min-height: calc(100vh - 10px); border-radius: 12px; } }

/* Monochrome theme: light is white/black, dark is black/white. */
.app { color: #111; } .panel { border-color: #111; background: #fff; box-shadow: 5px 5px 0 #111; } .titlebar, .footer { border-color: #111; } .brand { color: #111; } .icon-button, .timer, .remove, .clear { color: #111; } .icon-button:hover, .timer:hover, .remove:hover, .clear:hover { background: #111; color: #fff; } .add-form textarea, .choose-time, .timer-option input { border-color: #111; background: #fff !important; color: #111 !important; box-shadow: none !important; } .add-form textarea:focus, .timer-option input:focus { outline: 2px solid #111; outline-offset: 1px; } .add-button { background: #111; color: #fff; } .archive-button { border: 1px solid #111; background: #fff; color: #111; } .archive-button:not(:disabled):hover { background: #111; color: #fff; } .todo:hover { border-color: #111; background: #f3f3f3; } .drag-handle, .completed-marker, .completed-at { color: #555; } .check { accent-color: #111; } .completed .todo-text { color: #666; } .overdue .timer { background: #111; color: #fff; } .context-menu { border-color: #111; background: #fff; box-shadow: 4px 4px 0 #111; } .context-menu button { color: #111; } .context-menu button:hover { background: #111; color: #fff; }
.timer-dialog { border-color: #111; background: #fff; color: #111; box-shadow: 6px 6px 0 #111; } .timer-dialog header, .timer-dialog footer { border-color: #111; } .dialog-close { color: #111; } .dialog-close:hover, .cancel-dialog:hover { background: #111; color: #fff; } .timer-task, .timer-option > label, .timer-option span { color: #333; } .timer-option button, .popover-header button { background: #111 !important; color: #fff !important; } .cancel-timer { color: #111; text-decoration: underline; } .cancel-timer:hover { background: #111; color: #fff; } .timer-error { color: #111; font-weight: 700; } .time-popover { border-color: #111; background: #fff; box-shadow: 4px 4px 0 #111; } .popover-arrow { border-color: #111; background: #fff; } .popover-header { border-color: #111; color: #333; } .popover-wheels { background: #fff; } .popover-wheels::before { border-color: #111; background: #eee; } .popover-wheels > span { color: #111; } .popover-values button { color: #777 !important; } .popover-values button.selected { color: #111 !important; }
.dark { color: #fff; } .dark .panel { border-color: #fff; background: #000; box-shadow: 5px 5px 0 #fff; } .dark .titlebar, .dark .footer { border-color: #fff; } .dark .brand, .dark .icon-button, .dark .timer, .dark .remove, .dark .clear { color: #fff; } .dark .icon-button:hover, .dark .timer:hover, .dark .remove:hover, .dark .clear:hover { background: #fff; color: #000; } .dark .add-form textarea, .dark .choose-time, .dark .timer-option input { border-color: #fff; background: #000 !important; color: #fff !important; } .dark .add-form textarea:focus, .dark .timer-option input:focus { outline-color: #fff; } .dark .add-button { background: #fff; color: #000; } .dark .archive-button { border-color: #fff; background: #000; color: #fff; } .dark .archive-button:not(:disabled):hover { background: #fff; color: #000; } .dark .todo:hover { border-color: #fff; background: #1c1c1c; } .dark .drag-handle, .dark .completed-marker, .dark .completed-at, .dark .completed .todo-text { color: #aaa; } .dark .check { accent-color: #fff; } .dark .overdue .timer { background: #fff; color: #000; } .dark .context-menu { border-color: #fff; background: #000; box-shadow: 4px 4px 0 #fff; } .dark .context-menu button { color: #fff; } .dark .context-menu button:hover { background: #fff; color: #000; }
.dark .timer-dialog { border-color: #fff; background: #000; color: #fff; box-shadow: 6px 6px 0 #fff; } .dark .timer-dialog header, .dark .timer-dialog footer { border-color: #fff; } .dark .dialog-close { color: #fff; } .dark .dialog-close:hover, .dark .cancel-dialog:hover { background: #fff; color: #000; } .dark .timer-task, .dark .timer-option > label, .dark .timer-option span { color: #ddd; } .dark .timer-option button, .dark .popover-header button { background: #fff !important; color: #000 !important; } .dark .cancel-timer { color: #fff; } .dark .cancel-timer:hover { background: #fff; color: #000; } .dark .time-popover { border-color: #fff; background: #000; box-shadow: 4px 4px 0 #fff; } .dark .popover-arrow { border-color: #fff; background: #000; } .dark .popover-header { border-color: #fff; color: #ddd; } .dark .popover-wheels { background: #000; } .dark .popover-wheels::before { border-color: #fff; background: #222; } .dark .popover-wheels > span { color: #fff; } .dark .popover-values button { color: #999 !important; } .dark .popover-values button.selected { color: #fff !important; }

/* Softer dark-first treatment. */
.dark .panel { border-color: #292929; background: rgba(0, 0, 0, .90); box-shadow: none; } .dark .titlebar, .dark .footer { border-color: #292929; } .dark .icon-button:hover, .dark .timer:hover, .dark .remove:hover, .dark .clear:hover { background: #252525; color: #f0f0f0; } .dark .add-form textarea, .dark .choose-time, .dark .timer-option input { border-color: #303030; background: rgba(8, 8, 8, .55) !important; } .dark .add-button, .dark .archive-button { background: #f2f2f2; color: #111; } .dark .archive-button { border-color: #f2f2f2; } .dark .add-button:hover, .dark .archive-button:not(:disabled):hover { background: #fff; color: #000; } .dark .todo:hover { border-color: #303030; background: rgba(24, 24, 24, .55); } .dark .overdue .timer { background: #282828; color: #f0f0f0; } .dark .context-menu { border-color: #303030; background: #171717; box-shadow: none; } .dark .context-menu button { color: #e96a62; } .dark .context-menu button:hover { background: #2a1b1a; color: #ff8178; }
.dark .timer-dialog { border-color: #303030; background: rgba(12, 12, 12, .96); box-shadow: none; } .dark .timer-dialog header, .dark .timer-dialog footer { border-color: #303030; } .dark .dialog-close:hover, .dark .cancel-dialog:hover { background: #282828; color: #fff; } .dark .timer-option button, .dark .popover-header button { background: #f2f2f2 !important; color: #111 !important; } .dark .cancel-timer { color: #e96a62; } .dark .cancel-timer:hover { background: #2a1b1a; color: #ff8178; } .dark .time-popover { border-color: #303030; background: #171717; box-shadow: none; } .dark .popover-arrow { border-color: #303030; background: #171717; } .dark .popover-header { border-color: #303030; } .dark .popover-wheels { background: #141414; } .dark .popover-wheels::before { border-color: #393939; background: #242424; }

.titlebar { position: relative; } .settings-menu { position: absolute; z-index: 15; top: 43px; right: 38px; width: 188px; border: 1px solid #303030; border-radius: 9px; padding: 5px; background: #171717; box-shadow: none; } .setting-row { display: flex; align-items: center; justify-content: space-between; min-height: 36px; padding: 0 7px; color: #d8d8d8; font-size: 12px; } .setting-row > button { border: 0; border-radius: 6px; padding: 5px 8px; background: #282828; color: #f0f0f0; font-size: 12px; } .setting-row > div { display: flex; align-items: center; gap: 6px; } .setting-row > div > button { width: 24px; height: 24px; border: 0; border-radius: 5px; background: #282828; color: #f0f0f0; } .setting-row > div > span { min-width: 22px; text-align: center; font-variant-numeric: tabular-nums; } .setting-row .switch { width: 32px; height: 18px; padding: 2px; border-radius: 99px; background: #454545; } .setting-row .switch span { display: block; width: 14px; height: 14px; border-radius: 50%; background: #ccc; transition: transform .16s ease; } .setting-row .switch.on { background: #f2f2f2; } .setting-row .switch.on span { background: #111; transform: translateX(14px); }

.dark .time-popover { color: #e8e8e8; } .dark .time-popover .popover-header { background: #1b1b1b; color: #aaa; } .dark .time-popover .popover-header button { background: #f2f2f2 !important; color: #111 !important; } .dark .time-popover .popover-wheels { background: #111; } .dark .time-popover .popover-wheels::before { border-color: #3b3b3b; background: #252525; } .dark .time-popover .popover-values button { color: #767676 !important; } .dark .time-popover .popover-values button.selected { color: #f3f3f3 !important; } .dark .time-popover .popover-wheels > span { color: #ccc; }

/* Keep the completed-row handle slot so text never shifts when toggled. */
.drag-handle.placeholder { visibility: hidden; cursor: default; }

/* Make the two frequently used controls easier to hit. */
.toolbar { align-items: center; } .settings-button, .close-button { width: 34px; min-width: 34px; height: 34px; } .settings-button { font-size: 18px; } .timer { min-width: 46px; height: 32px; font-size: 14px; }
.icon-sprite { position: absolute; width: 0; height: 0; overflow: hidden; } .svg-icon { display: inline-block; width: 16px; height: 16px; fill: currentColor; vertical-align: middle; }
.settings-button .svg-icon { fill: none; }
.timer .time-icon { fill: none; }

/* Light theme uses the same translucent, low-decoration language as dark. */
.app:not(.dark) .panel { background: rgba(255, 255, 255, .90); } .app:not(.dark) .add-button, .app:not(.dark) .archive-button { border: 1px solid #111; background: transparent; color: #111; } .app:not(.dark) .add-button:not(:disabled):hover, .app:not(.dark) .archive-button:not(:disabled):hover { background: #111; color: #fff; } .app:not(.dark) .timer-dialog .timer-option button, .app:not(.dark) .popover-header button { border: 1px solid #111; background: transparent !important; color: #111 !important; } .app:not(.dark) .timer-dialog .timer-option button:hover, .app:not(.dark) .popover-header button:hover { background: #111 !important; color: #fff !important; } .app:not(.dark) .check { border-color: #111; background: rgba(255, 255, 255, .7); } .app:not(.dark) .check:checked { border-color: #111; background-color: #111; background-image: url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24'%3E%3Cpath d='M4 12.5 9.2 18 20 6' fill='none' stroke='%23fff' stroke-width='3.4' stroke-linecap='round' stroke-linejoin='round'/%3E%3C/svg%3E"); }

.add-form { align-items: flex-start; } .add-button, .archive-button { flex: none; align-self: flex-start; height: 36px; }

/* Align the idle reminder glyph with the completion checkbox. */
.timer { padding: 0 4px; transform: translateY(-3px); }
.completed-at { margin-top: 4px; line-height: 18px; }

/* Keep focus visible in dark mode without the previous harsh white ring. */
.dark .add-form textarea:focus { border-color: rgba(190, 190, 190, .48); outline-color: rgba(190, 190, 190, .28); }
</style>
